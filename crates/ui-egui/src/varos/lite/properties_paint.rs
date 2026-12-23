//! The selected object's editable appearance stack in Lite's Properties panel.
use super::details::selection::{Prefix, prefixed};
use crate::theme::Tokens;
use crate::varos::picker;
use crate::varos::theme_components::compact;
use crate::{VectorcraftApp, icons, panels, widgets};
use egui::{Align, Align2, FontId, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::{Value, json};
use vectorcraft_color::{Color, Paint};
use vectorcraft_doc::{AppearanceItem, Effect, Node, NodeId, NodeKind};

const ROW: f32 = 24.0;
const GAP: f32 = 4.0;
const BUTTON: f32 = 20.0;
const RADIUS: u8 = 3;
const VALUE_W: f32 = 52.0;

pub(super) fn show(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node) {
    ui.push_id(("lite-appearance", node.id.0), |ui| {
        paint_section(app, ui, node, true);
        separator(ui);
        paint_section(app, ui, node, false);
        separator(ui);
        effects_section(app, ui, node);
    });
}

pub(super) fn separator(ui: &mut Ui) {
    ui.add_space(3.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0, Tokens::get(ui.ctx()).divider);
    ui.add_space(3.0);
}

fn apply(app: &mut VectorcraftApp, command: &str, params: Value) {
    if let Err(error) = app.run(command, params) {
        app.status(error);
    }
}

fn icon(ui: &mut Ui, glyph: &str, label: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(BUTTON, ROW), Sense::click());
    let t = Tokens::get(ui.ctx());
    if resp.hovered() {
        ui.painter().rect_filled(rect, RADIUS, t.hover);
    }
    icons::paint(ui, glyph, Rect::from_center_size(rect.center(), vec2(13.0, 13.0)), t.icon);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    resp.on_hover_text(label)
}

fn heading(ui: &mut Ui, title: &str, add: &str) -> Response {
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let button = icon(ui, "plus", add);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.label(egui::RichText::new(title).font(crate::theme::semibold(compact::BODY)).color(Tokens::get(ui.ctx()).text_strong));
            });
            button
        })
        .inner
    })
    .inner
}

fn paint_section(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node, fill: bool) {
    let (title, add, command) =
        if fill { (tl!("Fill"), tl!("Add New Fill"), "appearance.addFill") } else { (tl!("Stroke"), tl!("Add New Stroke"), "appearance.addStroke") };
    if heading(ui, title, add).clicked() {
        apply(app, command, json!({"id": node.id.0}));
    }
    for (index, item) in node.appearance.items.iter().enumerate().rev().filter(|(_, it)| it.is_fill() == fill) {
        ui.push_id(index, |ui| paint_row(app, ui, node.id, index, item));
    }
    if matches!(node.kind, NodeKind::Text(_)) && !node.appearance.items.iter().any(|it| it.is_fill() == fill) {
        characters_row(app, ui, fill);
    }
}

/// Type keeps its paint on its characters, not in the object's own stack: the paint the Control bar
/// shows, edited through the same commands.
fn characters_row(app: &mut VectorcraftApp, ui: &mut Ui, fill: bool) {
    let paints = panels::current_paints(app);
    let paint = if fill { paints.0 } else { paints.1 };
    if matches!(paint, Paint::None) {
        return;
    }
    let command = if fill { "paint.setFill" } else { "paint.setStroke" };
    ui.push_id(("characters", fill), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let value = if fill { 0.0 } else { VALUE_W + GAP };
            let width = (ui.available_width() - value - BUTTON - GAP).max(42.0);
            let (anchor, edit) = paint_field(ui, &paint, fill, width);
            if let Some(anchor) = anchor {
                picker::open_for(app, !fill, anchor);
            }
            if let Some(color) = edit {
                apply(app, command, json!({"color": color.to_hex()}));
            }
            if !fill {
                let weight = panels::current_stroke(app).map(|st| st.width);
                if let Some(w) = widgets::num_field_named(ui, "weight", Some(tl!("Weight:")), weight, app.session.stroke_unit(), VALUE_W) {
                    apply(app, "stroke.set", json!({"weight": w}));
                }
            }
            if icon(ui, "minus", if fill { tl!("Remove Fill") } else { tl!("Remove Stroke") }).clicked() {
                apply(app, command, json!({"none": true}));
            }
        });
    });
}

