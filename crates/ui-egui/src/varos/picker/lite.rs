//! Varos Lite's two-column colour popover. The docked Color panel keeps its own layout.

use super::*;
use crate::varos::theme_components::compact;
use egui::{Align2, FontId, StrokeKind, Vec2, WidgetInfo};

pub(super) const W: f32 = 484.;
pub(super) const H: f32 = 268.;
pub(super) const HEADER_H: f32 = 42.;
const INSET: f32 = 10.;
const FIELD: f32 = 208.;
const RIGHT: f32 = INSET + FIELD + 14.;
const RIGHT_W: f32 = W - RIGHT - INSET;
const BODY_Y: f32 = HEADER_H + INSET;
const CONTROL: f32 = 26.;
const GAP: f32 = 6.;
const SWAP: f32 = 24.;
pub(super) const RADIUS: u8 = 3;
pub(super) const BOX_RADIUS: u8 = 8;
const TYPE_X: f32 = 152.;

fn rect(o: Pos2, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(o + vec2(x, y), vec2(w, h))
}

pub(super) fn tab_rect(o: Pos2, i: usize) -> Rect {
    rect(o, INSET + i as f32 * 26., 8., 24., 26.)
}

pub(super) fn type_rect(o: Pos2, i: usize) -> Rect {
    rect(o, TYPE_X + i as f32 * 28., 8., 26., 26.)
}

pub(super) fn target_rect(o: Pos2, fill: bool) -> Rect {
    let width = (RIGHT_W - SWAP - GAP * 2.) / 2.;
    rect(o, if fill { RIGHT } else { RIGHT + width + SWAP + GAP * 2. }, BODY_Y, width, 28.)
}

pub(super) fn swap_rect(o: Pos2) -> Rect {
    rect(o, RIGHT + (RIGHT_W - SWAP) / 2., BODY_Y, SWAP, 28.)
}

pub(super) fn paint_icon(ui: &Ui, r: Rect, name: &str, on: bool, hover: bool) {
    let t = Tokens::get(ui.ctx());
    if on || hover {
        ui.painter().rect_filled(r, RADIUS, if hover { t.hover } else { t.input });
    }
    let ink = if !ui.is_enabled() {
        t.text_disabled
    } else if on || hover {
        t.text
    } else {
        t.text_dim
    };
    icons::paint(ui, name, Rect::from_center_size(r.center(), Vec2::splat(GLYPH)), ink);
}

fn icon(ui: &mut Ui, r: Rect, name: &str, tip: &str, on: bool) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(("lite-picker-icon", name)), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, tip));
    paint_icon(ui, r, name, on, resp.hovered());
    resp.on_hover_text(tip).clicked()
}

fn button_face(ui: &Ui, r: Rect, active: bool, hover: bool) {
    let t = Tokens::get(ui.ctx());
    let edge = if active { crate::varos::theme::ACCENT } else { t.border };
    let fill = if hover { t.hover } else { t.input };
    ui.painter().rect(r, RADIUS, fill, Stroke::new(1., edge), StrokeKind::Inside);
}

fn preview(ui: &Ui, r: Rect, paint: &Paint, stroke: bool) {
    let t = Tokens::get(ui.ctx());
    if matches!(paint, Paint::None) {
        ui.painter().rect_filled(r, RADIUS, crate::varos::theme::ACCENT_ON);
        ui.painter().line_segment([r.left_bottom() + vec2(1., -1.), r.right_top() + vec2(-1., 1.)], Stroke::new(1.6, t.error));
    } else {
        if let Paint::Solid { color, .. } = paint {
            ui.painter().rect_filled(r, RADIUS, crate::panels::c32(color));
        } else {
            crate::widgets::paint_chip(ui, r, paint);
        }
        if stroke {
            ui.painter().rect_filled(r.shrink(3.5), RADIUS, t.input);
        }
    }
    ui.painter().rect_stroke(r, RADIUS, Stroke::new(1., t.border), StrokeKind::Inside);
}

