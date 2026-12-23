//! Lite's Control bar: one row of groups, 24 pt controls on one line, a hairline between groups and
//! three buttons pinned at its right end. A group is drawn whole or not at all: the ones that do
//! not fit are in the "…" menu, with what the row leaves out (panels, Style, Recolor Artwork…).
use super::details::selection::{Prefix, prefixed};
use super::{Id, field};
use crate::panels::{self, artboards, character, graphic_styles, stroke, transform};
use crate::theme::{self, Tokens};
use crate::varos::theme_components::compact;
use crate::{VectorcraftApp, chrome, icons, menus, widgets};
use egui::{Align, Color32, FontId, Layout, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, Ui, UiBuilder, UiStackInfo, pos2, vec2};
use serde_json::json;
use vectorcraft_color::Paint;
use vectorcraft_doc::NodeKind;

pub(super) const HEIGHT: f32 = 40.;
const PAD: f32 = 10.;
/// Between the controls of a group; between a group and the hairline beside it.
const GAP: f32 = 6.;
const APART: f32 = 8.;
const BUTTON: egui::Vec2 = vec2(22., field::HEIGHT);
const PINNED: f32 = 3. * BUTTON.x;
const WEIGHT_W: f32 = 78.;
pub(crate) const PROFILE_W: f32 = 62.;
const OPACITY_W: f32 = 80.;
/// The least and the most an X, Y, W or H field takes.
const XYWH_W: [f32; 2] = [71., 92.];
const NAME_W: f32 = 160.;
/// The "…" menu: X, Y over W, the link and H; wider parts wrap.
const MORE_W: f32 = 240.;
const TAG: &str = "lite-control-bar";

/// Whether `ui` is this bar, or its "…" menu.
pub(crate) fn inside(ui: &Ui) -> bool {
    super::ENABLED && ui.stack().iter().any(|node| node.tags().contains(TAG))
}

/// The line between two parts of a contextual tool's controls.
pub(crate) fn separator(ui: &mut Ui) {
    if !inside(ui) {
        ui.separator();
        return;
    }
    ui.add_space(APART - GAP);
    let (r, _) = ui.allocate_exact_size(vec2(1., 16.), Sense::hover());
    ui.painter().rect_filled(r, 0, Tokens::get(ui.ctx()).border);
    ui.add_space(APART - GAP);
}

/// The line at the start or the end of those controls: here the bar draws it.
pub(crate) fn edge(ui: &mut Ui) {
    if !inside(ui) {
        ui.separator();
    }
}

/// Number field `add` with its `letter` inside, called `name` by its tooltip.
pub(crate) fn lettered<R>(ui: &mut Ui, letter: &'static str, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    named(ui, Prefix::Letter(letter), name, add)
}
fn named<R>(ui: &mut Ui, prefix: Prefix, name: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let out = prefixed(ui, prefix, add);
    field::tip(ui, name);
    out
}

/// A Fill or Stroke chip: a field's box round the paint, a ring for a stroke.
pub(crate) fn chip(ui: &mut Ui, paint: &Paint, mixed: bool, ring: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(field::HEIGHT, field::HEIGHT), Sense::click());
    field::paint(ui, rect, resp.has_focus());
    let inner = rect.shrink(4.);
    let t = Tokens::get(ui.ctx());
    if mixed {
        ui.painter().text(inner.center(), egui::Align2::CENTER_CENTER, "?", FontId::proportional(compact::LABEL), t.text_strong);
        if ring {
            ui.painter().rect_stroke(inner, 0, Stroke::new(1., t.text_dim), egui::StrokeKind::Inside);
        }
        return resp;
    }
    let edge = Stroke::new(1., t.text_disabled);
    widgets::paint_chip(ui, inner, paint);
    if ring {
        ui.painter().rect_filled(inner.shrink(4.), 0, t.input);
        if matches!(paint, Paint::None) {
            ui.painter().line_segment([inner.left_bottom(), inner.right_top()], Stroke::new(1.6, Color32::from_rgb(0xe0, 0x20, 0x20)));
        }
        ui.painter().rect_stroke(inner.shrink(4.), 0, edge, egui::StrokeKind::Outside);
    }
    // A dark paint still shows its edges.
    ui.painter().rect_stroke(inner, 0, edge, egui::StrokeKind::Outside);
    resp
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Group {
    Name,
    Anchors,
    Image,
    Tool,
    Envelope,
    Paint,
    Opacity,
    Type,
    Align,
    Transform,
    BoardSize,
    BoardName,
    BoardTransform,
    BoardArt,
}
use Group::*;

