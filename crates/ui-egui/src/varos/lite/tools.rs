//! Lite's canvas tool strip and zoom pill. Each strip button is a family of related tools from the
//! tool catalogue; a corner mark or a press-and-hold opens its flyout, a secondary click the
//! flyout with the strip's own rows under its tools ([`toolbar`]).
use super::*;

/// The strip's buttons: a family of tool ids (the first is the default), or `place` (File › Place).
pub(super) const SLOTS: &[&[&str]] = &[
    &["selection", "directSelection", "groupSelection", "lasso", "magicWand"],
    &["artboard", "slice"],
    &["rectangle", "roundedRectangle", "ellipse", "polygon", "star", "lineSegment", "arc", "spiral"],
    &["pen", "curvature", "addAnchor", "deleteAnchor", "anchorPoint"],
    &["pencil", "paintbrush", "blobBrush", "shaper", "smooth", "eraser", "scissors", "knife"],
    &["type", "areaType", "typeOnPath", "verticalType", "touchType"],
    &["eyedropper", "gradient", "shapeBuilder", "rotate", "reflect", "scale", "freeTransform", "width", "measure"],
    &["place"],
    &["hand", "zoom", "rotateView"],
];
/// A divider before these slots (Artboard, Hand).
const DIVIDED: [usize; 2] = [1, 8];
const HOLD: f64 = 0.35;
pub(super) const ROW: f32 = 28.;
const FLYOUT_W: f32 = 230.;

/// Home › Tools: every tool of the catalogue by kind, also those no strip button holds.
const MENU: &[(&str, &[&str])] = &[
    ("Select", &["selection", "directSelection", "groupSelection", "magicWand", "lasso"]),
    ("Pen", &["pen", "addAnchor", "deleteAnchor", "anchorPoint", "curvature"]),
    (
        "Shapes",
        &["rectangle", "roundedRectangle", "ellipse", "polygon", "star", "flare", "lineSegment", "arc", "spiral", "rectangularGrid", "polarGrid"],
    ),
    ("Draw", &["paintbrush", "blobBrush", "pencil", "shaper", "smooth", "pathEraser", "join"]),
    ("Cut", &["eraser", "scissors", "knife", "mirrorCut", "lineCut", "rectCut"]),
    ("Type", &["type", "areaType", "typeOnPath", "verticalType", "verticalAreaType", "verticalTypeOnPath", "touchType"]),
    ("Transform", &["rotate", "reflect", "scale", "shear", "reshape", "freeTransform", "puppetWarp"]),
    ("Distort", &["width", "warp", "twirl", "pucker", "bloat", "scallop", "crystallize", "wrinkle"]),
    ("Color and blend", &["gradient", "mesh", "eyedropper", "shapeBuilder", "livePaintBucket", "livePaintSelection", "blend", "objectsOnPath"]),
    (
        "Symbols",
        &["symbolSprayer", "symbolShifter", "symbolScruncher", "symbolSizer", "symbolSpinner", "symbolStainer", "symbolScreener", "symbolStyler"],
    ),
    (
        "Graphs",
        &["columnGraph", "stackedColumnGraph", "barGraph", "stackedBarGraph", "lineGraph", "areaGraph", "scatterGraph", "pieGraph", "radarGraph"],
    ),
    ("Artboards and slices", &["artboard", "slice", "sliceSelection", "printTiling"]),
    ("Measure and perspective", &["measure", "dimension", "perspectiveGrid", "perspectiveSelection"]),
    ("Navigate", &["hand", "zoom", "rotateView"]),
];

/// The kinds only this menu names; the others are menu labels already.
fn section_label(section: &'static str) -> &'static str {
    match section {
        "Pen" => tl!("Pen"),
        "Color and blend" => tl!("Color and blend"),
        "Graphs" => tl!("Graphs"),
        "Artboards and slices" => tl!("Artboards and slices"),
        "Measure and perspective" => tl!("Measure and perspective"),
        _ => crate::i18n::t(section),
    }
}

/// The Tools submenu of the Home menu.
pub(super) fn menu(app: &mut VectorcraftApp, ui: &mut Ui) {
    crate::varos::theme::lite_appearance::menu(ui);
    ui.set_min_width(180.);
    let active = app.session.tool_id().to_string();
    for (section, ids) in MENU {
        ui.menu_button(section_label(section), |ui| {
            crate::widgets::menu_scroll(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.;
                for id in *ids {
                    if row(ui, id, *id == active).clicked() {
                        home::leave_for(app, id);
                        app.select_tool(id);
                        ui.close();
                    }
                }
            });
        });
    }
}

