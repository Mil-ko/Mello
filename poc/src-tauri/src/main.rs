// Mello's native window controller & cross-platform desktop integration layer.
//
// The widget is ONE borderless, always-on-top, transparent Tauri window.
// It rests as a compact dynamic pill at the top-center of the desktop, expands
// into the ~500x240 Control Center panel on click, and hides to the system tray
// (without terminating) when dismissed via Power/Hide.

mod apps;
mod calendar;
mod config;
mod geometry;
#[cfg(target_os = "linux")]
mod hypr;
mod system;

use std::collections::HashMap;
use std::io::{Read, Write};
#[cfg(not(unix))]
use std::net::{TcpListener, TcpStream};
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use apps::{launch_app, list_apps, load_usage, toggle_pin, AppUsage, DesktopApp};
use calendar::{
    collect_due_reminders, current_local_date_time, load_events, parse_hhmm, save_events,
    send_desktop_notification, sort_events, validate_date, CalendarEvent, NewCalendarEvent,
};
use config::{Anchor, MonitorChoice, Point, Settings, Size};
use geometry::{adapt_size_to_area, anchor_position, around_logo, clamp_to_area, Rect};
#[cfg(target_os = "linux")]
use hypr::{Client, Hyprland, Monitor};
use serde::Deserialize;
use system::{
    run_speed_test as exec_speed_test, AudioState, CpuSampler, MediaState, RevenuePayload,
    RevenueState, SpeedTestResult, SystemStats,
};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow};

#[cfg(target_os = "linux")]
const VERIFY_DELAY: Duration = Duration::from_millis(90);
#[cfg(target_os = "linux")]
const CLIENT_WAIT: Duration = Duration::from_millis(2000);
const DRAG_POLL: Duration = Duration::from_millis(120);
const DRAG_SETTLE: Duration = Duration::from_millis(250);
const DRAG_WATCH: Duration = Duration::from_secs(10);

fn log(message: impl std::fmt::Display) {
    eprintln!("[mello] {message}");
}

#[cfg(unix)]
fn ipc_socket_path() -> PathBuf {
    if let Ok(rt) = std::env::var("XDG_RUNTIME_DIR") {
        if !rt.is_empty() {
            return PathBuf::from(rt).join("mello-poc.sock");
        }
    }
    std::env::temp_dir().join("mello-poc.sock")
}

#[cfg(not(unix))]
fn ipc_port_path() -> PathBuf {
    std::env::temp_dir().join("mello-poc.port")
}

fn cleanup_ipc_endpoint() {
    #[cfg(unix)]
    let _ = std::fs::remove_file(ipc_socket_path());
    #[cfg(not(unix))]
    let _ = std::fs::remove_file(ipc_port_path());
}

/// Try forwarding a CLI action (`--show`, `--toggle`, `--panel`, `--collapse`,
/// `--hide`) to an already running Mello instance.
fn try_forward_cli_action() -> Option<String> {
    let mut action: Option<String> = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--show" | "--panel" => action = Some("panel".to_string()),
            "--toggle" => action = Some("toggle".to_string()),
            "--collapse" => action = Some("collapsed".to_string()),
            "--hide" => action = Some("hidden".to_string()),
            _ => {}
        }
    }
    let cmd = action?;

    #[cfg(unix)]
    {
        let sock = ipc_socket_path();
        if let Ok(mut stream) = UnixStream::connect(&sock) {
            let _ = stream.write_all(cmd.as_bytes());
            let _ = stream.flush();
            std::process::exit(0);
        }
    }

    #[cfg(not(unix))]
    {
        if let Ok(raw) = std::fs::read_to_string(ipc_port_path()) {
            if let Ok(port) = raw.trim().parse::<u16>() {
                if let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) {
                    let _ = stream.write_all(cmd.as_bytes());
                    let _ = stream.flush();
                    std::process::exit(0);
                }
            }
        }
    }

    Some(cmd)
}

pub struct Controller {
    settings: Mutex<Settings>,
    config_dir: Option<PathBuf>,
    config_path: Option<PathBuf>,
    collapsed: AtomicBool,
    #[cfg(target_os = "linux")]
    hypr: Option<Hyprland>,
    monitor: Mutex<Option<String>>,
    position: Mutex<Option<Point>>,
    state: Mutex<String>,
    ready: AtomicBool,
    cpu_sampler: Mutex<CpuSampler>,
    events: Mutex<Vec<CalendarEvent>>,
    app_usage: Mutex<HashMap<String, AppUsage>>,
    #[cfg(target_os = "linux")]
    last_external_focus: Mutex<Option<(String, String)>>,
    #[cfg(target_os = "linux")]
    our_class: Mutex<Option<String>>,
}

