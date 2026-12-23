//! Varos Lite frame tests over the whole app, with real pointer and key events. They need the
//! `lite-tests` feature, which turns Lite on in this crate's tests:
//! `cargo test -j 4 -p vectorcraft-ui-egui --features lite-tests varos::lite`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::boxes::{Boxes, HEAD, group};
use super::{Layout, menu, tools};
use crate::{Services, VectorcraftApp};
use egui::{Id, Key, Modifiers, Order, Pos2, Rect, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;
use vectorcraft_engine::Session;

pub(super) const WIDE: egui::Vec2 = vec2(1440., 900.);
pub(super) const NARROW: egui::Vec2 = vec2(900., 650.);

pub(super) fn app() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(Session::new(), Services::default());
    app.run("file.new", json!({"width": 1080, "height": 1350})).unwrap();
    app
}

pub(super) fn harness(app: VectorcraftApp, size: egui::Vec2, wgpu: bool) -> Harness<'static, VectorcraftApp> {
    harness_at(app, size, wgpu, 0.25)
}
/// With frames `dt` seconds apart: the default is longer than any motion.
pub(super) fn harness_at(app: VectorcraftApp, size: egui::Vec2, wgpu: bool, dt: f32) -> Harness<'static, VectorcraftApp> {
    let builder = Harness::builder().with_size(size).with_accessibility_check(false).with_step_dt(dt);
    let builder = if wgpu { builder.with_pixels_per_point(2.).wgpu() } else { builder };
    let mut h = builder.build_ui_state(
        |ui, app: &mut VectorcraftApp| {
            app.begin_host_iteration();
            app.tick(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.input_mut().max_texture_side = Some(8192);
    steps(&mut h, 6);
    h
}

/// Frames, each checked: `ui` catches a panic and reports it, so a test must look for that.
pub(super) fn steps(h: &mut Harness<'_, VectorcraftApp>, n: usize) {
    for _ in 0..n {
        h.step();
        let status = &h.state().ui.status;
        assert!(!status.contains("Internal error"), "{status}");
    }
}
pub(super) fn click(h: &mut Harness<'_, VectorcraftApp>, label: &str) {
    let at = h.get_by_label(label).rect().center();
    click_at(h, at);
}
pub(super) fn click_at(h: &mut Harness<'_, VectorcraftApp>, at: Pos2) {
    h.hover_at(at);
    steps(h, 1);
    h.drag_at(at);
    steps(h, 1);
    h.drop_at(at);
    steps(h, 4);
}
pub(super) fn escape(h: &mut Harness<'_, VectorcraftApp>) {
    h.key_press(Key::Escape);
    steps(h, 4);
}
/// The menus and popovers on screen (the strip and floating panels are lower).
pub(super) fn popups(h: &Harness<'_, VectorcraftApp>) -> Vec<Rect> {
    h.ctx.memory(|m| {
        let shown = m.areas().visible_layer_ids();
        shown.into_iter().filter(|l| l.order == Order::Foreground).filter_map(|l| m.area_rect(l.id)).collect()
    })
}
pub(super) fn on_screen(h: &Harness<'_, VectorcraftApp>, what: &str, count: usize) {
    let screen = h.ctx.content_rect();
    let shown = popups(h);
    assert_eq!(shown.len(), count, "{what}: {shown:?}");
    for r in shown {
        assert!(screen.expand(0.5).contains_rect(r), "{what}: {r:?} in {screen:?}");
    }
}
/// Whether `panel` is on screen, in front of its box.
fn shows(h: &Harness<'_, VectorcraftApp>, panel: &str) -> bool {
    h.state().ui.varos_lite_shown.iter().any(|p| p == panel)
}

/// A new panel floats; an existing panel stays put. Closing the float restores the layout.
#[test]
fn every_offered_panel_opens_in_its_own_box() {
    for size in [WIDE, NARROW] {
        for selected in [false, true] {
            let mut app = app();
            if selected {
                app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
            }
            let mut h = harness(app, size, false);
            for id in menu::SECTIONS.iter().flat_map(|(_, ids)| ids.iter().copied()) {
                let there = layout(&h).boxes.has(id);
                let properties = place(&h, "properties");
                h.state_mut().run("window.panel", json!({"panel": id})).unwrap();
                steps(&mut h, 6);
                assert!(shows(&h, id) && shows(&h, "properties"), "{id} at {size:?}: {:?}", h.state().ui.varos_lite_shown);
                apart(&h, id);
                let full = place(&h, "full");
                let r = if there { place(&h, id) } else { place(&h, &format!("float:{id}")) };
                assert_eq!(place(&h, "properties"), properties, "{id} changed Properties");
                assert!(full.expand(0.5).contains_rect(r), "{id}: {r:?} in {full:?}");
                // As tall as its contents: only a list of its own takes what there is.
                if size == WIDE && !selected && !["layers", "glyphs", "libraries"].contains(&id) {
                    assert!(r.height() < full.height() - 100., "{id} fills the column: {r:?}");
                }
                // The title row's options menu opens, fits and closes.
                let title = super::details::panel_title(h.state(), id);
                if size == NARROW && !selected && super::details::has_options(id) {
                    click(&mut h, &format!("Panel options: {title}"));
                    on_screen(&h, id, 1);
                    escape(&mut h);
                    on_screen(&h, id, 0);
                }
                if !there {
                    click(&mut h, &format!("Close {title}"));
                    assert!(layout(&h) == Layout::default(), "{id} closed");
                }
            }
        }
    }
}

/// The macOS menu bar sends `toggle`; the shell's saved switch and hidden panels don't matter.
#[test]
fn a_menu_bar_panel_opens_whatever_hid_it() {
    for shell in [false, true] {
        for id in ["align", "layers", "libraries"] {
            let mut h = harness(app(), WIDE, false);
            h.state_mut().ui.varos_shell.enabled = shell;
            click(&mut h, "Hide Panels");
            assert!(h.state().ui.varos_lite_shown.is_empty(), "the panels hid");
            let ctx = h.ctx.clone();
            crate::menus::invoke_from_system_menu(h.state_mut(), &ctx, "window.panel", json!({"panel": id, "toggle": true}));
            steps(&mut h, 3);
            assert!(h.state().ui.varos_lite_shown.iter().any(|p| p == id), "shell {shell}: {id}");
            assert_eq!(crate::menus::checked(h.state(), "window.panel", &json!({"panel": id})), Some(true));
        }
        // Focus mode (Tab) hides both the columns and floating panels.
        let mut h = harness(app(), WIDE, false);
        h.state_mut().ui.varos_shell.enabled = shell;
        h.state_mut().run("window.dock", json!({})).unwrap();
        steps(&mut h, 3);
        assert!(h.state().ui.varos_lite_shown.is_empty());
        h.state_mut().run("window.panel", json!({"panel": "swatches", "toggle": true})).unwrap();
        steps(&mut h, 3);
        assert!(shows(&h, "swatches"));
        // The checked menu item reveals the same box. Its own × closes it.
        let before = place(&h, "float:swatches");
        h.state_mut().run("window.panel", json!({"panel": "swatches", "toggle": true})).unwrap();
        steps(&mut h, 3);
        assert_eq!(place(&h, "float:swatches"), before);
        assert_eq!(layout(&h).boxes.placed().iter().filter(|p| *p == "swatches").count(), 1);
        click(&mut h, "Close Swatches");
        assert!(!layout(&h).boxes.has("swatches"));
    }
}

/// One button hides every panel and bar and brings the same ones back, docked and floating, where
/// they were; Tab and the commands share its state, and its name and tooltip follow it.
#[test]
fn one_button_hides_and_restores_every_panel() {
    for (size, control) in [(WIDE, false), (WIDE, true), (NARROW, true)] {
        let mut app = app();
        app.ui.control_bar = control;
        let mut h = harness(app, size, false);
        let mut l = right_only(&["align"]);
        l.boxes.dock(0, group(&["layers", "swatches"], 1), None);
        l.boxes.float(group(&["info"], 0), Rect::from_min_size(pos2(420., 200.), vec2(300., 240.)));
        l.boxes.float(group(&["color", "stroke"], 0), Rect::from_min_size(pos2(500., 300.), vec2(300., 300.)));
        set_layout(&mut h, l);
        steps(&mut h, 6);
        for gone in ["Sidebar", "Focus · Tab"] {
            assert!(h.query_by_label(gone).is_none(), "{gone}");
        }
        let tip = |h: &mut Harness<'_, VectorcraftApp>, name: &str| {
            assert_eq!(h.query_all_by_label("Hide Panels").count() + h.query_all_by_label("Show Panels").count(), 1);
            let at = h.get_by_label(name).rect().center();
            h.hover_at(at + vec2(3., 3.));
            steps(h, 1);
            h.hover_at(at);
            steps(h, 8);
            let shown = h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == name));
            assert!(shown, "the tooltip says {name}");
            h.hover_at(pos2(size.x * 0.5, size.y - 4.));
            steps(h, 6);
        };
        let state = |h: &Harness<'_, VectorcraftApp>| (places(h), h.state().ui.varos_lite_shown.clone(), h.state().ui.control_bar);
        let before = (layout(&h), state(&h));
        assert_eq!(before.1.1.len(), 5, "{:?}", before.1.1);
        let button = h.get_by_label("Hide Panels").rect();
        type Way = fn(&mut Harness<'_, VectorcraftApp>, &str);
        let press: Way = |h, name| click(h, name);
        let tab: Way = |h, _| h.key_press(Key::Tab);
        let shift_tab: Way = |h, _| h.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        let dock: Way = |h, _| drop(h.state_mut().run("window.dock", json!({})).unwrap());
        let panels: Way = |h, _| drop(h.state_mut().run("window.panels", json!({})).unwrap());
        for (i, (hide, show)) in
            [(press, press), (tab, press), (press, tab), (dock, press), (press, panels), (shift_tab, dock)].into_iter().enumerate()
        {
            tip(&mut h, "Hide Panels");
            hide(&mut h, "Hide Panels");
            steps(&mut h, 4);
            assert!(h.state().ui.varos_lite_shown.is_empty() && !h.state().ui.control_bar, "{i} hides all");
            assert_eq!(place(&h, "canvas"), place(&h, "full"), "{i}: the canvas alone");
            assert!(layout(&h) == before.0, "{i}: the layout stays");
            tip(&mut h, "Show Panels");
            assert_eq!(h.get_by_label("Show Panels").rect(), button);
            show(&mut h, "Show Panels");
            steps(&mut h, 6);
            assert!(layout(&h) == before.0, "{i}");
            assert_eq!(state(&h), before.1, "{i}: the same panels in the same places");
        }
    }
}

