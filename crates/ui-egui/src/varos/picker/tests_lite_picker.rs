//! Lite's paint wells and the Properties artboard Fill share the same popover.
use super::*;
use egui::{Event, PointerButton};
use vectorcraft_engine::Session;

fn app() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 200, "height": 200, "artboards": 2})).unwrap();
    app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
    app.run("paint.setFill", json!({"color": "#3366cc"})).unwrap();
    app.run("paint.setStroke", json!({"color": "#112233", "focus": false})).unwrap();
    app.ui.varos_shell.enabled = true;
    app.ui.toolbar = true;
    app
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    egui_extras::install_image_loaders(&ctx);
    ctx
}

fn assert_popover(app: &VectorcraftApp) -> Rect {
    assert!(app.ui.dialog.is_none(), "Lite should not open the Color Picker dialog");
    app.ui.varos_picker_anchor.expect("popover anchor")
}

fn frame(app: &mut VectorcraftApp, ctx: &egui::Context, events: Vec<Event>, draw: fn(&mut VectorcraftApp, &mut Ui)) -> Vec<(String, Rect)> {
    let raw = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100.0, 900.0))), events, ..Default::default() };
    let mut out = ctx.run_ui(raw, |ui| draw(app, ui));
    out.textures_delta.clear();
    out.shapes
        .iter()
        .filter_map(|s| match &s.shape {
            egui::Shape::Text(t) => Some((t.galley.text().to_string(), Rect::from_min_size(t.pos, t.galley.size()))),
            _ => None,
        })
        .collect()
}

fn click(app: &mut VectorcraftApp, ctx: &egui::Context, pos: Pos2, draw: fn(&mut VectorcraftApp, &mut Ui)) {
    let button = |pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    frame(app, ctx, vec![Event::PointerMoved(pos), button(true)], draw);
    frame(app, ctx, vec![button(false)], draw);
}

fn palette(app: &mut VectorcraftApp, ui: &mut Ui) {
    popover(app, ui.ctx());
}

#[test]
fn non_gradient_paints_open_on_wheel_even_with_a_saved_square_tab() {
    let mut app = app();
    let anchor = Rect::from_min_size(pos2(900.0, 150.0), vec2(22.0, 22.0));
    app.ui.varos_picker.tab = Tab::Square;
    open_for(&mut app, false, anchor);
    assert_eq!(app.ui.varos_picker.tab, Tab::Wheel);
    assert_eq!(assert_popover(&app), anchor);
    let ctx = context();
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![], palette);
    }
    let area = ctx.memory(|m| m.area_rect(popover_id())).expect("visible picker");
    assert!((480.0..=490.0).contains(&area.width()) && (260.0..=280.0).contains(&area.height()), "{area:?}");
    app.ui.varos_picker.tab = Tab::Square;
    close(&mut app);
    open_for(&mut app, true, anchor);
    assert_eq!(app.ui.varos_picker.tab, Tab::Wheel);
    app.ui.varos_picker.tab = Tab::Sliders;
    app.run("ui.colorPicker", json!({"artboard": 0})).unwrap();
    assert_eq!(app.ui.varos_picker.tab, Tab::Wheel);
}

fn lite_rect(ctx: &egui::Context) -> Rect {
    ctx.data(|d| d.get_temp::<(Rect, u64)>(rect_id())).unwrap().0
}

fn settle_frames(app: &mut VectorcraftApp, ctx: &egui::Context) {
    for _ in 0..3 {
        frame(app, ctx, vec![], palette);
    }
}

/// Read the states published by the painted buttons, independently of the saved tab.
fn assert_header(app: &mut VectorcraftApp, ctx: &egui::Context, tab: Tab, paint: Option<&str>) {
    use egui::accesskit::{Role, Toggled};
    ctx.enable_accesskit();
    let input = egui::RawInput { screen_rect: Some(ctx.content_rect()), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| palette(app, ui));
    out.textures_delta.clear();
    let nodes = out.platform_output.accesskit_update.unwrap().nodes;
    let lit = |label: &str| {
        let node = nodes.iter().find(|(_, n)| n.role() == Role::Button && n.label() == Some(label)).unwrap_or_else(|| panic!("missing {label}"));
        node.1.toggled() == Some(Toggled::True)
    };
    assert_eq!(app.ui.varos_picker.tab, tab);
    let active: Vec<_> = ["Wheel", "Square", "Sliders", "Harmony", "Gradient"].into_iter().filter(|name| lit(name)).collect();
    assert_eq!(active, [format!("{tab:?}")]);
    for (index, label) in ["None", "Solid"].into_iter().enumerate() {
        assert_eq!(lit(label), paint == Some(label), "{label} on {tab:?}");
        let expected = lite::type_rect(lite_rect(ctx).min, index);
        let found = ctx.viewport(|vp| {
            vp.prev_pass.widgets.layers().flat_map(|(_, widgets)| widgets.iter()).any(|w| w.sense.senses_click() && w.rect == expected)
        });
        assert!(found, "{label} moved on {tab:?}");
    }
}

