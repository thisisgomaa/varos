// Varos colour picker v3 — ported from thisisgomaa/varos (MIT OR Apache-2.0).
//! Headless tests of the picker: its maths (triangle ↔ HSV, the ring, harmony rules, modes, hex),
//! its caches, one undo step per gesture (and none without a change), the mixed selection, the
//! cluster, Escape, its preferences and an idle frame asking for no repaint.

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use serde_json::json;
use vectorcraft_color::{Color, Paint};
use vectorcraft_engine::Session;

use super::wheel::{CENTER, RING_BAND, RING_R, TRIANGLE_R, in_triangle, pos_sv, ring_hit, ring_hue, ring_pos, sv_pos, vertices};
use super::*;

fn app() -> VectorcraftApp {
    let mut app = VectorcraftApp::new(Session::new(), Default::default());
    app.run("file.new", json!({"width": 200, "height": 200})).unwrap();
    app.run("shape.rectangle", json!({"x": 10, "y": 10, "width": 50, "height": 50})).unwrap();
    app.run("paint.setFill", json!({"color": "#3366cc"})).unwrap();
    // These tests drive the picker. The shell's popover (OK / Cancel) is turned on by Harness::new(true).
    app.ui.varos_shell.enabled = false;
    app
}

fn undo_len(app: &VectorcraftApp) -> usize {
    app.session.doc().unwrap().history.undo.len()
}

fn fill_hex(app: &VectorcraftApp) -> String {
    crate::panels::current_paints(app).0.color().map(|c| c.to_hex()).unwrap_or_default()
}

/// One frame of the picker, with 10 pt margins, with `events`; returns the texts drawn and their
/// centres.
fn frame(ctx: &egui::Context, app: &mut VectorcraftApp, events: Vec<Event>) -> Vec<(String, Pos2)> {
    fn texts(s: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let input = egui::RawInput { events, screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(W + 20.0, 900.0))), ..Default::default() };
    let mut out = ctx.run_ui(input, |ui| {
        if app.ui.dialog.as_ref().is_some_and(|d| d.kind == "gradientStop") {
            show_stop(app, ui);
        } else {
            show(app, ui);
        }
    });
    out.textures_delta.clear();
    let mut v = vec![];
    out.shapes.iter().for_each(|c| texts(&c.shape, &mut v));
    v
}

