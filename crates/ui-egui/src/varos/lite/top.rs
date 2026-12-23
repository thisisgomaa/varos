use super::*;
use crate::varos::tab_reorder as tabs;

/// A document's name on one line of `r`, cut at its end. Arabic is set by the text pipeline, as large
/// as the Latin beside it.
pub(super) fn title(ui: &Ui, r: Rect, name: &str, col: Color32) {
    if name.chars().any(|c| ('\u{600}'..='\u{6ff}').contains(&c)) {
        let id = Id::unique(("lite-ar", name));
        let tex = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(id)).or_else(|| {
            let image = crate::varos::arabic_fonts::render_in(crate::varos::theme::arabic_font_db(), "IBM Plex Sans Arabic", "Regular", name, 44)?;
            let t = ui.ctx().load_texture("lite-tab", image, egui::TextureOptions::LINEAR);
            ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
            Some(t)
        });
        if let Some(tex) = tex {
            let size = tex.size_vec2() / 2.;
            // A long one keeps its beginning, at the right.
            let rect = if size.x > r.width() {
                Align2::RIGHT_CENTER.anchor_size(r.right_center(), size)
            } else {
                Align2::LEFT_CENTER.anchor_size(r.left_center(), size)
            };
            ui.painter_at(r).image(tex.id(), rect, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), col);
            return;
        }
    }
    line(ui, r, name, col, compact::BODY, false);
}

/// `label` on one line of `r`, in the middle or at the left, with an ellipsis where it doesn't fit.
pub(super) fn line(ui: &Ui, r: Rect, label: &str, col: Color32, size: f32, middle: bool) {
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), egui::FontId::proportional(size), col);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let galley = ui.painter().layout_job(job);
    let x = if middle { r.center().x - galley.size().x * 0.5 } else { r.left() };
    ui.painter_at(r).galley(pos2(x, r.center().y - galley.size().y * 0.5), galley, col);
}

fn thumbnail(ui: &Ui, doc: &vectorcraft_doc::Document, uid: u64, revision: u64, r: Rect) {
    let key = Id::unique(("tab-pic", uid));
    let cache = ui.ctx().data(|d| d.get_temp::<(u64, egui::TextureHandle)>(key));
    let tex = if let Some((rev, t)) = cache
        && (rev == revision || ui.input(|i| i.pointer.any_down()))
    {
        t
    } else if let Some(board) = doc.artboards.first() {
        let size = board.rect.width().max(board.rect.height());
        if !size.is_finite() || size <= 0. {
            return;
        }
        let img = vectorcraft_render::Renderer::new().render_region(doc, board.rect, 44. / size, true);
        if img.width == 0 || img.height == 0 {
            return;
        }
        let tex = ui.ctx().load_texture(
            "tab-thumb",
            egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels),
            egui::TextureOptions::LINEAR,
        );
        ui.ctx().data_mut(|d| d.insert_temp(key, (revision, tex.clone())));
        tex
    } else {
        icon(ui, r, "file", DIM, 16.);
        return;
    };
    let sz = tex.size_vec2();
    let rect = Rect::from_center_size(r.center(), sz * (18. / sz.x.max(sz.y)));
    ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
}

pub(super) fn show(app: &mut VectorcraftApp, ui: &mut Ui, bar: Rect, l: &mut Layout) {
    let item = |x, w| Rect::from_min_size(pos2(x, bar.top() + 8.), vec2(w, 28.));
    let mut x = bar.left() + app.titlebar_inset.max(86.);
    let r = item(x, 30.);
    let on_home = home::showing(app);
    if hit(ui, r, "Home").clicked() {
        let action = if on_home { "back" } else { "show" };
        menus::invoke(app, "app.home", json!({"action": action}));
    }
    if on_home {
        ui.painter().rect_filled(r, compact::CONTROL, EDGE);
    }
    icon(ui, r, "house", if on_home { FG } else { DIM }, 15.);
    x += 31.;
    let r = item(x, 30.);
    let button = hit(ui, r, "Menu");
    icon(ui, r, "menu", DIM, 15.);
    egui::Popup::menu(&button).frame(menu::frame(ui)).show(|ui| menu::home(app, ui, l));
    x += 33.;
    // Home has none of the document's buttons.
    let right = if on_home { bar.right() + 157. } else { document_buttons(app, ui, bar) };
    tab_strip(app, ui, bar, x, right, on_home);
}

