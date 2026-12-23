//! Lite's Home: when it shows, what it opens and what it leaves alone.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
use super::tests_frame::{NARROW, WIDE, app, click, click_at, escape, harness, layout, on_screen, set_layout, steps};
use super::{Layout, home};
use crate::{Services, VectorcraftApp};
use egui::{Modifiers, PointerButton, Rect, Role};
use egui_kittest::{Harness, kittest::Queryable};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use vectorcraft_engine::{Session, cmd::newdoc};

type App = Harness<'static, VectorcraftApp>;

fn empty() -> VectorcraftApp {
    let services =
        Services { read: Some(Box::new(|p| std::fs::read(p).map_err(|e| e.to_string()))), reveal: Some(Box::new(|_| Ok(()))), ..Default::default() };
    VectorcraftApp::new(Session::new(), services)
}
/// Documents on disk, gone with it.
pub(super) struct Folder(PathBuf);
impl Folder {
    pub(super) fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("varos-lite-home-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
    pub(super) fn file(&self, name: &str) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, vectorcraft_format::save(&vectorcraft_doc::Document::new(120.0, 80.0), false)).unwrap();
        p.to_string_lossy().into_owned()
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn at_home(h: &App) -> bool {
    let shown = h.query_by_label("Recent files").is_some();
    assert_ne!(shown, h.query_by_label_contains("Rectangle Tool").is_some(), "Home or the canvas");
    assert_eq!(shown, h.state().canvas_rect.is_none());
    shown
}
fn open(h: &App) -> usize {
    h.state().session.documents().len()
}
fn size(h: &App) -> [f64; 2] {
    let r = h.state().session.active().unwrap().doc.artboards[0].rect;
    [r.width(), r.height()]
}
fn presets(h: &App) -> Vec<(usize, newdoc::DocSettings)> {
    let of = |(i, kind): (usize, &&str)| newdoc::category(&h.state().session, kind).unwrap().into_iter().map(move |p| (i, p));
    home::KINDS.iter().enumerate().flat_map(of).collect()
}
fn saved() -> Layout {
    Layout { edge: 3, corner: 1, ..Default::default() }
}

#[test]
fn home_shows_with_no_document_and_from_the_house() {
    for window in [WIDE, NARROW] {
        // At launch, and it makes no document.
        let mut h = harness(empty(), window, false);
        assert!(at_home(&h) && open(&h) == 0);
        assert!(h.query_by_label("Export").is_none(), "nothing to export");
        click(&mut h, "Home");
        escape(&mut h);
        assert!(at_home(&h), "there is nowhere else to go");
        // From the house, over a document; back by the house, the tab and Escape.
        set_layout(&mut h, saved());
        click(&mut h, "Social Story 1080×1920");
        assert!(!at_home(&h) && open(&h) == 1);
        assert!(layout(&h) == saved());
        let tab = |h: &App| h.ctx.read_response(egui::Id::unique(("lite-tab", h.state().session.active().unwrap().uid))).unwrap().rect.center();
        for back in 0..4 {
            click(&mut h, "Home");
            assert!(at_home(&h), "{back}");
            match back {
                0 => click(&mut h, "Home"),
                1 => escape(&mut h),
                2 => {
                    let at = tab(&h);
                    click_at(&mut h, at);
                }
                _ => {
                    h.state_mut().run("window.panel", json!({"panel": "layers"})).unwrap();
                    steps(&mut h, 3);
                }
            }
            assert!(!at_home(&h) && open(&h) == 1, "{back}");
            assert!(layout(&h) == saved(), "{back}: the panels are where they were");
        }
        // Focus mode ends there.
        h.state_mut().run("window.dock", json!({})).unwrap();
        steps(&mut h, 2);
        click(&mut h, "Home");
        click(&mut h, "Home");
        assert!(!at_home(&h));
        // The last tab closes.
        h.state_mut().run("file.close", json!({})).ok();
        steps(&mut h, 3);
        assert!(at_home(&h) && open(&h) == 0);
        assert!(layout(&h) == saved());
    }
}

#[test]
fn every_size_on_home_makes_that_canvas() {
    let mut h = harness(empty(), WIDE, false);
    let all = presets(&h);
    assert_eq!(all.len(), 25);
    let a4 = all.iter().find(|(_, p)| p.name == "A4").unwrap();
    assert_eq!(home::size(&a4.1), "210 × 297 mm");
    for (kind, preset) in all {
        if !at_home(&h) {
            click(&mut h, "Home");
        }
        let name = home::KINDS[kind];
        click(&mut h, name);
        let before = open(&h);
        let at = h.get_by_role_and_label(Role::Button, &preset.name).rect().center();
        click_at(&mut h, at);
        assert_eq!(open(&h), before + 1, "{}", preset.name);
        assert_eq!(size(&h), [preset.width, preset.height], "{}", preset.name);
        assert!(!at_home(&h));
    }
    click(&mut h, "Home");
    click(&mut h, "Custom size…");
    assert_eq!(h.state().ui.dialog.as_ref().map(|d| d.kind.as_str()), Some("newDocument"));
    escape(&mut h);
    assert!(at_home(&h));
}

#[test]
fn the_plus_button_offers_a_quick_canvas_and_the_sizes() {
    for window in [WIDE, NARROW] {
        for document in [false, true] {
            let mut h = harness(if document { app() } else { empty() }, window, false);
            let before = open(&h);
            click(&mut h, "New canvas");
            on_screen(&h, "+", 1);
            click(&mut h, "Quick canvas");
            on_screen(&h, "+", 0);
            assert_eq!(open(&h), before + 1);
            assert!(h.state().session.active().unwrap().doc.artboards.is_empty(), "a free canvas");
            for (kind, preset) in presets(&h) {
                if window == NARROW && document {
                    break;
                }
                let before = open(&h);
                click(&mut h, "New canvas");
                click(&mut h, home::KINDS[kind]);
                on_screen(&h, home::KINDS[kind], 2);
                // Several business cards: the one of this size.
                let size_label = home::size(&preset);
                let rows: Vec<Rect> = h.query_all_by_role_and_label(Role::Button, home::short(&preset.name)).map(|n| n.rect()).collect();
                let same = newdoc::category(&h.state().session, home::KINDS[kind]).unwrap();
                let nth =
                    same.iter().filter(|p| home::short(&p.name) == home::short(&preset.name)).position(|p| home::size(p) == size_label).unwrap();
                click_at(&mut h, rows[nth].center());
                assert_eq!((open(&h), size(&h)), (before + 1, [preset.width, preset.height]), "{}", preset.name);
                on_screen(&h, "chosen", 0);
            }
            click(&mut h, "New canvas");
            click(&mut h, "Custom size…");
            assert!(h.state().ui.dialog.is_some());
        }
    }
}

#[test]
fn recent_files_open_and_leave_the_list() {
    let folder = Folder::new();
    let mut app = empty();
    let (a, b, gone) = (folder.file("Alpha.varos"), folder.file("Beta.varos"), folder.file("Gone.varos"));
    std::fs::remove_file(&gone).unwrap();
    app.ui.recent_files = vec![a.clone(), b.clone(), gone.clone()];
    crate::varos::home::cache_document(&a);
    let mut h = harness(app, WIDE, false);
    set_layout(&mut h, saved());
    assert_eq!(home::pictures(&h.ctx), 1, "the one made when it was saved");
    assert!(h.query_by_role_and_label(Role::Button, "Alpha").is_some() && h.query_by_role_and_label(Role::Button, "Gone").is_some());
    // Off the list by its button, and by a right click.
    click(&mut h, "File options: Gone");
    on_screen(&h, "options", 1);
    assert!(h.query_by_label("Show in Finder").is_none(), "it isn't there");
    click(&mut h, "Remove from Recents");
    assert_eq!(h.state().ui.recent_files, [a.clone(), b.clone()]);
    assert!(h.query_by_role_and_label(Role::Button, "Gone").is_none() && at_home(&h));
    assert_eq!(home::pictures(&h.ctx), 1);
    let at = h.get_by_role_and_label(Role::Button, "Beta").rect().center();
    for pressed in [true, false] {
        h.hover_at(at);
        h.event(egui::Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        steps(&mut h, 2);
    }
    on_screen(&h, "right click", 1);
    click(&mut h, "Show in Finder");
    assert!(at_home(&h) && h.state().ui.status.is_empty(), "{}", h.state().ui.status);
    // Opened, and again from Home while it is open.
    for _ in 0..2 {
        let at = h.get_by_role_and_label(Role::Button, "Alpha").rect().center();
        click_at(&mut h, at);
        steps(&mut h, 4);
        assert!(!at_home(&h) && open(&h) == 1);
        assert_eq!(h.state().session.active().unwrap().path.as_deref(), Some(a.as_str()));
        assert!(layout(&h) == saved());
        click(&mut h, "Home");
    }
    // One that went away meanwhile says so and opens nothing.
    std::fs::remove_file(&b).unwrap();
    let at = h.get_by_role_and_label(Role::Button, "Beta").rect().center();
    click_at(&mut h, at);
    assert_eq!(open(&h), 1);
    assert!(h.state().ui.dialog.is_some() || !h.state().ui.status.is_empty(), "it says so");
}

#[test]
fn home_fits_the_window() {
    let folder = Folder::new();
    for window in [WIDE, NARROW] {
        for files in [0, 1, 30] {
            let mut app = empty();
            app.session.prefs.recent_files_count = 30;
            app.ui.recent_files = (0..files).map(|i| folder.file(&format!("A rather long file name, number {i}.varos"))).collect();
            let mut h = harness(app, window, false);
            for kind in home::KINDS {
                click(&mut h, kind);
                let all: Vec<(String, Rect)> = h
                    .query_all_by_role(Role::Button)
                    .map(|n| (egui_kittest::kittest::NodeT::accesskit_node(&n).label().unwrap_or_default().to_string(), n.rect()))
                    .collect();
                assert!(all.len() > 12);
                for (i, (name, r)) in all.iter().enumerate() {
                    assert!(r.left() >= 0. && r.right() <= window.x, "{name} {r:?}");
                    for (other, s) in &all[i + 1..] {
                        let inside = name.starts_with("File options") || other.starts_with("File options");
                        assert!(inside || !r.shrink(0.5).intersects(s.shrink(0.5)), "{name} {r:?} on {other} {s:?}");
                    }
                }
            }
        }
    }
}

/// The main menu is beside the house, on Home too.
#[test]
fn the_menu_opens_on_home() {
    let mut h = harness(empty(), NARROW, false);
    click(&mut h, "Menu");
    on_screen(&h, "menu", 1);
    assert!(h.query_by_label("Panels…").is_none(), "no canvas to put them beside");
    click(&mut h, "Search Commands…");
    assert!(h.state().ui.palette_open);
    escape(&mut h);
    let mut h = harness(app(), NARROW, false);
    click(&mut h, "Home");
    click(&mut h, "Menu");
    click(&mut h, "Panels…");
    assert!(!at_home(&h) && super::menu::panels_open(&h.ctx));
}

/// The document behind Home never changes out of sight.
#[test]
fn commands_on_home_show_the_document_they_change() {
    let mut a = app();
    a.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 300, "height": 200})).unwrap();
    let mut h = harness(a, WIDE, false);
    let before = super::tests_frame::objects(&h);
    click(&mut h, "Home");
    let tool = h.state().session.tool_id().to_string();
    for (key, modifiers) in [
        (egui::Key::Delete, Modifiers::NONE),
        (egui::Key::Backspace, Modifiers::NONE),
        (egui::Key::M, Modifiers::NONE),
        (egui::Key::Tab, Modifiers::NONE),
        (egui::Key::ArrowLeft, Modifiers::NONE),
        (egui::Key::D, Modifiers::COMMAND),
        (egui::Key::Z, Modifiers::COMMAND),
        (egui::Key::A, Modifiers::COMMAND),
    ] {
        h.key_press_modifiers(modifiers, key);
        steps(&mut h, 2);
        assert!(at_home(&h) && super::tests_frame::objects(&h) == before && h.state().session.tool_id() == tool, "{key:?}");
    }
    click(&mut h, "Menu");
    click(&mut h, "Edit");
    let undo = h.query_all_by_label_contains("Undo").next().unwrap().rect().center();
    click_at(&mut h, undo);
    steps(&mut h, 2);
    assert!(!at_home(&h));
    assert_ne!(super::tests_frame::objects(&h), before);
    // The search too, and a tool; what is not about the document leaves Home up.
    for (id, stays) in [("select.all", false), ("tool:rectangle", false), ("help.about", true), ("edit.preferences", true)] {
        if h.query_by_label("Recent files").is_none() {
            click(&mut h, "Home");
        }
        super::leave_home(h.state_mut(), id);
        steps(&mut h, 2);
        assert_eq!(at_home(&h), stays, "{id}");
    }
}
