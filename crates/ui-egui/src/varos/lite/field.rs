//! Lite's one field: every number, text and dropdown is the same box, [`HEIGHT`] tall with one
//! hairline, its text at the same place. A letter or an icon may stand in it at the left
//! ([`super::details::selection::prefixed`]) and the chevron of a list at its right. There are no
//! stepper arrows: ↑/↓, the wheel and a drag step a number (Shift tenfold, Alt or Command a tenth).
//!
//! The shared widgets keep their editing and call these for their look. Outside Lite each of the
//! small hooks gives back what the widget had.
use crate::theme::Tokens;
use crate::varos::theme_components::{FOUNDATION, compact};
use crate::widgets::SpinPick;
use egui::class::HasClasses as _;
use egui::{Align, Align2, Color32, FontId, Id, Layout, Margin, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, UiBuilder, UiStackInfo, vec2};

const LITE: bool = super::ENABLED;
pub(crate) const HEIGHT: f32 = FOUNDATION.control_height;
pub(crate) const RADIUS: u8 = FOUNDATION.control_radius;
/// The text's room at both ends of the box.
pub(crate) const PAD: i8 = 7;
/// The end of the box that opens its list, and the room the text leaves for it.
const CHEVRON: f32 = 20.;
const CHEVRON_ROOM: i8 = 19;
const SPIN: &str = "lite-field-spin";

/// What stands around the number of a `spin_*` field.
#[derive(Clone, Copy)]
struct Spin {
    chevron: bool,
    step: f64,
}

fn spin(ui: &Ui) -> Option<Spin> {
    ui.stack().iter().find_map(|node| node.tags().get_downcast::<Spin>(SPIN)).copied()
}

/// Where the box drawn last is kept, for the chevron that goes in it.
fn last() -> Id {
    Id::unique("lite-field-last")
}

/// The border of a field being edited.
pub(crate) fn focus(t: &Tokens) -> Color32 {
    if LITE { crate::varos::theme::ACCENT } else { t.accent }
}

/// The box's fill: a little lighter under the pointer.
pub(crate) fn fill(ui: &Ui, rect: Rect, t: &Tokens) -> Color32 {
    let hot = LITE && ui.is_enabled() && !ui.input(|i| i.pointer.any_down()) && ui.rect_contains_pointer(rect);
    if hot { t.hover } else { t.input }
}

/// The size of a field's text.
pub(crate) fn font(other: f32) -> f32 {
    if LITE { compact::LABEL } else { other }
}

/// The dropdown's own button is its box; elsewhere a frame around it is.
pub(crate) fn outer(color: Color32) -> Color32 {
    if LITE { Color32::TRANSPARENT } else { color }
}

/// The room at the right of box `rect` of field `id`, which its list's chevron may ask for.
pub(crate) fn right(ui: &Ui, id: Id, rect: Rect) -> i8 {
    if !LITE {
        return PAD;
    }
    ui.data_mut(|d| d.insert_temp(last(), (id, rect)));
    if spin(ui).is_some_and(|s| s.chevron) { CHEVRON_ROOM } else { PAD }
}

/// One arrow-key step of the field drawn in `ui`.
pub(crate) fn step(ui: &Ui) -> f64 {
    spin(ui).map_or(1., |s| s.step)
}

/// The modifiers an arrow key or a wheel turn steps with: Alt is a tenth, as in a drag.
pub(crate) fn step_modifiers(m: egui::Modifiers) -> egui::Modifiers {
    if LITE && m.alt { egui::Modifiers::COMMAND } else { m }
}

/// The next `spin_*` field steps no further than `max`.
pub(crate) fn up_to(ui: &Ui, max: f64) {
    if LITE {
        let pass = ui.ctx().cumulative_pass_nr();
        ui.data_mut(|d| d.insert_temp(last().with("max"), (pass, max)));
    }
}

pub(crate) fn take_max(ui: &Ui) -> f64 {
    let max = ui.data_mut(|d| d.remove_temp::<(u64, f64)>(last().with("max")));
    let now = ui.ctx().cumulative_pass_nr();
    max.filter(|(pass, _)| *pass == now).map_or(f64::INFINITY, |(_, max)| max)
}

