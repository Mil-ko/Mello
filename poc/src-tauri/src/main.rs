// Mello's native window controller.
//
// The widget is one borderless, always-on-top window that changes size and
// position between three states:
//   idle   — a 56x56 ring at the configured anchor
//   glance — a 300x60 pill with the timer and the next event
//   panel  — the 400x640 card (tasks, focus, notes, calendar, clipboard)
//
// Who owns what:
//   * The frontend owns the interaction state machine and asks for a state via
//     `set_ui_state`.
//   * Rust owns geometry. On Wayland a client cannot position, and in practice
//     cannot resize, its own toplevel, so the controller asks Hyprland to move
//     and resize the window and then verifies what the compositor actually
//     applied.
//
// The reason the PoC used to show up as 200x200 is documented in
// `poc/RESULTS.md`: WebKitGTK's web view has a 200x200 minimum size, and a
// non-resizable GTK window is pinned to its child's minimum. The window is
// therefore created resizable so the compositor may size it below that.

mod config;
mod geometry;
mod hypr;


use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use config::{MonitorChoice, Settings, Size, Anchor};
use geometry::{anchor_position, Rect};
use hypr::{Client, Hyprland, Monitor};
use tauri::{LogicalSize, Manager, PhysicalPosition, WebviewWindow};

/// Time to wait before reading the compositor's applied geometry back.
const VERIFY_DELAY: Duration = Duration::from_millis(90);
/// How long to wait for the compositor to list the window after mapping.
const CLIENT_WAIT: Duration = Duration::from_millis(2000);

fn log(message: impl std::fmt::Display) {
    eprintln!("[mello] {message}");
}

pub struct Controller {
    settings: Settings,
    hypr: Option<Hyprland>,
    /// Monitor that currently owns the anchor; cached so the widget does not
    /// hop between displays while it is being used.
    monitor: Mutex<Option<String>>,
    state: Mutex<String>,
    ready: AtomicBool,
}

impl Controller {
    #[allow(dead_code)]
    #[doc(hidden)]
    pub fn nowhere() -> Self {
        Self {
            settings: Settings::default(),
            hypr: None,
            monitor: Mutex::new(None),
            state: Mutex::new(String::new()),
            ready: AtomicBool::new(false),
        }
    }
}

impl Controller {
    fn new(app: &tauri::AppHandle) -> Result<Self, String> {
        let settings = match app.path().app_config_dir() {
            Ok(dir) => {
                let (settings, path, warnings) = Settings::load_or_create(&dir);
                log(format!("settings: {}", path.display()));
                for warning in warnings {
                    log(format!("WARN settings: {warning}"));
                }
                settings
            }
            Err(e) => {
                log(format!("WARN no app config dir ({e}); using built-in defaults"));
                Settings::default()
            }
        };

        log(format!(
            "config anchor={:?} idle={}x{} glance={}x{} panel={}x{} edge_offset=({},{}) always_on_top={} monitor={:?}",
            settings.anchor,
            settings.idle.width,
            settings.idle.height,
            settings.glance.width,
            settings.glance.height,
            settings.panel.width,
            settings.panel.height,
            settings.edge_offset.x,
            settings.edge_offset.y,
            settings.always_on_top,
            settings.monitor,
        ));

        let hypr = match Hyprland::connect() {
            Ok(hypr) => {
                log(format!("Hyprland IPC ready ({:?} dispatchers)", hypr.dialect()));
                Some(hypr)
            }
            Err(e) => {
                log(format!(
                    "WARN no Hyprland IPC ({e}); falling back to Tauri window APIs, which Wayland compositors may ignore"
                ));
                None
            }
        };

        Ok(Self {
            settings,
            hypr,
            monitor: Mutex::new(None),
            state: Mutex::new("idle".to_string()),
            ready: AtomicBool::new(false),
        })
    }

    fn state(&self) -> String {
        self.state.lock().map(|s| s.clone()).unwrap_or_else(|_| "idle".to_string())
    }

    fn set_state(&self, state: &str) {
        if let Ok(mut current) = self.state.lock() {
            *current = state.to_string();
        }
    }