/// Who keeps its place in a narrow bar, first to last.
const KEEP: [Group; 14] =
    [Name, BoardSize, Paint, BoardName, Image, Anchors, Tool, Envelope, Type, Opacity, BoardTransform, Transform, Align, BoardArt];

impl Group {
    fn title(self) -> &'static str {
        match self {
            Name => "",
            Anchors => tl!("Anchor Point"),
            Image => tl!("Image"),
            Tool => tl!("Tool Options"),
            Envelope => tl!("Envelope"),
            Paint => tl!("Fill and Stroke"),
            Opacity => tl!("Opacity"),
            Type => tl!("Character"),
            Align => tl!("Align"),
            Transform | BoardTransform => tl!("Transform"),
            BoardSize | BoardName => tl!("Artboard"),
            BoardArt => tl!("Artwork"),
        }
    }

    /// The width it always takes. The others are measured.
    fn width(self) -> Option<f32> {
        match self {
            Paint => Some(2. * field::HEIGHT + WEIGHT_W + PROFILE_W + 3. * GAP),
            Opacity => Some(OPACITY_W),
            Align => Some(6. * BUTTON.x),
            Transform => Some(4. * XYWH_W[0] + BUTTON.x + 4. * GAP),
            _ => None,
        }
    }
}

/// The groups for what is selected and the tool in use, in the order they show.
fn groups(app: &mut VectorcraftApp) -> Vec<Group> {
    let boxed = app.selection_box().is_some();
    let Some(st) = app.session.active() else { return vec![Name] };
    if app.session.tool_id() == "artboard" {
        return if st.doc.artboards.is_empty() { vec![Name, BoardSize] } else { vec![Name, BoardSize, BoardName, BoardTransform, BoardArt] };
    }
    let one = if let [id] = st.selection.objects[..] { st.doc.node(id) } else { None };
    let image = one.is_some_and(|n| matches!(n.kind, NodeKind::Image(_)) || panels::image_trace::is_trace(n));
    let selected = !st.selection.is_empty();
    let mut out = vec![Name];
    out.extend((chrome::anchor_controls(app) != chrome::AnchorControls::None).then_some(Anchors));
    out.extend(image.then_some(Image));
    out.extend([Tool, Envelope]);
    out.extend((!image).then_some(Paint));
    out.push(Opacity);
    out.extend(character::text_style(app).is_some().then_some(Type));
    out.extend(selected.then_some(Align));
    out.extend((selected && boxed).then_some(Transform));
    out
}

/// What the object or the tool is called at the start of the bar.
fn name(app: &VectorcraftApp) -> &'static str {
    let Some(st) = app.session.active() else { return tl!("No Document") };
    if app.session.tool_id() == "artboard" {
        return tl!("Artboard");
    }
    match st.selection.objects[..] {
        [_] if chrome::anchor_controls(app) != chrome::AnchorControls::None => tl!("Anchor Point"),
        [id] => match st.doc.node(id) {
            Some(vectorcraft_doc::Node { kind: NodeKind::Image(im), .. }) if im.link.is_some() => tl!("Linked File"),
            Some(vectorcraft_doc::Node { kind: NodeKind::Image(_), .. }) => tl!("Embedded"),
            Some(n) if panels::image_trace::is_trace(n) => tl!("Image Tracing"),
            _ => tl!(panels::appearance::object_label(app)),
        },
        _ if st.selection.subjects().len() > 1 => tl!("Mixed Objects"),
        _ => tl!(panels::appearance::object_label(app)),
    }
}