/// The Panels list and the Control bar's grid button have glyphs of their own.
#[test]
fn the_panels_list_and_the_grid_button_look_different() {
    let mut app = app();
    app.ui.control_bar = true;
    let h = harness(app, WIDE, false);
    // The harness puts an 8-point margin around the app.
    let top = |label: &str| h.get_by_label(label).rect().bottom() <= 52.;
    assert!(top("Panels") && top("Hide Panels"));
    let bar = Rect::from_min_size(pos2(16., 52.), vec2(WIDE.x - 32., super::CONTROL_H));
    let grid: Vec<Rect> = h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Snap to Grid").map(|n| n.rect()).collect();
    assert!(grid.len() == 1 && bar.contains_rect(grid[0]), "one grid button, in the Control bar: {grid:?}");
    let picture = |name: &str| {
        let egui::ImageSource::Bytes { bytes, .. } = crate::icons::source(name) else { panic!("{name}") };
        egui_extras::image::load_svg_bytes(bytes.as_ref(), &Default::default()).unwrap()
    };
    let all = ["lite-panels-list", "lite-grid-lines", "layout-grid", "frame"].map(picture);
    for (i, a) in all.iter().enumerate() {
        assert!(all[i + 1..].iter().all(|b| a.pixels != b.pixels), "{i}");
    }
}

/// The top bar and the Control bar at 2x, offscreen. Only with `LITE_TOPBAR_PNG` set.
#[test]
fn capture_the_top_bar() {
    let Some(path) = std::env::var_os("LITE_TOPBAR_PNG") else { return };
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 200, "y": 300, "width": 600, "height": 500})).unwrap();
    app.ui.control_bar = true;
    app.ui.status.clear();
    let mut h = harness(app, WIDE + vec2(16., 16.), true);
    steps(&mut h, 8);
    // The harness puts an 8-point margin around the app.
    let image = h.render().unwrap();
    let (w, tall) = (image.width() - 32, image.height() - 32);
    image::imageops::crop_imm(&image, 16, 16, w, tall).to_image().save(path).unwrap();
}

#[test]
fn a_library_opens_in_a_box_with_its_name() {
    let mut h = harness(app(), WIDE, false);
    let list = h.state_mut().run("swatch.library.list", json!({})).unwrap();
    let first = list["libraries"][0]["id"].as_str().expect("a built-in library").to_string();
    let r = h.state_mut().run("window.swatchLibrary", json!({"library": first})).unwrap();
    steps(&mut h, 6);
    let panel = r["panel"].as_str().unwrap();
    assert!(shows(&h, panel) && shows(&h, "properties"));
    assert!(place(&h, &format!("float:{panel}")).intersects(place(&h, "canvas")));
    let title = super::details::panel_title(h.state(), panel);
    assert_ne!(title, panel);
    click(&mut h, &format!("Close {title}"));
    assert!(!layout(&h).boxes.has(panel));
}

#[test]
fn menus_stay_in_the_window_and_escape_closes_them() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        for button in ["Menu", "Export", "Panels"] {
            click(&mut h, button);
            on_screen(&h, button, 1);
            escape(&mut h);
            on_screen(&h, button, 0);
            // A press outside closes it too, and the button toggles it.
            click(&mut h, button);
            on_screen(&h, button, 1);
            click_at(&mut h, Pos2::new(size.x * 0.5, size.y - 100.));
            on_screen(&h, button, 0);
            click(&mut h, button);
            click(&mut h, button);
            on_screen(&h, button, 0);
        }
        for group in ["File", "Edit", "Object", "Type", "Select", "Effect", "View", "Help", "Libraries", "Tools", "Layout"] {
            click(&mut h, "Menu");
            click(&mut h, group);
            on_screen(&h, group, 2);
            h.key_press(Key::Escape);
            steps(&mut h, 4);
            escape(&mut h);
            on_screen(&h, group, 0);
        }
    }
}

#[test]
fn home_opens_the_panels_list_and_the_search() {
    let mut h = harness(app(), WIDE, false);
    click(&mut h, "Menu");
    click(&mut h, "Panels…");
    assert!(menu::panels_open(&h.ctx), "the click that opens it doesn't close it");
    on_screen(&h, "Panels", 1);
    h.event(egui::Event::Text("pathf".into()));
    steps(&mut h, 3);
    assert!(h.query_by_label("Swatches").is_none(), "filtered");
    h.key_press(Key::Enter);
    steps(&mut h, 4);
    assert!(shows(&h, "pathfinder"));
    on_screen(&h, "chosen", 0);
    click(&mut h, "Menu");
    click(&mut h, "Search Commands…");
    assert!(h.state().ui.palette_open);
    escape(&mut h);
    assert!(!h.state().ui.palette_open);
}

#[test]
fn the_search_and_a_dialog_fit_and_close() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        for by_key in [true, false] {
            h.state_mut().run("help.commandPalette", json!({})).unwrap();
            steps(&mut h, 4);
            on_screen(&h, "search", 1);
            if by_key {
                escape(&mut h);
            } else {
                click_at(&mut h, Pos2::new(60., size.y - 60.));
            }
            assert!(!h.state().ui.palette_open);
        }
        // Commands Lite has no surface for are not found by search either.
        assert!(!super::palette_lists("window.toolbar", "Tools", "tools"));
        for (command, params) in [("file.documentSetup", json!({})), ("edit.preferences", json!({})), ("file.newDialog", json!({}))] {
            h.state_mut().run(command, params).unwrap();
            steps(&mut h, 4);
            assert!(h.state().ui.dialog.is_some(), "{command}");
            let screen = h.ctx.content_rect().expand(0.5);
            for label in ["Cancel", "OK", "Create", "Done"] {
                for node in h.query_all_by_label(label) {
                    assert!(screen.contains_rect(node.rect()), "{command} {label} at {size:?}: {:?}", node.rect());
                }
            }
            escape(&mut h);
            assert!(h.state().ui.dialog.is_none(), "{command}");
        }
    }
}

/// Every dialog a command or an effect opens lies inside the smallest window, buttons included.
#[test]
fn every_dialog_fits_a_small_window() {
    let commands = crate::menus::UI_COMMANDS.iter().filter(|c| c.0 != "app.quit").map(|c| (c.0, json!({})));
    let effects = vectorcraft_effects::effect_catalog().into_iter().map(|e| ("effect.dialog", json!({"effect": e.id})));
    let (mut opened, mut bad) = (vec![], vec![]);
    for (id, params) in commands.chain(effects) {
        let mut app = app();
        app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
        let mut h = harness(app, NARROW, false);
        let _ = h.state_mut().run(id, params.clone());
        steps(&mut h, 5);
        let Some(kind) = h.state().ui.dialog.as_ref().map(|d| d.kind.clone()) else { continue };
        opened.push(kind.clone());
        let screen = h.ctx.content_rect().shrink(4.);
        bad.extend(popups(&h).into_iter().filter(|r| !screen.contains_rect(*r)).map(|r| format!("{id} {params} {kind}: {r:?}")));
        // Taller settings: New Document's Advanced Options.
        if let Some(more) = h.query_by_label("Advanced Options").map(|n| n.rect().center()) {
            click_at(&mut h, more);
            bad.extend(popups(&h).into_iter().filter(|r| !screen.contains_rect(*r)).map(|r| format!("{kind}, advanced: {r:?}")));
        }
    }
    assert!(opened.len() > 80, "{}", opened.len());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Fit shows the whole artboard clear of the strips, which keep clear of each other.
#[test]
fn fit_keeps_the_artboard_and_the_strips_apart() {
    for size in [WIDE, NARROW] {
        for edge in 0..4 {
            for corner in 0..4 {
                let mut h = harness(app(), size, false);
                let layout = Layout { edge, corner, ..Default::default() };
                h.ctx.data_mut(|d| d.insert_temp(Id::unique("lite_layout"), (layout.clone(), layout.clone())));
                steps(&mut h, 3);
                for fit in ["view.fitArtboard", "view.fitAll"] {
                    h.state_mut().run(fit, json!({})).unwrap();
                    steps(&mut h, 3);
                    let canvas = h.state().canvas_rect.unwrap();
                    let board = h.state().session.active().unwrap().doc.artboards[0].rect;
                    let board = crate::canvas::Xf::new(canvas, h.state().view().unwrap()).rect_to_screen(board);
                    let (tools, zoom) = (super::strip_rect(canvas, &layout, false).0, super::strip_rect(canvas, &layout, true).0);
                    let at = format!("{fit} edge {edge} corner {corner} at {size:?}: board {board:?} tools {tools:?} zoom {zoom:?}");
                    assert!(canvas.contains_rect(board) && canvas.contains_rect(tools) && canvas.contains_rect(zoom), "{at}");
                    assert!(!board.expand(10.).intersects(tools) && !board.expand(10.).intersects(zoom), "{at}");
                    assert!(!tools.expand(10.).intersects(zoom), "{at}");
                }
            }
        }
    }
}

#[test]
fn a_flyout_opens_by_hold_and_by_right_click_and_picks_a_tool() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        let at = h.get_by_label_contains("Rectangle Tool").rect().center();
        h.hover_at(at);
        steps(&mut h, 1);
        h.drag_at(at);
        steps(&mut h, 60);
        assert!(tools::flyout_open(&h.ctx), "held");
        h.drop_at(at);
        steps(&mut h, 3);
        assert!(tools::flyout_open(&h.ctx), "the release keeps it");
        on_screen(&h, "flyout", 1);
        let tool = h.state().session.tool_id().to_string();
        escape(&mut h);
        on_screen(&h, "flyout", 0);
        assert_eq!(h.state().session.tool_id(), tool);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
            steps(&mut h, 2);
        }
        on_screen(&h, "flyout", 1);
        let star = h.get_by_label("Star Tool").rect().center();
        click_at(&mut h, star);
        assert_eq!(h.state().session.tool_id(), "star");
        on_screen(&h, "picked", 0);
        // The slot keeps the tool picked last.
        assert!(h.query_by_label_contains("Rectangle Tool").is_none());
    }
}

#[test]
fn presentation_shows_the_canvas_alone_and_escape_ends_it() {
    let mut h = harness(app(), WIDE, false);
    h.state_mut().run("view.presentation", json!({})).unwrap();
    steps(&mut h, 3);
    assert!(h.query_by_label("Home").is_none());
    escape(&mut h);
    assert!(h.query_by_label("Home").is_some());
}

/// The strip still has room for its buttons in the smallest tested window.
#[test]
fn the_strip_fits() {
    let area = Rect::from_min_size(Pos2::ZERO, vec2(560., 600.));
    for edge in 0..4 {
        let layout = Layout { edge, ..Default::default() };
        assert!(area.contains_rect(super::strip_rect(area, &layout, false).0));
    }
}