fn header(ui: &mut Ui, o: Pos2, v: &View, prefs: &mut Prefs, eyedropper: bool, solid: Color, acts: &mut Vec<Action>) -> bool {
    let t = Tokens::get(ui.ctx());
    let selected = prefs.tab;
    for (i, (tab, glyph, tip)) in [
        (Tab::Wheel, "palette", tl!("Wheel")),
        (Tab::Square, "square", tl!("Square")),
        (Tab::Sliders, icons::SLIDERS, tl!("Sliders")),
        (Tab::Harmony, "dc-color-guide", tl!("Harmony")),
        (Tab::Gradient, "dc-gradient", tl!("Gradient")),
    ]
    .into_iter()
    .enumerate()
    {
        if tab == Tab::Gradient && v.artboard.is_some() {
            continue;
        }
        if icon(ui, tab_rect(o, i), glyph, tip, selected == tab) && selected != tab {
            if tab == Tab::Gradient {
                acts.push(Action::Gradient);
            } else if selected == Tab::Gradient {
                acts.push(Action::RestoreSolid(solid));
            }
            prefs.tab = tab;
        }
    }
    ui.painter().vline(o.x + TYPE_X - 8., (o.y + 11.)..=(o.y + 31.), Stroke::new(1., t.divider));
    let paint = v.paint();
    let kind = if v.mixed {
        None
    } else {
        match paint {
            Paint::None => Some(0),
            Paint::Solid { .. } => Some(1),
            Paint::Gradient(_) | Paint::Pattern { .. } => None,
        }
    };
    let segment = type_rect(o, 0).union(type_rect(o, 1)).expand(2.);
    ui.painter().rect_filled(segment, RADIUS, t.panel_darker);
    ui.interact(segment, ui.scope_id().with("lite-picker-paint-type"), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(egui::Role::Group, ui.is_enabled(), tl!("Paint")));
    for (i, (name, action)) in [(tl!("None"), Action::NoneTarget), (tl!("Solid"), Action::RestoreSolid(solid))].into_iter().enumerate() {
        let r = type_rect(o, i);
        let resp = ui.interact(r, ui.scope_id().with(("lite-picker-type", i)), Sense::click());
        let on = kind == Some(i);
        resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, name));
        if on || resp.hovered() {
            ui.painter().rect_filled(r, RADIUS, if resp.hovered() { t.hover } else { t.input });
        }
        let chip = if i == 0 { Paint::None } else { Paint::solid(solid) };
        preview(ui, Rect::from_center_size(r.center(), Vec2::splat(14.)), &chip, false);
        if resp.on_hover_text(name).clicked() && !on {
            acts.push(action);
        }
    }
    if v.artboard.is_none() && icon(ui, rect(o, W - 64., 8., 24., 26.), "pipette", tl!("Eyedropper Tool"), eyedropper) {
        acts.push(Action::Eyedropper);
    }
    ui.painter().hline(o.x..=o.x + W, o.y + HEADER_H, Stroke::new(1., t.divider));
    icon(ui, rect(o, W - 34., 8., 24., 26.), "x", "Close Color", false)
}

fn targets(ui: &mut Ui, o: Pos2, v: &View, acts: &mut Vec<Action>) {
    let t = Tokens::get(ui.ctx());
    for (fill, name, paint, mixed) in [(true, tl!("Fill"), &v.paints.0, v.mixed_pair.0), (false, tl!("Stroke"), &v.paints.1, v.mixed_pair.1)] {
        let r = target_rect(o, fill);
        let resp = ui.interact(r, ui.scope_id().with(("lite-picker-target", fill)), Sense::click());
        let active = fill == v.fill_active;
        resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), active, name));
        button_face(ui, r, active, resp.hovered());
        let chip = Rect::from_center_size(r.left_center() + vec2(16., 0.), Vec2::splat(16.));
        if mixed {
            ui.painter().rect_filled(chip, RADIUS, t.panel_darker);
            ui.painter().text(chip.center(), Align2::CENTER_CENTER, "?", FontId::proportional(compact::LABEL), t.text_dim);
            let _ = resp.clone().on_hover_text(tl!("Mixed"));
        } else {
            preview(ui, chip, paint, !fill);
        }
        ui.painter().text(r.left_center() + vec2(30., 0.), Align2::LEFT_CENTER, name, FontId::proportional(compact::BODY), t.text);
        if resp.clicked() && !active {
            acts.push(Action::Focus(fill));
        }
    }
    let r = swap_rect(o);
    let resp = ui.interact(r, ui.scope_id().with("lite-picker-swap"), Sense::click());
    let tip = tl!("Swap Fill and Stroke");
    resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
    if resp.hovered() {
        ui.painter().rect_filled(r, RADIUS, t.hover);
    }
    let c = r.center();
    let ink = Stroke::new(1.25, if resp.hovered() { t.text } else { t.icon });
    for direction in [-1., 1.] {
        let tip = c + vec2(6. * direction, -3. * direction);
        let base = c + vec2(-6. * direction, -3. * direction);
        let shoulder = tip - vec2(2.75 * direction, 0.);
        ui.painter().line_segment([base, tip], ink);
        ui.painter().line_segment([tip, shoulder + vec2(0., 2.75)], ink);
        ui.painter().line_segment([tip, shoulder - vec2(0., 2.75)], ink);
    }
    if resp.on_hover_text(tip).clicked() {
        acts.push(Action::Swap);
    }
}