/// The picker's rect as last drawn.
fn picker_rect(ctx: &egui::Context) -> Rect {
    ctx.data(|d| d.get_temp::<(Rect, u64)>(rect_id())).expect("the picker was drawn").0
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

/// Press at `from`, move through `path` (a frame each), release at the last point.
fn drag(ctx: &egui::Context, app: &mut VectorcraftApp, from: Pos2, path: &[Pos2]) {
    frame(ctx, app, vec![Event::PointerMoved(from), button(from, true)]);
    for p in path {
        frame(ctx, app, vec![Event::PointerMoved(*p)]);
    }
    let end = path.last().copied().unwrap_or(from);
    frame(ctx, app, vec![button(end, false)]);
    frame(ctx, app, vec![]);
}

fn click(ctx: &egui::Context, app: &mut VectorcraftApp, at: Pos2) {
    drag(ctx, app, at, &[]);
}

/// The wheel's centre on screen (Wheel tab).
fn centre(ctx: &egui::Context) -> Pos2 {
    picker_rect(ctx).min + vec2(CENTER[0], HEADER_H + CENTER[1])
}

// ---------- maths ----------

#[test]
fn triangle_and_hsv_round_trip_at_every_hue_and_the_vertices() {
    for hi in 0..24 {
        let h = hi as f32 / 24.0;
        let [hue, white, black] = vertices(h, TRIANGLE_R);
        // The hue vertex is on the circle at the hue; white and black follow at +120° and +240°.
        assert!((ring_hue(Pos2::ZERO, hue) - h).abs() < 1e-4 || (ring_hue(Pos2::ZERO, hue) - h).abs() > 1.0 - 1e-4, "{h}");
        assert!((hue.to_vec2().length() - TRIANGLE_R).abs() < 1e-3);
        assert!(
            (ring_hue(Pos2::ZERO, white) - (h + 1.0 / 3.0).rem_euclid(1.0))
                .abs()
                .min(1.0 - (ring_hue(Pos2::ZERO, white) - (h + 1.0 / 3.0).rem_euclid(1.0)).abs())
                < 1e-4
        );
        assert!(sv_pos(h, TRIANGLE_R, 1.0, 1.0).distance(hue) < 1e-3, "full colour at the hue vertex");
        assert!(sv_pos(h, TRIANGLE_R, 0.0, 1.0).distance(white) < 1e-3, "white vertex");
        for s in [0.0, 0.5, 1.0] {
            assert!(sv_pos(h, TRIANGLE_R, s, 0.0).distance(black) < 1e-3, "black vertex");
        }
        for s in [0.05, 0.3, 0.5, 0.8, 1.0] {
            for v in [0.1, 0.4, 0.75, 1.0] {
                let p = sv_pos(h, TRIANGLE_R, s, v);
                let [s2, v2] = pos_sv(h, TRIANGLE_R, p);
                assert!((s - s2).abs() < 1e-3 && (v - v2).abs() < 1e-3, "h {h}: ({s}, {v}) → ({s2}, {v2})");
            }
        }
    }
    // Inside the triangle, not in the ring's hole around it.
    assert!(in_triangle(0.3, TRIANGLE_R, sv_pos(0.3, TRIANGLE_R, 0.5, 0.5)));
    assert!(!in_triangle(0.3, TRIANGLE_R, ring_pos(Pos2::ZERO, TRIANGLE_R - 2.0, 0.3 + 1.0 / 6.0)), "between two vertices, near the ring");
    // The triangle turns with the hue: a third of a turn moves the hue vertex onto white's place.
    assert!(vertices(0.0, TRIANGLE_R)[1].distance(vertices(1.0 / 3.0, TRIANGLE_R)[0]) < 1e-3);
    // Outside points clamp to the closest edge.
    let [s, v] = pos_sv(0.0, TRIANGLE_R, pos2(500.0, 0.0));
    assert!((s - 1.0).abs() < 1e-3 && (v - 1.0).abs() < 1e-3, "beyond the hue vertex: {s} {v}");
    let [_, v] = pos_sv(0.0, TRIANGLE_R, ring_pos(Pos2::ZERO, 500.0, 2.0 / 3.0));
    assert!(v < 1e-3, "beyond the black vertex");
}

#[test]
fn the_ring_puts_red_at_three_oclock_counter_clockwise_and_hits_its_band() {
    let c = pos2(100.0, 100.0);
    assert!(ring_hue(c, pos2(150.0, 100.0)).abs() < 1e-6, "red at three o'clock");
    assert!((ring_hue(c, pos2(100.0, 50.0)) - 0.25).abs() < 1e-6, "a quarter turn is up (counter-clockwise)");
    assert!((ring_hue(c, pos2(50.0, 100.0)) - 0.5).abs() < 1e-6);
    assert!((ring_hue(c, pos2(100.0, 150.0)) - 0.75).abs() < 1e-6);
    for i in 0..36 {
        let h = i as f32 / 36.0;
        let p = ring_pos(c, RING_R - RING_BAND / 2.0, h);
        assert!(ring_hit(c, p, RING_R, RING_BAND));
        let back = ring_hue(c, p);
        assert!((back - h).abs() < 1e-4 || (back - h).abs() > 1.0 - 1e-4, "{h} → {back}");
    }
    assert!(ring_hit(c, pos2(100.0 + RING_R, 100.0), RING_R, RING_BAND), "outer edge");
    assert!(ring_hit(c, pos2(100.0 + RING_R - RING_BAND, 100.0), RING_R, RING_BAND), "inner edge");
    assert!(!ring_hit(c, pos2(100.0 + RING_R + 0.5, 100.0), RING_R, RING_BAND), "outside");
    assert!(!ring_hit(c, pos2(100.0 + RING_R - RING_BAND - 0.5, 100.0), RING_R, RING_BAND), "inside the hole");
    assert!(!ring_hit(c, c, RING_R, RING_BAND));
    // The triangle fits inside the ring's hole.
    const { assert!(TRIANGLE_R < RING_R - RING_BAND) };
}

#[test]
fn harmony_rules_link_the_hues_and_make_six_chips() {
    let base = [0.1, 0.8, 0.9];
    let hues = |rule| harmony::linked(rule, base).iter().map(|c| (c[0] * 360.0).round() as i32).collect::<Vec<_>>();
    assert_eq!(hues(Rule::Complementary), [36, 216]);
    assert_eq!(hues(Rule::Analogous), [36, 6, 66]);
    assert_eq!(hues(Rule::Split), [36, 186, 246]);
    assert_eq!(hues(Rule::Triadic), [36, 156, 276]);
    assert_eq!(hues(Rule::Tetradic), [36, 96, 216, 276]);
    assert_eq!(hues(Rule::Square), [36, 126, 216, 306]);
    assert_eq!(harmony::linked(Rule::None, base), vec![base]);
    let mono = harmony::linked(Rule::Mono, base);
    assert_eq!(mono.len(), 4);
    assert!(mono.iter().all(|c| c[0] == base[0] && c[1] == base[1]), "one hue");
    assert!(mono.windows(2).all(|w| w[1][2] < w[0][2]), "darker steps");
    for rule in [Rule::Complementary, Rule::Analogous, Rule::Split, Rule::Triadic, Rule::Tetradic, Rule::Square, Rule::Mono, Rule::None] {
        let chips = harmony::swatches(rule, base);
        assert_eq!(chips.len(), 6, "{rule:?}");
        assert_eq!(chips[0], base, "{rule:?}: the base first");
        assert_eq!(harmony::variations(rule, base).len(), 5 * harmony::linked(rule, base).len(), "{rule:?}");
        assert!(harmony::variations(rule, base).iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    }
    // A black base keeps the Mono chips distinct (clamped brightness, no duplicates).
    let dark = harmony::swatches(Rule::Mono, [0.0, 0.5, 0.05]);
    assert!(dark.windows(2).all(|w| w[0] != w[1]));
}

#[test]
fn every_mode_round_trips_edges_greys_and_colours() {
    for mode in sliders::MODES {
        for c in [
            [0., 0., 0.],
            [1., 1., 1.],
            [0.5, 0.5, 0.5],
            [22. / 255., 22. / 255., 22. / 255.],
            [0., 35. / 255., 30. / 255.],
            [0.9, 0.2, 0.6],
            [0., 1., 0.],
            [1., 0., 0.],
        ] {
            // CMYK goes through the working CMYK profile: only colours inside its gamut come back.
            if mode == Mode::Cmyk && Color::rgb(c[0], c[1], c[2]).out_of_gamut() {
                continue;
            }
            let out = sliders::rgb(mode, sliders::values(mode, c));
            assert!(c.iter().zip(out).all(|(a, b)| (a - b).abs() <= 1.5 / 255.), "{mode:?}: {c:?} -> {out:?}");
        }
        assert_eq!(sliders::readout(&State::default(), mode).len(), if mode == Mode::Web { 1 } else { sliders::channels(mode).len() });
    }
    // HSB keeps the hue of a grey; Web snaps to the six levels.
    let mut st = State { hsva: [0.5, 0.0, 0.5, 1.0], ..Default::default() };
    assert_eq!(sliders::values_for(&st, Mode::Hsb)[0].round(), 180.0);
    sliders::adopt_channel(&mut st, Mode::Web, 0, 80.0);
    assert!((st.rgb()[0] - 102.0 / 255.0).abs() < 1e-4);
    // The CMYK sliders are colour managed: black shows its working CMYK inks, and an edit writes
    // CMYK, shown through the colour settings. Lab is naive and writes sRGB.
    let st = State { hsva: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
    assert_eq!(sliders::values_for(&st, Mode::Cmyk), sliders::inks(&Color::BLACK));
    let mut st = State::default();
    let mut inks = sliders::inks(&Color::rgb(1.0, 0.0, 0.0));
    sliders::adopt_channel(&mut st, Mode::Cmyk, 3, 50.0);
    inks[3] = 50.0;
    assert_eq!(st.out_color(), sliders::cmyk(inks));
    assert!(same(st.rgb(), sliders::cmyk(inks).to_rgb()), "{:?}", st.rgb());
    sliders::adopt_channel(&mut st, Mode::Lab, 0, 40.0);
    assert!(matches!(st.out_color(), Color::Rgb { .. }));
}

#[test]
fn hex_reads_three_six_and_eight_digits_and_writes_six() {
    assert_eq!(fields::hex_digits([1.0, 0.5, 0.0]), "FF8000");
    assert_eq!(fields::hex_digits([0.0, 0.0, 0.0]), "000000");
    assert_eq!(fields::parse_hex("FF8000"), Some(([1.0, 128.0 / 255.0, 0.0], None)));
    assert_eq!(fields::parse_hex("#ff8000"), fields::parse_hex("FF8000"));
    assert_eq!(fields::parse_hex(" fff "), Some(([1.0, 1.0, 1.0], None)));
    assert_eq!(fields::parse_hex("00000080"), Some(([0.0, 0.0, 0.0], Some(128.0 / 255.0))));
    for bad in ["", "zz", "12345", "1234567", "#gg0000", "ff80٠٠", "+12345", "##ff8000", "###fff", "##00000080"] {
        assert_eq!(fields::parse_hex(bad), None, "{bad:?}");
    }
    for c in [[0.2, 0.4, 0.6], [1.0, 1.0, 1.0], [0.0, 0.0, 0.0]] {
        let ([r, g, b], _) = fields::parse_hex(&fields::hex_digits(c)).unwrap();
        assert!(same([r, g, b], c));
    }
}

#[test]
fn meshes_are_rebuilt_only_when_the_size_or_hue_changes() {
    let mut cache = wheel::Cache::default();
    let ring = cache.ring(RING_R).vertices.as_ptr();
    let tri = cache.triangle(0.25, TRIANGLE_R).vertices.as_ptr();
    for _ in 0..32 {
        assert_eq!(cache.ring(RING_R).vertices.as_ptr(), ring);
        assert_eq!(cache.triangle(0.25, TRIANGLE_R).vertices.as_ptr(), tri);
    }
    assert_eq!(cache.builds, (1, 1));
    cache.triangle(0.5, TRIANGLE_R);
    assert_eq!(cache.builds, (1, 2), "a new hue re-tessellates the triangle only");
    cache.ring(RING_R - 1.0);
    assert_eq!(cache.builds, (2, 2));
    let start = std::time::Instant::now();
    for i in 0..1000 {
        cache.triangle(i as f32 / 1000.0, TRIANGLE_R);
    }
    assert!(start.elapsed() / 1000 < std::time::Duration::from_millis(1), "triangle rebuild under 1 ms");
    let mut tracks = sliders::Cache::default();
    let v = sliders::values(Mode::Rgb, [0.4, 0.6, 0.8]);
    let first = tracks.get(Mode::Rgb, v)[0].vertices.as_ptr();
    for _ in 0..8 {
        assert_eq!(tracks.get(Mode::Rgb, v)[0].vertices.as_ptr(), first);
    }
    assert_eq!(tracks.get(Mode::Cmyk, sliders::values(Mode::Cmyk, [0.4, 0.6, 0.8])).len(), 4);
    assert_eq!(tracks.builds, 2);
}

// ---------- the panel ----------

#[test]
fn a_drag_on_the_triangle_is_one_undo_step_and_a_press_without_change_is_none() {
    let mut app = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let before = (undo_len(&app), fill_hex(&app));
    // Idle frames write nothing.
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!((undo_len(&app), fill_hex(&app)), before, "idle");
    let c = centre(&ctx);
    let st: State = ctx.data(|d| d.get_temp(state_id())).unwrap();
    // A press and release on the colour's own marker changes nothing: no step.
    let marker = c + sv_pos(st.hsva[0], TRIANGLE_R, st.hsva[1], st.hsva[2]).to_vec2();
    click(&ctx, &mut app, marker);
    assert_eq!((undo_len(&app), fill_hex(&app)), before, "no step without a change");
    // A press outside the ring and the triangle starts no gesture.
    click(&ctx, &mut app, c + vec2(-RING_R + 3.0, -RING_R + 3.0));
    assert_eq!(undo_len(&app), before.0);
    // A drag across the triangle: live on the art while dragging, one step on release.
    let white = c + vertices(st.hsva[0], TRIANGLE_R)[1].to_vec2() * 0.9;
    let black = c + vertices(st.hsva[0], TRIANGLE_R)[2].to_vec2() * 0.9;
    frame(&ctx, &mut app, vec![Event::PointerMoved(marker), button(marker, true)]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(white)]);
    let live = fill_hex(&app);
    assert_ne!(live, before.1, "the art shows the colour while dragging");
    frame(&ctx, &mut app, vec![Event::PointerMoved(black)]);
    assert_ne!(fill_hex(&app), live);
    frame(&ctx, &mut app, vec![button(black, false)]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(undo_len(&app), before.0 + 1, "one undo step for the drag");
    let after = fill_hex(&app);
    app.run("edit.undo", json!({})).unwrap();
    assert_eq!(fill_hex(&app), before.1, "undo restores the colour");
    app.run("edit.redo", json!({})).unwrap();
    assert_eq!(fill_hex(&app), after);
    // A drag on the ring changes the hue, again one step.
    let at = |h: f32| ring_pos(c, RING_R - RING_BAND / 2.0, h);
    drag(&ctx, &mut app, at(0.1), &[at(0.3), at(0.5)]);
    assert_eq!(undo_len(&app), before.0 + 2);
    let hue = Color::from_hex(fill_hex(&app).trim_start_matches('#')).unwrap().to_hsb()[0];
    assert!((hue - 180.0).abs() < 2.0, "{hue}");
}

#[test]
fn a_mixed_selection_is_written_only_by_a_change() {
    let mut app = app();
    let b = app.run("shape.rectangle", json!({"x": 80, "y": 10, "width": 50, "height": 50})).unwrap()["id"].clone();
    app.run("select.all", json!({})).unwrap();
    app.run("paint.setFill", json!({"color": "#00ff00", "ids": [b]})).unwrap();
    let ctx = egui::Context::default();
    let undo = undo_len(&app);
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(crate::panels::mixed_paints(&app, &ctx), (true, false));
    assert_eq!(undo_len(&app), undo, "a mixed selection is left alone");
    let texts = frame(&ctx, &mut app, vec![]);
    assert!(!texts.iter().any(|(t, _)| t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())), "no hex for mixed: {texts:?}");
    let c = centre(&ctx);
    let at = |h: f32| ring_pos(c, RING_R - RING_BAND / 2.0, h);
    drag(&ctx, &mut app, at(0.6), &[at(0.62)]);
    assert_eq!(undo_len(&app), undo + 1, "one step");
    assert_eq!(crate::panels::mixed_paints(&app, &ctx), (false, false), "both objects take the colour");
}

#[test]
fn hex_field_commits_one_step_and_eight_digits_set_the_alpha() {
    let mut app = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    let field = texts.iter().find(|(t, _)| t == "3366CC").unwrap_or_else(|| panic!("hex drawn: {texts:?}")).1;
    let undo = undo_len(&app);
    let key = |k, modifiers| Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers };
    let type_hex = |app: &mut VectorcraftApp, text: &str| {
        click(&ctx, app, field);
        frame(&ctx, app, vec![key(egui::Key::A, Modifiers::COMMAND), Event::Text(text.into())]);
        frame(&ctx, app, vec![key(egui::Key::Enter, Modifiers::NONE)]);
        frame(&ctx, app, vec![]);
    };
    type_hex(&mut app, "ff8000");
    assert_eq!(fill_hex(&app), "#ff8000");
    assert_eq!(undo_len(&app), undo + 1);
    // The same colour again: no step.
    type_hex(&mut app, "FF8000");
    assert_eq!(undo_len(&app), undo + 1);
    // Eight digits: colour and alpha, one step.
    type_hex(&mut app, "00000080");
    assert_eq!(fill_hex(&app), "#000000");
    assert_eq!(undo_len(&app), undo + 2, "colour and alpha are one step");
    let alpha = read_alpha(&app, true).unwrap();
    assert!((alpha - 128.0 / 255.0).abs() < 0.01, "{alpha}");
    app.run("edit.undo", json!({})).unwrap();
    assert_eq!(fill_hex(&app), "#ff8000");
    assert!((read_alpha(&app, true).unwrap() - 1.0).abs() < 1e-6);
}

#[test]
fn the_alpha_slider_sets_the_fills_opacity_in_one_step() {
    let mut app = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(read_alpha(&app, true), Some(1.0));
    let r = picker_rect(&ctx);
    // The row under the wheel: `#`, the hex field, then the alpha track.
    let y = r.top() + HEADER_H + wheel::BODY_H + fields::ROW_H / 2.0;
    let undo = undo_len(&app);
    let id = ctx.viewport(|vp| {
        vp.prev_pass
            .widgets
            .layers()
            .flat_map(|(_, w)| w.iter())
            .find(|w| w.rect.width() == fields::ALPHA_W && (w.rect.center().y - y).abs() < 4.0)
            .map(|w| w.rect)
    });
    let track = id.expect("the alpha slider");
    drag(&ctx, &mut app, pos2(track.right() - 8.0, y), &[pos2(track.center().x, y), pos2(track.left() + 7.0 + 0.25 * (track.width() - 14.0), y)]);
    let alpha = read_alpha(&app, true).unwrap();
    assert!((alpha - 0.25).abs() < 0.02, "{alpha}");
    assert_eq!(undo_len(&app), undo + 1, "one step");
    assert_eq!(fill_hex(&app), "#3366cc", "the colour stays");
    // The stroke's opacity is its own.
    assert_eq!(read_alpha(&app, false), Some(1.0));
}

#[test]
fn the_cluster_focuses_swaps_and_sets_none() {
    let mut app = app();
    app.run("paint.setStroke", json!({"color": "#000000", "focus": false})).unwrap();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let o = picker_rect(&ctx).min + vec2(0.0, HEADER_H);
    assert!(app.session.fill_active);
    // The stroke ring, outside the fill circle.
    let ring = o + vec2(cluster::STROKE_CENTER[0], cluster::STROKE_CENTER[1] - cluster::STROKE_R + 2.0);
    assert_eq!(cluster::target_at(o, ring, true), Some(false));
    click(&ctx, &mut app, ring);
    assert!(!app.session.fill_active, "the stroke is focused");
    let fill = o + vec2(cluster::FILL_CENTER[0] + 8.0, cluster::FILL_CENTER[1] + 8.0);
    click(&ctx, &mut app, fill);
    assert!(app.session.fill_active, "the fill is focused");
    // Swap.
    let undo = undo_len(&app);
    click(&ctx, &mut app, o + vec2(cluster::SWAP_POS[0], cluster::SWAP_POS[1]));
    assert_eq!((fill_hex(&app).as_str(), undo_len(&app)), ("#000000", undo + 1), "swapped");
    // None for the focused one.
    let none = if crate::varos::lite::ENABLED {
        picker_rect(&ctx).min + vec2(W - PAD - TAB_W - TAB_GAP - 34.0, HEADER_H / 2.0)
    } else {
        o + vec2(182.0, 238.0)
    };
    click(&ctx, &mut app, none);
    assert!(matches!(crate::panels::current_paints(&app).0, Paint::None));
}

#[test]
fn escape_closes_the_popover_anywhere_and_never_undoes() {
    let mut app = app();
    let ctx = egui::Context::default();
    open_for(&mut app, false, Rect::from_min_size(pos2(10.0, 10.0), vec2(22.0, 22.0)));
    let undo = undo_len(&app);
    let esc = Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let mut output = ctx.run_ui(egui::RawInput { events: vec![Event::PointerMoved(pos2(1000.0, 1000.0)), esc], ..Default::default() }, |ui| {
        assert!(escape(&mut app, ui.ctx()));
    });
    output.textures_delta.clear(); // This input-only test has no renderer.
    assert!(app.ui.varos_picker_anchor.is_none());
    assert_eq!(undo_len(&app), undo);
}

#[test]
fn a_well_opens_the_popover_even_with_the_color_panel_visible() {
    let mut app = app();
    app.run("window.panel", json!({"panel": "color"})).unwrap();
    let anchor = Rect::from_min_size(pos2(10.0, 10.0), vec2(22.0, 22.0));
    open_for(&mut app, true, anchor);
    assert!(!app.session.fill_active);
    assert!(app.ui.dialog.is_none());
    assert_eq!(app.ui.varos_picker_anchor, Some(anchor));
    open_for(&mut app, false, anchor);
    assert!(app.session.fill_active);
    close(&mut app);
    assert_eq!(crate::menus::checked(&app, "window.panel", &json!({"panel": "color"})), Some(true));
}

#[test]
fn tabs_drawer_and_recent_colours_are_kept_and_old_profiles_load() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.ui.varos_picker.tab = Tab::Sliders;
    app.ui.varos_picker.mode = Mode::Cmyk;
    app.ui.varos_picker.harmony = Rule::Triadic;
    app.ui.varos_picker.drawer_open = true;
    app.run("paint.setFill", json!({"color": "#123456"})).unwrap();
    frame(&ctx, &mut app, vec![]);
    assert_eq!(app.ui.varos_picker.recent.first().map(String::as_str), Some("#123456"), "recent colours are kept");
    let saved: crate::UiState = serde_json::from_value(serde_json::to_value(&app.ui).unwrap()).unwrap();
    let saved = saved.sanitized();
    assert_eq!(saved.varos_picker, app.ui.varos_picker);
    // A new session shows the kept recent colours before any paint command.
    let mut fresh = VectorcraftApp::new(Session::new(), Default::default());
    fresh.ui = saved;
    assert!(fresh.session.recent_colors.is_empty());
    assert_eq!(drawer::recent(&fresh).first().map(Color::to_hex).as_deref(), Some("#123456"));
    // Profiles from before the picker, and malformed values, load with the defaults.
    let old: crate::UiState = serde_json::from_value(json!({"place_link": false})).unwrap();
    assert_eq!((old.varos_picker, old.place_link), (Prefs::default(), false));
    for junk in [json!(7), json!("wheel"), json!(null), json!([1, 2])] {
        let ui: crate::UiState = serde_json::from_value(json!({"varos_picker": junk, "place_link": false})).unwrap();
        assert_eq!((ui.varos_picker, ui.place_link), (Prefs::default(), false), "{junk}");
    }
    let ui: crate::UiState =
        serde_json::from_value(json!({"varos_picker": {"tab": "gradient", "mode": "lab", "drawer_open": "yes", "recent": ["#ff0000"]}})).unwrap();
    assert_eq!((ui.varos_picker.tab, ui.varos_picker.mode, ui.varos_picker.drawer_open), (Tab::Gradient, Mode::Lab, false), "per-field defaults");
    assert_eq!(ui.varos_picker.recent, ["#ff0000"]);
}