type Places = Vec<(String, Rect)>;
fn places(h: &Harness<'_, VectorcraftApp>) -> Places {
    h.ctx.data(|d| d.get_temp::<Places>(Id::unique("lite-test-places"))).unwrap()
}
pub(super) fn place(h: &Harness<'_, VectorcraftApp>, name: &str) -> Rect {
    let all = places(h);
    all.iter().find(|(n, _)| n == name).unwrap_or_else(|| panic!("{name} in {all:?}")).1
}
pub(super) fn layout(h: &Harness<'_, VectorcraftApp>) -> Layout {
    h.ctx.data(|d| d.get_temp::<(Layout, Layout)>(Id::unique("lite_layout"))).unwrap().0
}
pub(super) fn set_layout(h: &mut Harness<'_, VectorcraftApp>, layout: Layout) {
    h.ctx.data_mut(|d| d.insert_temp(Id::unique("lite_layout"), (layout.clone(), layout)));
    steps(h, 3);
}
/// The top bar, the Control bar, the docked boxes, the canvas with its strips and the floating
/// panels are all on screen and clear of each other (floating panels may lie over boxes). Docked
/// boxes share a line one point thick, in a card as high as the workspace, a gap away from the
/// canvas; a column that is full scrolls.
fn apart(h: &Harness<'_, VectorcraftApp>, what: &str) {
    let screen = h.ctx.content_rect();
    let l = layout(h);
    let all = places(h);
    let get = |name: &str| all.iter().find(|(n, _)| n == name).unwrap().1;
    let (full, canvas) = (get("full"), get("canvas"));
    let bar = h.state().ui.control_bar;
    // 8 points of the test harness's margin, 44 of top bar, and 46 of Control bar when it shows.
    assert_eq!(full.top() - screen.top(), if bar { 98. } else { 52. }, "{what}: the bars");
    let docked: Vec<_> = all.iter().skip(2).filter(|(n, _)| !n.starts_with("float:")).collect();
    let cards: Vec<Rect> = h.ctx.data(|d| d.get_temp(Id::unique("lite-test-cards"))).unwrap();
    assert!(cards.iter().all(|c| c.y_range() == full.y_range()), "{what}: {cards:?} are not as high as {full:?}");
    for left in [true, false] {
        let column: Vec<Rect> = docked.iter().map(|(_, r)| *r).filter(|r| (r.left() < canvas.left()) == left).collect();
        let Some((first, last)) = column.first().zip(column.last()) else { continue };
        let card = cards.iter().find(|c| (c.left() < canvas.left()) == left).unwrap();
        assert!(column.iter().all(|r| r.x_range() == card.x_range()), "{what}: {column:?} in {card:?}");
        // The gap to the canvas is version 05's.
        if left {
            assert_eq!((first.left(), first.right()), (full.left(), canvas.left() - 7.), "{what}");
        } else {
            assert_eq!((first.left(), first.right()), (canvas.right() + 7., full.right()), "{what}");
        }
        for pair in column.windows(2) {
            assert_eq!((pair[1].top() - pair[0].bottom(), pair[0].x_range()), (1., pair[1].x_range()), "{what}: one line between {pair:?}");
        }
        assert!(column.iter().all(|r| r.height() >= 60. && r.width() > 180.), "{what}: {column:?}");
        // From the top down, or scrolled with no room left over.
        assert!(first.top() == full.top() || (first.top() < full.top() && last.bottom() >= full.bottom() - 0.5), "{what}: {column:?} in {full:?}");
    }
    let (tools, zoom) = (super::strip_rect(canvas, &l, false).0, super::strip_rect(canvas, &l, true).0);
    assert!(canvas.contains_rect(tools) && canvas.contains_rect(zoom) && !tools.intersects(zoom), "{what}: {tools:?} {zoom:?} in {canvas:?}");
    for (name, r) in all.iter().filter(|(n, _)| n.starts_with("float:")) {
        assert!(full.expand(0.5).contains_rect(*r) && r.height() > 190., "{what}: {name} {r:?} in {full:?}");
        assert!(!r.intersects(tools) && !r.intersects(zoom), "{what}: {name} {r:?} on {tools:?} or {zoom:?}");
    }
}
/// Points of a box: its title row's empty end, and the middles of the three zones under it.
fn title(r: Rect) -> Pos2 {
    pos2(r.right() - 75., r.top() + HEAD * 0.5)
}
fn above(r: Rect) -> Pos2 {
    pos2(r.center().x, r.top() + HEAD + (r.height() - HEAD) / 6.)
}
fn middle(r: Rect) -> Pos2 {
    pos2(r.center().x, r.top() + HEAD + (r.height() - HEAD) / 2.)
}
fn below(r: Rect) -> Pos2 {
    pos2(r.center().x, r.top() + HEAD + (r.height() - HEAD) * 5. / 6.)
}
/// A tab in a title row.
fn tab(h: &Harness<'_, VectorcraftApp>, name: &str) -> Pos2 {
    let r = h.get_by_role_and_label(egui::accesskit::Role::Tab, name).rect();
    r.left_center() + vec2(14., 0.)
}
/// The highlighted zone: where it is going, where it is and how visible.
pub(super) fn glow(h: &Harness<'_, VectorcraftApp>) -> (Rect, Rect, f32) {
    h.ctx.data(|d| d.get_temp(Id::unique("lite-test-glow"))).unwrap()
}
/// The pills on screen that name a drop.
pub(super) fn pills(h: &Harness<'_, VectorcraftApp>) -> Vec<String> {
    let names = ["Dock left", "Dock right", "Place above", "Place below", "Add as tab", "Float here", "Dock bottom"];
    let texts = h.output().shapes.iter().filter_map(|s| match &s.shape {
        egui::Shape::Text(t) => Some(t.galley.text().to_string()),
        _ => None,
    });
    texts.filter(|t| names.contains(&t.as_str())).collect()
}
/// Properties alone on the right, `more` under it.
fn right_only(more: &[&str]) -> Layout {
    let mut l = Layout { boxes: Boxes::empty([300.; 2]), ..Default::default() };
    for panel in [&["properties"], more].concat() {
        l.boxes.dock(1, group(&[panel], 0), None);
    }
    l
}

/// Press at `from` and move to `to`, with the button still down.
fn lift(h: &mut Harness<'_, VectorcraftApp>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    steps(h, 1);
    h.drag_at(from);
    steps(h, 1);
    for part in [0.1, 0.4, 0.8, 1.] {
        h.hover_at(from.lerp(to, part));
        steps(h, 1);
    }
    steps(h, 2);
}
fn drag(h: &mut Harness<'_, VectorcraftApp>, from: Pos2, to: Pos2) {
    lift(h, from, to);
    h.drop_at(to);
    steps(h, 4);
}
/// Lift a panel out of the Panels list to `to`.
fn lift_listed(h: &mut Harness<'_, VectorcraftApp>, label: &str, to: Pos2) {
    click(h, "Panels");
    let from = h.get_all_by_label(label).next_back().unwrap().rect().center();
    lift(h, from, to);
    on_screen(h, "the list goes once a panel leaves it", 0);
}
fn drag_listed(h: &mut Harness<'_, VectorcraftApp>, label: &str, to: Pos2) {
    lift_listed(h, label, to);
    h.drop_at(to);
    steps(h, 4);
}
/// Properties alone, on the right.
fn left_empty(h: &mut Harness<'_, VectorcraftApp>) -> Layout {
    let l = right_only(&[]);
    set_layout(h, l.clone());
    l
}
pub(super) fn objects(h: &Harness<'_, VectorcraftApp>) -> usize {
    h.state().session.active().unwrap().doc.layers[0].children().unwrap().len()
}

#[test]
fn panels_dragged_out_of_the_list_dock_stack_and_float() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        // A drawing tool never sees the drag.
        h.state_mut().run("tool.select", json!({"tool": "rectangle"})).unwrap();
        let start = left_empty(&mut h);
        let full = place(&h, "full");
        drag_listed(&mut h, "Align", full.left_center() + vec2(40., 0.));
        let align = place(&h, "align");
        assert!(align.left_top() == full.left_top() && align.height() < 400., "{size:?}: docked left, as tall as it needs: {align:?}");
        apart(&h, "left");
        let to = below(place(&h, "properties"));
        drag_listed(&mut h, "Color", to);
        let (color, properties) = (place(&h, "color"), place(&h, "properties"));
        assert!(color.right() == full.right() && color.top() > properties.bottom(), "{size:?}: docked right: {color:?}");
        apart(&h, "right");
        let to = above(place(&h, "align"));
        drag_listed(&mut h, "Stroke", to);
        assert!(place(&h, "stroke").bottom() < place(&h, "align").top());
        // Under the last box, in the empty part of the column.
        let align = place(&h, "align");
        let to = if align.bottom() + 40. < full.bottom() { align.center_bottom() + vec2(0., 30.) } else { below(align) };
        drag_listed(&mut h, "Transform", to);
        assert!(place(&h, "align").bottom() < place(&h, "transform").top());
        apart(&h, "stacked");
        let to = place(&h, "canvas").center_top() + vec2(0., 60.);
        drag_listed(&mut h, "Info", to);
        let info = place(&h, "float:info");
        assert!(info.expand(20.).contains(to), "{size:?}: {info:?} by {to:?}");
        apart(&h, "floating");
        for id in ["align", "color", "stroke", "info"] {
            assert!(shows(&h, id), "{id} is open");
            assert_eq!(crate::menus::checked(h.state(), "window.panel", &json!({"panel": id})), Some(true));
        }
        assert_eq!(objects(&h), 0, "nothing was drawn");
        // Each closes by its own ×.
        for (title, id) in [("Align", "align"), ("Info", "info"), ("Stroke", "stroke"), ("Transform", "transform"), ("Color", "color")] {
            click(&mut h, &format!("Close {title}"));
            assert!(!layout(&h).boxes.has(id), "{id} closed");
        }
        assert!(layout(&h) == start, "as it was");
    }
}

/// The grid opens cascading floats without moving either side column.
#[test]
fn clicked_panels_float_without_squeezing_properties() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        let initial = places(&h);
        let mut origins = vec![];
        for (name, id) in [("Gradient", "gradient"), ("Align", "align"), ("Color", "color")] {
            click(&mut h, "Panels");
            let at = h.get_all_by_label(name).next_back().unwrap().rect().center();
            click_at(&mut h, at);
            steps(&mut h, 4);
            on_screen(&h, "the list closes", 0);
            apart(&h, name);
            assert_eq!(places(&h).get(..initial.len()), Some(initial.as_slice()), "{size:?}: {id} changed a column");
            let r = place(&h, &format!("float:{id}"));
            assert!(r.intersects(place(&h, "canvas")) && shows(&h, id));
            assert!(!origins.contains(&r.min), "{size:?}: {id} obscures another header at {r:?}");
            origins.push(r.min);
        }
        // Reopening the middle one raises it, keeping its position and a single copy.
        let before = place(&h, "float:align");
        click(&mut h, "Panels");
        let at = h.get_all_by_label("Align").next_back().unwrap().rect().center();
        click_at(&mut h, at);
        assert_eq!(place(&h, "float:align"), before);
        let boxes = layout(&h).boxes;
        assert_eq!(boxes.placed().iter().filter(|p| *p == "align").count(), 1);
        let id = boxes.find("align").unwrap();
        let overlap = before.intersect(place(&h, "float:color"));
        assert!(overlap.is_positive());
        assert_eq!(h.ctx.layer_id_at(overlap.center()).unwrap().id, Id::unique(("lite-box-float", id)));
    }
}

