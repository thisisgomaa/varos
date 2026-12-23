//! Gradient controls in the Lite colour popover's two fixed columns.
use super::*;
use egui::{Align, Layout, RectAlign, UiBuilder};

const ROW: f32 = 26.;
const LABEL: f32 = 62.;

/// A menu's first sizing pass can offer the entire remaining window. The gradient rows
/// intentionally fill their menu, so give them a measured width before they allocate.
pub(super) fn fit_presets(ui: &mut Ui, swatches: &[(String, GradientPaint)]) {
    let font = egui::FontId::proportional(VAROS_UI.legacy_control_font);
    let text = Tokens::get(ui.ctx()).text;
    let measure = |s: &str| ui.painter().layout_no_wrap(s.into(), font.clone(), text).size().x;
    let widest = swatches.iter().map(|(name, _)| measure(name) + 36.).fold(measure(tl!("Save to Swatches")) + 28., f32::max);
    ui.set_width(widest.clamp(178., 200.).min((ui.ctx().content_rect().width() - 20.).max(1.)));
}

pub(super) fn preset_menu(button: &egui::Response, picker: bool, rows: impl FnOnce(&mut Ui)) {
    let menu = egui::Popup::menu(button);
    if !picker {
        menu.show(rows);
        return;
    }
    button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, button.enabled(), tl!("Gradient swatches")));
    let screen = button.ctx.content_rect();
    let anchor = button.ctx.layer_transform_to_global(button.layer_id).unwrap_or_default() * button.rect;
    let height = (screen.bottom() - anchor.bottom()).max(anchor.top() - screen.top());
    menu.width(200.).align(RectAlign::BOTTOM_START).align_alternatives(&[RectAlign::BOTTOM_END, RectAlign::TOP_START, RectAlign::TOP_END]).show(
        |ui| {
            crate::varos::theme::lite_appearance::menu(ui);
            // A document can contain more presets than fit on screen. Only the detached
            // menu scrolls in that case, never the picker itself.
            egui::ScrollArea::vertical().max_height((height - 20.).max(ROW)).show(ui, rows);
        },
    );
}

fn row(ui: &mut Ui, bounds: Rect, offset: f32, body: impl FnOnce(&mut Ui)) {
    let area = Rect::from_min_size(bounds.min + vec2(0., offset), vec2(bounds.width(), ROW));
    ui.scope_builder(UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 6.;
        body(ui);
    });
}

fn label(ui: &mut Ui, text: &str) {
    let r = widgets::dim_label(ui, text).rect;
    ui.add_space((LABEL - r.width()).max(0.));
}

