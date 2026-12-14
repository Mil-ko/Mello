// Native desktop integrations for Mello (Linux + Windows):
//   * CPU, RAM, and battery metrics (/proc & /sys on Linux, Win32 on Windows)
//   * Audio device, master, mic, and per-app volume (pactl on Linux, CoreAudio on Windows)
//   * Media playback state and controls (MPRIS via busctl on Linux, media keys on Windows)
//   * Clipboard read/write (wl-paste/wl-copy on Linux, Win32 clipboard on Windows)
//   * Local JSON data source reader for the Revenue dashboard module

use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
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
        let Some((idle, total)) = sample_cpu_totals() else {
            return 0;
        };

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

#[cfg(target_os = "linux")]
fn sample_cpu_totals() -> Option<(u64, u64)> {
    let stat = std::fs::read_to_string("/proc/stat").ok()?;
    let first = stat.lines().next()?;
    let mut parts = first.split_whitespace();
    if parts.next() != Some("cpu") {
        return None;
    }
    let nums: Vec<u64> = parts.filter_map(|s| s.parse::<u64>().ok()).collect();
    if nums.len() < 4 {
        return None;
    }
    let idle = nums[3] + nums.get(4).copied().unwrap_or(0);
    let total: u64 = nums.iter().sum();
    Some((idle, total))
}

