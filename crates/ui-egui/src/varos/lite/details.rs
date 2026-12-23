//! Lite hosts the engine's editors directly. Commands, selection, undo and
//! document units stay on the same path as in the full workspace.
#[path = "selection.rs"]
pub(crate) mod selection;
use crate::varos::theme_components::FOUNDATION;
use crate::varos::theme_components::compact;
use crate::{VectorcraftApp, panels, widgets};
use egui::{Align, Id, Layout, ScrollArea, Ui, vec2};

use crate::theme::Tokens;
use egui::{Color32, FontId, Sense, Stroke};
use serde_json::json;
use vectorcraft_doc::Unit;

fn gray(n: u8) -> Color32 {
    Color32::from_gray(n)
}

// Scope the engine's color tokens to the inspector, including its legacy paint chips and fields.
fn palette(base: Tokens) -> Tokens {
    Tokens {
        panel: gray(23),
        panel_darker: gray(21),
        input: gray(39),
        input_border: gray(52),
        border: gray(50),
        divider: gray(46),
        button: gray(42),
        hover: gray(46),
        text: gray(191),
        text_strong: gray(236),
        text_dim: gray(158),
        icon: gray(174),
        radius: compact::CONTROL,
        row_selected: gray(53),
        tool_active: gray(62),
        ..base
    }
}

fn row_label(ui: &mut Ui, label: &str, width: f32, link: bool) -> egui::Response {
    let (r, res) =
        ui.allocate_exact_size(vec2((ui.available_width() - width - 6.).max(0.), selection::ROW), if link { Sense::click() } else { Sense::hover() });
    let bounds = ui.painter_at(r).text(
        r.left_center(),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(compact::BODY),
        gray(if link && res.hovered() { 235 } else { 185 }),
    );
    if link && res.hovered() {
        ui.painter().hline(bounds.x_range(), bounds.bottom(), Stroke::new(1., gray(160)));
    }
    res.widget_info(|| egui::WidgetInfo::labeled(if link { egui::Role::Button } else { egui::Role::Label }, true, label));
    res
}
fn line(ui: &mut Ui, label: &str, width: f32, right: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), selection::ROW), Layout::left_to_right(Align::Center), |ui| {
        row_label(ui, label, width, false);
        right(ui);
    });
}

fn toggle(ui: &mut Ui, label: &str, on: bool) -> bool {
    let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), selection::ROW), Sense::click());
    let p = ui.painter();
    let hovered = res.hovered();
    if hovered {
        p.rect_filled(r.expand2(vec2(5., 0.)), compact::CONTROL, gray(34));
    }
    p.text(r.left_center(), egui::Align2::LEFT_CENTER, label, FontId::proportional(compact::BODY), gray(if hovered { 234 } else { 185 }));
    let rail = egui::Rect::from_center_size(r.right_center() - vec2(15., 0.), vec2(28., 16.));
    p.rect_filled(rail, compact::PILL, gray(if on { 218 } else { 63 }));
    p.circle_filled(rail.center() + vec2(if on { 6. } else { -6. }, 0.), 5.5, gray(if on { 29 } else { 184 }));
    res.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label));
    res.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn action(ui: &mut Ui, label: &str, width: f32) -> bool {
    ui.add_sized(
        vec2(width, selection::ROW),
        egui::Button::new(egui::RichText::new(label).size(compact::LABEL).color(gray(226))).corner_radius(selection::CONTROL_RADIUS),
    )
    .clicked()
}