pub(crate) fn show_picker_columns(app: &mut VectorcraftApp, ui: &mut Ui, left: Rect, right: Rect) {
    let Some(g) = current(app) else { return };
    let freeform = g.gradient.kind == GradientKind::Freeform;
    let fill = app.session.fill_active;
    let stroke_mode = (!fill && !freeform).then(|| app.session.shown_stroke().map(|st| st.gradient_mode)).flatten();
    ui.scope_builder(UiBuilder::new().id_salt("lite-gradient-settings").max_rect(left).layout(Layout::top_down(Align::Min)), |ui| {
        ui.spacing_mut().interact_size.y = ROW;
        row(ui, left, 1., |ui| {
            thumbnail(app, ui, &g, true, true);
            ui.add_space(LABEL - 55.);
            if widgets::flat_button(ui, tl!("Edit Gradient"), ui.available_width()).clicked() {
                app.select_tool("gradient");
                crate::varos::picker::close(app);
            }
        });
        row(ui, left, 42., |ui| {
            label(ui, tl!("Type:"));
            for (kind, icon, tip) in [
                (GradientKind::Linear, "dc-grad-linear", tl!("Linear Gradient")),
                (GradientKind::Radial, "dc-grad-radial", tl!("Radial Gradient")),
                (GradientKind::Freeform, "dc-grad-freeform", tl!("Freeform Gradient")),
            ] {
                if widgets::icon_button(ui, icon, tip, g.gradient.kind == kind, ROW).clicked() {
                    edit(app, json!({"kind": kind.label().to_lowercase()}), Live::Released);
                }
            }
        });
        if freeform {
            return;
        }
        row(ui, left, 92., |ui| {
            label(ui, tl!("Method:"));
            let methods = [GradientMethod::Classic, GradientMethod::Perceptual];
            let names = [tl!("Classic"), tl!("Perceptual")];
            let current = usize::from(g.gradient.method == GradientMethod::Perceptual);
            ui.spacing_mut().interact_size.y = ROW - 2.;
            if let Some(i) = widgets::dropdown_names(ui, "grad-method", names[current], &names, ui.available_width())
                && let Some(method) = methods.get(i)
                && *method != g.gradient.method
            {
                edit(app, json!({"method": method.label().to_lowercase()}), Live::Released);
            }
        });
        let placed = stroke_mode.is_none_or(|m| m == StrokeGradientMode::Within);
        row(ui, left, 124., |ui| {
            label(ui, tl!("Angle:"));
            let angle = g.geom.map_or(g.angle, |x| x.angle_deg());
            let set = ui
                .add_enabled_ui(placed, |ui| {
                    widgets::spin_plain_named(ui, "angle", Some(tl!("Angle")), angle, "°", 1, 108., 1., -180., &ANGLE_PRESETS)
                })
                .inner;
            if let Some(a) = set {
                edit(app, json!({"angle": a}), Live::Released);
            }
            if widgets::icon_button(ui, "dc-reverse", tl!("Reverse Gradient"), false, ROW).clicked() {
                edit(app, json!({"reverse": true}), Live::Released);
            }
        });
        if g.gradient.kind == GradientKind::Radial && placed {
            row(ui, left, 154., |ui| {
                let icon = icons::icon(ui, "scaling", 15., Tokens::get(ui.ctx()).icon).on_hover_text(tl!("Aspect Ratio"));
                ui.add_space(LABEL - icon.rect.width());
                let aspect = g.geom.map_or(100., |x| x.aspect * 100.);
                if let Some(a) = widgets::spin_plain_named(ui, "aspect", Some(tl!("Aspect Ratio")), aspect, "%", 1, 108., 1., 0.5, &ASPECT_PRESETS) {
                    edit(app, json!({"aspect": a}), Live::Released);
                }
            });
        }
        row(ui, left, 182., |ui| {
            if let Some(mode) = stroke_mode {
                label(ui, tl!("Stroke:"));
                for (m, icon, tip) in [
                    (StrokeGradientMode::Within, "dc-grad-stroke-within", tl!("Gradient within stroke")),
                    (StrokeGradientMode::Along, "dc-grad-stroke-along", tl!("Gradient along stroke")),
                    (StrokeGradientMode::Across, "dc-grad-stroke-across", tl!("Gradient across stroke")),
                ] {
                    if widgets::icon_button(ui, icon, tip, mode == m, ROW).clicked() && mode != m {
                        edit(app, json!({"strokeMode": m.name()}), Live::Released);
                    }
                }
            } else if fill && widgets::check_tip(ui, tl!("Dither"), g.gradient.dither, true, tl!("Fine noise hides banding in the gradient fill")) {
                edit(app, json!({"dither": !g.gradient.dither}), Live::Released);
            }
        });
    });
    ui.scope_builder(UiBuilder::new().id_salt("lite-gradient-stops").max_rect(right).layout(Layout::top_down(Align::Min)), |ui| {
        ui.spacing_mut().item_spacing = vec2(4., 6.);
        ui.spacing_mut().interact_size.y = ROW;
        if freeform {
            // Leave room for the stop palette even if a translated label wraps Delete Point.
            ui.spacing_mut().item_spacing = vec2(2., 2.);
            freeform_section(app, ui, &g, false);
        } else {
            let count = g.gradient.stops.len();
            if count > 0 && app.session.selected_stop().is_none_or(|i| i >= count) && selected_mid(app, ui.ctx(), count).is_none() {
                select_stop(app, Some(0));
            }
            ramp(app, ui, &g.gradient, true);
            stop_fields(app, ui, &g.gradient, true);
        }
    });
}
