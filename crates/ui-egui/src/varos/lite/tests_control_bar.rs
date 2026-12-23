//! Lite's Control bar and the one field: frames of the whole app and of each shared widget.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, dropping_copy_types)]
use super::tests_frame::{app, click, click_at, escape, harness, layout, popups, steps};
use super::{Id, field};
use crate::{VectorcraftApp, widgets};
use egui::accesskit::Role;
use egui::{Key, Modifiers, Rect, Shape, Ui, pos2, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use serde_json::json;

type App = Harness<'static, VectorcraftApp>;

/// The app `width` points wide (the harness puts 8 points around it) with the Control bar on.
fn open(app: VectorcraftApp, width: f32, wgpu: bool) -> App {
    let mut h = harness(app, vec2(width + 16., 916.), wgpu);
    h.state_mut().run("window.control", json!({})).unwrap();
    steps(&mut h, 4);
    h
}
fn rectangle() -> VectorcraftApp {
    let mut app = app();
    app.run("shape.rectangle", json!({"x": 200, "y": 300, "width": 600, "height": 500})).unwrap();
    app
}
fn bar(h: &App) -> Rect {
    h.ctx.read_response(Id::unique("lite-control-bar")).unwrap().rect
}

/// The previews, only with `LITE_CB_DIR` set.
#[test]
fn capture_the_control_bar_and_fields() {
    let Some(dir) = std::env::var_os("LITE_CB_DIR").map(std::path::PathBuf::from) else { return };
    let save = |h: &mut App, name: &str| {
        steps(h, 6);
        let image = h.render().unwrap();
        let (w, tall) = (image.width() - 32, image.height() - 32);
        image::imageops::crop_imm(&image, 16, 16, w, tall).to_image().save(dir.join(format!("lite-{name}.png"))).unwrap();
    };
    let mut h = open(rectangle(), 1440., true);
    save(&mut h, "cb-selected");
    h.state_mut().run("select.none", json!({})).unwrap();
    save(&mut h, "cb-none");
    for (panel, at) in [("stroke", pos2(180., 260.)), ("character", pos2(480., 260.))] {
        let text = if panel == "character" { json!({"x": 300, "y": 900, "text": "Varos", "size": 90}) } else { json!(null) };
        if panel == "character" {
            h.state_mut().run("text.create", text).unwrap();
        }
        let mut l = super::tests_frame::layout(&h);
        l.boxes.float(super::boxes::group(&[panel], 0), Rect::from_min_size(at, vec2(280., 480.)));
        super::tests_frame::set_layout(&mut h, l);
    }
    save(&mut h, "fields-text");
    h.state_mut().run("shape.rectangle", json!({"x": 200, "y": 300, "width": 600, "height": 500})).unwrap();
    save(&mut h, "fields");
    drop(h);
    let mut h = open(rectangle(), 1000., true);
    click(&mut h, "More");
    save(&mut h, "cb-narrow");
    drop(h);
    let mut h = open(rectangle(), 700., true);
    click(&mut h, "More");
    save(&mut h, "cb-700");
    drop(h);
    let mut h = open(rectangle(), 1440., true);
    h.state_mut().run("file.documentSetup", json!({})).unwrap();
    save(&mut h, "dialog-setup");
    escape(&mut h);
    h.state_mut().ui.dialog = None;
    crate::menus::invoke(h.state_mut(), "file.newDialog", json!({}));
    save(&mut h, "dialog");
    h.state_mut().ui.dialog = None;
    h.state_mut().run("tool.select", json!({"tool": "artboard"})).unwrap();
    save(&mut h, "cb-artboard");
    drop(h);
    let mut app = rectangle();
    app.session.prefs.interface_language = "ar".into();
    let mut h = open(app, 1000., true);
    click(&mut h, "المزيد");
    save(&mut h, "cb-arabic");
}

/// Every kind of field, 100 points wide.
type Kind = (&'static str, fn(&mut Ui));
const KINDS: [Kind; 18] = [
    ("num", |ui| drop(widgets::num_field_named(ui, "a", Some("a"), Some(50.), vectorcraft_doc::Unit::Points, 100.))),
    ("size", |ui| drop(widgets::size_field_named(ui, "a", Some("a"), Some(50.), vectorcraft_doc::Unit::Points, 100.))),
    ("plain", |ui| drop(widgets::plain_field_named(ui, "a", Some("a"), 50., "%", 0, 100.))),
    ("mixed", |ui| drop(widgets::mixed_field_named(ui, "a", Some("a"), None, "%", 0, 100.))),
    ("range", |ui| drop(widgets::range_field_named(ui, "a", Some("a"), 50., 0.0..=100., "%", 0, 100.))),
    ("opt", |ui| drop(widgets::opt_field_named(ui, "a", Some("a"), Some(50.), vectorcraft_doc::Unit::Points, 100.))),
    ("spin", |ui| drop(widgets::spin_field_named(ui, "a", Some("a"), Some(50.), vectorcraft_doc::Unit::Points, 100., 1., 0., &[1., 2.]))),
    ("spin, no presets", |ui| drop(widgets::spin_field_named(ui, "a", Some("a"), Some(50.), vectorcraft_doc::Unit::Points, 100., 1., 0., &[]))),
    ("spin plain", |ui| drop(widgets::spin_plain_named(ui, "a", Some("a"), 50., "%", 0, 100., 1., 0., &[50.]))),
    ("spin, mixed", |ui| drop(widgets::spin_plain_named(ui, "a", Some("a"), None, "%", 0, 100., 1., 0., &[50.]))),
    ("text", |ui| drop(widgets::text_field_named(ui, "a", Some("a"), Some("Name"), 100., 1))),
    ("hex", |ui| drop(widgets::hex_field_named(ui, "a", Some("a"), "010203"))),
    ("dropdown", |ui| drop(widgets::dropdown(ui, "a", "One", &["One", "Two"], 100.))),
    ("combo", |ui| drop(widgets::combo_named(ui, "a", Some("a"), "One", 100., false, |_| None::<()>))),
    ("raw text", |ui| drop(ui.add(egui::TextEdit::singleline(&mut String::from("Name")).desired_width(100.)))),
    ("drag value", |ui| drop(ui.add(egui::DragValue::new(&mut 50.)))),
    ("search", |ui| drop(widgets::search_field(ui, egui::Id::unique("a"), "Search"))),
    ("prefixed", |ui| {
        drop(super::control_bar::lettered(ui, "X", "X", |ui| {
            widgets::num_field_named(ui, "a", Some("a"), Some(50.), vectorcraft_doc::Unit::Points, 100.)
        }))
    }),
];

fn flat(shape: &Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(v) => v.iter().for_each(|s| flat(s, out)),
        Shape::Noop => {}
        s => out.push(s.clone()),
    }
}

/// One box, 24 high, radius 3, its text at one place, and nothing that steps.
#[test]
fn every_field_is_one_box() {
    for (name, add) in KINDS {
        for enabled in [true, false] {
            let mut h = Harness::builder().with_size(vec2(300., 80.)).with_accessibility_check(false).build_ui(move |ui| {
                crate::theme::install_fonts(ui.ctx());
                crate::theme::apply(ui.ctx(), crate::theme::Brightness::Dark);
                ui.add_enabled_ui(enabled, |ui| ui.horizontal(add));
            });
            h.run_steps(3);
            let mut shapes = vec![];
            h.output().shapes.iter().for_each(|s| flat(&s.shape, &mut shapes));
            let t = crate::theme::Tokens::get(&h.ctx);
            let boxes: Vec<_> = shapes
                .iter()
                .filter_map(|s| if let Shape::Rect(r) = s { Some(r) } else { None })
                .filter(|r| {
                    r.fill != t.panel
                        && r.rect.height() > 12.
                        && r.rect.width() < 299.
                        && (r.fill.a() > 0 || r.stroke.color.a() > 0 && r.stroke.width > 0.)
                })
                .collect();
            // The fill and the border of the same box.
            assert!(!boxes.is_empty() && boxes.iter().all(|r| r.rect == boxes[0].rect), "{name}: {boxes:?}");
            let r = boxes[0].rect;
            // egui sizes its own text field by the line of text.
            let off = if name == "raw text" { 0.5 } else { 0. };
            assert!((r.height() - field::HEIGHT).abs() <= off, "{name}: {r:?}");
            assert!(boxes.iter().all(|b| b.corner_radius == egui::CornerRadius::same(3)), "{name}: {boxes:?}");
            if enabled {
                assert!(boxes.iter().any(|b| b.fill == t.input) && boxes.iter().any(|b| b.stroke.color == t.input_border), "{name}: {boxes:?}");
            }
            let text: Vec<_> =
                shapes.iter().filter_map(|s| if let Shape::Text(t) = s { Some(t) } else { None }).filter(|t| !t.galley.text().is_empty()).collect();
            let prefix = matches!(name, "hex" | "prefixed");
            let first = text.iter().map(|t| t.pos.x).fold(f32::INFINITY, f32::min);
            // A disabled field without one value is empty.
            let empty = !enabled && matches!(name, "mixed" | "spin, mixed");
            assert!(first.is_finite() || empty, "{name}");
            if !prefix && !empty {
                assert!((first - r.left() - f32::from(field::PAD)).abs() < 0.6, "{name}: the text starts at {}", first - r.left());
            }
            for t in text {
                assert!(t.galley.job.sections.iter().all(|s| s.format.font_id.size == 12.), "{name}: {:?}", t.galley.job);
                assert!((t.pos.y + t.galley.size().y / 2. - r.center().y).abs() < 1.1, "{name}: centred");
            }
            assert!(h.query_by_label_contains("Step up").is_none(), "{name}");
        }
    }
}

/// The keys step a field with no label and with scrubbing switched off, within its limits; a preset
/// is one change.
#[test]
fn keys_and_presets_step_a_field_without_a_label() {
    struct State {
        value: f64,
        set: usize,
    }
    for scrubs in [true, false] {
        let mut h = Harness::builder().with_size(vec2(300., 300.)).with_accessibility_check(false).build_ui_state(
            move |ui, st: &mut State| {
                crate::theme::install_fonts(ui.ctx());
                crate::scrub::set_enabled(ui.ctx(), scrubs);
                ui.horizontal(|ui| {
                    field::up_to(ui, 100.);
                    if let Some(v) = widgets::spin_plain(ui, "a", Some(st.value), "%", 0, 100., 1., 0., &[25., 75.]) {
                        *st = State { value: v, set: st.set + 1 };
                    }
                });
            },
            State { value: 50., set: 0 },
        );
        h.run_steps(3);
        let r = h.get_by_role(Role::TextInput).rect();
        h.hover_at(r.center());
        h.run_steps(1);
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: r.center(), button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(1);
        }
        h.run_steps(2);
        let mut press = |key, modifiers, want: f64, set: usize| {
            h.key_press_modifiers(modifiers, key);
            h.run_steps(3);
            assert_eq!((h.state().value, h.state().set), (want, set), "scrubbing {scrubs}, {key:?} {modifiers:?}");
        };
        press(Key::ArrowUp, Modifiers::NONE, 51., 1);
        press(Key::ArrowDown, Modifiers::NONE, 50., 2);
        press(Key::ArrowUp, Modifiers::SHIFT, 60., 3);
        for (i, want) in [70., 80., 90., 100.].into_iter().enumerate() {
            press(Key::ArrowUp, Modifiers::SHIFT, want, 4 + i);
        }
        press(Key::ArrowUp, Modifiers::SHIFT, 100., 7);
        // Down to the least value, and no further.
        for (i, want) in [90., 80., 70., 60., 50., 40., 30., 20., 10., 0.].into_iter().enumerate() {
            press(Key::ArrowDown, Modifiers::SHIFT, want, 8 + i);
        }
        press(Key::ArrowDown, Modifiers::NONE, 0., 17);
        h.state_mut().set = 0;
        h.key_press(Key::Tab);
        h.run_steps(2);
        h.get_by_label("Presets").click();
        h.run_steps(3);
        h.get_by_label_contains("25").click();
        h.run_steps(3);
        assert_eq!((h.state().value, h.state().set), (25., 1), "a preset");
        // A drag on the box, there and past both ends (only when scrubbing is on).
        for (dx, want) in [(20., 35.), (400., 100.), (-900., 0.)] {
            super::tests_fields::pull(&mut h, r.center(), dx, Modifiers::NONE);
            let pos = r.center() + vec2(dx, 0.);
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
            h.run_steps(3);
            assert_eq!(h.state().value, if scrubs { want } else { 25. }, "dragged {dx}");
        }
    }
}