/// One tool in a list: its icon, name and shortcut.
fn row(ui: &mut Ui, id: &str, on: bool) -> egui::Response {
    let (r, res) = ui.allocate_exact_size(vec2(FLYOUT_W - 12., ROW), Sense::click());
    if res.hovered() || on {
        ui.painter().rect_filled(r, compact::CONTROL, Color32::from_gray(if on { 52 } else { 44 }));
    }
    icon(ui, Rect::from_center_size(r.left_center() + vec2(16., 0.), vec2(18., 18.)), tool_icon(id), FG, 16.);
    let name = tool_name(id);
    ui.painter().text(r.left_center() + vec2(34., 0.), Align2::LEFT_CENTER, &name, egui::FontId::proportional(compact::BODY), FG);
    let key = vectorcraft_tools::tool_info(id).and_then(|t| t.shortcut).map(crate::menus::pretty_shortcut).unwrap_or_default();
    ui.painter().text(r.right_center() - vec2(9., 0.), Align2::RIGHT_CENTER, key, egui::FontId::proportional(compact::LABEL), DIM);
    res.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &name));
    res
}

/// The open flyout or right-click menu: a slot's tools, the strip's own rows (`bar`), or both.
#[derive(Clone, Copy)]
struct Flyout {
    slot: Option<usize>,
    anchor: Rect,
    bar: bool,
}
fn flyout_id() -> Id {
    Id::unique("lite-tool-flyout")
}
pub(super) fn flyout_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Flyout>(flyout_id())).is_some()
}
pub(super) fn close_flyout(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Flyout>(flyout_id()));
}
/// Set while the press that opened the flyout by holding is still down.
fn held_id() -> Id {
    Id::unique("lite-tool-held")
}
fn remembered(slot: usize) -> Id {
    Id::unique(("lite-tool-slot", slot))
}

