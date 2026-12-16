#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod models;
mod scanner;
mod sources;

use eframe::egui;
use egui_extras::{Column, TableBuilder};
use models::{AppRecord, HistoryStore};
use scanner::perform_full_scan;
use sources::export_to_csv;
use std::cmp::Ordering;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Copy, PartialEq)]
enum SortCol { Name, Status, Installed, LastUsed, Session, Uninstalled, Size, Publisher, Type }

struct AppAuditorGui {
    store: HistoryStore,
    search_query: String,
    status_filter: String,
    selected_app: Option<AppRecord>,
    scan_duration_ms: u128,
    dark_mode: bool,
    sort_col: SortCol,
    sort_asc: bool,
}

impl AppAuditorGui {
    fn new() -> Self {
        let start = std::time::Instant::now();
        let store = perform_full_scan();
        Self {
            store, search_query: String::new(), status_filter: "All".to_string(),
            selected_app: None, scan_duration_ms: start.elapsed().as_millis(),
            dark_mode: true, sort_col: SortCol::Name, sort_asc: true,
        }
    }
}

fn cmp_str_valid(a: &str, b: &str, asc: bool) -> Ordering {
    let a_bad = a == "Unknown" || a == "-";
    let b_bad = b == "Unknown" || b == "-";
    if a_bad && b_bad { return Ordering::Equal; }
    if a_bad { return Ordering::Greater; }
    if b_bad { return Ordering::Less; }
    if asc { a.to_lowercase().cmp(&b.to_lowercase()) } else { b.to_lowercase().cmp(&a.to_lowercase()) }
}