fn color_field(ui: &mut Ui, area: Rect, st: &mut State, prefs: &mut Prefs, acts: &mut Vec<Action>) {
    match prefs.tab {
        Tab::Wheel | Tab::Gradient => wheel::field(ui, area.center(), FIELD / 2., 85., st, None),
        Tab::Square => {
            let sv = area.with_max_y(area.bottom() - 29.);
            let hue = rect(area.min, 0., FIELD - 13., FIELD, 10.);
            square::field(ui, sv, hue, st);
        }
        Tab::Sliders => sliders::compact(ui, area, st, prefs, acts),
        Tab::Harmony => {
            harmony::compact_rules(ui, area.min, prefs);
            wheel::field(ui, area.center() + vec2(0., 2.), 73., 56., st, Some(prefs.harmony));
            let base = [st.hsva[0], st.hsva[1], st.hsva[2]];
            for (i, [h, s, v]) in harmony::swatches(prefs.harmony, base).into_iter().enumerate() {
                swatch(
                    ui,
                    rect(area.min, 7. + i as f32 * 26., FIELD - 22., 20., 20.),
                    {
                        let [r, g, b] = hsv_to_rgb(h, s, v);
                        Color::rgb(r, g, b)
                    },
                    acts,
                );
            }
            let r = rect(area.min, FIELD - 27., FIELD - 23., 24., 22.);
            let resp = ui.interact(r, ui.scope_id().with("lite-harmony-more"), Sense::click());
            let tip = tl!("Color Guide");
            resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), tip));
            paint_icon(ui, r, "ellipsis", false, resp.hovered());
            egui::Popup::menu(&resp.on_hover_text(tip)).width(130.).show(|ui| {
                ui.set_width(114.);
                ui.spacing_mut().item_spacing.x = GAP;
                for colors in harmony::variations(prefs.harmony, base).chunks(5) {
                    ui.horizontal(|ui| {
                        for &[h, s, v] in colors {
                            let (r, _) = ui.allocate_exact_size(Vec2::splat(18.), Sense::hover());
                            let [r_, g, b] = hsv_to_rgb(h, s, v);
                            swatch(ui, r, Color::rgb(r_, g, b), acts);
                        }
                    });
                }
            });
        }
    }
}

fn numeric(ui: &mut Ui, r: Rect, label: &str, prefix: &str, suffix: &str, hi: f64, value: f32) -> Option<(f32, bool)> {
    let mut number = f64::from(value).round();
    let response = ui.put(
        r,
        egui::DragValue::new(&mut number).range(0.0..=hi).prefix(prefix).suffix(suffix).speed(0.33).fixed_decimals(0).update_while_editing(false),
    );
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Slider, ui.is_enabled(), label));
    (ui.is_enabled() && response.changed()).then_some((number as f32, response.dragged() || response.drag_stopped()))
}