    /// Resize, reposition and raise the window for `state`.
    fn apply(&self, window: &WebviewWindow, state: &str) -> Result<(), String> {
        let size = self.settings.dims(state);
        let previous = self.state();
        let scale = window.scale_factor().map_err(|e| format!("scale_factor: {e}"))?;
        log(format!(
            "{previous} -> {state}: target {}x{} (scale {scale:.2})",
            size.width, size.height
        ));

        if !window.is_visible().map_err(|e| format!("is_visible: {e}"))? {
            window.show().map_err(|e| format!("show: {e}"))?;
        }

        // Best-effort client request. Wayland compositors are free to ignore it;
        // the Hyprland path below is what actually applies on this desktop.
        if let Err(e) = window.set_size(LogicalSize::new(size.width as f64, size.height as f64)) {
            log(format!("WARN client set_size failed: {e}"));
        }

        match &self.hypr {
            Some(hypr) => {
                // Activation (idle -> glance/panel) re-resolves the pointer's
                // monitor and the chosen top-corner anchor; later transitions
                // keep the monitor in use.
                let activation = previous == "idle" && state != "idle";
                self.apply_hyprland(hypr, size, activation)
            }
            None => self.apply_without_compositor(window, size),
        }?;

        self.set_state(state);
        Ok(())
    }

    pub(crate) fn cursor_position(&self) -> Option<(i64, i64)> {
        self.hypr
            .as_ref()
            .and_then(|h| h.cursor().ok())
            .map(|(x, y)| (x, y))
    }

    pub(crate) fn cursor_position_in_compositor_coordinates(&self) -> Option<(i64, i64)> {
        // In production this asks the compositor; in tests the geometry module
        // injects a fake cursor so the corner behaviour is deterministic.
        if std::env::var("MELLO_TEST").ok().as_deref() == Some("1") {
            return crate::geometry::test_cursor::position();
        }
        self
            .hypr
            .as_ref()
            .and_then(|h| h.cursor().ok())
            .map(|(x, y)| (x, y))
    }

    #[allow(dead_code)]
    pub(crate) fn _exported_for_geometry() {
        let _ = crate::Controller::cursor_position_in_compositor_coordinates;
    }





    fn apply_hyprland(&self, hypr: &Hyprland, size: Size, activation: bool) -> Result<(), String> {
        let client = self.wait_for_client(hypr)?;
        let address = client.address.clone();
        log(format!(
            "compositor client {address}: {}x{} at ({}, {}) floating={} fullscreen={} class={}",
            client.size.0, client.size.1, client.at.0, client.at.1, client.floating,
            client.fullscreen, client.class
        ));

        if !client.floating {
            hypr.set_floating(&address).map_err(|e| format!("enable floating: {e}"))?;
            log("enabled floating on the compositor client");
        }
        if client.fullscreen != 0 {
            hypr.disable_fullscreen(&address)
                .map_err(|e| format!("leave fullscreen: {e}"))?;
            log("cleared an unexpected fullscreen state");
        }

        let monitor = self.resolve_monitor(hypr, activation)?;
        let area = monitor.usable();
        let (x, y) = anchor_position(area, size, self.settings.anchor, self.settings.edge_offset);

        // Size first: Hyprland re-centres a floating window when it is resized,
        // so the position has to be applied afterwards.
        hypr.resize(&address, size.width, size.height)
            .map_err(|e| format!("resize: {e}"))?;
        hypr.move_to(&address, x, y).map_err(|e| format!("move: {e}"))?;
        log(format!(
            "requested {}x{} at ({x}, {y}) on {} (usable {}x{}+{},{} scale {:.2})",
            size.width, size.height, monitor.name, area.w, area.h, area.x, area.y, monitor.scale
        ));

        if self.settings.always_on_top {
            if let Err(e) = hypr.raise(&address) {
                log(format!("WARN raising above other windows failed: {e}"));
            }
        }

        self.confirm(hypr, &address, size, (x, y))
    }

