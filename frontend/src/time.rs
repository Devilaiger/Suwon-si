use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use chrono::{TimeZone, Timelike};

static UUID_SEQ: AtomicU64 = AtomicU64::new(0);

pub fn time_of_day_greeting(hour: u32) -> &'static str {
    match hour {
        5..=11 => "Good morning",
        12..=16 => "Good afternoon",
        _ => "Good evening",
    }
}

pub fn current_greeting_for(name: &str) -> String {
    let trimmed = name.trim();
    let display = if trimmed.is_empty() { "Operator" } else { trimmed };
    let hour = chrono::Local::now().hour();
    format!("{}, {}", time_of_day_greeting(hour), display)
}

pub fn compact_relative_age(ts_ms: i64, now_ms: i64) -> Option<String> {
    if ts_ms <= 0 || now_ms <= 0 {
        return None;
    }
    let diff_secs = ((now_ms - ts_ms).max(0)) / 1000;
    if diff_secs < 60 {
        Some("now".into())
    } else if diff_secs < 3600 {
        Some(format!("{}m", diff_secs / 60))
    } else if diff_secs < 86400 {
        Some(format!("{}h", diff_secs / 3600))
    } else if diff_secs < 172800 {
        Some("1d".into())
    } else {
        Some(format!("{}d", diff_secs / 86400))
    }
}

pub fn current_timestamp() -> String {
    chrono::Local::now().format("%I:%M %p").to_string()
}

pub fn current_date_header() -> String {
    chrono::Local::now().format("Today, %B %d").to_string()
}

pub fn uuid_simple() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = UUID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{}", nanos, seq)
}

pub fn local_timezone_label() -> String {
    chrono::Local::now().format("Local (UTC%:z)").to_string()
}

pub fn default_schedule_date_time(offset_mins: i64) -> (String, String) {
    let target = chrono::Local::now() + chrono::Duration::minutes(offset_mins);
    (
        target.format("%Y-%m-%d").to_string(),
        target.format("%H:%M").to_string(),
    )
}

pub fn parse_local_schedule_ms(date_str: &str, time_str: &str) -> Result<i64, String> {
    let combined = format!("{} {}", date_str.trim(), time_str.trim());
    let naive = chrono::NaiveDateTime::parse_from_str(&combined, "%Y-%m-%d %H:%M")
        .map_err(|_| "Enter valid Date (YYYY-MM-DD) and Time (HH:MM, 24h).".to_string())?;
    let local_dt = chrono::Local
        .from_local_datetime(&naive)
        .earliest()
        .ok_or_else(|| "Unable to map local schedule time across timezone transition.".to_string())?;
    Ok(local_dt.timestamp_millis())
}

pub fn format_local_ms(ts_ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ts_ms)
        .map(|utc| utc.with_timezone(&chrono::Local).format("%b %d, %Y %H:%M").to_string())
        .unwrap_or_else(|| "Unknown time".into())
}
