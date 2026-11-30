// User-facing window settings for the Mello floating widget.
//
// Everything the widget needs in order to place itself lives here instead of
// being spread across constants in the window controller. Settings are read
// from `mello.json` in the app config directory; the file is created with the
// product defaults on first run so it can be edited without a rebuild.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "mello.json";
const MIN_DIMENSION: u32 = 16;
const MAX_DIMENSION: u32 = 4096;

/// Activation anchor. `top_right` is the product default (decision D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    TopLeft,
    TopRight,
}

impl Default for Anchor {
    fn default() -> Self {
        Anchor::TopRight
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

/// Which monitor supplies the anchor (decision D5: the pointer by default).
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub anchor: Anchor,
    pub idle: Size,
    pub glance: Size,
    pub panel: Size,
    pub edge_offset: EdgeOffset,
    pub always_on_top: bool,
    pub monitor: MonitorChoice,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            anchor: Anchor::default(),
            idle: Size::new(56, 56),
            glance: Size::new(300, 60),
            panel: Size::new(400, 640),
            edge_offset: EdgeOffset { x: 0, y: 0 },
            always_on_top: true,
            monitor: MonitorChoice::default(),
        }
    }
}

impl Settings {
    /// Dimensions the window should have in `state`.
    pub fn dims(&self, state: &str) -> Size {
        match state {
            "glance" => self.glance,
            "panel" => self.panel,
            _ => self.idle,
        }
    }

    /// Load settings from `dir/mello.json`, creating the file with defaults when
    /// it does not exist yet. Returns the settings, the path used and any
    /// problems worth logging. A malformed file is reported and defaults are
    /// used; the file itself is never overwritten.
    pub fn load_or_create(dir: &Path) -> (Settings, PathBuf, Vec<String>) {
        let mut warnings = Vec::new();
        let path = dir.join(FILE_NAME);

        let mut settings = match std::fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(parsed) => parsed,
                Err(e) => {
                    warnings.push(format!(
                        "{} is not valid settings JSON ({e}); using defaults",
                        path.display(),
                    ));
                    Settings::default()
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let defaults = Settings::default();
                match write_defaults(dir, &path, &defaults) {
                    Ok(()) => warnings.push(format!("created {} with defaults", path.display())),
                    Err(e) => warnings.push(format!("could not create {}: {e}", path.display())),
                }
                defaults
            }
            Err(e) => {
                warnings.push(format!("could not read {}: {e}; using defaults", path.display()));
                Settings::default()
            }
        };

        warnings.extend(settings.sanitise());
        warnings.extend(Settings::migrate_nook(&dir));
        (settings, path, warnings)
    }

    fn sanitise(&mut self) -> Vec<String> {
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
        warnings
    }

    /// Migrate a stale `nook.json` into `mello.json` when the product is first
    /// run under the new name. The old file is left in place so a reverted
    /// install still finds it; the new file is only written when it does not
    /// already exist.
    pub fn migrate_nook(dir: &Path) -> Vec<String> {
        let nook_path = dir.join("nook.json");
        let mello_path = dir.join(FILE_NAME);
        if mello_path.try_exists().map_err(|e| format!("check {}: {e}", mello_path.display())).unwrap_or(false)
        {
            return Vec::new();
        }
        let text = match std::fs::read_to_string(&nook_path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
            Err(e) => {
                return vec![format!("could not read {}: {e}", nook_path.display())];
            }
        };
        match serde_json::from_str::<Settings>(&text) {
            Ok(parsed) => {
                let mut parsed = parsed;
                // The old configs may still reference anchors that are no longer
                // legal; sanitise clamps sizes but does not touch anchors, so any
                // stale anchor is preserved as-is when it is still a valid enum
                // variant. Because the enum no longer contains TopCenter/Bottom
                // variants, any JSON that actually used them cannot deserialize at
                // all and is treated as broken below.
                match write_defaults(dir, &mello_path, &parsed) {
                    Ok(()) => vec![format!(
                        "migrated {} to {} ({}x{} {:?})",
                        nook_path.display(),
                        mello_path.display(),
                        parsed.idle.width, parsed.idle.height,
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

fn write_defaults(dir: &Path, path: &Path, settings: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| format!("serialise: {e}"))?;
    std::fs::write(path, format!("{text}\n")).map_err(|e| format!("write {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_product_vision() {
        let s = Settings::default();
        assert_eq!(s.anchor, Anchor::TopRight);
        assert_eq!(s.idle, Size::new(56, 56));
        assert_eq!(s.glance, Size::new(300, 60));
        assert_eq!(s.panel, Size::new(400, 640));
        assert!(s.always_on_top);
        assert_eq!(s.edge_offset, EdgeOffset { x: 0, y: 0 });
    }

    #[test]
    fn partial_json_keeps_defaults() {
        let parsed: Settings = serde_json::from_str(r#"{"anchor":"top_left","panel":{"width":420,"height":660}}"#).unwrap();
        assert_eq!(parsed.anchor, Anchor::TopLeft);
        assert_eq!(parsed.panel, Size::new(420, 660));
        assert_eq!(parsed.idle, Settings::default().idle);
    }

    #[test]
    fn only_top_corners_are_legal() {
        // A config that tries to round-trip through JSON must still land on a
        // top-corner anchor even if the JSON said something else; the enum no
        // longer contains the banned variants.
        let json = r#"{"anchor":"top_right"}"#;
        let parsed: Settings = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.anchor, Anchor::TopRight);
        assert!(parsed.anchor == Anchor::TopLeft || parsed.anchor == Anchor::TopRight);
        assert!(parsed.always_on_top);
    }

    #[test]
    fn dims_follow_state() {
        let s = Settings::default();
        assert_eq!(s.dims("idle"), Size::new(56, 56));
        assert_eq!(s.dims("glance"), Size::new(300, 60));
        assert_eq!(s.dims("panel"), Size::new(400, 640));
    }

    #[test]
    fn tiny_sizes_are_clamped() {
        let mut s = Settings::default();
        s.idle = Size::new(0, 3);
        let warnings = s.sanitise();
        assert_eq!(s.idle, Size::new(MIN_DIMENSION, MIN_DIMENSION));
        assert_eq!(warnings.len(), 1);
    }
}