fn values(ui: &mut Ui, o: Pos2, st: &mut State, v: &View, prefs: &Prefs, acts: &mut Vec<Action>) {
    let mode = if prefs.tab == Tab::Sliders && prefs.mode == Mode::Rgb { Mode::Rgb } else { Mode::Hsb };
    let numbers = sliders::values_for(st, mode);
    let w = (RIGHT_W - GAP * 2.) / 3.;
    for (i, &(name, _, hi)) in sliders::channels(mode).iter().enumerate() {
        let r = rect(o, RIGHT + (w + GAP) * i as f32, 88., w, CONTROL);
        let label = match (mode, i) {
            (Mode::Hsb, 0) => tl!("Hue"),
            (Mode::Hsb, 1) => tl!("Saturation"),
            (Mode::Hsb, _) => tl!("Brightness"),
            (_, 0) => tl!("Red"),
            (_, 1) => tl!("Green"),
            (_, _) => tl!("Blue"),
        };
        if let Some((n, dragging)) =
            numeric(ui, r, label, &format!("{name}  "), if mode == Mode::Hsb && i == 0 { "°" } else { "" }, f64::from(hi), numbers[i])
        {
            if dragging {
                st.start(Gesture::Channel(i));
            }
            sliders::adopt_channel(st, mode, i, n);
            if !dragging {
                acts.push(Action::Commit);
            }
        }
    }
    let has_opacity = v.artboard.is_none();
    let opacity_w = 58.;
    let hex = rect(o, RIGHT, 122., if has_opacity { RIGHT_W - opacity_w - GAP } else { RIGHT_W }, CONTROL);
    fields::compact_hex(ui, hex, st, v, acts);
    if has_opacity {
        let alpha = rect(o, RIGHT + RIGHT_W - opacity_w, 122., opacity_w, CONTROL);
        ui.add_enabled_ui(v.alpha.is_some(), |ui| {
            if let Some((n, dragging)) = numeric(ui, alpha, tl!("Opacity"), "", "%", 100., st.hsva[3] * 100.) {
                if dragging {
                    st.start(Gesture::Alpha);
                }
                st.hsva[3] = n / 100.;
                if dragging {
                    st.alpha_change = true;
                } else {
                    acts.push(Action::AlphaSet(st.hsva[3]));
                }
            }
        });
        let track = rect(o, RIGHT - sliders::KNOB_R, 150., RIGHT_W + sliders::KNOB_R * 2., 26.);
        ui.scope_builder(egui::UiBuilder::new().max_rect(track), |ui| fields::alpha_slider(ui, st, v, track.width()));
    }
}

fn swatch(ui: &mut Ui, r: Rect, color: Color, acts: &mut Vec<Action>) {
    let name = color.to_hex().to_uppercase();
    let resp = ui.interact(r, ui.scope_id().with(("lite-picker-swatch", r.min.x.to_bits(), r.min.y.to_bits())), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &name));
    preview(ui, r, &Paint::solid(color), false);
    if resp.hovered() {
        ui.painter().rect_stroke(r, RADIUS, Stroke::new(1., Tokens::get(ui.ctx()).text), StrokeKind::Inside);
    }
    if resp.on_hover_text(name).clicked() {
        acts.push(Action::Set(color));
    }
}

fn swatches(app: &VectorcraftApp, ui: &mut Ui, o: Pos2, prefs: &mut Prefs, acts: &mut Vec<Action>, stop: bool) {
    let y = if stop { 209. } else { 180. };
    let t = Tokens::get(ui.ctx());
    let page_id = ui.scope_id().with(("lite-picker-swatch-page", stop));
    let mut page = ui.data(|d| d.get_temp::<usize>(page_id)).unwrap_or(0);
    for (i, (tab, name)) in [(DrawerTab::Recent, tl!("Recent")), (DrawerTab::Document, tl!("Document"))].into_iter().enumerate() {
        let r = rect(o, RIGHT + i as f32 * 65., y, 62., 21.);
        let on = prefs.drawer_tab == tab;
        let resp = ui.interact(r, ui.scope_id().with(("lite-picker-swatches", i)), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), on, name));
        ui.painter().text(
            r.left_center(),
            Align2::LEFT_CENTER,
            name,
            FontId::proportional(compact::BODY),
            if on || resp.hovered() { t.text } else { t.text_dim },
        );
        if on {
            let text_width = ui.painter().layout_no_wrap(name.into(), FontId::proportional(compact::BODY), t.text).size().x;
            ui.painter().hline(r.left()..=r.left() + text_width, r.bottom() - 1., Stroke::new(1., t.text_dim));
        }
        if resp.clicked() && !on {
            prefs.drawer_tab = tab;
            page = 0;
        }
    }
    let colors = match prefs.drawer_tab {
        DrawerTab::Recent => drawer::recent(app),
        DrawerTab::Document => drawer::document(app),
    };
    const COLS: usize = 11;
    let page_size = if stop { COLS } else { COLS * 2 };
    let last = colors.len().saturating_sub(1) / page_size;
    page = page.min(last);
    if last > 0 {
        if page > 0 && icon(ui, rect(o, W - 59., y, 21., 21.), "chevron-left", tl!("Previous"), false) {
            page -= 1;
        }
        if page < last && icon(ui, rect(o, W - 34., y, 21., 21.), "chevron-right", tl!("Next"), false) {
            page += 1;
        }
    }
    ui.data_mut(|d| d.insert_temp(page_id, page));
    for (i, c) in colors.iter().skip(page * page_size).take(page_size).enumerate() {
        let r = rect(o, RIGHT + (i % COLS) as f32 * 22., y + 27. + (i / COLS) as f32 * 22., 16., 16.);
        swatch(ui, r, *c, acts);
    }
}