#[test]
fn an_idle_picker_asks_for_no_repaint() {
    let mut app = app();
    let ctx = egui::Context::default();
    egui_extras::install_image_loaders(&ctx);
    for tab in [Tab::Wheel, Tab::Sliders, Tab::Harmony] {
        app.ui.varos_picker.tab = tab;
        for _ in 0..4 {
            frame(&ctx, &mut app, vec![]);
        }
        frame(&ctx, &mut app, vec![]);
        assert!(!ctx.has_requested_repaint(), "{tab:?}: idle frames asked for a repaint: {:?}", ctx.repaint_causes());
    }
}

#[test]
fn the_picker_renders_every_tab_at_its_configured_width_in_a_harness() {
    for (tab, drawer) in [(Tab::Wheel, false), (Tab::Sliders, true), (Tab::Harmony, false), (Tab::Harmony, true), (Tab::Gradient, false)] {
        let mut app = app();
        app.ui.varos_picker.tab = tab;
        app.ui.varos_picker.drawer_open = drawer;
        let mut fonts = false;
        let mut h = egui_kittest::Harness::builder().with_size(vec2(W, 900.0)).build_ui_state(
            move |ui, app: &mut VectorcraftApp| {
                if !std::mem::replace(&mut fonts, true) {
                    crate::theme::install_fonts(ui.ctx());
                    egui_extras::install_image_loaders(ui.ctx());
                    return;
                }
                show(app, ui);
            },
            app,
        );
        h.run();
        let rect = picker_rect(&h.ctx);
        assert_eq!(rect.width(), W, "{tab:?}");
        assert_eq!(rect.height(), height(&h.state().ui.varos_picker), "{tab:?}");
    }
}

#[test]
fn the_sliders_tab_drags_a_channel_in_one_step_and_types_a_value() {
    let mut app = app();
    app.ui.varos_picker.tab = Tab::Sliders;
    app.ui.varos_picker.mode = Mode::Rgb;
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    for l in ["R", "G", "B"] {
        assert!(texts.iter().any(|(t, _)| t == l), "{l}: {texts:?}");
    }
    let o = picker_rect(&ctx).min + vec2(0.0, HEADER_H);
    let y = o.y + sliders::HEADER_H + sliders::ROW_H / 2.0;
    let left = o.x + PAD + 18.0;
    let undo = undo_len(&app);
    drag(&ctx, &mut app, pos2(left + 10.0, y), &[pos2(left + 70.0, y), pos2(left + sliders::SLIDER_W, y)]);
    assert_eq!(undo_len(&app), undo + 1);
    assert_eq!(fill_hex(&app), "#ff66cc", "R at its maximum");
    let value = frame(&ctx, &mut app, vec![]).into_iter().find(|(t, _)| t == "255").expect("the R value").1;
    let key = |k, modifiers| Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers };
    click(&ctx, &mut app, value);
    frame(&ctx, &mut app, vec![key(egui::Key::A, Modifiers::COMMAND), Event::Text("0".into())]);
    frame(&ctx, &mut app, vec![key(egui::Key::Enter, Modifiers::NONE)]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(fill_hex(&app), "#0066cc");
    assert_eq!(undo_len(&app), undo + 2);
}

// ---------- CMYK sliders write CMYK (2026-11-04) ----------

fn fill_color(app: &VectorcraftApp) -> Color {
    crate::panels::current_paints(app).0.color().expect("a solid fill")
}

/// Sliders tab, CMYK mode, two frames drawn.
fn cmyk_sliders(ctx: &egui::Context, app: &mut VectorcraftApp) {
    app.ui.varos_picker.tab = Tab::Sliders;
    app.ui.varos_picker.mode = Mode::Cmyk;
    frame(ctx, app, vec![]);
    frame(ctx, app, vec![]);
}

/// Channel `i`'s track: its left end and its centre line.
fn track(ctx: &egui::Context, i: usize) -> (f32, f32) {
    let o = picker_rect(ctx).min + vec2(0.0, HEADER_H);
    (o.x + PAD + 18.0, o.y + sliders::HEADER_H + i as f32 * sliders::ROW_H + sliders::ROW_H / 2.0)
}

/// Channel `i`'s value field rect.
fn value_field(ctx: &egui::Context, i: usize) -> Rect {
    let o = picker_rect(ctx).min + vec2(0.0, HEADER_H);
    let (left, y) = track(ctx, i);
    Rect::from_min_max(pos2(left + sliders::SLIDER_W + PAD, y - sliders::ROW_H / 2.0), pos2(o.x + W - PAD, y + sliders::ROW_H / 2.0))
}

/// The four CMYK fields' texts.
fn cmyk_fields(ctx: &egui::Context, app: &mut VectorcraftApp) -> Vec<String> {
    let texts = frame(ctx, app, vec![]);
    (0..4)
        .map(|i| {
            let r = value_field(ctx, i);
            texts.iter().find(|(_, p)| r.contains(*p)).map(|(t, _)| t.clone()).unwrap_or_else(|| panic!("field {i}: {texts:?}"))
        })
        .collect()
}

fn type_channel(ctx: &egui::Context, app: &mut VectorcraftApp, i: usize, text: &str) {
    let key = |k, modifiers| Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers };
    click(ctx, app, value_field(ctx, i).center());
    frame(ctx, app, vec![key(egui::Key::A, Modifiers::COMMAND), Event::Text(text.into())]);
    frame(ctx, app, vec![key(egui::Key::Enter, Modifiers::NONE)]);
    frame(ctx, app, vec![]);
}

/// The working CMYK inks (%) of `c`, as upstream's colour management gives them.
fn managed_inks(c: &Color) -> [f32; 4] {
    c.to_cmyk_managed(vectorcraft_color::cms::active().settings().intent).map(|v| v * 100.0)
}

#[test]
fn typed_cmyk_values_are_stored_as_cmyk_exactly() {
    let mut app = app();
    let ctx = egui::Context::default();
    cmyk_sliders(&ctx, &mut app);
    let undo = undo_len(&app);
    for (i, v) in ["12.5", "0", "100", "0"].into_iter().enumerate() {
        type_channel(&ctx, &mut app, i, v);
    }
    assert_eq!(fill_color(&app), Color::cmyk(0.125, 0.0, 1.0, 0.0), "the inks typed, as CMYK");
    // One step per value that changed: #3366cc's working CMYK has K 0 already.
    assert_eq!(undo_len(&app), undo + 3);
    assert_eq!(cmyk_fields(&ctx, &mut app), ["12.5", "0", "100", "0"], "a tenth of a percent shows");
    // The same value again writes nothing; half a percent more is a change.
    type_channel(&ctx, &mut app, 0, "12.5");
    assert_eq!(undo_len(&app), undo + 3);
    type_channel(&ctx, &mut app, 0, "13");
    assert_eq!(fill_color(&app), Color::cmyk(0.13, 0.0, 1.0, 0.0));
    assert_eq!(undo_len(&app), undo + 4);
}

#[test]
fn dragging_the_k_slider_writes_cmyk_in_one_step() {
    let mut app = app();
    let ctx = egui::Context::default();
    cmyk_sliders(&ctx, &mut app);
    let before = managed_inks(&fill_color(&app));
    let undo = undo_len(&app);
    let (left, y) = track(&ctx, 3);
    drag(&ctx, &mut app, pos2(left + 10.0, y), &[pos2(left + 70.0, y), pos2(left + sliders::SLIDER_W, y)]);
    assert_eq!(undo_len(&app), undo + 1);
    let Color::Cmyk { c, m, y, k } = fill_color(&app) else { panic!("CMYK written: {:?}", fill_color(&app)) };
    assert_eq!(k, 1.0, "K at its maximum");
    for (got, want) in [c, m, y].into_iter().zip(before) {
        assert!((got * 100.0 - want).abs() < 1e-3, "C, M and Y hold: {got} vs {want}");
    }
}

#[test]
fn an_rgb_fill_shows_its_managed_cmyk_and_a_channel_edit_makes_it_cmyk() {
    let mut app = app();
    let ctx = egui::Context::default();
    cmyk_sliders(&ctx, &mut app);
    let rgb = fill_color(&app);
    assert!(matches!(rgb, Color::Rgb { .. }));
    let undo = undo_len(&app);
    let inks = managed_inks(&rgb);
    let shown: Vec<String> = inks.iter().map(|v| format!("{:.1}", v).trim_end_matches('0').trim_end_matches('.').to_string()).collect();
    assert_eq!(cmyk_fields(&ctx, &mut app), shown, "the working CMYK conversion of {rgb:?}: {inks:?}");
    assert_eq!(undo_len(&app), undo, "showing it writes nothing");
    type_channel(&ctx, &mut app, 2, "5");
    let Color::Cmyk { c, m, y, k } = fill_color(&app) else { panic!("CMYK written: {:?}", fill_color(&app)) };
    assert_eq!(y, 0.05);
    for (got, want) in [c, m, k].into_iter().zip([inks[0], inks[1], inks[3]]) {
        assert!((got * 100.0 - want).abs() < 1e-3, "the other inks hold: {got} vs {want}");
    }
    assert_eq!(undo_len(&app), undo + 1);
}

#[test]
fn a_spot_colour_shows_its_inks_and_is_not_converted_without_an_edit() {
    let mut app = app();
    let ctx = egui::Context::default();
    app.run("swatch.new", json!({"name": "Ink", "color": {"c": 0, "m": 60, "y": 90, "k": 0}, "spot": true})).unwrap();
    app.run("paint.setFill", json!({"swatch": "Ink", "tint": 100})).unwrap();
    let linked = |app: &VectorcraftApp| matches!(crate::panels::current_paints(app).0, Paint::Solid { swatch: Some(ref s), .. } if s == "Ink");
    assert!(linked(&app));
    cmyk_sliders(&ctx, &mut app);
    let undo = undo_len(&app);
    assert_eq!(cmyk_fields(&ctx, &mut app), ["0", "60", "90", "0"], "the spot's own inks");
    // Pressing a knob without moving it writes nothing: the spot stays linked.
    let (left, y) = track(&ctx, 3);
    click(&ctx, &mut app, pos2(left, y));
    assert_eq!(undo_len(&app), undo);
    assert!(linked(&app), "still the spot");
    assert_eq!(fill_color(&app), Color::cmyk(0.0, 0.6, 0.9, 0.0));
    // An explicit edit makes it a CMYK process colour (as Classic's CMYK mode converts a tint).
    type_channel(&ctx, &mut app, 3, "10");
    assert_eq!(fill_color(&app), Color::cmyk(0.0, 0.6, 0.9, 0.1));
    assert_eq!(undo_len(&app), undo + 1);
}

