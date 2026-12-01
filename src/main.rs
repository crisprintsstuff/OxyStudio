#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod studio_ui;

use catalog::{APPS, AppId, AppSpec};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

const SETTINGS_KEY: &str = "app_locations";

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

enum AppAction {
    Edit,
    Launch,
}

struct Studio {
    preferences: Preferences,
    locations: BTreeMap<AppId, Location>,
    selected: AppId,
    editor: Option<PathEditor>,
    status: String,
}

impl Studio {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(studio_ui::visuals());
        let mut studio = Self {
            preferences: cc
                .storage
                .and_then(|storage| eframe::get_value(storage, SETTINGS_KEY))
                .unwrap_or_default(),
            locations: BTreeMap::new(),
            selected: AppId::Brush,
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

    fn handle_app_action(&mut self, app: &AppSpec, action: AppAction) {
        match action {
            AppAction::Edit => {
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
            AppAction::Launch => {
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
                ui.colored_label(studio_ui::WARNING, error);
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
                    if ui.add(studio_ui::primary_button("Save")).clicked() {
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
        self.show_launcher(ui);
        self.path_editor(ui.ctx());
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "OxyStudio",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([760.0, 366.0])
                .with_min_inner_size([620.0, 340.0])
                .with_app_id("io.github.crisprintsstuff.OxyStudio"),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(Studio::new(cc)))),
    )
}
