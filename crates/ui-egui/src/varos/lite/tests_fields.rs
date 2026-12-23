//! Scrubbing numbers in Varos Lite: a drag on any number's box or label changes it, a click edits it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::tests_frame::{NARROW, WIDE, app, escape, harness, steps};
use crate::{VectorcraftApp, widgets};
use egui::{CursorIcon, Key, Modifiers, PointerButton, Pos2, Rect, Role, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;
use vectorcraft_doc::Unit;

const PX: f32 = crate::scrub::PX_PER_STEP;

fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> egui::Event {
    egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers }
}
/// Press at `from` and move `dx` to the side: one frame to start the drag, then four.
pub(super) fn pull<S>(h: &mut Harness<'_, S>, from: Pos2, dx: f32, modifiers: Modifiers) {
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.hover_at(from);
    h.step();
    h.event(button(from, true, modifiers));
    h.step();
    for i in 1..=4 {
        h.hover_at(from + vec2(dx * i as f32 / 4., 0.));
        h.step();
    }
}
fn release<S>(h: &mut Harness<'_, S>, at: Pos2, modifiers: Modifiers) {
    h.event(button(at, false, modifiers));
    h.step();
    h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
    h.step();
    h.step();
}
fn scrub<S>(h: &mut Harness<'_, S>, from: Pos2, dx: f32, modifiers: Modifiers) {
    pull(h, from, dx, modifiers);
    release(h, from + vec2(dx, 0.), modifiers);
}
pub(super) fn field<S>(h: &Harness<'_, S>, name: &str) -> Rect {
    h.get_by_role_and_label(Role::TextInput, name).rect()
}
/// How far `dx` moves a number, `size` a step.
fn moved(dx: f64, size: f64) -> f64 {
    dx / f64::from(PX) * size
}

/// Every shared number widget, its value here.
#[derive(Default)]
struct Row {
    values: [f64; 9],
    on: bool,
}
const NAMES: [&str; 9] = ["num", "size", "plain", "mixed", "range", "stepped", "spin", "spin plain", "opt"];
fn row(on: bool) -> Harness<'static, Row> {
    let mut h = Harness::builder().with_size(vec2(500., 600.)).with_accessibility_check(false).with_step_dt(0.05).build_ui_state(
        |ui, r: &mut Row| {
            crate::theme::install_fonts(ui.ctx());
            let v = r.values;
            let mm = Unit::Millimeters;
            ui.add_enabled_ui(r.on, |ui| {
                let new = [
                    widgets::num_field_named(ui, "a", Some(NAMES[0]), Some(v[0]), Unit::Points, 90.),
                    widgets::size_field_named(ui, "b", Some(NAMES[1]), Some(mm.to_pt(v[1])), mm, 90.).map(|v| mm.from_pt(v)),
                    widgets::plain_field_named(ui, "c", Some(NAMES[2]), v[2], "°", 2, 90.),
                    widgets::mixed_field_named(ui, "d", Some(NAMES[3]), Some(v[3]), "%", 1, 90.),
                    widgets::range_field_named(ui, "e", Some(NAMES[4]), v[4], 0.0..=100.0, "%", 0, 90.),
                    ui.name_inputs(NAMES[5], |ui| widgets::range_field_stepped(ui, "f", v[5], 0.0..=100.0, "", 2, 90., |v, n| v + 5. * n)),
                    ui.horizontal(|ui| widgets::spin_field_named(ui, "g", Some(NAMES[6]), Some(v[6]), Unit::Points, 90., 1., 0., &[1., 2.])).inner,
                    ui.horizontal(|ui| widgets::spin_plain_named(ui, "h", Some(NAMES[7]), v[7], "%", 1, 90., 1., 0., &[50.])).inner,
                    widgets::opt_field_named(ui, "i", Some(NAMES[8]), Some(v[8]), Unit::Points, 90.).flatten(),
                ];
                for (value, new) in r.values.iter_mut().zip(new) {
                    *value = new.unwrap_or(*value);
                }
            });
        },
        Row { values: [50.; 9], on },
    );
    h.step();
    h.step();
    h
}