#[test]
fn a_harmony_chip_and_a_recent_chip_set_the_target_in_one_step() {
    let mut app = app();
    app.ui.varos_picker.tab = Tab::Harmony;
    app.ui.varos_picker.harmony = Rule::Complementary;
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let o = picker_rect(&ctx).min + vec2(0.0, HEADER_H + harmony::STRIP_H + wheel::BODY_H);
    let undo = undo_len(&app);
    // The second chip is the complement of #3366cc.
    click(&ctx, &mut app, o + vec2(PAD + harmony::SWATCH + 4.0 + harmony::SWATCH / 2.0, harmony::ROW_H / 2.0));
    assert_eq!(fill_hex(&app), "#cc9933");
    assert_eq!(undo_len(&app), undo + 1);
    // The first recent chip is the colour before.
    app.run("paint.setFill", json!({"color": "#3366cc"})).unwrap();
    frame(&ctx, &mut app, vec![]);
    let r = picker_rect(&ctx);
    let undo = undo_len(&app);
    let row = r.bottom() - drawer::ROW_H / 2.0;
    click(&ctx, &mut app, pos2(r.left() + PAD + 16.0 + 4.0 + 8.0, row));
    assert_eq!(fill_hex(&app), "#cc9933", "the second recent colour");
    assert_eq!(undo_len(&app), undo + 1);
}

// ---------- review fixes (2026-10-20) ----------

fn stroke_hex(app: &VectorcraftApp) -> String {
    crate::panels::current_paints(app).1.color().map(|c| c.to_hex()).unwrap_or_default()
}

fn esc() -> Event {
    Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
}

/// Fix 1: Escape mid-drag commits what the drag previewed (one step) and leaves no interaction
/// open; so does putting the panel away mid-drag (the picker not drawn).
#[test]
fn escape_or_hiding_mid_drag_commits_the_gesture_and_closes_the_interaction() {
    for hide in [false, true] {
        let mut app = app();
        open_for(&mut app, false, Rect::from_min_size(pos2(10.0, 10.0), vec2(22.0, 22.0)));
        let ctx = egui::Context::default();
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
        let (undo, before) = (undo_len(&app), fill_hex(&app));
        let c = centre(&ctx);
        let at = |h: f32| ring_pos(c, RING_R - RING_BAND / 2.0, h);
        frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.1)), button(at(0.1), true)]);
        frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.3))]);
        let previewed = fill_hex(&app);
        assert_ne!(previewed, before);
        assert!(app.session.in_interaction(), "the drag previews in an interaction");
        if hide {
            // Two frames without the picker (the panel put away), the button still held.
            for _ in 0..2 {
                let _ = ctx.run_ui(egui::RawInput::default(), |ui| {
                    escape(&mut app, ui.ctx());
                });
            }
        } else {
            let _ = ctx.run_ui(egui::RawInput { events: vec![esc()], ..Default::default() }, |ui| {
                assert!(escape(&mut app, ui.ctx()));
            });
            assert!(app.ui.varos_picker_anchor.is_none(), "closed");
        }
        assert!(!app.session.in_interaction(), "hide {hide}: no interaction left open");
        assert_eq!((undo_len(&app), fill_hex(&app)), (undo + 1, previewed.clone()), "hide {hide}: one step, the previewed colour");
        // A later edit elsewhere doesn't replace it.
        app.run("shape.rectangle", json!({"x": 100, "y": 100, "width": 20, "height": 20})).unwrap();
        app.run("edit.undo", json!({})).unwrap();
        app.run("select.all", json!({})).unwrap();
        assert_eq!(fill_hex(&app), previewed, "hide {hide}");
    }
}

/// Fix 2: X pressed during a drag on the Fill: the drag keeps previewing and commits on the Fill;
/// the Stroke is untouched and stays in front as asked.
#[test]
fn a_focus_change_mid_drag_keeps_the_target_the_drag_began_on() {
    let mut app = app();
    app.run("paint.setStroke", json!({"color": "#000000", "focus": false})).unwrap();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let undo = undo_len(&app);
    let c = centre(&ctx);
    let at = |h: f32| ring_pos(c, RING_R - RING_BAND / 2.0, h);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.1)), button(at(0.1), true)]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.2))]);
    app.run("paint.toggleActive", json!({})).unwrap();
    assert!(!app.session.fill_active);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.5))]);
    let live = fill_hex(&app);
    assert_eq!(stroke_hex(&app), "#000000", "the stroke isn't previewed");
    frame(&ctx, &mut app, vec![button(at(0.5), false)]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(fill_hex(&app), live, "committed on the fill");
    assert_ne!(live, "#3366cc");
    assert_eq!(stroke_hex(&app), "#000000", "the stroke untouched");
    assert_eq!(undo_len(&app), undo + 1);
    assert!(!app.session.fill_active, "the stroke stays in front");
    let hue = Color::from_hex(live.trim_start_matches('#')).unwrap().to_hsb()[0];
    assert!((hue - 180.0).abs() < 2.0, "{hue}");
}

/// Fix 3: on a mixed selection, pressing the shown marker without moving writes nothing.
#[test]
fn pressing_the_marker_of_a_mixed_selection_writes_nothing() {
    let mut app = app();
    let b = app.run("shape.rectangle", json!({"x": 80, "y": 10, "width": 50, "height": 50})).unwrap()["id"].clone();
    app.run("select.all", json!({})).unwrap();
    app.run("paint.setFill", json!({"color": "#00ff00", "ids": [b]})).unwrap();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let undo = undo_len(&app);
    let c = centre(&ctx);
    let st: State = ctx.data(|d| d.get_temp(state_id())).unwrap();
    for at in [c + sv_pos(st.hsva[0], TRIANGLE_R, st.hsva[1], st.hsva[2]).to_vec2(), ring_pos(c, RING_R - RING_BAND / 2.0, st.hsva[0])] {
        click(&ctx, &mut app, at);
        assert_eq!(undo_len(&app), undo, "no step");
        assert_eq!(crate::panels::mixed_paints(&app, &ctx), (true, false), "still mixed");
        assert!(!app.session.in_interaction());
    }
}

/// Popover dismissal leaves the independently opened floating, card and pop-out panels intact.
#[test]
fn close_preserves_the_panel_in_a_floating_group_a_card_and_a_pop_out() {
    let shown = |app: &VectorcraftApp| crate::menus::checked(app, "window.panel", &json!({"panel": "color"})) == Some(true);
    // Floating.
    let mut app = app();
    app.run("window.panel.float", json!({"panel": "color"})).unwrap();
    assert!(crate::panel_docking::floats(&app.ui, "color"));
    assert!(shown(&app));
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    let r = picker_rect(&ctx);
    let x = pos2(r.left() + W - PAD - TAB_W / 2.0, r.top() + HEADER_H / 2.0);
    click(&ctx, &mut app, x);
    assert!(shown(&app), "the eyedropper does not close the floating Color panel");
    assert_eq!(app.session.tool_id(), "eyedropper");
    // Its card (the icon's default).
    let mut app = self::app();
    app.run("window.panel", json!({"panel": "color"})).unwrap();
    assert!(shown(&app));
    close(&mut app);
    assert!(shown(&app), "card preserved");
    // Upstream's pop-out.
    let mut app = self::app();
    app.ui.open_panel = Some("color".into());
    if shown(&app) {
        close(&mut app);
        assert!(shown(&app), "pop-out preserved");
    }
}

/// Fix 5: an alpha drag over objects whose fills sit at different places in their stacks
/// previews on all of them and commits one step.
#[test]
fn an_alpha_drag_previews_every_object_whatever_its_stack() {
    let mut app = app();
    let b = app.run("shape.rectangle", json!({"x": 80, "y": 10, "width": 50, "height": 50})).unwrap()["id"].as_u64().unwrap();
    app.run("paint.setFill", json!({"color": "#3366cc", "ids": [b]})).unwrap();
    app.run("appearance.addFill", json!({"ids": [b]})).unwrap();
    app.run("select.all", json!({})).unwrap();
    assert_eq!(alpha_groups(&app, true).len(), 2, "two stack positions");
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let undo = undo_len(&app);
    let r = picker_rect(&ctx);
    let y = r.top() + HEADER_H + wheel::BODY_H + fields::ROW_H / 2.0;
    let track = ctx
        .viewport(|vp| {
            vp.prev_pass
                .widgets
                .layers()
                .flat_map(|(_, w)| w.iter())
                .find(|w| w.rect.width() == fields::ALPHA_W && (w.rect.center().y - y).abs() < 4.0)
                .map(|w| w.rect)
        })
        .expect("the alpha slider");
    let at = |a: f32| pos2(track.left() + 7.0 + a * (track.width() - 14.0), y);
    let opacities = |app: &VectorcraftApp| {
        alpha_groups(app, true)
            .into_iter()
            .map(|(i, ids)| {
                let st = app.session.active().unwrap();
                st.doc.node(vectorcraft_doc::NodeId(ids[0])).unwrap().appearance.items[i].opacity()
            })
            .collect::<Vec<_>>()
    };
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.9)), button(at(0.9), true)]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.5))]);
    let live = opacities(&app);
    assert!(live.iter().all(|o| (o - 0.5).abs() < 0.02), "live on every object: {live:?}");
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.3))]);
    frame(&ctx, &mut app, vec![button(at(0.3), false)]);
    frame(&ctx, &mut app, vec![]);
    let done = opacities(&app);
    assert!(done.iter().all(|o| (o - 0.3).abs() < 0.02), "{done:?}");
    assert_eq!(undo_len(&app), undo + 1, "one step");
    app.run("edit.undo", json!({})).unwrap();
    assert!(opacities(&app).iter().all(|o| (o - 1.0).abs() < 1e-6));
}

/// Fix 6: movement delivered in the release frame is where the commit lands (ring, channel, alpha).
#[test]
fn the_release_frames_movement_is_committed() {
    let mut app = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    let c = centre(&ctx);
    let at = |h: f32| ring_pos(c, RING_R - RING_BAND / 2.0, h);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.1)), button(at(0.1), true)]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.3))]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at(0.5)), button(at(0.5), false)]);
    frame(&ctx, &mut app, vec![]);
    let hue = Color::from_hex(fill_hex(&app).trim_start_matches('#')).unwrap().to_hsb()[0];
    assert!((hue - 180.0).abs() < 2.0, "ring: {hue}");
    // A channel of the Sliders tab.
    app.ui.varos_picker.tab = Tab::Sliders;
    app.ui.varos_picker.mode = Mode::Rgb;
    frame(&ctx, &mut app, vec![]);
    let o = picker_rect(&ctx).min + vec2(0.0, HEADER_H);
    let y = o.y + sliders::HEADER_H + sliders::ROW_H / 2.0;
    let left = o.x + PAD + 18.0;
    frame(&ctx, &mut app, vec![Event::PointerMoved(pos2(left + 20.0, y)), button(pos2(left + 20.0, y), true)]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(pos2(left + 60.0, y))]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(pos2(left + sliders::SLIDER_W, y)), button(pos2(left + sliders::SLIDER_W, y), false)]);
    frame(&ctx, &mut app, vec![]);
    assert!(fill_hex(&app).starts_with("#ff"), "R at the release point: {}", fill_hex(&app));
}

#[test]
fn gradient_mode_applies_edits_and_converts_back_with_one_step_each() {
    let mut app = app();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    let r = picker_rect(&ctx);
    let before = undo_len(&app);
    click(&ctx, &mut app, tab_pos(r, 3));
    assert_eq!(app.ui.varos_picker.tab, Tab::Gradient);
    let Paint::Gradient(g) = crate::panels::current_paints(&app).0 else { panic!("gradient") };
    assert_eq!(g.gradient.stops.len(), 2);
    assert_eq!(undo_len(&app), before + 1);
    assert!(crate::panels::gradient::recolor_selected(&mut app, Color::rgb(1.0, 0.0, 0.0), &json!({})));
    let Paint::Gradient(g) = crate::panels::current_paints(&app).0 else { panic!("gradient") };
    assert_eq!(g.gradient.stops[0].color.to_hex(), "#ff0000");
    frame(&ctx, &mut app, vec![]);
    click(&ctx, &mut app, r.min + vec2(PAD + TAB_W / 2.0, HEADER_H / 2.0));
    assert_eq!(app.ui.varos_picker.tab, Tab::Wheel);
    assert!(matches!(crate::panels::current_paints(&app).0, Paint::Solid { .. }));
    assert_eq!(undo_len(&app), before + 3);
    app.run("edit.undo", json!({})).unwrap();
    assert!(matches!(crate::panels::current_paints(&app).0, Paint::Gradient(_)));
}

