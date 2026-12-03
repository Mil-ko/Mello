// Native Linux desktop integrations for Mello:
//   * CPU, RAM, and battery metrics from /proc and /sys
//   * PipeWire / PulseAudio device, master, mic, and per-app volume via pactl
//   * MPRIS media playback state and controls via busctl --user
//   * Wayland clipboard read/write via wl-paste / wl-copy
//   * Local JSON data source reader for the Revenue dashboard module

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Debug, Default)]
pub struct CpuSampler {
    prev: Option<(u64, u64)>,
}

impl CpuSampler {
    pub fn sample_cpu(&mut self) -> u32 {
        let Ok(stat) = std::fs::read_to_string("/proc/stat") else {
            return 0;
        };
        let Some(first) = stat.lines().next() else {
            return 0;
        };
        let mut parts = first.split_whitespace();
        if parts.next() != Some("cpu") {
            return 0;
        }
        let nums: Vec<u64> = parts.filter_map(|s| s.parse::<u64>().ok()).collect();
        if nums.len() < 4 {
            return 0;
        }
        let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
        let total: u64 = nums.iter().sum();

        let pct = match self.prev {
            Some((prev_idle, prev_total)) if total > prev_total => {
                let d_total = total - prev_total;
                let d_idle = idle.saturating_sub(prev_idle);
                let busy = d_total.saturating_sub(d_idle);
                ((busy as f64 / d_total as f64) * 100.0).round() as u32
            }
            _ => 0,
        };
        self.prev = Some((idle, total));
        pct.min(100)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct SystemStats {
    pub cpu_percent: u32,
    pub ram_percent: u32,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub battery_present: bool,
    pub battery_percent: Option<u32>,
    pub battery_charging: bool,
}

pub fn read_system_stats(sampler: &Mutex<CpuSampler>) -> SystemStats {
    let cpu_percent = sampler
        .lock()
        .map(|mut s| s.sample_cpu())
        .unwrap_or(0);

    let (ram_percent, ram_used_gb, ram_total_gb) = read_meminfo();
    let (battery_present, battery_percent, battery_charging) = read_battery();

    SystemStats {
        cpu_percent,
        ram_percent,
        ram_used_gb,
        ram_total_gb,
        battery_present,
        battery_percent,
        battery_charging,
    }
}

fn read_meminfo() -> (u32, f64, f64) {
    let Ok(info) = std::fs::read_to_string("/proc/meminfo") else {
        return (0, 0.0, 0.0);
    };
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    for line in info.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    if total_kb == 0 {
        return (0, 0.0, 0.0);
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    let pct = ((used_kb as f64 / total_kb as f64) * 100.0).round() as u32;
    let kb_to_gb = 1024.0 * 1024.0;
    (
        pct.min(100),
        ((used_kb as f64 / kb_to_gb) * 10.0).round() / 10.0,
        ((total_kb as f64 / kb_to_gb) * 10.0).round() / 10.0,
    )
}

fn read_battery() -> (bool, Option<u32>, bool) {
    let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
        return (false, None, false);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let path = entry.path();
        let cap = std::fs::read_to_string(path.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
            .map(|v| v.min(100));
        let status = std::fs::read_to_string(path.join("status"))
            .unwrap_or_default()
            .trim()
            .to_string();
        let charging = matches!(status.as_str(), "Charging" | "Full");
        if cap.is_some() {
            return (true, cap, charging);
        }
    }
    (false, None, false)
}

// ---------- PipeWire / PulseAudio via pactl ----------

#[derive(Debug, Clone, Serialize)]
pub struct AudioDevice {
    pub name: String,
    pub label: String,
    pub volume: u32,
    pub muted: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppAudioStream {
    pub index: u32,
    pub name: String,
    pub volume: u32,
    pub muted: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AudioState {
    pub available: bool,
    pub sinks: Vec<AudioDevice>,
    pub default_sink: String,
    pub master_volume: u32,
    pub master_muted: bool,
    pub mic_available: bool,
    pub mic_volume: u32,
    pub mic_muted: bool,
    pub apps: Vec<AppAudioStream>,
}

fn parse_volume_percent(obj: &Value) -> u32 {
    let Some(map) = obj.get("volume").and_then(|v| v.as_object()) else {
        return 0;
    };
    let mut sum = 0u32;
    let mut count = 0u32;
    for ch in map.values() {
        if let Some(pct_str) = ch.get("value_percent").and_then(|s| s.as_str()) {
            if let Ok(val) = pct_str.trim().trim_end_matches('%').parse::<u32>() {
                sum += val;
                count += 1;
            }
        }
    }
    if count == 0 {
        0
    } else {
        (sum / count).min(150)
    }
}

fn run_cmd_stdout(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub fn get_audio_state() -> AudioState {
    let Some(sinks_raw) = run_cmd_stdout("pactl", &["-f", "json", "list", "sinks"]) else {
        return AudioState {
            available: false,
            sinks: Vec::new(),
            default_sink: String::new(),
            master_volume: 0,
            master_muted: false,
            mic_available: false,
            mic_volume: 0,
            mic_muted: false,
            apps: Vec::new(),
        };
    };

    let default_sink = run_cmd_stdout("pactl", &["get-default-sink"])
        .unwrap_or_default()
        .trim()
        .to_string();
    let default_source = run_cmd_stdout("pactl", &["get-default-source"])
        .unwrap_or_default()
        .trim()
        .to_string();

    let mut sinks = Vec::new();
    let mut master_volume = 50;
    let mut master_muted = false;

    if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&sinks_raw) {
        for s in arr {
            let name = s
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let desc = s
                .get("description")
                .and_then(|v| v.as_str())
                .filter(|d| !d.is_empty())
                .unwrap_or(&name)
                .to_string();
            let volume = parse_volume_percent(&s);
            let muted = s.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
            let is_default = !default_sink.is_empty() && name == default_sink;
            if is_default {
                master_volume = volume;
                master_muted = muted;
            }
            sinks.push(AudioDevice {
                name,
                label: compact_device_label(&desc),
                volume,
                muted,
                is_default,
            });
        }
    }

    let mut mic_available = false;
    let mut mic_volume = 0;
    let mut mic_muted = false;
    if let Some(sources_raw) = run_cmd_stdout("pactl", &["-f", "json", "list", "sources"]) {
        if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&sources_raw) {
            let matched = arr
                .iter()
                .find(|s| {
                    s.get("name").and_then(|v| v.as_str()) == Some(default_source.as_str())
                })
                .or_else(|| {
                    arr.iter().find(|s| {
                        s.get("name")
                            .and_then(|v| v.as_str())
                            .map(|n| !n.ends_with(".monitor"))
                            .unwrap_or(false)
                    })
                });
            if let Some(src) = matched {
                mic_available = true;
                mic_volume = parse_volume_percent(src);
                mic_muted = src.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
            }
        }
    }

    let mut apps = Vec::new();
    if let Some(inputs_raw) = run_cmd_stdout("pactl", &["-f", "json", "list", "sink-inputs"]) {
        if let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(&inputs_raw) {
            for item in arr {
                let Some(index) = item.get("index").and_then(|v| v.as_u64()) else {
                    continue;
                };
                let props = item.get("properties").and_then(|p| p.as_object());
                let app_name = props
                    .and_then(|p| {
                        p.get("application.name")
                            .or_else(|| p.get("media.name"))
                            .or_else(|| p.get("node.name"))
                            .and_then(|v| v.as_str())
                    })
                    .unwrap_or("App")
                    .to_string();
                let volume = parse_volume_percent(&item);
                let muted = item.get("mute").and_then(|v| v.as_bool()).unwrap_or(false);
                apps.push(AppAudioStream {
                    index: index as u32,
                    name: app_name,
                    volume,
                    muted,
                });
            }
        }
    }

    AudioState {
        available: true,
        sinks,
        default_sink,
        master_volume,
        master_muted,
        mic_available,
        mic_volume,
        mic_muted,
        apps,
    }
}

fn compact_device_label(desc: &str) -> String {
    desc.replace("Cannon Point-LP High Definition Audio Controller ", "")
        .replace("High Definition Audio Controller ", "")
        .trim()
        .to_string()
}

pub fn set_master_volume(percent: u32) -> Result<(), String> {
    let clamped = percent.min(150);
    run_pactl(&["set-sink-volume", "@DEFAULT_SINK@", &format!("{clamped}%")])
}

pub fn set_master_mute(muted: bool) -> Result<(), String> {
    run_pactl(&[
        "set-sink-mute",
        "@DEFAULT_SINK@",
        if muted { "1" } else { "0" },
    ])
}

pub fn set_default_sink(name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '@'))
    {
        return Err("invalid audio sink identifier".to_string());
    }
    run_pactl(&["set-default-sink", name])
}

pub fn set_mic_volume(percent: u32) -> Result<(), String> {
    let clamped = percent.min(150);
    run_pactl(&[
        "set-source-volume",
        "@DEFAULT_SOURCE@",
        &format!("{clamped}%"),
    ])
}

pub fn set_mic_mute(muted: bool) -> Result<(), String> {
    run_pactl(&[
        "set-source-mute",
        "@DEFAULT_SOURCE@",
        if muted { "1" } else { "0" },
    ])
}

pub fn set_app_volume(index: u32, percent: u32) -> Result<(), String> {
    let clamped = percent.min(150);
    run_pactl(&[
        "set-sink-input-volume",
        &index.to_string(),
        &format!("{clamped}%"),
    ])
}

pub fn set_app_mute(index: u32, muted: bool) -> Result<(), String> {
    run_pactl(&[
        "set-sink-input-mute",
        &index.to_string(),
        if muted { "1" } else { "0" },
    ])
}

fn run_pactl(args: &[&str]) -> Result<(), String> {
    let out = Command::new("pactl")
        .args(args)
        .output()
        .map_err(|e| format!("pactl failed: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

// ---------- MPRIS Media Controls via busctl --user ----------

#[derive(Debug, Clone, Serialize)]
pub struct MediaState {
    pub active: bool,
    pub service: Option<String>,
    pub player: String,
    pub status: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub volume: Option<u32>,
}

fn is_valid_mpris_bus(name: &str) -> bool {
    name.starts_with("org.mpris.MediaPlayer2.")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn list_mpris_services() -> Vec<String> {
    let Some(raw) = run_cmd_stdout("busctl", &["--user", "--no-legend", "list"]) else {
        return Vec::new();
    };
    raw.lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| is_valid_mpris_bus(name))
        .map(|s| s.to_string())
        .collect()
}

fn query_mpris_player(service: &str) -> Option<MediaState> {
    let status_json = run_cmd_stdout(
        "busctl",
        &[
            "--user",
            "-j",
            "get-property",
            service,
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
            "PlaybackStatus",
        ],
    )?;
    let status = serde_json::from_str::<Value>(&status_json)
        .ok()
        .and_then(|v| v.get("data")?.as_str().map(|s| s.to_string()))
        .unwrap_or_else(|| "Stopped".to_string());

    let meta_json = run_cmd_stdout(
        "busctl",
        &[
            "--user",
            "-j",
            "get-property",
            service,
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
            "Metadata",
        ],
    );

    let mut title = String::new();
    let mut artist = String::new();
    let mut album = String::new();

    if let Some(raw) = meta_json {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            if let Some(data) = val.get("data").and_then(|d| d.as_object()) {
                title = data
                    .get("xesam:title")
                    .and_then(|v| v.get("data"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                album = data
                    .get("xesam:album")
                    .and_then(|v| v.get("data"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if let Some(arr) = data
                    .get("xesam:artist")
                    .and_then(|v| v.get("data"))
                    .and_then(|v| v.as_array())
                {
                    artist = arr
                        .iter()
                        .filter_map(|a| a.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                }
            }
        }
    }

    let volume = run_cmd_stdout(
        "busctl",
        &[
            "--user",
            "-j",
            "get-property",
            service,
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
            "Volume",
        ],
    )
    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
    .and_then(|v| v.get("data")?.as_f64())
    .map(|f| (f.clamp(0.0, 1.5) * 100.0).round() as u32);

    let player = service
        .strip_prefix("org.mpris.MediaPlayer2.")
        .unwrap_or(service)
        .split('.')
        .next()
        .unwrap_or("Player")
        .to_string();

    Some(MediaState {
        active: true,
        service: Some(service.to_string()),
        player,
        status,
        title,
        artist,
        album,
        volume,
    })
}

pub fn get_media_state() -> MediaState {
    let services = list_mpris_services();
    let mut best: Option<MediaState> = None;
    for svc in services {
        if let Some(state) = query_mpris_player(&svc) {
            if state.status == "Playing" {
                return state;
            }
            if best.is_none() || (!state.title.is_empty() && best.as_ref().is_some_and(|b| b.title.is_empty())) {
                best = Some(state);
            }
        }
    }
    best.unwrap_or(MediaState {
        active: false,
        service: None,
        player: "No player".to_string(),
        status: "Stopped".to_string(),
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        volume: None,
    })
}

pub fn media_control(service: Option<&str>, action: &str, volume: Option<u32>) -> Result<(), String> {
    let target = match service {
        Some(s) if is_valid_mpris_bus(s) => s.to_string(),
        _ => get_media_state()
            .service
            .ok_or_else(|| "no active MPRIS media player".to_string())?,
    };

    if action == "volume" {
        let pct = volume.unwrap_or(50).min(150);
        let val = format!("{:.2}", pct as f64 / 100.0);
        let out = Command::new("busctl")
            .args([
                "--user",
                "set-property",
                &target,
                "/org/mpris/MediaPlayer2",
                "org.mpris.MediaPlayer2.Player",
                "Volume",
                "d",
                &val,
            ])
            .output()
            .map_err(|e| format!("busctl failed: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }

    let method = match action {
        "play_pause" => "PlayPause",
        "next" => "Next",
        "previous" => "Previous",
        "pause" => "Pause",
        "play" => "Play",
        _ => return Err(format!("unsupported media action `{action}`")),
    };

    let out = Command::new("busctl")
        .args([
            "--user",
            "call",
            &target,
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
            method,
        ])
        .output()
        .map_err(|e| format!("busctl failed: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

// ---------- Wayland Clipboard via wl-paste / wl-copy ----------

pub fn read_system_clipboard() -> Option<String> {
    if let Some(types) = run_cmd_stdout("wl-paste", &["--list-types"]) {
        if types.lines().any(|t| {
            let low = t.trim().to_ascii_lowercase();
            low.contains("password") || low.contains("secret")
        }) {
            return None;
        }
    }
    let text = run_cmd_stdout("wl-paste", &["--no-newline"])?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.chars().take(2048).collect())
}

pub fn write_system_clipboard(text: &str) -> Result<(), String> {
    let mut child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("wl-copy unavailable: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|e| format!("wl-copy write: {e}"))?;
    }
    let status = child.wait().map_err(|e| format!("wl-copy wait: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("wl-copy failed".to_string())
    }
}

// ---------- Revenue local JSON data source ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevenuePayload {
    pub source_name: String,
    pub currency: String,
    pub mrr: f64,
    pub today: f64,
    pub growth_pct: f64,
    pub customers: u32,
    pub series: Vec<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RevenueState {
    pub configured: bool,
    pub source_path: String,
    pub error: Option<String>,
    pub data: Option<RevenuePayload>,
}

pub fn default_revenue_path(config_dir: Option<&Path>) -> PathBuf {
    match config_dir {
        Some(dir) => dir.join("revenue.json"),
        None => PathBuf::from("revenue.json"),
    }
}

pub fn load_revenue_state(
    configured_source: Option<&str>,
    config_dir: Option<&Path>,
) -> RevenueState {
    let default_path = default_revenue_path(config_dir);
    let path_str = configured_source
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_path.clone());

    let display_path = path_str.display().to_string();
    match std::fs::read_to_string(&path_str) {
        Ok(raw) => match serde_json::from_str::<RevenuePayload>(&raw) {
            Ok(data) => RevenueState {
                configured: true,
                source_path: display_path,
                error: None,
                data: Some(data),
            },
            Err(e) => RevenueState {
                configured: false,
                source_path: display_path,
                error: Some(format!("Invalid JSON format: {e}")),
                data: None,
            },
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => RevenueState {
            configured: false,
            source_path: display_path,
            error: None,
            data: None,
        },
        Err(e) => RevenueState {
            configured: false,
            source_path: display_path,
            error: Some(format!("Cannot read file: {e}")),
            data: None,
        },
    }
}

pub fn save_revenue_sample(
    configured_source: Option<&str>,
    config_dir: Option<&Path>,
    payload: RevenuePayload,
) -> Result<RevenueState, String> {
    let path = configured_source
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| default_revenue_path(config_dir));

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let text = serde_json::to_string_pretty(&payload).map_err(|e| format!("serialise: {e}"))?;
    std::fs::write(&path, format!("{text}\n")).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(load_revenue_state(Some(&path.display().to_string()), config_dir))
}