#[test]
fn a_drag_on_any_number_box_changes_it() {
    for (i, name) in NAMES.iter().enumerate() {
        let unit = if *name == "stepped" { 5. } else { 1. };
        let whole = ["range", "stepped"].contains(name);
        for (mods, size) in [(Modifiers::NONE, 1.), (Modifiers::SHIFT, 10.), (Modifiers::ALT, 0.1)] {
            for dx in if size > 1. { [4. * PX, -4. * PX] } else { [8. * PX, -4. * PX] } {
                let mut h = row(true);
                let at = field(&h, name).center();
                scrub(&mut h, at, dx, mods);
                let steps = moved(f64::from(dx), size);
                let high = if whole { 100. } else { 200. };
                let want = 50. + unit * if whole { steps.trunc() } else { steps };
                assert!((h.state().values[i] - want.clamp(0., high)).abs() < 1e-6, "{name} {mods:?} {dx}: {} for {want}", h.state().values[i]);
                let others = h.state().values.iter().enumerate().filter(|(k, _)| *k != i).all(|(_, v)| *v == 50.);
                assert!(others, "{name}: only it");
                assert!(h.ctx.memory(|m| m.focused()).is_none(), "{name} is not being edited");
            }
        }
    }
}

#[test]
fn a_scrub_stops_at_the_limits_and_escape_takes_it_back() {
    for (i, (name, low, high)) in NAMES
        .iter()
        .zip([
            (None, None),
            (None, None),
            (None, None),
            (None, None),
            (Some(0.), Some(100.)),
            (Some(0.), Some(100.)),
            (Some(0.), None),
            (Some(0.), None),
            (Some(0.), None),
        ])
        .map(|(n, (a, b))| (*n, a, b))
        .enumerate()
    {
        for (dx, limit) in [(-160., low), (160., high)] {
            let mut h = row(true);
            let at = field(&h, name).center();
            pull(&mut h, at, dx, Modifiers::NONE);
            let now = h.state().values[i];
            assert_ne!(now, 50., "{name} live");
            if let Some(limit) = limit {
                assert_eq!(now, limit, "{name}");
            }
            assert_eq!(h.output().platform_output.cursor_icon, CursorIcon::ResizeHorizontal, "{name}, off its box");
            h.key_press(Key::Escape);
            h.step();
            assert!((h.state().values[i] - 50.).abs() < 1e-9, "{name}: {}", h.state().values[i]);
            h.hover_at(at);
            release(&mut h, at, Modifiers::NONE);
            assert!((h.state().values[i] - 50.).abs() < 1e-9, "{name} stays: {}", h.state().values[i]);
        }
    }
}