fn paint_row(app: &mut VectorcraftApp, ui: &mut Ui, id: NodeId, index: usize, item: &AppearanceItem) {
    let fill = item.is_fill();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let buttons = if fill { 2.0 } else { 3.0 };
        let width = (ui.available_width() - VALUE_W - buttons * BUTTON - (1.0 + buttons) * GAP).max(42.0);
        let (anchor, edit) = paint_field(ui, item.paint(), fill, width);
        if let Some(anchor) = anchor {
            picker::open_item(app, !fill, index, anchor);
        }
        if let Some(color) = edit {
            apply(app, "appearance.setItem", json!({"id": id.0, "index": index, "color": color.to_hex()}));
        }
        match item {
            AppearanceItem::Fill(f) => {
                if let Some(o) =
                    widgets::range_field_named(ui, "opacity", Some(tl!("Fill opacity")), f64::from(f.opacity) * 100.0, 0.0..=100.0, "%", 0, VALUE_W)
                {
                    apply(app, "appearance.setItem", json!({"id": id.0, "index": index, "opacity": o}));
                }
            }
            AppearanceItem::Stroke(st) => {
                if let Some(w) = widgets::num_field_named(ui, "weight", Some(tl!("Weight:")), Some(st.width), app.session.stroke_unit(), VALUE_W) {
                    apply(app, "appearance.setItem", json!({"id": id.0, "index": index, "weight": w}));
                }
            }
        }
        if visibility(ui, item.visible()) {
            apply(app, "appearance.setItem", json!({"id": id.0, "index": index, "visible": !item.visible()}));
        }
        if icon(ui, "minus", if fill { tl!("Remove Fill") } else { tl!("Remove Stroke") }).clicked() {
            apply(app, "appearance.removeItem", json!({"id": id.0, "index": index}));
        }
        if let AppearanceItem::Stroke(stroke) = item {
            let options = icon(ui, "ellipsis", tl!("Stroke options"));
            widgets::popover(&options, options.clicked(), |ui| {
                ui.set_width(260.0);
                panels::stroke::show_item(app, ui, id, index, stroke);
            });
        }
    });
}

fn visibility(ui: &mut Ui, visible: bool) -> bool {
    icon(ui, if visible { "eye" } else { "eye-off" }, tl!("Click to toggle visibility")).clicked()
}

