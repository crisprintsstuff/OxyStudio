//! Library view and desktop chrome.

use crate::{APPS, AppAction, AppSpec, LibraryTab, Location, Studio, install, releases};
use eframe::egui::{self, Color32, RichText, Stroke};
use semver::Version;

const BACKGROUND: Color32 = Color32::from_rgb(21, 22, 25);
const PANEL: Color32 = Color32::from_rgb(30, 32, 36);
const WINDOW: Color32 = Color32::from_rgb(36, 38, 43);
const BORDER: Color32 = Color32::from_rgb(57, 61, 68);
const TEXT: Color32 = Color32::from_rgb(230, 232, 237);
const MUTED: Color32 = Color32::from_rgb(170, 175, 185);
const TERRACOTTA: Color32 = Color32::from_rgb(233, 138, 99);
const READY: Color32 = Color32::from_rgb(151, 206, 171);
pub(super) const WARNING: Color32 = Color32::from_rgb(240, 161, 131);

pub(super) fn visuals() -> egui::Visuals {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = WINDOW;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.faint_bg_color = Color32::from_rgb(34, 36, 41);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = TERRACOTTA;
    visuals.selection.bg_fill = TERRACOTTA.linear_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0, TERRACOTTA);
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, Color32::from_rgb(39, 41, 47)),
        (&mut visuals.widgets.hovered, Color32::from_rgb(53, 56, 64)),
        (&mut visuals.widgets.active, Color32::from_rgb(64, 67, 75)),
    ] {
        widget.bg_fill = fill;
        widget.weak_bg_fill = fill;
        widget.corner_radius = 4.into();
    }
    visuals
}

pub(super) fn primary_button(label: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(label).strong().color(BACKGROUND))
        .fill(TERRACOTTA)
        .min_size(egui::vec2(84.0, 28.0))
}

impl Studio {
    pub(super) fn show_launcher(&mut self, ui: &mut egui::Ui) {
        let chrome = egui::Frame::new()
            .fill(PANEL)
            .inner_margin(egui::Margin::symmetric(16, 8));
        egui::Panel::top("toolbar").frame(chrome).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("OxyStudio").strong().size(16.0));
                ui.separator();
                let checking = self.releases.checking();
                if ui
                    .add_enabled(
                        install::supported() && !checking,
                        egui::Button::new(if checking {
                            "Checking updates…"
                        } else {
                            "Check updates"
                        }),
                    )
                    .clicked()
                {
                    self.rescan();
                    for app in APPS {
                        self.releases.check(app, ui.ctx());
                    }
                }
                if ui.button("Rescan locations").clicked() {
                    self.rescan();
                    if self.library_tab == LibraryTab::Recent {
                        self.refresh_recent(ui.ctx());
                    }
                    self.status = "Checked app and tool locations.".into();
                }
                let launcher = if self.launcher_updater.offered() {
                    "OxyStudio update available"
                } else {
                    "Launcher updates…"
                };
                if ui.button(launcher).clicked() {
                    self.launcher_updater.show_window = true;
                }
            });
        });
        if !self.status.is_empty() {
            egui::Panel::bottom("status").frame(chrome).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&self.status).color(MUTED)).truncate())
                    .on_hover_text(&self.status);
            });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACKGROUND).inner_margin(16))
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(PANEL)
                    .corner_radius(8)
                    .inner_margin(4)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().button_padding = egui::vec2(12.0, 4.0);
                            ui.selectable_value(&mut self.library_tab, LibraryTab::Apps, "Apps");
                            ui.selectable_value(&mut self.library_tab, LibraryTab::Tools, "Tools");
                            if ui
                                .selectable_value(
                                    &mut self.library_tab,
                                    LibraryTab::Recent,
                                    "Recent",
                                )
                                .changed()
                            {
                                self.refresh_recent(ui.ctx());
                            }
                        });
                    });
                ui.add_space(8.0);
                let tab = self.library_tab;
                if tab == LibraryTab::Recent {
                    self.show_recent(ui);
                    return;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let installing = self.install_job.as_ref().map(|job| job.app.id);
                    for app in APPS.iter().filter(|app| app.tab == tab) {
                        let progress = self
                            .install_job
                            .as_ref()
                            .filter(|job| job.app.id == app.id)
                            .map(|job| job.progress);
                        let action = ui
                            .push_id(app.repository, |ui| {
                                app_row(
                                    ui,
                                    app,
                                    &self.locations[&app.id],
                                    self.releases.get(app.id),
                                    progress,
                                    installing.is_none(),
                                )
                            })
                            .inner;
                        if let Some(action) = action {
                            self.handle_app_action(app, action, ui.ctx());
                        }
                        ui.add_space(8.0);
                    }
                });
            });
    }

    fn show_recent(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.recent.checking(), egui::Button::new("Refresh"))
                .clicked()
            {
                self.refresh_recent(ui.ctx());
            }
            if self.recent.checking() {
                ui.spinner();
            }
        });
        ui.add_space(6.0);
        if self.recent.entries.values().all(Vec::is_empty) {
            if !self.recent.checking() {
                ui.label("Open or save a file in an Oxy app to see it here.");
            }
            return;
        }
        let mut chosen = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for app in &APPS {
                let Some(files) = self
                    .recent
                    .entries
                    .get(&app.id)
                    .filter(|files| !files.is_empty())
                else {
                    continue;
                };
                ui.strong(app.name);
                let installed = matches!(self.locations[&app.id], Location::Ready { .. });
                for file in files {
                    let size = egui::vec2(ui.available_width(), 38.0);
                    ui.allocate_ui_with_layout(
                        size,
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let (label, hint) = if !file.available {
                                (
                                    "File unavailable",
                                    "The file may have moved or been deleted",
                                )
                            } else if !installed {
                                ("App unavailable", "Install or locate the app first")
                            } else {
                                ("Open", "Open in this app")
                            };
                            if ui
                                .add_enabled(installed && file.available, egui::Button::new(label))
                                .on_hover_text(hint)
                                .on_disabled_hover_text(hint)
                                .clicked()
                            {
                                chosen = Some((*app, file.path.clone()));
                            }
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                                let name = file
                                    .path
                                    .file_name()
                                    .unwrap_or(file.path.as_os_str())
                                    .to_string_lossy();
                                let folder = file
                                    .path
                                    .parent()
                                    .unwrap_or(&file.path)
                                    .display()
                                    .to_string();
                                let full_path = file.path.display().to_string();
                                ui.add(egui::Label::new(name).truncate())
                                    .on_hover_text(&full_path);
                                ui.add(
                                    egui::Label::new(RichText::new(folder).color(MUTED).small())
                                        .truncate(),
                                )
                                .on_hover_text(full_path);
                            });
                        },
                    );
                }
                ui.add_space(8.0);
            }
        });
        if let Some((app, file)) = chosen {
            self.launch(&app, Some(&file));
        }
    }
}