#[test]
fn a_click_edits_a_number_and_a_drag_in_it_then_selects() {
    for (i, name) in NAMES.iter().enumerate() {
        let mut h = row(true);
        let at = field(&h, name).center();
        h.hover_at(at);
        h.step();
        h.step();
        assert_eq!(h.output().platform_output.cursor_icon, CursorIcon::ResizeHorizontal, "{name}");
        // A slip of the hand of 3 points is a click.
        h.event(button(at, true, Modifiers::NONE));
        h.step();
        h.hover_at(at + vec2(3., 0.));
        h.step();
        release(&mut h, at + vec2(3., 0.), Modifiers::NONE);
        let id = h.ctx.memory(|m| m.focused()).expect("being edited");
        let chosen = |h: &Harness<'_, Row>| egui::TextEdit::load_state(&h.ctx, id).unwrap().cursor.char_range().unwrap().as_sorted_char_range();
        assert!(chosen(&h).start.0 == 0 && chosen(&h).end.0 >= 2, "{name}: all selected");
        assert_eq!(h.output().platform_output.cursor_icon, CursorIcon::Text, "{name}");
        let r = field(&h, name);
        scrub(&mut h, r.left_center() + vec2(2., 0.), 40., Modifiers::NONE);
        assert_eq!(h.state().values[i], 50., "{name}: a drag in it selects");
        h.event(egui::Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
        h.event(egui::Event::Text("61".into()));
        h.step();
        h.key_press(Key::Enter);
        h.step();
        h.step();
        assert!((h.state().values[i] - 61.).abs() < 1e-6, "{name}: {}", h.state().values[i]);
    }
}

#[test]
fn a_disabled_number_does_not_scrub_and_the_arrow_keys_still_step() {
    for name in NAMES {
        let mut h = row(false);
        let at = field(&h, name).center();
        scrub(&mut h, at, 40., Modifiers::NONE);
        assert_eq!(h.state().values, [50.; 9], "{name}");
        assert_ne!(h.output().platform_output.cursor_icon, CursorIcon::ResizeHorizontal);
    }
    let mut h = row(true);
    let at = field(&h, "spin").center();
    scrub(&mut h, at, 0., Modifiers::NONE);
    h.key_press(Key::ArrowUp);
    h.step();
    assert_eq!(h.state().values[6], 51.);
    // Tab goes from box to box.
    let mut h = row(true);
    let at = field(&h, "num").center();
    scrub(&mut h, at, 0., Modifiers::NONE);
    for name in &NAMES[1..5] {
        h.key_press(Key::Tab);
        h.step();
        h.step();
        let focused = h.ctx.memory(|m| m.focused()).unwrap();
        assert!(field(&h, name).contains(h.ctx.read_response(focused).unwrap().rect.center()), "{name}");
    }
}

fn with_shape() -> VectorcraftApp {
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
    app
}
fn width(h: &Harness<'_, VectorcraftApp>) -> f64 {
    let s = &h.state().session;
    s.transform_box(&s.doc().unwrap().selection.objects).unwrap().rect.width().round()
}
fn undo(h: &Harness<'_, VectorcraftApp>) -> usize {
    h.state().session.doc().unwrap().history.undo.len()
}

/// Properties: the art follows the drag, which is one undo step; Escape makes none.
#[test]
fn a_scrub_in_properties_is_one_undo_step() {
    for size in [WIDE, NARROW] {
        let mut h = harness(with_shape(), size, false);
        let before = undo(&h);
        let at = field(&h, "Width").center();
        pull(&mut h, at, 40., Modifiers::NONE);
        assert_eq!(width(&h), 320., "live");
        release(&mut h, at + vec2(40., 0.), Modifiers::NONE);
        assert_eq!((width(&h), undo(&h)), (320., before + 1));
        h.state_mut().run("edit.undo", json!({})).unwrap();
        steps(&mut h, 2);
        assert_eq!((width(&h), undo(&h)), (300., before));
        pull(&mut h, at, 40., Modifiers::NONE);
        h.key_press(Key::Escape);
        steps(&mut h, 1);
        release(&mut h, at + vec2(40., 0.), Modifiers::NONE);
        assert_eq!((width(&h), undo(&h)), (300., before), "Escape");
        assert!(!h.state().session.doc().unwrap().selection.objects.is_empty(), "still selected");
        // The W prefix is inside the field, and the opacity field is on the effects row.
        let r = field(&h, "Width");
        scrub(&mut h, r.left_center() - vec2(10., 0.), 40., Modifiers::NONE);
        assert_eq!(width(&h), 320., "by the letter");
        // A quick drag, over as it starts, is one step too.
        let before = undo(&h);
        scrub(&mut h, r.center(), 8., Modifiers::NONE);
        assert_eq!((width(&h), undo(&h)), (324., before + 1), "quick");
        let opacity = |h: &Harness<'_, VectorcraftApp>| {
            let doc = h.state().session.doc().unwrap();
            doc.doc.node(doc.selection.objects[0]).unwrap().opacity
        };
        let r = h.query_all_by_label("Opacity").next().unwrap().rect();
        scrub(&mut h, r.center(), -40., Modifiers::NONE);
        assert!((f64::from(opacity(&h)) - 0.8).abs() < 1e-6, "by its field: {}", opacity(&h));
    }
}

/// A dialog: Escape takes the drag back and leaves the dialog open.
#[test]
fn numbers_scrub_in_dialogs_and_preferences() {
    let mut h = harness(with_shape(), WIDE, false);
    h.state_mut().run("object.move", json!({})).ok();
    if h.state().ui.dialog.is_none() {
        h.state_mut().run("effect.dialog", json!({"effect": "stylize.dropShadow"})).unwrap();
    }
    steps(&mut h, 5);
    let numbers = |h: &Harness<'_, VectorcraftApp>| h.state().ui.dialog.as_ref().unwrap().fields.clone();
    let boxes: Vec<Rect> = h.query_all_by_role(Role::TextInput).map(|n| n.rect()).collect();
    let focused = h.ctx.memory(|m| m.focused());
    let mut done = 0;
    for r in boxes {
        if focused.and_then(|id| h.ctx.read_response(id)).is_some_and(|f| r.contains(f.rect.center())) {
            continue;
        }
        let before = numbers(&h);
        pull(&mut h, r.center(), 20., Modifiers::NONE);
        let live = numbers(&h);
        if live == before {
            // Not a number, or disabled.
            release(&mut h, r.center() + vec2(20., 0.), Modifiers::NONE);
            continue;
        }
        h.key_press(Key::Escape);
        steps(&mut h, 1);
        release(&mut h, r.center() + vec2(20., 0.), Modifiers::NONE);
        assert!(h.state().ui.dialog.is_some(), "the dialog stays");
        assert_eq!(numbers(&h), before, "taken back");
        done += 1;
    }
    assert!(done > 2, "the numbers of the dialog were scrubbed");
    escape(&mut h);

    h.state_mut().run("edit.preferences", json!({})).unwrap();
    steps(&mut h, 5);
    let before = numbers(&h);
    let r = h.query_all_by_role(Role::TextInput).map(|n| n.rect()).find(|r| super::tests_frame::popups(&h).iter().any(|p| p.contains_rect(*r)));
    let r = r.expect("a number in Preferences");
    pull(&mut h, r.center(), 20., Modifiers::NONE);
    assert_ne!(numbers(&h), before);
    h.key_press(Key::Escape);
    steps(&mut h, 1);
    release(&mut h, r.center() + vec2(20., 0.), Modifiers::NONE);
    assert_eq!(numbers(&h), before, "Preferences stay open");
}