/// What the bar is asked to show.
fn cases() -> Vec<(&'static str, VectorcraftApp)> {
    let two = {
        let mut app = rectangle();
        app.run("shape.ellipse", json!({"x": 10, "y": 10, "width": 90.125, "height": 80.375})).unwrap();
        app.run("select.all", json!({})).unwrap();
        app
    };
    let none = {
        let mut app = rectangle();
        app.run("select.none", json!({})).unwrap();
        app
    };
    let text = {
        let mut app = app();
        app.run("text.create", json!({"x": 303.123, "y": 904.567, "text": "Varos", "size": 90})).unwrap();
        app
    };
    let tool = |id: &str| {
        let mut app = rectangle();
        app.run("tool.select", json!({"tool": id})).unwrap();
        app
    };
    let image = |run: &dyn Fn(&mut VectorcraftApp)| {
        let path = std::env::temp_dir().join(format!("lite-cb-{}-{:?}.png", std::process::id(), std::thread::current().id()));
        image::RgbImage::from_fn(40, 40, |x, _| image::Rgb([(x * 6) as u8, 90, 20])).save(&path).unwrap();
        let mut app = app();
        app.run("file.place", json!({"path": path, "at": [300, 300], "link": false})).unwrap();
        run(&mut app);
        std::fs::remove_file(path).unwrap();
        app
    };
    let run = |command: &str, params: serde_json::Value| {
        let mut app = rectangle();
        app.run(command, params).unwrap();
        app
    };
    let anchors = {
        let mut app = rectangle();
        let id = app.session.active().unwrap().selection.objects[0].0;
        app.run("select.anchors", json!({"id": id, "anchors": [[0, 0]]})).unwrap();
        app
    };
    vec![
        ("anchors", anchors),
        ("pen", tool("directSelection")),
        ("image", image(&|_| ())),
        ("crop", image(&|app| drop(app.run("ui.cropImage", json!({})).unwrap()))),
        ("trace", image(&|app| drop(app.run("imageTrace.make", json!({})).unwrap()))),
        ("envelope", run("object.envelope.makeWithWarp", json!({"style": "arc", "bend": 50}))),
        ("group", run("object.group", json!({}))),
        ("rectangle", rectangle()),
        ("two", two),
        ("none", none),
        ("text", text),
        ("artboard", tool("artboard")),
        ("mirror", tool("mirrorCut")),
        ("puppet", tool("puppetWarp")),
    ]
}

