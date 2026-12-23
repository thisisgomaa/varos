//! One palette for Lite's chrome: neutral, focus and checks included. Keep document colors, guides,
//! selection outlines and control hit regions owned by the editor.
use crate::theme::Tokens;
use crate::varos::theme_components::compact;
use egui::{Color32, CornerRadius, FontId, Stroke, TextStyle, Ui, Visuals, vec2};

fn gray(value: u8) -> Color32 {
    Color32::from_gray(value)
}

pub(super) fn tokens(base: Tokens) -> Tokens {
    Tokens {
        dark: true,
        app_bar: gray(9),
        panel: gray(25),
        panel_darker: gray(21),
        tab_strip: gray(22),
        input: gray(39),
        input_border: gray(52),
        border: gray(54),
        divider: gray(48),
        button: gray(42),
        button_border: gray(60),
        hover: gray(49),
        tool_active: gray(59),
        row_selected: gray(54),
        text: gray(219),
        text_strong: gray(239),
        text_dim: gray(164),
        text_disabled: gray(119),
        icon: gray(190),
        // Focus rings, checks and picked cells; the canvas has its own selection colours.
        accent: gray(150),
        accent_strong: gray(108),
        ruler: gray(24),
        ruler_tick: gray(151),
        measure_bg: gray(27),
        radius: compact::CONTROL,
        ..base
    }
}

pub(super) fn visuals(v: &mut Visuals, t: Tokens) {
    v.window_fill = gray(27);
    v.window_stroke = Stroke::new(1., gray(58));
    v.window_corner_radius = CornerRadius::same(compact::WINDOW);
    v.menu_corner_radius = CornerRadius::same(compact::POPUP);
    v.popup_shadow = compact::popup_shadow();
    v.window_shadow = compact::window_shadow();
    v.faint_bg_color = gray(30);
    v.selection.bg_fill = gray(66);
    v.selection.stroke = Stroke::new(1., t.text_strong);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1., t.divider);
    v.widgets.inactive.bg_stroke = Stroke::new(1., t.input_border);
    v.widgets.hovered.bg_fill = t.hover;
    v.widgets.hovered.weak_bg_fill = t.hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1., gray(72));
    v.widgets.open.bg_stroke = Stroke::new(1., gray(80));
}

pub(super) fn style(s: &mut egui::Style) {
    s.text_styles.insert(TextStyle::Body, FontId::proportional(compact::BODY));
    s.text_styles.insert(TextStyle::Button, FontId::new(compact::BODY, egui::FontFamily::Name(super::FONT_UI_MEDIUM.into())));
    // A `DragValue`'s number, as every other field's.
    let number = TextStyle::Name("varos-lite-number".into());
    s.text_styles.insert(number.clone(), FontId::proportional(compact::LABEL));
    s.drag_value_text_style = number;
    s.spacing.menu_margin = egui::Margin::same(7);
    s.interaction.tooltip_grace_time = 0.;
}

/// egui's menu modifier resets horizontal padding. Reapply it to lists only,
/// leaving panel editors, nested controls and custom font samples alone.
pub(crate) fn menu(ui: &mut Ui) {
    if !crate::varos::lite::ENABLED {
        return;
    }
    let spacing = ui.spacing_mut();
    spacing.button_padding = vec2(8., 3.);
    spacing.item_spacing.y = 2.;
    spacing.interact_size.y = 26.;
    let widgets = &mut ui.visuals_mut().widgets;
    widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    widgets.inactive.bg_stroke = Stroke::NONE;
    widgets.hovered.bg_stroke = Stroke::NONE;
    widgets.hovered.weak_bg_fill = gray(47);
    widgets.active.bg_stroke = Stroke::NONE;
}

pub(crate) fn arrow(ui: &Ui, rect: egui::Rect, open: bool) {
    let c = rect.center();
    let y = if open { -1.75 } else { 1.75 };
    ui.painter().add(egui::Shape::line(vec![c + vec2(-3.5, -y), c + vec2(0., y), c + vec2(3.5, -y)], Stroke::new(1.2, Tokens::get(ui.ctx()).icon)));
}

// Only explicit app.status events are notices. Polling ui.status would repeat
// persisted readouts and miss a second save of the same file.
#[derive(Default)]
pub(crate) struct Notice {
    message: String,
    until: Option<f64>,
    severity: Option<Severity>,
}

#[derive(PartialEq, Debug, Clone, Copy)]
enum Severity {
    Success,
    Failure,
    Info,
}