#[test]
fn the_fixed_type_control_works_in_every_shape_tab() {
    let mut app = app();
    let ctx = context();
    let (fill_before, stroke_before) = crate::panels::current_paints(&app);
    app.run("ui.colorPicker", json!({"stroke": false})).unwrap();
    assert_popover(&app);
    settle_frames(&mut app, &ctx);
    let first = lite_rect(&ctx);
    let type_controls = std::array::from_fn::<_, 2, _>(|i| lite::type_rect(first.min, i));
    for (i, tab) in [Tab::Wheel, Tab::Square, Tab::Sliders, Tab::Harmony].into_iter().enumerate() {
        click(&mut app, &ctx, lite::tab_rect(first.min, i).center(), palette);
        settle_frames(&mut app, &ctx);
        assert_header(&mut app, &ctx, tab, Some("Solid"));
        assert_eq!(lite_rect(&ctx), first);
        click(&mut app, &ctx, type_controls[0].center(), palette);
        assert_eq!(crate::panels::current_paints(&app), (Paint::None, stroke_before.clone()));
        assert_header(&mut app, &ctx, tab, Some("None"));
        // Press a hue band, the saturation square or the first slider while disabled.
        let field = match tab {
            Tab::Wheel => vec2(114.0, 58.0),
            Tab::Square => vec2(50.0, 100.0),
            Tab::Sliders => vec2(60.0, 106.0),
            Tab::Harmony => vec2(114.0, 91.0),
            Tab::Gradient => unreachable!(),
        };
        click(&mut app, &ctx, first.min + field, palette);
        assert!(matches!(crate::panels::current_paints(&app).0, Paint::None), "{tab:?}");
        click(&mut app, &ctx, type_controls[1].center(), palette);
        assert_eq!(crate::panels::current_paints(&app), (fill_before.clone(), stroke_before.clone()));
    }
    click(&mut app, &ctx, lite::tab_rect(first.min, 4).center(), palette);
    settle_frames(&mut app, &ctx);
    assert!(matches!(crate::panels::current_paints(&app).0, Paint::Gradient(_)));
    assert_eq!(lite_rect(&ctx), first);
    assert_header(&mut app, &ctx, Tab::Gradient, None);
    click(&mut app, &ctx, type_controls[0].center(), palette);
    assert_eq!(crate::panels::current_paints(&app), (Paint::None, stroke_before));
}

#[test]
fn buttons_switch_target_and_swap_the_two_paints_once() {
    let mut app = app();
    let ctx = context();
    let (fill, stroke) = crate::panels::current_paints(&app);
    app.run("ui.colorPicker", json!({"stroke": false})).unwrap();
    settle_frames(&mut app, &ctx);
    let first = lite_rect(&ctx);
    click(&mut app, &ctx, lite::target_rect(first.min, false).center(), palette);
    assert!(!app.session.fill_active);
    click(&mut app, &ctx, lite::target_rect(first.min, true).center(), palette);
    assert!(app.session.fill_active);
    click(&mut app, &ctx, lite::swap_rect(first.min).center(), palette);
    settle_frames(&mut app, &ctx);
    assert_eq!(crate::panels::current_paints(&app), (stroke.clone(), fill.clone()));
    assert_eq!(app.session.journal.iter().filter(|(id, _)| id == "paint.swap").count(), 1);
    close(&mut app);
    app.run("edit.undo", json!({})).unwrap();
    assert_eq!(crate::panels::current_paints(&app), (fill, stroke));
}