pub(crate) fn document(app: &mut VectorcraftApp, ui: &mut Ui) {
    let units = app.session.general_unit();
    line(ui, tl!("Units"), 128., |ui| {
        let labels: Vec<_> = Unit::ALL.iter().map(|u| u.label()).collect();
        if let Some(i) = widgets::dropdown(ui, "units", units.label(), &labels, 128.) {
            app.run("document.setUnits", json!({"units":labels[i]})).ok();
        }
    });
    ui.add_space(4.);
    let w = (ui.available_width() - 6.) * 0.5;
    ui.horizontal(|ui| {
        if action(ui, tl!("Document Setup"), w) {
            app.run("file.documentSetup", json!({})).ok();
        }
        if action(ui, tl!("Edit Artboards"), w) {
            app.select_tool("artboard");
        }
    });
    if app.session.active().is_some_and(|d| d.doc.artboards.len() > 1) && action(ui, tl!("Rearrange All"), 2. * w + 6.) {
        panels::artboards::open_rearrange(app);
    }
}
pub(crate) fn appearance(app: &mut VectorcraftApp, ui: &mut Ui) {
    line(ui, tl!("Fill"), 42., |ui| panels::paint_chip(app, ui, false, 24., true));
    let weight = panels::stroke::shown_weight(app, panels::current_stroke(app).as_ref(), &panels::stroke_mixed(app, ui.ctx()));
    ui.allocate_ui_with_layout(vec2(ui.available_width(), selection::ROW), Layout::left_to_right(Align::Center), |ui| {
        let resp = row_label(ui, tl!("Stroke"), 150., true).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tl!("Stroke options"));
        widgets::popover(&resp, resp.clicked(), |ui| {
            ui.set_width(260.);
            panels::stroke::show(app, ui);
        });
        panels::stroke::weight_field(app, ui, "ap-w", weight, 102.);
        panels::paint_chip(app, ui, true, 24., true);
    });
}
pub(crate) fn canvas(app: &mut VectorcraftApp, ui: &mut Ui) {
    let v = &app.ui.view;
    let options = [
        ("Rulers", v.rulers, "view.rulers"),
        ("Grid", v.grid, "view.grid"),
        ("Transparency grid", app.session.active().is_some_and(|d| d.transparency_grid), "view.transparencyGrid"),
        ("Guides", v.guides, "view.guides"),
        ("Smart guides", v.smart_guides, "view.smartGuides"),
    ];
    for (name, on, cmd) in options {
        if toggle(ui, name, on) {
            app.run(cmd, json!({})).ok();
        }
    }
}
pub(crate) fn snap(app: &mut VectorcraftApp, ui: &mut Ui) {
    if toggle(ui, tl!("Snap to Point"), app.ui.view.snap_to_point) {
        app.ui.view.snap_to_point ^= true;
    }
    if toggle(ui, tl!("Snap to Grid"), app.ui.view.snap_to_grid) {
        app.ui.view.snap_to_grid ^= true;
    }
}
fn anchor_size(app: &mut VectorcraftApp, ui: &mut Ui) {
    line(ui, tl!("Anchor & handle size"), 98., |ui| {
        let mut size = app.session.prefs.anchor_size;
        ui.spacing_mut().slider_width = 78.;
        if widgets::slider(ui, egui::Slider::new(&mut size, 1..=7).show_value(false)).changed()
            && let Err(e) = app.run("prefs.set", json!({"key": "anchorSize", "value": size}))
        {
            app.status(e);
        }
        ui.label(size.to_string());
    });
}

pub(crate) fn preferences(app: &mut VectorcraftApp, ui: &mut Ui) {
    line(ui, tl!("Keyboard Increment"), 98., |ui| {
        if let Some(v) = widgets::num_field(ui, "kbinc", Some(app.session.prefs.keyboard_increment), app.session.general_unit(), 98.) {
            app.session.prefs.keyboard_increment = v.max(0.001);
        }
    });
    anchor_size(app, ui);
    let ss = app.session.prefs.scale_strokes;
    if toggle(ui, tl!("Scale Strokes & Effects"), ss) {
        panels::transform::set_pref(app, "scaleStrokes", !ss);
    }
    let width = ui.available_width();
    if action(ui, tl!("Preferences"), width) {
        app.run("edit.preferences", json!({})).ok();
    }
}

