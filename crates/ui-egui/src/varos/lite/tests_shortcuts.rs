//! Keyboard shortcuts in Lite over the whole app: they still run after every kind of click.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::tests_fields::pull;
use super::tests_frame::{WIDE, app, click, click_at, escape, harness, layout, steps};
use crate::VectorcraftApp;
use egui::{Event, Key, Modifiers, Pos2, Rect, Role, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;

type App = Harness<'static, VectorcraftApp>;
const CMD: Modifiers = Modifiers { alt: false, ctrl: false, shift: false, mac_cmd: true, command: true };

/// What a key types with the layout: the "Arabic - PC" one, or US.
fn typed(key: Key, arabic: bool) -> Option<&'static str> {
    Some(match (key, arabic) {
        (Key::V, true) => "ر",
        (Key::P, true) => "ح",
        (Key::T, true) => "ف",
        (Key::B, true) => "لا",
        (Key::M, true) => "ة",
        (Key::V, false) => "v",
        (Key::P, false) => "p",
        (Key::T, false) => "t",
        (Key::B, false) => "b",
        (Key::M, false) => "m",
        _ => return None,
    })
}
/// The events egui-winit makes of a press of `key` and its release.
fn press(h: &mut App, key: Key, modifiers: Modifiers, arabic: bool) {
    // In one frame, as winit's one key event gives them (`Harness::event` runs a frame for each).
    let events = &mut h.input_mut().events;
    events.push(Event::ModifiersChanged(modifiers));
    events.push(Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers });
    if !modifiers.any()
        && let Some(text) = typed(key, arabic)
    {
        events.push(Event::Text(text.into()));
    }
    steps(h, 1);
    h.event(Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers });
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    steps(h, 2);
}
fn count(h: &App) -> usize {
    h.state().session.active().map_or(0, |d| d.doc.layers.iter().map(|l| l.children().map_or(0, |c| c.len())).sum())
}
fn left(h: &App) -> f64 {
    let s = &h.state().session;
    s.transform_box(&s.active().unwrap().selection.objects).map_or(f64::NAN, |b| b.rect.x0)
}
fn drawn() -> VectorcraftApp {
    let mut app = app();
    app.ui.control_bar = true;
    app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
    app
}
/// The shortcuts that do not work now.
fn dead(h: &mut App, arabic: bool) -> Vec<&'static str> {
    let mut dead = vec![];
    let mut check = |ok: bool, what| {
        if !ok {
            dead.push(what);
        }
    };
    for (key, tool, name) in [(Key::P, "pen", "P"), (Key::M, "rectangle", "M"), (Key::B, "paintbrush", "B"), (Key::V, "selection", "V")] {
        press(h, key, Modifiers::NONE, arabic);
        check(h.state().session.tool_id() == tool, name);
    }
    if h.state().session.tool_id() != "selection" {
        h.state_mut().select_tool("selection");
    }
    let empty = |h: &App| h.state().session.active().is_none_or(|d| d.selection.objects.is_empty());
    // Something to act on, whatever the scene did to the art.
    h.state_mut().run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
    h.state_mut().run("select.none", json!({})).unwrap();
    press(h, Key::A, CMD, arabic);
    check(!empty(h), "Cmd+A");
    if empty(h) {
        h.state_mut().run("select.all", json!({})).unwrap();
    }
    let x = left(h);
    press(h, Key::ArrowRight, Modifiers::NONE, arabic);
    check((left(h) - x - 1.).abs() < 1e-6, "Right");
    press(h, Key::Z, CMD, arabic);
    check((left(h) - x).abs() < 1e-6, "Cmd+Z");
    let undo = |h: &App| h.state().session.active().unwrap().history.undo.last().map(|u| u.label.clone());
    press(h, Key::G, CMD, arabic);
    check(undo(h).is_some_and(|l| l == "Group"), "Cmd+G");
    let n = count(h);
    // The Mac's delete key.
    press(h, Key::Backspace, Modifiers::NONE, arabic);
    let gone = count(h) < n || empty(h);
    check(gone, "Delete");
    if gone {
        h.state_mut().run("edit.undo", json!({})).unwrap();
    }
    h.event(Event::Copy);
    let copies = h.state().run_count;
    steps(h, 2);
    check(h.state().run_count > copies, "Cmd+C");
    dead
}
fn empty_canvas(h: &App) -> Pos2 {
    // Not under the picker, a float or a dialog.
    let c = h.state().canvas_rect.unwrap();
    let free = |p: &Pos2| h.ctx.layer_id_at(*p).is_none_or(|l| l.order == egui::Order::Background);
    let mut spots = (0..10).flat_map(|y| (0..14).map(move |x| c.left_top() + vec2(90. + 60. * x as f32, 60. + 60. * y as f32)));
    spots.find(|p| c.shrink(20.).contains(*p) && free(p)).unwrap()
}
fn release(h: &mut App, at: Pos2) {
    h.drop_at(at);
    steps(h, 3);
}
fn texts(h: &App) -> Vec<Rect> {
    h.query_all_by_role(Role::TextInput).map(|n| n.rect()).collect()
}
fn bar_number(h: &App) -> Pos2 {
    let bar = h.ctx.read_response(egui::Id::unique("lite-control-bar")).unwrap().rect;
    texts(h).into_iter().find(|r| bar.contains_rect(*r)).unwrap().center()
}
/// The Width field of Properties (the Control bar has one too).
fn width(h: &App) -> Pos2 {
    let bar = h.ctx.read_response(egui::Id::unique("lite-control-bar")).unwrap().rect;
    h.query_all_by_label("Width").map(|n| n.rect()).find(|r| !bar.intersects(*r)).unwrap().center()
}
/// The shapes' button of the tool strip.
fn shapes(h: &App) -> Rect {
    ["Rectangle Tool", "Star Tool"].iter().find_map(|l| h.query_all_by_label_contains(l).next()).unwrap().rect()
}
/// The Selection tool's button.
fn select(h: &App) -> Rect {
    let named = |n: &egui_kittest::Node<'_>| egui_kittest::kittest::NodeT::accesskit_node(n).label().unwrap_or_default().contains("Selection Tool");
    h.query_all_by_role(Role::Button).find(named).unwrap().rect()
}
/// A click on empty canvas with the Selection tool.
fn click_canvas(h: &mut App) {
    if h.state().session.tool_id() != "selection" {
        h.state_mut().select_tool("selection");
    }
    let at = empty_canvas(h);
    click_at(h, at);
}
/// What may hold the keyboard, for a failure's message.
fn gates(h: &App) -> String {
    let s = h.state();
    let (busy, text) = (s.session.tool_busy(), s.session.tool_wants_text());
    format!("focus {:?}, busy {busy}, text {text}, screen {}, status {:?}", h.ctx.memory(|m| m.focused()), s.ui.screen_mode, s.ui.status)
}
type Do = fn(&mut App);
const SCENES: &[(&str, Do)] = &[
    ("fresh", |_| {}),
    ("number, Enter", |h| {
        let at = bar_number(h);
        click_at(h, at);
        h.key_press(Key::Enter);
        steps(h, 3);
    }),
    ("number typed, Enter", |h| {
        let at = width(h);
        click_at(h, at);
        h.event(Event::Text("250".into()));
        steps(h, 1);
        h.key_press(Key::Enter);
        steps(h, 3);
    }),
    ("number, Escape", |h| {
        let at = width(h);
        click_at(h, at);
        escape(h);
    }),
    ("scrub", |h| {
        let at = width(h);
        pull(h, at, 40., Modifiers::NONE);
        release(h, at + vec2(40., 0.));
    }),
    ("scrub in the bar", |h| {
        let at = bar_number(h);
        pull(h, at, 40., Modifiers::NONE);
        release(h, at + vec2(40., 0.));
    }),
    ("scrub, pointer gone", |h| {
        let at = width(h);
        pull(h, at, 40., Modifiers::NONE);
        h.event(Event::PointerGone);
        steps(h, 2);
        release(h, at + vec2(4000., 0.));
    }),
    ("scrub, field gone", |h| {
        let at = width(h);
        pull(h, at, 40., Modifiers::NONE);
        h.state_mut().run("select.none", json!({})).unwrap();
        steps(h, 2);
        release(h, at + vec2(40., 0.));
    }),
    ("scrub, window left", |h| {
        let at = width(h);
        pull(h, at, 40., Modifiers::NONE);
        h.event(Event::WindowFocused(false));
        h.input_mut().focused = false;
        steps(h, 2);
        h.input_mut().focused = true;
        h.event(Event::WindowFocused(true));
        steps(h, 2);
        release(h, at + vec2(40., 0.));
    }),
    ("menu", |h| {
        click(h, "Menu");
        escape(h);
    }),
    ("menu, clicked away", |h| {
        click(h, "Menu");
        click(h, "Menu");
    }),
    ("panels list, Escape", |h| {
        click(h, "Panels");
        escape(h);
    }),
    ("panels list, button", |h| {
        click(h, "Panels");
        click(h, "Panels");
    }),
    ("panels list, chosen", |h| {
        click(h, "Panels");
        let r = h.get_all_by_label("Align").last().unwrap().rect();
        click_at(h, r.center());
    }),
    ("flyout", |h| {
        let r = shapes(h);
        click_at(h, r.right_bottom() - vec2(3., 3.));
        escape(h);
    }),
    ("flyout, chosen", |h| {
        let r = shapes(h);
        click_at(h, r.right_bottom() - vec2(3., 3.));
        let r = h.get_all_by_label("Star Tool").last().unwrap().rect();
        click_at(h, r.center());
    }),
    ("strip button", |h| {
        let r = shapes(h);
        click_at(h, r.center());
    }),
    ("zoom button", |h| click(h, "Zoom in")),
    ("picker, Escape", |h| {
        let r = h.get_all_by_label("Fill").next().unwrap().rect();
        click_at(h, r.center());
        escape(h);
    }),
    ("picker, open", |h| {
        let r = h.get_all_by_label("Fill").next().unwrap().rect();
        click_at(h, r.center());
        assert!(h.state().ui.varos_picker_anchor.is_some());
    }),
    ("preferences", |h| {
        h.state_mut().run("edit.preferences", json!({})).unwrap();
        steps(h, 5);
        escape(h);
        assert!(h.state().ui.dialog.is_none());
    }),
    ("preferences, open", |h| {
        h.state_mut().run("edit.preferences", json!({})).unwrap();
        steps(h, 5);
    }),
    ("float", |h| {
        h.state_mut().run("window.panel", json!({"panel": "align"})).unwrap();
        steps(h, 5);
    }),
    ("float dragged and docked", |h| {
        h.state_mut().run("window.panel", json!({"panel": "align"})).unwrap();
        steps(h, 5);
        // Docked by an earlier scene of the session.
        if serde_json::to_value(&layout(h).boxes).unwrap()["floats"].as_array().unwrap().is_empty() {
            return;
        }
        let r = super::tests_frame::place(h, "float:align");
        let full = super::tests_frame::place(h, "full");
        let from = egui::pos2(r.right() - 75., r.top() + 12.);
        let to = full.left_center() + vec2(20., 0.);
        h.hover_at(from);
        steps(h, 1);
        h.drag_at(from);
        steps(h, 1);
        for k in [0.1, 0.4, 0.8, 1.] {
            h.hover_at(from.lerp(to, k));
            steps(h, 1);
        }
        release(h, to);
        assert!(layout(h).boxes.has("align"));
    }),
    ("command search", |h| {
        h.state_mut().run("help.commandPalette", json!({})).unwrap();
        steps(h, 3);
        assert!(h.state().ui.palette_open);
        escape(h);
    }),
    ("focus mode twice", |h| {
        h.key_press(Key::Tab);
        steps(h, 3);
        h.key_press(Key::Tab);
        steps(h, 3);
    }),
    ("home and back", |h| {
        click(h, "Home");
        click(h, "Home");
    }),
    ("quick canvas", |h| {
        click(h, "New canvas");
        click(h, "Quick canvas");
        h.state_mut().run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
        steps(h, 2);
    }),
    ("quick canvas from Home", |h| {
        click(h, "Home");
        click(h, "New canvas");
        click(h, "Quick canvas");
        h.state_mut().run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
        steps(h, 2);
    }),
    ("size from Home", |h| {
        click(h, "Home");
        click(h, "Social Story 1080×1920");
        h.state_mut().run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
        steps(h, 2);
    }),
    ("tab dragged", |h| {
        let id = egui::Id::unique(("lite-tab", h.state().session.active().unwrap().uid));
        let at = h.ctx.read_response(id).unwrap().rect.center() - vec2(20., 0.);
        pull(h, at, 30., Modifiers::NONE);
        release(h, at + vec2(30., 0.));
    }),
    ("tab dragged out", |h| {
        let id = egui::Id::unique(("lite-tab", h.state().session.active().unwrap().uid));
        let at = h.ctx.read_response(id).unwrap().rect.center() - vec2(20., 0.);
        pull(h, at, 30., Modifiers::NONE);
        h.event(Event::PointerGone);
        steps(h, 3);
        release(h, at + vec2(30., -100.));
    }),
];

