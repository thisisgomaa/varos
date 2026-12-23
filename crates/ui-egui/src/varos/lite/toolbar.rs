//! The tool strip's place: the rows of its right-click menu, and the edit mode where its grip moves
//! it to an edge or anywhere over the canvas ([`Layout::free`]).
use super::*;
use egui::Vec2;

/// What edit mode adds before the tools, and after them (where there is no room for a word: a tick).
const GRIP: f32 = 22.;
const TICK: f32 = 26.;
const DONE: f32 = 50.;
/// How near an edge the pointer docks the strip there.
const SNAP: f32 = 44.;
/// The canvas a free strip leaves around itself, and between itself and the zoom controls.
const MARGIN: f32 = 8.;
/// A press on the grip that moves less changes nothing.
const SLIP: f32 = 3.;

/// Edit mode, and in it the grip being held.
#[derive(Clone, Copy, Default)]
struct Edit {
    held: Option<Held>,
}
#[derive(Clone, Copy)]
struct Held {
    /// Where it was taken, and that from the strip's corner.
    origin: Pos2,
    grab: Vec2,
}
fn edit_id() -> Id {
    Id::unique("lite-toolbar-edit")
}
fn edit(ctx: &egui::Context) -> Option<Edit> {
    ctx.data(|d| d.get_temp(edit_id()))
}
pub(super) fn editing(ctx: &egui::Context) -> bool {
    edit(ctx).is_some()
}
/// The grip is held: the strip goes with the pointer.
pub(super) fn held(ctx: &egui::Context) -> bool {
    edit(ctx).is_some_and(|e| e.held.is_some())
}
fn hold(ctx: &egui::Context, held: Option<Held>) {
    ctx.data_mut(|d| d.insert_temp(edit_id(), Edit { held }));
}
pub(super) fn start(ctx: &egui::Context) {
    hold(ctx, None);
}
pub(super) fn stop(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Edit>(edit_id()));
}
/// Escape: the strip goes back where it was taken; not held, edit mode ends. True when it was used.
pub(super) fn escape(ctx: &egui::Context) -> bool {
    match edit(ctx) {
        Some(Edit { held: Some(_) }) => hold(ctx, None),
        Some(_) => stop(ctx),
        None => return false,
    }
    true
}

/// The strip as drawn: in edit mode with the room for its grip (`head`) and its Done button (`tail`).
pub(super) struct Bar {
    pub rect: Rect,
    pub vert: bool,
    pub step: f32,
    pub head: f32,
    pub tail: f32,
}
pub(super) fn bar(ctx: &egui::Context, area: Rect, l: &Layout) -> Bar {
    let (rect, vert, step) = strip_rect(area, l, false);
    let Some(edit) = edit(ctx) else { return Bar { rect, vert, step, head: 0., tail: 0. } };
    let room = if vert { area.height() } else { area.width() } - 2. * MARGIN - GRIP - 22.;
    let slots = tools::SLOTS.len() as f32;
    let mut min = rect.min - if vert { vec2(0., GRIP) } else { vec2(GRIP, 0.) };
    if let (Some(held), Some(p)) = (edit.held, ctx.input(|i| i.pointer.latest_pos())) {
        min = p - held.grab;
    }
    let l = if edit.held.is_some() { lifted(l) } else { l.clone() };
    let zoom = strip_rect(area, &l, true).0;
    let with = |tail: f32| {
        let step = step.min((room - tail) / slots).max(18.);
        let along = GRIP + step * slots + 22. + tail;
        let size = if vert { vec2(rect.width(), along) } else { vec2(along, rect.height()) };
        Bar { rect: clear(Rect::from_min_size(min, size), area.shrink(MARGIN), zoom), vert, step, head: GRIP, tail }
    };
    // The word only where it moves no tool.
    let word = with(DONE);
    if vert || room < step * slots + DONE || word.rect.min.distance(min) > 0.5 { with(TICK) } else { word }
}
/// `l` with the strip at no edge, as while it is held.
pub(super) fn lifted(l: &Layout) -> Layout {
    Layout { free: Some(l.free.unwrap_or([0.5, 0.5])), ..l.clone() }
}