#[test]
fn a_new_float_keeps_its_moved_position_on_reload_and_docks_on_drop() {
    let mut h = harness(app(), WIDE, false);
    h.state_mut().run("window.panel", json!({"panel": "align"})).unwrap();
    steps(&mut h, 6);
    let boxes = layout(&h).boxes;
    assert!(!boxes.is_docked(boxes.find("align").unwrap()));
    let start = place(&h, "float:align");
    let from = title(start);
    let to = place(&h, "canvas").left_top() + vec2(250., 160.);
    drag(&mut h, from, to);
    let moved = place(&h, "float:align");
    assert_ne!(moved.min, start.min);
    // Use the same bytes as Layout::save without accessing the user's layout file.
    let bytes = serde_json::to_vec(&layout(&h)).unwrap();
    let mut restored = Layout::decode(&bytes).unwrap();
    let mut app = app();
    super::adopt(&mut app, &mut restored);
    let mut h = harness(app, WIDE, false);
    set_layout(&mut h, restored);
    assert_eq!(place(&h, "float:align"), moved);
    let to = below(place(&h, "layers"));
    lift(&mut h, title(moved), to);
    assert_eq!(pills(&h), ["Place below"]);
    h.drop_at(to);
    steps(&mut h, 5);
    let boxes = layout(&h).boxes;
    assert!(boxes.is_docked(boxes.find("align").unwrap()));
    let (layers, align) = (place(&h, "layers"), place(&h, "align"));
    assert!(align.top() > layers.bottom() && align.left() == layers.left());
    assert_eq!(boxes.placed(), ["layers", "align", "properties"]);
    apart(&h, "docked after reload");
}

/// A docked box is as tall as its contents, keeps that over frames, and gives way to a divider.
#[test]
fn boxes_are_as_tall_as_they_need_and_a_full_column_scrolls() {
    // Frames close enough for a double click.
    let mut h = harness_at(app(), WIDE, false, 0.05);
    let mut l = right_only(&[]);
    l.boxes.dock(0, group(&["align"], 0), None);
    l.boxes.dock(0, group(&["stroke"], 0), None);
    set_layout(&mut h, l);
    steps(&mut h, 4);
    let before = places(&h);
    steps(&mut h, 10);
    assert_eq!(places(&h), before, "steady");
    let (full, align, stroke) = (place(&h, "full"), place(&h, "align"), place(&h, "stroke"));
    assert!(stroke.bottom() < full.bottom() - 40., "the last one doesn't stretch: {stroke:?}");
    // Its divider sets a height of its own, and twice clicked gives it back.
    let seam = pos2(align.center().x, align.bottom() + 0.5);
    drag(&mut h, seam, seam + vec2(0., 50.));
    assert!((place(&h, "align").height() - align.height() - 50.).abs() < 2.);
    apart(&h, "resized");
    let seam = seam + vec2(0., 50.);
    for _ in 0..2 {
        h.drag_at(seam);
        h.drop_at(seam);
    }
    steps(&mut h, 4);
    assert_eq!(place(&h, "align"), align);
    // More than fits: the wheel scrolls to the last one and back.
    set_layout(&mut h, right_only(&["align", "stroke", "color", "gradient", "transform", "history", "swatches"]));
    steps(&mut h, 4);
    apart(&h, "full");
    assert!(place(&h, "swatches").bottom() > full.bottom() + 50.);
    // Over a title row, or the body of a box that has nothing to scroll itself.
    let over = place(&h, "align").center();
    for (dy, last) in [(-9000., "swatches"), (9000., "properties")] {
        h.hover_at(over);
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., dy),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        });
        steps(&mut h, 20);
        let r = place(&h, last);
        assert!(r.bottom() <= full.bottom() + 0.5 && r.top() >= full.top() - 0.5, "{last}: {r:?} in {full:?}");
        apart(&h, "scrolled");
    }
    // Asked for, a box beyond the end comes into view.
    h.state_mut().run("window.panel", json!({"panel": "swatches"})).unwrap();
    steps(&mut h, 6);
    assert!(place(&h, "swatches").bottom() <= full.bottom() + 0.5);
}

#[test]
fn a_box_is_dragged_by_its_title() {
    let mut h = harness(app(), WIDE, false);
    set_layout(&mut h, right_only(&["swatches"]));
    steps(&mut h, 4);
    let start = layout(&h);
    let full = place(&h, "full");
    let from = title(place(&h, "swatches"));
    // A click, or a slip of the hand, leaves it there.
    click_at(&mut h, from);
    drag(&mut h, from, from + vec2(-12., 6.));
    assert!(layout(&h) == start);
    // Escape puts it back.
    lift(&mut h, from, full.left_center() + vec2(30., 0.));
    escape(&mut h);
    h.drop_at(full.left_center() + vec2(30., 0.));
    steps(&mut h, 3);
    assert!(layout(&h) == start);
    drag(&mut h, from, full.left_center() + vec2(30., 0.));
    assert_eq!(place(&h, "swatches").left(), full.left());
    // From its box to the canvas, and about it, by the title: it follows the pointer.
    let to = place(&h, "canvas").center();
    let from = title(place(&h, "swatches"));
    drag(&mut h, from, to);
    let before = place(&h, "float:swatches");
    let from = title(before);
    drag(&mut h, from, from - vec2(50., 80.));
    assert!(place(&h, "float:swatches").min.distance(before.min - vec2(50., 80.)) < 1., "{before:?}");
    // Resized by its corner, inside the workspace.
    let r = place(&h, "float:swatches");
    drag(&mut h, r.max - vec2(4., 4.), r.max + vec2(40., 30.));
    let wide = place(&h, "float:swatches");
    assert!(wide.width() > r.width() + 30. && wide.height() > r.height() + 20., "{r:?} {wide:?}");
    drag(&mut h, wide.max - vec2(4., 4.), pos2(5000., 5000.));
    apart(&h, "resized");
    // Off the workspace: it stays.
    let before = place(&h, "float:swatches");
    let from = title(before);
    drag(&mut h, from, pos2(from.x, 20.));
    assert_eq!(place(&h, "float:swatches"), before);
}

/// Asking for an open panel shows its box; closing it through a command closes the box.
#[test]
fn an_open_panel_has_one_home() {
    let mut h = harness(app(), WIDE, false);
    let mut l = right_only(&["align"]);
    let id = l.boxes.find("align").unwrap();
    l.boxes.dock(1, group(&["color", "stroke"], 0), Some((id, true)));
    set_layout(&mut h, l);
    for (label, id) in [("Align", "align"), ("Stroke", "stroke"), ("Color", "color")] {
        click(&mut h, "Panels");
        let listed = h.get_all_by_label(label).map(|n| n.rect().center()).next_back().unwrap();
        click_at(&mut h, listed);
        assert!(shows(&h, id), "{id}, behind another tab before");
        assert_eq!(layout(&h).boxes.placed(), ["properties", "align", "color", "stroke"]);
    }
    // A library's own command knows a panel behind another tab as open.
    assert!(crate::varos::lite::shown_panels(&h.state().ui).unwrap().contains(&"stroke".to_string()));
    // Focus mode hides every box, and asking for one ends it.
    h.state_mut().run("window.dock", json!({})).unwrap();
    steps(&mut h, 3);
    assert!(h.state().ui.varos_lite_shown.is_empty());
    h.state_mut().run("window.panel", json!({"panel": "align", "toggle": true})).unwrap();
    steps(&mut h, 3);
    assert!(shows(&h, "align"));
    let before = place(&h, "align");
    h.state_mut().run("window.panel", json!({"panel": "align", "toggle": true})).unwrap();
    steps(&mut h, 3);
    assert_eq!(place(&h, "align"), before);
    h.state_mut().run("window.panel.close", json!({"panel": "align"})).unwrap();
    steps(&mut h, 3);
    assert_eq!(layout(&h).boxes.placed(), ["properties", "color", "stroke"]);
}

#[test]
fn selected_properties_menus_keep_appearance_inline() {
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
    let mut h = harness(app, WIDE, false);
    assert!(h.query_by_label("Appearance panel").is_none());
    let properties = place(&h, "properties");
    let at = h.get_all_by_label("Transform options").map(|n| n.rect().center()).find(|p| properties.contains(*p)).unwrap();
    click_at(&mut h, at);
    assert!(h.query_by_label("Reference Point").is_some());
    assert!(shows(&h, "properties") && !shows(&h, "appearance"));
    assert_eq!(place(&h, "properties"), properties);
    assert!(h.state().ui.open_panel.is_none());
    escape(&mut h);
    click(&mut h, "More Quick Actions");
    assert!(h.query_by_label("Start Global Edit").is_some());
    assert!(h.query_by_label("Appearance panel").is_none());
    assert!(!shows(&h, "appearance"));
}

#[test]
fn properties_quick_actions_show_tips_and_run_their_commands() {
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
    let id = app.session.active().unwrap().selection.objects[0];
    app.run("shape.rectangle", json!({"x": 200, "y": 200, "width": 200, "height": 100})).unwrap();
    let sibling = app.session.active().unwrap().selection.objects[0];
    app.run("select.set", json!({"ids": [id.0]})).unwrap();
    let mut h = harness(app, WIDE, false);
    let row_center = |h: &Harness<'_, VectorcraftApp>, label: &str| {
        let properties = place(h, "properties");
        h.get_all_by_label(label).map(|n| n.rect().center()).find(|p| properties.contains(*p)).unwrap()
    };
    let row = row_center(&h, "Expand Shape").y;
    for label in ["Expand Shape", "Recolor", "Offset Path", "Simplify", "Bring to Front", "Lock"] {
        let at = row_center(&h, label);
        assert_eq!(at.y, row, "{label}");
        h.hover_at(at);
        steps(&mut h, 5);
        assert!(
            h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == label)),
            "missing tooltip for {label}"
        );
    }
    for (action, expected) in
        [("Recolor", crate::dialogs::recolor::KIND), ("Offset Path", "offsetPath"), ("Simplify", crate::dialogs::simplify_slider::KIND)]
    {
        let at = row_center(&h, action);
        click_at(&mut h, at);
        assert_eq!(h.state().ui.dialog.as_ref().map(|d| d.kind.as_str()), Some(expected), "{action}");
        escape(&mut h);
    }
    let at = row_center(&h, "Expand Shape");
    click_at(&mut h, at);
    assert!(h.state().session.active().unwrap().doc.node(id).unwrap().live_shape().is_none());
    let at = row_center(&h, "Bring to Front");
    click_at(&mut h, at);
    let doc = &h.state().session.active().unwrap().doc;
    let parent = doc.parent_of(id).unwrap();
    let order: Vec<_> = doc.children(Some(parent)).unwrap().iter().map(|item| item.id).collect();
    assert_eq!(order, [sibling, id]);
    let at = row_center(&h, "Lock");
    click_at(&mut h, at);
    assert!(h.state().session.active().unwrap().doc.node(id).unwrap().locked);
}