/// The real application frame, including toolbar, shell, canvas and the popover layers.
struct Harness {
    app: VectorcraftApp,
    ctx: egui::Context,
    time: f64,
    screen: egui::Vec2,
}

impl Harness {
    fn new(shell: bool) -> Self {
        let mut app = app();
        app.ui.varos_shell.enabled = shell;
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut h = Self { app, ctx, time: 0.0, screen: vec2(1400.0, 1000.0) };
        for _ in 0..5 {
            h.frame(vec![]);
        }
        h
    }
    fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
        self.time += 0.1;
        self.app.begin_host_iteration();
        let raw =
            egui::RawInput { events, time: Some(self.time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.screen)), ..Default::default() };
        let mut out = self.ctx.run_ui(raw, |ui| {
            self.app.tick(ui.ctx());
            self.app.ui(ui);
        });
        out.textures_delta.clear();
        out
    }
    fn click(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p), button(p, true)]);
        self.frame(vec![button(p, false)]);
        self.frame(vec![]);
    }
    fn well(&self, stroke: bool) -> Rect {
        self.ctx
            .data(|d| d.get_temp::<Vec<(Rect, bool, u64)>>(egui::Id::unique("picker-wells")))
            .unwrap()
            .into_iter()
            .filter(|(r, s, _)| *s == stroke && r.left() < 70.0)
            .max_by(|a, b| a.0.top().total_cmp(&b.0.top()))
            .unwrap()
            .0
    }
}

#[test]
fn toolbar_popover_anchor_dismiss_escape_and_target_switch_in_both_shells() {
    for shell in [false, true] {
        let mut h = Harness::new(shell);
        let fill = h.well(false);
        h.click(fill.left_top() + vec2(3.0, 3.0));
        assert_eq!(h.app.ui.varos_picker_anchor, Some(fill));
        let r = picker_rect(&h.ctx);
        let stroke = h.well(true);
        // Under the Fill/Stroke pair when it fits, else beside it; never over the other well.
        let pair = fill.union(stroke);
        assert!(!r.intersects(pair), "{r:?} {pair:?}");
        if shell {
            assert!(r.left() >= 40.0 + 6.0 && r.top() <= pair.top() + 1.0, "clear of the tool strip: {r:?}");
        } else if (r.top() - (pair.bottom() + 4.0)).abs() < 1.0 {
            assert!((r.left() - pair.left()).abs() < 1.0, "below: {r:?} {pair:?}");
        } else {
            assert!((r.left() - (pair.right() + 4.0)).abs() < 1.0 && r.top() <= pair.top() + 1.0, "beside: {r:?} {pair:?}");
        }
        assert!((r.width() - W).abs() < 1.0);
        h.click(stroke.right_bottom() - vec2(3.0, 3.0));
        assert!(!h.app.session.fill_active, "shell={shell} stroke={stroke:?}");
        assert_eq!(h.app.ui.varos_picker_anchor, Some(stroke));
        let selection = h.app.session.active().unwrap().selection.clone();
        let canvas = h.app.canvas_rect.unwrap();
        h.click(canvas.center());
        if shell {
            assert!(h.app.ui.varos_picker_anchor.is_some(), "an outside click leaves the shell popover open");
        } else {
            assert!(h.app.ui.varos_picker_anchor.is_none());
        }
        if !shell {
            assert_eq!(h.app.session.active().unwrap().selection.objects, selection.objects);
        }
        h.click(fill.left_top() + vec2(3.0, 3.0));
        h.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        assert!(h.app.ui.varos_picker_anchor.is_none());
    }
}

fn labelled(out: &egui::FullOutput, label: &str) -> Option<Pos2> {
    fn walk(s: &egui::Shape, label: &str, out: &mut Option<Pos2>) {
        match s {
            egui::Shape::Text(t) if t.galley.text() == label => *out = Some(t.pos + t.galley.rect.center().to_vec2()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, label, out)),
            _ => {}
        }
    }
    let mut at = None;
    for c in &out.shapes {
        walk(&c.shape, label, &mut at);
    }
    at
}

#[test]
fn shell_palette_moves_and_closes_without_blocking_the_canvas() {
    let mut h = Harness::new(true);
    h.screen = vec2(1440.0, 900.0);
    for _ in 0..4 {
        h.frame(vec![]);
    }
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    let out = h.frame(vec![]);
    let id = popover_id();
    let pop = egui::AreaState::load(&h.ctx, id).unwrap().rect();
    assert!(pop.top() >= 0.0 && pop.bottom() <= 901.0, "{pop:?}");
    assert!(labelled(&out, "OK").is_none() && labelled(&out, "Cancel").is_none());
    let grip = h.ctx.read_response(id.with("move")).unwrap().rect.center();
    let to = grip + vec2(130.0, -60.0);
    h.frame(vec![Event::PointerMoved(grip), button(grip, true)]);
    for k in 1..=8 {
        h.frame(vec![Event::PointerMoved(grip + (to - grip) * (k as f32 / 8.0))]);
    }
    h.frame(vec![button(to, false)]);
    h.frame(vec![]);
    let moved = egui::AreaState::load(&h.ctx, id).unwrap().rect();
    assert!((moved.left() - pop.left() - 130.0).abs() < 2.0, "{pop:?} -> {moved:?}");
    assert!((moved.top() - pop.top() + 60.0).abs() < 2.0, "{pop:?} -> {moved:?}");
    let canvas = h.app.canvas_rect.unwrap();
    let outside = canvas.right_bottom() - vec2(20.0, 20.0);
    assert!(!moved.contains(outside));
    assert!(!h.app.session.active().unwrap().selection.objects.is_empty());
    h.click(outside);
    assert!(h.app.ui.varos_picker_anchor.is_some());
    assert!(h.app.session.active().unwrap().selection.objects.is_empty(), "canvas selection works while palette stays open");
    picker_fill(&mut h.app, "#abcdef");
    h.frame(vec![]);
    let close = h.ctx.read_response(id.with("close")).unwrap().rect.center();
    h.click(close);
    assert!(h.app.ui.varos_picker_anchor.is_none());
    assert_eq!(fill_hex(&h.app), "#abcdef");
    assert!(!group_open(&h.app));
}

fn group_open(app: &VectorcraftApp) -> bool {
    app.ui.varos_picker_group || app.session.active().is_some_and(|d| d.undo_group.is_some())
}

/// `paint.setFill` as the picker would issue it, so it stays inside the open popover group.
fn picker_fill(app: &mut VectorcraftApp, color: &str) {
    let _hold = PickerCmd::enter();
    app.run("paint.setFill", json!({"color": color})).unwrap();
}

#[test]
fn every_popover_close_ends_the_undo_group_and_cancel_reverts_only_picker_edits() {
    let mut h = Harness::new(true);
    let fill = h.well(false);
    let original = fill_hex(&h.app);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    assert!(group_open(&h.app), "opening the popover begins a group");
    picker_fill(&mut h.app, "#111111");
    picker_fill(&mut h.app, "#222222");
    // Explicit dismissal commits the picker edits and ends its owned group.
    close(&mut h.app);
    h.frame(vec![]);
    assert!(h.app.ui.varos_picker_anchor.is_none());
    assert!(!group_open(&h.app), "close leaves no open group");
    assert_eq!(fill_hex(&h.app), "#222222");
    h.app.run("paint.setFill", json!({"color": "#778899"})).unwrap();
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(fill_hex(&h.app), "#222222", "the edit after an explicit close is its own step");
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(fill_hex(&h.app), original, "the picker edits were one step");

    // A screen mode that hides the toolbar closes the popover and the group.
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    assert!(group_open(&h.app));
    h.app.ui.screen_mode = 3;
    h.frame(vec![]);
    assert!(h.app.ui.varos_picker_anchor.is_none());
    assert!(!group_open(&h.app), "hiding the toolbar ends the group");
    h.app.ui.screen_mode = 0;
    h.frame(vec![]);
    h.app.ui.toolbar = false;
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    assert!(h.app.ui.varos_picker_anchor.is_none() && !group_open(&h.app), "a hidden toolbar does not leave a group open");
    h.app.ui.toolbar = true;
    h.frame(vec![]);
    let fill = h.well(false);

    // A hex-with-alpha edit stays in the group, so Cancel reverts the colour and the alpha.
    let fallback = fill_hex(&h.app);
    let alpha_before = read_alpha(&h.app, true);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    let out = h.frame(vec![]);
    let mut texts = Vec::new();
    fn walk(s: &egui::Shape, out: &mut Vec<(String, Pos2)>) {
        match s {
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.pos + t.galley.rect.center().to_vec2())),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    for c in &out.shapes {
        walk(&c.shape, &mut texts);
    }
    let shown = fallback.trim_start_matches('#').to_ascii_uppercase();
    let field = texts.iter().find(|(t, _)| t.eq_ignore_ascii_case(&shown)).map(|(_, p)| *p).unwrap_or_else(|| panic!("hex field: {texts:?}"));
    let key = |k, modifiers| Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers };
    h.click(field);
    h.frame(vec![key(egui::Key::A, Modifiers::COMMAND), Event::Text("11223380".into())]);
    h.frame(vec![key(egui::Key::Enter, Modifiers::NONE)]);
    h.frame(vec![]);
    assert_eq!(fill_hex(&h.app), "#112233");
    assert_ne!(read_alpha(&h.app, true), alpha_before, "eight digits set the alpha");
    h.frame(vec![]);
    h.frame(vec![esc()]);
    assert!(!group_open(&h.app), "Cancel ends the group");
    assert_eq!(fill_hex(&h.app), fallback, "Cancel reverts the hex colour");
    assert_eq!(read_alpha(&h.app, true), alpha_before, "and the alpha");

    // Nothing selected: Cancel restores the default fill colour.
    h.app.run("select.none", json!({})).unwrap();
    let fallback = fill_hex(&h.app);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    picker_fill(&mut h.app, "#abcabc");
    assert_eq!(fill_hex(&h.app), "#abcabc");
    h.frame(vec![]);
    h.frame(vec![esc()]);
    assert_eq!(fill_hex(&h.app), fallback, "Cancel with no selection restores the default fill");
    assert!(!group_open(&h.app));

    // An outside command splits the group: Cancel reverts only the picker edits after it.
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    picker_fill(&mut h.app, "#333333");
    h.app.run("paint.setFill", json!({"color": "#444444"})).unwrap();
    h.frame(vec![]);
    picker_fill(&mut h.app, "#555555");
    h.frame(vec![]);
    h.frame(vec![esc()]);
    assert_eq!(fill_hex(&h.app), "#444444", "Cancel reverts the picker edit and leaves the outside command");
    assert!(!group_open(&h.app));
}