/// A field whose objects differ says so until it is edited.
pub(crate) fn mixed(ui: &Ui, resp: &Response, mixed: bool, text: &str) {
    if !LITE || !mixed || !text.is_empty() || !ui.is_enabled() || ui.memory(|m| m.has_focus(resp.id)) {
        return;
    }
    let t = Tokens::get(ui.ctx());
    let line = |text: &str| ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(font(0.)), t.text_dim);
    let word = line(tl!("Mixed"));
    let galley = if word.size().x > resp.rect.width() { line("–") } else { word };
    let at = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), resp.rect).min;
    ui.painter().galley(at, galley, t.text_dim);
}

/// The tooltip of the field drawn last, while the pointer only rests on it.
pub(crate) fn tip(ui: &Ui, name: &str) {
    let Some((id, rect)) = ui.data(|d| d.get_temp::<(Id, Rect)>(last())) else { return };
    let resp = ui.interact(rect, id.with("tip"), Sense::hover());
    if !ui.memory(|m| m.has_focus(id)) && !ui.input(|i| i.pointer.any_down()) {
        resp.on_hover_text(name);
    }
}

/// The box itself.
pub(crate) fn paint(ui: &Ui, rect: Rect, editing: bool) {
    let t = Tokens::get(ui.ctx());
    let line = if editing { focus(&t) } else { t.input_border };
    ui.painter().rect(rect, RADIUS, fill(ui, rect, &t), Stroke::new(1., line), StrokeKind::Inside);
}

/// The one-line `text` as field `id`, `width` wide with its box, for the widgets that keep a buffer
/// of their own. Its response, and the box.
pub(crate) fn edit(ui: &mut Ui, id: Id, width: f32, text: egui::TextEdit<'_>) -> (Response, Rect) {
    let size = vec2(width, HEIGHT);
    ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_size(size);
        let rect = ui.max_rect();
        let t = Tokens::get(ui.ctx());
        paint(ui, rect, ui.memory(|m| m.has_focus(id)));
        let left = PAD + super::details::selection::paint_prefix(ui, rect, &t);
        let right = right(ui, id, rect);
        let resp = egui::Frame::NONE
            .inner_margin(Margin { left, right, top: 0, bottom: 0 })
            .show(ui, |ui| {
                crate::theme::strong_selected_text(ui);
                ui.add(
                    text.id(id)
                        .frame(egui::Frame::NONE)
                        .margin(Margin::ZERO)
                        .desired_width((width - f32::from(left) - f32::from(right)).max(1.))
                        .font(FontId::proportional(compact::LABEL))
                        .text_color(t.text_strong),
                )
            })
            .inner;
        (resp, rect)
    })
    .inner
}

/// Field `add` with room for a chevron; [`chevron`] then draws it. (Only a scope outside Lite.)
pub(crate) fn reserve<R>(ui: &mut Ui, chevron: bool, step: f64, add: impl FnOnce(&mut Ui) -> R) -> R {
    let info = UiStackInfo::default();
    let info = if LITE { info.with_tag_value(SPIN, Spin { chevron, step }) } else { info };
    ui.scope_builder(UiBuilder::new().ui_stack_info(info), add).inner
}

/// The chevron in the box drawn last, which opens a list as wide as that box.
pub(crate) fn chevron(ui: &Ui) -> Option<(Response, Rect)> {
    let (id, rect) = ui.data(|d| d.get_temp::<(Id, Rect)>(last()))?;
    let zone = Rect::from_min_max(Pos2::new(rect.right() - CHEVRON, rect.top()), rect.max);
    let resp = ui.interact(zone, id.with("presets"), Sense::click());
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let at = Rect::from_center_size(Pos2::new(rect.right() - 11., rect.center().y), vec2(12., 12.));
    crate::varos::theme::lite_appearance::arrow(ui, at, open);
    if resp.has_focus() {
        ui.painter().rect_stroke(zone.shrink(2.), RADIUS, Stroke::new(1., focus(&Tokens::get(ui.ctx()))), StrokeKind::Inside);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tl!("Presets")));
    Some((resp, rect))
}

/// `list` under the box of the field drawn last, opened by its chevron.
fn presets(ui: &Ui, list: impl FnOnce(&mut Ui)) {
    let Some((resp, rect)) = chevron(ui) else { return };
    egui::Popup::menu(&resp).anchor(rect).show(|ui| {
        crate::varos::theme::lite_appearance::menu(ui);
        ui.set_min_width(rect.width() - 14.);
        list(ui);
    });
}

