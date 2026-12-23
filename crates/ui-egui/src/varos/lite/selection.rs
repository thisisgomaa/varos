//! Lite's compact inspector for an object selection.
use crate::panels::{self, align, properties, transform};
use crate::theme::Tokens;
use crate::varos::theme_components::compact;
use crate::{VectorcraftApp, menus, widgets};
use egui::{Align, Align2, FontId, Id, Layout, Rect, Sense, Stroke, Ui, UiBuilder, UiStackInfo, vec2};
use serde_json::json;
use vectorcraft_doc::{LiveShape, Node, NodeKind};

pub(super) const ROW: f32 = 24.0;
pub(crate) const CONTROL_RADIUS: u8 = 3;
pub(in crate::varos::lite) const BOX_RADIUS: u8 = 8;
pub(super) const CONTROLS: &str = "lite-properties-controls";
const PREFIX: &str = "lite-properties-field-prefix";
const GAP: f32 = 4.0;

pub(crate) fn compact_controls(ui: &Ui) -> bool {
    crate::varos::lite::ENABLED && ui.stack().iter().any(|node| node.tags().contains(CONTROLS))
}

/// The prefix goes inside the ordinary number field, so it belongs to that field's scrub zone.
#[derive(Clone, Copy)]
pub(crate) enum Prefix {
    Letter(&'static str),
    Icon(&'static str),
    Corner,
    /// Lines of growing thickness; a half-filled disc.
    Weight,
    Opacity,
}

pub(crate) fn prefixed<R>(ui: &mut Ui, prefix: Prefix, field: impl FnOnce(&mut Ui) -> R) -> R {
    ui.scope_builder(UiBuilder::new().ui_stack_info(UiStackInfo::default().with_tag_value(PREFIX, prefix)), field).inner
}

/// The shared field renderer calls this after painting its background. The extra margin leaves
/// the icon or letter clear of editable text without replacing the field's input handling.
pub(crate) fn paint_prefix(ui: &Ui, rect: Rect, tokens: &Tokens) -> i8 {
    if !crate::varos::lite::ENABLED {
        return 0;
    }
    let prefix = ui.stack().iter().find_map(|node| node.tags().get_downcast::<Prefix>(PREFIX));
    let center = rect.left_center() + vec2(12.0, 0.0);
    match prefix {
        Some(Prefix::Letter(letter)) => {
            ui.painter().text(center, Align2::CENTER_CENTER, letter, FontId::proportional(compact::LABEL), tokens.text_dim);
        }
        Some(Prefix::Icon(icon)) => crate::icons::paint(ui, icon, Rect::from_center_size(center, vec2(13.0, 13.0)), tokens.icon),
        Some(Prefix::Corner) => {
            let points = [vec2(-5.0, 5.0), vec2(-5.0, 0.0), vec2(-4.0, -3.0), vec2(-2.0, -5.0), vec2(5.0, -5.0)];
            ui.painter().add(egui::Shape::line(points.into_iter().map(|v| center + v).collect(), Stroke::new(1.0, tokens.icon)));
        }
        Some(Prefix::Weight) => {
            for (y, h) in [(-4.0, 1.0), (-0.5, 2.0), (4.0, 3.0)] {
                ui.painter().rect_filled(Rect::from_center_size(center + vec2(0.0, y), vec2(11.0, h)), 0, tokens.icon);
            }
        }
        Some(Prefix::Opacity) => {
            ui.painter().circle_stroke(center, 5.0, Stroke::new(1.2, tokens.icon));
            let half = (0..=16).map(|i| {
                let a = std::f32::consts::PI * (i as f32 / 16.0 - 0.5);
                center + vec2(5.0 * a.cos(), 5.0 * a.sin())
            });
            ui.painter().add(egui::Shape::convex_polygon(half.collect(), tokens.icon, Stroke::NONE));
        }
        None => return 0,
    }
    15
}

pub(super) fn hairline(ui: &mut Ui) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0, Tokens::get(ui.ctx()).divider);
    ui.add_space(3.0);
}

pub(crate) fn group(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, title: &str, body: impl FnOnce(&mut Ui)) {
    ui.push_id(id, |ui| {
        hairline(ui);
        ui.label(egui::RichText::new(title).font(crate::theme::semibold(compact::LABEL)).color(Tokens::get(ui.ctx()).text_strong));
        body(ui);
    });
}

pub(crate) fn show(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node, kind: &str) {
    header(app, ui, node, kind);
    hairline(ui);
    geometry(app, ui, node);
    hairline(ui);
    super::super::properties_paint::show(app, ui, node);
    properties::lite_contextual_sections(app, ui);
    quick_actions(app, ui, node);
}