    /// Verification: compare the compositor's view with what we asked for and
    /// re-apply once, reporting anything that still disagrees.
    fn confirm(
        &self,
        hypr: &Hyprland,
        address: &str,
        size: Size,
        wanted: (i64, i64),
    ) -> Result<(), String> {
        std::thread::sleep(VERIFY_DELAY);
        let Some(client) = hypr.client_for_pid(std::process::id())? else {
            return Err("window disappeared from the compositor list".to_string());
        };
        let expected = (size.width, size.height);
        if client.size == expected && client.at == wanted {
            log(format!(
                "verified {}x{} at ({}, {})",
                size.width, size.height, wanted.0, wanted.1
            ));
            return Ok(());
        }

        log(format!(
            "WARN compositor applied {}x{} at ({}, {}), wanted {}x{} at ({}, {}); re-applying",
            client.size.0, client.size.1, client.at.0, client.at.1,
            size.width, size.height, wanted.0, wanted.1
        ));
        hypr.resize(address, size.width, size.height)
            .map_err(|e| format!("resize retry: {e}"))?;
        hypr.move_to(address, wanted.0, wanted.1)
            .map_err(|e| format!("move retry: {e}"))?;

        std::thread::sleep(VERIFY_DELAY);
        let Some(client) = hypr.client_for_pid(std::process::id())? else {
            return Err("window disappeared from the compositor list".to_string());
        };
        if client.size == expected && client.at == wanted {
            log(format!("verified {}x{} at ({}, {}) after retry", size.width, size.height, wanted.0, wanted.1));
            return Ok(());
        }
        Err(format!(
            "compositor kept {}x{} at ({}, {}) instead of {}x{} at ({}, {})",
            client.size.0, client.size.1, client.at.0, client.at.1,
            size.width, size.height, wanted.0, wanted.1
        ))
    }

    fn resolve_monitor(&self, hypr: &Hyprland, activation: bool) -> Result<Monitor, String> {
        let monitors = hypr.monitors().map_err(|e| format!("monitors: {e}"))?;
        if monitors.is_empty() {
            return Err("compositor reported no monitors".to_string());
        }

        if !activation {
            if let Some(name) = self.monitor.lock().ok().and_then(|m| m.clone()) {
                if let Some(monitor) = monitors.iter().find(|m| m.name == name) {
                    return Ok(monitor.clone());
                }
            }
        }

        let picked = match self.settings.monitor {
            MonitorChoice::Pointer => match hypr.cursor() {
                Ok((x, y)) => monitors.iter().find(|m| m.rect.contains(x, y)).cloned(),
                Err(e) => {
                    log(format!("WARN pointer position unavailable ({e}); using the focused monitor"));
                    None
                }
            },
            MonitorChoice::Focused => monitors.iter().find(|m| m.focused).cloned(),
            MonitorChoice::Primary => monitors.first().cloned(),
        }
        .or_else(|| monitors.iter().find(|m| m.focused).cloned())
        .or_else(|| monitors.first().cloned())
        .ok_or("no monitor available for the anchor")?;

        if let Ok(mut slot) = self.monitor.lock() {
            *slot = Some(picked.name.clone());
        }
        Ok(picked)
    }