/// Draws `add` as part of the bar: its sizes, and what [`inside`] looks for.
fn styled<R>(ui: &mut Ui, build: UiBuilder, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(build.ui_stack_info(UiStackInfo::default().with_tag(TAG)), |ui| {
        crate::varos::theme_components::FOUNDATION.panel_text(ui);
        ui.spacing_mut().item_spacing = vec2(GAP, 4.);
        ui.spacing_mut().interact_size.y = field::HEIGHT;
        add(ui)
    })
    .inner
}

pub(super) fn show(app: &mut VectorcraftApp, ui: &mut Ui, r: Rect) {
    ui.scope_builder(UiBuilder::new().max_rect(r).ui_stack_info(UiStackInfo::default().with_tag("shell-panel")), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(r));
        let hidden = row(app, ui, r);
        pinned(app, ui, r, &hidden);
    });
}

fn band(r: Rect, left: f32, right: f32) -> Rect {
    let y = (r.center().y - field::HEIGHT / 2.).round();
    Rect::from_min_max(pos2(left, y), pos2(right.max(left), y + field::HEIGHT))
}
fn hairline(ui: &Ui, r: Rect, x: f32) -> Shape {
    let line = Rect::from_center_size(pos2(x + 0.5, r.center().y), vec2(1., 16.));
    Shape::rect_filled(line, 0, Tokens::get(ui.ctx()).border)
}

/// The groups that fit, from the left; the ones that do not.
fn row(app: &mut VectorcraftApp, ui: &mut Ui, r: Rect) -> Vec<Group> {
    let between = 2. * APART + 1.;
    let limit = r.right() - PAD - PINNED - between;
    let all = groups(app);
    // What a group measured depends on what is selected and the tool in use.
    let what = app.session.active().map(|st| (st.selection.objects.clone(), st.selection.anchors.len(), st.isolation.is_some()));
    let context = Id::unique(("lite-cb-width", what, app.session.tool_id(), tl!("More")));
    let measured = |ui: &Ui, g: Group| g.width().or_else(|| ui.data(|d| d.get_temp::<f32>(context.with(g)))).unwrap_or_default();
    let mut room = limit - r.left() - PAD;
    let mut fits = vec![];
    for g in KEEP.into_iter().filter(|g| all.contains(g)) {
        let w = measured(ui, g);
        let w = if g == Name || w <= 0. { w } else { w + between };
        if g == Name || w <= room + 0.5 {
            room -= w;
            fits.push(g);
        }
    }
    let mut x = r.left() + PAD;
    let clip = ui.clip_rect();
    for g in all.iter().copied().filter(|g| fits.contains(g)) {
        let left = if g == Name { x } else { x + between };
        let line = ui.painter().add(Shape::Noop);
        let area = band(r, left, limit);
        let build = UiBuilder::new().scope_id(Id::unique(("lite-cb", g))).max_rect(area).layout(Layout::left_to_right(Align::Center));
        let extra = if g == Transform { room.max(0.) } else { 0. };
        let width = styled(ui, build, |ui| {
            ui.set_clip_rect(clip.intersect(Rect::from_x_y_ranges(clip.left()..=limit + 1., clip.y_range())));
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            draw(app, ui, g, extra);
            ui.min_rect().width()
        });
        if g.width().is_none() && (measured(ui, g) - width).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(context.with(g), width));
            ui.ctx().request_discard("the Control bar measured a group");
        }
        if width > 0.5 {
            if g != Name {
                ui.painter().set(line, hairline(ui, r, x + APART));
            }
            x = left + width;
        }
    }
    #[cfg(test)]
    ui.data_mut(|d| {
        d.insert_temp(Id::unique("lite-cb-row"), (x, limit));
        d.insert_temp(Id::unique("lite-cb-hidden"), all.len() - fits.len());
    });
    all.into_iter().filter(|g| !fits.contains(g)).collect()
}

