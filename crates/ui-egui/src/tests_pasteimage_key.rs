//! ⌘V through the Mac's native Edit menu: AppKit takes the key press, so the window reports neither
//! the press nor its release (egui-winit releases only keys it reported pressed). Each test hands
//! the app only the menu's key equivalent, as the desktop app does, and never a `PasteImage` event
//! or a key release of its own.

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Event, Key, KeyboardShortcut, Modifiers};
use serde_json::json;
use vectorcraft_doc::NodeKind;
use vectorcraft_engine::cmd::clipboard::{PNG, SVG, TEXT};
use vectorcraft_geom::Point;

use crate::VectorcraftApp;
use crate::native_menu::{self, Backend, MenuBar, NativeMenu};
use crate::tests_sysclip::{Board, app, blue_png, copy_elsewhere, pasted, run};

/// A native menu that reports the keys pressed.
#[derive(Clone, Default)]
struct Keys(Rc<RefCell<Vec<KeyboardShortcut>>>);

impl Backend for Keys {
    fn sync(&mut self, _: &MenuBar) {}
    fn drain(&mut self) -> Vec<native_menu::Event> {
        self.0.borrow_mut().drain(..).map(native_menu::Event::Key).collect()
    }
}

struct Mac {
    app: VectorcraftApp,
    board: Rc<RefCell<Board>>,
    keys: Keys,
    ctx: egui::Context,
    /// A text field beside the canvas, and whether it has the keyboard.
    field: String,
    typing: bool,
}

impl Mac {
    fn new() -> Self {
        let (mut app, board) = app();
        let keys = Keys::default();
        app.services.native_menu = Some(NativeMenu::new(Box::new(keys.clone())));
        let mut m = Mac { app, board, keys, ctx: egui::Context::default(), field: String::new(), typing: false };
        for _ in 0..3 {
            m.frame(vec![]);
        }
        m
    }

    /// One host iteration: the input hook, where the native menu's keys come in, then a pass.
    fn frame(&mut self, events: Vec<Event>) {
        let mut raw = egui::RawInput { events, ..Default::default() };
        self.app.raw_input_hook(&self.ctx, &mut raw);
        let (app, field, typing) = (&mut self.app, &mut self.field, self.typing);
        let mut out = self.ctx.run_ui(raw, |ui| {
            app.logic(ui.ctx());
            if typing {
                ui.add(egui::TextEdit::singleline(field).id(egui::Id::unique("field"))).request_focus();
            }
        });
        out.textures_delta.clear();
    }

