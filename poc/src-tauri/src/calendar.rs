// Persistent local calendar scheduling and day-of desktop reminders.
//
// Events are stored in `<app_config_dir>/calendar.json`. A lightweight
// background checker evaluates due reminders every 20 seconds using local
// system time and dispatches native desktop notifications via `notify-send`.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const CALENDAR_FILE: &str = "calendar.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CalendarEvent {
    pub id: String,
    /// Local date in `YYYY-MM-DD` format.
    pub date: String,
    /// Local 24-hour time in `HH:MM` format.
    pub time: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_true")]
    pub remind: bool,
    #[serde(default)]
    pub remind_before_min: u32,
    #[serde(default)]
    pub reminded: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewCalendarEvent {
    pub date: String,
    pub time: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_true")]
    pub remind: bool,
    #[serde(default)]
    pub remind_before_min: u32,
}

pub fn calendar_path(config_dir: Option<&Path>) -> PathBuf {
    match config_dir {
        Some(dir) => dir.join(CALENDAR_FILE),
        None => PathBuf::from(CALENDAR_FILE),
    }
}

pub fn load_events(config_dir: Option<&Path>) -> Vec<CalendarEvent> {
    let path = calendar_path(config_dir);
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut events = serde_json::from_str::<Vec<CalendarEvent>>(&raw).unwrap_or_default();
    sort_events(&mut events);
    events
}

pub fn save_events(config_dir: Option<&Path>, events: &[CalendarEvent]) -> Result<(), String> {
    let path = calendar_path(config_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
    }
    let text = serde_json::to_string_pretty(events).map_err(|e| format!("serialise: {e}"))?;
    std::fs::write(&path, format!("{text}\n")).map_err(|e| format!("write {}: {e}", path.display()))
}

pub fn sort_events(events: &mut [CalendarEvent]) {
    events.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.time.cmp(&b.time)));
}

pub fn validate_date(date: &str) -> bool {
    let bytes = date.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(|b| b.is_ascii_digit())
        && bytes[5..7].iter().all(|b| b.is_ascii_digit())
        && bytes[8..10].iter().all(|b| b.is_ascii_digit())
}

pub fn parse_hhmm(time: &str) -> Option<u32> {
    let (h, m) = time.trim().split_once(':')?;
    let hh = h.parse::<u32>().ok()?;
    let mm = m.parse::<u32>().ok()?;
    if hh < 24 && mm < 60 {
        Some(hh * 60 + mm)
    } else {
        None
    }
}

pub fn current_local_date_time() -> Option<(String, u32)> {
    let out = Command::new("date").arg("+%Y-%m-%d %H:%M").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (d, t) = text.trim().split_once(' ')?;
    let mins = parse_hhmm(t)?;
    Some((d.to_string(), mins))
}

/// Find events that are due on `now_date` at `now_min` and mark them `reminded`.
/// Returns the newly triggered events.
pub fn collect_due_reminders(
    events: &mut [CalendarEvent],
    now_date: &str,
    now_min: u32,
) -> Vec<CalendarEvent> {
    let mut due = Vec::new();
    for ev in events.iter_mut() {
        if !ev.remind || ev.reminded || ev.date != now_date {
            continue;
        }
        let Some(ev_min) = parse_hhmm(&ev.time) else {
            continue;
        };
        let trigger_min = ev_min.saturating_sub(ev.remind_before_min);
        if now_min >= trigger_min {
            ev.reminded = true;
            due.push(ev.clone());
        }
    }
    due
}

pub fn send_desktop_notification(ev: &CalendarEvent) {
    let summary = format!("Mello Reminder: {}", ev.title);
    let body = if ev.notes.trim().is_empty() {
        format!("Scheduled for {} at {}", ev.date, ev.time)
    } else {
        format!("{} at {} · {}", ev.date, ev.time, ev.notes.trim())
    };
    let _ = Command::new("notify-send")
        .args(["-a", "Mello", "-u", "normal", &summary, &body])
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(date: &str, time: &str, before: u32) -> CalendarEvent {
        CalendarEvent {
            id: "ev-1".to_string(),
            date: date.to_string(),
            time: time.to_string(),
            title: "Project demo".to_string(),
            notes: "Meet".to_string(),
            remind: true,
            remind_before_min: before,
            reminded: false,
        }
    }

    #[test]
    fn reminder_fires_on_scheduled_day_and_time_once() {
        let mut events = vec![sample("2026-12-05", "14:30", 15)];

        // Different day -> does not fire
        assert!(collect_due_reminders(&mut events, "2026-12-04", 14 * 60 + 30).is_empty());

        // Same day before 14:15 -> does not fire
        assert!(collect_due_reminders(&mut events, "2026-12-05", 14 * 60 + 10).is_empty());

        // Same day at 14:15 -> fires once
        let fired = collect_due_reminders(&mut events, "2026-12-05", 14 * 60 + 15);
        assert_eq!(fired.len(), 1);
        assert!(events[0].reminded);

        // Subsequent check -> does not fire again
        assert!(collect_due_reminders(&mut events, "2026-12-05", 14 * 60 + 30).is_empty());
    }

    #[test]
    fn date_and_time_validation() {
        assert!(validate_date("2026-12-02"));
        assert!(!validate_date("2026-12-2"));
        assert_eq!(parse_hhmm("09:30"), Some(570));
        assert_eq!(parse_hhmm("25:00"), None);
    }
}