#[cfg(target_os = "windows")]
fn sample_cpu_totals() -> Option<(u64, u64)> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn u64(self) -> u64 {
            ((self.high as u64) << 32) | (self.low as u64)
        }
    }
    extern "system" {
        fn GetSystemTimes(
            idle: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
    }
    let mut idle = FileTime { low: 0, high: 0 };
    let mut kernel = FileTime { low: 0, high: 0 };
    let mut user = FileTime { low: 0, high: 0 };
    let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    if ok == 0 {
        return None;
    }
    // On Windows, kernel time includes idle time.
    let idle_u = idle.u64();
    let total_u = kernel.u64().saturating_add(user.u64());
    Some((idle_u, total_u))
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn sample_cpu_totals() -> Option<(u64, u64)> {
    None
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "windows")]
fn read_meminfo() -> (u32, f64, f64) {
    #[repr(C)]
    struct MemoryStatusEx {
        dw_length: u32,
        dw_memory_load: u32,
        ull_total_phys: u64,
        ull_avail_phys: u64,
        ull_total_page_file: u64,
        ull_avail_page_file: u64,
        ull_total_virtual: u64,
        ull_avail_virtual: u64,
        ull_avail_extended_virtual: u64,
    }
    extern "system" {
        fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut st = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    if unsafe { GlobalMemoryStatusEx(&mut st) } == 0 || st.ull_total_phys == 0 {
        return (0, 0.0, 0.0);
    }
    let used = st.ull_total_phys.saturating_sub(st.ull_avail_phys);
    let pct = ((used as f64 / st.ull_total_phys as f64) * 100.0).round() as u32;
    let b_to_gb = 1024.0 * 1024.0 * 1024.0;
    (
        pct.min(100),
        ((used as f64 / b_to_gb) * 10.0).round() / 10.0,
        ((st.ull_total_phys as f64 / b_to_gb) * 10.0).round() / 10.0,
    )
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn read_meminfo() -> (u32, f64, f64) {
    (0, 0.0, 0.0)
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "windows")]
fn read_battery() -> (bool, Option<u32>, bool) {
    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }
    extern "system" {
        fn GetSystemPowerStatus(lp_system_power_status: *mut SystemPowerStatus) -> i32;
    }
    let mut sps = SystemPowerStatus {
        ac_line_status: 255,
        battery_flag: 255,
        battery_life_percent: 255,
        system_status_flag: 0,
        battery_life_time: u32::MAX,
        battery_full_life_time: u32::MAX,
    };
    if unsafe { GetSystemPowerStatus(&mut sps) } == 0 {
        return (false, None, false);
    }
    if (sps.battery_flag & 128) != 0 || sps.battery_flag == 255 || sps.battery_life_percent > 100 {
        return (false, None, false);
    }
    let charging = sps.ac_line_status == 1 || (sps.battery_flag & 8) != 0;
    (true, Some((sps.battery_life_percent as u32).min(100)), charging)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn read_battery() -> (bool, Option<u32>, bool) {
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
fn run_cmd_stdout(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
fn compact_device_label(desc: &str) -> String {
    desc.replace("Cannon Point-LP High Definition Audio Controller ", "")
        .replace("High Definition Audio Controller ", "")
        .trim()
        .to_string()
}

#[cfg(target_os = "linux")]
pub fn set_master_volume(percent: u32) -> Result<(), String> {
    let clamped = percent.min(150);
    run_pactl(&["set-sink-volume", "@DEFAULT_SINK@", &format!("{clamped}%")])
}

#[cfg(target_os = "linux")]
pub fn set_master_mute(muted: bool) -> Result<(), String> {
    run_pactl(&[
        "set-sink-mute",
        "@DEFAULT_SINK@",
        if muted { "1" } else { "0" },
    ])
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
pub fn set_mic_volume(percent: u32) -> Result<(), String> {
    let clamped = percent.min(150);
    run_pactl(&[
        "set-source-volume",
        "@DEFAULT_SOURCE@",
        &format!("{clamped}%"),
    ])
}

#[cfg(target_os = "linux")]
pub fn set_mic_mute(muted: bool) -> Result<(), String> {
    run_pactl(&[
        "set-source-mute",
        "@DEFAULT_SOURCE@",
        if muted { "1" } else { "0" },
    ])
}

#[cfg(target_os = "linux")]
pub fn set_app_volume(index: u32, percent: u32) -> Result<(), String> {
    let clamped = percent.min(150);
    run_pactl(&[
        "set-sink-input-volume",
        &index.to_string(),
        &format!("{clamped}%"),
    ])
}

#[cfg(target_os = "linux")]
pub fn set_app_mute(index: u32, muted: bool) -> Result<(), String> {
    run_pactl(&[
        "set-sink-input-mute",
        &index.to_string(),
        if muted { "1" } else { "0" },
    ])
}

#[cfg(target_os = "linux")]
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

// ---------- Windows Core Audio (COM IAudioEndpointVolume) ----------

#[cfg(target_os = "windows")]
mod win_audio {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xBCDE0395,
        data2: 0xE52F,
        data3: 0x467C,
        data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
    };
    const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xA95664D2,
        data2: 0x9614,
        data3: 0x4F35,
        data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
    };
    const IID_IAUDIO_ENDPOINT_VOLUME: Guid = Guid {
        data1: 0x5CDF2C82,
        data2: 0x841E,
        data3: 0x4546,
        data4: [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A],
    };

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_ALL: u32 = 0x17;
    const RPC_E_CHANGED_MODE: i32 = -2147417850; // 0x80010106

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
    }

    struct ComGuard(bool);
    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    struct ComPtr(*mut c_void);
    impl Drop for ComPtr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let vtbl = *(self.0 as *const *const usize);
                    let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                        std::mem::transmute(*vtbl.add(2));
                    release(self.0);
                }
            }
        }
    }

    unsafe fn with_endpoint<T>(
        data_flow: i32,
        role: i32,
        f: impl FnOnce(*mut c_void) -> Result<T, String>,
    ) -> Result<T, String> {
        let hr_init = CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED);
        let should_uninit = hr_init == 0 || hr_init == 1;
        if hr_init < 0 && hr_init != RPC_E_CHANGED_MODE {
            return Err(format!("CoInitializeEx failed: 0x{:08x}", hr_init as u32));
        }
        let _guard = ComGuard(should_uninit);

        let mut enum_raw: *mut c_void = null_mut();
        let hr = CoCreateInstance(
            &CLSID_MM_DEVICE_ENUMERATOR,
            null_mut(),
            CLSCTX_ALL,
            &IID_IMM_DEVICE_ENUMERATOR,
            &mut enum_raw,
        );
        if hr < 0 || enum_raw.is_null() {
            return Err(format!("IMMDeviceEnumerator failed: 0x{:08x}", hr as u32));
        }
        let enumerator = ComPtr(enum_raw);

        let vtbl_enum = *(enumerator.0 as *const *const usize);
        let get_default: unsafe extern "system" fn(
            *mut c_void,
            i32,
            i32,
            *mut *mut c_void,
        ) -> i32 = std::mem::transmute(*vtbl_enum.add(4));

        let mut dev_raw: *mut c_void = null_mut();
        let hr = get_default(enumerator.0, data_flow, role, &mut dev_raw);
        if hr < 0 || dev_raw.is_null() {
            return Err(format!("GetDefaultAudioEndpoint failed: 0x{:08x}", hr as u32));
        }
        let device = ComPtr(dev_raw);

        let vtbl_dev = *(device.0 as *const *const usize);
        let activate: unsafe extern "system" fn(
            *mut c_void,
            *const Guid,
            u32,
            *mut c_void,
            *mut *mut c_void,
        ) -> i32 = std::mem::transmute(*vtbl_dev.add(3));

        let mut ep_raw: *mut c_void = null_mut();
        let hr = activate(
            device.0,
            &IID_IAUDIO_ENDPOINT_VOLUME,
            CLSCTX_ALL,
            null_mut(),
            &mut ep_raw,
        );
        if hr < 0 || ep_raw.is_null() {
            return Err(format!("Activate IAudioEndpointVolume failed: 0x{:08x}", hr as u32));
        }
        let endpoint = ComPtr(ep_raw);
        f(endpoint.0)
    }

    pub fn read_endpoint(capture: bool) -> Option<(u32, bool)> {
        let (flow, role) = if capture { (1, 2) } else { (0, 1) };
        unsafe {
            with_endpoint(flow, role, |ep| {
                let vtbl = *(ep as *const *const usize);
                let get_vol: unsafe extern "system" fn(*mut c_void, *mut f32) -> i32 =
                    std::mem::transmute(*vtbl.add(9));
                let get_mute: unsafe extern "system" fn(*mut c_void, *mut i32) -> i32 =
                    std::mem::transmute(*vtbl.add(15));

                let mut level = 0.0f32;
                let mut muted = 0i32;
                let hr1 = get_vol(ep, &mut level);
                let hr2 = get_mute(ep, &mut muted);
                if hr1 < 0 || hr2 < 0 {
                    return Err("read endpoint failed".to_string());
                }
                let pct = (level.clamp(0.0, 1.0) * 100.0).round() as u32;
                Ok((pct, muted != 0))
            })
            .ok()
        }
    }

    pub fn set_volume(capture: bool, percent: u32) -> Result<(), String> {
        let (flow, role) = if capture { (1, 2) } else { (0, 1) };
        let level = (percent.min(100) as f32) / 100.0;
        unsafe {
            with_endpoint(flow, role, |ep| {
                let vtbl = *(ep as *const *const usize);
                let set_vol: unsafe extern "system" fn(*mut c_void, f32, *const Guid) -> i32 =
                    std::mem::transmute(*vtbl.add(7));
                let hr = set_vol(ep, level, std::ptr::null());
                if hr < 0 {
                    return Err(format!("SetMasterVolumeLevelScalar failed: 0x{:08x}", hr as u32));
                }
                Ok(())
            })
        }
    }

    pub fn set_mute(capture: bool, muted: bool) -> Result<(), String> {
        let (flow, role) = if capture { (1, 2) } else { (0, 1) };
        unsafe {
            with_endpoint(flow, role, |ep| {
                let vtbl = *(ep as *const *const usize);
                let set_mute_fn: unsafe extern "system" fn(*mut c_void, i32, *const Guid) -> i32 =
                    std::mem::transmute(*vtbl.add(14));
                let hr = set_mute_fn(ep, if muted { 1 } else { 0 }, std::ptr::null());
                if hr < 0 {
                    return Err(format!("SetMute failed: 0x{:08x}", hr as u32));
                }
                Ok(())
            })
        }
    }
}