fn header(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node, kind: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(kind).font(crate::theme::semibold(compact::TITLE)).color(Tokens::get(ui.ctx()).text_strong));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let more = widgets::icon_button(ui, "ellipsis", tl!("Transform options"), false, ROW);
            egui::Popup::menu(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_min_width(180.0);
                if let Some(bx) = app.selection_box() {
                    let reference = transform::panel_reference(app, ui, &bx);
                    ui.horizontal(|ui| {
                        ui.label(tl!("Reference Point"));
                        if let Some(i) = widgets::reference_point(ui, reference.index) {
                            ui.data_mut(|d| d.insert_temp(Id::unique("refpt"), i));
                        }
                    });
                    if widgets::menu_item(ui, tl!("Rotate 90° CW"), true, false) {
                        transform::run_transform(app, "object.rotate", json!({"angle":-90., "origin": reference.origin()}));
                    }
                }
                let corners = app.session.prefs.scale_corners;
                if widgets::menu_item(ui, tl!("Scale Corners"), true, corners) {
                    transform::set_pref(app, "scaleCorners", !corners);
                }
                if matches!(node.live_shape(), Some(LiveShape::Rectangle { .. })) {
                    let single = app.session.prefs.single_corner_radius;
                    if widgets::menu_item(ui, tl!("Single Corner Radius"), true, single) {
                        transform::set_pref(app, "singleCornerRadius", !single);
                    }
                }
                transform::menu(app, ui);
            });
        });
    });
}

/// The six align buttons: icon, name and command.
pub(in crate::varos::lite) fn align_commands() -> [(&'static str, &'static str, &'static str); 6] {
    [
        ("align-start-vertical", tl!("Horizontal Align Left"), "align.horizontalLeft"),
        ("align-center-vertical", tl!("Horizontal Align Center"), "align.horizontalCenter"),
        ("align-end-vertical", tl!("Horizontal Align Right"), "align.horizontalRight"),
        ("align-start-horizontal", tl!("Vertical Align Top"), "align.verticalTop"),
        ("align-center-horizontal", tl!("Vertical Align Center"), "align.verticalCenter"),
        ("align-end-horizontal", tl!("Vertical Align Bottom"), "align.verticalBottom"),
    ]
}

fn align_row(app: &mut VectorcraftApp, ui: &mut Ui) {
    let size = row_icon_size(ui);
    let row = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        for (icon, tip, command) in align_commands() {
            let _ = command_icon(app, ui, icon, tip, command, size);
        }
        let more = widgets::icon_button(ui, "ellipsis", tl!("More Align options"), false, size);
        egui::Popup::menu(&more).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(260.0);
            align::show(app, ui);
        });
    });
    row.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, tl!("Alignment")));
}

fn row_icon_size(ui: &Ui) -> f32 {
    ((ui.available_width() - GAP * 6.0) / 7.0).clamp(1.0, ROW)
}

fn geometry(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node) {
    align_row(app, ui);
    let Some(bx) = app.selection_box() else { return };
    let units = app.session.general_unit();
    let origin = app.ruler_origin();
    let reference = transform::panel_reference(app, ui, &bx);
    let refi = reference.index;
    let copy = transform::alt_enter_copies(app, ui);
    let full = ui.available_width();
    let width = ((full - GAP) * 0.5).max(1.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let x =
            prefixed(ui, Prefix::Letter("X"), |ui| widgets::num_field_named(ui, "tx", Some("X"), Some(reference.point.x - origin.x), units, width));
        if let Some(x) = x {
            transform::run_transform(app, "object.setBounds", json!({"x":reference.bounds_xy(x+origin.x,0.).0,"reference":refi,"copy":copy}));
        }
        let y =
            prefixed(ui, Prefix::Letter("Y"), |ui| widgets::num_field_named(ui, "ty", Some("Y"), Some(reference.point.y - origin.y), units, width));
        if let Some(y) = y {
            transform::run_transform(app, "object.setBounds", json!({"y":reference.bounds_xy(0.,y+origin.y).1,"reference":refi,"copy":copy}));
        }
    });
    let proportional = transform::proportional(app, ui);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let w = prefixed(ui, Prefix::Letter("W"), |ui| widgets::size_field_named(ui, "tw", Some(tl!("Width")), Some(bx.rect.width()), units, width));
        if let Some(w) = w {
            transform::run_transform(app, "object.setBounds", json!({"width":w,"reference":refi,"proportional":proportional,"copy":copy}));
        }
        let h = prefixed(ui, Prefix::Letter("H"), |ui| {
            widgets::size_field_named(ui, "th", Some(tl!("Height")), Some(bx.rect.height()), units, (width - 22.0 - GAP).max(1.0))
        });
        if let Some(h) = h {
            transform::run_transform(app, "object.setBounds", json!({"height":h,"reference":refi,"proportional":proportional,"copy":copy}));
        }
        transform::constrain_link(app, ui);
    });
    let one = panels::selection_len(app) == 1;
    let live_rect = one && matches!(node.live_shape(), Some(LiveShape::Rectangle { .. }));
    let single_radius = app.session.prefs.single_corner_radius;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let angle =
            prefixed(ui, Prefix::Icon("rotate-ccw"), |ui| widgets::plain_field_named(ui, "rot", Some(tl!("Rotation")), bx.angle, "°", 2, width));
        if let Some(a) = angle {
            transform::run_transform(app, "object.rotate", json!({"angle":a,"absolute":true,"origin":reference.origin(),"copy":copy}));
        }
        if live_rect && single_radius {
            let radius = prefixed(ui, Prefix::Corner, |ui| {
                widgets::num_field_named(ui, "radius", Some(tl!("Corner Radius")), panels::corner_radius(app, node), units, width)
            });
            if let Some(radius) = radius {
                app.run("object.setLiveShape", json!({"radius": radius})).ok();
            }
        }
    });
    if one {
        match node.live_shape() {
            Some(LiveShape::Rectangle { .. }) if !single_radius => panels::corner_radius_row(app, ui, node, "radius"),
            Some(live @ LiveShape::Polygon { .. }) => transform::polygon_rows(app, ui, node, live, "props-polygon"),
            Some(LiveShape::Ellipse { pie, .. }) => transform::pie_rows(app, ui, *pie, "props-pie"),
            _ => {}
        }
    }
    properties::corner_rows(app, ui);
}