/// The controls within `r`: their names and places.
fn items<S>(h: &Harness<'_, S>, r: Rect) -> Vec<(String, Rect)> {
    let mut out = vec![];
    for role in [Role::Button, Role::TextInput, Role::ComboBox, Role::CheckBox, Role::SpinButton] {
        for n in h.query_all_by_role(role) {
            if r.contains(n.rect().center()) {
                out.push((n.accesskit_node().label().unwrap_or_default().trim().to_string(), n.rect()));
            }
        }
    }
    out
}

/// At every width: one line, nothing under the pinned buttons or cut, and what isn't in the row is
/// in "…".
#[test]
fn the_bar_holds_whole_groups_and_the_rest_is_in_its_menu() {
    for (i, (name, _)) in cases().iter().enumerate() {
        let at = |width: f32| {
            let app = cases().remove(i).1;
            open(app, width, false)
        };
        let h = at(2400.);
        let all: Vec<String> = items(&h, bar(&h)).into_iter().map(|(name, _)| name).collect();
        let hidden = |h: &App| h.ctx.data(|d| d.get_temp::<usize>(Id::unique("lite-cb-hidden"))).unwrap();
        assert_eq!(hidden(&h), 0, "{name}");
        for width in [700., 1000., 1190., 1440.] {
            let mut h = at(width);
            let r = bar(&h);
            assert_eq!(r.height(), 40., "{name} {width}");
            let shown = items(&h, r);
            let more = shown.iter().find(|(name, _)| name == "More").unwrap().1;
            let (end, limit) = h.ctx.data(|d| d.get_temp::<(f32, f32)>(Id::unique("lite-cb-row"))).unwrap();
            assert!(end <= limit + 0.5 && limit < more.left(), "{name} {width}: {end} of {limit}");
            for (item, at) in &shown {
                assert!((at.center().y - r.center().y).abs() < 1., "{name} {width}: {item} {at:?} off the line {}", r.center().y);
                assert!(r.contains_rect(*at), "{name} {width}: {item}");
                assert!(at.left() >= more.left() || at.right() <= limit + 0.5, "{name} {width}: {item} {at:?} is cut at {limit}");
            }
            // The row settled: a frame is one pass.
            let pass = h.ctx.cumulative_pass_nr();
            h.step();
            assert_eq!(h.ctx.cumulative_pass_nr(), pass + 1, "{name} {width}: the row is measured again and again");
            let mut have: Vec<String> = shown.into_iter().map(|(name, _)| name).collect();
            click(&mut h, "More");
            let menu = popups(&h);
            let menu = menu.first().unwrap_or_else(|| panic!("{name} {width}: no menu"));
            assert!(h.ctx.content_rect().contains_rect(*menu), "{name} {width}");
            have.extend(items(&h, *menu).into_iter().map(|(name, _)| name));
            for want in &all {
                assert!(have.contains(want), "{name} {width}: {want} is lost, there are {have:?}");
            }
            if hidden(&h) > 0 {
                assert!(have.len() > all.len(), "{name} {width}");
            }
            for want in ["Preferences", "Document Setup"] {
                assert!(have.iter().any(|name| name.contains(want)), "{name} {width}: {want}");
            }
        }
    }
}