fn draw(app: &mut VectorcraftApp, ui: &mut Ui, g: Group, extra: f32) {
    let t = Tokens::get(ui.ctx());
    match g {
        Name => {
            ui.scope(|ui| {
                ui.set_max_width(NAME_W);
                ui.add(egui::Label::new(RichText::new(name(app)).font(theme::semibold(compact::LABEL)).color(t.text_strong)).truncate());
            });
            if app.session.tool_id() != "artboard" {
                chrome::isolation_button(app, ui);
            }
        }
        Anchors => {
            let controls = chrome::anchor_controls(app);
            chrome::anchor_buttons(app, ui, controls);
        }
        Image => {
            let _ = crate::place::control_bar_details(app, ui) || panels::image_trace::control_bar(app, ui);
        }
        Tool => crate::toolbar::control_bar_options(app, ui),
        Envelope => crate::dialogs::envelope::control_bar(app, ui),
        Paint => paint(app, ui),
        Opacity => opacity(app, ui),
        Type => {
            let Some((s, _)) = character::text_style(app) else { return };
            character::font_pickers(app, ui, &s, ("cb-font", "cb-font-style"), (150., 96.));
            character::size_field(app, ui, "cb-font-size", 78.);
        }
        Align => align(app, ui),
        Transform => xywh(app, ui, (XYWH_W[0] + (extra / 4.).floor()).min(XYWH_W[1])),
        BoardSize | BoardName | BoardTransform | BoardArt => board(app, ui, g),
    }
}

fn paint(app: &mut VectorcraftApp, ui: &mut Ui) {
    panels::paint_chip(app, ui, false, field::HEIGHT, false);
    panels::paint_chip(app, ui, true, field::HEIGHT, false);
    let shown = panels::current_stroke(app);
    let mixed = panels::stroke_mixed(app, ui.ctx());
    let weight = stroke::shown_weight(app, shown.as_ref(), &mixed);
    named(ui, Prefix::Weight, tl!("Stroke Weight"), |ui| stroke::weight_field(app, ui, "cb-stroke", weight, WEIGHT_W));
    if let Some(id) = stroke::profile_dropdown(app, ui, shown.as_ref().and_then(|s| s.profile.as_ref())) {
        app.run("stroke.set", json!({ "profile": id })).ok();
    }
}

fn opacity(app: &mut VectorcraftApp, ui: &mut Ui) {
    let selected = app.session.active().is_some_and(|st| !st.selection.objects.is_empty());
    let now = if selected { panels::current_transparency(app).map_or(1., |t| t.0) } else { 1. };
    // Nothing selected: there is nothing to set.
    let set = ui
        .add_enabled_ui(selected, |ui| {
            named(ui, Prefix::Opacity, tl!("Opacity"), |ui| {
                let presets: Vec<f64> = (0..=10).rev().map(|i| f64::from(i) * 10.).collect();
                field::up_to(ui, 100.);
                widgets::spin_plain_named(ui, "cb-opacity", Some(tl!("Opacity")), Some(f64::from(now) * 100.), "%", 0, OPACITY_W, 1., 0., &presets)
            })
        })
        .inner;
    if let Some(o) = set {
        app.run("transparency.set", json!({ "opacity": o.clamp(0., 100.) })).ok();
    }
}

