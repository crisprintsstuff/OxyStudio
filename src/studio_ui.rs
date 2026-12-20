//! Library view and desktop chrome.

use crate::{APPS, AppAction, AppSpec, LibraryTab, Location, Studio, install, releases};
use eframe::egui::{self, Color32, RichText, Stroke};
use semver::Version;

mod icons;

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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Section {
    Installed,
    Unavailable,
    Available,
}

impl Section {
    fn for_location(location: &Location) -> Self {
        match location {
            Location::Ready { .. } => Self::Installed,
            Location::Unavailable(_) => Self::Unavailable,
            Location::Missing => Self::Available,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Installed => "Installed",
            Self::Unavailable => "Needs attention",
            Self::Available => "Available",
        }
    }
}

impl Studio {
    pub(super) fn show_launcher(&mut self, ui: &mut egui::Ui) {
        let chrome = egui::Frame::new()
            .fill(PANEL)
            .inner_margin(egui::Margin::symmetric(16, 9));
        egui::Panel::top("toolbar")
            .frame(chrome)
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status")
            .frame(chrome)
            .show(ui, |ui| self.status_bar(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACKGROUND).inner_margin(16))
            .show(ui, |ui| {
                if self.library_tab == LibraryTab::Recent {
                    self.show_recent(ui);
                } else {
                    self.show_products(ui);
                }
            });
    }