/// The tool a slot shows: the active tool when it is in the family, else the one last chosen there.
fn shown(ctx: &egui::Context, slot: usize, family: &[&'static str], active: &str) -> &'static str {
    if let Some(id) = family.iter().find(|id| **id == active) {
        return id;
    }
    let last = ctx.data(|d| d.get_temp::<usize>(remembered(slot))).unwrap_or(0);
    family.get(last).or(family.first()).copied().unwrap_or("selection")
}

fn tool_name(id: &str) -> String {
    let label = vectorcraft_tools::tool_info(id).map_or(id, |t| t.label);
    crate::i18n::t(label).to_string()
}
fn tip(id: &str) -> String {
    if id == "place" {
        return tl!("Place image").to_string();
    }
    let key = vectorcraft_tools::tool_info(id).and_then(|t| t.shortcut).map(crate::menus::pretty_shortcut);
    match key {
        Some(k) => format!("{} · {k}", tool_name(id)),
        None => tool_name(id),
    }
}
fn tool_icon(id: &str) -> &'static str {
    vectorcraft_tools::tool_info(id).map_or("image", |t| crate::varos::icons::tool(t.id, t.icon))
}

pub(super) fn strip(app: &mut VectorcraftApp, ctx: &egui::Context, area: Rect, layout: &mut Layout, zoom: bool) {
    let edit = !zoom && toolbar::editing(ctx);
    let bar = if zoom {
        // While the strip is held, where they are once it is let go.
        let held = toolbar::held(ctx).then(|| toolbar::lifted(layout));
        let (rect, vert, step) = strip_rect(area, held.as_ref().unwrap_or(layout), true);
        toolbar::Bar { rect, vert, step, head: 0., tail: 0. }
    } else {
        toolbar::bar(ctx, area, layout)
    };
    let (r, vert, step) = (bar.rect, bar.vert, bar.step);
    let size = r.size();
    let cross = if vert { size.x } else { size.y };
    let id = if zoom { "Zoom controls" } else { "Canvas tools" };
    let mut open = None;
    egui::Area::new(Id::unique(("lite-strip", id))).order(egui::Order::Middle).movable(false).fixed_pos(r.min).default_size(size).show(ctx, |ui| {
        ui.set_min_size(size);
        let r = Rect::from_min_size(ui.min_rect().min, size);
        let slot = |x: f32, w: f32| {
            if vert { Rect::from_min_size(r.min + vec2(0., x), vec2(cross, w)) } else { Rect::from_min_size(r.min + vec2(x, 0.), vec2(w, cross)) }
        };
        ui.painter().rect(
            r,
            if zoom { compact::PILL } else { compact::PANEL },
            Color32::from_gray(if zoom { 30 } else { 36 }),
            Stroke::new(1., Color32::from_gray(if zoom { 54 } else { 65 })),
            StrokeKind::Inside,
        );
        if zoom {
            for (x, w, name, tip, command) in [
                (3., 27., "minus", "Zoom out", "view.zoomOut"),
                (30., 44., "", "Actual size", "view.actualSize"),
                (74., 27., "plus", "Zoom in", "view.zoomIn"),
                (110., 27., "maximize-2", "Fit all", "view.fitAll"),
            ] {
                let b = slot(x, w);
                if hit(ui, b, tip).clicked() {
                    menus::invoke(app, command, json!({}));
                }
                if name.is_empty() {
                    text(ui, b, &format!("{:.0}%", app.view().map_or(1., |v| v.zoom) * 100.), DIM, 12.);
                } else {
                    icon(ui, b, name, DIM, 15.)
                }
            }
            ui.painter().rect_filled(slot(105., 1.).shrink2(vec2(0., 10.)), 0., EDGE);
            return;
        }
        let active = app.session.tool_id().to_string();
        let open_slot = ui.ctx().data(|d| d.get_temp::<Flyout>(flyout_id())).and_then(|f| f.slot);
        // Between the tools, and all of the strip in edit mode.
        let around = ui.interact(r, ui.scope_id().with("lite-strip-around"), Sense::click());
        if let Some(p) = around.interact_pointer_pos().filter(|_| around.secondary_clicked()) {
            let anchor = if vert { r.with_min_y(p.y - 8.).with_max_y(p.y + 8.) } else { r.with_min_x(p.x - 8.).with_max_x(p.x + 8.) };
            open = Some(Flyout { slot: None, anchor, bar: true });
        }
        let by_hold = ui.input(|i| i.pointer.any_released()) && ui.ctx().data_mut(|d| d.remove_temp::<bool>(held_id())).is_some();
        let mut x = bar.head + 4.;
        for (i, family) in SLOTS.iter().enumerate() {
            if DIVIDED.contains(&i) {
                ui.painter().rect_filled(slot(x + 3., 1.).shrink2(if vert { vec2(14., 0.) } else { vec2(0., 14.) }), 0., Color32::from_gray(62));
                x += 7.;
            }
            let tool = shown(ui.ctx(), i, family, &active);
            let cell = slot(x, step);
            let b = Rect::from_center_size(cell.center(), egui::Vec2::splat((step - 3.).min(36.)));
            x += step;
            if edit {
                // Being moved, it picks no tool.
                let label = tip(tool);
                let res = ui.interact(b, ui.scope_id().with(("lite-tool", i)), Sense::hover());
                icon(ui, b, tool_icon(tool), Color32::from_gray(120), 17.);
                res.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, false, family.contains(&active.as_str()), &label));
                continue;
            }
            let res = ui.interact(b, ui.scope_id().with(("lite-tool", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if res.hovered() {
                ui.painter().rect_filled(b, compact::CONTROL, Color32::from_gray(48));
            }
            let many = family.len() > 1;
            let mark = Rect::from_min_max(b.max - vec2(11., 11.), b.max);
            let held =
                many && res.is_pointer_button_down_on() && ui.input(|inp| inp.pointer.press_start_time().is_some_and(|t| inp.time - t >= HOLD));
            if many && res.is_pointer_button_down_on() && !held {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(60));
            }
            let on_mark = res.interact_pointer_pos().is_some_and(|p| mark.contains(p));
            let showing = open_slot == Some(i);
            if held && !showing {
                open = Some(Flyout { slot: Some(i), anchor: cell, bar: false });
                ui.ctx().data_mut(|d| d.insert_temp(held_id(), true));
            } else if res.clicked() && by_hold {
                // The release that ends the hold: the flyout stays.
            } else if showing && (res.clicked() || res.secondary_clicked()) {
                close_flyout(ui.ctx());
            } else if res.secondary_clicked() || (many && res.clicked() && on_mark) {
                open = Some(Flyout { slot: many.then_some(i), anchor: cell, bar: res.secondary_clicked() });
            } else if res.clicked() {
                if tool == "place" {
                    menus::invoke(app, "file.place", json!({}));
                } else {
                    app.select_tool(tool);
                }
            }
            let on = family.contains(&active.as_str());
            if on {
                ui.painter().rect_filled(b, compact::TOOL, FG);
            }
            let col = if on { BG } else { Color32::from_gray(202) };
            icon(ui, b, tool_icon(tool), col, 17.);
            if many {
                let c = b.max - vec2(4., 4.);
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![c, c - vec2(5., 0.), c - vec2(0., 5.)],
                    if on { Color32::from_gray(110) } else { Color32::from_gray(128) },
                    Stroke::NONE,
                ));
            }
            let label = tip(tool);
            res.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &label));
            res.on_hover_text(label);
        }
        toolbar::controls(ui, area, &bar, layout);
    });
    if let Some(state) = open {
        ctx.data_mut(|d| d.insert_temp(flyout_id(), state));
    }
    if !zoom {
        flyout(app, ctx, area, layout);
    }
}