/// A button of the align row and of the pinned ones.
fn button(ui: &mut Ui, tip: &str, on: bool, glyph: impl FnOnce(&Ui, Rect, Color32)) -> Response {
    let (rect, resp) = ui.allocate_exact_size(BUTTON, Sense::click());
    let t = Tokens::get(ui.ctx());
    if on || resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(rect, field::RADIUS, if on { t.tool_active } else { t.hover });
    }
    let color = if on {
        t.text_strong
    } else if ui.is_enabled() {
        t.icon
    } else {
        t.text_disabled
    };
    glyph(ui, Rect::from_center_size(rect.center(), vec2(15., 15.)), color);
    resp.widget_info(|| widgets::icon_button_info(ui.is_enabled(), on, tip));
    resp.on_hover_text(tip)
}

fn align(app: &mut VectorcraftApp, ui: &mut Ui) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        for (icon, tip, command) in super::details::selection::align_commands() {
            if button(ui, tip, false, |ui, r, c| icons::paint(ui, icon, r, c)).clicked() {
                menus::invoke(app, command, json!({}));
            }
        }
    });
}

/// The link between W and H.
fn link(app: &mut VectorcraftApp, ui: &mut Ui) {
    let on = app.session.prefs.constrain_proportions;
    let icon = if on { "link" } else { "link-2-off" };
    if button(ui, tl!("Constrain Width and Height Proportions"), on, |ui, r, c| icons::paint(ui, icon, r, c)).clicked() {
        transform::set_pref(app, "constrainProportions", !on);
    }
}

/// X, Y, W, the link and H showing `values`: the one that was edited.
fn four(app: &mut VectorcraftApp, ui: &mut Ui, id: &str, values: [f64; 4], width: f32) -> Option<(usize, f64)> {
    let units = app.session.general_unit();
    let mut out = None;
    let names = [("x", "X", "X"), ("y", "Y", "Y"), ("width", "W", tl!("Width")), ("height", "H", tl!("Height"))];
    for (i, ((key, letter, name), v)) in names.into_iter().zip(values).enumerate() {
        if i == 2 && ui.layout().main_wrap() {
            ui.end_row(); // the "…" menu: X, Y over W, the link and H
        }
        if i == 3 {
            link(app, ui);
        }
        let set = lettered(ui, letter, name, |ui| {
            if i < 2 {
                widgets::num_field_named(ui, (id, key), Some(name), Some(v), units, width)
            } else {
                widgets::size_field_named(ui, (id, key), Some(name), Some(v), units, width)
            }
        });
        out = set.map(|v| (i, v)).or(out);
    }
    out
}

/// The selection's box: its centre and its own sides.
fn xywh(app: &mut VectorcraftApp, ui: &mut Ui, width: f32) {
    let Some(b) = app.selection_box() else { return };
    let (c, origin) = (b.center(), app.ruler_origin());
    let proportional = transform::proportional(app, ui);
    let copy = transform::alt_enter_copies(app, ui);
    let Some((i, v)) = four(app, ui, "cb", [c.x - origin.x, c.y - origin.y, b.rect.width(), b.rect.height()], width) else { return };
    let (key, v) = match i {
        0 => ("x", v + origin.x),
        1 => ("y", v + origin.y),
        2 => ("width", v),
        _ => ("height", v),
    };
    app.run("object.setBounds", json!({key: v, "reference": 4, "proportional": proportional, "copy": copy})).ok();
}