    /// AppKit chose the menu item of ⌘V (and `more` modifiers); idle frames follow.
    fn paste_key(&mut self, more: Modifiers) {
        let held = Modifiers { mac_cmd: true, ..Modifiers::COMMAND | more };
        self.keys.0.borrow_mut().push(KeyboardShortcut::new(held, Key::V));
        self.frame(vec![Event::ModifiersChanged(held)]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.frame(vec![]);
    }

    fn count(&self) -> usize {
        self.app.session.active().unwrap().doc.layers[0].children().unwrap().len()
    }
}

/// The reported bug: a picture and no text on the clipboard. It lands as Edit › Paste puts it.
#[test]
fn the_native_paste_key_pastes_a_picture_once_as_the_menu_does() {
    let mut m = Mac::new();
    copy_elsewhere(&m.board, vec![(PNG, blue_png())]);
    m.frame(vec![]);
    m.paste_key(Modifiers::NONE);
    assert_eq!(m.count(), 1, "⌘V pasted the picture, once");
    let by_key = pasted(&m.app).remove(0);
    assert!(matches!(by_key.kind, NodeKind::Image(_)), "{:?}", by_key.kind);
    run(&mut m.app, "edit.paste", json!({}));
    let by_menu = pasted(&m.app).remove(0);
    assert_eq!(by_key.geometric_bounds(), by_menu.geometric_bounds());
    m.paste_key(Modifiers::NONE);
    assert_eq!(m.count(), 3, "and again on the next press");
}

/// Text and SVG still paste once each, and a text paste, from the menu or from the window itself
/// (neither reports a release), doesn't swallow the picture pasted after it.
#[test]
fn a_picture_pastes_after_text_and_svg() {
    let mut m = Mac::new();
    copy_elsewhere(&m.board, vec![(TEXT, b"Words".to_vec())]);
    m.paste_key(Modifiers::NONE);
    assert_eq!(m.count(), 1);
    assert!(matches!(pasted(&m.app)[0].kind, NodeKind::Text(_)));
    copy_elsewhere(&m.board, vec![(PNG, blue_png())]);
    m.paste_key(Modifiers::NONE);
    assert_eq!(m.count(), 2);
    assert!(matches!(pasted(&m.app)[0].kind, NodeKind::Image(_)));
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"><rect width="20" height="20" fill="#f00"/></svg>"##;
    copy_elsewhere(&m.board, vec![(SVG, svg.to_vec()), (TEXT, svg.to_vec())]);
    m.paste_key(Modifiers::NONE);
    assert_eq!(m.count(), 3);
    assert!(!matches!(pasted(&m.app)[0].kind, NodeKind::Image(_) | NodeKind::Text(_)), "the SVG's art");
    copy_elsewhere(&m.board, vec![(TEXT, b"Words".to_vec())]);
    m.frame(vec![Event::Paste("Words".into())]);
    assert_eq!(m.count(), 4);
    copy_elsewhere(&m.board, vec![(PNG, blue_png())]);
    m.paste_key(Modifiers::NONE);
    assert_eq!(m.count(), 5);
    assert!(matches!(pasted(&m.app)[0].kind, NodeKind::Image(_)));
}

/// ⇧⌘V keeps its own command for a picture: Paste in Place puts it where it was adopted, whatever
/// the modifiers are by the time the paste runs.
#[test]
fn the_native_paste_in_place_key_pastes_a_picture() {
    let mut m = Mac::new();
    copy_elsewhere(&m.board, vec![(PNG, blue_png())]);
    m.frame(vec![]);
    m.paste_key(Modifiers::SHIFT);
    assert_eq!(m.count(), 1);
    assert!(m.app.session.journal.iter().any(|(id, _)| id == "edit.pasteInPlace"));
    let center = pasted(&m.app)[0].geometric_bounds().unwrap().center();
    assert!((center - Point::new(250.0, 180.0)).hypot() < 1e-6, "{center:?}");
}

/// With a text field focused, ⌘V types the clipboard's text there, and a picture goes nowhere.
#[test]
fn the_native_paste_key_in_a_text_field_leaves_the_canvas_alone() {
    let mut m = Mac::new();
    m.typing = true;
    m.frame(vec![]);
    m.frame(vec![]);
    copy_elsewhere(&m.board, vec![(PNG, blue_png())]);
    m.paste_key(Modifiers::NONE);
    assert_eq!((m.field.as_str(), m.count()), ("", 0));
    copy_elsewhere(&m.board, vec![(TEXT, b"Words".to_vec())]);
    m.paste_key(Modifiers::NONE);
    assert_eq!((m.field.as_str(), m.count()), ("Words", 0));
}

/// The OS can advertise a browser image and its address together. Even with a non-text
/// widget focused, the native key should run the menu command without a preliminary text event.
#[test]
fn mixed_picture_and_text_paste_once_like_the_canvas_menu() {
    let mut m = Mac::new();
    copy_elsewhere(&m.board, vec![(TEXT, b"https://example.com/photo.png".to_vec()), (PNG, blue_png())]);
    let held = Modifiers { mac_cmd: true, ..Modifiers::COMMAND };
    m.keys.0.borrow_mut().push(KeyboardShortcut::new(held, Key::V));
    m.ctx.memory_mut(|memory| memory.request_focus(egui::Id::unique("canvas")));
    assert!(m.ctx.egui_wants_keyboard_input() && !m.ctx.text_edit_focused());
    let mut raw = egui::RawInput { events: vec![Event::Paste("https://example.com/photo.png".into())], ..Default::default() };
    m.app.raw_input_hook(&m.ctx, &mut raw);
    assert!(raw.events.is_empty(), "no text event or fabricated releases: {:?}", raw.events);
    m.ctx
        .run_ui(raw, |ui| {
            ui.button("Button").request_focus();
            assert!(ui.ctx().egui_wants_keyboard_input());
            m.app.logic(ui.ctx());
        })
        .textures_delta
        .clear();
    m.frame(vec![]);
    assert_eq!(m.count(), 1);
    let by_key = pasted(&m.app).remove(0);
    assert!(matches!(by_key.kind, NodeKind::Image(_)));
    crate::menus::invoke(&mut m.app, "edit.paste", json!({}));
    let by_menu = pasted(&m.app).remove(0);
    assert!(matches!(by_menu.kind, NodeKind::Image(_)));
    assert_eq!(by_key.geometric_bounds(), by_menu.geometric_bounds());
    assert_eq!(m.count(), 2);
}

#[test]
fn native_paste_into_canvas_type_uses_the_text_flavour_only() {
    use vectorcraft_tools::{PointerEvent, PointerKind};

    let mut m = Mac::new();
    m.app.select_tool("type");
    let view = m.app.view_info();
    for kind in [PointerKind::Down, PointerKind::Up] {
        m.app.session.pointer(&PointerEvent::new(kind, 100.0, 100.0), view).unwrap();
    }
    assert!(m.app.session.tool_wants_text());
    copy_elsewhere(&m.board, vec![(TEXT, b"https://example.com/photo.png".to_vec()), (PNG, blue_png())]);
    m.paste_key(Modifiers::NONE);
    m.app.select_tool("selection");
    let children = m.app.session.active().unwrap().doc.layers[0].children().unwrap();
    assert_eq!(children.len(), 1);
    let NodeKind::Text(text) = &children[0].kind else { panic!("expected text") };
    assert_eq!(text.plain_text(), "https://example.com/photo.png");
}
