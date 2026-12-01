#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;

use catalog::{APPS, AppId, AppSpec};
use eframe::egui::{self, Color32, RichText, Vec2};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

const SETTINGS_KEY: &str = "app_locations";
const BACKGROUND: Color32 = Color32::from_rgb(20, 23, 30);
const SURFACE: Color32 = Color32::from_rgb(29, 34, 44);
const BORDER: Color32 = Color32::from_rgb(49, 56, 69);
const TEXT: Color32 = Color32::from_rgb(235, 239, 246);
const MUTED: Color32 = Color32::from_rgb(161, 174, 193);

#[derive(Default, Deserialize, Serialize)]
struct Preferences {
    paths: BTreeMap<AppId, PathBuf>,
}

enum Location {
    Ready(PathBuf),
    Unavailable(PathBuf),
    Missing,
}

struct PathEditor {
    id: AppId,
    name: &'static str,
    path: PathBuf,
    text: String,
    error: Option<&'static str>,
}

enum CardAction {
    Edit,
    Launch,
}

struct Studio {
    preferences: Preferences,
    locations: BTreeMap<AppId, Location>,
    editor: Option<PathEditor>,
    status: String,
}

impl Studio {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = SURFACE;
        visuals.override_text_color = Some(TEXT);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(42, 48, 60);
        visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
        visuals.hyperlink_color = Color32::from_rgb(158, 195, 253);
        cc.egui_ctx.set_visuals(visuals);
        let mut studio = Self {
            preferences: cc
                .storage
                .and_then(|storage| eframe::get_value(storage, SETTINGS_KEY))
                .unwrap_or_default(),
            locations: BTreeMap::new(),
            editor: None,
            status: String::new(),
        };
        studio.rescan();
        studio
    }

    fn rescan(&mut self) {
        self.locations = APPS
            .iter()
            .map(|app| {
                let location = match self.preferences.paths.get(&app.id) {
                    Some(path) if catalog::usable_path(path) => Location::Ready(path.clone()),
                    Some(path) => Location::Unavailable(path.clone()),
                    None => catalog::discover(app.id).map_or(Location::Missing, Location::Ready),
                };
                (app.id, location)
            })
            .collect();
    }

    fn handle_card_action(&mut self, app: &AppSpec, action: CardAction) {
        match action {
            CardAction::Edit => {
                let path = match &self.locations[&app.id] {
                    Location::Ready(path) | Location::Unavailable(path) => path.clone(),
                    Location::Missing => PathBuf::new(),
                };
                self.editor = Some(PathEditor {
                    id: app.id,
                    name: app.name,
                    text: path.display().to_string(),
                    path,
                    error: None,
                });
            }
            CardAction::Launch => {
                let Location::Ready(path) = &self.locations[&app.id] else {
                    return;
                };
                self.status = match catalog::launch(path) {
                    Ok(mut child) => {
                        std::thread::spawn(move || child.wait());
                        format!("Opened {}.", app.name)
                    }
                    Err(error) => {
                        self.rescan();
                        format!("Could not open {}. {error}", app.name)
                    }
                };
            }
        }
    }

    fn path_editor(&mut self, ctx: &egui::Context) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("app_path")).show(ctx, |ui| {
            ui.set_width(476.0);
            ui.heading(format!("Locate {}", editor.name));
            ui.add_space(8.0);
            ui.label("App location");
            ui.horizontal(|ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut editor.text).desired_width(350.0))
                    .changed()
                {
                    editor.path = PathBuf::from(editor.text.trim());
                    editor.error = None;
                }
                if ui.button("Browse…").clicked() {
                    let mut dialog = rfd::FileDialog::new().set_title(editor.name);
                    if let Some(folder) = editor.path.parent().filter(|folder| folder.is_dir()) {
                        dialog = dialog.set_directory(folder);
                    }
                    #[cfg(windows)]
                    let dialog = dialog.add_filter("Application", &["exe"]);
                    if let Some(path) = dialog.pick_file() {
                        editor.text = path.display().to_string();
                        editor.path = path;
                        editor.error = None;
                    }
                }
            });
            if let Some(error) = editor.error {
                ui.colored_label(Color32::LIGHT_RED, error);
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        self.preferences.paths.contains_key(&editor.id),
                        egui::Button::new("Use automatic location"),
                    )
                    .clicked()
                {
                    self.preferences.paths.remove(&editor.id);
                    self.status = format!("Reset the location for {}.", editor.name);
                    close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Save").clicked() {
                        if catalog::usable_path(&editor.path) {
                            self.preferences
                                .paths
                                .insert(editor.id, editor.path.clone());
                            self.status = format!("Saved the location for {}.", editor.name);
                            close = true;
                        } else {
                            editor.error = Some("Choose the full path to an executable or app.");
                        }
                    }
                    close |= ui.button("Cancel").clicked();
                });
            });
        });
        if close || modal.should_close() {
            self.editor = None;
            self.rescan();
        }
    }
}