pub(super) fn panel_title(app: &VectorcraftApp, panel: &str) -> String {
    let known = crate::state::all_panels().find(|p| p.0 == panel).map(|p| tl!(p.1).to_string());
    known.or_else(|| panels::library_panel::tab_label(app, panel)).unwrap_or_else(|| panel.to_string())
}

/// Whether `panel` has options of its own ([`panels::panel_menu_items`] draws them).
pub(super) fn has_options(panel: &str) -> bool {
    !matches!(panel, "properties" | "ai" | "pages" | "blend")
}

/// The look of Lite's panels for what `add` draws.
pub(super) fn styled(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui)) {
    let base = Tokens::get(ui.ctx());
    ui.data_mut(|d| d.insert_temp(Id::NULL, palette(base)));
    ui.push_id(id, |ui| {
        FOUNDATION.panel_text(ui);
        ui.spacing_mut().item_spacing = vec2(6., 2.);
        ui.style_mut().text_styles.insert(egui::TextStyle::Body, FontId::proportional(compact::BODY));
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.weak_bg_fill = gray(39);
        visuals.widgets.inactive.bg_fill = gray(39);
        visuals.widgets.hovered.weak_bg_fill = gray(51);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., gray(49));
        visuals.widgets.inactive.bg_stroke = Stroke::new(1., gray(53));
        visuals.widgets.inactive.corner_radius = compact::CONTROL.into();
        visuals.extreme_bg_color = gray(35);
        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
        add(ui);
    });
    ui.data_mut(|d| d.insert_temp(Id::NULL, base));
}

/// What is in `panel`'s box, scrolling where it doesn't fit. The height it takes, or `None` for a
/// panel that takes the height it is given.
pub(super) fn body(app: &mut VectorcraftApp, ui: &mut Ui, panel: &str) -> Option<f32> {
    let mut height = None;
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
        let room = ui.available_height();
        let scroll = ScrollArea::vertical().id_salt(panel).auto_shrink([false, true]);
        match panel {
            "layers" => page_tree(app, ui),
            "properties" => {
                let Some((uid, page)) = app.session.active().map(|d| (d.uid, d.active_page())) else {
                    widgets::dim_label(ui, tl!("No document open"));
                    return;
                };
                height = Some(properties(app, ui, uid, page));
            }
            // Their own list scrolls, in the height there is.
            "glyphs" | "libraries" => widgets::panel_scroll(ui, scroll, |ui| {
                ui.set_max_height(room.max(200.));
                if panel == "glyphs" { panels::show_icon_panel(app, ui, panel) } else { panels::libraries(app, ui) }
            }),
            _ => {
                height = Some(widgets::panel_scroll(ui, scroll, |ui| {
                    panels::show_icon_panel(app, ui, panel);
                    ui.min_rect().height()
                }));
            }
        }
    });
    // With the frame's margin.
    height.map(|h| h + 4.)
}

fn properties(app: &mut VectorcraftApp, ui: &mut Ui, uid: u64, page: usize) -> f32 {
    let instance = format!("lite-properties-{uid}");
    let mut view = panels::pstate(ui.ctx(), &instance);
    // Returning to the document after editing a deep selection should start
    // at its own last scroll position.
    let selected = app.session.active().is_some_and(|p| !p.selection.objects.is_empty());
    let scroll = ScrollArea::vertical().id_salt((page, selected, app.session.tool_id() == "artboard")).auto_shrink([false, true]);
    let height = widgets::panel_scroll(ui, scroll, |ui| {
        let compact = egui::UiBuilder::new().ui_stack_info(egui::UiStackInfo::default().with_tag(selection::CONTROLS));
        ui.scope_builder(compact, |ui| {
            if super::ENABLED {
                ui.spacing_mut().interact_size.y = selection::ROW;
            }
            if selected && app.session.tool_id() != "artboard" && panels::first_selected(app).is_some() && super::ENABLED {
                if matches!(app.session.tool_id(), "pen" | "directSelection") {
                    anchor_size(app, ui);
                }
                panels::properties::lite_selection(app, ui);
            } else {
                panels::properties::show_editor(app, ui, &instance, &mut view);
            }
        });
        ui.min_rect().height()
    });
    panels::set_pstate(ui.ctx(), &instance, view);
    height
}

