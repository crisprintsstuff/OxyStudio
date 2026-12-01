//! Release selection and update checks for the selected application.

use crate::{AppSpec, install};
use eframe::egui;
use semver::Version;
use std::sync::mpsc;

type Available = Result<Vec<Version>, String>;

pub struct Picker {
    pub app: AppSpec,
    installed: Installation,
    releases: Fetch,
}

pub enum Installation {
    Missing,
    UnknownVersion,
    Version(Version),
}

enum Fetch {
    Pending(mpsc::Receiver<Available>),
    Complete(Available),
}

pub enum Action {
    Wait,
    Close,
    Install(Version),
}

impl Picker {
    pub fn new(app: AppSpec, installed: Installation, ctx: &egui::Context) -> Self {
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(install::versions(app).map_err(|error| error.to_string()));
            ctx.request_repaint();
        });
        Self {
            app,
            installed,
            releases: Fetch::Pending(receive),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Action {
        if let Fetch::Pending(receive) = &self.releases {
            match receive.try_recv() {
                Ok(result) => self.releases = Fetch::Complete(result),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.releases =
                        Fetch::Complete(Err("The release check ended unexpectedly.".into()));
                }
            }
        }
        let modal = egui::Modal::new(egui::Id::unique("release_picker")).show(ctx, |ui| {
            ui.set_width(354.0);
            ui.heading(format!("{} releases", self.app.name));
            let mut action = match &self.releases {
                Fetch::Pending(_) => {
                    ui.spinner();
                    ui.label("Checking GitHub…");
                    Action::Wait
                }
                Fetch::Complete(Err(error)) => {
                    ui.label(format!("Could not check releases. {error}"));
                    Action::Wait
                }
                Fetch::Complete(Ok(versions)) => self.results(ui, versions),
            };
            ui.separator();
            if ui.button("Close").clicked() {
                action = Action::Close;
            }
            action
        });
        if modal.should_close() {
            Action::Close
        } else {
            modal.inner
        }
    }

    fn results(&self, ui: &mut egui::Ui, versions: &[Version]) -> Action {
        let Some(latest) = versions.first() else {
            ui.label("No verified package is available for this platform.");
            return Action::Wait;
        };
        let known = match &self.installed {
            Installation::Version(version) => Some(version),
            _ => None,
        };
        let label = match known {
            Some(installed) if latest.cmp_precedence(installed).is_gt() => {
                ui.label(format!("Installed {installed}"));
                "Update"
            }
            Some(installed) if installed.cmp_precedence(latest).is_gt() => {
                ui.label(format!(
                    "Installed {installed}. Latest available here is {latest}."
                ));
                "Install"
            }
            Some(installed) => {
                ui.label(format!("Installed {installed}. You’re up to date."));
                "Reinstall"
            }
            None => {
                if matches!(self.installed, Installation::UnknownVersion) {
                    ui.label("The selected installation doesn’t report a version.");
                }
                "Install"
            }
        };
        let mut action = Action::Wait;
        if !known.is_some_and(|installed| installed.cmp_precedence(latest).is_gt())
            && ui.button(format!("{label} {latest}")).clicked()
        {
            action = Action::Install(latest.clone());
        }
        if cfg!(target_os = "linux") && versions.len() > 1 {
            ui.collapsing("Other Linux versions", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(150.0)
                    .show(ui, |ui| {
                        for version in &versions[1..] {
                            let current = if known == Some(version) {
                                " (installed)"
                            } else {
                                ""
                            };
                            if ui.button(format!("Install {version}{current}")).clicked() {
                                action = Action::Install(version.clone());
                            }
                        }
                    });
            });
        }
        action
    }
}