/// The Artboard tool's controls for the active artboard.
fn board(app: &mut VectorcraftApp, ui: &mut Ui, g: Group) {
    let n = app.session.active().map_or(0, |d| d.doc.artboards.len());
    let i = artboards::selected(app, n);
    let Some(ab) = app.session.active().and_then(|d| d.doc.artboards.get(i)).cloned() else {
        // A free canvas: the first one.
        if widgets::flat_button(ui, tl!("New Artboard"), 110.).clicked() && app.run("artboard.new", json!({})).is_ok() {
            artboards::select(app, 0);
        }
        return;
    };
    let r = ab.rect;
    match g {
        BoardSize => {
            panels::properties::artboard_size_row(app, ui, i, r.width(), r.height());
            if widgets::icon_button(ui, "dc-new-item", tl!("New Artboard"), false, field::HEIGHT).clicked()
                && app.run("artboard.new", json!({})).is_ok()
            {
                artboards::select(app, n);
            }
            if widgets::icon_button_enabled(ui, "trash-2", tl!("Delete Artboard"), false, !artboards::deletable(app, n).is_empty(), field::HEIGHT)
                .clicked()
            {
                artboards::delete_selected(app);
            }
        }
        BoardName => {
            // An empty field keeps the old name.
            let name = widgets::text_field_named(ui, ("cb-ab", "name"), Some(tl!("Name")), Some(&ab.name), 120., 1).filter(|n| !n.is_empty());
            field::tip(ui, tl!("Name"));
            if let Some(name) = name {
                app.run("artboard.setProps", json!({"index": i, "name": name})).ok();
            }
            if widgets::icon_button(ui, "dc-artboard-options", tl!("Artboard Options"), false, field::HEIGHT).clicked() {
                app.run("tool.options", json!({"tool": "artboard"})).ok();
            }
            if widgets::icon_button_enabled(ui, "dc-rearrange", tl!("Rearrange All Artboards"), false, n > 1, field::HEIGHT).clicked() {
                artboards::open_rearrange(app);
            }
        }
        BoardTransform => {
            let origin = app.ruler_origin();
            let refi = transform::reference_index(ui);
            transform::reference_locator(ui, refi);
            let proportional = transform::proportional(app, ui);
            let p = vectorcraft_geom::reference_point(r, refi);
            let values = [p.x - origin.x, p.y - origin.y, r.width(), r.height()];
            if let Some((k, v)) = four(app, ui, "cb-ab", values, XYWH_W[0]) {
                let mut set = [None; 4];
                if let Some(at) = set.get_mut(k) {
                    *at = Some(v + [origin.x, origin.y, 0., 0.].get(k).copied().unwrap_or_default());
                }
                transform::set_artboard(app, i, refi, set, proportional);
            }
        }
        _ => artboards::art_option_boxes(app, ui, false),
    }
}

/// "…", Snap to Grid and Snapping, at the right end whatever the bar holds.
fn pinned(app: &mut VectorcraftApp, ui: &mut Ui, r: Rect, hidden: &[Group]) {
    let left = r.right() - PAD - PINNED;
    ui.painter().add(hairline(ui, r, left - APART - 1.));
    let area = band(r, left, left + PINNED);
    let build = UiBuilder::new().scope_id(Id::unique("lite-cb-pinned")).max_rect(area).layout(Layout::left_to_right(Align::Center));
    styled(ui, build, |ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        let dots = button(ui, tl!("More"), false, |ui, r, c| icons::paint(ui, "ellipsis", r, c));
        // It holds fields and dropdowns, so it keeps its own open state.
        widgets::popover(&dots, dots.clicked(), |ui| more(app, ui, hidden));
        let grid = app.ui.view.snap_to_grid;
        if button(ui, tl!("Snap to Grid"), grid, |ui, r, c| icons::paint(ui, "lite-grid-lines", r, c)).clicked() {
            menus::invoke(app, "view.snapToGrid", json!({}));
        }
        let snapping = button(ui, tl!("Snapping"), false, magnet);
        egui::Popup::menu(&snapping).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            crate::varos::theme::lite_appearance::menu(ui);
            chrome::snapping_options(app, ui);
        });
    });
}

/// Original U-shaped magnet, drawn in the theme's tint.
fn magnet(ui: &Ui, r: Rect, color: Color32) {
    let at = |x: f32, y: f32| r.center() + vec2(x, y);
    let mut points: Vec<Pos2> = vec![at(-4.5, -5.5)];
    points.extend((0..=12).map(|i| {
        let a = std::f32::consts::PI * (1. - i as f32 / 12.);
        at(4.5 * a.cos(), 1. + 4.5 * a.sin())
    }));
    points.push(at(4.5, -5.5));
    ui.painter().add(Shape::line(points, Stroke::new(2.4, color)));
    for x in [-4.5, 4.5] {
        ui.painter().line_segment([at(x - 1.6, -2.4), at(x + 1.6, -2.4)], Stroke::new(1.2, super::BG));
    }
}

