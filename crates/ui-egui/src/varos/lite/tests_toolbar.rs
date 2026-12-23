//! The tool strip's right-click menu and edit mode.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::tests_frame::{
    NARROW, WIDE, app, click, click_at, escape, glow, harness, layout, objects, on_screen, pills, place, popups, set_layout, steps,
};
use super::{Layout, strip_rect, toolbar};
use crate::VectorcraftApp;
use egui::{Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;

type App = Harness<'static, VectorcraftApp>;
const TOOLS: [&str; 5] = ["Selection Tool", "Artboard Tool", "Rectangle Tool", "Type Tool", "Hand Tool"];

pub(super) fn right_click(h: &mut App, at: Pos2) {
    h.hover_at(at);
    steps(h, 1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        steps(h, 2);
    }
}
fn tools(h: &App) -> Vec<Rect> {
    TOOLS.iter().map(|t| h.get_by_label_contains(t).rect()).collect()
}
fn canvas(h: &App) -> Rect {
    h.state().canvas_rect.unwrap()
}
/// The strip and the zoom controls, not in edit mode.
fn strips(h: &App) -> (Rect, Rect) {
    let (area, l) = (canvas(h), layout(h));
    (strip_rect(area, &l, false).0, strip_rect(area, &l, true).0)
}
fn bar(h: &App) -> Rect {
    toolbar::bar(&h.ctx, canvas(h), &layout(h)).rect
}
pub(super) fn edit(h: &mut App) {
    toolbar::start(&h.ctx);
    steps(h, 3);
    assert!(toolbar::editing(&h.ctx));
}
/// Take the grip to `to`, without letting go.
pub(super) fn carry(h: &mut App, to: Pos2) {
    let from = h.get_by_label("Move toolbar").rect().center();
    h.hover_at(from);
    steps(h, 1);
    h.drag_at(from);
    steps(h, 1);
    for part in [0.2, 0.6, 1.] {
        h.hover_at(from.lerp(to, part));
        steps(h, 1);
    }
    steps(h, 2);
    assert!(toolbar::held(&h.ctx));
}
fn drag(h: &mut App, to: Pos2) {
    carry(h, to);
    h.drop_at(to);
    steps(h, 4);
}
/// Clear of the canvas's edges and the zoom controls.
fn clear(h: &App, what: &str) {
    let (strip, zoom) = strips(h);
    for r in [strip, bar(h)] {
        assert!(canvas(h).shrink(7.9).contains_rect(r), "{what}: {r:?} in {:?}", canvas(h));
        assert!(!r.intersects(zoom), "{what}: {r:?} on {zoom:?}");
    }
}

#[test]
fn a_right_click_opens_the_strips_menu() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        // Between the last tool and the end; a button with one tool.
        let empty = strips(&h).0.right_center() - vec2(4., 0.);
        let place_tool = h.get_by_label_contains("Hand Tool").rect().center() - vec2(tools(&h)[1].width() + 3., 0.);
        for at in [empty, place_tool] {
            right_click(&mut h, at);
            on_screen(&h, "menu", 1);
            for row in ["Edit toolbar", "Bottom", "Left", "Right", "Reset position"] {
                assert!(h.query_by_label(row).is_some(), "{row}");
            }
            assert!(h.query_by_label("Star Tool").is_none());
            escape(&mut h);
            on_screen(&h, "menu", 0);
        }
        // Its own tools first on a button with several; the hold and the corner mark open only them.
        let at = tools(&h)[2].center();
        right_click(&mut h, at);
        on_screen(&h, "menu", 1);
        assert!(h.get_by_label("Star Tool").rect().bottom() < h.get_by_label("Edit toolbar").rect().top());
        escape(&mut h);
        let mark = tools(&h)[2].right_bottom() - vec2(3., 3.);
        click_at(&mut h, mark);
        assert!(h.query_by_label("Star Tool").is_some() && h.query_by_label("Edit toolbar").is_none());
        escape(&mut h);
        // The rows act, as Preferences does.
        for (name, edge) in [("Left", 3), ("Right", 1), ("Bottom", 2), ("Left", 3), ("Reset position", 2)] {
            let at = tools(&h)[2].center();
            right_click(&mut h, at);
            click(&mut h, name);
            on_screen(&h, name, 0);
            assert_eq!((layout(&h).edge, layout(&h).free), (edge, None), "{name}");
            clear(&h, name);
        }
        let at = tools(&h)[2].center();
        right_click(&mut h, at);
        click(&mut h, "Edit toolbar");
        assert!(toolbar::editing(&h.ctx));
        on_screen(&h, "gone", 0);
        assert_eq!(h.state().session.tool_id(), "selection");
    }
}

