use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Timer {
    pub timer_id: String,
    pub client_name: String,
    pub task_description: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default)]
    pub started_at: String,
    #[serde(default)]
    pub elapsed_seconds: i64,
    #[serde(default)]
    pub hourly_rate: Option<f64>,
    #[serde(default)]
    pub amount_so_far: f64,
    #[serde(default)]
    pub notes: Option<String>,
}

fn default_status() -> String {
    "running".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClientInfo {
    pub name: String,
    #[serde(default)]
    pub default_hourly_rate: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryRow {
    pub group: String,
    pub sessions: i64,
    pub hours: f64,
    pub amount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummaryResponse {
    pub total_hours: f64,
    pub total_earnings: f64,
    pub total_sessions: i64,
    #[serde(default)]
    pub breakdown: Vec<SummaryRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StopResponse {
    pub client_name: String,
    pub duration_formatted: String,
    pub amount_earned: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogResponse {
    pub date: String,
    pub amount_earned: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportResponse {
    pub message: Option<String>,
    pub csv: Option<String>,
    #[serde(default)]
    pub count: i64,
    #[serde(default)]
    pub total_amount: String,
    #[serde(default)]
    pub total_hours: String,
}

pub fn format_duration(seconds: i64) -> String {
    let clamped = seconds.max(0);
    let h = clamped / 3600;
    let m = (clamped % 3600) / 60;
    let s = clamped % 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m {s}s")
    } else {
        format!("{s}s")
    }
}

pub fn format_tray_elapsed(seconds: i64) -> String {
    let clamped = seconds.max(0);
    let h = clamped / 3600;
    let m = (clamped % 3600) / 60;
    let s = clamped % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else {
        format!("{m}m {s:02}s")
    }
}

pub fn earned_amount(hourly_rate: f64, elapsed_seconds: i64) -> f64 {
    #[cfg(feature = "break-invariant")]
    {
        let _ = (hourly_rate, elapsed_seconds);
        return -1.0;
    }
    #[cfg(not(feature = "break-invariant"))]
    {
        if !hourly_rate.is_finite() || hourly_rate <= 0.0 || elapsed_seconds <= 0 {
            return 0.0;
        }
        hourly_rate * (elapsed_seconds as f64) / 3600.0
    }
}

pub fn resolve_timer_prefix<'a>(timers: &'a [Timer], prefix: &str) -> Result<&'a str, String> {
    if prefix.is_empty() {
        return Err("timer ID prefix cannot be empty".to_string());
    }
    let matches: Vec<&str> = timers
        .iter()
        .map(|t| t.timer_id.as_str())
        .filter(|id| id.starts_with(prefix))
        .collect();
    match matches.len() {
        0 => Err(format!("no running timer matches '{prefix}'")),
        1 => Ok(matches[0]),
        _ => Err(format!(
            "ambiguous ID prefix '{prefix}' matches multiple timers"
        )),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PollMode {
    ActivePopup,
    IdleAc,
    IdleBattery,
    Suspended,
}

impl PollMode {
    pub fn resolve(
        display_on: bool,
        system_awake: bool,
        popup_visible: bool,
        on_battery: bool,
    ) -> Self {
        if !display_on || !system_awake {
            Self::Suspended
        } else if popup_visible {
            Self::ActivePopup
        } else if on_battery {
            Self::IdleBattery
        } else {
            Self::IdleAc
        }
    }

    pub fn interval_and_tolerance_ms(self) -> Option<(u32, u32)> {
        match self {
            Self::ActivePopup => Some((5_000, 1_000)),
            Self::IdleAc => Some((60_000, 5_000)),
            Self::IdleBattery => Some((300_000, 5_000)),
            Self::Suspended => None,
        }
    }
}

pub fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_and_prefix_resolution() {
        assert_eq!(format_duration(30), "30s");
        assert_eq!(format_duration(2712), "45m 12s");
        assert_eq!(format_duration(4980), "1h 23m");

        let timers = vec![
            Timer {
                timer_id: "aaaa-1111".to_string(),
                client_name: "Acme".to_string(),
                task_description: "Work".to_string(),
                status: "running".to_string(),
                started_at: String::new(),
                elapsed_seconds: 120,
                hourly_rate: Some(100.0),
                amount_so_far: 3.33,
                notes: None,
            },
            Timer {
                timer_id: "aaab-2222".to_string(),
                client_name: "Beta".to_string(),
                task_description: "Audit".to_string(),
                status: "paused".to_string(),
                started_at: String::new(),
                elapsed_seconds: 60,
                hourly_rate: None,
                amount_so_far: 0.0,
                notes: None,
            },
        ];
        assert_eq!(resolve_timer_prefix(&timers, "aaaa").unwrap(), "aaaa-1111");
        assert!(resolve_timer_prefix(&timers, "aaa").is_err());
        assert!(resolve_timer_prefix(&timers, "zzz").is_err());
    }
}
