//! What Lite's command search and menus offer: each command does something or says what it needs,
//! and none that 07 had was lost by accident.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::tests_frame::{NARROW, WIDE, app, click, escape, harness, steps};
use super::{menu, scripts, toolbar};
use crate::{VectorcraftApp, menus, menus::Item};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Left out of the menus and the search in 07 (`menu::INERT` then), and any `window.workspace…`.
const INERT_07: &[&str] = &[
    "help.gettingStarted",
    "view.screenMode",
    "window.newWindow",
    "window.taskBar",
    "window.toolbar",
    "window.toolbarAdvanced",
    "window.toolbarColumns",
];
/// Left out since: nothing in Lite answers them.
const INERT_08: &[&str] = &[
    "edit.findNext",
    "help.checkForUpdates",
    "toolbar.addTool",
    "toolbar.removeTool",
    "toolbar.reset",
    "toolbar.show",
    "ui.panelReview",
    "ui.panelReview.action",
    "ui.panelReview.inspect",
    "window.collapseDock",
    "window.floatTools",
    "window.panel.collapse",
    "window.panel.layout",
    "window.panel.move",
    "window.taskBar.pin",
    "window.taskBar.reset",
];

fn listed() -> Vec<(String, String)> {
    crate::palette::items().into_iter().map(|(label, id, _)| (id, label)).filter(|(id, _)| !id.starts_with("tool:")).collect()
}
fn offered() -> BTreeSet<String> {
    listed().into_iter().filter(|(id, label)| super::palette_lists(id, label, "x")).map(|(id, _)| id).collect()
}
/// Every command of the registry's menus with its parameters, roadmap rows aside.
/// As a click on their row runs them.
fn menu_items(tree: &[(&'static str, Vec<Item>)]) -> Vec<(String, (String, Value))> {
    fn walk(items: &[Item], out: &mut Vec<(String, (String, Value))>) {
        for it in items {
            match it {
                Item::Cmd(label, id, params) => out.push((id.to_string(), menus::click_target(label, id, params))),
                Item::Sub(_, children) => walk(children, out),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    tree.iter().for_each(|(_, items)| walk(items, &mut out));
    out
}
fn drawn() -> VectorcraftApp {
    let mut a = app();
    a.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
    a.run("shape.ellipse", json!({"x": 200, "y": 200, "width": 300, "height": 200})).unwrap();
    a.run("select.all", json!({})).unwrap();
    a.ui.status.clear();
    a
}
/// All a command can change that shows.
fn state(a: &VectorcraftApp) -> String {
    let doc = a.session.active().map(|d| (d.uid, d.revision, d.history.undo.len(), format!("{:?}", d.selection), d.path.clone(), d.is_dirty()));
    let ui = (a.ui.palette_open, a.ui.dialog.is_some(), a.ui.home, &a.ui.varos_lite_link, &a.ui.open_panel, a.view());
    let saved = [serde_json::to_string(&a.ui).unwrap(), serde_json::to_string(&a.session.prefs).unwrap()];
    format!("{doc:?} {} {ui:?} {saved:?} {}", a.session.documents().len(), a.session.tool_id())
}
/// It asked for a parameter: nothing the person choosing it can give.
fn asks_for_more(status: &str) -> bool {
    // "give" too, unless selecting something is the other way.
    let more = ["missing ", "is required", "must be", "unknown ", "no such", "`` isn't", "expected", "nothing to change", "out of range", "(see "];
    if status.contains("no text is being edited") || status.contains("fonts are missing") {
        return false;
    }
    more.iter().any(|m| status.contains(m)) || (status.contains(": give ") && !status.contains("select"))
}
/// It writes a page to a temporary folder and opens the browser.
const OPENS: &str = "file.saveForWeb.browser";
/// The one proof view of the whole process, which tests beside this one draw with; they work.
const PROOF: &[&str] = &["view.overprintPreview", "view.proofColors", "view.proofSetup", "view.separationsPreview"];
fn everyones() -> String {
    format!("{:?} {:?}", vectorcraft_color::cms::active_settings(), vectorcraft_render::proof::view())
}

#[test]
fn every_command_offered_does_something_or_says_why() {
    let (mut asks, mut silent) = (vec![], BTreeSet::new());
    let shared = everyones();
    let menu = menu_items(&menu::tree(menus::menu_tree()));
    let search = offered().into_iter().map(|id| (id.clone(), super::palette_target(&id).unwrap_or((id, json!({})))));
    for (id, (run, params)) in search.chain(menu).filter(|(id, _)| id != OPENS && !PROOF.contains(&id.as_str())) {
        let mut a = drawn();
        let before = state(&a);
        // One shown as off says why itself.
        if !menus::enabled(&a, &id) {
            continue;
        }
        menus::invoke(&mut a, &run, params.clone());
        assert_eq!(everyones(), shared, "{id} {params} changes how every document is drawn");
        if asks_for_more(&a.ui.status) {
            asks.push(format!("{id} {params}: {}", a.ui.status));
        }
        if a.ui.status.is_empty() && state(&a) == before {
            silent.insert(id);
        }
    }
    assert!(asks.is_empty(), "{asks:#?}");
    let silent: Vec<&str> = silent.iter().map(String::as_str).collect();
    assert_eq!(silent, SILENT);
}
/// Those that leave these two shapes as they are without a word: there is nothing for them to do
/// (one layer, no guide, group, link or slice; the shapes already at the front), or what they change
/// is not in [`state`] (the clipboard, a view not drawn yet, Presentation, session flags). A new
/// one belongs here only for one of those reasons.
const SILENT: &[&str] = &[
    "align.distributeHorizontalCenter",
    "align.distributeHorizontalLeft",
    "align.distributeHorizontalRight",
    "align.distributeHorizontalSpace",
    "align.distributeVerticalBottom",
    "align.distributeVerticalCenter",
    "align.distributeVerticalSpace",
    "align.distributeVerticalTop",
    "appearance.reduceToBasic",
    "artboard.copy",
    "brush.unused",
    "document.resetRulerOrigin",
    "edit.colors.overprintBlack",
    "edit.copy",
    "file.documentColorMode",
    "graphicStyle.unused",
    "importMatches.reset",
    "layer.hideOthers",
    "layer.lockOthers",
    "layer.outlineOthers",
    "layer.previewAll",
    "layer.showAll",
    "layer.unlockAll",
    "library.create",
    "links.check",
    "links.update",
    "links.updateChanged",
    "object.arrange.bringForward",
    "object.arrange.bringToFront",
    "object.arrange.sendBackward",
    "object.arrange.sendToBack",
    "object.arrange.sendToCurrentLayer",
    "object.clippingMask.release",
    "object.compoundPath.release",
    "object.distributeSpacing",
    "object.flattenTransparency",
    "object.hide.otherLayers",
    "object.lock.otherLayers",
    "object.path.cleanUp",
    "object.resetBoundingBox",
    "object.showAll",
    "object.slice.delete",
    "object.ungroup",
    "object.unlockAll",
    "paint.default",
    "paint.lastColor",
    "paint.toggleActive",
    "select.nextBelow",
    "select.reselect",
    "shortcuts.export",
    "shortcuts.reset",
    "svgInteractivity.clearEvents",
    "swatch.unused",
    "transparency.toggleNewMasksClipping",
    "transparency.toggleNewMasksInverted",
    "type.smartPunctuation",
    // Opens the colour popover, which lives outside the state this test compares.
    "ui.colorPicker",
    "view.actualSize",
    "view.fitAll",
    "view.fitArtboard",
    "view.guides.clear",
    "view.guides.lock",
    "view.presentation",
    "view.printTiling",
    "view.rotate",
    "view.rotateReset",
    "view.rotateToSelection",
    "view.slices.hide",
    "view.slices.lock",
    "view.transparencyGrid",
];

#[test]
fn no_command_was_lost_since_07() {
    let gone: BTreeSet<&str> = INERT_08.iter().copied().collect();
    let was = |id: &str| !INERT_07.contains(&id) && !id.starts_with("window.workspace");
    let search = offered();
    let mut left_out = 0;
    for (id, _) in listed() {
        assert!(was(&id) || !search.contains(&id), "{id}: nothing shows for it");
        if was(&id) && !search.contains(&id) {
            left_out += 1;
            assert!(gone.contains(id.as_str()) || scripts::needs_more(&id), "{id} went from the search");
        }
    }
    println!("search: {} offered, {left_out} fewer than 07", search.len());
    // The menus have what they had.
    let registry = menu_items(&menus::menu_tree());
    let menu: BTreeSet<String> = menu_items(&menu::tree(menus::menu_tree())).into_iter().map(|(id, _)| id).collect();
    let lost: BTreeSet<&str> = registry.iter().map(|(id, _)| id.as_str()).filter(|id| was(id) && !menu.contains(*id)).collect();
    assert!(lost.is_subset(&gone), "{lost:?}");
    println!("menus: {} commands, without {lost:?}", menu.len());
    // The lists name real commands, once and in order.
    let ids: BTreeSet<String> = listed().into_iter().map(|(id, _)| id).collect();
    assert!(scripts::SCRIPTS.is_sorted_by(|a, b| a < b));
    let unknown: Vec<_> = scripts::SCRIPTS.iter().chain(INERT_08).filter(|id| !ids.contains(**id)).collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}

/// A new command about the window, the toolbar or help is answered in Lite, or left out, on purpose.
#[test]
fn window_and_help_commands_are_all_accounted_for() {
    let about = ["window.", "toolbar.", "help.", "ui.panelReview"];
    let shown: Vec<String> = offered().into_iter().filter(|id| about.iter().any(|a| id.starts_with(a))).collect();
    assert_eq!(shown, ANSWERED);
}
const ANSWERED: &[&str] = &[
    "help.about",
    "help.commandPalette",
    "window.brushLibrary.other",
    "window.control",
    "window.dock",
    "window.editToolbar",
    "window.graphicStyleLibrary.other",
    "window.panels",
    "window.swatchLibrary.other",
    "window.symbolLibrary.other",
];

#[test]
fn edit_toolbar_is_the_strip_edit_mode() {
    for window in [WIDE, NARROW] {
        let mut h = harness(app(), window, false);
        let run = |h: &mut egui_kittest::Harness<'static, VectorcraftApp>, params: Value| {
            let on = h.state_mut().run("window.editToolbar", params).unwrap();
            steps(h, 3);
            assert_eq!(on, json!(toolbar::editing(&h.ctx)));
            assert_eq!(menus::checked(h.state(), "window.editToolbar", &json!({})), Some(on == json!(true)));
            assert!(!h.state().ui.tools_drawer);
            on == json!(true)
        };
        assert!(run(&mut h, json!({})) && !run(&mut h, json!({})));
        assert!(run(&mut h, json!({"open": true})) && run(&mut h, json!({"open": true})) && !run(&mut h, json!({"open": false})));
        // From focus mode and from Home.
        h.state_mut().run("window.dock", json!({})).unwrap();
        steps(&mut h, 2);
        assert!(run(&mut h, json!({})));
        escape(&mut h);
        assert!(!toolbar::editing(&h.ctx));
        click(&mut h, "Home");
        assert!(run(&mut h, json!({})) && h.state().canvas_rect.is_some());
    }
}

/// Those left out of the search would only ask for parameters, or show nothing for running them.
#[test]
fn nothing_useful_is_left_out_of_the_search() {
    let mut useful = vec![];
    for id in scripts::SCRIPTS {
        let mut a = drawn();
        let before = state(&a);
        if !menus::enabled(&a, id) {
            continue;
        }
        menus::invoke(&mut a, id, json!({}));
        // With a word it refused.
        if state(&a) != before && a.ui.status.is_empty() {
            useful.push(*id);
        }
    }
    // An empty dialog, three undo steps that change nothing, and 100 % (Actual Size).
    assert_eq!(useful, ["layer.setProps", "paint.setGradientGeom", "path.moveAnchors", "ui.paramDialog", "view.setZoom"]);
}