#[test]
fn edit_mode_opens_and_closes_without_moving_the_tools() {
    for size in [WIDE, NARROW] {
        for edge in [1, 2, 3] {
            let mut h = harness(app(), size, false);
            set_layout(&mut h, Layout { edge, ..Default::default() });
            let before = tools(&h);
            for way in 0..4 {
                edit(&mut h);
                clear(&h, "editing");
                assert!(h.query_by_label("Move toolbar").is_some() && h.query_by_label("Done").is_some());
                if size == WIDE {
                    for (a, b) in tools(&h).iter().zip(&before) {
                        assert!(a.center().distance(b.center()) < 0.6, "{edge}: a tool moved: {b:?} to {a:?}");
                    }
                }
                match way {
                    0 => click(&mut h, "Done"),
                    1 => escape(&mut h),
                    2 => click(&mut h, "Menu"),
                    _ => {
                        // Nothing is drawn by the press that ends it.
                        h.state_mut().run("tool.select", json!({"tool": "rectangle"})).unwrap();
                        let from = canvas(&h).center_top() + vec2(0., 90.);
                        h.hover_at(from);
                        steps(&mut h, 1);
                        h.drag_at(from);
                        steps(&mut h, 1);
                        h.hover_at(from + vec2(90., 70.));
                        steps(&mut h, 2);
                        h.drop_at(from + vec2(90., 70.));
                        steps(&mut h, 3);
                        assert_eq!(objects(&h), 0, "nothing drawn");
                    }
                }
                assert!(!toolbar::editing(&h.ctx), "way {way} out");
                escape(&mut h);
                assert_eq!(tools(&h), before);
                assert_eq!(layout(&h).edge, edge);
            }
        }
    }
}

#[test]
fn tools_do_nothing_in_edit_mode() {
    let mut h = harness(app(), WIDE, false);
    edit(&mut h);
    for r in tools(&h) {
        click_at(&mut h, r.center());
        h.drag_at(r.center());
        steps(&mut h, 4);
        h.drop_at(r.center());
        steps(&mut h, 2);
        assert_eq!(h.state().session.tool_id(), "selection");
        on_screen(&h, "no flyout", 0);
        assert!(toolbar::editing(&h.ctx));
    }
    // The menu is there: a dock chosen in it moves the strip.
    let at = tools(&h)[2].center();
    right_click(&mut h, at);
    assert!(h.query_by_label("Star Tool").is_none());
    click(&mut h, "Left");
    assert!(layout(&h).edge == 3);
}

#[test]
fn the_grip_takes_the_strip_to_an_edge_or_anywhere() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        let area = canvas(&h);
        edit(&mut h);
        for (edge, name, to) in [
            (3, "Dock left", area.left_center() + vec2(10., 0.)),
            (1, "Dock right", area.right_center() - vec2(20., 60.)),
            (2, "Dock bottom", area.center_bottom() - vec2(0., 15.)),
            (3, "Dock left", area.left_center() + vec2(20., -90.)),
        ] {
            carry(&mut h, to);
            assert_eq!(pills(&h), [name], "{size:?}");
            let zone = glow(&h).0;
            assert!(layout(&h).edge != edge, "not yet");
            h.drop_at(to);
            steps(&mut h, 4);
            assert_eq!((layout(&h).edge, layout(&h).free), (edge, None), "{name}");
            let at = strips(&h).0.expand(4.);
            assert!(at.min.distance(zone.min) + at.max.distance(zone.max) < 0.1, "{name}: where the highlight was: {at:?} {zone:?}");
            assert!(pills(&h).is_empty() && toolbar::editing(&h.ctx));
            clear(&h, name);
        }
        // Free: upright, as at the left.
        let to = area.center();
        carry(&mut h, to);
        assert!(pills(&h).is_empty(), "no dock there");
        let shown = tools(&h);
        h.drop_at(to);
        steps(&mut h, 4);
        let free = layout(&h).free.expect("free");
        assert!(free.iter().all(|v| (0.0..=1.).contains(v)));
        for (a, b) in tools(&h).iter().zip(&shown) {
            assert!(a.center().distance(b.center()) < 1., "stays where it was let go");
        }
        escape(&mut h);
        assert!(strips(&h).0.height() > strips(&h).0.width());
        clear(&h, "free");
        // On its side again after the bottom.
        edit(&mut h);
        drag(&mut h, area.center_bottom() - vec2(0., 10.));
        drag(&mut h, area.center() - vec2(60., 0.));
        assert!(layout(&h).free.is_some() && strips(&h).0.width() > strips(&h).0.height());
        // Dropped anywhere it stays inside, off the zoom controls and the Control bar.
        h.state_mut().run("window.control", json!({})).unwrap();
        steps(&mut h, 4);
        for (edge, corner) in [(2, 3), (3, 3), (2, 0), (1, 1)] {
            for to in [
                area.left_top() + vec2(50., 45.),
                area.right_top() + vec2(-50., 60.),
                area.right_bottom() - vec2(50., 50.),
                area.left_bottom() + vec2(50., -50.),
                area.right_top() - vec2(0., 200.) - vec2(60., 0.),
            ] {
                set_layout(&mut h, Layout { edge, corner, free: Some([0.4, 0.4]), ..Default::default() });
                if !toolbar::editing(&h.ctx) {
                    edit(&mut h);
                }
                drag(&mut h, to);
                assert!(layout(&h).free.is_some(), "{to:?} in {:?}", canvas(&h));
                clear(&h, "a corner");
                escape(&mut h);
                clear(&h, "a corner, done");
            }
        }
    }
}