/// The "…" menu: the groups the row has no room for, then what it never shows.
fn more(app: &mut VectorcraftApp, ui: &mut Ui, hidden: &[Group]) {
    ui.set_width(MORE_W);
    widgets::menu_scroll(ui, |ui| {
        ui.set_width(MORE_W);
        for g in hidden {
            ui.add_space(4.);
            ui.label(RichText::new(g.title()).size(compact::CAPTION).color(Tokens::get(ui.ctx()).text_dim));
            let build = UiBuilder::new().scope_id(Id::unique(("lite-cb-more", g)));
            // X, Y, W and H at their widest.
            styled(ui, build, |ui| ui.horizontal_wrapped(|ui| draw(app, ui, *g, 4. * (XYWH_W[1] - XYWH_W[0]))));
        }
        if !hidden.is_empty() {
            ui.separator();
        }
        let selected = app.session.active().map(|st| st.selection.objects.clone()).unwrap_or_default();
        if !selected.is_empty() {
            style(app, ui);
        }
        let board = app.session.tool_id() == "artboard";
        if !selected.is_empty() && !board {
            let colored = app.session.active().is_some_and(|st| crate::canvas::has_colors(&st.doc, &selected));
            if widgets::menu_item(ui, tl!("Recolor Artwork"), colored, false) {
                menus::invoke(app, "ui.recolorDialog", json!({}));
                ui.close();
            }
            if widgets::menu_item(ui, tl!("Horizontal & Vertical Align Center"), true, false) {
                panels::align::align_center(app);
                ui.close();
            }
            let mask = crate::varos::clipping::action(app);
            if widgets::menu_item(ui, mask.label, mask.enabled, false) {
                if let Err(e) = app.run(mask.command, json!({})) {
                    app.status(e);
                }
                ui.close();
            }
            ui.separator();
        }
        if app.session.active().is_some() {
            ui.label(RichText::new(tl!("Panels")).size(compact::CAPTION).color(Tokens::get(ui.ctx()).text_dim));
            let kind = character::text_style(app).is_some().then_some((tl!("Character"), "character"));
            for (label, panel) in [
                (tl!("Stroke"), "stroke"),
                (tl!("Transparency"), "transparency"),
                (tl!("Graphic Styles"), "graphicStyles"),
                (tl!("Transform"), "transform"),
                (tl!("Swatches"), "swatches"),
            ]
            .into_iter()
            .chain(kind)
            {
                if widgets::menu_item(ui, label, true, false) {
                    app.ui.open_panel = Some(panel.into());
                    ui.close();
                }
            }
            ui.separator();
            if widgets::menu_item(ui, tl!("Document Setup"), true, false) {
                app.run("file.documentSetup", json!({})).ok();
                ui.close();
            }
        }
        if widgets::menu_item(ui, tl!("Preferences"), true, false) {
            app.run("edit.preferences", json!({})).ok();
            ui.close();
        }
    });
}

/// The selection's graphic style; its menu applies another.
fn style(app: &mut VectorcraftApp, ui: &mut Ui) {
    let row = ui.horizontal(|ui| {
        ui.add_space(6.);
        let chip = widgets::chip_button_named(ui, 20., true, tl!("Graphic Style"), |ui, r| graphic_styles::paint_linked(app, ui, r));
        ui.label(RichText::new(tl!("Graphic Style")).size(compact::LABEL));
        chip
    });
    egui::Popup::menu(&row.inner).show(|ui| graphic_styles::picker(app, ui));
}
