//! Documents without an artboard in Lite, and boxes whose contents grow.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::tests_frame::{WIDE, app, click, harness, layout, set_layout, steps};
use crate::VectorcraftApp;
use egui::{Key, Modifiers, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;

type App = Harness<'static, VectorcraftApp>;

fn boards(h: &App) -> usize {
    h.state().session.active().unwrap().doc.artboards.len()
}
/// Properties alone in the right column, `height` points tall by a divider it no longer has.
fn properties_alone(h: &mut App, height: Option<f32>) {
    let mut l = layout(h);
    l.boxes = serde_json::from_value(json!({
        "columns": [[], [{"box": {"id": 1, "tabs": ["properties"], "active": 0, "collapsed": false}, "height": height}]],
        "widths": [326., 311.], "floats": [],
    }))
    .unwrap();
    set_layout(h, l);
    steps(h, 4);
}

#[test]
fn a_height_from_a_lost_divider_does_not_cut_properties() {
    let mut h = harness(app(), WIDE, false);
    let mut last = |height| {
        properties_alone(&mut h, height);
        // The last row of what Properties shows without a selection, wholly in view.
        let rows: Vec<_> = h.query_all_by_label("Preferences").map(|n| n.rect().bottom()).collect();
        rows.into_iter().fold(0., f32::max)
    };
    let whole = last(None);
    assert!(whole > 600., "{whole}");
    assert_eq!(last(Some(439.)), whole);
}

#[test]
fn the_last_artboard_goes_and_comes_back() {
    let mut h = harness(app(), WIDE, false);
    properties_alone(&mut h, None);
    h.state_mut().run("window.control", json!({})).unwrap();
    h.state_mut().run("shape.rectangle", json!({"x": 100, "y": 100, "width": 240, "height": 160})).unwrap();
    h.state_mut().select_tool("artboard");
    steps(&mut h, 4);
    assert_eq!(boards(&h), 1);
    // The Delete key, with the Artboard tool.
    h.hover_at(h.state().canvas_rect.unwrap().center());
    h.key_press_modifiers(Modifiers::NONE, Key::Delete);
    steps(&mut h, 4);
    assert_eq!(boards(&h), 0);
    assert_eq!(h.state().session.active().unwrap().history.undo.last().unwrap().label, "Delete Artboard");
    h.state_mut().run("edit.undo", json!({})).unwrap();
    steps(&mut h, 4);
    assert_eq!(boards(&h), 1);
    // The Control bar's or Properties' button.
    h.state_mut().run("artboard.delete", json!({"index": 0})).unwrap();
    steps(&mut h, 4);
    let new = h.query_all_by_label("New Artboard").map(|n| n.rect().center()).next().unwrap();
    super::tests_frame::click_at(&mut h, new);
    assert_eq!(boards(&h), 1);
}

#[test]
fn every_tool_and_panel_works_on_a_free_canvas() {
    let mut h = harness(app(), WIDE, false);
    h.state_mut().run("file.newBoard", json!({})).unwrap();
    h.state_mut().run("window.control", json!({})).unwrap();
    steps(&mut h, 4);
    let canvas = h.state().canvas_rect.unwrap();
    for tool in vectorcraft_tools::catalog::all_tools().map(|t| t.id) {
        h.state_mut().select_tool(tool);
        steps(&mut h, 1);
        for (from, by) in [(vec2(-200., -150.), vec2(120., 90.)), (vec2(40., 20.), vec2(0., 0.))] {
            let at = canvas.center() + from;
            h.hover_at(at);
            steps(&mut h, 1);
            h.drag_at(at);
            steps(&mut h, 1);
            h.hover_at(at + by);
            steps(&mut h, 1);
            h.drop_at(at + by);
            steps(&mut h, 1);
        }
        h.state_mut().ui.dialog = None;
        h.key_press(Key::Escape);
        steps(&mut h, 1);
        let artboards = boards(&h);
        assert!(artboards == 0 || tool == "artboard", "{tool} added one");
        if artboards > 0 {
            h.state_mut().run("artboard.delete", json!({"indices": (0..artboards).collect::<Vec<_>>()})).unwrap();
        }
    }
    for panel in crate::state::all_panels().map(|p| p.0) {
        let mut l = layout(&h);
        l.boxes = serde_json::from_value(json!({
            "columns": [[], [{"box": {"id": 1, "tabs": [panel], "active": 0, "collapsed": false}, "height": null}]],
            "widths": [326., 311.], "floats": [],
        }))
        .unwrap();
        set_layout(&mut h, l);
    }
    assert_eq!(boards(&h), 0);
}

/// The previews, only with `LITE_CB_DIR` set.
#[test]
fn capture_the_free_canvas() {
    let Some(dir) = std::env::var_os("LITE_CB_DIR").map(std::path::PathBuf::from) else { return };
    let mut h = harness(app(), WIDE, true);
    let save = |h: &mut App, name: &str| {
        steps(h, 6);
        h.render().unwrap().save(dir.join(format!("free-{name}.png"))).unwrap();
    };
    properties_alone(&mut h, Some(439.));
    save(&mut h, "properties");
    click(&mut h, "New canvas");
    click(&mut h, "Quick canvas");
    save(&mut h, "quick");
    h.state_mut().select_tool("artboard");
    save(&mut h, "artboard-tool");
    h.state_mut().select_tool("selection");
    h.state_mut().run("shape.rectangle", json!({"x": -200, "y": -120, "width": 300, "height": 200})).unwrap();
    for _ in 0..5 {
        h.state_mut().run("appearance.addStroke", json!({})).unwrap();
    }
    save(&mut h, "drawn");
}