/// A `spin_*` field: `add` draws the number, and `presets` (shown by `fmt`) go behind the chevron,
/// after Auto when it has that entry.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spinner(
    ui: &mut Ui,
    (step, min): (f64, f64),
    value: Option<f64>,
    auto: Option<bool>,
    list: &[f64],
    fmt: &dyn Fn(f64) -> String,
    add: impl FnOnce(&mut Ui) -> Option<f64>,
) -> Option<SpinPick> {
    reserve(ui, !list.is_empty(), step, |ui| {
        let mut out = add(ui).map(|v| SpinPick::Value(v.max(min)));
        if list.is_empty() {
            return out;
        }
        presets(ui, |ui| {
            if let Some(on) = auto
                && ui.selectable_label(on, tl!("Auto")).clicked()
            {
                out = Some(SpinPick::Auto);
            }
            let current = value.filter(|_| auto != Some(true));
            for p in list {
                if ui.selectable_label(current.is_some_and(|v| (v - p).abs() < 1e-6), fmt(*p)).clicked() {
                    out = Some(SpinPick::Value(*p));
                }
            }
        });
        out
    })
}

/// A text field with a list of ready texts.
pub(crate) fn text_presets(ui: &mut Ui, value: &str, list: &[&str], add: impl FnOnce(&mut Ui) -> Option<String>) -> Option<String> {
    reserve(ui, true, 1., |ui| {
        let mut out = add(ui);
        presets(ui, |ui| {
            for p in list {
                if ui.selectable_label(*p == value, *p).clicked() {
                    out = Some((*p).to_string());
                }
            }
        });
        out
    })
}

/// The box and the chevron of a dropdown at `rect` that draws its own content, which goes in the
/// rectangle returned.
pub(crate) fn dropdown_box(ui: &Ui, rect: Rect, open: bool) -> Rect {
    paint(ui, rect, open);
    let at = Rect::from_center_size(Pos2::new(rect.right() - 11., rect.center().y), vec2(12., 12.));
    crate::varos::theme::lite_appearance::arrow(ui, at, open);
    Rect::from_min_max(rect.min + vec2(f32::from(PAD), 0.), rect.max - vec2(f32::from(CHEVRON_ROOM) + 1., 0.))
}

/// The theme's part: egui's own dropdowns and drag values take the box too.
pub(crate) fn button_style(style: &mut egui::widget_style::AtomLayoutStyle, args: &egui::widget_style::StyleArgs<'_>) {
    use egui::widget_style::WidgetState;
    let t = Tokens::get(args.ctx);
    let open = args.classes.has_class(&egui::ComboBox::CLASS_OPEN) || args.state == WidgetState::Active;
    let combo = args.classes.has_class(&egui::ComboBox::CLASS) || args.classes.has_class(&egui::ComboBox::CLASS_OPEN);
    style.min_size.y = HEIGHT;
    style.frame = egui::Frame::NONE
        .fill(if args.state == WidgetState::Hovered { t.hover } else { t.input })
        .stroke(Stroke::new(1., if open { focus(&t) } else { t.input_border }))
        .corner_radius(RADIUS)
        .inner_margin(Margin { left: PAD - 1, right: if combo { 3 } else { PAD - 1 }, top: 0, bottom: 0 });
    style.text_style.font_id = FontId::proportional(compact::LABEL);
    style.text_style.color = t.text_strong;
}

/// The theme's part for text fields that keep the theme's frame.
pub(crate) fn text_style(style: &mut egui::widget_style::AtomLayoutStyle, state: egui::widget_style::WidgetState, t: &Tokens) {
    use egui::widget_style::WidgetState;
    let line = if state == WidgetState::Active { focus(t) } else { t.input_border };
    // The line of text and its margins are as tall as every other field, to a third of a point.
    style.frame = egui::Frame::NONE
        .fill(if state == WidgetState::Hovered { t.hover } else { t.input })
        .stroke(Stroke::new(1., line))
        .corner_radius(RADIUS)
        .inner_margin(Margin { left: PAD - 1, right: PAD - 1, top: 4, bottom: 5 });
    style.text_style.font_id = FontId::proportional(compact::LABEL);
    style.text_style.color = t.text_strong;
}

/// Selected text in a field: azure under it, as the border around it.
pub(crate) fn selection(ui: &mut Ui) {
    if LITE {
        ui.visuals_mut().selection.bg_fill = crate::varos::theme::ACCENT.gamma_multiply(0.4);
    }
}