impl eframe::App for AppAuditorGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(if self.dark_mode { egui::Visuals::dark() } else { egui::Visuals::light() });

        egui::TopBottomPanel::top("top_bar").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("Windows App Auditor");
                ui.separator();
                if ui.button("Rescan Now").clicked() {
                    let start = std::time::Instant::now();
                    self.store = perform_full_scan();
                    self.scan_duration_ms = start.elapsed().as_millis();
                }
                if ui.button("Export CSV").clicked() { export_to_csv(&self.store); }
                if ui.button(if self.dark_mode { "☀ Light Mode" } else { "🌙 Dark Mode" }).clicked() {
                    self.dark_mode = !self.dark_mode;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("Scanned in {} ms | Total: {}", self.scan_duration_ms, self.store.apps.len()));
                });
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Search:");
                ui.add(egui::TextEdit::singleline(&mut self.search_query).hint_text("Filter app or publisher...").desired_width(260.0));
                if ui.button("Clear").clicked() { self.search_query.clear(); }
                ui.separator();
                for filter in ["All", "Running", "Installed", "Uninstalled"] {
                    ui.selectable_value(&mut self.status_filter, filter.to_string(), filter);
                }
            });
            ui.add_space(6.0);
        });

        if let Some(app) = self.selected_app.clone() {
            egui::TopBottomPanel::bottom("details_panel").show(ctx, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.strong(format!("Selected: {}", app.name));
                    ui.label(format!("| Publisher: {} | Version: {}", app.publisher, app.version));
                    if !app.install_location.is_empty() && Path::new(&app.install_location).exists() && ui.button("Open Folder").clicked() {
                        let _ = Command::new("explorer").arg(&app.install_location).spawn();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() { self.selected_app = None; }
                    });
                });
                if !app.install_location.is_empty() { ui.label(format!("Path: {}", app.install_location)); }
                ui.add_space(6.0);
            });
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            let query = self.search_query.to_lowercase();
            let mut filtered: Vec<&AppRecord> = self.store.apps.values().filter(|app| {
                (self.status_filter == "All" || app.status == self.status_filter)
                    && (query.is_empty() || app.name.to_lowercase().contains(&query) || app.publisher.to_lowercase().contains(&query))
            }).collect();

            filtered.sort_by(|a, b| match self.sort_col {
                SortCol::Name => cmp_str_valid(&a.name, &b.name, self.sort_asc),
                SortCol::Status => cmp_str_valid(&a.status, &b.status, self.sort_asc),
                SortCol::Installed => cmp_str_valid(&a.install_date, &b.install_date, self.sort_asc),
                SortCol::LastUsed => cmp_str_valid(&a.last_used, &b.last_used, self.sort_asc),
                SortCol::Session => cmp_str_valid(&a.active_uptime, &b.active_uptime, self.sort_asc),
                SortCol::Uninstalled => cmp_str_valid(&a.uninstall_date, &b.uninstall_date, self.sort_asc),
                SortCol::Publisher => cmp_str_valid(&a.publisher, &b.publisher, self.sort_asc),
                SortCol::Type => cmp_str_valid(&a.source, &b.source, self.sort_asc),
                SortCol::Size => {
                    let ord = a.size_mb.partial_cmp(&b.size_mb).unwrap_or(Ordering::Equal);
                    if self.sort_asc { ord } else { ord.reverse() }
                }
            });

            let cols = [
                ("App Name", SortCol::Name, 230.0), ("Status", SortCol::Status, 90.0),
                ("Installed On", SortCol::Installed, 105.0), ("Last Used", SortCol::LastUsed, 145.0),
                ("Session", SortCol::Session, 100.0), ("Uninstalled", SortCol::Uninstalled, 105.0),
                ("Size (MB)", SortCol::Size, 90.0), ("Publisher", SortCol::Publisher, 140.0),
            ];

            let mut table = TableBuilder::new(ui).striped(true).resizable(true);
            for (_, _, w) in cols { table = table.column(Column::initial(w).at_least(65.0)); }
            table.column(Column::remainder())
                .header(26.0, |mut h| {
                    for (title, col, _) in cols {
                        h.col(|ui| {
                            let label = if self.sort_col == col {
                                format!("{} {}", title, if self.sort_asc { "▲" } else { "▼" })
                            } else { title.to_string() };
                            if ui.button(egui::RichText::new(label).strong()).clicked() {
                                if self.sort_col == col { self.sort_asc = !self.sort_asc; }
                                else { self.sort_col = col; self.sort_asc = col != SortCol::Size && col != SortCol::Installed && col != SortCol::LastUsed; }
                            }
                        });
                    }
                    h.col(|ui| {
                        let label = if self.sort_col == SortCol::Type { format!("Type {}", if self.sort_asc { "▲" } else { "▼" }) } else { "Type".to_string() };
                        if ui.button(egui::RichText::new(label).strong()).clicked() {
                            if self.sort_col == SortCol::Type { self.sort_asc = !self.sort_asc; } else { self.sort_col = SortCol::Type; self.sort_asc = true; }
                        }
                    });
                })
                .body(|body| {
                    body.rows(26.0, filtered.len(), |mut row| {
                        let app = filtered[row.index()];
                        row.col(|ui| { if ui.selectable_label(false, &app.name).clicked() { self.selected_app = Some(app.clone()); } });
                        row.col(|ui| {
                            let color = match app.status.as_str() {
                                "Running" => egui::Color32::from_rgb(34, 160, 34),
                                "Uninstalled" => egui::Color32::from_rgb(220, 60, 60),
                                _ => ui.visuals().text_color(),
                            };
                            ui.colored_label(color, &app.status);
                        });
                        row.col(|ui| { ui.label(&app.install_date); });
                        row.col(|ui| { ui.label(&app.last_used); });
                        row.col(|ui| { ui.label(&app.active_uptime); });
                        row.col(|ui| { ui.label(&app.uninstall_date); });
                        row.col(|ui| { ui.label(if app.size_mb > 0.0 { format!("{:.1}", app.size_mb) } else { "-".to_string() }); });
                        row.col(|ui| { ui.label(&app.publisher); });
                        row.col(|ui| { ui.label(&app.source); });
                    });
                });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1150.0, 650.0]).with_title("Windows App Auditor"),
        ..Default::default()
    };
    eframe::run_native("Windows App Auditor", options, Box::new(|_cc| Ok(Box::new(AppAuditorGui::new()))))
}
