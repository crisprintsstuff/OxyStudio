use super::*;
use crate::AppId;
use egui::{Context, Event, Pos2, Rect, vec2};

fn render(
    ctx: &Context,
    studio: &mut Studio,
    width: f32,
    click: Option<Pos2>,
) -> Vec<(String, Rect)> {
    let mut input = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 664.0))),
        ..Default::default()
    };
    if let Some(pos) = click {
        input.events.push(Event::PointerMoved(pos));
        for pressed in [true, false] {
            input.events.push(Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    let mut output = ctx.run_ui(input, |ui| studio.show_launcher(ui));
    output.textures_delta.clear();
    output
        .shapes
        .into_iter()
        .filter_map(|shape| {
            let egui::Shape::Text(text) = shape.shape else {
                return None;
            };
            Some((text.galley.text().to_owned(), text.visual_bounding_rect()))
        })
        .collect()
}

#[test]
fn library_groups_products_and_keeps_actions_with_the_right_app() {
    for width in [520.0, 920.0] {
        let ctx = Context::default();
        let mut studio = Studio::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
        studio.locations = APPS.iter().map(|app| (app.id, Location::Missing)).collect();
        studio.locations.insert(
            AppId::Shape,
            Location::Ready {
                path: "oxyshape".into(),
                version: Some(Version::parse("0.1.0-alpha.1").unwrap()),
            },
        );
        studio
            .locations
            .insert(AppId::Layer, Location::Unavailable("moved".into()));
        let labels = render(&ctx, &mut studio, width, None);
        let position = |label: &str| {
            labels
                .iter()
                .find(|(name, _)| name == label)
                .unwrap_or_else(|| panic!("missing {label}"))
                .1
                .center()
        };
        assert!(position("OxyShape").y < position("OxyLayer").y);
        assert!(position("OxyLayer").y < position("OxyBrush").y);
        assert!(position("0.1.0-alpha.1").x < width);
        assert!(position("Open").x < width);
        assert!(position("Fix location").x < width);
        assert!(!labels.iter().any(|(name, _)| name == "OxyConvert"));

        render(&ctx, &mut studio, width, Some(position("Fix location")));
        assert_eq!(studio.editor.take().unwrap().id, AppId::Layer);
        render(&ctx, &mut studio, width, Some(position("Tools")));
        assert_eq!(studio.library_tab, LibraryTab::Tools);
        let tools = render(&ctx, &mut studio, width, None);
        assert!(tools.iter().any(|(name, _)| name == "OxyInspect"));
        assert!(!tools.iter().any(|(name, _)| name == "OxyShape"));
    }
}