impl Controller {
    fn new(app: &tauri::AppHandle, initial_override: Option<&str>) -> Self {
        let (settings, config_dir, config_path) = match app.path().app_config_dir() {
            Ok(dir) => {
                let (settings, path, warnings) = Settings::load_or_create(&dir);
                log(format!("settings: {}", path.display()));
                for warning in warnings {
                    log(format!("WARN settings: {warning}"));
                }
                (settings, Some(dir), Some(path))
            }
            Err(e) => {
                log(format!("WARN no app config dir ({e}); using built-in defaults"));
                (Settings::default(), None, None)
            }
        };

        let start_state = match initial_override {
            Some("panel") => "panel",
            _ => "collapsed",
        };
        let collapsed = AtomicBool::new(start_state != "panel");

        log(format!(
            "config v{} anchor={:?} idle={}x{} panel={}x{} edge_offset=({},{}) adaptive={} auto_collapse={} always_on_top={} monitor={:?}",
            settings.layout_version,
            settings.anchor,
            settings.idle.width,
            settings.idle.height,
            settings.panel.width,
            settings.panel.height,
            settings.edge_offset.x,
            settings.edge_offset.y,
            settings.adaptive_size,
            settings.auto_collapse,
            settings.always_on_top,
            settings.monitor,
        ));

        #[cfg(target_os = "linux")]
        let hypr = match Hyprland::connect() {
            Ok(hypr) => {
                log(format!("Hyprland IPC ready ({:?} dispatchers)", hypr.dialect()));
                Some(hypr)
            }
            Err(e) => {
                log(format!(
                    "WARN no Hyprland IPC ({e}); falling back to Tauri window APIs"
                ));
                None
            }
        };

        let initial_events = load_events(config_dir.as_deref());
        let initial_usage = load_usage(config_dir.as_deref());

        Self {
            position: Mutex::new(settings.position),
            settings: Mutex::new(settings),
            config_dir,
            config_path,
            collapsed,
            #[cfg(target_os = "linux")]
            hypr,
            monitor: Mutex::new(None),
            state: Mutex::new(start_state.to_string()),
            ready: AtomicBool::new(false),
            cpu_sampler: Mutex::new(CpuSampler::default()),
            events: Mutex::new(initial_events),
            app_usage: Mutex::new(initial_usage),
            #[cfg(target_os = "linux")]
            last_external_focus: Mutex::new(None),
            #[cfg(target_os = "linux")]
            our_class: Mutex::new(None),
        }
    }