#[test]
fn properties_chip_and_menu_anchor_to_the_same_artboard_well() {
    let mut app = app();
    app.select_tool("artboard");
    crate::panels::artboards::select(&mut app, 1);
    let ctx = context();
    let draw = crate::panels::properties::show;
    frame(&mut app, &ctx, vec![], draw);
    let texts = frame(&mut app, &ctx, vec![], draw);
    let row = texts.iter().find(|(t, _)| t == "Fill:").unwrap().1;
    let chip = ctx.viewport(|vp| {
        vp.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, w)| w.iter())
            .filter(|w| w.sense.senses_click() && w.rect.y_range().contains(row.center().y) && w.rect.left() > row.right())
            .map(|w| w.rect)
            .min_by(|a, b| a.left().total_cmp(&b.left()))
            .unwrap()
    });
    click(&mut app, &ctx, chip.center(), draw);
    assert!(assert_popover(&app).contains(chip.center()));
    assert!(app.ui.varos_picker.artboard.is_some());
    close(&mut app);
    let list = texts.iter().find(|(t, _)| t == "None").unwrap().1;
    click(&mut app, &ctx, list.center(), draw);
    let options = frame(&mut app, &ctx, vec![], draw);
    let pick = options.iter().find(|(t, _)| t == "Color Picker…").unwrap().1;
    click(&mut app, &ctx, pick.center(), draw);
    assert!(assert_popover(&app).contains(chip.center()));
    assert!(app.ui.varos_picker.artboard.is_some());
}

#[test]
fn artboard_command_edits_only_the_requested_paper_and_none_removes_its_background() {
    let mut app = app();
    let ctx = context();
    let paints = crate::panels::current_paints(&app);
    let paper = |app: &VectorcraftApp| app.session.doc().unwrap().doc.artboards.iter().map(|a| a.color).collect::<Vec<_>>();
    assert!(app.run("ui.colorPicker", json!({"artboard": 9})).is_err());
    app.run("ui.colorPicker", json!({"artboard": 1})).unwrap();
    assert_popover(&app);
    let mut state = State::default();
    let mut apply = |app: &mut VectorcraftApp, action| {
        let view = View::read(app, &ctx);
        state.follow(&view);
        settle(app, &ctx, &mut state, &view, vec![action]);
    };
    apply(&mut app, Action::Set(Color::BLACK));
    assert_eq!(paper(&app), [None, Some(Color::BLACK)]);
    settle_frames(&mut app, &ctx);
    let rect = lite_rect(&ctx);
    let clickable =
        |r: Rect| ctx.viewport(|vp| vp.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).any(|w| w.sense.senses_click() && w.rect == r));
    assert!(clickable(lite::type_rect(rect.min, 0)));
    assert!(clickable(lite::type_rect(rect.min, 1)));
    assert!(!clickable(lite::tab_rect(rect.min, 4)));
    assert!(!clickable(lite::target_rect(rect.min, true)));
    assert!(!clickable(lite::target_rect(rect.min, false)));
    click(&mut app, &ctx, lite::type_rect(rect.min, 0).center(), palette);
    assert_eq!(paper(&app), [None, None]);
    assert_eq!(crate::panels::current_paints(&app), paints);
    close(&mut app);
    app.run("ui.colorPicker", json!({})).unwrap();
    assert_popover(&app);
    assert!(app.ui.varos_picker.artboard.is_none());
}

#[test]
fn a_small_viewport_clamps_the_picker_and_scroll_leaves_its_body_fixed() {
    let mut app = app();
    let ctx = context();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(470.0, 245.0));
    open_for(&mut app, false, Rect::from_min_size(pos2(410.0, 205.0), vec2(22.0, 22.0)));
    let mut draw = |events| {
        let raw = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        ctx.run_ui(raw, |ui| palette(&mut app, ui)).textures_delta.clear();
    };
    for _ in 0..3 {
        draw(vec![]);
    }
    let before = lite_rect(&ctx);
    assert!(screen.expand(0.5).contains_rect(before), "{before:?}");
    let widgets = || {
        ctx.viewport(|vp| {
            let mut widgets: Vec<_> =
                vp.prev_pass.widgets.layers().flat_map(|(_, w)| w.iter()).filter(|w| w.sense.senses_click()).map(|w| (w.id, w.rect)).collect();
            widgets.sort_by_key(|(id, _)| id.value());
            widgets
        })
    };
    let controls = widgets();
    draw(vec![
        Event::PointerMoved(before.center()),
        Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -360.0),
            modifiers: Default::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        },
    ]);
    draw(vec![]);
    assert_eq!(lite_rect(&ctx), before);
    assert_eq!(widgets(), controls, "wheel scrolling must not move picker controls");
}