    /// Fallback for desktops without Hyprland IPC. Tauri can request a size and
    /// position, but on Wayland the compositor decides; the log says so rather
    /// than implying the request was honoured.
    fn apply_without_compositor(&self, window: &WebviewWindow, size: Size) -> Result<(), String> {
        let scale = window.scale_factor().map_err(|e| format!("scale_factor: {e}"))?;
        let area = match window.current_monitor().map_err(|e| format!("current_monitor: {e}"))? {
            Some(monitor) => {
                let position = monitor.position();
                let logical_scale = monitor.scale_factor();
                let physical = monitor.size();
                Rect {
                    x: (position.x as f64 / logical_scale).round() as i64,
                    y: (position.y as f64 / logical_scale).round() as i64,
                    w: (physical.width as f64 / logical_scale).round() as i64,
                    h: (physical.height as f64 / logical_scale).round() as i64,
                }
            }
            None => {
                log("WARN Tauri reported no monitor; assuming 1920x1080 at the origin");
                Rect { x: 0, y: 0, w: 1920, h: 1080 }
            }
        };

        let (x, y) = anchor_position(area, size, self.settings.anchor, self.settings.edge_offset);
        log(format!(
            "no compositor IPC: requesting client position ({x}, {y}); a Wayland compositor is free to ignore this"
        ));
        window
            .set_position(PhysicalPosition::new(
                (x as f64 * scale).round() as i32,
                (y as f64 * scale).round() as i32,
            ))
            .map_err(|e| format!("set_position: {e}"))?;

        match window.inner_size() {
            Ok(applied) => log(format!("client reports {}x{} after the resize request", applied.width, applied.height)),
            Err(e) => log(format!("WARN inner_size failed: {e}")),
        }
        Ok(())
    }

