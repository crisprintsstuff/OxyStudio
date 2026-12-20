//! Small, resolution-independent marks for the library.

use super::{BACKGROUND, TERRACOTTA};
use crate::{AppId, AppSpec};
use eframe::egui::{self, Color32, Shape, Stroke, Ui, vec2};

pub(super) fn studio(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), egui::Sense::hover());
    let center = rect.center();
    ui.painter().rect_filled(rect, 6, TERRACOTTA);
    ui.painter().add(Shape::convex_polygon(
        vec![
            center + vec2(-4.0, -6.0),
            center + vec2(6.0, 0.0),
            center + vec2(-4.0, 6.0),
        ],
        BACKGROUND,
        Stroke::NONE,
    ));
}

pub(super) fn product(ui: &mut Ui, app: &AppSpec) {
    let [r, g, b] = app.accent;
    let color = Color32::from_rgb(r, g, b);
    let (rect, _) = ui.allocate_exact_size(vec2(38.0, 38.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 9, color.gamma_multiply(0.16));
    let stroke = Stroke::new(1.7, color);
    let point = |x: i8, y: i8| rect.center() + vec2(x as f32, y as f32);
    let line = |points: &[(i8, i8)]| {
        painter.add(Shape::line(
            points.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    match app.id {
        AppId::Brush | AppId::BrushBeta => {
            line(&[(-6, 2), (6, -10), (9, -10), (10, -7), (-2, 5)]);
            line(&[
                (-6, 2),
                (-2, 5),
                (-3, 8),
                (-6, 10),
                (-11, 10),
                (-9, 7),
                (-9, 4),
                (-6, 2),
            ]);
            if app.id == AppId::BrushBeta {
                line(&[(4, 6), (10, 6)]);
                line(&[(7, 3), (7, 9)]);
            }
        }
        AppId::Shape => {
            line(&[
                (0, -11),
                (10, -6),
                (10, 6),
                (0, 11),
                (-10, 6),
                (-10, -6),
                (0, -11),
            ]);
            line(&[(-10, -6), (0, 0), (10, -6)]);
            line(&[(0, 0), (0, 11)]);
        }
        AppId::Character => {
            painter.circle_stroke(point(0, -5), 5.0, stroke);
            line(&[(-10, 10), (-9, 6), (-5, 3), (5, 3), (9, 6), (10, 10)]);
        }
        AppId::Designer => {
            line(&[
                (-5, -9),
                (-2, -6),
                (2, -6),
                (5, -9),
                (12, -5),
                (9, 1),
                (6, 0),
                (6, 10),
                (-6, 10),
                (-6, 0),
                (-9, 1),
                (-12, -5),
                (-5, -9),
            ]);
        }
        AppId::Pixel => {
            for (row, bits) in [0b01010, 0b11111, 0b10101, 0b11111, 0b10001]
                .into_iter()
                .enumerate()
            {
                for col in 0..5 {
                    if bits & (1 << col) != 0 {
                        painter.rect_filled(
                            egui::Rect::from_center_size(
                                point(4 * col - 8, 4 * row as i8 - 8),
                                vec2(4.0, 4.0),
                            ),
                            0,
                            color,
                        );
                    }
                }
            }
        }
        AppId::Layer => {
            line(&[(0, -10), (11, -5), (0, 0), (-11, -5), (0, -10)]);
            line(&[(-11, 0), (0, 5), (11, 0)]);
            line(&[(-11, 5), (0, 10), (11, 5)]);
        }
        AppId::Convert => {
            line(&[(-5, -6), (-11, 0), (-5, 6)]);
            line(&[(5, -6), (11, 0), (5, 6)]);
            line(&[(2, -9), (-2, 9)]);
        }
        AppId::Inspect => {
            painter.circle_stroke(point(-2, -2), 8.0, stroke);
            line(&[(4, 4), (10, 10)]);
        }
    }
}
