use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppRecord {
    pub name: String,
    pub publisher: String,
    pub version: String,
    pub source: String,
    pub install_date: String,
    pub uninstall_date: String,
    pub last_used: String,
    pub active_uptime: String,
    pub size_mb: f64,
    pub install_location: String,
    pub status: String,
}

#[derive(Default, Serialize, Deserialize)]
pub struct HistoryStore {
    pub last_scan: String,
    pub apps: BTreeMap<String, AppRecord>,
}

pub fn get_history_path() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_else(|_| PathBuf::from("."))
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("app_history.json")
}

pub fn format_reg_date(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() == 8 {
        if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y%m%d") {
            return date.format("%Y-%m-%d").to_string();
        }
    }
    "Unknown".to_string()
}

pub fn format_duration(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{}h {}m", hours, mins)
    } else if mins > 0 {
        format!("{}m {}s", mins, secs)
    } else {
        format!("{}s", secs)
    }
}