    fn settings_snapshot(&self) -> Settings {
        self.settings
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    fn position(&self) -> Option<Point> {
        self.position.lock().ok().and_then(|p| *p)
    }

    fn state(&self) -> String {
        self.state.lock().map(|s| s.clone()).unwrap_or_else(|_| {
            if self.collapsed.load(Ordering::SeqCst) {
                "collapsed".to_string()
            } else {
                "panel".to_string()
            }
        })
    }

    fn set_state(&self, state: &str) {
        if let Ok(mut current) = self.state.lock() {
            *current = state.to_string();
        }
        let collapsed = state != "panel";
        self.collapsed.store(collapsed, Ordering::SeqCst);
        self.persist();
    }

    fn persist(&self) {
        let Some(path) = &self.config_path else {
            return;
        };
        let mut settings = self.settings_snapshot();
        settings.collapsed = self.collapsed.load(Ordering::SeqCst);
        settings.position = self.position();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        match serde_json::to_string_pretty(&settings) {
            Ok(text) => {
                if let Err(e) = std::fs::write(path, format!("{text}\n")) {
                    log(format!("WARN could not persist state: {e}"));
                }
            }
            Err(e) => log(format!("WARN could not serialise state: {e}")),
        }
    }

    #[cfg(target_os = "linux")]
    fn record_external_focus(&self, active: Option<(String, String)>) {
        let Some((addr, class)) = active else {
            return;
        };
        let is_ours = self
            .our_class
            .lock()
            .ok()
            .and_then(|c| c.clone())
            .is_some_and(|ours| ours == class);
        if is_ours || class == "mello-poc" || class == "Mello" {
            return;
        }
        if let Ok(mut slot) = self.last_external_focus.lock() {
            *slot = Some((addr, class));
        }
    }

    #[cfg(target_os = "linux")]
    fn return_external_focus(&self, hypr: &Hyprland) {
        let our_class = self
            .our_class
            .lock()
            .ok()
            .and_then(|c| c.clone())
            .or_else(|| {
                hypr.client_for_pid(std::process::id())
                    .ok()
                    .flatten()
                    .map(|c| c.class)
            });
        let focus_after = hypr.active_class();
        if let (Some(ours), Some(after)) = (our_class.as_deref(), focus_after.as_deref()) {
            if after == ours {
                if let Some((address, class)) =
                    self.last_external_focus.lock().ok().and_then(|s| s.clone())
                {
                    match hypr.focus(&address) {
                        Ok(()) => log(format!("returned keyboard focus to {class}")),
                        Err(e) => log(format!("WARN could not return focus to {class}: {e}")),
                    }
                }
            }
        }
    }

    fn apply(&self, window: &WebviewWindow, state: &str) -> Result<(), String> {
        if state == "hidden" {
            self.set_state("hidden");
            if let Err(e) = window.hide() {
                return Err(format!("hide: {e}"));
            }
            #[cfg(target_os = "linux")]
            if let Some(hypr) = &self.hypr {
                self.return_external_focus(hypr);
            }
            let _ = window.emit("mello-state-changed", "hidden");
            log("window hidden to tray");
            return Ok(());
        }

        let settings = self.settings_snapshot();
        let base_size = settings.dims(state);
        #[cfg(target_os = "linux")]
        let previous = self.state();

        #[cfg(target_os = "linux")]
        if let Some(hypr) = &self.hypr {
            if self.ready.load(Ordering::SeqCst) && state == "panel" {
                self.record_external_focus(hypr.active_window());
            }
        }

        if !window.is_visible().map_err(|e| format!("is_visible: {e}"))? {
            window.show().map_err(|e| format!("show: {e}"))?;
        }

        #[cfg(target_os = "linux")]
        {
            match &self.hypr {
                Some(hypr) => {
                    let activation = previous == "hidden" || previous == "idle";
                    self.apply_hyprland(window, hypr, &settings, base_size, state, activation)?;
                    if self.ready.load(Ordering::SeqCst) && state == "collapsed" {
                        self.return_external_focus(hypr);
                    }
                    Ok(())
                }
                None => self.apply_without_compositor(window, &settings, base_size, state),
            }?;
        }

        #[cfg(not(target_os = "linux"))]
        {
            self.apply_without_compositor(window, &settings, base_size, state)?;
        }

        self.set_state(state);
        let _ = window.emit("mello-state-changed", state);
        Ok(())
    }

    fn desired_position(
        &self,
        settings: &Settings,
        area: Rect,
        size: Size,
        state: &str,
    ) -> (i64, i64) {
        match self.position() {
            Some(logo) if state == "collapsed" => clamp_to_area(area, size, logo.x, logo.y),
            Some(logo) => around_logo(area, (logo.x, logo.y), settings.idle, size),
            None => anchor_position(area, size, settings.anchor, settings.edge_offset),
        }
    }

    #[cfg(target_os = "linux")]
    fn apply_hyprland(
        &self,
        window: &WebviewWindow,
        hypr: &Hyprland,
        settings: &Settings,
        base_size: Size,
        state: &str,
        activation: bool,
    ) -> Result<(), String> {
        let client = self.wait_for_client(hypr)?;
        if let Ok(mut slot) = self.our_class.lock() {
            if slot.is_none() && !client.class.is_empty() {
                *slot = Some(client.class.clone());
            }
        }
        let address = client.address.clone();

        if !client.floating {
            hypr.set_floating(&address)
                .map_err(|e| format!("enable floating: {e}"))?;
        }
        if client.fullscreen != 0 {
            hypr.disable_fullscreen(&address)
                .map_err(|e| format!("leave fullscreen: {e}"))?;
        }

        let monitor = self.resolve_monitor(hypr, settings, activation)?;
        let area = monitor.usable();
        let size = adapt_size_to_area(area, base_size, settings.adaptive_size, state == "panel");
        let (x, y) = self.desired_position(settings, area, size, state);

        if let Err(e) = window.set_size(LogicalSize::new(size.width as f64, size.height as f64)) {
            log(format!("WARN client set_size failed: {e}"));
        }

        if client.size != (size.width, size.height) {
            hypr.resize(&address, size.width, size.height)
                .map_err(|e| format!("resize: {e}"))?;
        }
        hypr.move_to(&address, x, y)
            .map_err(|e| format!("move: {e}"))?;
        log(format!(
            "{state}: {}x{} at ({x}, {y}) on {} (usable {}x{}+{},{} scale {:.2})",
            size.width, size.height, monitor.name, area.w, area.h, area.x, area.y, monitor.scale
        ));

        if settings.always_visible && !client.pinned {
            if let Err(e) = hypr.pin(&address) {
                log(format!("WARN pinning the window failed: {e}"));
            }
        }

        if settings.always_on_top {
            if let Err(e) = hypr.raise(&address) {
                log(format!("WARN raising above other windows failed: {e}"));
            }
        }

        self.confirm(hypr, &address, size, (x, y))
    }

    #[cfg(target_os = "linux")]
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
        let size_close =
            client.size.0.abs_diff(expected.0) <= 1 && client.size.1.abs_diff(expected.1) <= 1;
        let at_close =
            client.at.0.abs_diff(wanted.0) <= 1 && client.at.1.abs_diff(wanted.1) <= 1;
        if size_close && at_close {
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
        let size_close =
            client.size.0.abs_diff(expected.0) <= 1 && client.size.1.abs_diff(expected.1) <= 1;
        let at_close =
            client.at.0.abs_diff(wanted.0) <= 1 && client.at.1.abs_diff(wanted.1) <= 1;
        if size_close && at_close {
            return Ok(());
        }
        Err(format!(
            "compositor kept {}x{} at ({}, {}) instead of {}x{} at ({}, {})",
            client.size.0, client.size.1, client.at.0, client.at.1,
            size.width, size.height, wanted.0, wanted.1
        ))
    }

    #[cfg(target_os = "linux")]
    fn resolve_monitor(
        &self,
        hypr: &Hyprland,
        settings: &Settings,
        activation: bool,
    ) -> Result<Monitor, String> {
        let monitors = hypr.monitors().map_err(|e| format!("monitors: {e}"))?;
        if monitors.is_empty() {
            return Err("compositor reported no monitors".to_string());
        }

        if let Some(logo) = self.position() {
            if let Some(monitor) = monitors.iter().find(|m| m.rect.contains(logo.x, logo.y)) {
                if let Ok(mut slot) = self.monitor.lock() {
                    *slot = Some(monitor.name.clone());
                }
                return Ok(monitor.clone());
            }
        }

        if !activation {
            if let Some(name) = self.monitor.lock().ok().and_then(|m| m.clone()) {
                if let Some(monitor) = monitors.iter().find(|m| m.name == name) {
                    return Ok(monitor.clone());
                }
            }
        }

        let picked = match settings.monitor {
            MonitorChoice::Pointer => match hypr.cursor() {
                Ok((x, y)) => monitors.iter().find(|m| m.rect.contains(x, y)).cloned(),
                Err(e) => {
                    log(format!(
                        "WARN pointer position unavailable ({e}); using focused monitor"
                    ));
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

    fn apply_without_compositor(
        &self,
        window: &WebviewWindow,
        settings: &Settings,
        base_size: Size,
        state: &str,
    ) -> Result<(), String> {
        let monitor = match settings.monitor {
            MonitorChoice::Primary => window
                .primary_monitor()
                .map_err(|e| format!("primary_monitor: {e}"))?
                .or_else(|| window.current_monitor().ok().flatten()),
            _ => window
                .current_monitor()
                .map_err(|e| format!("current_monitor: {e}"))?
                .or_else(|| window.primary_monitor().ok().flatten()),
        };

        let (area, scale) = match monitor {
            Some(monitor) => {
                let position = monitor.position();
                let logical_scale = monitor.scale_factor();
                let physical = monitor.size();
                (
                    Rect {
                        x: (position.x as f64 / logical_scale).round() as i64,
                        y: (position.y as f64 / logical_scale).round() as i64,
                        w: (physical.width as f64 / logical_scale).round() as i64,
                        h: (physical.height as f64 / logical_scale).round() as i64,
                    },
                    logical_scale,
                )
            }
            None => (
                Rect {
                    x: 0,
                    y: 0,
                    w: 1920,
                    h: 1080,
                },
                window.scale_factor().unwrap_or(1.0),
            ),
        };

        let _ = window.set_always_on_top(settings.always_on_top);
        let _ = window.set_skip_taskbar(true);

        let size = adapt_size_to_area(area, base_size, settings.adaptive_size, state == "panel");
        if let Err(e) = window.set_size(LogicalSize::new(size.width as f64, size.height as f64)) {
            log(format!("WARN client set_size failed: {e}"));
        }
        let (x, y) = self.desired_position(settings, area, size, state);
        window
            .set_position(PhysicalPosition::new(
                (x as f64 * scale).round() as i32,
                (y as f64 * scale).round() as i32,
            ))
            .map_err(|e| format!("set_position: {e}"))?;
        Ok(())
    }

    fn watch_drag(&self, window: WebviewWindow) {
        #[cfg(target_os = "linux")]
        if let Some(hypr) = &self.hypr {
            self.watch_drag_hyprland(hypr);
            return;
        }

        let idle = self.settings_snapshot().idle;
        let scale = window.scale_factor().unwrap_or(1.0).max(0.5);
        let Ok(start_phys) = window.outer_position() else {
            return;
        };
        let start = (
            (start_phys.x as f64 / scale).round() as i64,
            (start_phys.y as f64 / scale).round() as i64,
        );

        let deadline = Instant::now() + DRAG_WATCH;
        let mut last = start;
        let mut moved = false;
        let mut stable_since = Instant::now();
        loop {
            std::thread::sleep(DRAG_POLL);
            if Instant::now() >= deadline {
                break;
            }
            if let Ok(sz) = window.outer_size() {
                let lw = (sz.width as f64 / scale).round() as u32;
                let lh = (sz.height as f64 / scale).round() as u32;
                if lw.abs_diff(idle.width) > 4 || lh.abs_diff(idle.height) > 4 {
                    return;
                }
            }
            let Ok(pos) = window.outer_position() else {
                return;
            };
            let at = (
                (pos.x as f64 / scale).round() as i64,
                (pos.y as f64 / scale).round() as i64,
            );
            if at != last {
                last = at;
                stable_since = Instant::now();
            }
            if at != start {
                moved = true;
            }
            if moved && stable_since.elapsed() >= DRAG_SETTLE {
                break;
            }
        }

        if !moved {
            return;
        }
        let at = last;
        if self.position().map(|p| (p.x, p.y)) == Some(at) {
            return;
        }
        if let Ok(mut slot) = self.position.lock() {
            *slot = Some(Point { x: at.0, y: at.1 });
        }
        if let Ok(mut slot) = self.monitor.lock() {
            *slot = None;
        }
        self.persist();
        log(format!("pill dropped at ({}, {}); saved", at.0, at.1));
    }

    #[cfg(target_os = "linux")]
    fn watch_drag_hyprland(&self, hypr: &Hyprland) {
        let idle = self.settings_snapshot().idle;
        let pid = std::process::id();
        let start = match hypr.client_for_pid(pid) {
            Ok(Some(client)) => client.at,
            _ => return,
        };

        let deadline = Instant::now() + DRAG_WATCH;
        let mut last = start;
        let mut moved = false;
        let mut stable_since = Instant::now();
        loop {
            std::thread::sleep(DRAG_POLL);
            if Instant::now() >= deadline {
                break;
            }
            let at = match hypr.client_for_pid(pid) {
                Ok(Some(client)) => {
                    if client.size.0.abs_diff(idle.width) > 2
                        || client.size.1.abs_diff(idle.height) > 2
                    {
                        return;
                    }
                    client.at
                }
                Ok(None) => continue,
                Err(_) => return,
            };
            if at != last {
                last = at;
                stable_since = Instant::now();
            }
            if at != start {
                moved = true;
            }
            if moved && stable_since.elapsed() >= DRAG_SETTLE {
                break;
            }
        }

        if !moved {
            return;
        }
        let at = last;
        if self.position().map(|p| (p.x, p.y)) == Some(at) {
            return;
        }
        if let Ok(mut slot) = self.position.lock() {
            *slot = Some(Point { x: at.0, y: at.1 });
        }
        if let Ok(mut slot) = self.monitor.lock() {
            *slot = None;
        }
        self.persist();
        log(format!("pill dropped at ({}, {}); saved", at.0, at.1));
    }

    #[cfg(target_os = "linux")]
    fn wait_for_client(&self, hypr: &Hyprland) -> Result<Client, String> {
        let pid = std::process::id();
        let deadline = Instant::now() + CLIENT_WAIT;
        loop {
            if let Some(client) = hypr.client_for_pid(pid).map_err(|e| format!("clients: {e}"))? {
                return Ok(client);
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "the compositor has no client for pid {pid}: window not mapped yet"
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

// ---------- Tauri Window & Settings Commands ----------

#[tauri::command]
async fn set_ui_state(
    window: WebviewWindow,
    controller: tauri::State<'_, Arc<Controller>>,
    state: String,
) -> Result<(), String> {
    let state = state.trim().to_string();
    if !matches!(state.as_str(), "idle" | "glance" | "panel" | "collapsed" | "hidden") {
        return Err(format!("unknown ui state `{state}`"));
    }
    if controller.ready.load(Ordering::SeqCst) && controller.state() == state {
        return Ok(());
    }
    let controller = controller.inner().clone();
    controller.apply(&window, &state)
}

#[tauri::command]
async fn hide_window(
    window: WebviewWindow,
    controller: tauri::State<'_, Arc<Controller>>,
) -> Result<(), String> {
    controller.apply(&window, "hidden")
}

#[tauri::command]
async fn show_window(
    window: WebviewWindow,
    controller: tauri::State<'_, Arc<Controller>>,
    state: Option<String>,
) -> Result<(), String> {
    let target = state
        .as_deref()
        .filter(|s| matches!(*s, "panel" | "collapsed"))
        .unwrap_or("panel");
    controller.apply(&window, target)
}

#[tauri::command]
async fn reset_position(
    window: WebviewWindow,
    controller: tauri::State<'_, Arc<Controller>>,
) -> Result<(), String> {
    if let Ok(mut pos) = controller.position.lock() {
        *pos = None;
    }
    if let Ok(mut s) = controller.settings.lock() {
        s.anchor = Anchor::TopCenter;
    }
    controller.persist();
    let current = controller.state();
    let target = if current == "hidden" { "panel" } else { current.as_str() };
    controller.apply(&window, target)
}

#[tauri::command]
async fn start_drag(
    window: WebviewWindow,
    controller: tauri::State<'_, Arc<Controller>>,
) -> Result<(), String> {
    if controller.state() != "collapsed" {
        return Err("only the collapsed pill can be dragged".to_string());
    }
    window
        .start_dragging()
        .map_err(|e| format!("start_dragging: {e}"))?;
    let controller = controller.inner().clone();
    std::thread::spawn(move || controller.watch_drag(window));
    Ok(())
}

#[tauri::command]
async fn get_ui_state(controller: tauri::State<'_, Arc<Controller>>) -> Result<String, String> {
    Ok(controller.state())
}

#[tauri::command]
async fn ui_ready(controller: tauri::State<'_, Arc<Controller>>) -> Result<(), String> {
    let controller = controller.inner().clone();
    let deadline = Instant::now() + Duration::from_secs(2);
    while !controller.ready.load(Ordering::SeqCst) {
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[tauri::command]
async fn get_settings(controller: tauri::State<'_, Arc<Controller>>) -> Result<Settings, String> {
    Ok(controller.settings_snapshot())
}

#[derive(Debug, Deserialize)]
struct SettingsPatch {
    panel_width: Option<u32>,
    panel_height: Option<u32>,
    top_margin: Option<i64>,
    adaptive_size: Option<bool>,
    auto_collapse: Option<bool>,
    always_on_top: Option<bool>,
    weather_city: Option<String>,
    use_24h: Option<bool>,
    revenue_source: Option<String>,
    theme: Option<String>,
    accent_color: Option<String>,
}

#[tauri::command]
async fn update_settings(
    window: WebviewWindow,
    controller: tauri::State<'_, Arc<Controller>>,
    patch: SettingsPatch,
) -> Result<Settings, String> {
    let updated = {
        let mut s = controller
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        if let Some(w) = patch.panel_width {
            s.panel.width = w;
        }
        if let Some(h) = patch.panel_height {
            s.panel.height = h;
        }
        if let Some(y) = patch.top_margin {
            s.edge_offset.y = y;
        }
        if let Some(v) = patch.adaptive_size {
            s.adaptive_size = v;
        }
        if let Some(v) = patch.auto_collapse {
            s.auto_collapse = v;
        }
        if let Some(v) = patch.always_on_top {
            s.always_on_top = v;
        }
        if let Some(city) = patch.weather_city {
            s.weather_city = city;
        }
        if let Some(v) = patch.use_24h {
            s.use_24h = v;
        }
        if let Some(src) = patch.revenue_source {
            let trimmed = src.trim().to_string();
            s.revenue_source = if trimmed.is_empty() { None } else { Some(trimmed) };
        }
        if let Some(theme) = patch.theme {
            s.theme = theme;
        }
        if let Some(accent) = patch.accent_color {
            let trimmed = accent.trim().to_string();
            s.accent_color = if trimmed.is_empty() { None } else { Some(trimmed) };
        }
        s.sanitise();
        s.clone()
    };
    controller.persist();

    let cur = controller.state();
    if cur == "panel" || cur == "collapsed" {
        let _ = controller.apply(&window, &cur);
    }
    Ok(updated)
}

// ---------- Native Linux Module Commands ----------

#[tauri::command]
async fn get_system_stats(
    controller: tauri::State<'_, Arc<Controller>>,
) -> Result<SystemStats, String> {
    Ok(system::read_system_stats(&controller.cpu_sampler))
}

#[tauri::command]
async fn get_audio_state() -> Result<AudioState, String> {
    Ok(system::get_audio_state())
}

#[tauri::command]
async fn set_audio_master(percent: u32) -> Result<(), String> {
    system::set_master_volume(percent)
}

#[tauri::command]
async fn set_audio_mute(muted: bool) -> Result<(), String> {
    system::set_master_mute(muted)
}

#[tauri::command]
async fn set_audio_sink(name: String) -> Result<(), String> {
    system::set_default_sink(&name)
}

#[tauri::command]
async fn set_mic_volume(percent: u32) -> Result<(), String> {
    system::set_mic_volume(percent)
}

#[tauri::command]
async fn set_mic_mute(muted: bool) -> Result<(), String> {
    system::set_mic_mute(muted)
}

#[tauri::command]
async fn set_app_volume(index: u32, percent: u32) -> Result<(), String> {
    system::set_app_volume(index, percent)
}

#[tauri::command]
async fn set_app_mute(index: u32, muted: bool) -> Result<(), String> {
    system::set_app_mute(index, muted)
}

#[tauri::command]
async fn get_media_state() -> Result<MediaState, String> {
    Ok(system::get_media_state())
}

#[tauri::command]
async fn media_control(
    service: Option<String>,
    action: String,
    volume: Option<u32>,
) -> Result<(), String> {
    system::media_control(service.as_deref(), &action, volume)
}

#[tauri::command]
async fn read_system_clipboard() -> Result<Option<String>, String> {
    Ok(system::read_system_clipboard())
}

#[tauri::command]
async fn write_system_clipboard(text: String) -> Result<(), String> {
    system::write_system_clipboard(&text)
}

#[tauri::command]
async fn load_revenue_source(
    controller: tauri::State<'_, Arc<Controller>>,
) -> Result<RevenueState, String> {
    let settings = controller.settings_snapshot();
    Ok(system::load_revenue_state(
        settings.revenue_source.as_deref(),
        controller.config_dir.as_deref(),
    ))
}

#[tauri::command]
async fn save_revenue_source(
    controller: tauri::State<'_, Arc<Controller>>,
    payload: RevenuePayload,
) -> Result<RevenueState, String> {
    let settings = controller.settings_snapshot();
    system::save_revenue_sample(
        settings.revenue_source.as_deref(),
        controller.config_dir.as_deref(),
        payload,
    )
}

// ---------- Calendar Scheduling & Reminder Commands ----------

#[tauri::command]
async fn list_calendar_events(
    controller: tauri::State<'_, Arc<Controller>>,
) -> Result<Vec<CalendarEvent>, String> {
    let list = controller
        .events
        .lock()
        .map_err(|_| "calendar lock poisoned".to_string())?;
    Ok(list.clone())
}

#[tauri::command]
async fn add_calendar_event(
    controller: tauri::State<'_, Arc<Controller>>,
    event: NewCalendarEvent,
) -> Result<Vec<CalendarEvent>, String> {
    let title = event.title.trim().to_string();
    if title.is_empty() {
        return Err("event title is required".to_string());
    }
    if !validate_date(&event.date) {
        return Err("invalid date format (expected YYYY-MM-DD)".to_string());
    }
    if parse_hhmm(&event.time).is_none() {
        return Err("invalid time format (expected HH:MM)".to_string());
    }

    let id = format!(
        "ev-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );
    let item = CalendarEvent {
        id,
        date: event.date,
        time: event.time.trim().to_string(),
        title,
        notes: event.notes.trim().to_string(),
        remind: event.remind,
        remind_before_min: event.remind_before_min,
        reminded: false,
    };

    let snapshot = {
        let mut list = controller
            .events
            .lock()
            .map_err(|_| "calendar lock poisoned".to_string())?;
        list.push(item);
        sort_events(&mut list);
        save_events(controller.config_dir.as_deref(), &list)?;
        list.clone()
    };
    Ok(snapshot)
}

#[tauri::command]
async fn delete_calendar_event(
    controller: tauri::State<'_, Arc<Controller>>,
    id: String,
) -> Result<Vec<CalendarEvent>, String> {
    let mut list = controller
        .events
        .lock()
        .map_err(|_| "calendar lock poisoned".to_string())?;
    list.retain(|e| e.id != id);
    save_events(controller.config_dir.as_deref(), &list)?;
    Ok(list.clone())
}

#[tauri::command]
async fn toggle_calendar_remind(
    controller: tauri::State<'_, Arc<Controller>>,
    id: String,
) -> Result<Vec<CalendarEvent>, String> {
    let mut list = controller
        .events
        .lock()
        .map_err(|_| "calendar lock poisoned".to_string())?;
    if let Some(ev) = list.iter_mut().find(|e| e.id == id) {
        ev.remind = !ev.remind;
        if ev.remind {
            ev.reminded = false;
        }
        save_events(controller.config_dir.as_deref(), &list)?;
    }
    Ok(list.clone())
}

#[tauri::command]
async fn run_speed_test(ping_only: Option<bool>) -> Result<SpeedTestResult, String> {
    let ping = ping_only.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || exec_speed_test(ping))
        .await
        .map_err(|e| format!("speed test task failed: {e}"))
}

fn running_window_classes(controller: &Controller) -> Vec<String> {
    #[cfg(target_os = "linux")]
    {
        let Some(hypr) = &controller.hypr else {
            return Vec::new();
        };
        return hypr
            .clients()
            .unwrap_or_default()
            .into_iter()
            .map(|c| c.class)
            .filter(|c| !c.is_empty())
            .collect();
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = controller;
        apps::running_process_names()
    }
}

#[tauri::command]
async fn list_frequent_apps(
    controller: tauri::State<'_, Arc<Controller>>,
) -> Result<Vec<DesktopApp>, String> {
    let usage = controller
        .app_usage
        .lock()
        .map_err(|_| "app usage lock poisoned".to_string())?
        .clone();
    let running = running_window_classes(&controller);
    Ok(list_apps(&usage, &running))
}

#[tauri::command]
async fn launch_desktop_app(
    controller: tauri::State<'_, Arc<Controller>>,
    id: String,
) -> Result<Vec<DesktopApp>, String> {
    let mut usage = controller
        .app_usage
        .lock()
        .map_err(|_| "app usage lock poisoned".to_string())?;
    launch_app(&id, &mut usage, controller.config_dir.as_deref())?;
    let snapshot = usage.clone();
    drop(usage);
    let running = running_window_classes(&controller);
    Ok(list_apps(&snapshot, &running))
}

#[tauri::command]
async fn toggle_pin_desktop_app(
    controller: tauri::State<'_, Arc<Controller>>,
    id: String,
) -> Result<Vec<DesktopApp>, String> {
    let mut usage = controller
        .app_usage
        .lock()
        .map_err(|_| "app usage lock poisoned".to_string())?;
    toggle_pin(&id, &mut usage, controller.config_dir.as_deref());
    let snapshot = usage.clone();
    drop(usage);
    let running = running_window_classes(&controller);
    Ok(list_apps(&snapshot, &running))
}

// ---------- Boot, Tray & Reopen IPC ----------

fn build_tray_icon() -> Image<'static> {
    let size = 24usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = x as f32 - 11.5;
            let dy = y as f32 - 11.5;
            let r = (dx * dx + dy * dy).sqrt();
            if r <= 10.5 {
                if (4.2..=6.8).contains(&r) {
                    rgba[idx] = 10;
                    rgba[idx + 1] = 132;
                    rgba[idx + 2] = 255;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 18;
                    rgba[idx + 1] = 20;
                    rgba[idx + 2] = 26;
                    rgba[idx + 3] = 255;
                }
            }
        }
    }
    Image::new_owned(rgba, size as u32, size as u32)
}

fn setup_tray(app: &tauri::AppHandle, controller: &Arc<Controller>, window: &WebviewWindow) {
    let Ok(open_i) = MenuItem::with_id(app, "open", "Open Control Center", true, None::<&str>)
    else {
        return;
    };
    let Ok(collapse_i) = MenuItem::with_id(app, "collapse", "Collapse to Pill", true, None::<&str>)
    else {
        return;
    };
    let Ok(hide_i) = MenuItem::with_id(app, "hide", "Hide Window", true, None::<&str>) else {
        return;
    };
    let Ok(reset_i) = MenuItem::with_id(app, "reset", "Reset to Top-Center", true, None::<&str>)
    else {
        return;
    };
    let Ok(quit_i) = MenuItem::with_id(app, "quit", "Quit Mello", true, None::<&str>) else {
        return;
    };

    let Ok(menu) = Menu::with_items(app, &[&open_i, &collapse_i, &hide_i, &reset_i, &quit_i])
    else {
        return;
    };

    let ctrl_menu = controller.clone();
    let win_menu = window.clone();
    let ctrl_click = controller.clone();
    let win_click = window.clone();

    if let Err(e) = TrayIconBuilder::new()
        .icon(build_tray_icon())
        .tooltip("Mello Control Center")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app_handle, event| match event.id.as_ref() {
            "open" => {
                let _ = ctrl_menu.apply(&win_menu, "panel");
            }
            "collapse" => {
                let _ = ctrl_menu.apply(&win_menu, "collapsed");
            }
            "hide" => {
                let _ = ctrl_menu.apply(&win_menu, "hidden");
            }
            "reset" => {
                if let Ok(mut pos) = ctrl_menu.position.lock() {
                    *pos = None;
                }
                ctrl_menu.persist();
                let _ = ctrl_menu.apply(&win_menu, "panel");
            }
            "quit" => {
                cleanup_ipc_endpoint();
                app_handle.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(move |_tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let cur = ctrl_click.state();
                let next = if cur == "panel" { "collapsed" } else { "panel" };
                let _ = ctrl_click.apply(&win_click, next);
            }
        })
        .build(app)
    {
        log(format!("WARN tray icon unavailable: {e}"));
    }
}

fn handle_ipc_command(cmd: &str, controller: &Arc<Controller>, window: &WebviewWindow) {
    let target = match cmd.trim() {
        "panel" | "show" => Some("panel"),
        "collapsed" => Some("collapsed"),
        "hidden" => Some("hidden"),
        "toggle" => {
            let cur = controller.state();
            Some(if cur == "panel" { "collapsed" } else { "panel" })
        }
        _ => None,
    };
    if let Some(next) = target {
        let _ = controller.apply(window, next);
    }
}

fn spawn_ipc_listener(controller: &Arc<Controller>, window: WebviewWindow) {
    let controller = controller.clone();
    std::thread::spawn(move || {
        #[cfg(unix)]
        {
            let sock = ipc_socket_path();
            let _ = std::fs::remove_file(&sock);
            let Ok(listener) = UnixListener::bind(&sock) else {
                log(format!("WARN could not bind IPC socket {}", sock.display()));
                return;
            };
            for stream in listener.incoming().flatten() {
                let mut s = stream;
                let mut buf = String::new();
                if s.read_to_string(&mut buf).is_ok() {
                    handle_ipc_command(&buf, &controller, &window);
                }
            }
        }

        #[cfg(not(unix))]
        {
            let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else {
                log("WARN could not bind local IPC listener");
                return;
            };
            if let Ok(addr) = listener.local_addr() {
                let _ = std::fs::write(ipc_port_path(), addr.port().to_string());
            }
            for stream in listener.incoming().flatten() {
                let mut s = stream;
                let mut buf = String::new();
                if s.read_to_string(&mut buf).is_ok() {
                    handle_ipc_command(&buf, &controller, &window);
                }
            }
        }
    });
}

fn spawn_calendar_scheduler(controller: &Arc<Controller>, window: WebviewWindow) {
    let controller = controller.clone();
    std::thread::spawn(move || {
        loop {
            if let Some((now_date, now_min)) = current_local_date_time() {
                let due = {
                    if let Ok(mut list) = controller.events.lock() {
                        let fired = collect_due_reminders(&mut list, &now_date, now_min);
                        if !fired.is_empty() {
                            let _ = save_events(controller.config_dir.as_deref(), &list);
                        }
                        fired
                    } else {
                        Vec::new()
                    }
                };
                for ev in due {
                    log(format!("calendar reminder fired: {} ({} {})", ev.title, ev.date, ev.time));
                    send_desktop_notification(&ev);
                    let _ = window.emit("mello-calendar-reminder", &ev);
                }
            }
            std::thread::sleep(Duration::from_secs(20));
        }
    });
}

fn spawn_boot(controller: &Arc<Controller>, window: WebviewWindow) {
    let controller = controller.clone();
    std::thread::spawn(move || {
        #[cfg(target_os = "linux")]
        if let Some(hypr) = &controller.hypr {
            controller.record_external_focus(hypr.active_window());
        }
        if let Err(e) = window.show() {
            log(format!("ERROR show: {e}"));
        }

        let deadline = Instant::now() + Duration::from_secs(3);
        let initial = if controller.collapsed.load(Ordering::SeqCst) {
            "collapsed"
        } else {
            "panel"
        };
        loop {
            match controller.apply(&window, initial) {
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

        #[cfg(target_os = "linux")]
        if initial == "collapsed" {
            if let Some(hypr) = &controller.hypr {
                controller.return_external_focus(hypr);
            }
        }

        controller.ready.store(true, Ordering::SeqCst);
        log("boot complete; UI released");
    });
}

fn main() {
    let cli_override = try_forward_cli_action();
    #[cfg(target_os = "linux")]
    std::env::set_var("GSETTINGS_BACKEND", "memory");

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            set_ui_state,
            get_ui_state,
            ui_ready,
            start_drag,
            hide_window,
            show_window,
            reset_position,
            get_settings,
            update_settings,
            get_system_stats,
            get_audio_state,
            set_audio_master,
            set_audio_mute,
            set_audio_sink,
            set_mic_volume,
            set_mic_mute,
            set_app_volume,
            set_app_mute,
            get_media_state,
            media_control,
            read_system_clipboard,
            write_system_clipboard,
            load_revenue_source,
            save_revenue_source,
            list_calendar_events,
            add_calendar_event,
            delete_calendar_event,
            toggle_calendar_remind,
            run_speed_test,
            list_frequent_apps,
            launch_desktop_app,
            toggle_pin_desktop_app,
        ])
        .setup(move |app| {
            let controller = Arc::new(Controller::new(
                &app.handle(),
                cli_override.as_deref(),
            ));
            app.manage(controller.clone());

            let window = app
                .get_webview_window("main")
                .ok_or("the `main` window is missing from tauri.conf.json")?;

            setup_tray(&app.handle(), &controller, &window);
            spawn_ipc_listener(&controller, window.clone());
            spawn_calendar_scheduler(&controller, window.clone());
            spawn_boot(&controller, window);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("tauri run");
}
