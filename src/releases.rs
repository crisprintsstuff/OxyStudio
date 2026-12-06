//! Checks shared by the app library and the release picker.

use crate::{AppId, AppSpec, install};
use eframe::egui;
use semver::Version;
use std::{collections::BTreeMap, sync::mpsc};

type Available = Result<Vec<Version>, String>;

#[derive(Default)]
pub struct Library {
    checks: BTreeMap<AppId, Check>,
}

pub enum Check {
    Pending(mpsc::Receiver<Available>),
    Complete(Available),
}

impl Library {
    pub fn check(&mut self, app: AppSpec, ctx: &egui::Context) {
        if matches!(self.get(app.id), Some(Check::Pending(_))) {
            return;
        }
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(install::versions(app).map_err(|error| error.to_string()));
            ctx.request_repaint();
        });
        self.checks.insert(app.id, Check::Pending(receive));
    }

    pub fn get(&self, app: AppId) -> Option<&Check> {
        self.checks.get(&app)
    }

    pub fn checking(&self) -> bool {
        self.checks
            .values()
            .any(|check| matches!(check, Check::Pending(_)))
    }

    pub fn poll(&mut self) {
        for check in self.checks.values_mut() {
            if let Check::Pending(receive) = check {
                match receive.try_recv() {
                    Ok(result) => *check = Check::Complete(result),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        *check =
                            Check::Complete(Err("The release check ended unexpectedly.".into()));
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
        }
    }
}

impl Check {
    pub fn latest(&self) -> Option<&Version> {
        match self {
            Self::Complete(Ok(versions)) => versions.first(),
            _ => None,
        }
    }
}

pub enum Installation<'a> {
    Missing,
    UnknownVersion,
    Version(&'a Version),
}

pub fn update_available<'a>(
    installed: Option<&Version>,
    latest: &'a Version,
) -> Option<&'a Version> {
    installed
        .is_some_and(|installed| latest.cmp_precedence(installed).is_gt())
        .then_some(latest)
}

pub enum Action {
    Wait,
    Refresh,
    Close,
    Install(Version),
}

pub fn show_picker(
    app: AppSpec,
    installed: Installation<'_>,
    check: &Check,
    ctx: &egui::Context,
) -> Action {
    let modal = egui::Modal::new(egui::Id::unique("release_picker")).show(ctx, |ui| {
        ui.set_width(354.0);
        ui.heading(format!("{} releases", app.name));
        let mut action = match check {
            Check::Pending(_) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Checking GitHub…");
                });
                Action::Wait
            }
            Check::Complete(Err(error)) => {
                ui.label(format!("Could not check releases. {error}"));
                Action::Wait
            }
            Check::Complete(Ok(versions)) => results(ui, installed, versions),
        };
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Close").clicked() {
                action = Action::Close;
            }
            if !matches!(check, Check::Pending(_)) && ui.button("Check again").clicked() {
                action = Action::Refresh;
            }
        });
        action
    });
    if modal.should_close() {
        Action::Close
    } else {
        modal.inner
    }
}

fn results(ui: &mut egui::Ui, installed: Installation<'_>, versions: &[Version]) -> Action {
    let Some(latest) = versions.first() else {
        ui.label("No verified package is available for this platform.");
        return Action::Wait;
    };
    let (known, label) = match installed {
        Installation::Version(version) if update_available(Some(version), latest).is_some() => {
            ui.label(format!("Installed {version}"));
            (Some(version), "Update")
        }
        Installation::Version(version) if version.cmp_precedence(latest).is_gt() => {
            ui.label(format!(
                "Installed {version}. Latest available here is {latest}."
            ));
            (Some(version), "Install")
        }
        Installation::Version(version) => {
            ui.label(format!("Installed {version}. You’re up to date."));
            (Some(version), "Reinstall")
        }
        Installation::UnknownVersion => {
            ui.label("The selected installation doesn’t report a version.");
            (None, "Install")
        }
        Installation::Missing => (None, "Install"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_offers_an_update_for_an_unknown_or_newer_install() {
        let old = Version::parse("6.0.0-beta.4").unwrap();
        let latest = Version::parse("6.0.0-beta.4.1").unwrap();
        let newer = Version::parse("6.0.0-beta.5").unwrap();
        assert_eq!(update_available(Some(&old), &latest), Some(&latest));
        assert_eq!(update_available(Some(&latest), &latest), None);
        assert_eq!(update_available(Some(&newer), &latest), None);
        assert_eq!(update_available(None, &latest), None);
    }

    #[test]
    fn app_checks_finish_independently() {
        let (stable_send, stable_receive) = mpsc::channel();
        let (beta_send, beta_receive) = mpsc::channel();
        let mut library = Library {
            checks: BTreeMap::from([
                (AppId::Brush, Check::Pending(stable_receive)),
                (AppId::BrushBeta, Check::Pending(beta_receive)),
            ]),
        };
        let stable = Version::new(5, 0, 0);
        stable_send.send(Ok(vec![stable.clone()])).unwrap();
        library.poll();
        assert!(library.checking());
        assert_eq!(library.get(AppId::Brush).unwrap().latest(), Some(&stable));
        drop(beta_send);
        library.poll();
        assert!(!library.checking());
        assert!(matches!(
            library.get(AppId::BrushBeta),
            Some(Check::Complete(Err(_)))
        ));
        assert_eq!(library.get(AppId::Brush).unwrap().latest(), Some(&stable));
        assert!(library.get(AppId::Character).is_none());
    }
}
