//! Lite's solid colour mode. Reuse the existing picker gestures so previews,
//! cancellation, recent colours and undo follow the same path as the wheel.
use super::*;
use egui::{Mesh, Painter};

pub(super) const BODY_H: f32 = SIDE + 68.;
const SIDE: f32 = W - 24.;

fn band(p: &Painter, r: Rect, a: Color32, b: Color32, vertical: bool) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(r.left_top(), a);
    mesh.colored_vertex(r.right_top(), if vertical { a } else { b });
    mesh.colored_vertex(r.left_bottom(), if vertical { b } else { a });
    mesh.colored_vertex(r.right_bottom(), b);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    p.add(egui::Shape::mesh(mesh));
}

fn cursor(p: &Painter, at: Pos2, c: Color32) {
    p.circle_filled(at, 6.5, Color32::from_black_alpha(130));
    p.circle(at, 5., c, Stroke::new(2., Color32::WHITE));
}

pub(super) fn show(ui: &mut Ui, origin: Pos2, st: &mut State, v: &View) {
    let sv = Rect::from_min_size(origin + vec2(12., 10.), vec2(SIDE, SIDE));
    let hue = Rect::from_min_size(sv.left_bottom() + vec2(0., 13.), vec2(SIDE, 10.));
    field(ui, sv, hue, st);
    let alpha = Rect::from_min_size(hue.left_bottom() + vec2(-sliders::KNOB_R, 8.), vec2(SIDE + sliders::KNOB_R * 2., 24.));
    ui.scope_builder(egui::UiBuilder::new().max_rect(alpha).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        fields::alpha_slider(ui, st, v, alpha.width());
    });
}

pub(super) fn field(ui: &mut Ui, sv: Rect, hue: Rect, st: &mut State) {
    for (r, g, label) in [(sv, Gesture::Triangle, "Saturation and brightness"), (hue, Gesture::Ring, "Hue")] {
        let rect = if g == Gesture::Ring { r.expand2(vec2(2., 5.)) } else { r };
        let hit = ui.interact(rect, ui.scope_id().with(label), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Crosshair);
        hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, ui.is_enabled(), label));
        if ui.is_enabled()
            && (hit.is_pointer_button_down_on() || hit.clicked() || hit.drag_stopped())
            && (st.gesture.is_none() || st.gesture == Some(g))
            && let Some(pt) = hit.interact_pointer_pos()
        {
            st.start(g);
            st.channels = None;
            let x = ((pt.x - r.left()) / r.width()).clamp(0., 1.);
            if g == Gesture::Ring {
                st.hsva[0] = x;
            } else {
                st.hsva[1] = x;
                st.hsva[2] = ((r.bottom() - pt.y) / r.height()).clamp(0., 1.);
            }
            st.change = true;
        }
    }
    let [h, s, b, _] = st.hsva;
    let p = ui.painter();
    band(p, sv, Color32::WHITE, hsv_c32(h, 1., 1.), false);
    band(p, sv, Color32::TRANSPARENT, Color32::BLACK, true);
    cursor(p, sv.left_bottom() + vec2(s * sv.width(), -b * sv.height()), hsv_c32(h, s, b));
    for i in 0..6 {
        let a = i as f32 / 6.;
        let z = (i + 1) as f32 / 6.;
        let r = Rect::from_min_max(hue.left_top() + vec2(a * hue.width(), 0.), hue.left_bottom() + vec2(z * hue.width(), 0.));
        band(p, r, hsv_c32(a, 1., 1.), hsv_c32(z, 1., 1.), false);
    }
    cursor(p, hue.left_center() + vec2(h * hue.width(), 0.), hsv_c32(h, 1., 1.));
}

pub(super) fn values(ui: &mut Ui, origin: Pos2, st: &mut State, v: &View, acts: &mut Vec<Action>) {
    let r = Rect::from_min_size(origin + vec2(12., 0.), vec2(SIDE, fields::ROW_H));
    ui.scope_builder(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        ui.add_space(24.0);
        fields::hex(ui, st, v, acts);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            fields::alpha_field(ui, st, v, acts);
        });
    });
}