#[test]
fn escape_puts_a_held_strip_back() {
    for free in [None, Some([0.3, 0.6])] {
        let mut h = harness(app(), WIDE, false);
        set_layout(&mut h, Layout { free, ..Default::default() });
        edit(&mut h);
        let (at, start) = (bar(&h), layout(&h));
        let middle = canvas(&h).center();
        carry(&mut h, middle);
        assert_ne!(bar(&h), at);
        escape(&mut h);
        assert!(toolbar::editing(&h.ctx) && layout(&h) == start && bar(&h) == at);
        h.drop_at(middle);
        steps(&mut h, 3);
        assert!(layout(&h) == start && pills(&h).is_empty());
        if toolbar::editing(&h.ctx) {
            escape(&mut h);
        }
        assert!(!toolbar::editing(&h.ctx));
        // A press on the grip that goes nowhere changes nothing.
        edit(&mut h);
        let grip = h.get_by_label("Move toolbar").rect().center();
        click_at(&mut h, grip);
        assert!(layout(&h) == start);
    }
}

#[test]
fn a_free_place_is_kept_and_follows_the_window() {
    let saved = Layout { edge: 3, free: Some([0.75, 0.25]), ..Default::default() };
    assert!(Layout::decode(&serde_json::to_vec(&saved).unwrap()).unwrap() == saved);
    // A file of the version before has none.
    let mut old = serde_json::to_value(Layout::default()).unwrap();
    old.as_object_mut().unwrap().remove("free");
    assert!(Layout::decode(&serde_json::to_vec(&old).unwrap()).unwrap() == Layout::default());
    for edge in [2, 3] {
        for free in [[0., 0.], [1., 0.], [0., 1.], [1., 1.], [0.5, 0.5], [-4., f32::NAN], [9., 0.2]] {
            for size in [WIDE, NARROW] {
                let mut h = harness(app(), size, false);
                set_layout(&mut h, Layout { edge, free: Some(free), ..Default::default() });
                clear(&h, "kept");
                // The menus open on screen, off the strip's button.
                for tool in TOOLS {
                    let r = h.get_by_label_contains(tool).rect();
                    right_click(&mut h, r.center());
                    on_screen(&h, tool, 1);
                    assert!(!popups(&h)[0].intersects(r), "{edge} {free:?} {size:?}: {:?} on {r:?}", popups(&h)[0]);
                    escape(&mut h);
                }
            }
        }
    }
}

#[test]
fn preferences_call_a_free_strip_custom_and_dock_it() {
    let mut h = harness(app(), WIDE, false);
    let free = Layout { free: Some([0.4, 0.3]), ..Default::default() };
    let at = |h: &App| crate::prefs_dialog::current_fields(h.state())[super::PREF_KEY].clone();
    assert!(super::edges(&at(&h)).iter().all(|(_, name)| *name != "Custom"));
    set_layout(&mut h, free.clone());
    assert_eq!(at(&h), "custom");
    assert!(super::edges(&at(&h)).iter().any(|(_, name)| *name == "Custom"));
    for (value, edge) in [(None, None), (Some("bottom"), Some(2)), (Some("left"), Some(3))] {
        set_layout(&mut h, free.clone());
        h.state_mut().run("edit.preferences", json!({})).unwrap();
        if let Some(value) = value {
            h.state_mut().ui.dialog.as_mut().unwrap().fields.insert(super::PREF_KEY.into(), json!(value));
        }
        crate::varos::preferences::confirm(h.state_mut()).unwrap();
        steps(&mut h, 3);
        match edge {
            None => assert!(layout(&h).free == free.free, "applied as it is"),
            Some(edge) => assert_eq!((layout(&h).edge, layout(&h).free), (edge, None)),
        }
        assert_eq!(at(&h), value.unwrap_or("custom"));
    }
    // The top bar's Layout menu.
    set_layout(&mut h, free);
    for label in ["Menu", "Layout", "Toolbar position", "Bottom"] {
        click(&mut h, label);
    }
    assert_eq!((layout(&h).edge, layout(&h).free), (2, None));
    let _ = place(&h, "canvas");
}