/// Layers and Properties close, move, join and come back like any panel.
#[test]
fn layers_and_properties_are_panels_like_the_rest() {
    let mut h = harness(app(), WIDE, false);
    let (from, to) = (title(place(&h, "layers")), middle(place(&h, "properties")));
    drag(&mut h, from, to);
    assert!(shows(&h, "layers") && !shows(&h, "properties"));
    let both = place(&h, "properties+layers");
    assert_eq!(both.right(), place(&h, "full").right());
    apart(&h, "joined");
    let from = tab(&h, "Layers");
    let to = place(&h, "canvas").center();
    drag(&mut h, from, to);
    assert!(places(&h).iter().any(|(n, _)| n == "float:layers") && shows(&h, "properties"));
    apart(&h, "Layers floating");
    click(&mut h, "Close Layers");
    click(&mut h, "Close Properties");
    assert!(layout(&h).boxes.placed().is_empty());
    assert_eq!(place(&h, "canvas"), place(&h, "full"));
    // With no columns left a reopened Properties floats too, and hiding keeps its place.
    h.state_mut().run("window.panel", json!({"panel": "properties"})).unwrap();
    steps(&mut h, 6);
    assert!(shows(&h, "properties"));
    let properties = place(&h, "float:properties");
    click(&mut h, "Hide Panels");
    assert!(!shows(&h, "properties"));
    click(&mut h, "Show Panels");
    assert_eq!(place(&h, "float:properties"), properties);
    let to = place(&h, "full").left_center() + vec2(30., 0.);
    drag_listed(&mut h, "Layers", to);
    assert!(shows(&h, "layers") && shows(&h, "properties"), "docking shows the docked boxes");
}

#[test]
fn boxes_join_as_tabs_and_come_apart() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        set_layout(&mut h, right_only(&["align", "stroke", "color"]));
        steps(&mut h, 4);
        let show = |h: &mut Harness<'_, VectorcraftApp>, id: &str| {
            h.state_mut().run("window.panel", json!({"panel": id})).unwrap();
            steps(h, 6);
        };
        // On the centre, then on the title row, both the last tab.
        show(&mut h, "stroke");
        let (from, to) = (title(place(&h, "stroke")), middle(place(&h, "align")));
        drag(&mut h, from, to);
        assert!(shows(&h, "stroke") && !shows(&h, "align"), "{size:?} {:?}", places(&h));
        show(&mut h, "color");
        let (from, to) = (title(place(&h, "color")), title(place(&h, "align+stroke")));
        drag(&mut h, from, to);
        apart(&h, "joined");
        let name = "align+stroke+color";
        assert_eq!(places(&h).len(), 4);
        assert!(shows(&h, "color"));
        // Switched by a click; the options are the front one's.
        let at = tab(&h, "Align");
        click_at(&mut h, at);
        assert!(shows(&h, "align") && !shows(&h, "color"));
        assert!(h.query_by_label("Panel options: Align").is_some() && h.query_by_label("Panel options: Color").is_none());
        // Reordered in the row.
        let (from, to) = (tab(&h, "Color"), tab(&h, "Align") - vec2(10., 0.));
        drag(&mut h, from, to);
        assert!(place(&h, "color+align+stroke").height() > 0. && shows(&h, "color"), "{name}");
        // The row's empty end takes them all: over the canvas, and back to an empty side.
        let from = title(place(&h, "color+align+stroke"));
        let to = place(&h, "canvas").center_top() + vec2(0., 50.);
        drag(&mut h, from, to);
        apart(&h, "a floating group");
        let from = title(place(&h, "float:color+align+stroke"));
        // Something joins it there too.
        let to = middle(place(&h, "float:color+align+stroke"));
        drag_listed(&mut h, "Info", to);
        assert!(shows(&h, "info"));
        let left = place(&h, "full").left_center() + vec2(30., 0.);
        drag(&mut h, from, left);
        assert_eq!(place(&h, "color+align+stroke+info").left(), place(&h, "full").left());
        apart(&h, "a docked group");
        // A tab closes by its own ×.
        click(&mut h, "Close tab Info");
        // A tab out of the row: over the canvas, then under its old box.
        let from = tab(&h, "Align");
        let to = place(&h, "canvas").center();
        drag(&mut h, from, to);
        assert!(place(&h, "float:align").width() > 0. && place(&h, "color+stroke").width() > 0.);
        let from = tab(&h, "Stroke");
        let to = below(place(&h, "color+stroke"));
        drag(&mut h, from, to);
        assert!(place(&h, "stroke").top() > place(&h, "color").bottom());
        apart(&h, "apart again");
        // The last one by the box's.
        click(&mut h, "Close Color");
        assert_eq!(layout(&h).boxes.placed(), ["stroke", "properties", "align"]);
    }
}

/// Many tabs: they shrink, then the rest are in a menu; no name reaches the buttons.
#[test]
fn tabs_that_do_not_fit_are_in_a_menu() {
    let mut h = harness(app(), NARROW, false);
    let ids = ["align", "transparency", "graphicStyles", "patternOptions", "flattenerPreview", "history", "gradient"];
    for (count, floating) in [(2, false), (3, false), (3, true), (7, false), (7, true)] {
        let mut l = right_only(&[]);
        if floating {
            l.boxes.float(group(&ids[..count], 1), Rect::from_min_size(pos2(300., 80.), vec2(260., 300.)));
        } else {
            l.boxes.dock(0, group(&ids[..count], 1), None);
        }
        set_layout(&mut h, l);
        let role = egui::accesskit::Role::Tab;
        let tabs: Vec<Rect> = h.get_all_by_role(role).map(|n| n.rect()).collect();
        let more = h.query_by_label("More tabs").is_some();
        assert_eq!((tabs.len() < count, more), (more, count == 7 || floating), "{count}: {tabs:?}");
        assert!(tabs.windows(2).all(|p| p[0].right() < p[1].left()));
        let options = h.get_by_label("Panel options: Transparency").rect();
        assert!(tabs.iter().all(|t| t.right() < options.left() && t.width() >= 60.), "{tabs:?} {options:?}");
        for t in h.output().shapes.iter() {
            let egui::Shape::Text(text) = &t.shape else { continue };
            let r = text.visual_bounding_rect().intersect(t.clip_rect);
            let own = tabs.iter().any(|tab| tab.contains(r.center()));
            assert!(!own || (tabs.iter().any(|tab| tab.expand(0.5).contains_rect(r)) && !r.intersects(options)), "{:?} {r:?}", text.galley.text());
        }
        if count == 7 {
            click(&mut h, "More tabs");
            on_screen(&h, "the other tabs", 1);
            click(&mut h, "Gradient");
            assert!(shows(&h, "gradient"));
            assert!(h.query_by_role_and_label(role, "Gradient").is_some(), "the front one always has its tab");
        }
    }
}

/// One title row for every box, wherever it is.
#[test]
fn every_box_has_the_same_title_row() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        let mut seen: Vec<(String, [Rect; 4])> = vec![];
        for floating in [false, true] {
            for id in ["properties", "layers", "swatches", "align", "gradient", "pages"] {
                let mut l = Layout { boxes: Boxes::empty([300.; 2]), ..Default::default() };
                if floating {
                    l.boxes.float(group(&[id], 0), Rect::from_min_size(pos2(320., 100.), vec2(300., 380.)));
                } else {
                    l.boxes.dock(1, group(&[id], 0), None);
                }
                set_layout(&mut h, l);
                let [head, close, options, title] = h.ctx.data(|d| d.get_temp::<[Rect; 4]>(Id::unique(("lite-test-head", &id.to_string())))).unwrap();
                let back = -head.min.to_vec2();
                let box_width = place(&h, &if floating { format!("float:{id}") } else { id.to_string() }).width();
                assert_eq!((head.width(), head.height()), (box_width, HEAD));
                let options = if options.is_positive() { options.translate(back) } else { options };
                assert_eq!(options.is_positive(), super::details::has_options(id), "{id}");
                seen.push((format!("{id} {floating}"), [head.translate(back), close.translate(back), options, title.translate(back)]));
            }
        }
        // Several panels share that row, its height, line and buttons.
        for floating in [false, true] {
            let mut l = Layout { boxes: Boxes::empty([300.; 2]), ..Default::default() };
            let tabs = group(&["swatches", "properties", "layers"], 0);
            if floating {
                l.boxes.float(tabs, Rect::from_min_size(pos2(320., 100.), vec2(300., 380.)));
            } else {
                l.boxes.dock(1, tabs, None);
            }
            set_layout(&mut h, l);
            let parts = h.ctx.data(|d| d.get_temp::<[Rect; 4]>(Id::unique(("lite-test-head", &"swatches".to_string())))).unwrap();
            let back = -parts[0].min.to_vec2();
            let [head, close, options, text] = parts.map(|r| r.translate(back));
            // The name's line is that of a title alone; it begins inside its tab.
            let text = Rect::from_min_size(pos2(seen[0].1[3].left(), text.top()), text.size());
            seen.push((format!("tabs {floating}"), [head, close, options, text]));
        }
        let (first, [head, close, ..]) = seen[0].clone();
        let options = seen[1].1[2];
        for (name, [h, c, o, t]) in &seen {
            assert_eq!((h, c, t), (&head, &close, &seen[0].1[3]), "{name} and {first}");
            assert!(!o.is_positive() || *o == options, "{name}: {o:?} {options:?}");
        }
        // Its tooltips don't cover the panel: there are none.
        let at = title(place(&h, "float:swatches+properties+layers"));
        h.hover_at(at);
        steps(&mut h, 12);
        let tips = h.ctx.memory(|m| m.areas().visible_layer_ids().into_iter().filter(|l| l.order == Order::Tooltip).count());
        assert_eq!(tips, 0);
    }
}

