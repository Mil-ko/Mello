// Desktop application discovery & frequency tracking for Mello.
// On Linux, scans standard XDG .desktop directories and launches via `gtk-launch` / `gio`.
// On Windows, scans Start Menu shortcuts (.lnk / .url / .exe) and launches via `start`.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppUsage {
    pub count: u32,
    pub last_used: u64,
    #[serde(default)]
    pub pinned: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DesktopApp {
    pub id: String,
    pub name: String,
    pub category: String,
    pub count: u32,
    pub last_used: u64,
    pub pinned: bool,
    pub running: bool,
}

#[derive(Debug, Clone)]
struct ParsedDesktop {
    id: String,
    path: PathBuf,
    name: String,
    #[cfg(target_os = "linux")]
    exec: String,
    category: String,
}

fn usage_file_path(config_dir: Option<&Path>) -> Option<PathBuf> {
    config_dir.map(|d| d.join("app_usage.json"))
}

pub fn load_usage(config_dir: Option<&Path>) -> HashMap<String, AppUsage> {
    let Some(path) = usage_file_path(config_dir) else {
        return HashMap::new();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_usage(config_dir: Option<&Path>, usage: &HashMap<String, AppUsage>) {
    let Some(path) = usage_file_path(config_dir) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(usage) {
        let _ = std::fs::write(path, format!("{text}\n"));
    }
}

#[cfg(target_os = "linux")]
fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        let h = PathBuf::from(home);
        dirs.push(h.join(".local/share/applications"));
        dirs.push(h.join(".local/share/flatpak/exports/share/applications"));
    }
    dirs.push(PathBuf::from("/usr/local/share/applications"));
    dirs.push(PathBuf::from("/usr/share/applications"));
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    dirs
}

#[cfg(target_os = "linux")]
fn parse_desktop_file(path: &Path) -> Option<ParsedDesktop> {
    let file_name = path.file_name()?.to_str()?;
    if !file_name.ends_with(".desktop") {
        return None;
    }
    let id = file_name.trim_end_matches(".desktop").to_string();
    let content = std::fs::read_to_string(path).ok()?;

    let mut in_entry = false;
    let mut is_app = false;
    let mut no_display = false;
    let mut hidden = false;
    let mut name: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut categories: Option<String> = None;

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "Type" => is_app = val == "Application",
                "NoDisplay" => no_display = val.eq_ignore_ascii_case("true"),
                "Hidden" => hidden = val.eq_ignore_ascii_case("true"),
                "Name" => {
                    if name.is_none() {
                        name = Some(val.to_string());
                    }
                }
                "Exec" => {
                    if exec.is_none() {
                        exec = Some(val.to_string());
                    }
                }
                "Categories" => {
                    if categories.is_none() {
                        categories = Some(val.to_string());
                    }
                }
                _ => {}
            }
        }
    }

    if !is_app || no_display || hidden {
        return None;
    }
    let name = name.filter(|s| !s.is_empty())?;
    let exec = exec.filter(|s| !s.is_empty())?;

    let category = categories
        .and_then(|c| {
            c.split(';')
                .map(|s| s.trim())
                .find(|s| !s.is_empty() && *s != "GTK" && *s != "Qt" && *s != "Application")
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "App".to_string());

    Some(ParsedDesktop {
        id,
        path: path.to_path_buf(),
        name,
        exec,
        category,
    })
}

#[cfg(target_os = "linux")]
fn scan_desktop_apps() -> Vec<ParsedDesktop> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for dir in desktop_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            if let Some(parsed) = parse_desktop_file(&path) {
                if seen.insert(parsed.id.clone()) {
                    apps.push(parsed);
                }
            }
        }
    }
    apps
}

#[cfg(target_os = "windows")]
fn windows_start_menu_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(pd) = std::env::var("ProgramData") {
        if !pd.is_empty() {
            dirs.push(PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }
    }
    if let Ok(ad) = std::env::var("APPDATA") {
        if !ad.is_empty() {
            dirs.push(PathBuf::from(ad).join("Microsoft\\Windows\\Start Menu\\Programs"));
        }
    }
    dirs
}