#[test]
fn picker_accessibility_has_gradient_mode_without_close_or_navigation_button() {
    use egui_kittest::kittest::Queryable;
    let mut fonts = false;
    let mut h = egui_kittest::Harness::builder().with_size(vec2(600.0, 700.0)).with_accessibility_check(false).build_ui_state(
        move |ui, app: &mut VectorcraftApp| {
            if !std::mem::replace(&mut fonts, true) {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            if app.ui.varos_picker_anchor.is_none() {
                open_for(app, false, Rect::from_min_size(pos2(20.0, 20.0), vec2(22.0, 22.0)));
            }
            popover(app, ui.ctx());
        },
        app(),
    );
    h.run_steps(4);
    let _ = h.get_by_role_and_label(egui::accesskit::Role::Button, "Gradient");
    let _ = h.get_by_role_and_label(egui::accesskit::Role::Button, "Wheel");
    assert!(h.query_by_label("Close").is_none());
    assert!(h.query_by_label("×").is_none());
    assert!(h.query_by_label("Gradient… — open Gradient panel").is_none());
}

#[test]
fn docked_color_body_stays_available_in_both_shells() {
    for shell in [false, true] {
        let mut h = Harness::new(shell);
        h.app.run("window.panel", json!({"panel":"color"})).unwrap();
        if !shell {
            h.app.run("window.panel.dock", json!({"panel":"color", "anchor":"properties", "zone":"tab"})).unwrap();
        }
        for _ in 0..4 {
            h.frame(vec![]);
        }
        assert!(crate::varos::color_panel::content_height(&h.ctx).is_some_and(|height| height > 100.0), "the side slider panel is drawn");
        assert!(h.app.ui.varos_picker_anchor.is_none());
        let well = h.well(false);
        h.click(well.left_top() + vec2(3.0, 3.0));
        assert_eq!(h.app.ui.varos_picker_anchor, Some(well));
    }
}

fn capture(app: &mut VectorcraftApp, width: u32, height: u32, density: f32, open_picker: bool, presets: bool) -> Vec<u8> {
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    crate::theme::apply(&ctx, crate::theme::Brightness::Dark);
    egui_extras::install_image_loaders(&ctx);
    app.fonts_ready = true;
    app.canvas.worker_started = true;
    let mut textures = std::collections::HashMap::<egui::TextureId, egui::ColorImage>::new();
    let mut shot = None;
    for frame in 0..if presets { 13 } else { 6 } {
        let mut raw = egui::RawInput {
            time: Some(100.0 + 0.05 * frame as f64),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width as f32, height as f32))),
            max_texture_side: Some(8192),
            ..Default::default()
        };
        raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(density);
        if frame == 3 && open_picker {
            let well = ctx
                .data(|d| d.get_temp::<Vec<(Rect, bool, u64)>>(egui::Id::unique("picker-wells")))
                .unwrap_or_default()
                .into_iter()
                .filter(|(r, stroke, _)| !stroke && (crate::varos::lite::ENABLED || r.left() < 70.0))
                .max_by(|a, b| if crate::varos::lite::ENABLED { a.0.left().total_cmp(&b.0.left()) } else { a.0.top().total_cmp(&b.0.top()) })
                .map(|(r, _, _)| r);
            let well = if crate::varos::lite::ENABLED {
                well.unwrap_or_else(|| Rect::from_min_size(pos2(width as f32 - 268.0, 242.0), vec2(16.0, 16.0)))
            } else {
                well.expect("classic toolbar fill well")
            };
            open_for(app, false, well);
            if std::env::var_os("VAROS_PICKER_CAPTURE_GRADIENT").is_some() {
                app.run("paint.editGradient", json!({"kind":"linear"})).unwrap();
                app.run("gradient.selectStop", json!({"index":0})).unwrap();
                app.ui.varos_picker.tab = Tab::Gradient;
            }
        }
        if presets && matches!(frame, 6 | 7) {
            let at = picker_rect(&ctx).min + vec2(58., 66.);
            raw.events = vec![Event::PointerMoved(at), button(at, frame == 6)];
        }
        app.begin_host_iteration();
        let mut out = ctx.run_ui(raw, |ui| {
            app.tick(ui.ctx());
            app.ui(ui);
        });
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                let egui::ImageData::Color(image) = &delta.image;
                if let Some([x, y]) = delta.pos {
                    let target = textures.get_mut(id).unwrap();
                    for row in 0..image.size[1] {
                        for col in 0..image.size[0] {
                            target.pixels[(y + row) * target.size[0] + x + col] = image.pixels[row * image.size[0] + col];
                        }
                    }
                } else {
                    textures.insert(*id, (**image).clone());
                }
            }
        }
        out.textures_delta.clear();
        let mut meshes = ctx.tessellate(out.shapes, out.pixels_per_point);
        let transform = egui::emath::TSTransform::from_scaling(density);
        for primitive in &mut meshes {
            primitive.clip_rect = transform * primitive.clip_rect;
            if let egui::epaint::Primitive::Mesh(mesh) = &mut primitive.primitive {
                mesh.transform(transform);
            }
        }
        shot = Some(meshes);
    }
    if presets {
        assert!(egui::Popup::is_any_open(&ctx), "the gradient presets menu is visible");
    }
    crate::varos::home::capture::raster(&shot.unwrap(), &textures, (width as f32 * density) as u32, (height as f32 * density) as u32)
}

#[test]
#[ignore = "optional software visual capture; set VAROS_PICKER_CAPTURE"]
fn capture_picker_popover() {
    let path = std::env::var("VAROS_PICKER_CAPTURE").expect("VAROS_PICKER_CAPTURE");
    let mut app = app();
    let (width, height) = (1400, 1000);
    let pixels = capture(&mut app, width, height, 1.0, true, false);
    image::save_buffer(&path, &pixels, width, height, image::ColorType::Rgba8).unwrap();
}

#[cfg(feature = "lite-tests")]
#[test]
#[ignore = "optional 2x software previews; set VAROS_LITE_DESIGN_PREVIEW_DIR"]
fn capture_lite_design() {
    let dir = std::path::PathBuf::from(std::env::var_os("VAROS_LITE_DESIGN_PREVIEW_DIR").unwrap());
    let (width, height) = (1440, 900);
    for (file, picker) in [("lite-picker-a.png", true), ("lite-properties.png", false)] {
        let mut app = VectorcraftApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 640, "height": 480})).unwrap();
        app.run("shape.rectangle", json!({"x": 140, "y": 120, "width": 240, "height": 150})).unwrap();
        app.run("paint.setFill", json!({"color": "#FF7A00"})).unwrap();
        app.run("paint.setStroke", json!({"color": "#000000", "focus": false})).unwrap();
        app.run("effect.apply", json!({"effect": "stylize.dropShadow"})).unwrap();
        if picker {
            app.ui.varos_picker.recent = [
                "#FFFFFF", "#FF7A00", "#7A0000", "#C96B6B", "#FF9A9A", "#9A948C", "#0C8CE9", "#000000", "#3366CC", "#2B2A2A", "#E9E9E9", "#F5B06A",
                "#8A4500", "#555555",
            ]
            .iter()
            .map(|hex| (*hex).to_owned())
            .collect();
        }
        let pixels = capture(&mut app, width, height, 2.0, picker, false);
        assert_eq!(app.ui.varos_picker_anchor.is_some(), picker);
        image::save_buffer(dir.join(file), &pixels, width * 2, height * 2, image::ColorType::Rgba8).unwrap();
    }
}

#[cfg(feature = "lite-tests")]
#[test]
#[ignore = "optional 2x gradient tab and open presets previews"]
fn capture_lite_gradient() {
    let (width, height) = (1440, 900);
    for (file, presets) in [("/private/tmp/lite-gradient-tab.png", false), ("/private/tmp/lite-gradient-menu.png", true)] {
        let mut app = VectorcraftApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width":640, "height":480})).unwrap();
        app.run("shape.rectangle", json!({"x":60, "y":120, "width":240, "height":150})).unwrap();
        let stops = json!([{"offset":0, "color":"#FF7A00"}, {"offset":0.55, "color":"#E83263"}, {"offset":1,"color":"#7047E9"}]);
        app.run("paint.setFill", json!({"gradient":{"stops":stops}})).unwrap();
        app.run("gradient.selectStop", json!({"index":0})).unwrap();
        app.ui.varos_picker.recent =
            ["#FFFFFF", "#FF7A00", "#E83263", "#7047E9", "#3366CC", "#0C8CE9", "#23A192", "#000000"].iter().map(|hex| (*hex).to_owned()).collect();
        let pixels = capture(&mut app, width, height, 2.0, true, presets);
        assert_eq!(app.ui.varos_picker.tab, Tab::Gradient);
        image::save_buffer(file, &pixels, width * 2, height * 2, image::ColorType::Rgba8).unwrap();
    }
}

#[test]
fn gradient_stop_drag_in_popover_is_one_undo_step_even_when_escape_closes_it() {
    for escape_during_drag in [false, true] {
        let mut h = Harness::new(false);
        let anchor = h.well(false);
        h.click(anchor.left_top() + vec2(3.0, 3.0));
        let r = picker_rect(&h.ctx);
        h.click(tab_pos(r, 3));
        h.frame(vec![]);
        let area = h.ctx.memory(|m| m.area_rect(egui::Id::unique("varos-picker-popover"))).expect("the popover is shown");
        assert!(area.width() <= W + 0.5, "the gradient editor fits the {W} pt picker: {area:?}");
        let mut stops: Vec<Rect> = h.ctx.viewport(|vp| {
            vp.prev_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.id == egui::Id::unique("varos-picker-popover"))
                .flat_map(|(_, widgets)| widgets.iter())
                .filter(|w| w.rect.size() == vec2(12.0, 16.0))
                .map(|w| w.rect)
                .collect()
        });
        stops.sort_by(|a, b| a.left().total_cmp(&b.left()));
        let from = stops.first().expect("first gradient stop").center();
        let to = from + vec2(60.0, 0.0);
        let before = undo_len(&h.app);
        h.frame(vec![Event::PointerMoved(from), button(from, true)]);
        h.frame(vec![Event::PointerMoved(from + vec2(20.0, 0.0))]);
        h.frame(vec![Event::PointerMoved(to)]);
        assert!(h.app.session.in_interaction());
        if escape_during_drag {
            h.frame(vec![esc()]);
        } else {
            h.frame(vec![button(to, false)]);
        }
        assert!(!h.app.session.in_interaction());
        assert_eq!(undo_len(&h.app), before + 1);
        let Paint::Gradient(g) = crate::panels::current_paints(&h.app).0 else { panic!("gradient") };
        assert!(g.gradient.stops[0].offset > 0.1);
        h.app.run("edit.undo", json!({})).unwrap();
        let Paint::Gradient(g) = crate::panels::current_paints(&h.app).0 else { panic!("gradient") };
        assert_eq!(g.gradient.stops[0].offset, 0.0);
    }
}

/// The gradient tab's stop edits go through `app.run`. They stay in the popover's group, so
/// Cancel puts the stop back, including when Escape finishes the drag on the way out.
#[test]
fn a_gradient_tab_edit_reverts_on_cancel() {
    for mid_drag in [false, true] {
        let mut h = Harness::new(true);
        h.app.run("paint.setFill", json!({"gradient": {}})).unwrap();
        let before = undo_len(&h.app);
        let anchor = h.well(false);
        h.click(anchor.left_top() + vec2(3.0, 3.0));
        let r = picker_rect(&h.ctx);
        h.click(tab_pos(r, 3));
        h.frame(vec![]);
        let mut stops: Vec<Rect> = h.ctx.viewport(|vp| {
            vp.prev_pass
                .widgets
                .layers()
                .filter(|(layer, _)| layer.id == egui::Id::unique("varos-picker-popover"))
                .flat_map(|(_, widgets)| widgets.iter())
                .filter(|w| w.rect.size() == vec2(12.0, 16.0))
                .map(|w| w.rect)
                .collect()
        });
        stops.sort_by(|a, b| a.left().total_cmp(&b.left()));
        let from = stops.first().expect("first gradient stop").center();
        let to = from + vec2(60.0, 0.0);
        h.frame(vec![Event::PointerMoved(from), button(from, true)]);
        h.frame(vec![Event::PointerMoved(to)]);
        if mid_drag {
            h.frame(vec![esc()]);
        } else {
            h.frame(vec![button(to, false)]);
            h.frame(vec![]);
            h.frame(vec![esc()]);
        }
        assert!(h.app.ui.varos_picker_anchor.is_none(), "Cancel closes");
        assert!(!group_open(&h.app), "Cancel ends the picker's group");
        assert_eq!(undo_len(&h.app), before, "the stop edit is not its own committed step");
        let Paint::Gradient(g) = crate::panels::current_paints(&h.app).0 else { panic!("the gradient from before the popover stays") };
        assert_eq!(g.gradient.stops[0].offset, 0.0, "Cancel reverts the stop move");
    }
}

#[test]
fn eight_digit_hex_keeps_the_callers_group_open_for_cancel() {
    for explicit in [true, false] {
        let mut h = Harness::new(true);
        let original = (fill_hex(&h.app), read_alpha(&h.app, true), undo_len(&h.app));
        if explicit {
            h.app.run("edit.undoGroup.begin", json!({"label":"External edit"})).unwrap();
        } else {
            h.app.session.begin_undo_group();
        }
        let fill = h.well(false);
        h.click(fill.left_top() + vec2(3.0, 3.0));
        h.frame(vec![]);
        assert!(!h.app.ui.varos_picker_group);
        let view = View::read(&h.app, &h.ctx);
        let mut state = State::default();
        state.follow(&view);
        let edit = Action::SetWithAlpha(Color::from_hex("112233").unwrap(), 128.0 / 255.0);
        settle(&mut h.app, &h.ctx, &mut state, &view, vec![edit]);
        assert_eq!(fill_hex(&h.app), "#112233");
        assert_ne!(read_alpha(&h.app, true), original.1);
        assert!(h.app.session.active().unwrap().undo_group.is_some());
        h.frame(vec![esc()]);
        assert_eq!(fill_hex(&h.app), "#112233", "Escape cannot cancel another editor's group");
        assert!(h.app.session.active().unwrap().undo_group.is_some());
        if explicit {
            h.app.run("edit.undoGroup.end", json!({"cancel":true})).unwrap();
        } else {
            h.app.session.end_undo_group(true);
        }
        assert_eq!((fill_hex(&h.app), read_alpha(&h.app, true), undo_len(&h.app)), original);
    }
}

