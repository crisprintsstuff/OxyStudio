#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod install;
mod launcher_updates;
mod recent;
mod releases;
mod studio_ui;

use catalog::{APPS, AppId, AppSpec, LibraryTab};
use eframe::egui;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc,
};

const SETTINGS_KEY: &str = "app_locations";

#[derive(Default, Deserialize, Serialize)]
struct Preferences {
    paths: BTreeMap<AppId, PathBuf>,
    #[serde(default)]
    launcher_updates: launcher_updates::Settings,
}

enum Location {
    Ready {
        path: PathBuf,
        version: Option<Version>,
    },
    Unavailable(PathBuf),
    Missing,
}

impl Location {
    fn ready(app: AppSpec, path: PathBuf) -> Self {
        let version = install::installed_version(app, &path);
        Self::Ready { path, version }
    }

    fn installation(&self) -> releases::Installation<'_> {
        match self {
            Self::Ready {
                version: Some(version),
                ..
            } => releases::Installation::Version(version),
            Self::Ready { version: None, .. } => releases::Installation::UnknownVersion,
            _ => releases::Installation::Missing,
        }
    }

    fn version(&self) -> Option<&Version> {
        match self.installation() {
            releases::Installation::Version(version) => Some(version),
            _ => None,
        }
    }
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
    Install(Option<Version>),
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
    progress: install::Progress,
}

struct Studio {
    preferences: Preferences,
    library_tab: LibraryTab,
    locations: BTreeMap<AppId, Location>,
    recent: recent::Library,
    editor: Option<PathEditor>,
    install_job: Option<InstallJob>,
    releases: releases::Library,
    release_picker: Option<AppId>,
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
            library_tab: LibraryTab::default(),
            locations: BTreeMap::new(),
            recent: recent::Library::default(),
            editor: None,
            install_job: None,
            releases: releases::Library::default(),
            release_picker: None,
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
                    Some(path) if catalog::usable_path(path) => Location::ready(*app, path.clone()),
                    Some(path) => Location::Unavailable(path.clone()),
                    None => install::managed(*app)
                        .or_else(|| catalog::discover(app.id))
                        .map_or(Location::Missing, |path| Location::ready(*app, path)),
                };
                (app.id, location)
            })
            .collect();
    }

    fn handle_app_action(&mut self, app: &AppSpec, action: AppAction, ctx: &egui::Context) {
        match action {
            AppAction::Edit => {
                let path = match &self.locations[&app.id] {
                    Location::Ready { path, .. } | Location::Unavailable(path) => path.clone(),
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
            AppAction::Install(version) => self.start_install(*app, version, ctx),
            AppAction::Versions => {
                if self.releases.get(app.id).is_none() {
                    self.releases.check(*app, ctx);
                }
                self.release_picker = Some(app.id);
            }
            AppAction::Launch => {
                self.launch(app, None);
            }
        }
    }

    fn refresh_recent(&mut self, ctx: &egui::Context) {
        let character = match &self.locations[&AppId::Character] {
            Location::Ready { path, .. } => Some(path.clone()),
            _ => None,
        };
        self.recent.refresh(character, ctx);
    }

    fn launch(&mut self, app: &AppSpec, file: Option<&Path>) {
        let Location::Ready { path, .. } = &self.locations[&app.id] else {
            return;
        };
        if let Some(file) = file
            && !recent::is_file(file)
        {
            self.status = format!("File is unavailable: {}", file.display());
            return;
        }
        let arguments = file.map_or_else(Vec::new, |file| recent::arguments(app.id, file));
        self.status = match catalog::launch(path, &arguments) {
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

    fn start_install(&mut self, app: AppSpec, version: Option<Version>, ctx: &egui::Context) {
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
        self.status.clear();
        self.install_job = Some(InstallJob {
            app,
            events,
            progress: install::Progress::Checking,
        });
    }

    fn poll_install(&mut self) {
        let Some(job) = &mut self.install_job else {
            return;
        };
        let app = job.app;
        let result = loop {
            match job.events.try_recv() {
                Ok(InstallEvent::Progress(progress)) => job.progress = progress,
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
        self.releases.poll();
        self.recent.poll();
        self.launcher_updater
            .tick(&mut self.preferences.launcher_updates, ui.ctx());
        self.show_launcher(ui);
        self.path_editor(ui.ctx());
        self.launcher_updater
            .show(&mut self.preferences.launcher_updates, ui.ctx());
        if let Some(id) = self.release_picker
            && let Some(check) = self.releases.get(id)
            && let Some(app) = APPS.iter().copied().find(|app| app.id == id)
        {
            let installed = self.locations[&id].installation();
            match releases::show_picker(app, installed, check, ui.ctx()) {
                releases::Action::Wait => {}
                releases::Action::Refresh => self.releases.check(app, ui.ctx()),
                releases::Action::Close => self.release_picker = None,
                releases::Action::Install(version) => {
                    self.release_picker = None;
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
                .with_inner_size([860.0, 422.0])
                .with_min_inner_size([520.0, 400.0])
                .with_app_id("io.github.crisprintsstuff.OxyStudio"),
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(Studio::new(cc)))),
    )
}
