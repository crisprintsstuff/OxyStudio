#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod install;
mod launcher_updates;
mod releases;
mod studio_ui;

use catalog::{APPS, AppId, AppSpec};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, sync::mpsc};

const SETTINGS_KEY: &str = "app_locations";

#[derive(Default, Deserialize, Serialize)]
struct Preferences {
    paths: BTreeMap<AppId, PathBuf>,
    #[serde(default)]
    launcher_updates: launcher_updates::Settings,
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
    Install,
    Launch,
    Versions,
}

enum InstallEvent {
    Progress(install::Progress),
    Finished(Result<Option<install::Installed>, String>),
}

struct InstallJob {
    app: AppSpec,
    events: mpsc::Receiver<InstallEvent>,
}

struct Studio {
    preferences: Preferences,
    locations: BTreeMap<AppId, Location>,
    selected: AppId,
    editor: Option<PathEditor>,
    install_job: Option<InstallJob>,
    releases: Option<releases::Picker>,
    launcher_updater: launcher_updates::Updater,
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
            install_job: None,
            releases: None,
            launcher_updater: launcher_updates::Updater::default(),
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
                    None => install::managed(*app)
                        .or_else(|| catalog::discover(app.id))
                        .map_or(Location::Missing, Location::Ready),
                };
                (app.id, location)
            })
            .collect();
    }

    fn handle_app_action(&mut self, app: &AppSpec, action: AppAction, ctx: &egui::Context) {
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
            AppAction::Install => self.start_install(*app, None, ctx),
            AppAction::Versions => {
                let installed = match &self.locations[&app.id] {
                    Location::Ready(path) => install::installed_version(*app, path).map_or(
                        releases::Installation::UnknownVersion,
                        releases::Installation::Version,
                    ),
                    _ => releases::Installation::Missing,
                };
                self.releases = Some(releases::Picker::new(*app, installed, ctx));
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

    fn start_install(
        &mut self,
        app: AppSpec,
        version: Option<semver::Version>,
        ctx: &egui::Context,
    ) {
        if self.install_job.is_some() {
            return;
        }
        let (send, events) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = install::install(app, version.as_ref(), |progress| {
                let _ = send.send(InstallEvent::Progress(progress));
                ctx.request_repaint();
            });
            let _ = send.send(InstallEvent::Finished(
                result.map_err(|error| error.to_string()),
            ));
            ctx.request_repaint();
        });
        self.status = format!("Checking {} releases…", app.name);
        self.install_job = Some(InstallJob { app, events });
    }

    fn poll_install(&mut self) {
        let Some(job) = &self.install_job else {
            return;
        };
        let app = job.app;
        let result = loop {
            match job.events.try_recv() {
                Ok(InstallEvent::Progress(progress)) => {
                    self.status = match progress {
                        install::Progress::Checking => format!("Checking {} releases…", app.name),
                        install::Progress::Downloading(percent) => {
                            format!("Downloading {}… {percent}%", app.name)
                        }
                        #[cfg(not(windows))]
                        install::Progress::Installing => format!("Installing {}…", app.name),
                        #[cfg(windows)]
                        install::Progress::Setup => {
                            format!("Finish {} setup in the installer window.", app.name)
                        }
                    };
                }
                Ok(InstallEvent::Finished(result)) => break result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    break Err("The install ended unexpectedly.".into());
                }
            }
        };
        self.install_job = None;
        self.status = match result {
            Ok(Some(installed)) => {
                self.preferences.paths.insert(app.id, installed.path);
                self.rescan();
                let mut message = if installed.already_installed {
                    format!("{} {} is already installed.", app.name, installed.version)
                } else {
                    format!("Installed {} {}.", app.name, installed.version)
                };
                if installed.cleanup_failed {
                    message.push_str(" Some older managed files could not be removed.");
                }
                message
            }
            Ok(None) => format!("{} setup was canceled.", app.name),
            Err(error) => format!("Could not install {}. {error}", app.name),
        };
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
            let sandboxed = catalog::is_flatpak();
            ui.label(if sandboxed {
                "Absolute path on this computer"
            } else {
                "App location"
            });
            ui.horizontal(|ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut editor.text).desired_width(350.0))
                    .changed()
                {
                    editor.path = PathBuf::from(editor.text.trim());
                    editor.error = None;
                }
                if !sandboxed && ui.button("Browse…").clicked() {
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
        self.poll_install();
        self.launcher_updater
            .tick(&mut self.preferences.launcher_updates, ui.ctx());
        self.show_launcher(ui);
        self.path_editor(ui.ctx());
        self.launcher_updater
            .show(&mut self.preferences.launcher_updates, ui.ctx());
        if let Some(releases) = &mut self.releases {
            match releases.show(ui.ctx()) {
                releases::Action::Wait => {}
                releases::Action::Close => self.releases = None,
                releases::Action::Install(version) => {
                    let app = releases.app;
                    self.releases = None;
                    self.start_install(app, Some(version), ui.ctx());
                }
            }
        }
    }
}

fn main() -> eframe::Result {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--version")
    {
        println!("OxyStudio {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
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
