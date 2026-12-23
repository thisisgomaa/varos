//! Lite's Appearance footer uses the shared panel buttons and Varos's tinted icon overrides.
use super::tests_frame::app;
use crate::{VectorcraftApp, icons, panels};
use egui::{Role, Shape, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;

#[test]
fn stroke_is_hollow_and_fill_is_solid_with_a_plus_on_both() {
    for (name, filled) in [("dc-new-stroke", false), ("dc-new-fill", true)] {
        let egui::ImageSource::Bytes { bytes, .. } = icons::source(name) else { panic!("missing {name}") };
        let image = egui_extras::image::load_svg_bytes(bytes.as_ref(), &Default::default()).unwrap();
        assert_eq!(image[(8, 8)].a() > 0, filled, "{name}");
        for point in [(2, 8), (8, 2), (14, 18), (18, 14), (22, 18), (18, 22)] {
            assert!(image[point].a() > 0, "{name} at {point:?}");
        }
    }
}

#[test]
fn all_six_appearance_footer_buttons_show_their_names_on_hover() {
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 100, "height": 100})).unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(320., 500.))
        .with_accessibility_check(false)
        .with_step_dt(0.25)
        .with_context_setup(|ctx| {
            crate::theme::install_fonts(ctx);
            egui_extras::install_image_loaders(ctx);
            ctx.all_styles_mut(|s| s.interaction.tooltip_delay = 0.0);
        })
        .build_ui_state(|ui, app: &mut VectorcraftApp| panels::appearance::show(app, ui), app);
    h.run_steps(3);
    for name in ["Add New Stroke", "Add New Fill", "Add New Effect", "Clear Appearance", "Duplicate Selected Item", "Delete Selected Item"] {
        let at = h.get_by_role_and_label(Role::Button, name).rect().center();
        h.hover_at(at);
        h.run_steps(4);
        assert!(h.output().shapes.iter().any(|s| matches!(&s.shape, Shape::Text(t) if t.galley.text() == name)), "missing tooltip for {name}");
    }
}