/// The side of the strip its flyouts open on, away from its edge: `layout.edge`'s number. A free
/// strip's open where there is more of `area`.
fn away(area: Rect, anchor: Rect, layout: &Layout) -> u8 {
    let (at, middle) = (anchor.center(), area.center());
    match layout.edge {
        edge if layout.free.is_none() => edge,
        1 | 3 if at.x < middle.x => 3,
        1 | 3 => 1,
        _ if at.y < middle.y => 0,
        _ => 2,
    }
}

/// Where the flyout, `height` tall, of the button `anchor` goes: beside the strip, toward the canvas,
/// never over its button, kept on screen.
pub(super) fn flyout_rect(screen: Rect, anchor: Rect, edge: u8, height: f32) -> Rect {
    let size = vec2(FLYOUT_W, height);
    let gap = 10.;
    let room = screen.shrink(8.);
    let at = |edge: u8| {
        let min = match edge {
            0 => pos2(anchor.left(), anchor.bottom() + gap),
            1 => pos2(anchor.left() - gap - size.x, anchor.top()),
            3 => pos2(anchor.right() + gap, anchor.top()),
            _ => pos2(anchor.left(), anchor.top() - gap - size.y),
        };
        let x = min.x.clamp(room.left(), (room.right() - size.x).max(room.left()));
        let y = min.y.clamp(room.top(), (room.bottom() - size.y).max(room.top()));
        Rect::from_min_size(pos2(x, y), size)
    };
    // Where there is no room on that side, the next that has.
    [edge, (edge + 2) % 4, 3, 1].into_iter().map(at).find(|r| !r.intersects(anchor)).unwrap_or_else(|| at(edge))
}

fn flyout(app: &mut VectorcraftApp, ctx: &egui::Context, canvas: Rect, layout: &mut Layout) {
    let Some(Flyout { slot, anchor, bar }) = ctx.data(|d| d.get_temp::<Flyout>(flyout_id())) else { return };
    let family = slot.and_then(|i| SLOTS.get(i)).copied().unwrap_or_default();
    let mut height = 12. + family.len() as f32 * ROW;
    if bar {
        height += toolbar::ROWS_H + if family.is_empty() { 0. } else { 9. };
    }
    let rect = flyout_rect(ctx.content_rect(), anchor, away(canvas, anchor, layout), height);
    let active = app.session.tool_id().to_string();
    let mut chosen = None;
    let mut done = false;
    let area = egui::Area::new(Id::unique("lite-tool-flyout-area")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        menu::frame(ui).show(ui, |ui| {
            ui.set_width(FLYOUT_W - 12.);
            ui.spacing_mut().item_spacing.y = 0.;
            for (k, id) in family.iter().enumerate() {
                let res = row(ui, id, *id == active);
                if res.clicked() {
                    chosen = Some((k, *id));
                }
            }
            if bar {
                if !family.is_empty() {
                    toolbar::rule(ui);
                }
                done = toolbar::rows(ui, layout);
            }
        });
    });
    let outside = ctx
        .input(|inp| inp.pointer.any_pressed() && inp.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !anchor.contains(p)));
    if let (Some((k, id)), Some(i)) = (chosen, slot) {
        ctx.data_mut(|d| d.insert_temp(remembered(i), k));
        app.select_tool(id);
    }
    if chosen.is_some() || done || outside {
        close_flyout(ctx);
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lite_tools_all_have_a_home() {
        let mut listed: Vec<&str> = MENU.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
        let mut all: Vec<&str> = vectorcraft_tools::catalog::all_tools().map(|t| t.id).collect();
        listed.sort_unstable();
        all.sort_unstable();
        assert_eq!(listed, all);
        for id in SLOTS.iter().flat_map(|s| s.iter()).filter(|id| **id != "place") {
            assert!(all.contains(id), "{id}");
        }
    }
    #[test]
    fn lite_flyout_stays_on_screen_and_off_its_button() {
        for size in [vec2(1440., 900.), vec2(900., 650.)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let area = screen.shrink2(vec2(60., 50.));
            for edge in 0..4 {
                let layout = Layout { edge, ..Default::default() };
                let (strip, vert, step) = strip_rect(area, &layout, false);
                for (i, family) in SLOTS.iter().enumerate() {
                    let along = 4. + i as f32 * step;
                    let min = if vert { strip.min + vec2(4., along) } else { strip.min + vec2(along, 4.) };
                    let button = Rect::from_min_size(min, vec2(32., 32.));
                    let r = flyout_rect(screen, button, edge, family.len() as f32 * ROW + 12.);
                    assert!(screen.contains_rect(r), "edge {edge} slot {i}: {r:?}");
                    assert!(!r.intersects(button), "edge {edge} slot {i}: {r:?} over {button:?}");
                }
            }
        }
    }
}