/// After each scene, with and without a click on the canvas, and with an Arabic layout.
#[test]
fn shortcuts_run_after_every_scene() {
    let mut bad = vec![];
    for (name, scene) in SCENES {
        for (arabic, canvas) in [(false, false), (false, true), (true, false)] {
            let mut h = harness(drawn(), WIDE, false);
            scene(&mut h);
            if canvas {
                click_canvas(&mut h);
            }
            let dead = dead(&mut h, arabic);
            if !dead.is_empty() {
                bad.push(format!("{name}, arabic {arabic}, canvas {canvas}: {dead:?} {}", gates(&h)));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
/// One long session: the scenes one after another, in several orders, with artboards deleted.
#[test]
fn shortcuts_run_through_a_long_session() {
    let mut bad = vec![];
    for seed in 0..6usize {
        let mut h = harness(drawn(), WIDE, false);
        let mut trail: Vec<&str> = vec![];
        for k in 0..SCENES.len() * 2 {
            let (name, scene) = SCENES[(k * [1, 5, 7, 11, 13, 17][seed] + seed * 3) % SCENES.len()];
            if name.ends_with("open") {
                continue;
            }
            trail.push(name);
            if h.state().session.active().is_none_or(|d| d.selection.objects.is_empty()) {
                h.state_mut().run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
                steps(&mut h, 2);
            }
            if k % 9 == 4 {
                let n = h.state().session.active().unwrap().doc.artboards.len();
                if n > 0 {
                    h.state_mut().run("artboard.delete", json!({"indices": (0..n).collect::<Vec<_>>()})).unwrap();
                    steps(&mut h, 2);
                }
            }
            scene(&mut h);
            let dead = dead(&mut h, false);
            if !dead.is_empty() {
                let last = &trail[trail.len().saturating_sub(4)..];
                bad.push(format!("seed {seed} step {k} {last:?}: {dead:?} {}", gates(&h)));
                break;
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
/// Tab from a field, `n` times, then the canvas is clicked as anyone would.
#[test]
fn shortcuts_run_after_tab_moved_the_focus() {
    let (mut bad, mut reached) = (vec![], false);
    for n in (1..90).step_by(3) {
        let mut h = harness(drawn(), WIDE, false);
        let at = width(&h);
        click_at(&mut h, at);
        for _ in 0..n {
            press(&mut h, Key::Tab, Modifiers::NONE, false);
        }
        reached |= h.ctx.memory(|m| m.has_focus(egui::Id::unique("canvas")));
        click_canvas(&mut h);
        let dead = dead(&mut h, false);
        if !dead.is_empty() {
            bad.push(format!("{n} tabs: {dead:?} {}", gates(&h)));
        }
    }
    assert!(reached, "Tab went as far as the canvas");
    assert!(bad.is_empty(), "{bad:#?}");
}
/// A press at `at` dragged by `by`, still held.
fn hold(h: &mut App, at: Pos2, by: egui::Vec2) {
    h.hover_at(at);
    steps(h, 1);
    h.drag_at(at);
    steps(h, 1);
    for k in [0.3, 0.7, 1.] {
        h.hover_at(at + by * k);
        steps(h, 1);
    }
}
fn tab(h: &App) -> Pos2 {
    let id = egui::Id::unique(("lite-tab", h.state().session.active().unwrap().uid));
    h.ctx.read_response(id).unwrap().rect.center() - vec2(20., 0.)
}
type Cut = (&'static str, fn(&mut App, Pos2));
/// What may come in the middle of a drag, and how the button goes up after it.
const CUTS: &[Cut] = &[
    ("released", |h, p| release(h, p)),
    ("pointer gone, no release", |h, _| {
        h.event(Event::PointerGone);
        steps(h, 3);
    }),
    ("window left, no release", |h, _| {
        h.event(Event::WindowFocused(false));
        h.input_mut().focused = false;
        steps(h, 3);
        h.input_mut().focused = true;
        h.event(Event::WindowFocused(true));
        steps(h, 3);
    }),
    ("Escape", |h, p| {
        h.key_press(Key::Escape);
        steps(h, 2);
        release(h, p);
    }),
    ("undo", |h, p| {
        h.state_mut().run("edit.undo", json!({})).ok();
        steps(h, 2);
        release(h, p);
    }),
    ("panels hidden and shown", |h, p| {
        h.state_mut().run("window.dock", json!({})).unwrap();
        steps(h, 3);
        release(h, p);
        h.state_mut().run("window.dock", json!({})).unwrap();
        steps(h, 3);
    }),
    ("presentation", |h, p| {
        h.state_mut().ui.screen_mode = 3;
        steps(h, 3);
        release(h, p);
        h.key_press(Key::Escape);
        steps(h, 3);
        h.state_mut().ui.screen_mode = 0;
        steps(h, 2);
    }),
    ("a new canvas", |h, p| {
        h.state_mut().run("file.newBoard", json!({})).unwrap();
        steps(h, 3);
        release(h, p);
        h.state_mut().run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
        steps(h, 2);
    }),
    ("artboards deleted", |h, p| {
        h.state_mut().run("artboard.delete", json!({"indices": [0]})).ok();
        steps(h, 3);
        release(h, p);
    }),
    ("Preferences", |h, p| {
        h.state_mut().run("edit.preferences", json!({})).unwrap();
        steps(h, 5);
        release(h, p);
        escape(h);
        h.state_mut().ui.dialog = None;
        steps(h, 2);
    }),
];
fn end_is_lost(cut: &str) -> bool {
    cut.ends_with("no release")
}
#[test]
fn shortcuts_run_after_an_interrupted_drag() {
    let mut bad = vec![];
    let tools =
        ["selection", "directSelection", "pen", "type", "rectangle", "paintbrush", "artboard", "gradient", "hand", "zoom", "eraser", "rotate"];
    for (name, tool) in ["tab", "scrub", "title"].map(|n| (n, false)).into_iter().chain(tools.map(|t| (t, true))) {
        for (cut, end) in CUTS {
            let mut h = harness(drawn(), WIDE, false);
            let (at, by) = match (tool, name) {
                (true, _) => {
                    h.state_mut().select_tool(name);
                    steps(&mut h, 2);
                    (empty_canvas(&h), vec2(90., 60.))
                }
                (_, "tab") => (tab(&h), vec2(30., 0.)),
                (_, "scrub") => (width(&h), vec2(40., 0.)),
                _ => {
                    let r = super::tests_frame::place(&h, "properties");
                    (egui::pos2(r.right() - 75., r.top() + 12.), vec2(-500., 60.))
                }
            };
            hold(&mut h, at, by);
            end(&mut h, at + by);
            // Back to work: the Selection tool is clicked, and a dialog the tool opened closes.
            let button = select(&h);
            click_at(&mut h, button.center());
            h.state_mut().ui.dialog = None;
            steps(&mut h, 2);
            click_canvas(&mut h);
            // A drag whose release never came is still open in the document: one Cmd+Z ends it.
            let open = |h: &App| h.state().session.active().unwrap().interaction.is_some();
            if open(&h) {
                assert!(end_is_lost(cut), "{name}, {cut}");
                press(&mut h, Key::Z, CMD, false);
                assert!(!open(&h), "{name}, {cut}");
            }
            let dead = dead(&mut h, false);
            if !dead.is_empty() {
                bad.push(format!("{name}, {cut}: {dead:?} {}", gates(&h)));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
/// Other places the keyboard goes to.
#[test]
fn shortcuts_run_after_every_editor() {
    let scenes: &[(&str, Do)] = &[
        ("command search, canvas click", |h| {
            h.state_mut().run("help.commandPalette", json!({})).unwrap();
            steps(h, 3);
            let at = h.state().canvas_rect.unwrap().left_bottom() + vec2(60., -60.);
            click_at(h, at);
        }),
        ("command search, then Home and back", |h| {
            h.state_mut().run("help.commandPalette", json!({})).unwrap();
            steps(h, 3);
            click(h, "Home");
            click(h, "Home");
        }),
        ("type, Escape", |h| {
            h.state_mut().select_tool("type");
            let at = empty_canvas(h);
            click_at(h, at);
            h.event(Event::Text("ab".into()));
            steps(h, 1);
            escape(h);
        }),
        ("type, Selection clicked", |h| {
            h.state_mut().select_tool("type");
            let at = empty_canvas(h);
            click_at(h, at);
            h.event(Event::Text("ab".into()));
            steps(h, 1);
            let r = select(h);
            click_at(h, r.center());
        }),
        ("context menu, Escape", |h| {
            let at = empty_canvas(h);
            super::tests_toolbar::right_click(h, at);
            escape(h);
        }),
        ("context menu, clicked away", |h| {
            let at = empty_canvas(h);
            super::tests_toolbar::right_click(h, at);
            let to = h.state().canvas_rect.unwrap().left_bottom() + vec2(60., -60.);
            click_at(h, to);
        }),
        ("field, right click, Escape", |h| {
            let at = width(h);
            click_at(h, at);
            let at = empty_canvas(h);
            super::tests_toolbar::right_click(h, at);
            escape(h);
        }),
        ("field, its object goes", |h| {
            let at = width(h);
            click_at(h, at);
            h.state_mut().run("select.none", json!({})).unwrap();
            steps(h, 3);
        }),
        ("field, panels hidden and shown", |h| {
            let at = width(h);
            click_at(h, at);
            for _ in 0..2 {
                h.state_mut().run("window.dock", json!({})).unwrap();
                steps(h, 3);
            }
        }),
        ("artboard tool, all deleted", |h| {
            h.state_mut().select_tool("artboard");
            steps(h, 2);
            press(h, Key::Backspace, Modifiers::NONE, false);
        }),
    ];
    let mut bad = vec![];
    for (name, scene) in scenes {
        for canvas in [false, true] {
            let mut h = harness(drawn(), WIDE, false);
            scene(&mut h);
            if canvas {
                click_canvas(&mut h);
            }
            let dead = dead(&mut h, false);
            if !dead.is_empty() {
                bad.push(format!("{name}, canvas {canvas}: {dead:?} {}", gates(&h)));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
/// Every control in the window clicked once.
#[test]
fn shortcuts_run_after_every_control() {
    let mut bad = vec![];
    let start = harness(drawn(), WIDE, false);
    let list = |h: &App| {
        let mut out = vec![];
        for role in [Role::Button, Role::TextInput, Role::ComboBox, Role::CheckBox, Role::SpinButton, Role::Slider, Role::Tab, Role::RadioButton] {
            for n in h.query_all_by_role(role) {
                out.push((role, egui_kittest::kittest::NodeT::accesskit_node(&n).label().unwrap_or_default().to_string(), n.rect()));
            }
        }
        out
    };
    for (role, label, r) in list(&start) {
        if label.contains("Place") || label.contains("Close") {
            continue;
        }
        let mut h = harness(drawn(), WIDE, false);
        if !h.ctx.content_rect().contains(r.center()) {
            continue;
        }
        click_at(&mut h, r.center());
        if h.state().ui.dialog.is_some() || h.state().session.active().is_none() || crate::varos::home::is_home(h.state()) {
            continue;
        }
        if role == Role::TextInput || role == Role::SpinButton {
            h.key_press(Key::Enter);
            steps(&mut h, 3);
        }
        if h.state().ui.varos_picker_anchor.is_some() || egui::Popup::is_any_open(&h.ctx) || super::menu::panels_open(&h.ctx) {
            escape(&mut h);
        }
        h.state_mut().ui.tab_hid = None;
        let dead = dead(&mut h, false);
        if !dead.is_empty() {
            bad.push(format!("{role:?} {label:?} {r:?}: {dead:?} {}", gates(&h)));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