#[test]
fn the_picker_does_not_claim_an_undo_group_it_did_not_open() {
    let mut h = Harness::new(true);
    h.app.run("edit.undoGroup.begin", json!({"label": "agent"})).unwrap();
    assert!(h.app.session.active().unwrap().undo_group.is_some());
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    assert!(!h.app.ui.varos_picker_group, "the popover leaves an already-open group alone");
    assert!(h.app.session.active().unwrap().undo_group.is_some());
    // A command from outside the picker must not seal (and end) the agent's group.
    h.app.run("paint.setFill", json!({"color": "#abcabc"})).unwrap();
    assert!(h.app.session.active().unwrap().undo_group.is_some(), "the agent's group stays open");
    h.frame(vec![]);
    h.frame(vec![esc()]);
    assert_eq!(fill_hex(&h.app), "#abcabc", "Cancel does not revert the agent's edit");
    assert!(h.app.session.active().unwrap().undo_group.is_some(), "Cancel does not end the agent's group");
    h.app.run("edit.undoGroup.end", json!({})).unwrap();
    assert!(h.app.session.active().unwrap().undo_group.is_none());
    assert_eq!(fill_hex(&h.app), "#abcabc");
}

#[test]
fn a_properties_chip_keeps_the_popover_open_when_the_toolbar_is_hidden() {
    let mut h = Harness::new(true);
    h.app.ui.toolbar = false;
    h.frame(vec![]);
    // `cumulative_frame_nr` counts completed frames, so it is one past the number the wells
    // were stamped with. The store only keeps the frame that just drew.
    let chip = h
        .ctx
        .data(|d| d.get_temp::<Vec<(Rect, bool, u64)>>(egui::Id::unique("picker-wells")))
        .unwrap_or_default()
        .into_iter()
        .filter(|(r, stroke, _)| !stroke && r.left() > 80.0)
        .map(|(r, _, _)| r)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("a fill chip outside the tool strip");
    h.click(chip.center());
    assert!(h.app.ui.varos_picker_anchor.is_some(), "the chip opened the popover");
    h.frame(vec![]);
    assert!(h.app.ui.varos_picker_anchor.is_some(), "a drawn chip keeps the popover when the tool strip is hidden");
    assert!(h.app.ui.varos_picker_group, "the popover still owns its undo group");
}

#[test]
fn nested_stop_hex_editor_preserves_the_gradient_and_parent_mode() {
    let mut app = app();
    app.run("paint.setFill", json!({"gradient":{}})).unwrap();
    app.run("gradient.selectStop", json!({"index":0})).unwrap();
    app.ui.varos_picker.tab = Tab::Gradient;
    app.ui.dialog = Some(crate::state::Dialog::new("gradientStop", json!({"index":0})));
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    frame(&ctx, &mut app, vec![]);
    let texts = frame(&ctx, &mut app, vec![]);
    let hex = texts.iter().find(|(text, _)| text == "FFFFFF").expect("stop hex field").1;
    click(&ctx, &mut app, hex);
    let key = |key, modifiers| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
    let before = undo_len(&app);
    frame(&ctx, &mut app, vec![key(egui::Key::A, Modifiers::COMMAND), Event::Text("FF0000".into())]);
    frame(&ctx, &mut app, vec![key(egui::Key::Enter, Modifiers::NONE)]);
    assert_eq!(app.ui.varos_picker.tab, Tab::Gradient);
    let Paint::Gradient(g) = crate::panels::current_paints(&app).0 else { panic!("gradient preserved") };
    assert_eq!(g.gradient.stops[0].color.to_hex(), "#ff0000");
    assert_eq!(undo_len(&app), before + 1);
    let r = picker_rect(&ctx);
    click(&ctx, &mut app, r.min + vec2(PAD + TAB_W / 2.0, HEADER_H / 2.0));
    assert!(matches!(crate::panels::current_paints(&app).0, Paint::Gradient(_)));
}

/// The popover's area as last drawn.
fn popover_area(h: &Harness) -> Rect {
    h.ctx.memory(|m| m.area_rect(egui::Id::unique("varos-picker-popover"))).expect("the popover is shown")
}

/// The centre of mode tab `i` (Wheel, Sliders, Harmony, Gradient) of a picker at `r`.
fn tab_pos(r: Rect, i: usize) -> Pos2 {
    // Lite inserts the square field immediately after the wheel.
    let i = if crate::varos::lite::ENABLED && i > 0 { i + 1 } else { i };
    r.min + vec2(PAD + i as f32 * (TAB_W + TAB_GAP) + TAB_W / 2.0, HEADER_H / 2.0)
}

/// Review P1: under an application dialog (the gradient stop's, placed away from the popover, and
/// a modal one) the popover stays shown but its controls take no click.
#[test]
fn the_popover_takes_no_input_under_an_application_dialog() {
    for dialog in [
        crate::state::Dialog::new("gradientStop", json!({"index": 0, "x": 900, "y": 150})),
        crate::state::Dialog::new("rectangle", json!({"width": 50, "height": 50})),
    ] {
        let mut h = Harness::new(false);
        let fill = h.well(false);
        h.click(fill.left_top() + vec2(3.0, 3.0));
        h.click(tab_pos(popover_area(&h), 3));
        assert_eq!(h.app.ui.varos_picker.tab, Tab::Gradient);
        let paint = |h: &Harness| format!("{:?}", crate::panels::current_paints(&h.app));
        let before = (undo_len(&h.app), paint(&h), h.app.session.tool_id().to_string());
        let r = popover_area(&h);
        let eyedropper = r.min + vec2(W - PAD - TAB_W / 2.0, HEADER_H / 2.0);
        for at in [tab_pos(r, 0), tab_pos(r, 1), tab_pos(r, 2), eyedropper] {
            // The stop's popover closes on a click elsewhere: open it again for each click.
            h.app.ui.dialog = Some(dialog.clone());
            h.frame(vec![]);
            h.frame(vec![]);
            h.click(at);
            let kind = &dialog.kind;
            assert_eq!(h.app.ui.varos_picker.tab, Tab::Gradient, "{kind}: a click at {at:?} changed the mode");
            assert_eq!((undo_len(&h.app), paint(&h), h.app.session.tool_id().to_string()), before, "{kind}: a click at {at:?} edited");
            assert!(h.app.ui.varos_picker_anchor.is_some(), "{kind}: the popover stays open under the dialog");
            assert_eq!(popover_area(&h), r, "{kind}: it stays where it was");
        }
    }
}

/// Modeless Preferences reserves nothing: the popover opens from a well and its controls take
/// clicks while Preferences stays open.
#[test]
fn the_popover_takes_input_while_modeless_preferences_is_open() {
    let mut h = Harness::new(false);
    h.app.run("edit.preferences", json!({})).unwrap();
    h.frame(vec![]);
    h.frame(vec![]);
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    assert_eq!(h.app.ui.varos_picker_anchor, Some(fill));
    h.click(tab_pos(popover_area(&h), 3));
    assert_eq!(h.app.ui.varos_picker.tab, Tab::Gradient, "the mode tab takes the click");
    assert!(h.app.ui.dialog.as_ref().is_some_and(|d| d.kind == "preferences"), "Preferences stays open");
}

/// Review P2: with the docked Color panel drawn first in the same frame, the popover's own
/// gesture still commits the release frame's movement.
#[test]
fn the_release_frames_movement_is_committed_with_the_docked_picker_also_showing() {
    let mut h = Harness::new(false);
    h.app.run("window.panel", json!({"panel":"color"})).unwrap();
    h.app.run("window.panel.dock", json!({"panel":"color", "anchor":"properties", "zone":"tab"})).unwrap();
    for _ in 0..4 {
        h.frame(vec![]);
    }
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    assert_eq!(h.app.ui.varos_picker.tab, Tab::Wheel);
    assert!(crate::varos::color_panel::content_height(&h.ctx).is_some_and(|height| height > 100.0), "the docked slider panel is drawn too");
    let c = popover_area(&h).min + vec2(CENTER[0], HEADER_H + CENTER[1]);
    let at = |hue: f32| ring_pos(c, RING_R - RING_BAND / 2.0, hue);
    let before = undo_len(&h.app);
    h.frame(vec![Event::PointerMoved(at(0.1)), button(at(0.1), true)]);
    h.frame(vec![Event::PointerMoved(at(0.3))]);
    h.frame(vec![Event::PointerMoved(at(0.5)), button(at(0.5), false)]);
    h.frame(vec![]);
    let hue = Color::from_hex(fill_hex(&h.app).trim_start_matches('#')).unwrap().to_hsb()[0];
    assert!((hue - 180.0).abs() < 2.0, "the release point's hue: {hue}");
    assert_eq!(undo_len(&h.app), before + 1, "one step");
    assert!(!h.app.session.in_interaction());
}

/// Review P2: Escape with a dropdown open in the picker closes only that dropdown; the next closes
/// the picker; neither ends the tool operation (isolation mode) under it.
#[test]
fn escape_with_a_picker_dropdown_open_never_reaches_the_tools() {
    let mut h = Harness::new(false);
    h.app.run("select.all", json!({})).unwrap();
    h.app.run("object.group", json!({})).unwrap();
    crate::menus::invoke(&mut h.app, "object.isolate", json!({}));
    let isolated = |h: &Harness| h.app.session.active().unwrap().isolation.is_some();
    assert!(isolated(&h));
    for _ in 0..2 {
        h.frame(vec![]);
    }
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.click(tab_pos(popover_area(&h), 3));
    h.frame(vec![]);
    // The gradient thumbnail's swatch dropdown.
    let chevron = h.ctx.viewport(|vp| {
        vp.prev_pass
            .widgets
            .layers()
            .filter(|(layer, _)| layer.id == egui::Id::unique("varos-picker-popover"))
            .flat_map(|(_, widgets)| widgets.iter())
            .find(|w| w.rect.size() == vec2(14.0, 40.0))
            .map(|w| w.rect)
            .expect("the gradient swatches chevron")
    });
    h.click(chevron.center());
    assert!(egui::Popup::is_any_open(&h.ctx), "the dropdown is open");
    h.frame(vec![esc()]);
    h.frame(vec![]);
    assert!(!egui::Popup::is_any_open(&h.ctx), "Escape closed the dropdown");
    assert!(h.app.ui.varos_picker_anchor.is_some(), "and not the picker");
    assert!(isolated(&h), "nor isolation mode");
    h.frame(vec![esc()]);
    assert!(h.app.ui.varos_picker_anchor.is_none(), "the next Escape closes the picker");
    assert!(isolated(&h), "and still not isolation mode");
    h.frame(vec![esc()]);
    assert!(!isolated(&h), "with the picker closed Escape ends isolation mode as before");
}

/// Review P2: the toolbar squares overlap; a click there is the square drawn in front, whichever
/// well the popover opened from.
#[test]
fn a_click_on_the_overlap_of_the_toolbar_squares_is_the_square_in_front() {
    let mut h = Harness::new(false);
    let (fill, stroke) = (h.well(false), h.well(true));
    let overlap = fill.intersect(stroke).center();
    assert!(fill.contains(overlap) && stroke.contains(overlap));
    let state = |h: &Harness| (h.app.ui.varos_picker_anchor, h.app.session.fill_active);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    assert_eq!(state(&h), (Some(fill), true));
    h.click(overlap);
    assert_eq!(state(&h), (Some(fill), true), "the fill is in front");
    // X brings the stroke in front while the popover stays at the fill well.
    h.app.run("paint.toggleActive", json!({"fill": false})).unwrap();
    h.frame(vec![]);
    h.click(overlap);
    assert_eq!(state(&h), (Some(stroke), false), "the stroke is in front");
    h.click(overlap);
    assert_eq!(state(&h), (Some(stroke), false), "still the stroke");
    h.app.run("paint.toggleActive", json!({"fill": true})).unwrap();
    h.frame(vec![]);
    h.click(overlap);
    assert_eq!(state(&h), (Some(fill), true), "the fill is in front again");
}