/// Export, Hide Panels and Panels, at the right. Returns where they end.
fn document_buttons(app: &mut VectorcraftApp, ui: &mut Ui, bar: Rect) -> f32 {
    let item = |x, w| Rect::from_min_size(pos2(x, bar.top() + 8.), vec2(w, 28.));
    let right = bar.right() - 14.;
    let mut b = item(right - 76., 76.);
    let export = hit(ui, b, "Export");
    ui.painter().rect_filled(b, compact::CONTROL, if export.hovered() { Color32::WHITE } else { FG });
    let c = b.left_center() + vec2(15., 0.);
    ui.painter().line_segment([c - vec2(0., 7.), c + vec2(0., 2.)], Stroke::new(1.3, BG));
    ui.painter().add(egui::Shape::line(vec![c - vec2(4., 1.), c + vec2(0., 3.), c + vec2(4., -1.)], Stroke::new(1.3, BG)));
    ui.painter().line_segment([c + vec2(-6., 6.), c + vec2(6., 6.)], Stroke::new(1.3, BG));
    text(ui, Rect::from_min_max(b.min + vec2(21., 0.), b.max), "Export", BG, 12.);
    egui::Popup::menu(&export).frame(menu::frame(ui)).align(egui::RectAlign::BOTTOM_END).show(|ui| menu::export(app, ui));
    b = item(right - 125., 28.);
    ui.painter().vline(right - 87., egui::Rangef::point(b.center().y).expand(7.), Stroke::new(1., EDGE));
    // Tab's own command: every panel and bar goes, and comes back where it was.
    let hidden = focused(app);
    if hit_named(ui, b, "lite-hide-panels", if hidden { "Show Panels" } else { "Hide Panels" }).clicked() {
        menus::invoke(app, "window.dock", json!({}));
    }
    if hidden {
        ui.painter().rect_filled(b, compact::CONTROL, EDGE);
    }
    icon(ui, b, "maximize-2", if hidden { FG } else { DIM }, 15.);
    b = item(right - 157., 28.);
    if hit(ui, b, "Panels").clicked() {
        if menu::panels_open(ui.ctx()) {
            menu::close_panels(ui.ctx());
        } else {
            menu::open_panels(ui.ctx());
        }
    }
    if menu::panels_open(ui.ctx()) {
        ui.painter().rect_filled(b, compact::CONTROL, EDGE);
    }
    icon(ui, b, "lite-panels-list", DIM, 15.);
    ui.ctx().data_mut(|d| d.insert_temp(Id::unique("lite-panels-anchor"), b));
    right
}