/// Match the engine's proxy: the active row of this kind, otherwise the topmost
/// row of this kind. Switching to Stroke from an indexed Fill must find the
/// same remembered stroke as opening that stroke directly from Properties.
fn paint_key(app: &VectorcraftApp, v: &View) -> egui::Id {
    if let Some(board) = v.artboard {
        return state_id().with(("board-solid", board.document, board.id));
    }
    let target = app.session.active().map(|doc| {
        let id = doc.selection.subjects().first().copied();
        let item = id.and_then(|id| doc.doc.node(id)).and_then(|n| {
            let ap = &n.appearance;
            ap.item_of_kind(app.session.appearance_item(), v.fill_active).or_else(|| ap.items.iter().rposition(|it| it.is_fill() == v.fill_active))
        });
        (doc.uid, id, item)
    });
    state_id().with(("paint", target, v.fill_active))
}

fn last_solid(app: &VectorcraftApp, ctx: &egui::Context, v: &View, st: &State) -> Color {
    let key = paint_key(app, v);
    if !v.mixed {
        match v.paint() {
            Paint::Solid { color, .. } => {
                ctx.data_mut(|d| d.insert_temp(key, *color));
                return *color;
            }
            Paint::Gradient(g) => {
                ctx.data_mut(|d| d.insert_temp(key, g.clone()));
            }
            _ => {}
        }
    }
    // The selected stop is not the last solid paint.
    let fallback = if v.artboard.is_some() { st.shown().unwrap_or(Color::WHITE) } else { app.session.last_solid };
    ctx.data(|d| d.get_temp::<Color>(key)).unwrap_or(fallback)
}

fn restore_gradient(app: &mut VectorcraftApp, ctx: &egui::Context, v: &View) {
    let key = paint_key(app, v);
    let remembered = ctx.data(|d| d.get_temp::<Box<vectorcraft_color::GradientPaint>>(key));
    let result = if let Some(g) = remembered {
        let mut gradient = vectorcraft_tools::params::gradient_params(&g);
        if !v.fill_active && g.gradient.dither {
            // Dithering is a fill-only edit, even when the stroke came from a swatch.
            gradient["dither"] = json!(false);
        }
        app.run(crate::panels::proxy_cmd(app, false), json!({"gradient": gradient, "keepModel": true}))
    } else {
        app.run("paint.editGradient", json!({"stroke": !v.fill_active, "kind": "linear"}))
    };
    if let Err(e) = result {
        app.status(e);
    } else if let Err(e) = app.run("gradient.selectStop", json!({"index": 0})) {
        app.status(e);
    }
}

fn stop_swatches(app: &mut VectorcraftApp, ui: &mut Ui, origin: Pos2, prefs: &mut Prefs, v: &View) {
    let selected = match v.target {
        Target::Point { .. } if app.session.selected_freeform_point().is_none() => return,
        Target::Point { .. } => true,
        _ => app.session.selected_stop().is_some(),
    };
    let mut choices = Vec::new();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect(origin, RIGHT, 209., RIGHT_W, 47.)), |ui| {
        if !selected {
            ui.disable();
            ui.set_opacity(0.36);
        }
        swatches(app, ui, origin, prefs, &mut choices, true);
    });
    for choice in choices {
        if let Action::Set(color) = choice {
            // A stale selection must never fall back to replacing the whole gradient.
            crate::panels::gradient::recolor_selected(app, color, &Value::Null);
        }
    }
}