    fn has_updates(&self, tab: LibraryTab) -> bool {
        APPS.iter().filter(|app| app.tab == tab).any(|app| {
            self.releases
                .get(app.id)
                .and_then(releases::Check::latest)
                .and_then(|latest| {
                    releases::update_available(self.locations[&app.id].version(), latest)
                })
                .is_some()
        })
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().interact_size.y = 32.0;
        ui.horizontal(|ui| {
            icons::studio(ui);
            ui.label(RichText::new("OxyStudio").strong().size(18.0));
            let wide = ui.available_width() > 480.0;
            if wide {
                ui.add_space(16.0);
            }
            for (tab, title) in [
                (LibraryTab::Apps, "Apps"),
                (LibraryTab::Tools, "Tools"),
                (LibraryTab::Recent, "Recent"),
            ] {
                let selected = self.library_tab == tab;
                let color = if selected { TERRACOTTA } else { MUTED };
                let response = ui.add_sized(
                    [if wide { 72.0 } else { 54.0 }, 32.0],
                    egui::Button::new(RichText::new(title).color(color).size(14.0))
                        .frame_when_inactive(false),
                );
                if selected {
                    let rect = response.rect.translate(egui::vec2(0.0, 8.0));
                    ui.painter()
                        .hline(rect.x_range(), rect.bottom(), Stroke::new(2.0, TERRACOTTA));
                }
                if self.has_updates(tab) {
                    ui.painter().circle_filled(
                        response.rect.right_top() + egui::vec2(-4.0, 6.0),
                        3.0,
                        TERRACOTTA,
                    );
                }
                if response.clicked() && !selected {
                    self.library_tab = tab;
                    if tab == LibraryTab::Recent {
                        self.refresh_recent(ui.ctx());
                    }
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let checking = self.releases.checking();
                let label = if checking {
                    "Checking…"
                } else {
                    "Check updates"
                };
                if ui
                    .add_enabled(
                        install::supported() && !checking,
                        egui::Button::new(label)
                            .min_size(egui::vec2(112.0, 28.0))
                            .stroke(Stroke::new(1.0, BORDER)),
                    )
                    .on_hover_text("Check all apps and tools for updates")
                    .clicked()
                {
                    self.rescan();
                    for app in APPS {
                        self.releases.check(app, ui.ctx());
                    }
                }
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button("Rescan locations").clicked() {
                self.rescan();
                if self.library_tab == LibraryTab::Recent {
                    self.refresh_recent(ui.ctx());
                }
                self.status = "Checked app and tool locations.".into();
            }
            let launcher = if self.launcher_updater.offered() {
                RichText::new("OxyStudio update available").color(TERRACOTTA)
            } else {
                RichText::new("Launcher updates…")
            };
            if ui.button(launcher).clicked() {
                self.launcher_updater.show_window = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let status = if let Some(job) = &self.install_job {
                    match job.progress {
                        install::Progress::Downloading(percent) => {
                            format!("Downloading {} · {percent}%", job.app.name)
                        }
                        _ => format!("Installing {}…", job.app.name),
                    }
                } else if self.status.is_empty() {
                    format!("OxyStudio {}", env!("CARGO_PKG_VERSION"))
                } else {
                    self.status.clone()
                };
                ui.add(egui::Label::new(RichText::new(&status).color(MUTED)).truncate())
                    .on_hover_text(status);
            });
        });
    }

    fn show_products(&mut self, ui: &mut egui::Ui) {
        let tab = self.library_tab;
        let mut chosen = None;
        egui::ScrollArea::vertical().id_salt(tab).show(ui, |ui| {
            for section in [Section::Installed, Section::Unavailable, Section::Available] {
                let products = APPS.iter().filter(|app| {
                    app.tab == tab && Section::for_location(&self.locations[&app.id]) == section
                });
                let count = products.clone().count();
                if count == 0 {
                    continue;
                }
                ui.horizontal(|ui| {
                    let color = match section {
                        Section::Installed => READY,
                        Section::Unavailable => WARNING,
                        Section::Available => MUTED,
                    };
                    ui.label(
                        RichText::new(section.title())
                            .size(15.0)
                            .color(color)
                            .strong(),
                    );
                    ui.label(RichText::new(count.to_string()).size(13.0).color(MUTED));
                });
                ui.add_space(4.0);
                egui::Frame::new()
                    .fill(PANEL)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(8)
                    .inner_margin(egui::Margin::symmetric(14, 0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (index, app) in products.enumerate() {
                            if index > 0 {
                                ui.painter().hline(
                                    ui.available_rect_before_wrap().x_range(),
                                    ui.cursor().top(),
                                    Stroke::new(1.0, BORDER),
                                );
                            }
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
                                        self.install_job.is_none(),
                                    )
                                })
                                .inner;
                            if let Some(action) = action {
                                chosen = Some((app, action));
                            }
                        }
                    });
                ui.add_space(12.0);
            }
        });
        if let Some((app, action)) = chosen {
            self.handle_app_action(app, action, ui.ctx());
        }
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
                ui.label("Open or save a file in OxyBrush, OxyBrush Beta, OxyCharacter, or OxyConvert to see it here.");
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
    let status = |ui: &mut egui::Ui| {
        if let Some(progress) = progress {
            show_progress(ui, progress);
        } else {
            show_status(ui, location, check, update);
        }
    };
    let has_status =
        !matches!(location, Location::Missing) || check.is_some() || progress.is_some();
    let wide = ui.available_width() >= 700.0;
    let two_lines = !matches!(location, Location::Missing) && check.is_some() && progress.is_none();
    let size = egui::vec2(ui.available_width(), 62.0);
    ui.allocate_ui_with_layout(
        size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            icons::product(ui, app);
            ui.add_space(4.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let action = controls(ui);
                if wide && has_status {
                    ui.add_space(10.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(180.0, if two_lines { 32.0 } else { 16.0 }),
                        egui::Layout::top_down(egui::Align::Max),
                        status,
                    );
                    ui.add_space(4.0);
                }
                ui.allocate_ui_with_layout(
                    egui::vec2(
                        ui.available_width(),
                        if !wide && two_lines { 54.0 } else { 38.0 },
                    ),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y =
                            if !wide && two_lines { 0.0 } else { 2.0 };
                        ui.add(
                            egui::Label::new(RichText::new(app.name).strong().size(16.0))
                                .truncate(),
                        )
                        .on_hover_text(app.description);
                        if !wide && has_status {
                            status(ui);
                        } else {
                            ui.add(
                                egui::Label::new(RichText::new(app.description).color(MUTED))
                                    .truncate(),
                            )
                            .on_hover_text(app.description);
                        }
                    },
                );
                action
            })
            .inner
        },
    )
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
    ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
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
    let button = if matches!(location, Location::Missing) {
        egui::Button::new(RichText::new(label).color(TERRACOTTA))
            .min_size(egui::vec2(84.0, 28.0))
            .fill(Color32::from_rgb(57, 41, 37))
            .stroke(Stroke::new(1.0, Color32::from_rgb(106, 70, 57)))
    } else {
        primary_button(label)
    };
    if ui.add_enabled(enabled, button).clicked() {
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
    ui.menu_button(RichText::new("Manage").color(MUTED), |ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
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
    let label = |ui: &mut egui::Ui, text: &str, color| {
        ui.add(egui::Label::new(RichText::new(text).color(color).size(12.0)).truncate())
            .on_hover_text(text);
    };
    match location {
        Location::Ready {
            version: Some(version),
            ..
        } => label(ui, &version.to_string(), READY),
        Location::Ready { version: None, .. } => label(ui, "Version unknown", MUTED),
        Location::Unavailable(_) => label(ui, "Saved location unavailable", WARNING),
        Location::Missing => {}
    }
    match check {
        Some(releases::Check::Pending(_)) => label(ui, "Checking releases…", MUTED),
        Some(releases::Check::Complete(Err(error))) => {
            ui.add(
                egui::Label::new(
                    RichText::new("Could not check releases")
                        .color(WARNING)
                        .size(12.0),
                )
                .truncate(),
            )
            .on_hover_text(error);
        }
        Some(releases::Check::Complete(Ok(versions))) => match (update, versions.first()) {
            (Some(version), _) => label(ui, &format!("Update to {version}"), TERRACOTTA),
            (_, Some(version))
                if location
                    .version()
                    .is_some_and(|v| v.cmp_precedence(version).is_eq()) =>
            {
                label(ui, "Up to date", READY)
            }
            (_, Some(version)) => label(ui, &format!("Available · {version}"), MUTED),
            (_, None) => label(ui, "No verified package for this platform", MUTED),
        },
        None => {}
    }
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
                ui.add(egui::Label::new(RichText::new(text).color(MUTED).size(12.0)).truncate())
                    .on_hover_text(text);
            });
        }
    }
}

#[cfg(test)]
mod tests;