fn command_icon(app: &mut VectorcraftApp, ui: &mut Ui, icon: &str, tip: &str, command: &str, size: f32) -> egui::Response {
    let response = widgets::icon_button_enabled(ui, icon, tip, false, menus::enabled(app, command), size);
    if response.clicked() {
        menus::invoke(app, command, json!({}));
    }
    response
}

fn quick_actions(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node) {
    group(ui, "quick-actions", tl!("Quick Actions"), |ui| {
        let size = row_icon_size(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let fill = Tokens::get(ui.ctx()).input;
            let background = |ui: &Ui, shape, response: &egui::Response| {
                ui.painter().set(shape, egui::Shape::rect_filled(response.rect, CONTROL_RADIUS, fill));
            };
            for (icon, label, command) in [
                ("maximize-2", tl!("Expand Shape"), "object.expandShape"),
                ("palette", tl!("Recolor"), "ui.recolorDialog"),
                ("squares-unite", tl!("Offset Path"), "object.path.offsetPath"),
                ("spline", tl!("Simplify"), "object.path.simplify"),
                ("layers", tl!("Bring to Front"), "object.arrange.bringToFront"),
                ("lock", tl!("Lock"), "object.lock"),
            ] {
                let shape = ui.painter().add(egui::Shape::Noop);
                let button = command_icon(app, ui, icon, label, command, size);
                background(ui, shape, &button);
            }
            let shape = ui.painter().add(egui::Shape::Noop);
            let more = widgets::icon_button(ui, "ellipsis", tl!("More Quick Actions"), false, size);
            background(ui, shape, &more);
            egui::Popup::menu(&more).show(|ui| {
                ui.set_width(200.0);
                more_actions(app, ui, node);
            });
        });
    });
}

fn more_actions(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node) {
    let n = panels::selection_len(app);
    let group = matches!(&node.kind, NodeKind::Group { .. });
    let image = n == 1 && matches!(&node.kind, NodeKind::Image(_));
    let blend = n == 1 && app.session.tool_id() == "blend" && matches!(&node.kind, NodeKind::Blend { .. });
    for (label, command, relevant) in [
        (tl!("Group"), "object.group", n > 1),
        (tl!("Merge Live Paint"), "livePaint.merge", n > 1 && properties::can_merge_live_paint(app)),
        (tl!("Blend Options"), "ui.blendOptions", blend),
        (tl!("Ungroup"), "object.ungroup", group),
        (tl!("Isolate Group"), "object.isolate", group),
        (tl!("Crop Image"), "ui.cropImage", image),
        (tl!("Mask"), "object.maskImage", image),
    ] {
        if relevant && widgets::menu_item(ui, label, menus::enabled(app, command), false) {
            menus::invoke(app, command, json!({}));
            ui.close();
        }
    }
    if crate::varos::clipping::action(app).enabled {
        crate::varos::clipping::button(app, ui);
    }
    if image {
        panels::image_trace::trace_button(app, ui, ui.available_width());
    }
    properties::global_edit_row(app, ui);
}
