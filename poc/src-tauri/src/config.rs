// User-facing window and control-center settings for Mello.
//
// Everything the widget needs in order to place and configure itself lives here.
// Settings are read from `mello.json` in the app config directory; the file is
// created with product defaults on first run and can be edited from Settings
// inside the panel or directly on disk.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "mello.json";
pub const CURRENT_LAYOUT_VERSION: u32 = 3;
const MIN_DIMENSION: u32 = 16;
const MAX_DIMENSION: u32 = 4096;

/// Activation anchor. The widget rests as a compact pill at the top center of
/// the screen; the control-center panel expands from that same spot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    TopLeft,
    TopCenter,
    TopRight,
}

impl Default for Anchor {
    fn default() -> Self {
        Anchor::TopCenter
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// Distance from the anchored screen edge, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EdgeOffset {
    pub x: i64,
    pub y: i64,
}

/// A logical screen position, used to remember where the user dragged the pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

/// Which monitor supplies the anchor (pointer by default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonitorChoice {
    Pointer,
    Primary,
    Focused,
}

impl Default for MonitorChoice {
    fn default() -> Self {
        MonitorChoice::Pointer
    }
}

fn legacy_layout_version() -> u32 {
    1
}

fn default_true() -> bool {
    true
}

fn default_weather_city() -> String {
    "Bole, ET".to_string()
}

fn default_theme() -> String {
    "obsidian".to_string()
}

pub const VALID_THEMES: [&str; 5] = ["obsidian", "midnight", "emerald", "amber", "rose"];

fn is_valid_hex_color(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default = "legacy_layout_version")]
    pub layout_version: u32,
    pub anchor: Anchor,
    pub idle: Size,
    pub glance: Size,
    pub panel: Size,
    pub edge_offset: EdgeOffset,
    pub always_on_top: bool,
    /// Keeps the panel open instead of collapsing automatically.
    pub always_visible: bool,
    /// Last state written for diagnostics. The app always boots collapsed to
    /// its compact top-center pill unless opened explicitly.
    #[serde(default)]
    pub collapsed: bool,
    /// Where the user last dragged the pill. When set it takes precedence over
    /// `anchor`, so the widget stays where it was put.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Point>,
    pub monitor: MonitorChoice,
    /// Automatically adapt dimensions for very small or very large monitors.
    #[serde(default = "default_true")]
    pub adaptive_size: bool,
    /// Collapse back to the compact pill when the panel loses window focus.
    #[serde(default = "default_true")]
    pub auto_collapse: bool,
    /// Weather city displayed in the Home module.
    #[serde(default = "default_weather_city")]
    pub weather_city: String,
    /// Prefer 24-hour clock format on Home.
    #[serde(default = "default_true")]
    pub use_24h: bool,
    /// Optional local JSON file path for the Revenue module.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revenue_source: Option<String>,
    /// Active UI theme preset (`obsidian`, `midnight`, `emerald`, `amber`, `rose`).
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Optional custom `#RRGGBB` accent color overriding the theme default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            layout_version: CURRENT_LAYOUT_VERSION,
            anchor: Anchor::TopCenter,
            idle: Size::new(176, 30),
            glance: Size::new(320, 44),
            panel: Size::new(500, 240),
            collapsed: true,
            edge_offset: EdgeOffset { x: 0, y: 8 },
            always_on_top: true,
            always_visible: false,
            position: None,
            monitor: MonitorChoice::default(),
            adaptive_size: true,
            auto_collapse: true,
            weather_city: default_weather_city(),
            use_24h: true,
            revenue_source: None,
            theme: default_theme(),
            accent_color: None,
        }
    }
}

impl Settings {
    /// Dimensions the window should have in `state`.
    pub fn dims(&self, state: &str) -> Size {
        match state {
            "glance" => self.glance,
            "panel" => self.panel,
            "collapsed" | "idle" => self.idle,
            _ => self.idle,
        }
    }

    /// Upgrade v1 corner-panel configs to the v2 top-center control-center
    /// dimensions and anchor while keeping user-selected monitor/visibility prefs.
    fn upgrade_if_needed(&mut self) -> Option<String> {
        if self.layout_version >= CURRENT_LAYOUT_VERSION {
            return None;
        }
        let defaults = Settings::default();
        self.layout_version = CURRENT_LAYOUT_VERSION;
        self.anchor = defaults.anchor;
        self.idle = defaults.idle;
        self.glance = defaults.glance;
        self.panel = defaults.panel;
        self.edge_offset = defaults.edge_offset;
        self.position = None;
        Some("upgraded v1 corner layout config to v2 top-center control center".to_string())
    }