/// The saved file brings every box back, in a smaller window too, and Reset layout clears them.
#[test]
fn placed_panels_survive_a_restart_and_reset() {
    let mut h = harness(app(), WIDE, false);
    left_empty(&mut h);
    let full = place(&h, "full");
    drag_listed(&mut h, "Align", full.left_center() + vec2(30., 0.));
    let to = below(place(&h, "properties"));
    drag_listed(&mut h, "Color", to);
    let to = middle(place(&h, "align"));
    drag_listed(&mut h, "Stroke", to);
    let to = title(place(&h, "align+stroke"));
    drag_listed(&mut h, "History", to);
    let at = tab(&h, "Stroke");
    click_at(&mut h, at);
    let to = place(&h, "canvas").center();
    drag_listed(&mut h, "Info", to);
    // A divider and a column's edge.
    let properties = place(&h, "properties");
    let seam = pos2(properties.center().x, properties.bottom() + 0.5);
    drag(&mut h, seam, seam - vec2(0., 90.));
    assert!((place(&h, "properties").height() - properties.height() + 90.).abs() < 2.);
    let edge = place(&h, "align+stroke+history").right_center() + vec2(3.5, 200.);
    drag(&mut h, edge, edge + vec2(60., 0.));
    assert!((place(&h, "align+stroke+history").width() - 360.).abs() < 2., "{:?}", places(&h));
    let saved = layout(&h);
    let before = places(&h);
    let data = serde_json::to_vec(&saved).unwrap();
    // A new run: nothing but the file.
    let start = |size| {
        let mut h = harness(app(), size, false);
        set_layout(&mut h, Layout::decode(&data).unwrap());
        steps(&mut h, 4);
        h
    };
    let mut h = start(WIDE);
    assert_eq!(places(&h), before);
    for id in ["stroke", "color", "info", "properties"] {
        assert!(shows(&h, id), "{id} is back in front");
    }
    // Small windows show all of them too, without changing what is saved.
    for size in [NARROW, vec2(800., 500.)] {
        for edge in [1, 2, 3] {
            let mut h = start(size);
            set_layout(&mut h, Layout { edge, ..saved.clone() });
            apart(&h, &format!("{size:?} edge {edge}"));
            assert_eq!(h.state().ui.varos_lite_shown.len(), 4);
            assert!(layout(&h).boxes == saved.boxes);
        }
    }
    click(&mut h, "Menu");
    click(&mut h, "Layout");
    click(&mut h, "Reset layout");
    escape(&mut h);
    assert!(layout(&h) == Layout::default());
    assert!(h.query_by_label("Close Stroke").is_none());
}

/// While a panel is in the air one zone shows, named: the one the drop takes.
#[test]
fn the_zone_that_shows_is_the_one_the_drop_takes() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        let start = |h: &mut Harness<'_, VectorcraftApp>| {
            // From the top of the column.
            h.ctx.data_mut(|d| d.insert_temp(Id::unique(("lite-column-offset", 1_usize)), 0_f32));
            set_layout(h, right_only(&["align", "color"]));
            steps(h, 4);
        };
        start(&mut h);
        let (full, canvas, align, color) = (place(&h, "full"), place(&h, "canvas"), place(&h, "align"), place(&h, "color"));
        let halves = align.split_top_bottom_at_fraction(0.5);
        let mut drops = vec![
            (full.left_center() + vec2(30., 0.), "Dock left", None),
            (above(align), "Place above", Some(halves.0)),
            (below(align), "Place below", Some(halves.1)),
            (middle(align), "Add as tab", Some(align)),
            (title(align), "Add as tab", Some(align)),
            (canvas.center(), "Float here", None),
        ];
        if color.bottom() < full.bottom() - 40. {
            drops.push((color.center_bottom() + vec2(0., 20.), "Place below", Some(color.with_min_y(color.bottom() + 1.).with_max_y(full.bottom()))));
        }
        for (to, name, zone) in drops {
            start(&mut h);
            assert_eq!(place(&h, "align"), align, "the same start");
            lift_listed(&mut h, "Stroke", to);
            assert_eq!(pills(&h), [name], "{size:?}: one, named");
            assert_eq!(h.output().platform_output.cursor_icon, egui::CursorIcon::Grabbing);
            let (goal, shown, alpha) = glow(&h);
            assert_eq!((goal, alpha), (shown, 1.), "{name}: the motion ended");
            if let Some(zone) = zone {
                assert_eq!(shown, zone.intersect(full), "{name}");
            }
            h.drop_at(to);
            steps(&mut h, 1);
            let dropped: Rect = h.ctx.data(|d| d.get_temp(Id::unique("lite-test-drop"))).unwrap();
            assert_eq!(dropped, shown, "{name}");
            steps(&mut h, 4);
            assert!(pills(&h).is_empty() && shows(&h, "stroke"), "{name}");
            let names: Vec<String> = places(&h).into_iter().skip(2).map(|p| p.0).collect();
            let is = |list: &[&str]| assert_eq!(names, list, "{name}");
            match name {
                "Dock left" => is(&["stroke", "properties", "align", "color"]),
                "Place above" => is(&["properties", "stroke", "align", "color"]),
                "Place below" if zone == Some(halves.1) => is(&["properties", "align", "stroke", "color"]),
                "Place below" => is(&["properties", "align", "color", "stroke"]),
                "Add as tab" => is(&["properties", "align+stroke", "color"]),
                _ => assert_eq!(place(&h, "float:stroke"), shown),
            }
        }
        // A lost pointer puts it back.
        start(&mut h);
        lift_listed(&mut h, "Stroke", canvas.center());
        h.event(egui::Event::PointerGone);
        steps(&mut h, 3);
        assert!(pills(&h).is_empty() && !layout(&h).boxes.has("stroke"));
    }
}

/// The highlight comes, moves between zones and settles over a few frames, and never holds up input.
#[test]
fn the_highlight_moves_and_input_works_meanwhile() {
    let mut h = harness_at(app(), WIDE, false, 0.02);
    set_layout(&mut h, right_only(&["align"]));
    steps(&mut h, 10);
    let align = place(&h, "align");
    let canvas = place(&h, "canvas");
    let from = title(align);
    h.hover_at(from);
    steps(&mut h, 1);
    h.drag_at(from);
    steps(&mut h, 1);
    h.hover_at(from - vec2(60., 0.));
    steps(&mut h, 1);
    let left = place(&h, "full").left_center() + vec2(20., 0.);
    h.hover_at(left);
    steps(&mut h, 3);
    let (goal, at, alpha) = glow(&h);
    assert!(alpha > 0. && alpha < 1. && at != goal, "coming: {at:?} {goal:?} {alpha}");
    steps(&mut h, 9);
    assert_eq!(glow(&h).1, goal);
    assert_eq!(glow(&h).2, 1.);
    // To another zone, part of the way after two frames.
    let to = middle(place(&h, "properties"));
    h.hover_at(to);
    steps(&mut h, 3);
    let (next, at, _) = glow(&h);
    assert_eq!(next, place(&h, "properties"));
    assert!(at.left() > goal.left() && at.left() < next.left(), "between: {goal:?} {at:?} {next:?}");
    // Dropped before it got there: it joins at once, and the next click works while it settles.
    h.drop_at(to);
    steps(&mut h, 2);
    assert!(place(&h, "properties+align").width() > 0. && shows(&h, "align"));
    let at = tab(&h, "Properties");
    h.hover_at(at);
    h.drag_at(at);
    h.drop_at(at);
    steps(&mut h, 2);
    assert!(shows(&h, "properties"), "the click landed mid-motion");
    // Without interface animation it is there at once.
    h.ctx.all_styles_mut(|s| s.animation_time = 0.);
    let at = tab(&h, "Align");
    h.hover_at(at);
    steps(&mut h, 1);
    h.drag_at(at);
    steps(&mut h, 1);
    h.hover_at(at - vec2(60., 0.));
    steps(&mut h, 1);
    h.hover_at(canvas.center());
    steps(&mut h, 2);
    let (goal, at, alpha) = glow(&h);
    assert_eq!((goal, 1.), (at, alpha));
}

#[test]
fn the_strip_goes_left_right_or_bottom_from_preferences_and_home() {
    for size in [WIDE, NARROW] {
        let mut h = harness(app(), size, false);
        for (name, edge) in [("Left", 3), ("Right", 1), ("Bottom", 2)] {
            click(&mut h, "Menu");
            click(&mut h, "Layout");
            click(&mut h, "Toolbar position");
            click(&mut h, name);
            for _ in 0..3 {
                escape(&mut h);
            }
            assert_eq!(layout(&h).edge, edge, "{name}");
            apart(&h, name);
            let canvas = h.state().canvas_rect.unwrap();
            let (r, vertical, _) = super::strip_rect(canvas, &layout(&h), false);
            assert_eq!(vertical, edge != 2);
            if vertical {
                assert!((r.center().y - canvas.center().y).abs() < 1., "centred: {r:?} in {canvas:?}");
            }
            // Its flyout opens away from the edge.
            let at = h.get_by_label_contains("Rectangle Tool").rect().center();
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
                steps(&mut h, 2);
            }
            on_screen(&h, name, 1);
            let flyout = popups(&h)[0];
            assert!(!flyout.intersects(r), "{name}: {flyout:?} on {r:?}");
            escape(&mut h);
            // Preferences says the same, and changes it.
            let fields = crate::prefs_dialog::current_fields(h.state());
            assert_eq!(fields[super::PREF_KEY], json!(name.to_lowercase()));
        }
        for (value, edge) in [("left", 3), ("right", 1), ("bottom", 2)] {
            h.state_mut().run("edit.preferences", json!({})).unwrap();
            h.state_mut().ui.dialog.as_mut().unwrap().fields.insert(super::PREF_KEY.into(), json!(value));
            crate::varos::preferences::confirm(h.state_mut()).unwrap();
            steps(&mut h, 3);
            assert_eq!(layout(&h).edge, edge, "Preferences: {value}");
        }
    }
    let saved = Layout { edge: 3, ..Default::default() };
    assert!(Layout::decode(&serde_json::to_vec(&saved).unwrap()).unwrap() == saved);
}

/// The row in Preferences › User Interface, and none there for what Lite doesn't draw.
#[test]
fn preferences_offer_the_strip_and_no_dead_switch() {
    let mut h = harness(app(), WIDE, false);
    h.state_mut().run("edit.preferences", json!({})).unwrap();
    steps(&mut h, 4);
    assert!(h.query_by_label_contains("Contextual Task Bar").is_none());
    click(&mut h, "User Interface");
    assert!(h.query_by_label_contains("Toolbar position").is_some());
    assert!(h.query_by_label_contains("(Varos)").is_none() && h.query_by_label_contains("(new)").is_none());
}

