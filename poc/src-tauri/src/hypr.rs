// Hyprland IPC.
//
// Wayland has no way for a client to place its own toplevel: the xdg_toplevel
// protocol carries no position, so `set_outer_position` is a no-op and the
// compositor picks the spot. Hyprland exposes the window to its own IPC as a
// floating client, so the controller asks the compositor to move and resize it
// instead of pretending the client can do either.
//
// Hyprland 0.56 replaced the string dispatchers with a Lua API. Both dialects
// are supported: the one in use is detected once from `j/version`.

use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

use crate::geometry::Rect;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Lua,
    Legacy,
}

#[derive(Debug, Clone)]
pub struct Monitor {
    pub name: String,
    /// Logical layout rectangle of the whole monitor.
    pub rect: Rect,
    /// Insets reserved by panels/bars, in `left, top, right, bottom` order.
    pub reserved: (i64, i64, i64, i64),
    pub focused: bool,
    pub scale: f64,
}

impl Monitor {
    /// Monitor rectangle minus reserved insets: where windows may be placed.
    pub fn usable(&self) -> Rect {
        let (l, t, r, b) = self.reserved;
        Rect {
            x: self.rect.x + l,
            y: self.rect.y + t,
            w: (self.rect.w - l - r).max(1),
            h: (self.rect.h - t - b).max(1),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Client {
    pub address: String,
    pub pid: u32,
    /// Logical position and size, as the compositor sees them.
    pub at: (i64, i64),
    pub size: (u32, u32),
    pub floating: bool,
    /// Hyprland's `pin` dispatcher toggles, so the current state has to be read
    /// before asking for it or a second apply would unpin the window.
    pub pinned: bool,
    pub fullscreen: i64,
    pub class: String,
}

pub struct Hyprland {
    socket: PathBuf,
    dialect: Dialect,
}

impl Hyprland {
    /// Connect to the running compositor. Returns an error with the reason when
    /// this is not a Hyprland session or the socket cannot be found.
    pub fn connect() -> Result<Self, String> {
        let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").map_err(|_| {
            "HYPRLAND_INSTANCE_SIGNATURE is not set (not a Hyprland session)".to_string()
        })?;

        let mut candidates = Vec::new();
        if let Ok(rt) = std::env::var("XDG_RUNTIME_DIR") {
            if !rt.is_empty() {
                candidates.push(PathBuf::from(format!("{rt}/hypr/{sig}/.socket.sock")));
            }
        }
        candidates.push(PathBuf::from(format!("/tmp/hypr/{sig}/.socket.sock")));

        let socket = candidates
            .iter()
            .find(|p| p.exists())
            .cloned()
            .ok_or_else(|| format!("no Hyprland IPC socket at {candidates:?}"))?;

        let mut hypr = Hyprland { socket, dialect: Dialect::Lua };
        hypr.dialect = hypr.detect_dialect()?;
        Ok(hypr)
    }

    pub fn dialect(&self) -> Dialect {
        self.dialect
    }

    fn detect_dialect(&self) -> Result<Dialect, String> {
        let version = self.json("j/version")?;
        let tag = version
            .get("tag")
            .and_then(|t| t.as_str())
            .or_else(|| version.get("version").and_then(|t| t.as_str()))
            .ok_or("j/version returned no version tag")?;
        let core = tag.trim_start_matches('v');
        let mut parts = core.split('.');
        let major = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        let minor = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
        Ok(if (major, minor) >= (0, 56) { Dialect::Lua } else { Dialect::Legacy })
    }

    fn request(&self, cmd: &str) -> Result<String, String> {
        let mut stream = UnixStream::connect(&self.socket)
            .map_err(|e| format!("connect {}: {e}", self.socket.display()))?;
        let _ = stream.set_read_timeout(Some(Duration::from_millis(1500)));
        stream
            .write_all(cmd.as_bytes())
            .map_err(|e| format!("write `{cmd}`: {e}"))?;

        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => buf.extend_from_slice(&chunk[..n]),
                // A read timeout means the reply is complete for commands the
                // compositor leaves the socket open for.
                Err(_) => break,
            }
        }
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }

    fn json(&self, cmd: &str) -> Result<Value, String> {
        let body = self.request(cmd)?;
        serde_json::from_str(&body)
            .map_err(|e| format!("`{cmd}` returned invalid JSON ({e}): {}", body.chars().take(120).collect::<String>()))
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>, String> {
        let value = self.json("j/monitors")?;
        let array = value.as_array().ok_or("j/monitors did not return an array")?;
        let mut out = Vec::with_capacity(array.len());
        for m in array {
            let scale = m
                .get("scale")
                .and_then(|s| s.as_f64())
                .filter(|s| *s > 0.0)
                .unwrap_or(1.0);
            let physical_w = m.get("width").and_then(|w| w.as_i64()).unwrap_or(0) as f64;
            let physical_h = m.get("height").and_then(|h| h.as_i64()).unwrap_or(0) as f64;
            let reserved: Vec<i64> = m
                .get("reserved")
                .and_then(|r| r.as_array())
                .map(|a| a.iter().map(|n| n.as_i64().unwrap_or(0)).collect())
                .unwrap_or_default();
            let inset = |i: usize| reserved.get(i).copied().unwrap_or(0);
            out.push(Monitor {
                name: m
                    .get("name")
                    .and_then(|n| n.as_str())
                    .unwrap_or("<unnamed>")
                    .to_string(),
                rect: Rect {
                    x: m.get("x").and_then(|x| x.as_i64()).unwrap_or(0),
                    y: m.get("y").and_then(|y| y.as_i64()).unwrap_or(0),
                    // Hyprland reports the monitor mode in physical pixels and
                    // the layout origin in logical pixels; convert to logical.
                    w: (physical_w / scale).round() as i64,
                    h: (physical_h / scale).round() as i64,
                },
                reserved: (inset(0), inset(1), inset(2), inset(3)),
                focused: m.get("focused").and_then(|f| f.as_bool()).unwrap_or(false),
                scale,
            });
        }
        Ok(out)
    }

    pub fn cursor(&self) -> Result<(i64, i64), String> {
        let value = self.json("j/cursorpos")?;
        let x = value.get("x").and_then(|v| v.as_i64()).ok_or("j/cursorpos is missing x")?;
        let y = value.get("y").and_then(|v| v.as_i64()).ok_or("j/cursorpos is missing y")?;
        Ok((x, y))
    }

    pub fn clients(&self) -> Result<Vec<Client>, String> {
        let value = self.json("j/clients")?;
        let array = value.as_array().ok_or("j/clients did not return an array")?;
        Ok(array
            .iter()
            .filter_map(|c| {
                let at = c.get("at")?.as_array()?;
                let size = c.get("size")?.as_array()?;
                Some(Client {
                    address: c.get("address")?.as_str()?.to_string(),
                    pid: c.get("pid")?.as_u64()? as u32,
                    at: (at.first()?.as_i64()?, at.get(1)?.as_i64()?),
                    size: (size.first()?.as_u64()? as u32, size.get(1)?.as_u64()? as u32),
                    floating: c.get("floating").and_then(|f| f.as_bool()).unwrap_or(false),
                    pinned: c.get("pinned").and_then(|f| f.as_bool()).unwrap_or(false),
                    fullscreen: c.get("fullscreen").and_then(|f| f.as_i64()).unwrap_or(0),
                    class: c.get("class").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                })
            })
            .collect())
    }

    /// The compositor-side window owned by `pid`.
    pub fn client_for_pid(&self, pid: u32) -> Result<Option<Client>, String> {
        Ok(self.clients()?.into_iter().find(|c| c.pid == pid))
    }

    /// Address and class of the focused window, for focus diagnostics and for
    /// handing focus back after the widget maps.
    pub fn active_window(&self) -> Option<(String, String)> {
        let value = self.json("j/activewindow").ok()?;
        let address = value.get("address").and_then(|a| a.as_str())?.to_string();
        if address.is_empty() {
            return None;
        }
        let class = value.get("class").and_then(|c| c.as_str()).unwrap_or("").to_string();
        Some((address, class))
    }

    pub fn active_class(&self) -> Option<String> {
        self.active_window().map(|(_, class)| class)
    }

    /// Give keyboard focus back to `address` (used to undo the focus that
    /// mapping the widget steals on Hyprland).
    pub fn focus(&self, address: &str) -> Result<(), String> {
        let addr = Self::checked_address(address)?;
        self.dispatch(
            &format!("hl.dsp.focus({{window='address:{addr}'}})"),
            &format!("focuswindow address:{addr}"),
        )
    }

    fn dispatch(&self, lua: &str, legacy: &str) -> Result<(), String> {
        let cmd = match self.dialect {
            Dialect::Lua => format!("dispatch {lua}"),
            Dialect::Legacy => format!("dispatch {legacy}"),
        };
        let reply = self.request(&cmd)?;
        let text = reply.trim();
        if text.is_empty() || text.starts_with("ok") {
            return Ok(());
        }
        Err(format!("compositor rejected `{cmd}`: {text}"))
    }

    fn checked_address(address: &str) -> Result<String, String> {
        let hex = address
            .strip_prefix("0x")
            .ok_or_else(|| format!("unexpected window address `{address}`"))?;
        if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(format!("unexpected window address `{address}`"));
        }
        Ok(address.to_string())
    }

    pub fn resize(&self, address: &str, width: u32, height: u32) -> Result<(), String> {
        let addr = Self::checked_address(address)?;
        self.dispatch(
            &format!("hl.dsp.window.resize({{x={width},y={height},window='address:{addr}'}})"),
            &format!("resizewindowpixel exact {width} {height},address:{addr}"),
        )
    }

    pub fn move_to(&self, address: &str, x: i64, y: i64) -> Result<(), String> {
        let addr = Self::checked_address(address)?;
        self.dispatch(
            &format!("hl.dsp.window.move({{x={x},y={y},window='address:{addr}'}})"),
            &format!("movewindowpixel exact {x} {y},address:{addr}"),
        )
    }

    pub fn set_floating(&self, address: &str) -> Result<(), String> {
        let addr = Self::checked_address(address)?;
        self.dispatch(
            &format!("hl.dsp.window.float({{action='enable',window='address:{addr}'}})"),
            &format!("setfloating address:{addr}"),
        )
    }

    /// Keep the floating window on every workspace at the same spot.
    ///
    /// This dispatcher *toggles*, so callers must check [`Client::pinned`]
    /// first; calling it twice puts the window back to unpinned.
    pub fn pin(&self, address: &str) -> Result<(), String> {
        let addr = Self::checked_address(address)?;
        self.dispatch(
            &format!("hl.dsp.window.pin({{window='address:{addr}'}})"),
            &format!("pin address:{addr}"),
        )
    }

    pub fn disable_fullscreen(&self, address: &str) -> Result<(), String> {
        let addr = Self::checked_address(address)?;
        self.dispatch(
            &format!("hl.dsp.window.fullscreen({{mode='fullscreen',action='unset',window='address:{addr}'}})"),
            &format!("fullscreenstate 0 0,address:{addr}"),
        )
    }

    /// Raise above other windows. Hyprland has no persistent "always on top"
    /// flag for clients, so this is re-issued whenever the widget is shown.
    pub fn raise(&self, address: &str) -> Result<(), String> {
        let addr = Self::checked_address(address)?;
        self.dispatch(
            &format!("hl.dsp.window.alter_zorder({{mode='top',window='address:{addr}'}})"),
            &format!("alterzorder top,address:{addr}"),
        )
    }
}