#[cfg(target_os = "windows")]
pub fn get_audio_state() -> AudioState {
    let out = win_audio::read_endpoint(false);
    let mic = win_audio::read_endpoint(true);
    let (available, master_volume, master_muted) = match out {
        Some((v, m)) => (true, v, m),
        None => (false, 0, false),
    };
    let sinks = if available {
        vec![AudioDevice {
            name: "default".to_string(),
            label: "System Output".to_string(),
            volume: master_volume,
            muted: master_muted,
            is_default: true,
        }]
    } else {
        Vec::new()
    };
    let (mic_available, mic_volume, mic_muted) = match mic {
        Some((v, m)) => (true, v, m),
        None => (false, 0, false),
    };
    AudioState {
        available,
        sinks,
        default_sink: if available { "default".to_string() } else { String::new() },
        master_volume,
        master_muted,
        mic_available,
        mic_volume,
        mic_muted,
        apps: Vec::new(),
    }
}

#[cfg(target_os = "windows")]
pub fn set_master_volume(percent: u32) -> Result<(), String> {
    win_audio::set_volume(false, percent)
}

#[cfg(target_os = "windows")]
pub fn set_master_mute(muted: bool) -> Result<(), String> {
    win_audio::set_mute(false, muted)
}

#[cfg(target_os = "windows")]
pub fn set_default_sink(_name: &str) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
pub fn set_mic_volume(percent: u32) -> Result<(), String> {
    win_audio::set_volume(true, percent)
}