pub(super) fn initial_tab(app: &VectorcraftApp) -> Tab {
    if matches!(crate::panels::active_paint(app), Paint::Gradient(_)) { Tab::Gradient } else { Tab::Wheel }
}

/// Draw a fixed-height popup; its body never owns a scroll area.
pub(super) fn show(app: &mut VectorcraftApp, ui: &mut Ui, sid: egui::Id, mut st: State, v: View) -> bool {
    let ctx = ui.ctx().clone();
    let mut prefs = app.ui.varos_picker.clone();
    // Undo, an outside edit or swapping the two proxies can change the paint
    // while this palette stays open. Header and body always agree.
    let gradient = !v.mixed && matches!(v.paint(), Paint::Gradient(_));
    if gradient {
        prefs.tab = Tab::Gradient;
    } else if prefs.tab == Tab::Gradient {
        prefs.tab = Tab::Wheel;
    }
    let mut controls = Vec::new();
    let mut acts = Vec::new();
    let solid = last_solid(app, &ctx, &v, &st);
    let widgets = &mut ui.visuals_mut().widgets;
    for visual in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active, &mut widgets.open] {
        visual.corner_radius = RADIUS.into();
    }
    let (outer, _) = ui.allocate_exact_size(vec2(W, H), Sense::hover());
    let origin = outer.min;
    let displayed = prefs.tab;
    let close = header(ui, origin, &v, &mut prefs, app.session.tool_id() == "eyedropper", solid, &mut controls);
    let requested = std::mem::replace(&mut prefs.tab, displayed);
    if v.artboard.is_none() {
        targets(ui, origin, &v, &mut controls);
    }
    let left = rect(origin, INSET, BODY_Y, FIELD, FIELD);
    if gradient {
        let _picker = PickerCmd::enter();
        let right = rect(origin, RIGHT, 88., RIGHT_W, 119.);
        crate::panels::gradient::show_picker_columns(app, ui, left, right);
        stop_swatches(app, ui, origin, &mut prefs, &v);
    } else {
        let enabled = v.mixed || !matches!(v.paint(), Paint::None);
        ui.scope_builder(egui::UiBuilder::new().max_rect(outer), |ui| {
            if !enabled {
                ui.disable();
                ui.set_opacity(0.36);
            }
            color_field(ui, left, &mut st, &mut prefs, &mut acts);
            values(ui, origin, &mut st, &v, &prefs, &mut acts);
        });
        swatches(app, ui, origin, &mut prefs, &mut acts, false);
    }
    prefs.tab = requested;
    if prefs != app.ui.varos_picker {
        app.ui.varos_picker = prefs;
    }
    // A value committed as the user clicks a target or paint type belongs to the previous target.
    let switching = controls.iter().any(|a| matches!(a, Action::Gradient) || gradient && matches!(a, Action::RestoreSolid(_) | Action::NoneTarget));
    let retarget = controls.iter().any(|a| matches!(a, Action::Focus(_) | Action::Swap));
    if switching {
        settle(app, &ctx, &mut st, &v, acts);
        finish(app, &mut st);
        // Seal only our own preceding edits. The conversion itself is one command
        // and the next frame starts a fresh undo group for subsequent drags.
        end_picker_group(app, false);
        if controls.contains(&Action::Gradient) {
            let _picker = PickerCmd::enter();
            restore_gradient(app, &ctx, &v);
        } else {
            settle(app, &ctx, &mut st, &v, controls);
        }
    } else {
        acts.extend(controls);
        settle(app, &ctx, &mut st, &v, acts);
    }
    if retarget || switching && app.ui.varos_picker.tab == Tab::Gradient {
        app.ui.varos_picker.tab = initial_tab(app);
    }
    let picker_rect = ctx.layer_transform_to_global(ui.layer_id()).unwrap_or_default() * outer;
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        d.insert_temp(rect_id(), (picker_rect, frame));
        d.insert_temp(sid.with("drawn"), frame);
        d.insert_temp(sid, st);
    });
    close
}