/// The document tabs from `x` and the `+` button, left of the buttons that end at `right`.
fn tab_strip(app: &mut VectorcraftApp, ui: &mut Ui, bar: Rect, mut x: f32, right: f32, on_home: bool) {
    let item = |x, w| Rect::from_min_size(pos2(x, bar.top() + 8.), vec2(w, 28.));
    let len = app.session.documents().len();
    let active = app.session.active_index().unwrap_or(0);
    let space = (right - 197. - x).max(70.);
    let count = ((space / 100.) as usize).max(1).min(len);
    let overflow = len > count;
    let w = ((space - if overflow { 50. } else { 0. }) / count.max(1) as f32).clamp(60., 132.);
    let start = active.saturating_sub(count / 2).min(len - count);
    let mut switch = None;
    if overflow {
        let arrow = item(x, 22.);
        if hit(ui, arrow, "Previous").clicked() {
            switch = Some(active.saturating_sub(1));
        }
        icon(ui, arrow, "chevron-left", DIM, 14.);
        x += 24.;
    }
    let strip = item(x, w * count as f32);
    let visible: Vec<_> =
        app.session.documents().iter().skip(start).take(count).enumerate().map(|(i, d)| (d.uid, item(x + i as f32 * w, w - 4.))).collect();
    // Reserve only unoccupied title-bar space for native window moves.
    // A tab keeps the pointer through small vertical trackpad overshoots.
    let drop_zone = Rect::from_min_max(pos2(strip.left() - 26., bar.top()), pos2(right - 158., bar.bottom() + 48.));
    let mut close = None;
    let mut hovered = None;
    for (i, (uid, rect)) in visible.iter().copied().enumerate() {
        let area = rect.expand2(vec2(2., 5.));
        let click = ui.interact(area, Id::unique(("lite-tab", uid)), Sense::click_and_drag());
        let close_rect = Rect::from_center_size(rect.right_center() - vec2(13., 0.), vec2(20., 20.));
        // A drag starting on the close glyph never counts as a click.
        tabs::begin_tab_reorder(app, &click, uid, close_rect);
        if click.hovered() {
            hovered = Some(uid);
            let on_close = click.hover_pos().is_some_and(|p| close_rect.contains(p));
            ui.ctx().set_cursor_icon(if on_close || len < 2 { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Grab });
        }
        if click.clicked() {
            if click.interact_pointer_pos().is_some_and(|p| close_rect.contains(p)) {
                close = Some(start + i);
            } else {
                switch = Some(start + i);
            }
        }
        click.on_hover_text(app.session.documents()[start + i].title());
    }
    let preview = tabs::tab_preview(app, ui.ctx(), drop_zone, &visible);
    let held = preview.dragged.map(|(uid, _)| uid);
    // Paint the dragged tab last, above the animated neighbours.
    for i in (0..visible.len()).filter(|&i| Some(visible[i].0) != held).chain(visible.iter().position(|(uid, _)| Some(*uid) == held)) {
        let uid = visible[i].0;
        let index = start + i;
        let doc = &app.session.documents()[index];
        let name = doc.title();
        let dragging = held == Some(uid);
        let hot = held.is_none() && hovered == Some(uid);
        let mut rect = preview.positions[i].1;
        if let Some((_, drag)) = preview.dragged.filter(|(id, _)| *id == uid) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let cursor = ui.ctx().pointer_interact_pos().unwrap_or(drag.center());
            let valid = drop_zone.contains(cursor);
            let x = drag.left().clamp(strip.left(), (strip.right() - rect.width()).max(strip.left()));
            rect = Rect::from_min_size(pos2(x, rect.top()), rect.size());
            if valid {
                let slot = visible.partition_point(|(_, r)| r.center().x <= cursor.x);
                let target = slot.saturating_sub(usize::from(i < slot)).min(visible.len() - 1);
                let dest = visible[target].1;
                ui.painter().hline(dest.x_range(), bar.bottom() - 4., Stroke::new(2., FG));
            }
            ui.painter().rect(rect, compact::CONTROL, Color32::from_gray(50), Stroke::new(1., if valid { DIM } else { EDGE }), StrokeKind::Inside);
        } else if (active == index && !on_home) || hot {
            ui.painter().rect_filled(rect, compact::CONTROL, Color32::from_gray(if active == index && !on_home { 34 } else { 25 }));
        }
        thumbnail(ui, &doc.doc, uid, doc.revision, Rect::from_center_size(rect.left_center() + vec2(15., 0.), vec2(20., 20.)));
        let title_rect = Rect::from_min_max(rect.min + vec2(30., 0.), rect.max - vec2(23., 0.));
        title(
            ui,
            title_rect,
            name.strip_suffix(".varos").unwrap_or(&name),
            if (active == index && !on_home) || dragging { FG } else { Color32::from_gray(170) },
        );
        let close_rect = Rect::from_center_size(rect.right_center() - vec2(13., 0.), vec2(20., 20.));
        if hot {
            icon(ui, close_rect, "x", FG, 13.);
        } else if doc.is_dirty() {
            ui.painter().circle_filled(close_rect.center(), 3., DIM);
        }
    }
    tabs::finish_tab_reorder(app, ui, drop_zone, &visible);
    if let Some(i) = close
        && let Err(e) = crate::unsaved::close(app, i)
    {
        app.status(e);
    }
    x = strip.right();
    if overflow {
        let arrow = item(x, 22.);
        if hit(ui, arrow, "Next").clicked() {
            switch = Some((active + 1).min(len - 1));
        }
        icon(ui, arrow, "chevron-right", DIM, 14.);
        x += 24.;
    }
    if on_home && switch == Some(active) {
        menus::invoke(app, "app.home", json!({"action": "back"}));
    }
    if let Some(i) = switch
        && i != active
        && app.session.set_active(i)
    {
        if app.session.tool_id() == "artboard"
            && let Some(n) = app.session.active().map(|d| d.doc.artboards.len())
        {
            let selected = crate::panels::artboards::selected(app, n);
            crate::panels::artboards::select(app, selected);
        }
        ui.ctx().request_repaint();
    }
    let add = item(x, 29.);
    let new = hit(ui, add, "New canvas");
    egui::Popup::menu(&new).frame(menu::frame(ui)).show(|ui| home::new_menu(app, ui));
    icon(ui, add, "plus", DIM, 16.);
    if add.right() + 6. < right - 161. {
        crate::titlebar::drag_area(ui, Rect::from_min_max(pos2(add.right() + 3., bar.top()), pos2(right - 161., bar.bottom())));
    }
}
