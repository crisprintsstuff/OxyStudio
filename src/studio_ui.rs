//! Desktop workspace chrome and application views.

use crate::{APPS, AppAction, AppSpec, Location, Studio, install};
use eframe::egui::{self, Color32, RichText, Stroke};

const BACKGROUND: Color32 = Color32::from_rgb(18, 22, 30);
const PANEL: Color32 = Color32::from_rgb(25, 30, 39);
const WINDOW: Color32 = Color32::from_rgb(33, 40, 50);
const BORDER: Color32 = Color32::from_rgb(51, 62, 76);
const TEXT: Color32 = Color32::from_rgb(224, 229, 236);
const MUTED: Color32 = Color32::from_rgb(165, 175, 191);
const TERRACOTTA: Color32 = Color32::from_rgb(224, 122, 79);
const READY: Color32 = Color32::from_rgb(141, 202, 169);
pub(super) const WARNING: Color32 = Color32::from_rgb(240, 161, 131);

pub(super) fn visuals() -> egui::Visuals {
    // OxyBrush Beta's workspace palette, independent of its editor theme state.
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL;
    visuals.window_fill = WINDOW;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.faint_bg_color = Color32::from_rgb(30, 36, 46);
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = TERRACOTTA;
    visuals.selection.bg_fill = TERRACOTTA.linear_multiply(0.45);
    visuals.selection.stroke = Stroke::new(1.0, TERRACOTTA);
    for (widget, fill) in [
        (&mut visuals.widgets.inactive, Color32::from_rgb(32, 39, 49)),
        (&mut visuals.widgets.hovered, Color32::from_rgb(43, 51, 64)),
        (&mut visuals.widgets.active, Color32::from_rgb(49, 59, 74)),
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
        .min_size(egui::vec2(90.0, 27.0))
}

impl Studio {
    pub(super) fn show_launcher(&mut self, ui: &mut egui::Ui) {
        let chrome = egui::Frame::new()
            .fill(PANEL)
            .inner_margin(egui::Margin::symmetric(12, 8));
        egui::Panel::top("toolbar").frame(chrome).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("OxyStudio").strong().size(16.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Rescan apps").clicked() {
                        self.rescan();
                        self.status = "Checked app locations.".into();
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
        });
        egui::Panel::bottom("status").frame(chrome).show(ui, |ui| {
            let ready = self
                .locations
                .values()
                .filter(|location| location.is_ready())
                .count();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{ready} of {} apps ready", APPS.len())).color(MUTED),
                );
                if !self.status.is_empty() {
                    ui.separator();
                    ui.add(egui::Label::new(RichText::new(&self.status).color(MUTED)).truncate())
                        .on_hover_text(&self.status);
                }
            });
        });
        egui::Panel::left("applications")
            .resizable(false)
            .exact_size(218.0)
            .frame(chrome)
            .show(ui, |ui| {
                ui.add_space(5.0);
                ui.label(RichText::new("Applications").strong());
                ui.add_space(7.0);
                for app in &APPS {
                    ui.push_id(app.name, |ui| {
                        if app_tab(ui, app, &self.locations[&app.id], self.selected == app.id)
                            .clicked()
                        {
                            self.selected = app.id;
                        }
                    });
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACKGROUND).inner_margin(24))
            .show(ui, |ui| {
                let app = APPS
                    .iter()
                    .find(|app| app.id == self.selected)
                    .unwrap_or(&APPS[0]);
                let installing = self.install_job.as_ref().map(|job| job.app.id);
                if let Some(action) = app_details(ui, app, &self.locations[&app.id], installing) {
                    self.handle_app_action(app, action, ui.ctx());
                }
            });
    }
}

impl Location {
    fn is_ready(&self) -> bool {
        matches!(self, Self::Ready(_))
    }

    fn status(&self) -> (&'static str, Color32) {
        match self {
            Self::Ready(_) => ("Ready", READY),
            Self::Unavailable(_) => ("Location unavailable", WARNING),
            Self::Missing => ("App location needed", MUTED),
        }
    }
}