fn app_row(
    ui: &mut egui::Ui,
    app: &AppSpec,
    location: &Location,
    check: Option<&releases::Check>,
    progress: Option<install::Progress>,
    can_install: bool,
) -> Option<AppAction> {
    let latest = check.and_then(releases::Check::latest);
    let update = latest.and_then(|version| releases::update_available(location.version(), version));
    let controls = |ui: &mut egui::Ui| {
        app_actions(
            ui,
            app,
            location,
            latest,
            update,
            progress.is_some(),
            can_install,
        )
    };
    let identify = |ui: &mut egui::Ui| {
        ui.horizontal(|ui| {
            let [r, g, b] = app.accent;
            let color = Color32::from_rgb(r, g, b);
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(38.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(rect, 6, color.gamma_multiply(0.21));
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                app.mark,
                egui::FontId::proportional(15.0),
                color,
            );
            ui.vertical(|ui| {
                ui.label(RichText::new(app.name).strong().size(16.0));
                ui.add(egui::Label::new(RichText::new(app.description).color(MUTED)).truncate())
                    .on_hover_text(app.description);
            });
        });
    };
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let action = if ui.available_width() >= 440.0 {
                ui.horizontal(|ui| {
                    let label_width = ui.available_width() - 234.0;
                    ui.allocate_ui_with_layout(
                        egui::vec2(label_width, 38.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        identify,
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), controls)
                        .inner
                })
                .inner
            } else {
                identify(ui);
                ui.add_space(6.0);
                ui.horizontal_wrapped(controls).inner
            };
            ui.add_space(3.0);
            if let Some(progress) = progress {
                show_progress(ui, progress);
            } else {
                show_status(ui, location, check, update);
            }
            action
        })
        .inner
}