impl eframe::App for Studio {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, SETTINGS_KEY, &self.preferences);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACKGROUND).inner_margin(24))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("OxyStudio").size(28.0).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Rescan apps").clicked() {
                            self.rescan();
                            self.status = "Checked app locations.".into();
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Applications").color(MUTED).size(14.0));
                ui.add_space(12.0);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    for app in &APPS {
                        if let Some(action) = app_card(ui, app, &self.locations[&app.id]) {
                            self.handle_card_action(app, action);
                        }
                        ui.add_space(10.0);
                    }
                    if !self.status.is_empty() {
                        ui.label(RichText::new(&self.status).color(MUTED));
                    }
                });
            });
        self.path_editor(ui.ctx());
    }
}

fn app_card(ui: &mut egui::Ui, app: &AppSpec, location: &Location) -> Option<CardAction> {
    let [r, g, b] = app.accent;
    let accent = Color32::from_rgb(r, g, b);
    let mut action = None;
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(10)
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 13.0;
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 8, accent.gamma_multiply(0.18));
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    app.mark,
                    egui::FontId::proportional(20.0),
                    accent,
                );
                ui.vertical(|ui| {
                    ui.label(RichText::new(app.name).strong().size(16.0));
                    ui.label(RichText::new(app.description).color(MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if matches!(location, Location::Ready(_))
                        && ui
                            .add(
                                egui::Button::new(RichText::new("Open").color(BACKGROUND).strong())
                                    .fill(accent)
                                    .min_size(Vec2::new(65.0, 25.0)),
                            )
                            .clicked()
                    {
                        action = Some(CardAction::Launch);
                    }
                    let label = match location {
                        Location::Ready(_) => "Change path",
                        _ => "Locate…",
                    };
                    if ui.button(label).clicked() {
                        action = Some(CardAction::Edit);
                    }
                });
            });
            ui.add_space(7.0);
            ui.horizontal(|ui| {
                let (label, color, path) = match location {
                    Location::Ready(path) => ("Ready", Color32::LIGHT_GREEN, Some(path)),
                    Location::Unavailable(path) => {
                        ("Location unavailable", Color32::LIGHT_RED, Some(path))
                    }
                    Location::Missing => ("App location needed", MUTED, None),
                };
                let status = ui.colored_label(color, label);
                if let Some(path) = path {
                    status.on_hover_text(path.display().to_string());
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.hyperlink_to("Downloads", app.releases)
                        .on_hover_text(format!("View {} releases on GitHub", app.name));
                });
            });
        });
    action
}

fn main() -> eframe::Result {
    eframe::run_native(
        "OxyStudio",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([760.0, 503.0])
                .with_min_inner_size([620.0, 458.0])
                .with_app_id("io.github.crisprintsstuff.OxyStudio"),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(Studio::new(cc)))),
    )
}