/// `window.control` is its one switch: off at first, laid out for when on, and kept.
#[test]
fn the_control_bar_shows_when_it_is_on() {
    for size in [WIDE, NARROW] {
        for shell in [false, true] {
            let mut app = app();
            app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
            let mut h = harness(app, size, false);
            h.state_mut().ui.varos_shell.enabled = shell;
            let on = |h: &Harness<'_, VectorcraftApp>| crate::menus::checked(h.state(), "window.control", &json!({}));
            assert_eq!(on(&h), Some(false));
            let shown = |h: &Harness<'_, VectorcraftApp>| h.query_all_by_label_contains("Opacity").count();
            let without = shown(&h);
            let full = place(&h, "full");
            drag_listed(&mut h, "Align", full.left_center() + vec2(30., 0.));
            let to = place(&h, "canvas").center_top() + vec2(0., 30.);
            drag_listed(&mut h, "Info", to);
            apart(&h, "off");
            let ctx = h.ctx.clone();
            crate::menus::invoke_from_system_menu(h.state_mut(), &ctx, "window.control", json!({}));
            for edge in [1, 2, 3] {
                let l = layout(&h);
                set_layout(&mut h, Layout { edge, ..l });
                assert_eq!(on(&h), Some(true));
                apart(&h, &format!("on, {size:?}, edge {edge}"));
                assert!(shown(&h) > without, "it has the selection's controls");
            }
            // Focus mode hides it and brings it back.
            for shown in [false, true] {
                h.state_mut().run("window.dock", json!({})).unwrap();
                steps(&mut h, 3);
                assert_eq!(h.state().ui.control_bar, shown);
            }
            // It is saved with the rest of the interface's state.
            let kept: crate::state::UiState = serde_json::from_value(serde_json::to_value(&h.state().ui).unwrap()).unwrap();
            assert!(kept.control_bar);
            click(&mut h, "Menu");
            // Properties has a Layout section too.
            let at = h.get_by_role_and_label(egui::accesskit::Role::Button, "Layout").rect().center();
            click_at(&mut h, at);
            click(&mut h, "✓ Control bar");
            for _ in 0..3 {
                escape(&mut h);
            }
            assert_eq!(on(&h), Some(false));
            apart(&h, "off again");
            // Focus mode doesn't switch it on.
            for _ in 0..2 {
                h.state_mut().run("window.dock", json!({})).unwrap();
                steps(&mut h, 3);
            }
            assert_eq!(on(&h), Some(false));
        }
    }
}

/// What opens from the Control bar stays in the window.
#[test]
fn the_control_bars_menus_stay_in_the_window() {
    for size in [WIDE, NARROW] {
        let mut app = app();
        app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
        let mut h = harness(app, size, false);
        h.state_mut().run("window.control", json!({})).unwrap();
        steps(&mut h, 3);
        let bar = Rect::from_min_size(pos2(16., 52.), vec2(size.x - 32., super::CONTROL_H));
        let role = egui::accesskit::Role::Button;
        let buttons: Vec<Pos2> = h.get_all_by_role(role).map(|n| n.rect().center()).filter(|p| bar.contains(*p)).collect();
        assert!(buttons.len() > 8, "{size:?}: {buttons:?}");
        let mut opened = 0;
        for at in buttons {
            click_at(&mut h, at);
            for r in popups(&h) {
                opened += 1;
                assert!(h.ctx.content_rect().expand(0.5).contains_rect(r), "{size:?} {at:?}: {r:?}");
            }
            for _ in 0..3 {
                escape(&mut h);
            }
        }
        assert!(opened > 3, "{size:?}: {opened} menus");
    }
}

/// Every panel of the list works in a box of its own, docked and floating, and so does a library.
#[test]
fn every_offered_panel_works_in_a_box() {
    let mut h = harness(app(), NARROW, false);
    let list = h.state_mut().run("swatch.library.list", json!({})).unwrap();
    let library = list["libraries"][0]["id"].as_str().unwrap().to_string();
    let library = h.state_mut().run("window.swatchLibrary", json!({"library": library})).unwrap()["panel"].as_str().unwrap().to_string();
    steps(&mut h, 3);
    let ids = menu::SECTIONS.iter().flat_map(|(_, ids)| ids.iter().copied()).filter(|id| *id != "properties");
    let ids: Vec<&str> = ids.chain([library.as_str()]).collect();
    for id in &ids {
        for docked in [false, true] {
            let mut l = right_only(&[]);
            if docked {
                l.boxes.dock(0, group(&[*id], 0), None);
            } else {
                l.boxes.float(group(&[*id], 0), Rect::from_min_size(pos2(100., 100.), vec2(300., 380.)));
            }
            set_layout(&mut h, l);
            assert!(shows(&h, id), "{id}");
            apart(&h, id);
        }
        h.state_mut().run("window.panel.close", json!({"panel": id})).unwrap();
        steps(&mut h, 3);
        assert!(!layout(&h).boxes.has(id), "{id} closed");
    }
}

/// An older Lite drew no Control bar but its focus mode set the flag, and it had a strip at the top.
#[test]
fn an_older_layout_opens_with_the_control_bar_off() {
    let mut app = app();
    app.ui.control_bar = true;
    let mut l = Layout { version: 1, edge: 0, ..Default::default() };
    super::adopt(&mut app, &mut l);
    assert!(!app.ui.control_bar && l == Layout::default());
    app.ui.control_bar = true;
    super::adopt(&mut app, &mut l);
    assert!(app.ui.control_bar, "once");
}

/// Files the versions before wrote: every place stays.
#[test]
fn a_layout_file_of_a_version_before_keeps_its_places() {
    let read = |file: &str, control_bar: bool| {
        let mut app = app();
        app.ui.control_bar = true;
        let mut l = Layout::decode(file.as_bytes()).unwrap();
        super::adopt(&mut app, &mut l);
        assert_eq!((l.version, app.ui.control_bar), (super::VERSION, control_bar));
        assert!(Layout::decode(&serde_json::to_vec(&l).unwrap()).unwrap() == l);
        let mut h = harness(app, WIDE, false);
        set_layout(&mut h, l);
        apart(&h, "from the older file");
        h
    };
    let names = |h: &Harness<'_, VectorcraftApp>| places(h).into_iter().skip(2).map(|(n, _)| n).collect::<Vec<_>>();
    let one = r#"{"version":1,"edge":0,"corner":2,"dock":0,"width":330.0,"xy":[1.0,0.155],"open":true,"split":{"layers":true,"dock":1,"width":310.0,"xy":[0.0,0.006]},"single_layers":false,"compact":null}"#;
    let h = read(one, false);
    assert_eq!((layout(&h).edge, layout(&h).corner), (2, 2));
    assert_eq!(names(&h), ["properties", "layers"]);
    assert_eq!((place(&h, "properties").width(), place(&h, "layers").width()), (330., 310.));
    assert!(place(&h, "properties").left() == place(&h, "full").left());
    // Version 2, as its own code wrote it: boxes about a split inspector, then about a floating one.
    let boxes = r#""boxes":{"columns":[{"split":{"axis":"vertical","ratio":0.5,"reset":0.5,"a":{"leaf":{"id":2,"tabs":["stroke"],"active":0,"collapsed":false}},"b":{"leaf":{"id":1,"tabs":["inspector"],"active":0,"collapsed":false}}}},{"split":{"axis":"vertical","ratio":0.5,"reset":0.5,"a":{"leaf":{"id":1,"tabs":["inspector"],"active":0,"collapsed":false}},"b":{"split":{"axis":"vertical","ratio":0.5,"reset":0.5,"a":{"leaf":{"id":2,"tabs":["color"],"active":0,"collapsed":false}},"b":{"leaf":{"id":3,"tabs":["align"],"active":0,"collapsed":false}}}}}}],"widths":[300.0,300.0],"floats":[{"box":{"id":1,"tabs":["info"],"active":0,"collapsed":false},"rect":[400.0,300.0,300.0,380.0],"owner_area":0}]}}"#;
    let split = r#"{"version":2,"edge":3,"corner":3,"dock":1,"width":297.0,"xy":[0.8,0.3],"open":true,"split":{"layers":true,"dock":0,"width":350.0,"xy":[0.1,0.3]},"single_layers":false,"compact":null,"#;
    let h = read(&format!("{split}{boxes}"), true);
    assert_eq!(names(&h), ["stroke", "layers", "properties", "color", "align", "float:info"]);
    assert_eq!((layout(&h).edge, place(&h, "stroke").width(), place(&h, "color").width()), (3, 350., 297.));
    let floating =
        r#"{"version":2,"edge":2,"corner":3,"dock":2,"width":297.0,"xy":[0.8,0.3],"open":false,"split":null,"single_layers":true,"compact":null,"#;
    let h = read(&format!("{floating}{boxes}"), true);
    assert_eq!(names(&h), ["stroke", "color", "align", "float:properties+layers", "float:info"]);
    assert!(shows(&h, "layers") && !shows(&h, "properties"));
    assert_eq!(place(&h, "float:info"), Rect::from_min_size(pos2(400., 300.), vec2(300., 380.)));
    // Version 3 before floating by default: a previously docked Align remains docked on request.
    // The sidebar it hid shows: Hide Panels keeps its own state.
    let three = r#"{"version":3,"open":false,"boxes":{"columns":[[],[{"box":{"id":1,"tabs":["properties"],"active":0,"collapsed":false}},{"box":{"id":2,"tabs":["align"],"active":0,"collapsed":false}}]],"widths":[300,310],"floats":[]}}"#;
    let mut h = read(three, true);
    let before = places(&h);
    h.state_mut().run("window.panel", json!({"panel":"align"})).unwrap();
    steps(&mut h, 4);
    assert_eq!(names(&h), ["properties", "align"]);
    assert_eq!(places(&h), before);
}

/// A click that slips a little on the way still opens the panel.
#[test]
fn a_click_that_slips_on_the_list_opens_the_panel() {
    let mut h = harness(app(), WIDE, false);
    click(&mut h, "Panels");
    let at = h.get_by_label("Pathfinder").rect().center();
    drag(&mut h, at, at + vec2(14., 5.));
    assert!(place(&h, "float:pathfinder").intersects(place(&h, "canvas")));
}