/// A 3D dialog's numbers are egui `DragValue`s: they scrub, step back and edit as the others do.
#[test]
fn drag_values_scrub_as_the_other_fields() {
    let mut h = harness(with_shape(), WIDE, false);
    h.state_mut().run("effect.dialog", json!({"effect": "threeD.revolve", "item": null})).unwrap();
    steps(&mut h, 5);
    let fields = |h: &Harness<'_, VectorcraftApp>| h.state().ui.dialog.as_ref().unwrap().fields.clone();
    let start = fields(&h);
    let boxes: Vec<Rect> = h.query_all_by_role(Role::SpinButton).map(|n| n.rect()).collect();
    let mut done = 0;
    for r in boxes {
        h.hover_at(r.center());
        steps(&mut h, 2);
        if h.output().platform_output.cursor_icon != CursorIcon::ResizeHorizontal {
            // Scrolled out of sight.
            continue;
        }
        pull(&mut h, r.center(), -20., Modifiers::NONE);
        if fields(&h) == start {
            release(&mut h, r.center() - vec2(20., 0.), Modifiers::NONE);
            pull(&mut h, r.center(), 20., Modifiers::NONE);
        }
        assert_ne!(fields(&h), start, "{r:?}");
        h.key_press(Key::Escape);
        steps(&mut h, 1);
        release(&mut h, r.center(), Modifiers::NONE);
        assert_eq!(fields(&h), start, "taken back");
        done += 1;
    }
    assert!(done > 2, "{done}");
    let r = h.query_all_by_role(Role::SpinButton).next().unwrap().rect();
    super::tests_frame::click_at(&mut h, r.center());
    h.event(egui::Event::Text("33".into()));
    steps(&mut h, 1);
    // (Enter would be the dialog's OK too.)
    h.key_press(Key::Tab);
    steps(&mut h, 2);
    let now = fields(&h);
    assert!(now.iter().any(|(k, v)| v.as_f64() == Some(33.) && start.get(k) != Some(v)), "typed: {now:?}");
}

/// The Control bar's numbers, and Graph Data's whole ones.
#[test]
fn numbers_scrub_in_the_control_bar_and_graph_data() {
    let mut h = harness(with_shape(), WIDE, false);
    h.state_mut().run("window.control", json!({})).unwrap();
    steps(&mut h, 4);
    let bar = h.ctx.read_response(egui::Id::unique("lite-control-bar")).unwrap().rect;
    let boxes: Vec<Rect> = h.query_all_by_role(Role::TextInput).map(|n| n.rect()).filter(|r| bar.contains_rect(*r)).collect();
    assert!(!boxes.is_empty());
    let before = undo(&h);
    scrub(&mut h, boxes[0].center(), 20., Modifiers::NONE);
    assert_eq!(undo(&h), before + 1);

    let mut h = harness(app(), WIDE, false);
    h.state_mut().run("graph.create", json!({"type": "column", "x": 0, "y": 0, "width": 200, "height": 150, "csv": "a,b\n1,2"})).unwrap();
    crate::menus::invoke(h.state_mut(), "graph.setData", json!({}));
    steps(&mut h, 4);
    let of = |h: &Harness<'_, VectorcraftApp>| h.state().ui.dialog.as_ref().unwrap().fields["width"].clone();
    let r = h.query_all_by_role(Role::SpinButton).last().unwrap().rect();
    assert_eq!(of(&h), 7);
    scrub(&mut h, r.center(), 10., Modifiers::NONE);
    assert_eq!(of(&h), 12);
    scrub(&mut h, r.center(), 100., Modifiers::NONE);
    assert_eq!(of(&h), 20, "its limit");
}
