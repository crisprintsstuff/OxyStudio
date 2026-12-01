//! OxyStudio's own opt-in update checks and verified downloads.

use crate::{catalog, install};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, process::Command, sync::mpsc, time::SystemTime};

const DAILY_SECONDS: u64 = 24 * 60 * 60;

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Serialize)]
pub enum Mode {
    #[default]
    Off,
    Notify,
    Download,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    mode: Mode,
    last_check: u64,
}

impl Settings {
    fn due(&self, now: u64) -> bool {
        self.mode != Mode::Off && now.saturating_sub(self.last_check) >= DAILY_SECONDS
    }
}

#[derive(Default)]
pub struct Updater {
    pub show_window: bool,
    state: State,
}

#[derive(Default)]
enum State {
    #[default]
    Idle,
    Checking(mpsc::Receiver<Result<Option<install::LauncherUpdate>, String>>),
    Current,
    Available(install::LauncherUpdate),
    Downloading {
        events: mpsc::Receiver<DownloadEvent>,
        percent: u64,
    },
    Ready(PathBuf),
    Failed(String),
}

enum DownloadEvent {
    Progress(u64),
    Finished(Result<PathBuf, String>),
}

impl Updater {
    pub fn offered(&self) -> bool {
        matches!(self.state, State::Available(_) | State::Ready(_))
    }

    fn busy(&self) -> bool {
        matches!(self.state, State::Checking(_) | State::Downloading { .. })
    }

    fn check(&mut self, settings: &mut Settings, ctx: &egui::Context) {
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(install::launcher_update().map_err(|error| error.to_string()));
            ctx.request_repaint();
        });
        settings.last_check = now();
        self.state = State::Checking(receive);
    }

    fn download(&mut self, ctx: &egui::Context) {
        let State::Available(update) = std::mem::take(&mut self.state) else {
            return;
        };
        let (send, events) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = update.download(|progress| {
                if let install::Progress::Downloading(percent) = progress {
                    let _ = send.send(DownloadEvent::Progress(percent));
                    ctx.request_repaint();
                }
            });
            let _ = send.send(DownloadEvent::Finished(
                result.map_err(|error| error.to_string()),
            ));
            ctx.request_repaint();
        });
        self.state = State::Downloading { events, percent: 0 };
    }

    pub fn tick(&mut self, settings: &mut Settings, ctx: &egui::Context) {
        match &mut self.state {
            State::Checking(receiver) => match receiver.try_recv() {
                Ok(Ok(Some(update))) => self.state = State::Available(update),
                Ok(Ok(None)) => self.state = State::Current,
                Ok(Err(error)) => self.state = State::Failed(error),
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.state = State::Failed("Check stopped.".into())
                }
                Err(mpsc::TryRecvError::Empty) => {}
            },
            State::Downloading { events, percent } => loop {
                match events.try_recv() {
                    Ok(DownloadEvent::Progress(value)) => *percent = value,
                    Ok(DownloadEvent::Finished(result)) => {
                        self.state = result.map_or_else(State::Failed, State::Ready);
                        break;
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.state = State::Failed("Download stopped.".into());
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            },
            _ => {}
        }
        if catalog::is_flatpak() || !install::supported() {
            return;
        }
        if settings.mode == Mode::Download && matches!(self.state, State::Available(_)) {
            self.download(ctx);
        } else if !self.busy() && !self.offered() && settings.due(now()) {
            self.check(settings, ctx);
        }
        if settings.mode != Mode::Off {
            let until_check = settings
                .last_check
                .saturating_add(DAILY_SECONDS)
                .saturating_sub(now());
            if until_check > 0 {
                ctx.request_repaint_after(std::time::Duration::from_secs(until_check));
            }
        }
    }

    pub fn show(&mut self, settings: &mut Settings, ctx: &egui::Context) {
        if !self.show_window {
            return;
        }
        let dialog = egui::Modal::new(egui::Id::unique("launcher_updates")).show(ctx, |ui| {
            ui.set_width(374.0);
            ui.heading("OxyStudio updates");
            ui.label(format!("Installed {}", env!("CARGO_PKG_VERSION")));
            if catalog::is_flatpak() {
                ui.label("Update this copy through Flatpak.");
            } else if install::supported() {
                let previous = settings.mode;
                ui.radio_value(&mut settings.mode, Mode::Off, "Off");
                ui.radio_value(&mut settings.mode, Mode::Notify, "Tell me about updates");
                ui.radio_value(
                    &mut settings.mode,
                    Mode::Download,
                    "Download updates automatically",
                );
                if settings.mode != previous {
                    ctx.request_repaint();
                }
                ui.add_space(5.0);
                if ui
                    .add_enabled(!self.busy(), egui::Button::new("Check now"))
                    .clicked()
                {
                    self.check(settings, ctx);
                }
                ui.add_space(4.0);
                self.details(ui);
            }
            ui.separator();
            ui.button("Close").clicked()
        });
        if dialog.inner || dialog.should_close() {
            self.show_window = false;
        }
    }

    fn details(&mut self, ui: &mut egui::Ui) {
        match &self.state {
            State::Idle => {}
            State::Checking(_) => {
                ui.label("Checking GitHub…");
            }
            State::Current => {
                ui.label("OxyStudio is up to date.");
            }
            State::Available(update) => {
                ui.label(format!("OxyStudio {} is available.", update.version));
                if ui.button("Download").clicked() {
                    self.download(ui.ctx());
                }
            }
            State::Downloading { percent, .. } => {
                ui.label(format!("Downloading and verifying update… {percent}%"));
            }
            State::Ready(path) => {
                ui.label("Verified download ready.");
                let label = if cfg!(windows) {
                    "Open installer and close OxyStudio"
                } else if cfg!(target_os = "macos") {
                    "Open disk image"
                } else {
                    "Show tarball"
                };
                if ui.button(label).clicked() {
                    let open = if cfg!(windows) {
                        Command::new(path).arg("/NORESTART").spawn()
                    } else if cfg!(target_os = "macos") {
                        Command::new("/usr/bin/open").arg(path).spawn()
                    } else {
                        Command::new("xdg-open")
                            .arg(path.parent().unwrap_or(path))
                            .spawn()
                    };
                    match open {
                        Ok(mut child) => {
                            std::thread::spawn(move || child.wait());
                            if cfg!(windows) {
                                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                        Err(error) => self.state = State::Failed(error.to_string()),
                    }
                }
            }
            State::Failed(error) => {
                ui.label(format!("Update failed. {error}"));
            }
        }
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_checks_are_off_by_default_and_daily_when_enabled() {
        let mut settings = Settings::default();
        assert!(!settings.due(2 * DAILY_SECONDS));
        settings.mode = Mode::Notify;
        settings.last_check = DAILY_SECONDS;
        assert!(!settings.due(2 * DAILY_SECONDS - 1));
        assert!(settings.due(2 * DAILY_SECONDS));
    }
}