fn app_tab(ui: &mut egui::Ui, app: &AppSpec, location: &Location, active: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    let painter = ui.painter();
    if active || response.hovered() || response.has_focus() {
        let fill = if active {
            WINDOW
        } else {
            ui.visuals().widgets.hovered.weak_bg_fill
        };
        let border = if response.has_focus() {
            TERRACOTTA
        } else {
            BORDER
        };
        painter.rect(
            rect,
            4,
            fill,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
    }
    if active {
        let x = rect.left() + 2.0;
        painter.vline(
            x,
            (rect.top() + 6.0)..=(rect.bottom() - 6.0),
            Stroke::new(2.0, TERRACOTTA),
        );
    }
    let [r, g, b] = app.accent;
    let accent = Color32::from_rgb(r, g, b);
    let icon = egui::Rect::from_center_size(
        rect.left_center() + egui::vec2(24.0, 0.0),
        egui::Vec2::splat(28.0),
    );
    painter.rect_filled(icon, 4, accent.gamma_multiply(0.17));
    painter.text(
        icon.center(),
        egui::Align2::CENTER_CENTER,
        app.mark,
        egui::FontId::proportional(13.0),
        accent,
    );
    painter.text(
        rect.left_top() + egui::vec2(46.0, 8.0),
        egui::Align2::LEFT_TOP,
        app.name,
        egui::FontId::proportional(14.0),
        TEXT,
    );
    let (status, color) = location.status();
    painter.text(
        rect.left_top() + egui::vec2(46.0, 26.0),
        egui::Align2::LEFT_TOP,
        status,
        egui::FontId::proportional(11.5),
        color,
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            true,
            active,
            format!("{}, {status}", app.name),
        )
    });
    response
}

fn app_details(
    ui: &mut egui::Ui,
    app: &AppSpec,
    location: &Location,
    installing: Option<crate::AppId>,
) -> Option<AppAction> {
    ui.heading(RichText::new(app.name).size(24.0).strong());
    ui.label(RichText::new(app.description).color(MUTED));
    ui.add_space(12.0);
    ui.separator();
    ui.add_space(9.0);

    ui.horizontal(|ui| {
        ui.label(RichText::new("Installation").strong());
        let (status, color) = location.status();
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.colored_label(color, status);
        });
    });
    ui.add_space(3.0);
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(4)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let text = match location {
                Location::Ready(path) | Location::Unavailable(path) => path.display().to_string(),
                Location::Missing => "No executable selected".into(),
            };
            ui.add(egui::Label::new(RichText::new(&text).color(MUTED)).truncate())
                .on_hover_text(text);
        });

    ui.add_space(10.0);
    let mut action = None;
    let own_install = installing == Some(app.id);
    let install_label = if own_install {
        "Installing…"
    } else {
        "Install latest"
    };
    ui.horizontal(|ui| {
        let path_label = if matches!(location, Location::Missing) {
            "Locate…"
        } else {
            "Change path"
        };
        if (location.is_ready() || install::supported())
            && ui
                .add_enabled(!own_install, egui::Button::new(path_label))
                .clicked()
        {
            action = Some(AppAction::Edit);
        }
        if install::supported() && (location.is_ready() || cfg!(target_os = "linux")) {
            let label = if location.is_ready() {
                "Check for updates"
            } else {
                "Versions…"
            };
            if ui
                .add_enabled(installing.is_none(), egui::Button::new(label))
                .clicked()
            {
                action = Some(AppAction::Versions);
            }
        }
        ui.hyperlink_to(
            "Releases",
            format!(
                "https://github.com/crisprintsstuff/{}/releases",
                app.repository
            ),
        )
        .on_hover_text(format!("View {} releases on GitHub", app.name));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (label, primary_action) = match location {
                Location::Ready(_) => ("Open", AppAction::Launch),
                _ if install::supported() => (install_label, AppAction::Install),
                _ => (path_label, AppAction::Edit),
            };
            let enabled = !matches!(primary_action, AppAction::Install) || installing.is_none();
            if ui.add_enabled(enabled, primary_button(label)).clicked() {
                action = Some(primary_action);
            }
        });
    });
    action
}