/// Review P3: switching modes keeps the popover's header where it opened, beside the toolbar's
/// wells near the window's bottom edge and under the Properties panel's.
#[test]
fn switching_modes_keeps_the_popovers_header_where_it_opened() {
    let mut h = Harness::new(false);
    let toolbar = h.well(false);
    let properties = h
        .ctx
        .data(|d| d.get_temp::<Vec<(Rect, bool, u64)>>(egui::Id::unique("picker-wells")))
        .unwrap()
        .into_iter()
        .filter(|(_, stroke, _)| !stroke)
        .max_by(|a, b| a.0.left().total_cmp(&b.0.left()))
        .unwrap()
        .0;
    assert!(properties.left() > 1000.0, "{properties:?}");
    for anchor in [toolbar, properties] {
        h.click(anchor.left_top() + vec2(3.0, 3.0));
        assert_eq!(h.app.ui.varos_picker_anchor, Some(anchor));
        let start = popover_area(&h).min;
        for i in [1, 2, 3, 0] {
            h.click(tab_pos(popover_area(&h), i));
            h.frame(vec![]);
            assert!((popover_area(&h).min - start).length() < 0.5, "mode {i} moved it: {start:?} -> {:?}", popover_area(&h).min);
        }
        h.frame(vec![esc()]);
        assert!(h.app.ui.varos_picker_anchor.is_none());
        h.frame(vec![]);
    }
}

#[test]
fn canvas_move_with_palette_open_is_not_undone_by_palette_escape() {
    let mut h = Harness::new(true);
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    picker_fill(&mut h.app, "#112233");
    h.frame(vec![]);
    let selected = h.app.session.active().unwrap().selection.objects.clone();
    let before = h.app.session.doc().unwrap().doc.bounds_of(&selected, false).unwrap();
    let xf = crate::canvas::Xf::new(h.app.canvas_rect.unwrap(), h.app.view().unwrap());
    let from = xf.to_screen(before.center());
    let to = from + vec2(70.0, 20.0);
    let pop = egui::AreaState::load(&h.ctx, popover_id()).unwrap().rect();
    assert!(!pop.contains(from) && !pop.contains(to));
    h.frame(vec![Event::PointerMoved(from), button(from, true)]);
    for k in 1..=8 {
        h.frame(vec![Event::PointerMoved(from + (to - from) * (k as f32 / 8.0))]);
    }
    h.frame(vec![button(to, false)]);
    h.frame(vec![]);
    let after = h.app.session.doc().unwrap().doc.bounds_of(&selected, false).unwrap();
    assert_ne!(before, after, "the canvas really moved the selected object");
    picker_fill(&mut h.app, "#abcdef");
    h.frame(vec![esc()]);
    assert_eq!(h.app.session.doc().unwrap().doc.bounds_of(&selected, false).unwrap(), after);
    assert_eq!(fill_hex(&h.app), "#112233", "only the last palette edit is cancelled");
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(h.app.session.doc().unwrap().doc.bounds_of(&selected, false).unwrap(), before);
    assert_eq!(fill_hex(&h.app), "#112233", "canvas move is its own undo step");
}

#[test]
fn canvas_gradient_key_with_palette_open_is_not_undone_by_palette_escape() {
    let mut h = Harness::new(true);
    h.app.run("paint.setFill", json!({"gradient": {}})).unwrap();
    h.app.run("tool.select", json!({"tool": "gradient"})).unwrap();
    h.app.run("gradient.selectStop", json!({"index": 0})).unwrap();
    h.frame(vec![]);
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    h.frame(vec![]);
    let offset = |app: &VectorcraftApp| {
        let Paint::Gradient(g) = crate::panels::current_paints(app).0 else { panic!("gradient") };
        g.gradient.stops[0].offset
    };
    let before = offset(&h.app);
    assert!(h.app.ui.varos_picker_group);
    let view = h.app.view_info();
    assert!(h.app.session.tool_claims_key(vectorcraft_tools::ToolKey::Right, view));
    h.frame(vec![Event::Key { key: egui::Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    h.frame(vec![]);
    let moved = offset(&h.app);
    assert!(moved > before, "the canvas Gradient tool moved the selected stop");
    h.frame(vec![esc()]);
    assert_eq!(offset(&h.app), moved, "palette Escape must preserve the canvas keyboard edit");
    h.app.run("edit.undo", json!({})).unwrap();
    assert_eq!(offset(&h.app), before, "the canvas keyboard edit is its own undo step");
}

#[test]
fn color_drawer_respects_the_host_clip_and_remains_accessible_by_scrolling() {
    let mut app = app();
    app.ui.varos_picker.drawer_open = true;
    let ctx = egui::Context::default();
    crate::theme::install_fonts(&ctx);
    let host = |height| Rect::from_min_size(pos2(30.0, 30.0), vec2(280.0, height));
    let mut time = 0.0;
    let mut render = |app: &mut VectorcraftApp, height: f32, offset: f32, events: Vec<Event>| {
        time += 0.05;
        let mut output = ctx.run_ui(
            egui::RawInput { events, time: Some(time), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 900.0))), ..Default::default() },
            |ui| {
                ui.scope_builder(egui::UiBuilder::new().max_rect(host(height)), |ui| {
                    ui.set_clip_rect(host(height));
                    egui::ScrollArea::vertical()
                        .id_salt("color-drawer-clip-regression")
                        .max_height(height)
                        .auto_shrink([false, false])
                        .vertical_scroll_offset(offset)
                        .show(ui, |ui| show(app, ui));
                });
            },
        );
        output.textures_delta.clear();
        output
    };
    let text = |output: &egui::FullOutput, label: &str| {
        output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some((t.visual_bounding_rect(), shape.clip_rect)),
            _ => None,
        })
    };
    for _ in 0..3 {
        render(&mut app, 600.0, 0.0, vec![]);
    }
    let full = render(&mut app, 600.0, 0.0, vec![]);
    let hidden_document = text(&full, "Document").expect("expanded drawer has a Document tab").0.center();
    assert!(hidden_document.y > host(260.0).bottom());
    for _ in 0..3 {
        render(&mut app, 260.0, 0.0, vec![]);
    }
    let clipped = render(&mut app, 260.0, 0.0, vec![]);
    for label in ["Recent", "Document"] {
        if let Some((rect, clip)) = text(&clipped, label) {
            let visible = rect.intersect(clip);
            assert!(!visible.is_positive() || host(260.0).contains_rect(visible), "{label} escaped the Color host: {visible:?}");
        }
    }
    for shape in &clipped.shapes {
        if let egui::Shape::Rect(chip) = &shape.shape
            && (chip.rect.width() - 16.0).abs() < 0.1
            && (chip.rect.height() - 16.0).abs() < 0.1
        {
            let visible = chip.rect.intersect(shape.clip_rect);
            assert!(!visible.is_positive() || host(260.0).contains_rect(visible), "a color chip escaped the Color host: {visible:?}");
        }
    }
    render(&mut app, 260.0, 0.0, vec![Event::PointerMoved(hidden_document), button(hidden_document, true)]);
    render(&mut app, 260.0, 0.0, vec![button(hidden_document, false)]);
    assert_eq!(app.ui.varos_picker.drawer_tab, DrawerTab::Recent, "an off-frame drawer control cannot accept clicks");
    for _ in 0..3 {
        render(&mut app, 260.0, 240.0, vec![]);
    }
    let scrolled = render(&mut app, 260.0, 240.0, vec![]);
    let (document, clip) = text(&scrolled, "Document").expect("scrolling exposes the drawer");
    assert!(clip.contains_rect(document) && host(260.0).contains_rect(document), "the whole drawer tab is accessible inside the host");
    let at = document.center();
    render(&mut app, 260.0, 240.0, vec![Event::PointerMoved(at), button(at, true)]);
    render(&mut app, 260.0, 240.0, vec![button(at, false)]);
    assert_eq!(app.ui.varos_picker.drawer_tab, DrawerTab::Document, "the scrolled drawer still works");
}

#[test]
fn header_eyedropper_samples_canvas_without_dismissing_either_shell_palette() {
    for presenter in 0..3 {
        let shell = presenter != 0;
        let mut h = Harness::new(shell);
        if presenter == 2 {
            h.app.run("ui.panelReview", json!({"enabled":true})).unwrap();
        }
        let selected = h.app.session.active().unwrap().selection.objects.clone();
        let ids: Vec<_> = selected.iter().map(|id| id.0).collect();
        h.app.run("shape.rectangle", json!({"x":120,"y":110,"width":40,"height":40})).unwrap();
        h.app.run("paint.setFill", json!({"color":"#e64523"})).unwrap();
        h.app.run("select.set", json!({"ids":ids})).unwrap();
        for _ in 0..5 {
            h.frame(vec![]);
        }
        let original = fill_hex(&h.app);
        let fill = h.well(false);
        h.click(fill.left_top() + vec2(3.0, 3.0));
        picker_fill(&mut h.app, "#112233");
        h.frame(vec![]);
        let anchor = h.app.ui.varos_picker_anchor;
        let palette = popover_area(&h);
        let r = picker_rect(&h.ctx);
        let eye = r.min + vec2(W - PAD - TAB_W / 2.0, HEADER_H / 2.0);
        h.click(eye);
        assert_eq!(h.app.session.tool_id(), "eyedropper");
        assert!(!h.app.session.in_interaction());
        if shell {
            assert_eq!(h.app.ui.varos_picker_anchor, anchor, "selecting the tool keeps its palette");
            assert_eq!(popover_area(&h), palette, "the palette does not move or resize");
        } else {
            assert!(h.app.ui.varos_picker_anchor.is_none(), "classic modal backdrop must release the canvas");
        }
        let xf = crate::canvas::Xf::new(h.app.canvas_rect.unwrap(), h.app.view().unwrap());
        let sample = xf.to_screen(vectorcraft_geom::Point::new(140.0, 130.0));
        assert!(!palette.contains(sample));
        h.click(sample);
        assert_eq!(fill_hex(&h.app), "#e64523", "real canvas click sampled the source; presenter {presenter}");
        assert_eq!(h.app.session.active().unwrap().selection.objects, selected);
        if shell {
            assert_eq!(h.app.ui.varos_picker_anchor, anchor, "sampling keeps the palette visible");
            assert_eq!(popover_area(&h), palette);
            // A later palette edit can be cancelled without reverting the canvas sample.
            picker_fill(&mut h.app, "#abcdef");
            h.frame(vec![esc()]);
            assert!(h.app.ui.varos_picker_anchor.is_none(), "explicit Escape closes it");
            assert_eq!(fill_hex(&h.app), "#e64523");
        }
        h.app.run("edit.undo", json!({})).unwrap();
        assert_eq!(fill_hex(&h.app), "#112233", "sample is its own undo step");
        h.app.run("edit.undo", json!({})).unwrap();
        assert_eq!(fill_hex(&h.app), original, "prior picker edits remain independently undoable");
    }
}

#[test]
fn header_eyedropper_leaves_an_externally_owned_undo_group_open() {
    let mut h = Harness::new(true);
    h.app.run("edit.undoGroup.begin", json!({"label":"External edit"})).unwrap();
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    let anchor = h.app.ui.varos_picker_anchor;
    assert!(!h.app.ui.varos_picker_group);
    let r = picker_rect(&h.ctx);
    h.click(r.min + vec2(W - PAD - TAB_W / 2.0, HEADER_H / 2.0));
    assert_eq!(h.app.ui.varos_picker_anchor, anchor);
    assert_eq!(h.app.session.tool_id(), "eyedropper");
    assert!(!h.app.ui.varos_picker_group);
    assert!(h.app.session.active().unwrap().undo_group.is_some());
    h.app.run("edit.undoGroup.end", json!({})).unwrap();
}

#[test]
fn eyedropper_commits_a_pending_local_gesture_without_closing_the_palette() {
    let mut h = Harness::new(true);
    let fill = h.well(false);
    h.click(fill.left_top() + vec2(3.0, 3.0));
    let anchor = h.app.ui.varos_picker_anchor;
    let before = undo_len(&h.app);
    let v = View::read(&h.app, &h.ctx);
    let mut st = State::default();
    st.follow(&v);
    st.start(Gesture::Ring);
    st.origin = Some(Origin { target: v.target.clone(), fill: v.fill_active });
    st.adopt_rgb([1.0, 0.0, 0.0]);
    st.edited = true;
    crate::panels::color::apply(&mut h.app, &v.target, st.out_color(), Live::Dragging, false);
    assert!(h.app.session.in_interaction());
    settle(&mut h.app, &h.ctx, &mut st, &v, vec![Action::Eyedropper]);
    assert!(!h.app.session.in_interaction());
    assert!(st.gesture.is_none() && st.origin.is_none());
    assert_eq!(h.app.ui.varos_picker_anchor, anchor);
    assert_eq!(fill_hex(&h.app), "#ff0000");
    assert_eq!(undo_len(&h.app), before + 1);
    assert!(!group_open(&h.app));
    cancel(&mut h.app);
    assert_eq!(fill_hex(&h.app), "#ff0000", "later Cancel cannot discard the finished gesture");
}