fn app_actions(
    ui: &mut egui::Ui,
    app: &AppSpec,
    location: &Location,
    latest: Option<&Version>,
    update: Option<&Version>,
    working: bool,
    can_install: bool,
) -> Option<AppAction> {
    let mut action = None;
    let (label, primary, enabled) = match location {
        Location::Ready { .. } => ("Open", AppAction::Launch, !working),
        Location::Unavailable(_) => ("Fix location", AppAction::Edit, !working),
        Location::Missing if install::supported() => (
            if working { "Installing…" } else { "Install" },
            AppAction::Install(latest.cloned()),
            can_install,
        ),
        Location::Missing => ("Locate…", AppAction::Edit, !working),
    };
    if ui.add_enabled(enabled, primary_button(label)).clicked() {
        action = Some(primary);
    }
    if let Some(version) = update {
        if ui
            .add_enabled(can_install, egui::Button::new("Update"))
            .on_hover_text(format!("Install {version}"))
            .clicked()
        {
            action = Some(AppAction::Install(Some(version.clone())));
        }
    } else if matches!(location, Location::Missing)
        && install::supported()
        && ui
            .add_enabled(!working, egui::Button::new("Locate…"))
            .clicked()
    {
        action = Some(AppAction::Edit);
    }
    ui.menu_button("Manage", |ui| {
        if let Location::Ready { path, .. } | Location::Unavailable(path) = location {
            if ui
                .add_enabled(!working, egui::Button::new("Change location…"))
                .on_hover_text(path.display().to_string())
                .clicked()
            {
                action = Some(AppAction::Edit);
                ui.close();
            }
            if ui.button("Copy location").clicked() {
                ui.ctx().copy_text(path.display().to_string());
                ui.close();
            }
        }
        if install::supported() {
            if matches!(location, Location::Unavailable(_))
                && ui
                    .add_enabled(can_install, egui::Button::new("Install"))
                    .clicked()
            {
                action = Some(AppAction::Install(latest.cloned()));
                ui.close();
            }
            if ui
                .add_enabled(can_install, egui::Button::new("Versions…"))
                .clicked()
            {
                action = Some(AppAction::Versions);
                ui.close();
            }
        }
        ui.hyperlink_to(
            "Release notes",
            format!(
                "https://github.com/crisprintsstuff/{}/releases",
                app.repository
            ),
        );
    });
    action
}

fn show_status(
    ui: &mut egui::Ui,
    location: &Location,
    check: Option<&releases::Check>,
    update: Option<&Version>,
) {
    let (installed, color) = match location {
        Location::Ready {
            version: Some(version),
            ..
        } => (format!("Installed {version}"), READY),
        Location::Ready { version: None, .. } => ("Installed · Version unknown".into(), READY),
        Location::Unavailable(_) => ("Saved location unavailable".into(), WARNING),
        Location::Missing => ("Not installed".into(), MUTED),
    };
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(installed).color(color).size(12.0));
        let (label, color) = match check {
            Some(releases::Check::Pending(_)) => ("Checking releases…".into(), MUTED),
            Some(releases::Check::Complete(Err(error))) => {
                ui.separator();
                ui.label(
                    RichText::new("Could not check releases")
                        .color(WARNING)
                        .size(12.0),
                )
                .on_hover_text(error);
                return;
            }
            Some(releases::Check::Complete(Ok(versions))) => match (update, versions.first()) {
                (Some(version), _) => (format!("Update available · {version}"), TERRACOTTA),
                (_, Some(version))
                    if location
                        .version()
                        .is_some_and(|installed| installed.cmp_precedence(version).is_eq()) =>
                {
                    ("Up to date".into(), READY)
                }
                (_, Some(version)) => (format!("Available · {version}"), MUTED),
                (_, None) => ("No verified package for this platform".into(), MUTED),
            },
            None => return,
        };
        ui.separator();
        ui.label(RichText::new(label).color(color).size(12.0));
    });
}

fn show_progress(ui: &mut egui::Ui, progress: install::Progress) {
    match progress {
        install::Progress::Downloading(percent) => {
            ui.add(
                egui::ProgressBar::new(percent as f32 / 100.0)
                    .text(format!("Downloading · {percent}%")),
            );
        }
        progress => {
            let text = match progress {
                install::Progress::Checking => "Finding a verified package…",
                #[cfg(not(windows))]
                install::Progress::Installing => "Installing…",
                #[cfg(windows)]
                install::Progress::Setup => "Finish setup in the installer window.",
                install::Progress::Downloading(_) => unreachable!(),
            };
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(text).color(MUTED).size(12.0));
            });
        }
    }
}