/// `r` moved the least that puts it inside `room` and off the `zoom` controls.
fn clear(r: Rect, room: Rect, zoom: Rect) -> Rect {
    let x = r.left().min(room.right() - r.width()).max(room.left());
    let y = r.top().min(room.bottom() - r.height()).max(room.top());
    let r = Rect::from_min_size(pos2(x, y), r.size());
    let zoom = zoom.expand(MARGIN);
    if !r.intersects(zoom) {
        return r;
    }
    [pos2(r.left(), zoom.top() - r.height()), pos2(r.left(), zoom.bottom()), pos2(zoom.left() - r.width(), r.top()), pos2(zoom.right(), r.top())]
        .into_iter()
        .map(|min| Rect::from_min_size(min, r.size()))
        .filter(|to| room.expand(0.5).contains_rect(*to))
        .min_by(|a, b| a.min.distance(r.min).total_cmp(&b.min.distance(r.min)))
        .unwrap_or(r)
}
/// The free strip of `size`, `at` this part of the room it can move in.
pub(super) fn free_rect(area: Rect, size: Vec2, at: [f32; 2], zoom: Rect) -> Rect {
    let room = area.shrink(MARGIN);
    let travel = (room.size() - size).max(Vec2::ZERO);
    let at = at.map(|v| if v.is_finite() { v } else { 0.5 });
    clear(Rect::from_min_size(room.min + vec2(at[0].clamp(0., 1.), at[1].clamp(0., 1.)) * travel, size), room, zoom)
}
/// Where a strip of `size` with its corner at `min` is, for [`free_rect`].
fn part(area: Rect, size: Vec2, min: Pos2) -> [f32; 2] {
    let room = area.shrink(MARGIN);
    let part = |d: f32, travel: f32| if travel > 0. { (d / travel).clamp(0., 1.) } else { 0. };
    [part(min.x - room.left(), room.width() - size.x), part(min.y - room.top(), room.height() - size.y)]
}

/// The edge the strip docks at when let go at `p`.
fn dock(area: Rect, p: Pos2) -> Option<u8> {
    [(area.bottom() - p.y, 2), (p.x - area.left(), 3), (area.right() - p.x, 1)]
        .into_iter()
        .filter(|(d, _)| *d < SNAP)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, edge)| edge)
}
/// The highlighted dock under a held strip. (Instead of [`boxes::drag`], which has the highlight
/// at other times.)
pub(super) fn feedback(ctx: &egui::Context, area: Rect, l: &Layout) {
    let at = edit(ctx).and_then(|e| e.held).zip(ctx.input(|i| i.pointer.latest_pos()));
    let edge = at.filter(|(held, p)| held.origin.distance(*p) >= SLIP).and_then(|(_, p)| dock(area, p));
    let place = edge.map(|edge| {
        let zone = strip_rect(area, &Layout { edge, free: None, ..l.clone() }, false).0.expand(4.);
        match edge {
            1 => (zone, tl!("Dock right")),
            3 => (zone, tl!("Dock left")),
            _ => (zone, tl!("Dock bottom")),
        }
    });
    boxes::glow(ctx, place);
}