fn page_tree(app: &mut VectorcraftApp, ui: &mut Ui) {
    let rows = app.session.active().map_or(1, |p| p.pages().len());
    let height = (FOUNDATION.control_height + 8.0 + rows as f32 * FOUNDATION.dialog_button_height).min((ui.available_height() * 0.27).max(72.0));
    ui.allocate_ui_with_layout(vec2(ui.available_width(), height), Layout::top_down(Align::Min), |ui| {
        // Pages ordinarily borrows the full shell's tab for its title.
        if crate::varos::shell::enabled(app) {
            let origin = ui.cursor().min;
            ui.painter().text(
                origin + vec2(4.0, FOUNDATION.control_height * 0.5),
                egui::Align2::LEFT_CENTER,
                tl!("Pages"),
                crate::theme::semibold(compact::HEADING),
                ui.visuals().strong_text_color(),
            );
        }
        crate::varos::pages::show(app, ui);
    });
    ui.separator();
    // Its options are in the box's title row.
    ui.label(egui::RichText::new(tl!("Layers")).font(crate::theme::semibold(compact::HEADING)).color(gray(232)));
    // Layers already virtualizes rows, scrolls to revealed nodes, and pins its
    // actions to the bottom. An outer scroll area would break those behaviors.
    panels::layers::show(app, ui);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::properties::{SectionId, section_hits};
    use serde_json::json;
    use vectorcraft_engine::Session;

    #[test]
    fn lite_properties_track_the_selection() {
        let mut app = VectorcraftApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        let uid = app.session.active().unwrap().uid;
        let instance = format!("lite-properties-{uid}");
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let draw = |app: &mut VectorcraftApp, panel: &str| {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(288.0, 660.0))), ..Default::default() };
            ctx.run_ui(input, |ui| {
                styled(ui, panel, |ui| {
                    body(app, ui, panel);
                })
            })
            .textures_delta
            .clear();
        };
        let sections = || section_hits(&ctx, &instance).sections.into_iter().map(|s| s.id).collect::<Vec<_>>();
        draw(&mut app, "properties");
        assert!(sections().contains(&SectionId::Document));
        assert!(sections().contains(&SectionId::Snap));
        app.run("shape.rectangle", json!({"x":10,"y":10,"width":50,"height":40})).unwrap();
        draw(&mut app, "properties");
        // Lite's object inspector replaces these sections (their hits are the last drawn ones).
        if !crate::varos::lite::ENABLED {
            assert!(sections().contains(&SectionId::Transform));
            assert!(!sections().contains(&SectionId::Document));
        }
        draw(&mut app, "layers");
        assert!(ctx.data(|d| d.get_temp::<String>(Id::unique("layers-search"))).is_some());
    }
    /// The options button shows for exactly the panels with a menu.
    #[test]
    fn lite_panels_with_options_have_a_menu() {
        let mut app = VectorcraftApp::new(Session::new(), Default::default());
        app.run("file.new", json!({"width": 300, "height": 200})).unwrap();
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        for (id, ..) in crate::state::all_panels() {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(288.0, 660.0))), ..Default::default() };
            ctx.run_ui(input, |ui| assert_eq!(panels::panel_menu_items(&mut app, ui, id), has_options(id), "{id}")).textures_delta.clear();
        }
        // A library is a panel too.
        let list = app.run("swatch.library.list", json!({})).unwrap();
        let library = app.run("window.swatchLibrary", json!({"library": list["libraries"][0]["id"]})).unwrap();
        let id = library["panel"].as_str().unwrap();
        ctx.run_ui(egui::RawInput::default(), |ui| assert_eq!(panels::panel_menu_items(&mut app, ui, id), has_options(id), "{id}"))
            .textures_delta
            .clear();
    }
}