impl Notice {
    pub(crate) fn report(&mut self, message: &str) {
        let message = message.trim();
        // Progress belongs to the live progress UI. Never let a queued job
        // obscure a failure from an earlier job in the same frame.
        if message.is_empty() || message.ends_with('…') {
            return;
        }
        let lower = message.to_ascii_lowercase();
        let level = if [
            "failed",
            "couldn't",
            "cannot ",
            "can't ",
            "denied",
            "error",
            "unable to",
            "not permitted",
            "read-only",
            "not found",
            "no space left",
            "invalid ",
        ]
        .iter()
        .any(|word| lower.contains(word))
        {
            Severity::Failure
        } else if !lower.contains("note(s)") && ["saved ", "exported ", "downloaded ", "installed "].iter().any(|prefix| lower.starts_with(prefix)) {
            Severity::Success
        } else {
            Severity::Info
        };
        if self.severity == Some(Severity::Failure) && self.until.is_none() && level != Severity::Failure {
            return;
        }
        self.message = message.to_owned();
        self.severity = Some(level);
        self.until = None;
    }

    fn remaining(&mut self, now: f64) -> Option<f64> {
        let life = match self.severity? {
            Severity::Failure => 6.,
            Severity::Info => 4.,
            Severity::Success => 2.4,
        };
        let end = *self.until.get_or_insert(now + life);
        if now >= end {
            *self = Self::default();
            None
        } else {
            Some(end - now)
        }
    }

    pub(crate) fn show(&mut self, ctx: &egui::Context, canvas: Option<egui::Rect>) {
        if self.severity.is_none() {
            return;
        }
        let Some(seconds) = self.remaining(ctx.input(|i| i.time)) else { return };
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(seconds));
        let rect = canvas.unwrap_or_else(|| ctx.content_rect()).intersect(ctx.content_rect());
        if rect.width() < 110. || rect.height() < 120. {
            return;
        }
        let mut job = egui::text::LayoutJob::simple_singleline(crate::i18n::msg(&self.message), FontId::proportional(compact::BODY), gray(234));
        job.wrap.max_width = (rect.width() - 68.).min(480.);
        job.wrap.max_rows = 4;
        job.wrap.overflow_character = Some('…');
        let text = ctx.fonts_mut(|f| f.layout_job(job));
        let size = text.size() + vec2(40., 18.);
        let y = (rect.top() + 76.).min(rect.bottom() - size.y - 6.);
        let card = egui::Rect::from_min_size(egui::pos2(rect.center().x - size.x / 2., y), size);
        // Pure paint: no hit target, keyboard focus or modal state.
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("lite-notice")));
        p.rect_filled(card.translate(vec2(0., 2.)), compact::PILL, Color32::from_black_alpha(60));
        p.rect(card, compact::PILL, gray(30), Stroke::new(1., gray(68)), egui::StrokeKind::Inside);
        let signal = match self.severity {
            Some(Severity::Failure) => Color32::from_rgb(255, 127, 115),
            Some(Severity::Success) => Color32::from_rgb(118, 215, 164),
            _ => gray(181),
        };
        p.circle_filled(card.left_center() + vec2(14., 0.), 3.5, signal);
        p.galley(card.min + vec2(26., 9.), text, gray(234));
    }
}

#[cfg(test)]
mod notice_tests {
    use super::*;
    #[test]
    fn lite_notice_repeated_save_restarts_then_expires() {
        let mut n = Notice::default();
        n.report("Saving design.varos…");
        assert!(n.remaining(1.).is_none());
        n.report("Saved design.varos");
        assert_eq!(n.severity, Some(Severity::Success));
        assert!(n.remaining(2.).is_some());
        n.report("Saved design.varos");
        assert!(n.remaining(4.).is_some());
        assert!(n.remaining(5.).is_some());
        assert!(n.remaining(7.).is_none());
        assert!(n.remaining(20.).is_none());
    }
    #[test]
    fn lite_notice_errors_survive_same_frame_completion() {
        for error in ["Saving design.varos failed: disk full", "Couldn't open illustration.svg: invalid file", "Export failed: no space left"] {
            let mut n = Notice::default();
            n.report(error);
            n.report("Saved another.varos");
            assert_eq!(n.severity, Some(Severity::Failure));
            assert_eq!(n.message, error);
            assert_eq!(n.remaining(10.), Some(6.));
            assert!(n.remaining(16.).is_none());
        }
    }
}