    /// Load settings from `dir/mello.json`, creating the file with defaults when
    /// it does not exist yet.
    pub fn load_or_create(dir: &Path) -> (Settings, PathBuf, Vec<String>) {
        let mut warnings = Vec::new();
        let path = dir.join(FILE_NAME);

        let mut create_defaults = false;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                warnings.extend(Settings::migrate_nook(dir));
                match std::fs::read_to_string(&path) {
                    Ok(text) => Some(text),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        create_defaults = true;
                        None
                    }
                    Err(e) => {
                        warnings.push(format!(
                            "could not read {}: {e}; using defaults",
                            path.display()
                        ));
                        None
                    }
                }
            }
            Err(e) => {
                warnings.push(format!("could not read {}: {e}; using defaults", path.display()));
                None
            }
        };

        let mut upgraded = false;
        let mut settings = match text {
            Some(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(mut parsed) => {
                    if let Some(msg) = parsed.upgrade_if_needed() {
                        warnings.push(msg);
                        upgraded = true;
                    }
                    parsed
                }
                Err(e) => {
                    warnings.push(format!(
                        "{} is not valid settings JSON ({e}); using defaults",
                        path.display(),
                    ));
                    Settings::default()
                }
            },
            None => {
                let defaults = Settings::default();
                if create_defaults {
                    match write_defaults(dir, &path, &defaults) {
                        Ok(()) => warnings.push(format!("created {} with defaults", path.display())),
                        Err(e) => warnings.push(format!("could not create {}: {e}", path.display())),
                    }
                }
                defaults
            }
        };

        warnings.extend(settings.sanitise());
        if upgraded {
            if let Err(e) = write_defaults(dir, &path, &settings) {
                warnings.push(format!("could not save upgraded settings: {e}"));
            }
        }
        (settings, path, warnings)
    }

    pub fn sanitise(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        let entries = [
            ("idle", &mut self.idle),
            ("glance", &mut self.glance),
            ("panel", &mut self.panel),
        ];
        for (name, size) in entries {
            let wanted = *size;
            size.width = size.width.clamp(MIN_DIMENSION, MAX_DIMENSION);
            size.height = size.height.clamp(MIN_DIMENSION, MAX_DIMENSION);
            if size.width != wanted.width || size.height != wanted.height {
                warnings.push(format!(
                    "{name} size {}x{} is outside {}..={} px; using {}x{}",
                    wanted.width, wanted.height, MIN_DIMENSION, MAX_DIMENSION, size.width, size.height
                ));
            }
        }
        self.edge_offset.y = self.edge_offset.y.clamp(0, 120);
        self.edge_offset.x = self.edge_offset.x.clamp(-600, 600);
        if self.weather_city.trim().is_empty() {
            self.weather_city = default_weather_city();
        }
        let normalized_theme = self.theme.trim().to_ascii_lowercase();
        if VALID_THEMES.contains(&normalized_theme.as_str()) {
            self.theme = normalized_theme;
        } else {
            warnings.push(format!("unknown theme '{}'; using obsidian", self.theme));
            self.theme = default_theme();
        }
        if let Some(ref color) = self.accent_color {
            let trimmed = color.trim();
            if is_valid_hex_color(trimmed) {
                self.accent_color = Some(trimmed.to_ascii_lowercase());
            } else {
                warnings.push(format!("invalid accent_color '{trimmed}'; clearing"));
                self.accent_color = None;
            }
        }
        warnings
    }

    pub fn migrate_nook(dir: &Path) -> Vec<String> {
        let nook_path = dir.join("nook.json");
        let mello_path = dir.join(FILE_NAME);
        match mello_path.try_exists() {
            Ok(true) => return Vec::new(),
            Ok(false) => {}
            Err(e) => {
                return vec![format!("could not check {}: {e}", mello_path.display())];
            }
        }
        let text = match std::fs::read_to_string(&nook_path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
            Err(e) => {
                return vec![format!("could not read {}: {e}", nook_path.display())];
            }
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(mut parsed) => {
                let _ = parsed.upgrade_if_needed();
                match write_defaults(dir, &mello_path, &parsed) {
                    Ok(()) => vec![format!(
                        "migrated {} to {} ({}x{} {:?})",
                        nook_path.display(),
                        mello_path.display(),
                        parsed.idle.width,
                        parsed.idle.height,
                        parsed.anchor
                    )],
                    Err(e) => vec![format!("could not write {}: {e}", mello_path.display())],
                }
            }
            Err(e) => {
                vec![format!(
                    "{} looked like settings JSON but was not valid ({e}); leaving it and using defaults for {}",
                    nook_path.display(),
                    mello_path.display()
                )]
            }
        }
    }
}