/// The groups the row dropped still work in "…", and so does what the row no longer names.
#[test]
fn the_menu_reaches_what_the_row_does_not_show() {
    let undo = |h: &App| h.state().session.doc().unwrap().history.undo.len();
    let mut h = open(rectangle(), 700., false);
    assert!(items(&h, bar(&h)).iter().all(|(name, _)| name != "Y"), "Y is not in the row");
    click(&mut h, "More");
    let menu = popups(&h)[0];
    let y = items(&h, menu).into_iter().find(|(name, _)| name == "Y").unwrap().1;
    let (before, top) = (undo(&h), h.state_mut().selection_box().unwrap().rect.y0);
    click_at(&mut h, y.center());
    h.key_press(Key::ArrowUp);
    steps(&mut h, 3);
    assert_eq!((undo(&h), h.state_mut().selection_box().unwrap().rect.y0), (before + 1, top + 1.), "Y steps");
    assert!(!popups(&h).is_empty(), "and the menu stays");
    for (label, panel) in [
        ("Stroke", "stroke"),
        ("Transparency", "transparency"),
        ("Graphic Styles", "graphicStyles"),
        ("Transform", "transform"),
        ("Swatches", "swatches"),
    ] {
        let mut h = open(rectangle(), 1440., false);
        click(&mut h, "More");
        let menu = popups(&h)[0];
        let at = items(&h, menu).into_iter().find(|(name, _)| name == label).unwrap_or_else(|| panic!("{label}")).1;
        click_at(&mut h, at.center());
        steps(&mut h, 4);
        assert!(layout(&h).boxes.has(panel), "{label}");
    }
    for (label, dialog) in [("Document Setup", true), ("Preferences", true), ("Recolor Artwork", true)] {
        let mut h = open(rectangle(), 1440., false);
        click(&mut h, "More");
        let menu = popups(&h)[0];
        let at = items(&h, menu).into_iter().find(|(name, _)| name == label).unwrap_or_else(|| panic!("{label}")).1;
        click_at(&mut h, at.center());
        steps(&mut h, 4);
        assert_eq!(h.state().ui.dialog.is_some(), dialog, "{label}");
    }
}