/// Offscreen captures of the real Lite UI (wgpu, no window). Only with `LITE_SCREENS_DIR` set;
/// `LITE_SCREENS_DOC` is the document to show.
#[test]
fn capture_screens() {
    let Some(dir) = std::env::var_os("LITE_SCREENS_DIR").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&dir).unwrap();
    let doc = std::env::var_os("LITE_SCREENS_DOC").map(|path| std::fs::read(path).unwrap());
    let open_at = |size: egui::Vec2, dt| {
        let mut app = VectorcraftApp::new(Session::new(), Services::default());
        if let Some(bytes) = &doc {
            crate::io::open_bytes(&mut app, "Orbit.varos", bytes, None).unwrap();
        }
        app.ui.status.clear();
        let mut h = harness_at(app, size + vec2(16., 16.), true, dt);
        steps(&mut h, 8);
        h
    };
    let open = |size| open_at(size, 0.25);
    let save = |h: &mut Harness<'_, VectorcraftApp>, name: &str| {
        // A motion's own frame is saved as it is.
        if !name.ends_with("moving") {
            steps(h, 6);
        }
        // The harness puts an 8-point margin around the app.
        let image = h.render().unwrap();
        let (w, tall) = (image.width() - 32, image.height() - 32);
        image::imageops::crop_imm(&image, 16, 16, w, tall).to_image().save(dir.join(format!("{name}.png"))).unwrap();
    };
    let mut h = open(WIDE);
    save(&mut h, "01-Workspace");
    click(&mut h, "Menu");
    save(&mut h, "02-Home-menu");
    click(&mut h, "Object");
    save(&mut h, "03-Home-submenu");
    escape(&mut h);
    escape(&mut h);
    click(&mut h, "Panels");
    save(&mut h, "04-Panels");
    click(&mut h, "Pathfinder");
    save(&mut h, "05-Panel-Pathfinder");
    set_layout(&mut h, Layout::default());
    h.state_mut().run("window.panel", json!({"panel": "swatches"})).unwrap();
    steps(&mut h, 3);
    click(&mut h, "Panel options: Swatches");
    save(&mut h, "06-Panel-Swatches-options");
    escape(&mut h);
    set_layout(&mut h, Layout::default());
    let at = h.get_by_label_contains("Rectangle Tool").rect().center();
    h.hover_at(at);
    h.drag_at(at);
    steps(&mut h, 60);
    h.drop_at(at);
    save(&mut h, "07-Tool-flyout");
    escape(&mut h);
    click(&mut h, "Export");
    save(&mut h, "08-Export-menu");
    escape(&mut h);
    click(&mut h, "Document Setup");
    save(&mut h, "09-Dialog-Document-Setup");
    escape(&mut h);
    h.state_mut().run("edit.preferences", json!({})).unwrap();
    save(&mut h, "15-Dialog-Preferences");
    escape(&mut h);
    h.state_mut().run("help.commandPalette", json!({})).unwrap();
    save(&mut h, "10-Search-commands");
    escape(&mut h);
    let id = h.state().session.active().unwrap().doc.layers[0].children().unwrap()[20].id.0;
    h.state_mut().run("select.set", json!({"ids": [id]})).unwrap();
    save(&mut h, "11-Selection");
    h.state_mut().run("window.control", json!({})).unwrap();
    save(&mut h, "25-Control-bar");
    placing(&mut h, &save, ["21-Panel-dragged", "22-Panels-placed"]);
    h.state_mut().run("window.control", json!({})).unwrap();
    for (name, edge) in [("23-Tools-left", 3), ("24-Tools-right", 1)] {
        set_layout(&mut h, Layout { edge, ..Default::default() });
        click(&mut h, "Fit all");
        save(&mut h, name);
    }
    h.state_mut().run("edit.preferences", json!({})).unwrap();
    steps(&mut h, 4);
    click(&mut h, "User Interface");
    save(&mut h, "26-Preferences-Toolbar-position");
    escape(&mut h);
    // An agent at work: its name stays clear of the artboard's size label.
    let (tx, rx) = std::sync::mpsc::channel();
    let mut agents = app().with_control(rx).with_agent_guards();
    agents.ui.status.clear();
    let mut h = harness(agents, WIDE + vec2(16., 16.), true);
    let uid = h.state().session.active().unwrap().uid;
    let params = json!({"command": "shape.rectangle", "params": {"x": 200, "y": 300, "width": 500, "height": 400}});
    let (req, _reply) = crate::control::ControlRequest::new("engine.execute", params);
    let actor = json!({"session": "s1", "profile": "claude-code", "label": "Claude Code", "document": uid});
    tx.send(req.with_actor(Some(actor))).unwrap();
    save(&mut h, "14-Agent-badge");
    let mut h = open(NARROW);
    // The document keeps the view it was saved with; Fit is what a small window needs.
    click(&mut h, "Fit all");
    save(&mut h, "12-Narrow");
    click(&mut h, "Panels");
    save(&mut h, "13-Narrow-Panels");
    escape(&mut h);
    h.state_mut().run("file.newDialog", json!({})).unwrap();
    save(&mut h, "16-Narrow-New-Document");
    escape(&mut h);
    for (name, command) in [
        ("17-Narrow-Preferences", "edit.preferences"),
        ("18-Narrow-Export-As", "file.exportAs"),
        ("19-Narrow-Save-for-Web", "file.saveForWeb"),
        ("20-Narrow-Export-for-Screens", "file.exportForScreens"),
    ] {
        h.state_mut().run(command, json!({})).unwrap();
        save(&mut h, name);
        escape(&mut h);
    }
    h.state_mut().run("select.set", json!({"ids": [id]})).unwrap();
    placing(&mut h, &save, ["27-Narrow-Panel-dragged", "28-Narrow-Panels-placed"]);
    for (name, edge) in [("29-Narrow-Tools-left", 3), ("30-Narrow-Tools-right", 1)] {
        set_layout(&mut h, Layout { edge, ..Default::default() });
        click(&mut h, "Fit all");
        save(&mut h, name);
    }
    set_layout(&mut h, Layout::default());
    h.state_mut().run("window.control", json!({})).unwrap();
    steps(&mut h, 3);
    click(&mut h, "Fit all");
    save(&mut h, "31-Narrow-Control-bar");
    // Each on a thread of its own: previews are cached to a thread's one window.
    let on_its_own = |run: &(dyn Fn() + Sync)| std::thread::scope(|s| s.spawn(run).join().unwrap());
    for (size, prefix) in [(WIDE, ""), (NARROW, "Narrow-")] {
        on_its_own(&|| {
            let mut h = open(size);
            h.state_mut().run("select.set", json!({"ids": [id]})).unwrap();
            click(&mut h, "Fit all");
            boxes_shown(&mut h, &save, prefix);
        });
        // A new document, Swatches over Layers, and Properties alone in its card.
        on_its_own(&|| {
            let mut app = app();
            app.ui.status.clear();
            let mut h = harness(app, size + vec2(16., 16.), true);
            let mut l = right_only(&[]);
            l.boxes.dock(0, group(&["swatches"], 0), None);
            l.boxes.dock(0, group(&["layers"], 0), None);
            set_layout(&mut h, l);
            click(&mut h, "Fit all");
            save(&mut h, &format!("44-{prefix}Untitled-Swatches-Layers"));
        });
        on_its_own(&|| {
            let mut h = open_at(size, 0.02);
            h.state_mut().run("select.set", json!({"ids": [id]})).unwrap();
            click(&mut h, "Fit all");
            set_layout(&mut h, right_only(&["align", "color"]));
            steps(&mut h, 20);
            let (from, first) = (title(place(&h, "color")), place(&h, "full").left_center() + vec2(30., 0.));
            lift(&mut h, from, first);
            steps(&mut h, 12);
            let to = middle(place(&h, "properties"));
            h.hover_at(to);
            steps(&mut h, 3);
            save(&mut h, &format!("35-{prefix}Highlight-moving"));
            h.drop_at(to);
            steps(&mut h, 4);
            save(&mut h, &format!("36-{prefix}Drop-settling-moving"));
        });
    }
}
type Save<'a> = dyn Fn(&mut Harness<'_, VectorcraftApp>, &str) + 'a;
/// A panel over the left side, still held; then two docked and one floating.
fn placing(h: &mut Harness<'_, VectorcraftApp>, save: &Save<'_>, [held, placed]: [&str; 2]) {
    set_layout(h, right_only(&[]));
    let to = place(h, "full").left_center() + vec2(40., 0.);
    lift_listed(h, "Align", to);
    save(h, held);
    h.drop_at(to);
    steps(h, 4);
    let to = below(place(h, "properties"));
    drag_listed(h, "Color", to);
    let to = place(h, "canvas").center_top() + vec2(0., 40.);
    drag_listed(h, "Swatches", to);
    click(h, "Fit all");
    save(h, placed);
}
/// The boxes: every kind of drop, stacks, tabs and title rows.
fn boxes_shown(h: &mut Harness<'_, VectorcraftApp>, save: &Save<'_>, prefix: &str) {
    let layout_of = |left: &[&[&str]], right: &[&[&str]]| {
        let mut l = Layout { boxes: Boxes::empty([300., 297.]), ..Default::default() };
        for (side, column) in [left, right].into_iter().enumerate() {
            for tabs in column {
                l.boxes.dock(side, group(tabs, 0), None);
            }
        }
        l
    };
    let held = |h: &mut Harness<'_, VectorcraftApp>, from: Pos2, to: Pos2, name: &str| {
        lift(h, from, to);
        save(h, &format!("{}-{prefix}{}", &name[..2], &name[3..]));
        escape(h);
        h.drop_at(to);
        steps(h, 3);
    };
    set_layout(h, layout_of(&[&["layers"], &["align"]], &[]));
    let (from, right) = (title(place(h, "align")), place(h, "full").right_center() - vec2(40., 0.));
    held(h, from, right, "32-Drag-dock-right");
    set_layout(h, layout_of(&[&["layers"]], &[&["properties"], &["align"]]));
    let (from, to) = (title(place(h, "align")), below(place(h, "layers")));
    held(h, from, to, "33-Drag-place-below");
    let to = place(h, "canvas").center();
    held(h, from, to, "34-Drag-float");
    set_layout(h, layout_of(&[&["layers"]], &[&["align"], &["stroke"], &["color"]]));
    save(h, &format!("37-{prefix}Docked-boxes"));
    set_layout(h, Layout::default());
    for name in ["Gradient", "Align", "Stroke"] {
        click(h, "Panels");
        let at = h.get_all_by_label(name).next_back().unwrap().rect().center();
        click_at(h, at);
        steps(h, 4);
    }
    save(h, &format!("38-{prefix}Three-panels-clicked"));
    let (from, to) = (title(place(h, "align")), place(h, "canvas").center());
    held(h, from, to, "39-One-dragged-out");
    set_layout(h, layout_of(&[&["layers"]], &[&["properties"], &["align", "stroke", "color"]]));
    save(h, &format!("40-{prefix}Box-with-three-tabs"));
    let (from, to) = (tab(h, "Color"), place(h, "canvas").center());
    held(h, from, to, "41-Tab-dragged-out");
    set_layout(h, layout_of(&[&["layers"], &["color"]], &[&["properties"]]));
    let (from, to) = (title(place(h, "color")), middle(place(h, "properties")));
    held(h, from, to, "42-Drag-add-as-tab");
    set_layout(h, layout_of(&[&["layers"], &["swatches"]], &[&["properties"], &["align"]]));
    save(h, &format!("43-{prefix}Title-rows"));
}