#[cfg(target_os = "windows")]
fn walk_windows_shortcuts(
    dir: &Path,
    depth: usize,
    category: &str,
    seen: &mut HashSet<String>,
    out: &mut Vec<ParsedDesktop>,
) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let subcat = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(category);
            walk_windows_shortcuts(&path, depth + 1, subcat, seen, out);
            continue;
        }
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        if !matches!(
            ext.to_ascii_lowercase().as_str(),
            "lnk" | "url" | "appref-ms" | "exe"
        ) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let name = stem.trim().to_string();
        if name.is_empty() {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if lower.contains("uninstall") || lower == "readme" || lower.ends_with(" help") {
            continue;
        }
        let id = lower.replace(' ', "-");
        if seen.insert(id.clone()) {
            out.push(ParsedDesktop {
                id,
                path,
                name,
                category: if category.is_empty() {
                    "App".to_string()
                } else {
                    category.to_string()
                },
            });
        }
    }
}

#[cfg(target_os = "windows")]
fn scan_desktop_apps() -> Vec<ParsedDesktop> {
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for dir in windows_start_menu_dirs() {
        walk_windows_shortcuts(&dir, 0, "App", &mut seen, &mut apps);
    }
    apps
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn scan_desktop_apps() -> Vec<ParsedDesktop> {
    Vec::new()
}

#[cfg(target_os = "windows")]
pub fn running_process_names() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    let Ok(out) = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut names = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('"') {
            if let Some(end) = rest.find('"') {
                let exe = &rest[..end];
                let clean = exe.strip_suffix(".exe").unwrap_or(exe).trim();
                if !clean.is_empty() {
                    names.push(clean.to_string());
                }
            }
        }
    }
    names
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn running_process_names() -> Vec<String> {
    Vec::new()
}

pub fn list_apps(
    usage: &HashMap<String, AppUsage>,
    running_classes: &[String],
) -> Vec<DesktopApp> {
    let running_lower: Vec<String> = running_classes.iter().map(|s| s.to_lowercase()).collect();
    let mut list: Vec<DesktopApp> = scan_desktop_apps()
        .into_iter()
        .map(|app| {
            let u = usage.get(&app.id).cloned().unwrap_or_default();
            let id_l = app.id.to_lowercase();
            let name_l = app.name.to_lowercase();
            let running = running_lower
                .iter()
                .any(|c| !c.is_empty() && (id_l.contains(c) || c.contains(&id_l) || name_l == *c));
            DesktopApp {
                id: app.id,
                name: app.name,
                category: app.category,
                count: u.count,
                last_used: u.last_used,
                pinned: u.pinned,
                running,
            }
        })
        .collect();

    list.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| b.last_used.cmp(&a.last_used))
            .then_with(|| b.running.cmp(&a.running))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    list
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(target_os = "linux")]
fn strip_field_codes(exec: &str) -> String {
    exec.split_whitespace()
        .filter(|tok| !tok.starts_with('%'))
        .collect::<Vec<_>>()
        .join(" ")
}

fn launch_target(target: &ParsedDesktop) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let desktop_arg = format!("{}.desktop", target.id);
        let launched = Command::new("gtk-launch")
            .arg(&desktop_arg)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
            || Command::new("gio")
                .arg("launch")
                .arg(&target.path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok();

        if !launched {
            let cmd = strip_field_codes(&target.exec);
            Command::new("sh")
                .args(["-c", &cmd])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Failed to launch {}: {e}", target.name))?;
        }
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let path_str = target.path.to_string_lossy().to_string();
        Command::new("cmd")
            .args(["/C", "start", "", &path_str])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to launch {}: {e}", target.name))?;
        return Ok(());
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = target;
        Err("App launching is not supported on this OS".to_string())
    }
}

pub fn launch_app(
    id: &str,
    usage: &mut HashMap<String, AppUsage>,
    config_dir: Option<&Path>,
) -> Result<(), String> {
    let apps = scan_desktop_apps();
    let target = apps
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| format!("App '{id}' not found"))?;

    launch_target(&target)?;

    let entry = usage.entry(target.id).or_default();
    entry.count = entry.count.saturating_add(1);
    entry.last_used = now_unix();
    save_usage(config_dir, usage);
    Ok(())
}

pub fn toggle_pin(
    id: &str,
    usage: &mut HashMap<String, AppUsage>,
    config_dir: Option<&Path>,
) {
    let entry = usage.entry(id.to_string()).or_default();
    entry.pinned = !entry.pinned;
    save_usage(config_dir, usage);
}