#[test]
fn gradient_conversion_and_each_return_to_solid_are_single_undo_steps() {
    let mut app = app();
    let ctx = context();
    let solid = crate::panels::active_paint(&app);
    let undo = |app: &VectorcraftApp| app.session.doc().unwrap().history.undo.len();
    let before = undo(&app);
    open_for(&mut app, false, Rect::ZERO);
    settle_frames(&mut app, &ctx);
    let o = lite_rect(&ctx).min;
    let grad = lite::tab_rect(o, 4).center();
    click(&mut app, &ctx, grad, palette);
    assert_header(&mut app, &ctx, Tab::Gradient, None);
    let gradient = crate::panels::active_paint(&app);
    assert!(matches!(gradient, Paint::Gradient(_)));
    click(&mut app, &ctx, grad, palette);
    assert_eq!(undo(&app), before + 1);
    click(&mut app, &ctx, lite::tab_rect(o, 1).center(), palette);
    assert_header(&mut app, &ctx, Tab::Square, Some("Solid"));
    assert_eq!(crate::panels::active_paint(&app), solid);
    assert_eq!(undo(&app), before + 2);
    click(&mut app, &ctx, grad, palette);
    click(&mut app, &ctx, lite::type_rect(o, 1).center(), palette);
    assert_eq!(crate::panels::active_paint(&app), solid);
    assert_ne!(app.ui.varos_picker.tab, Tab::Gradient);
    close(&mut app);
    assert_eq!(undo(&app), before + 4);
    for expected in [gradient.clone(), solid.clone(), gradient, solid] {
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(crate::panels::active_paint(&app), expected);
    }
}

#[test]
fn opening_and_switching_targets_follow_their_paints_and_remember_the_edited_gradient() {
    let mut app = app();
    let ctx = context();
    app.run("paint.setFill", json!({"gradient":{}})).unwrap();
    app.run("gradient.selectStop", json!({"index":0})).unwrap();
    app.session.recent_colors = vec![Color::from_hex("#e45112").unwrap()];
    open_for(&mut app, false, Rect::ZERO);
    assert_eq!(app.ui.varos_picker.tab, Tab::Gradient);
    settle_frames(&mut app, &ctx);
    let o = lite_rect(&ctx).min;
    assert_header(&mut app, &ctx, Tab::Gradient, None);
    click(&mut app, &ctx, o + vec2(240., 244.), palette);
    assert_header(&mut app, &ctx, Tab::Gradient, None);
    let edited = crate::panels::active_paint(&app);
    let Paint::Gradient(ref g) = edited else { panic!("stop recoloring replaced the gradient") };
    assert_eq!(g.gradient.stops[0].color.to_hex(), "#e45112");
    assert_eq!(g.gradient.stops[1].color.to_hex(), "#000000");
    click(&mut app, &ctx, lite::target_rect(o, false).center(), palette);
    assert_header(&mut app, &ctx, Tab::Wheel, Some("Solid"));
    click(&mut app, &ctx, lite::target_rect(o, true).center(), palette);
    assert_header(&mut app, &ctx, Tab::Gradient, None);
    click(&mut app, &ctx, lite::type_rect(o, 1).center(), palette);
    click(&mut app, &ctx, lite::tab_rect(o, 4).center(), palette);
    assert_eq!(crate::panels::active_paint(&app), edited);
}

#[test]
fn gradient_presets_fit_below_the_chevron_and_inside_the_screen() {
    let mut app = app();
    let ctx = context();
    app.run("paint.setFill", json!({"gradient":{}})).unwrap();
    open_for(&mut app, false, Rect::from_min_size(pos2(1050., 845.), vec2(16., 16.)));
    settle_frames(&mut app, &ctx);
    let at = lite_rect(&ctx).min + vec2(58., 66.);
    let (id, chevron) = ctx.viewport(|vp| {
        vp.prev_pass
            .widgets
            .layers()
            .filter(|(layer, _)| layer.id == popover_id())
            .flat_map(|(_, widgets)| widgets.iter())
            .filter(|w| w.sense.senses_click() && w.rect.contains(at))
            .map(|w| (w.id, w.rect))
            .min_by(|a, b| a.1.width().total_cmp(&b.1.width()))
            .expect("gradient chevron")
    });
    click(&mut app, &ctx, chevron.center(), palette);
    settle_frames(&mut app, &ctx);
    let menu = ctx.memory(|m| m.area_rect(id.with("popup"))).expect("preset menu");
    assert!((180.0..=220.0).contains(&menu.width()), "{menu:?}");
    assert!(ctx.content_rect().contains_rect(menu), "{menu:?}");
    assert!((menu.top() - chevron.bottom()).abs() <= 5. && (menu.left() - chevron.left()).abs() <= 5., "{menu:?} vs {chevron:?}");
    let labels = frame(&mut app, &ctx, vec![], palette);
    assert!(labels.iter().any(|(name, _)| name.ends_with("Save to Swatches")), "{labels:?}");
}