pub fn write_defaults(dir: &Path, path: &Path, settings: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| format!("serialise: {e}"))?;
    std::fs::write(path, format!("{text}\n")).map_err(|e| format!("write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_control_center_spec() {
        let s = Settings::default();
        assert_eq!(s.layout_version, CURRENT_LAYOUT_VERSION);
        assert_eq!(s.anchor, Anchor::TopCenter);
        assert_eq!(s.idle, Size::new(176, 30));
        assert_eq!(s.glance, Size::new(320, 44));
        assert_eq!(s.panel, Size::new(500, 240));
        assert!(s.always_on_top);
        assert!(!s.always_visible);
        assert!(s.collapsed);
        assert!(s.adaptive_size);
        assert!(s.auto_collapse);
        assert_eq!(s.edge_offset, EdgeOffset { x: 0, y: 8 });
        assert_eq!(s.position, None);
    }

    #[test]
    fn dragged_position_round_trips() {
        let parsed: Settings =
            serde_json::from_str(r#"{"layout_version":2,"position":{"x":940,"y":36}}"#).unwrap();
        assert_eq!(parsed.position, Some(Point { x: 940, y: 36 }));

        let text = serde_json::to_string(&Settings::default()).unwrap();
        assert!(!text.contains("position"), "an un-dragged pill keeps the file clean");
    }

    #[test]
    fn partial_v2_json_keeps_defaults() {
        let parsed: Settings = serde_json::from_str(
            r#"{"layout_version":3,"anchor":"top_left","panel":{"width":500,"height":240}}"#,
        )
        .unwrap();
        assert_eq!(parsed.anchor, Anchor::TopLeft);
        assert_eq!(parsed.panel, Size::new(500, 240));
        assert_eq!(parsed.idle, Settings::default().idle);
    }

    #[test]
    fn v1_config_upgrades_to_top_center_control_center() {
        let mut parsed: Settings = serde_json::from_str(
            r#"{"anchor":"top_right","idle":{"width":44,"height":44},"panel":{"width":260,"height":362},"position":{"x":85,"y":60}}"#,
        )
        .unwrap();
        assert_eq!(parsed.layout_version, 1);
        assert!(parsed.upgrade_if_needed().is_some());
        assert_eq!(parsed.layout_version, CURRENT_LAYOUT_VERSION);
        assert_eq!(parsed.anchor, Anchor::TopCenter);
        assert_eq!(parsed.idle, Size::new(176, 30));
        assert_eq!(parsed.panel, Size::new(500, 240));
        assert_eq!(parsed.position, None);
    }

    #[test]
    fn dims_follow_state() {
        let s = Settings::default();
        assert_eq!(s.dims("idle"), Size::new(176, 30));
        assert_eq!(s.dims("glance"), Size::new(320, 44));
        assert_eq!(s.dims("panel"), Size::new(500, 240));
        assert_eq!(s.dims("collapsed"), Size::new(176, 30));
    }

    #[test]
    fn tiny_sizes_are_clamped() {
        let mut s = Settings::default();
        s.idle = Size::new(0, 3);
        let warnings = s.sanitise();
        assert_eq!(s.idle, Size::new(MIN_DIMENSION, MIN_DIMENSION));
        assert_eq!(warnings.len(), 1);
    }

    #[test]
    fn theme_and_accent_are_sanitised() {
        let mut s = Settings::default();
        assert_eq!(s.theme, "obsidian");
        assert_eq!(s.accent_color, None);

        s.theme = "  EMERALD ".to_string();
        s.accent_color = Some(" #38BDF8 ".to_string());
        let warnings = s.sanitise();
        assert!(warnings.is_empty());
        assert_eq!(s.theme, "emerald");
        assert_eq!(s.accent_color.as_deref(), Some("#38bdf8"));

        s.theme = "unknown-theme".to_string();
        s.accent_color = Some("not-a-hex".to_string());
        let warnings = s.sanitise();
        assert_eq!(s.theme, "obsidian");
        assert_eq!(s.accent_color, None);
        assert_eq!(warnings.len(), 2);
    }
}
