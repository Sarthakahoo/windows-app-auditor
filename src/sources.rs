use crate::models::{format_reg_date, get_history_path, AppRecord, HistoryStore};
use chrono::{DateTime, Local};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

pub fn scan_registry_apps(apps: &mut BTreeMap<String, AppRecord>) {
    let paths = [
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
        (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    ];

    for (hive, subkey) in paths {
        if let Ok(root) = RegKey::predef(hive).open_subkey(subkey) {
            for item in root.enum_keys().flatten() {
                if let Ok(app_key) = root.open_subkey(&item) {
                    let Ok(raw_name): Result<String, _> = app_key.get_value("DisplayName") else { continue; };
                    let name = raw_name.trim().to_string();
                    if name.is_empty() || app_key.get_value::<u32, _>("SystemComponent").unwrap_or(0) == 1 {
                        continue;
                    }

                    let publisher = app_key.get_value("Publisher").unwrap_or_else(|_| "Unknown".to_string());
                    let version = app_key.get_value("DisplayVersion").unwrap_or_else(|_| "-".to_string());
                    let raw_date: String = app_key.get_value("InstallDate").unwrap_or_default();
                    let mut loc: String = app_key.get_value("InstallLocation").unwrap_or_default();
                    let size_kb: u32 = app_key.get_value("EstimatedSize").unwrap_or(0);

                    // Fallback: infer install folder from DisplayIcon if InstallLocation is empty
                    if loc.trim().is_empty() {
                        if let Ok(icon) = app_key.get_value::<String, _>("DisplayIcon") {
                            let clean = icon.trim().trim_matches('"').split(',').next().unwrap_or("");
                            if let Some(parent) = Path::new(clean).parent() {
                                if parent.exists() { loc = parent.to_string_lossy().to_string(); }
                            }
                        }
                    }

                    let mut install_date = format_reg_date(&raw_date);
                    if install_date == "Unknown" && !loc.is_empty() {
                        if let Ok(created) = fs::metadata(&loc).and_then(|m| m.created()) {
                            install_date = DateTime::<Local>::from(created).format("%Y-%m-%d").to_string();
                        }
                    }

                    apps.insert(name.clone(), AppRecord {
                        name, publisher, version, source: "Desktop (Win32)".to_string(),
                        install_date, uninstall_date: "-".to_string(), last_used: "Unknown".to_string(),
                        active_uptime: "-".to_string(), size_mb: size_kb as f64 / 1024.0,
                        install_location: loc, status: "Installed".to_string(),
                    });
                }
            }
        }
    }
}

pub fn scan_store_apps(apps: &mut BTreeMap<String, AppRecord>) {
    let ps_cmd = "Get-AppxPackage | Where-Object {$_.IsFramework -eq $false -and $_.SignatureKind -eq 'Store'} | Select-Object Name, Version, InstallLocation | ConvertTo-Json -Compress";
    if let Ok(out) = Command::new("powershell").args(["-NoProfile", "-Command", ps_cmd]).output() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if let Ok(items) = serde_json::from_str::<Vec<serde_json::Value>>(&stdout) {
            for item in items {
                let raw_name = item["Name"].as_str().unwrap_or("");
                if raw_name.is_empty() { continue; }
                let clean_name = raw_name.split('.').last().unwrap_or(raw_name).to_string();
                if clean_name.chars().all(|c| c.is_numeric()) || clean_name.ends_with("Extension") { continue; }

                let version = item["Version"].as_str().unwrap_or("-").to_string();
                let location = item["InstallLocation"].as_str().unwrap_or("").to_string();
                let install_date = fs::metadata(&location).and_then(|m| m.created())
                    .map(|t| DateTime::<Local>::from(t).format("%Y-%m-%d").to_string())
                    .unwrap_or_else(|_| "Unknown".to_string());
                let size_mb = dir_size_mb(Path::new(&location), 2);

                apps.entry(clean_name.clone()).or_insert(AppRecord {
                    name: clean_name, publisher: "Microsoft Store".to_string(), version,
                    source: "Store (UWP)".to_string(), install_date, uninstall_date: "-".to_string(),
                    last_used: "Unknown".to_string(), active_uptime: "-".to_string(),
                    size_mb, install_location: location, status: "Installed".to_string(),
                });
            }
        }
    }
}

pub fn find_folder_exes(dir: &str) -> Vec<String> {
    let mut exes = Vec::new();
    let root = Path::new(dir);
    if dir.is_empty() || !root.exists() { return exes; }
    let mut dirs = vec![root.to_path_buf()];
    if let Ok(entries) = fs::read_dir(root) {
        for e in entries.flatten() { if e.path().is_dir() { dirs.push(e.path()); } }
    }
    for d in dirs {
        if let Ok(entries) = fs::read_dir(d) {
            for e in entries.flatten() {
                let fname = e.file_name().to_string_lossy().to_lowercase();
                if let Some(stem) = fname.strip_suffix(".exe") {
                    if !stem.contains("unins") && !stem.contains("setup") && !stem.contains("update") {
                        exes.push(stem.to_string());
                    }
                }
            }
        }
    }
    exes
}

fn dir_size_mb(path: &Path, depth: u8) -> f64 {
    if depth == 0 || !path.exists() { return 0.0; }
    let mut bytes = 0u64;
    if let Ok(entries) = fs::read_dir(path) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() { bytes += (dir_size_mb(&p, depth - 1) * 1_048_576.0) as u64; }
            else if let Ok(m) = e.metadata() { bytes += m.len(); }
        }
    }
    bytes as f64 / 1_048_576.0
}

pub fn scan_prefetch_times() -> HashMap<String, DateTime<Local>> {
    let mut map = HashMap::new();
    if let Ok(entries) = fs::read_dir(r"C:\Windows\Prefetch") {
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_lowercase();
            if let Some(exe_part) = file_name.strip_suffix(".pf").and_then(|s| s.split(".exe-").next()) {
                if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                    let dt: DateTime<Local> = modified.into();
                    map.entry(exe_part.to_string()).and_modify(|e| { if dt > *e { *e = dt; } }).or_insert(dt);
                }
            }
        }
    }
    map
}

pub fn export_to_csv(store: &HistoryStore) {
    let csv_path = get_history_path().with_file_name("app_audit_report.csv");
    let mut out = String::from("App Name,Status,Installed On,Last Used,Session Duration,Uninstalled On,Size (MB),Publisher,Version,Source,Install Location\n");
    for app in store.apps.values() {
        out.push_str(&format!(
            "\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",\"{}\",{:.1},\"{}\",\"{}\",\"{}\",\"{}\"\n",
            app.name.replace('"', "'"), app.status, app.install_date, app.last_used,
            app.active_uptime, app.uninstall_date, app.size_mb, app.publisher.replace('"', "'"),
            app.version, app.source, app.install_location.replace('"', "'")
        ));
    }
    let _ = fs::write(&csv_path, out);
    let _ = Command::new("explorer").args(["/select,", csv_path.to_str().unwrap_or("")]).spawn();
}
