use crate::models::{format_duration, get_history_path, AppRecord, HistoryStore};
use crate::sources::{find_folder_exes, scan_prefetch_times, scan_registry_apps, scan_store_apps};
use chrono::{DateTime, Local};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use sysinfo::System;

pub fn perform_full_scan() -> HistoryStore {
    let history_path = get_history_path();
    let mut store: HistoryStore = fs::read_to_string(&history_path)
        .ok()
        .and_then(|data| serde_json::from_str(&data).ok())
        .unwrap_or_default();

    let now_str = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let today_str = Local::now().format("%Y-%m-%d").to_string();

    let mut sys = System::new_all();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let now_secs = Local::now().timestamp() as u64;

    let mut running_map: HashMap<String, u64> = HashMap::new();
    for process in sys.processes().values() {
        let proc_name = process.name().to_string_lossy().to_lowercase();
        let clean_name = proc_name.trim_end_matches(".exe").to_string();
        let start = process.start_time();
        let uptime = if start > 0 { now_secs.saturating_sub(start) } else { 0 };
        running_map.entry(clean_name).and_modify(|e| *e = (*e).max(uptime)).or_insert(uptime);
    }

    let prefetch_times = scan_prefetch_times();
    let mut current_apps: BTreeMap<String, AppRecord> = BTreeMap::new();
    scan_registry_apps(&mut current_apps);
    scan_store_apps(&mut current_apps);

    let current_keys: HashSet<String> = current_apps.keys().cloned().collect();

    for (key, mut app) in current_apps {
        let lower_key = key.to_lowercase();
        let folder_exes = find_folder_exes(&app.install_location);

        let mut is_running = false;
        let mut session_secs = 0;
        for (proc_name, &uptime) in &running_map {
            let name_match = proc_name.len() >= 3 && lower_key.contains(proc_name);
            let exe_match = folder_exes.iter().any(|exe| exe == proc_name);
            if name_match || exe_match {
                is_running = true;
                session_secs = session_secs.max(uptime);
            }
        }

        if is_running {
            app.status = "Running".to_string();
            app.last_used = now_str.clone();
            app.active_uptime = format_duration(session_secs);
        } else {
            app.status = "Installed".to_string();
            app.active_uptime = "-".to_string();
            let mut best_pf: Option<DateTime<Local>> = None;

            for (pf_name, &pf_time) in &prefetch_times {
                let name_match = pf_name.len() >= 3 && lower_key.contains(pf_name);
                let exe_match = folder_exes.iter().any(|exe| exe == pf_name);
                if (name_match || exe_match) && best_pf.map_or(true, |prev| pf_time > prev) {
                    best_pf = Some(pf_time);
                }
            }

            if let Some(dt) = best_pf {
                app.last_used = dt.format("%Y-%m-%d %H:%M:%S").to_string();
            } else if let Some(prev) = store.apps.get(&key) {
                app.last_used = prev.last_used.clone();
            }
        }

        if app.install_date == "Unknown" {
            if let Some(prev) = store.apps.get(&key) {
                if prev.install_date != "Unknown" { app.install_date = prev.install_date.clone(); }
            }
        }
        store.apps.insert(key, app);
    }

    for (key, record) in store.apps.iter_mut() {
        if !current_keys.contains(key) && record.status != "Uninstalled" {
            record.status = "Uninstalled".to_string();
            record.uninstall_date = today_str.clone();
            record.active_uptime = "-".to_string();
        }
    }

    store.last_scan = now_str;
    if let Ok(json) = serde_json::to_string_pretty(&store) {
        let _ = fs::write(&history_path, json);
    }
    store
}