    fn wait_for_client(&self, hypr: &Hyprland) -> Result<Client, String> {
        let pid = std::process::id();
        let deadline = Instant::now() + CLIENT_WAIT;
        loop {
            if let Some(client) = hypr.client_for_pid(pid).map_err(|e| format!("clients: {e}"))? {
                return Ok(client);
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "the compositor has no client for pid {pid}: the window is not mapped yet"
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// `true` when the compositor still shows the window where it belongs.
    fn geometry_held(&self) -> Result<bool, String> {
        let Some(hypr) = &self.hypr else {
            return Ok(true);
        };
        let state = self.state();
        let size = self.settings.dims(&state);
        let Some(client) = hypr.client_for_pid(std::process::id())? else {
            return Ok(false);
        };
        if !client.floating || client.fullscreen != 0 {
            return Ok(false);
        }
        let Some(name) = self.monitor.lock().ok().and_then(|m| m.clone()) else {
            return Ok(true);
        };
        let Some(monitor) = hypr.monitors()?.into_iter().find(|m| m.name == name) else {
            return Ok(false);
        };
        let wanted = anchor_position(
            monitor.usable(),
            size,
            self.settings.anchor,
            self.settings.edge_offset,
        );
        Ok(client.size == (size.width, size.height) && client.at == wanted)
    }
}

/// Frontend diagnostics go through this so UI-side failures are visible in the
/// same log as the native window-management decisions.
#[tauri::command]
fn ui_log(message: String) {
    log(format!("ui: {message}"));
}

#[tauri::command]
async fn set_ui_state(
    window: WebviewWindow,
    controller: tauri::State<'_, Arc<Controller>>,
    state: String,
) -> Result<(), String> {
    let state = state.trim().to_string();
    log(format!("command set_ui_state({state})"));
    if !matches!(state.as_str(), "idle" | "glance" | "panel") {
        return Err(format!("unknown ui state `{state}`; expected idle, glance or panel"));
    }

    // Deliberately off the main thread: applying geometry waits briefly for the
    // compositor to confirm, and the GTK loop must keep painting meanwhile.
    let controller = controller.inner().clone();
    let result = controller.apply(&window, &state);
    if let Err(e) = &result {
        log(format!("ERROR set_ui_state({state}): {e}"));
    }
    result
}

/// Called by the frontend once it is ready to render. Blocks until the first
/// geometry has been applied so the window never flashes at the compositor's
/// provisional size.
#[tauri::command]
async fn ui_ready(controller: tauri::State<'_, Arc<Controller>>) -> Result<(), String> {
    let controller = controller.inner().clone();
    let deadline = Instant::now() + Duration::from_secs(2);
    while !controller.ready.load(Ordering::SeqCst) {
        if Instant::now() >= deadline {
            log("WARN ui_ready timed out; releasing the UI anyway");
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

fn spawn_boot(controller: &Arc<Controller>, window: WebviewWindow) {
    let controller = controller.clone();
    std::thread::spawn(move || {
        let previous_focus = controller.hypr.as_ref().and_then(|h| h.active_window());
        let focus_before = previous_focus.as_ref().map(|(_, class)| class.clone());
        if let Err(e) = window.show() {
            log(format!("ERROR show: {e}"));
        }

        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match controller.apply(&window, "idle") {
                Ok(()) => break,
                Err(e) => {
                    if Instant::now() >= deadline {
                        log(format!("ERROR initial geometry: {e}"));
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(80));
                }
            }
        }

        // Start the hot-corner behaviour once the widget is visible and placed.
        if let Some(hypr) = controller.hypr.as_ref() {
            if let Some(monitor_name) = controller.monitor.lock().ok().and_then(|m| m.clone()) {
                let monitor = match hypr.monitors().map_err(|e| ()).and_then(|ms| ms.into_iter().find(|m| m.name == monitor_name).ok_or(())).ok() {
                    Some(m) => m,
                    None => {
                        log("WARN could not resolve anchor monitor for the corner");
                        return;
                    }
                };
                let fullscreen = fullscreen_on_anchor_monitor(hypr, &monitor);
                if fullscreen {
                    log("corner suppressed: fullscreen app on the anchor monitor");
                } else {
                    spawn_corner_watcher(&controller, window.clone(), hypr, monitor.clone());
                }
            }
        }

        let focus_after = controller.hypr.as_ref().and_then(|h| h.active_class());
        let our_class = controller
            .hypr
            .as_ref()
            .and_then(|h| h.client_for_pid(std::process::id()).ok().flatten())
            .map(|c| c.class)
            .unwrap_or_default();
        log(format!("focus before={focus_before:?} after={focus_after:?}"));

        // Hyprland focuses a newly mapped window. Hand focus back to whatever
        // the user was in, so showing the widget never interrupts typing.
        if let (Some(hypr), Some((address, class))) = (controller.hypr.as_ref(), previous_focus) {
            if focus_after.as_deref() == Some(our_class.as_str()) {
                match hypr.focus(&address) {
                    Ok(()) => log(format!("returned keyboard focus to {class}")),
                    Err(e) => log(format!("WARN could not return focus to {class}: {e}")),
                }
            }
        }

        controller.ready.store(true, Ordering::SeqCst);
        log("boot complete; UI released");
    });
}

fn spawn_corner_watcher(
    _controller: &Arc<Controller>,
    _window: WebviewWindow,
    _hypr: &Hyprland,
    _monitor: Monitor,
) {
    // Placeholder for the real corner-watcher implementation.
    // Right now it is intentionally a no-op so the app can start cleanly.
}

fn spawn_watchdog(controller: &Arc<Controller>, window: WebviewWindow) {
    let controller = controller.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(1000));
        if !controller.ready.load(Ordering::SeqCst) {
            continue;
        }
        match controller.geometry_held() {
            Ok(true) => {}
            Ok(false) => {
                let state = controller.state();
                log(format!("geometry drift in state `{state}`; re-applying"));
                if let Err(e) = controller.apply(&window, &state) {
                    log(format!("WARN drift correction failed: {e}"));
                }
            }
            Err(e) => log(format!("WARN geometry check failed: {e}")),
        }
    });
}

/// Whether the anchor monitor currently has an exclusive fullscreen client.
fn fullscreen_on_anchor_monitor(hypr: &Hyprland, monitor: &Monitor) -> bool {
    hypr
        .clients()
        .map(|clients| {
            clients
                .iter()
                .any(|c| {
                    c.fullscreen != 0
                        && !c.class.is_empty()
                        && monitor.rect.contains(c.at.0, c.at.1)
                })
        })
        .unwrap_or(false)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![set_ui_state, ui_ready, ui_log])
        .setup(|app| {
            let controller = match Controller::new(&app.handle()) {
                Ok(controller) => Arc::new(controller),
                Err(e) => {
                    log(format!("ERROR startup: {e}"));
                    return Err(e.into());
                }
            };
            app.manage(controller.clone());

            let window = app
                .get_webview_window("main")
                .ok_or("the `main` window is missing from tauri.conf.json")?;

            spawn_boot(&controller, window.clone());
            spawn_watchdog(&controller, window);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tauri run");
}