#[cfg(target_os = "windows")]
pub fn set_mic_mute(muted: bool) -> Result<(), String> {
    win_audio::set_mute(true, muted)
}

#[cfg(target_os = "windows")]
pub fn set_app_volume(_index: u32, _percent: u32) -> Result<(), String> {
    Err("Per-app volume is not available on Windows yet".to_string())
}

#[cfg(target_os = "windows")]
pub fn set_app_mute(_index: u32, _muted: bool) -> Result<(), String> {
    Err("Per-app mute is not available on Windows yet".to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn get_audio_state() -> AudioState {
    AudioState {
        available: false,
        sinks: Vec::new(),
        default_sink: String::new(),
        master_volume: 0,
        master_muted: false,
        mic_available: false,
        mic_volume: 0,
        mic_muted: false,
        apps: Vec::new(),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set_master_volume(_percent: u32) -> Result<(), String> {
    Err("Audio control unsupported on this OS".to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set_master_mute(_muted: bool) -> Result<(), String> {
    Err("Audio control unsupported on this OS".to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set_default_sink(_name: &str) -> Result<(), String> {
    Err("Audio control unsupported on this OS".to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set_mic_volume(_percent: u32) -> Result<(), String> {
    Err("Audio control unsupported on this OS".to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set_mic_mute(_muted: bool) -> Result<(), String> {
    Err("Audio control unsupported on this OS".to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set_app_volume(_index: u32, _percent: u32) -> Result<(), String> {
    Err("Audio control unsupported on this OS".to_string())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn set_app_mute(_index: u32, _muted: bool) -> Result<(), String> {
    Err("Audio control unsupported on this OS".to_string())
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

#[cfg(target_os = "linux")]
fn is_valid_mpris_bus(name: &str) -> bool {
    name.starts_with("org.mpris.MediaPlayer2.")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "windows")]
pub fn get_media_state() -> MediaState {
    MediaState {
        active: true,
        service: Some("windows-media-keys".to_string()),
        player: "System Media".to_string(),
        status: "Ready".to_string(),
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        volume: None,
    }
}

#[cfg(target_os = "windows")]
pub fn media_control(_service: Option<&str>, action: &str, volume: Option<u32>) -> Result<(), String> {
    if action == "volume" {
        return set_master_volume(volume.unwrap_or(50));
    }

    const VK_MEDIA_NEXT_TRACK: u8 = 0xB0;
    const VK_MEDIA_PREV_TRACK: u8 = 0xB1;
    const VK_MEDIA_PLAY_PAUSE: u8 = 0xB3;
    const KEYEVENTF_KEYUP: u32 = 0x0002;

    #[link(name = "user32")]
    extern "system" {
        fn keybd_event(b_vk: u8, b_scan: u8, dw_flags: u32, dw_extra_info: usize);
    }

    let vk = match action {
        "play_pause" | "play" | "pause" => VK_MEDIA_PLAY_PAUSE,
        "next" => VK_MEDIA_NEXT_TRACK,
        "previous" => VK_MEDIA_PREV_TRACK,
        _ => return Err(format!("unsupported media action `{action}`")),
    };

    unsafe {
        keybd_event(vk, 0, 0, 0);
        keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn get_media_state() -> MediaState {
    MediaState {
        active: false,
        service: None,
        player: "No player".to_string(),
        status: "Stopped".to_string(),
        title: String::new(),
        artist: String::new(),
        album: String::new(),
        volume: None,
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn media_control(_service: Option<&str>, _action: &str, _volume: Option<u32>) -> Result<(), String> {
    Err("Media controls unsupported on this OS".to_string())
}

// ---------- Clipboard read/write ----------

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "windows")]
mod win_clip {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;

    #[link(name = "user32")]
    extern "system" {
        fn OpenClipboard(h_wnd_new_owner: *mut c_void) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(u_format: u32) -> *mut c_void;
        fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
        fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(h_mem: *mut c_void) -> i32;
    }

    pub fn read_text() -> Option<String> {
        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return None;
            }
            let handle = GetClipboardData(CF_UNICODETEXT);
            let result = if !handle.is_null() {
                let ptr = GlobalLock(handle) as *const u16;
                if !ptr.is_null() {
                    let mut len = 0usize;
                    while *ptr.add(len) != 0 && len < 8192 {
                        len += 1;
                    }
                    let slice = std::slice::from_raw_parts(ptr, len);
                    let text = String::from_utf16_lossy(slice);
                    GlobalUnlock(handle);
                    let trimmed = text.trim();
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.chars().take(2048).collect())
                    }
                } else {
                    None
                }
            } else {
                None
            };
            CloseClipboard();
            result
        }
    }

    pub fn write_text(text: &str) -> Result<(), String> {
        let mut utf16: Vec<u16> = text.encode_utf16().collect();
        utf16.push(0);
        let bytes = utf16.len() * std::mem::size_of::<u16>();

        unsafe {
            if OpenClipboard(null_mut()) == 0 {
                return Err("OpenClipboard failed".to_string());
            }
            EmptyClipboard();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
            if hmem.is_null() {
                CloseClipboard();
                return Err("GlobalAlloc failed".to_string());
            }
            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                GlobalFree(hmem);
                CloseClipboard();
                return Err("GlobalLock failed".to_string());
            }
            std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
            GlobalUnlock(hmem);
            let res = SetClipboardData(CF_UNICODETEXT, hmem);
            CloseClipboard();
            if res.is_null() {
                GlobalFree(hmem);
                return Err("SetClipboardData failed".to_string());
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
pub fn read_system_clipboard() -> Option<String> {
    win_clip::read_text()
}

#[cfg(target_os = "windows")]
pub fn write_system_clipboard(text: &str) -> Result<(), String> {
    win_clip::write_text(text)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn read_system_clipboard() -> Option<String> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn write_system_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard unsupported on this OS".to_string())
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

#[derive(Debug, Clone, Serialize)]
pub struct SpeedTestResult {
    pub ping_ms: Option<f64>,
    pub download_mbps: Option<f64>,
    pub upload_mbps: Option<f64>,
    pub server: String,
    pub error: Option<String>,
}

fn measure_ping(host: &str) -> Option<f64> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;

        let out = Command::new("ping")
            .args(["-n", "3", "-w", "2000", host])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        // Windows output: "... Average = 14ms" (or localized, look for last "= <num>ms")
        for line in stdout.lines().rev() {
            if let Some(last_eq) = line.rsplit('=').next() {
                let digits = last_eq
                    .trim()
                    .trim_end_matches("ms")
                    .trim()
                    .replace('<', "");
                if let Ok(avg) = digits.parse::<f64>() {
                    return Some((avg * 10.0).round() / 10.0);
                }
            }
        }
        return None;
    }

    #[cfg(not(target_os = "windows"))]
    {
        let out = Command::new("ping")
            .args(["-c", "3", "-W", "2", host])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            if let Some(rest) = line.split('=').nth(1) {
                // format: " 12.345/14.567/18.901/2.345 ms"
                let parts: Vec<&str> = rest.trim().split('/').collect();
                if parts.len() >= 2 {
                    if let Ok(avg) = parts[1].trim().parse::<f64>() {
                        return Some((avg * 10.0).round() / 10.0);
                    }
                }
            }
        }
        None
    }
}

fn null_sink_path() -> &'static str {
    if cfg!(target_os = "windows") {
        "NUL"
    } else {
        "/dev/null"
    }
}

fn curl_program() -> &'static str {
    if cfg!(target_os = "windows") {
        "curl.exe"
    } else {
        "curl"
    }
}

fn configure_hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn measure_download_mbps() -> Result<f64, String> {
    let mut cmd = Command::new(curl_program());
    cmd.args([
        "-sS",
        "-o",
        null_sink_path(),
        "-w",
        "%{speed_download}",
        "--max-time",
        "8",
        "https://speed.cloudflare.com/__down?bytes=8000000",
    ]);
    configure_hidden(&mut cmd);
    let out = cmd.output().map_err(|e| format!("curl failed: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Download test failed".to_string()
        } else {
            err
        });
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let bytes_per_sec = raw
        .trim()
        .parse::<f64>()
        .map_err(|_| "Invalid download speed output".to_string())?;
    let mbps = (bytes_per_sec * 8.0) / 1_000_000.0;
    Ok((mbps * 100.0).round() / 100.0)
}

fn measure_upload_mbps() -> Result<f64, String> {
    let mut cmd = Command::new(curl_program());
    cmd.args([
        "-sS",
        "-o",
        null_sink_path(),
        "-w",
        "%{speed_upload}",
        "--max-time",
        "8",
        "-X",
        "POST",
        "--data-binary",
        "@-",
        "https://speed.cloudflare.com/__up",
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    configure_hidden(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("curl failed: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        // Send 1.5 MB payload for upload speed measurement
        let chunk = vec![0u8; 64 * 1024];
        for _ in 0..24 {
            if stdin.write_all(&chunk).is_err() {
                break;
            }
        }
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("curl wait failed: {e}"))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "Upload test failed".to_string()
        } else {
            err
        });
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let bytes_per_sec = raw
        .trim()
        .parse::<f64>()
        .map_err(|_| "Invalid upload speed output".to_string())?;
    let mbps = (bytes_per_sec * 8.0) / 1_000_000.0;
    Ok((mbps * 100.0).round() / 100.0)
}

pub fn run_speed_test(ping_only: bool) -> SpeedTestResult {
    let ping_ms = measure_ping("1.1.1.1").or_else(|| measure_ping("8.8.8.8"));
    if ping_only {
        return SpeedTestResult {
            ping_ms,
            download_mbps: None,
            upload_mbps: None,
            server: "Cloudflare (1.1.1.1)".to_string(),
            error: if ping_ms.is_none() {
                Some("No internet connection or ICMP blocked".to_string())
            } else {
                None
            },
        };
    }

    let mut errors = Vec::new();
    let download_mbps = match measure_download_mbps() {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(e);
            None
        }
    };
    let upload_mbps = match measure_upload_mbps() {
        Ok(v) => Some(v),
        Err(e) => {
            errors.push(e);
            None
        }
    };

    let error = if errors.is_empty() {
        None
    } else if download_mbps.is_none() && upload_mbps.is_none() && ping_ms.is_none() {
        Some("Offline or speed test server unreachable".to_string())
    } else {
        Some(errors.join(" · "))
    };

    SpeedTestResult {
        ping_ms,
        download_mbps,
        upload_mbps,
        server: "Cloudflare".to_string(),
        error,
    }
}