/// In the row: the weight by key, drag and preset, each one undo step.
#[test]
fn the_rows_fields_change_the_art_once() {
    let mut h = open(rectangle(), 1440., false);
    let state = |h: &App| {
        let doc = h.state().session.doc().unwrap();
        let node = doc.doc.node(doc.selection.objects[0]).unwrap();
        (node.appearance.stroke().map(|s| s.width), f64::from(node.opacity), doc.history.undo.len())
    };
    let (_, _, undo) = state(&h);
    let find = |h: &App, label: &str, nth: usize| items(h, bar(h)).into_iter().filter(|(name, _)| name.starts_with(label)).nth(nth).unwrap().1;
    let at = |h: &App, x: f32| {
        h.query_all_by_role(Role::TextInput).map(|n| n.rect()).filter(|r| bar(h).contains(r.center())).find(|r| r.left() > x).unwrap()
    };
    let weight = at(&h, bar(&h).left());
    click_at(&mut h, weight.center());
    h.key_press(Key::ArrowUp);
    steps(&mut h, 3);
    assert_eq!(state(&h), (Some(2.), 1., undo + 1), "a key");
    escape(&mut h);
    super::tests_fields::pull(&mut h, weight.center(), 20., Modifiers::NONE);
    h.event(egui::Event::PointerButton {
        pos: weight.center() + vec2(20., 0.),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    steps(&mut h, 3);
    assert_eq!(state(&h), (Some(12.), 1., undo + 2), "a drag");
    let presets = find(&h, "Presets", 1);
    click_at(&mut h, presets.center());
    let menu = popups(&h)[0];
    let fifty = items(&h, menu).into_iter().find(|(name, _)| name.contains("50")).unwrap().1;
    click_at(&mut h, fifty.center());
    steps(&mut h, 3);
    assert_eq!(state(&h), (Some(12.), 0.5, undo + 3), "a preset");
    // No stepper anywhere.
    assert!(h.query_by_label_contains("Step up").is_none());
}

/// With Arabic strings: still one line of whole groups, and the menu opens.
#[test]
fn the_bar_holds_in_arabic() {
    for i in 0..cases().len() {
        for width in [700., 1000., 1190., 1440.] {
            let (name, mut app) = cases().remove(i);
            app.session.prefs.interface_language = "ar".into();
            let mut h = open(app, width, false);
            let r = bar(&h);
            let (end, limit) = h.ctx.data(|d| d.get_temp::<(f32, f32)>(Id::unique("lite-cb-row"))).unwrap();
            assert!(end <= limit + 0.5, "{name} {width}: {end} of {limit}");
            for (item, at) in items(&h, r) {
                assert!(r.contains_rect(at) && (at.center().y - r.center().y).abs() < 1., "{name} {width}: {item} {at:?}");
            }
            click(&mut h, "المزيد");
            assert!(items(&h, popups(&h)[0]).iter().any(|(item, _)| item == "التفضيلات"), "{name} {width}");
        }
    }
}

/// Everything the old bar showed for the same selection is in the row, in "…" or in Snapping.
#[test]
fn nothing_of_the_old_bar_is_lost() {
    // What the old bar called it, and what it is called now.
    let renamed = |name: &str| {
        match name {
            "Stroke:" => "Stroke",
            "Opacity:" => "Transparency",
            "Style:" => "Graphic Styles",
            "Character:" => "Character",
            "Transform" | "Transform:" => "Transform",
            "X:" => "X",
            "Y:" => "Y",
            "W:" => "Width",
            "H:" => "Height",
            name => name,
        }
        .to_string()
    };
    for (i, (name, _)) in cases().iter().enumerate() {
        let mut old = Harness::builder().with_size(vec2(3000., 200.)).with_accessibility_check(false).build_ui_state(
            |ui, app: &mut VectorcraftApp| {
                crate::theme::install_fonts(ui.ctx());
                ui.horizontal(|ui| crate::chrome::control_contents(app, ui, crate::varos::panel_system::Hosting::Workspace));
            },
            cases().remove(i).1,
        );
        old.run_steps(3);
        let before = items(&old, Rect::from_min_size(pos2(0., 0.), vec2(3000., 200.)));
        assert!(before.len() > 5, "{name}: {before:?}");
        let mut h = open(cases().remove(i).1, 1000., false);
        let mut now = items(&h, bar(&h));
        for button in ["More", "Snapping"] {
            let at = items(&h, bar(&h)).into_iter().find(|(name, _)| name == button).unwrap().1;
            click_at(&mut h, at.center());
            now.extend(items(&h, popups(&h)[0]));
            escape(&mut h);
        }
        for (item, _) in before {
            let want = renamed(&item);
            assert!(
                now.iter().any(|(name, _)| *name == want),
                "{name}: {item:?} is lost, there are {:?}",
                now.iter().map(|n| &n.0).collect::<Vec<_>>()
            );
        }
        for want in ["Snap to Grid", "Snap to Pixel", "Snapping", "Preferences"] {
            assert!(now.iter().any(|(name, _)| name.trim_start_matches("✓ ") == want), "{name}: {want}");
        }
    }
}

/// Dropdowns and presets inside "…" change the art once and leave the menu open.
#[test]
fn dropdowns_work_inside_the_menu() {
    let mut app = app();
    app.run("text.create", json!({"x": 303, "y": 904, "text": "Varos", "size": 90})).unwrap();
    let mut h = open(app, 700., false);
    let undo = |h: &App| h.state().session.doc().unwrap().history.undo.len();
    let size = |h: &App| {
        let doc = h.state().session.doc().unwrap();
        let vectorcraft_doc::NodeKind::Text(t) = &doc.doc.node(doc.selection.objects[0]).unwrap().kind else { panic!("text") };
        t.first_style().size
    };
    click(&mut h, "More");
    let menu = popups(&h)[0];
    let inside = |h: &App, name: &str| items(h, menu).into_iter().find(|(n, _)| n == name).map(|(_, r)| r);
    // The font, its style and size are not in the row at this width; the size has presets.
    let presets = inside(&h, "Presets").expect("a field with presets is in the menu");
    let (before, was) = (undo(&h), (size(&h), h.state().session.doc().unwrap().doc.clone()));
    click_at(&mut h, presets.center());
    let list = *popups(&h).iter().find(|r| **r != menu).expect("the presets open over the menu");
    let pick = items(&h, list).into_iter().find(|(n, _)| n.starts_with("24") || n.starts_with("50")).unwrap().1;
    click_at(&mut h, pick.center());
    steps(&mut h, 3);
    assert_eq!(undo(&h), before + 1, "one step");
    let now = h.state().session.doc().unwrap();
    assert!(size(&h) != was.0 || now.doc.layers != was.1.layers, "it changed the text");
    assert!(popups(&h).contains(&menu) || !popups(&h).is_empty(), "the menu stays");
}

/// The chips: a click opens the picker, a secondary click the swatches; a field's tooltip names it.
#[test]
fn chips_and_tooltips() {
    let find = |h: &App, label: &str| items(h, bar(h)).into_iter().find(|(name, _)| name == label).unwrap().1;
    let mut h = open(rectangle(), 1440., false);
    let fill = find(&h, "Fill");
    assert_eq!(fill.size(), vec2(24., 24.));
    super::tests_toolbar::right_click(&mut h, fill.center());
    assert!(!popups(&h).is_empty(), "the swatches");
    escape(&mut h);
    let none = popups(&h).len();
    click_at(&mut h, fill.center());
    steps(&mut h, 3);
    assert!(popups(&h).len() > none, "the picker");
    let mut h = open(rectangle(), 1440., false);
    for (nth, tip) in [(0, "Stroke Weight"), (1, "Opacity"), (4, "Width"), (5, "Height")] {
        let mut fields: Vec<Rect> = h.query_all_by_role(Role::TextInput).map(|n| n.rect()).filter(|r| bar(&h).contains(r.center())).collect();
        fields.sort_by(|a, b| a.left().total_cmp(&b.left()));
        let shown = h.query_all_by_label(tip).count();
        h.hover_at(fields[nth].center());
        for _ in 0..40 {
            h.step();
        }
        assert!(h.query_all_by_label(tip).count() > shown, "{tip}");
        h.hover_at(pos2(700., 500.));
        for _ in 0..10 {
            h.step();
        }
    }
}