/// The chip opens the picker. A solid's hex text is editable within the same recessed field.
fn paint_field(ui: &mut Ui, paint: &Paint, fill: bool, width: f32) -> (Option<Rect>, Option<Color>) {
    let t = Tokens::get(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(width, ROW), Sense::hover());
    let id = ui.scope_id().with("hex");
    let focused = ui.memory(|m| m.has_focus(id));
    crate::varos::lite::field::paint(ui, rect, focused);
    let chip = Rect::from_center_size(rect.left_center() + vec2(14.0, 0.0), vec2(14.0, 14.0));
    if matches!(paint, Paint::None) {
        ui.painter().rect_filled(chip, RADIUS, t.text_strong);
        ui.painter().line_segment([chip.left_bottom(), chip.right_top()], Stroke::new(1.5, t.error));
    } else {
        widgets::paint_chip(ui, chip, paint);
    }
    ui.painter().rect_stroke(chip, RADIUS, Stroke::new(1.0, t.border), StrokeKind::Outside);
    let label = if fill { tl!("Fill color") } else { tl!("Stroke color") };
    let resp = ui.interact(chip.expand(4.0), ui.scope_id().with("paint-chip"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let anchor = resp.on_hover_text(label).clicked().then_some(chip);
    let left = rect.left() + 28.0;
    let Some(color) = paint.color() else {
        let name = match paint {
            Paint::None => tl!("None"),
            Paint::Gradient(_) => tl!("Gradient"),
            Paint::Pattern { .. } => tl!("Pattern"),
            Paint::Solid { .. } => "",
        };
        ui.painter_at(rect).text(pos2(left, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(compact::LABEL), t.text_dim);
        return (anchor, None);
    };
    let hex = color.to_hex().trim_start_matches('#').to_ascii_uppercase();
    let bounds = Rect::from_min_max(pos2(left, rect.top()), rect.max - vec2(4.0, 0.0));
    let mut buf = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| hex.clone());
    let had_focus = ui.data(|d| d.get_temp::<bool>(id.with("focused"))).unwrap_or(false);
    if !focused && !had_focus {
        buf.clone_from(&hex);
    }
    let mut field = ui.new_child(egui::UiBuilder::new().max_rect(bounds).layout(Layout::left_to_right(Align::Center)));
    field.set_clip_rect(bounds.intersect(ui.clip_rect()));
    field.spacing_mut().interact_size.y = ROW;
    let edit = field.add(
        egui::TextEdit::singleline(&mut buf)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(bounds.width())
            .char_limit(7)
            .font(FontId::proportional(compact::LABEL))
            .text_color(t.text_strong),
    );
    let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
    let commit = edit.lost_focus() && !escaped && buf != hex;
    let result = commit.then(|| Color::from_hex(&buf)).flatten();
    let has_focus = edit.has_focus();
    ui.data_mut(|d| {
        d.insert_temp(id, buf);
        d.insert_temp(id.with("focused"), has_focus);
    });
    (anchor, result)
}

fn effects_section(app: &mut VectorcraftApp, ui: &mut Ui, node: &Node) {
    let plus = heading(ui, tl!("Effects"), tl!("Add New Effect"));
    egui::Popup::menu(&plus).show(|ui| panels::appearance::fx_menu_at(app, ui, true));
    for (index, effect) in node.appearance.effects.iter().enumerate() {
        effect_row(app, ui, node.id, None, index, effect);
    }
    for (item, paint) in node.appearance.items.iter().enumerate().rev() {
        for (index, effect) in paint.effects().iter().enumerate() {
            effect_row(app, ui, node.id, Some(item), index, effect);
        }
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let opacity_width = 64.0;
        let width = (ui.available_width() - opacity_width - GAP).max(44.0);
        if let Some(mode) = widgets::blend_dropdown(ui, "object-blend", Some(node.blend), width) {
            apply(app, "transparency.set", json!({"id": node.id.0, "item": null, "blend": mode.label()}));
        }
        if let Some(value) = prefixed(ui, Prefix::Icon("dc-transparency"), |ui| {
            widgets::range_field_named(
                ui,
                "object-opacity",
                Some(tl!("Opacity")),
                f64::from(node.opacity) * 100.0,
                0.0..=100.0,
                "%",
                0,
                opacity_width,
            )
        }) {
            apply(app, "transparency.set", json!({"id": node.id.0, "item": null, "opacity": value}));
        }
    });
}

fn effect_row(app: &mut VectorcraftApp, ui: &mut Ui, id: NodeId, item: Option<usize>, index: usize, effect: &Effect) {
    ui.push_id((item, index), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            let t = Tokens::get(ui.ctx());
            let width = (ui.available_width() - 2.0 * (BUTTON + GAP)).max(42.0);
            let (r, resp) = ui.allocate_exact_size(vec2(width, ROW), Sense::click());
            let name = panels::appearance::shown_effect_label(&effect.id);
            ui.painter().rect(r, RADIUS, if resp.hovered() { t.hover } else { t.input }, Stroke::new(1.0, t.input_border), StrokeKind::Inside);
            ui.painter_at(r.shrink2(vec2(7.0, 0.0))).text(
                r.left_center() + vec2(7.0, 0.0),
                Align2::LEFT_CENTER,
                &name,
                FontId::proportional(compact::LABEL),
                t.text_strong,
            );
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &name));
            if resp.on_hover_text(name).clicked() {
                apply(app, "effect.dialog", json!({"effect": effect.id, "item": item, "index": index}));
            }
            if visibility(ui, effect.visible) {
                apply(app, "effect.setParams", json!({"id": id.0, "item": item, "index": index, "visible": !effect.visible}));
            }
            if icon(ui, "minus", tl!("Remove Effect")).clicked() {
                apply(app, "effect.remove", json!({"id": id.0, "item": item, "index": index}));
            }
        });
    });
}