/// The grip and Done of the strip `bar`, in its `ui`. What is done with them, and a press anywhere
/// else, changes the layout or ends edit mode.
pub(super) fn controls(ui: &mut Ui, area: Rect, bar: &Bar, l: &mut Layout) {
    let ctx = ui.ctx().clone();
    let Some(edit) = edit(&ctx) else { return };
    let r = bar.rect;
    ui.painter().rect_stroke(r, compact::PANEL, Stroke::new(1.5, boxes::accent(&ctx).0), StrokeKind::Inside);
    let (grip, done) = if bar.vert {
        (r.with_max_y(r.top() + bar.head), r.with_min_y(r.bottom() - bar.tail))
    } else {
        (r.with_max_x(r.left() + bar.head), r.with_min_x(r.right() - bar.tail))
    };
    let res = ui.interact(grip, Id::unique("lite-toolbar-grip"), Sense::drag());
    let ink = if res.hovered() || edit.held.is_some() { FG } else { DIM };
    for (a, b) in [(-1., -1.), (-1., 0.), (-1., 1.), (1., -1.), (1., 0.), (1., 1.)] {
        let (a, b) = (a * 2.5 + 1., b * 5.);
        ui.painter().circle_filled(grip.center() + if bar.vert { vec2(b, a) } else { vec2(a, b) }, 1.3, ink);
    }
    res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Move toolbar")));
    if res.drag_started_by(egui::PointerButton::Primary)
        && let Some(origin) = ctx.input(|i| i.pointer.press_origin())
    {
        tools::close_flyout(&ctx);
        hold(&ctx, Some(Held { origin, grab: origin - r.min }));
    } else if let Some(held) = edit.held
        && !res.dragged()
    {
        hold(&ctx, None);
        let dropped = res.drag_stopped() && !ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if let Some(p) = ctx.input(|i| i.pointer.latest_pos()).filter(|p| dropped && held.origin.distance(*p) >= SLIP) {
            if let Some(edge) = dock(area, p) {
                (l.edge, l.free) = (edge, None);
            } else {
                // The tools stay where they are when edit mode ends.
                let size = strip_rect(area, &lifted(l), false).0.size();
                let min = r.min + if bar.vert { vec2(0., bar.head) } else { vec2(bar.head, 0.) };
                l.free = Some(part(area, size, min));
            }
        }
        ctx.request_repaint();
    }
    res.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(tl!("Drag to move"));
    if held(&ctx) {
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    }

    let button = done.shrink2(if bar.vert { vec2(8., 4.) } else { vec2(4., 9.) });
    let res = ui.interact(button, Id::unique("lite-toolbar-done"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    ui.painter().rect_filled(button, compact::CONTROL, if res.hovered() { Color32::WHITE } else { FG });
    if bar.tail < DONE {
        tick(ui, button.center(), BG);
    } else {
        text(ui, button, tl!("Done"), BG, compact::LABEL);
    }
    res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tl!("Done")));
    let outside = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !r.contains(p)));
    if res.clicked() || outside && !tools::flyout_open(&ctx) {
        stop(&ctx);
        ctx.request_repaint();
    }
}

/// How tall [`rows`] are.
pub(super) const ROWS_H: f32 = tools::ROW * 5. + 24. + 9. * 2.;

/// The strip's own rows in its right-click menu. True when one was chosen.
pub(super) fn rows(ui: &mut Ui, l: &mut Layout) -> bool {
    let mut chosen = false;
    if row(ui, tl!("Edit toolbar"), None).clicked() {
        start(ui.ctx());
        chosen = true;
    }
    rule(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::hover());
    let heading = crate::i18n::t(PREF_LABEL);
    ui.painter().text(r.left_center() + vec2(9., 0.), Align2::LEFT_CENTER, heading, egui::FontId::proportional(compact::LABEL), DIM);
    for (name, edge) in [("Bottom", 2), ("Left", 3), ("Right", 1)] {
        if row(ui, crate::i18n::t(name), Some(l.free.is_none() && l.edge == edge)).clicked() {
            (l.edge, l.free) = (edge, None);
            chosen = true;
        }
    }
    rule(ui);
    if row(ui, tl!("Reset position"), None).clicked() {
        (l.edge, l.free) = (Layout::default().edge, None);
        chosen = true;
    }
    chosen
}
fn tick(ui: &Ui, at: Pos2, col: Color32) {
    let stroke = Stroke::new(1.6, col);
    let points = [vec2(-4.5, 0.5), vec2(-1.5, 3.5), vec2(4.5, -3.5)].map(|d| at + d);
    ui.painter().line(points.to_vec(), stroke);
}
pub(super) fn rule(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.), Sense::hover());
    ui.painter().hline(r.shrink(6.).x_range(), r.center().y, Stroke::new(1., Color32::from_gray(51)));
}
/// A row of the menu; `on`: one of several choices, ticked when chosen.
fn row(ui: &mut Ui, label: &str, on: Option<bool>) -> egui::Response {
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), tools::ROW), Sense::click());
    if res.hovered() {
        ui.painter().rect_filled(r, compact::CONTROL, Color32::from_gray(44));
    }
    if on == Some(true) {
        tick(ui, r.left_center() + vec2(16., 0.), FG);
    }
    let indent = if on.is_some() { 34. } else { 9. };
    ui.painter().text(r.left_center() + vec2(indent, 0.), Align2::LEFT_CENTER, label, egui::FontId::proportional(compact::BODY), FG);
    res.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label),
        None => egui::WidgetInfo::labeled(egui::Role::Button, true, label),
    });
    res
}