#[cfg(all(test, feature = "lite-tests"))]
mod tests {
    use super::super::tests_frame::{WIDE, app, click, click_at, escape, harness, steps};
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    fn fixture() -> Harness<'static, VectorcraftApp> {
        let mut app = app();
        app.run("shape.rectangle", json!({"x":100,"y":100,"width":240,"height":160})).unwrap();
        app.run("paint.setFill", json!({"color":"#FF7A00"})).unwrap();
        app.run("paint.setStroke", json!({"color":"#000000"})).unwrap();
        harness(app, WIDE, false)
    }

    fn node(h: &Harness<'_, VectorcraftApp>) -> Node {
        panels::first_selected(h.state()).unwrap()
    }

    #[test]
    fn paint_rows_add_hide_and_remove_their_own_layer() {
        let mut h = fixture();
        for (fill, add, chip, remove) in
            [(true, "Add New Fill", "Fill color", "Remove Fill"), (false, "Add New Stroke", "Stroke color", "Remove Stroke")]
        {
            let count = |h: &Harness<'_, VectorcraftApp>| node(h).appearance.items.iter().filter(|i| i.is_fill() == fill).count();
            let baseline = count(&h);
            click(&mut h, add);
            assert_eq!(count(&h), baseline + 1);
            assert_eq!(h.get_all_by_label(chip).count(), baseline + 1);
            let at = h.get_all_by_label(remove).next().unwrap().rect().center();
            let eye = h.get_all_by_label("Click to toggle visibility").find(|n| (n.rect().center().y - at.y).abs() < 1.0).unwrap().rect().center();
            click_at(&mut h, eye);
            let layers = node(&h);
            assert!(!layers.appearance.items.iter().rev().find(|i| i.is_fill() == fill).unwrap().visible());
            assert!(layers.appearance.items.iter().rev().filter(|i| i.is_fill() == fill).skip(1).all(AppearanceItem::visible));
            click_at(&mut h, at);
            assert_eq!(count(&h), baseline);
        }
        assert!(h.state().ui.open_panel.is_none());
        assert!(!super::super::shown_panels(&h.state().ui).unwrap().iter().any(|s| s == "appearance"));
    }

    #[test]
    fn type_shows_and_edits_the_paint_of_its_characters() {
        let mut app = app();
        app.run("text.create", json!({"x":300,"y":400,"text":"Varos","size":90})).unwrap();
        app.run("paint.setFill", json!({"color":"#FF7A00"})).unwrap();
        app.run("paint.setStroke", json!({"color":"#0000FF"})).unwrap();
        let mut h = harness(app, WIDE, false);
        assert!(node(&h).appearance.items.is_empty());
        assert_eq!(h.get_all_by_label("Fill color").count(), 1);
        assert_eq!(h.get_all_by_label("Stroke color").count(), 1);
        let color = |h: &Harness<'_, VectorcraftApp>| panels::current_paints(h.state()).0.color().map(|c| c.to_hex());
        assert_eq!(color(&h).unwrap().to_ascii_uppercase(), "#FF7A00");
        let undo = h.state().session.active().unwrap().revision;
        click(&mut h, "Remove Fill");
        assert!(color(&h).is_none());
        assert_ne!(h.state().session.active().unwrap().revision, undo);
        assert!(h.query_by_label("Fill color").is_none());
        h.state_mut().run("edit.undo", json!({})).unwrap();
        steps(&mut h, 4);
        assert_eq!(h.get_all_by_label("Fill color").count(), 1);
        click(&mut h, "Fill color");
        assert!(h.state().ui.varos_picker_anchor.is_some());
    }

    #[test]
    fn clicking_a_second_chip_changes_the_open_pickers_item() {
        let mut h = fixture();
        click(&mut h, "Add New Fill");
        let fills: Vec<_> = node(&h).appearance.items.iter().enumerate().rev().filter_map(|(i, it)| it.is_fill().then_some(i)).collect();
        let chips: Vec<_> = h.get_all_by_label("Fill color").map(|n| n.rect().center()).collect();
        assert_eq!(fills.len(), 2);
        assert_eq!(chips.len(), 2);
        for (index, chip) in fills.into_iter().zip(chips) {
            click_at(&mut h, chip);
            assert_eq!(h.state().session.appearance_item(), Some(index));
            assert!(h.state().ui.varos_picker_anchor.unwrap().contains(chip));
            assert!(h.state().ui.dialog.is_none());
        }
        assert!(!super::super::shown_panels(&h.state().ui).unwrap().iter().any(|s| s == "appearance"));
    }

    #[test]
    fn stroke_options_edit_the_exact_row() {
        let mut h = fixture();
        click(&mut h, "Add New Stroke");
        let at = h.get_all_by_label("Stroke options").last().unwrap().rect().center();
        click_at(&mut h, at);
        click(&mut h, "Round Cap");
        let edited = node(&h);
        let mut strokes = edited.appearance.items.iter().filter_map(|item| match item {
            AppearanceItem::Fill(_) => None,
            AppearanceItem::Stroke(stroke) => Some(stroke),
        });
        assert_eq!(strokes.next().unwrap().cap, vectorcraft_doc::LineCap::Round);
        assert_ne!(strokes.next().unwrap().cap, vectorcraft_doc::LineCap::Round);
    }

    #[test]
    fn effects_list_object_and_item_rows_and_edit_the_right_effect() {
        let mut h = fixture();
        let item = node(&h).appearance.items.iter().position(AppearanceItem::is_fill).unwrap();
        h.state_mut().run("appearance.setActiveItem", json!({"index":item})).unwrap();
        steps(&mut h, 2);
        click(&mut h, "Add New Effect");
        click(&mut h, "Stylize");
        click(&mut h, "Drop Shadow…");
        assert_eq!(h.state().ui.dialog.as_ref().unwrap().fields.get("__item"), Some(&Value::Null));
        click(&mut h, "OK");
        assert_eq!(node(&h).appearance.effects[0].id, "stylize.dropShadow");
        h.state_mut().run("effect.apply", json!({"effect":"stylize.dropShadow","item":item})).unwrap();
        steps(&mut h, 4);
        assert_eq!(h.get_all_by_label("Drop Shadow").count(), 2);
        let row = h.get_all_by_label("Drop Shadow").last().unwrap().rect().center();
        let at_row = |h: &Harness<'_, VectorcraftApp>, label: &str| {
            h.get_all_by_label(label).find(|n| (n.rect().center().y - row.y).abs() < 1.0).unwrap().rect().center()
        };
        let eye = at_row(&h, "Click to toggle visibility");
        click_at(&mut h, eye);
        let n = node(&h);
        assert!(n.appearance.effects[0].visible);
        assert!(!n.appearance.items[item].effects()[0].visible);
        click_at(&mut h, row);
        let dialog = h.state().ui.dialog.as_ref().unwrap();
        assert_eq!(dialog.kind, "effect");
        assert_eq!(dialog.fields.get("__item"), Some(&json!(item)));
        escape(&mut h);
        let remove = at_row(&h, "Remove Effect");
        click_at(&mut h, remove);
        let n = node(&h);
        assert!(n.appearance.items[item].effects().is_empty());
        assert_eq!(n.appearance.effects.len(), 1);
    }
}
