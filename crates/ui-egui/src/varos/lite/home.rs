//! Lite's Home: a new canvas from a size preset, Open, and the recent files. It shows with no
//! document open and from the house icon ([`crate::varos::home::is_home`]). The recent files and
//! their pictures are read on a worker thread; the names show at once.
use super::top::line;
use super::*;
use crate::varos::home::{Listed, list_recent};
use std::sync::{Arc, Mutex, mpsc};
use vectorcraft_doc::Unit;
use vectorcraft_engine::cmd::newdoc::{self, DocSettings};

/// The preset categories Home offers; New Document has the rest.
pub(super) const KINDS: [&str; 3] = ["Social", "Branding", "Print"];
/// The size of a quick new canvas (the first row of the `+` menu).
const GAP: f32 = 10.;
const FILE_CARD: cards::Card = cards::Card { min: 168., height: 176. };
const SIZE_CARD: cards::Card = cards::Card { min: 118., height: 122. };

/// How cards of a kind fill a row.
mod cards {
    pub(super) struct Card {
        pub min: f32,
        pub height: f32,
    }
    impl Card {
        /// Cards in a row `width` wide, and how wide each is.
        pub(super) fn row(&self, width: f32) -> (usize, f32) {
            let n = (((width + super::GAP) / (self.min + super::GAP)) as usize).max(1);
            (n, ((width - super::GAP * (n - 1) as f32) / n as f32).floor())
        }
    }
}

/// Whether Home is what the window shows.
pub(super) fn showing(app: &VectorcraftApp) -> bool {
    crate::varos::home::is_home(app)
}

/// The main menu or the command search on Home runs `id`: one about the document behind Home shows
/// it first, so nothing changes out of sight.
pub(super) fn leave_for(app: &mut VectorcraftApp, id: &str) {
    let stays = ["app.", "help.", "file.new", "file.open", "file.clearRecent", "edit.preferences", "edit.keyboardShortcuts"];
    if app.session.active().is_some() && !stays.iter().any(|s| id.starts_with(s)) {
        app.ui.home = None;
    }
}

type Reply = (usize, Listed);
/// The recent files as last read.
#[derive(Default)]
struct Files {
    paths: Vec<String>,
    /// The Home view they were read for ([`crate::varos::home::View::generation`]).
    generation: u64,
    items: Vec<Option<(Listed, Option<egui::TextureHandle>)>>,
    worker: Option<mpsc::Receiver<Reply>>,
    /// The last pass Home was drawn in, and when to look again for pictures still being made.
    drawn: u64,
    again: Option<f64>,
    looks: u8,
}
/// A picture made when a file was just saved is ready within this many looks, this far apart.
const LOOKS: u8 = 3;
const LOOK_AFTER: f64 = 2.;

impl Files {
    fn read(&mut self, paths: &[String]) {
        if self.paths != paths {
            // A file taken off the list leaves the others as they are.
            let mut old: Vec<_> = self.paths.iter().cloned().zip(std::mem::take(&mut self.items)).collect();
            self.items = paths.iter().map(|p| old.iter().position(|(q, _)| q == p).and_then(|i| old.swap_remove(i).1)).collect();
            self.paths = paths.to_vec();
        }
        let (tx, rx) = mpsc::channel();
        let paths = self.paths.clone();
        let read = list_recent(paths);
        let send = move || {
            for reply in read.enumerate() {
                // Home has asked again since, or closed.
                if tx.send(reply).is_err() {
                    return;
                }
            }
        };
        // Tests read in place: the same picture on every run. Without threads (the web) nothing is read.
        if cfg!(test) {
            send();
        } else if std::thread::Builder::new().name("varos-lite-home".into()).spawn(send).is_err() {
            return;
        }
        self.worker = Some(rx);
        self.again = None;
    }
    /// What the worker sent since the last frame.
    fn take(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.worker else { return };
        loop {
            match rx.try_recv() {
                Ok((i, mut listed)) => {
                    let texture = listed.image.take().map(|image| ctx.load_texture("lite-home", image, egui::TextureOptions::LINEAR));
                    if let Some(item) = self.items.get_mut(i) {
                        *item = Some((listed, texture));
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(30));
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
        self.worker = None;
        if self.looks > 0 && self.items.iter().flatten().any(|(f, picture)| f.found && picture.is_none()) {
            self.looks -= 1;
            self.again = Some(ctx.input(|i| i.time) + LOOK_AFTER);
        }
    }
}

fn files(app: &VectorcraftApp, ctx: &egui::Context) -> Arc<Mutex<Files>> {
    let files: Arc<Mutex<Files>> = ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Files>>>(Id::unique("lite-home-files")).clone());
    if let Ok(mut f) = files.lock() {
        let (pass, now) = (ctx.cumulative_pass_nr(), ctx.input(|i| i.time));
        let paths = crate::io::recent_files(app);
        let generation = app.ui.home_view.generation;
        let shown_again = f.drawn == 0 || pass > f.drawn + 1;
        if shown_again {
            f.looks = LOOKS;
        }
        if shown_again || f.paths != paths || f.generation != generation || f.again.is_some_and(|at| now >= at) {
            f.generation = generation;
            f.read(paths);
        }
        f.drawn = pass;
        f.take(ctx);
        if let Some(at) = f.again {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((at - now).max(0.)));
        }
    }
    files
}

/// A preset's name without what is shown beside it: `Social Square Post 1080×1080` is `Square Post`.
pub(super) fn short(name: &str) -> &str {
    let name = dialogs::preset_name(name);
    let size = name
        .char_indices()
        .find(|(i, c)| c.is_ascii_digit() && name.get(..*i).is_some_and(|s| s.ends_with(' ')) && name.get(*i..).is_some_and(|s| s.contains('×')));
    let name = size.and_then(|(i, _)| name.get(..i)).unwrap_or(name).trim_end();
    name.strip_prefix("Social ").unwrap_or(name)
}

/// What was chosen on Home or in the `+` menu.
struct Do(&'static str, serde_json::Value);
fn act(app: &mut VectorcraftApp, action: Option<Do>) {
    if let Some(Do(id, params)) = action {
        menus::invoke(app, id, params);
    }
}
fn new(preset: &DocSettings) -> Do {
    Do("file.new", json!({"preset": preset.name}))
}

fn button(ui: &mut Ui, label: &str, w: f32, primary: bool, on: bool) -> egui::Response {
    let (r, res) = ui.allocate_exact_size(vec2(w, 28.), Sense::click());
    let hot = res.hovered() || res.has_focus();
    let (fill, ink) = match (primary, on) {
        (true, _) => (if hot { Color32::WHITE } else { FG }, BG),
        (_, true) => (Color32::from_gray(52), FG),
        _ => (Color32::from_gray(if hot { 44 } else { 30 }), if hot { FG } else { DIM }),
    };
    ui.painter().rect_filled(r, compact::CONTROL, fill);
    text(ui, r, label, ink, compact::BODY);
    res.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
    res.on_hover_cursor(egui::CursorIcon::PointingHand)
}
/// As wide as `label` on a button.
fn wide(ui: &Ui, label: &str) -> f32 {
    ui.painter().layout_no_wrap(label.to_string(), egui::FontId::proportional(compact::BODY), FG).size().x + 24.
}
fn heading(ui: &mut Ui, label: &str) {
    let font = crate::theme::semibold(compact::HEADING);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, FG);
    let (r, res) = ui.allocate_exact_size(vec2(galley.size().x + 12., 28.), Sense::hover());
    ui.painter().galley(r.left_center() - vec2(0., galley.size().y * 0.5), galley, FG);
    res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
}
fn card(ui: &Ui, r: Rect, res: &egui::Response) {
    let hot = res.hovered() || res.has_focus();
    ui.painter().rect(
        r,
        compact::POPUP,
        Color32::from_gray(if hot { 38 } else { 29 }),
        Stroke::new(1., Color32::from_gray(if hot { 78 } else { 46 })),
        StrokeKind::Inside,
    );
}
/// A preset's size as people say it: paper that is no whole number of points in millimetres.
pub(super) fn size(preset: &DocSettings) -> String {
    let [w, h] = [preset.width, preset.height];
    if preset.units == Unit::Points && [w, h].iter().any(|v| (v - v.round()).abs() > 1e-6) {
        return format!("{:.0} × {:.0} mm", Unit::Millimeters.from_pt(w), Unit::Millimeters.from_pt(h));
    }
    preset.size_label()
}

/// The cards of a size, by row; `None`: the one for a size of one's own.
fn sizes(ui: &mut Ui, presets: &[DocSettings]) -> Option<Do> {
    let mut chosen = None;
    let (n, w) = SIZE_CARD.row(ui.available_width());
    let cards: Vec<Option<&DocSettings>> = presets.iter().map(Some).chain([None]).collect();
    for row in cards.chunks(n) {
        ui.horizontal(|ui| {
            for preset in row {
                let (r, res) = ui.allocate_exact_size(vec2(w, SIZE_CARD.height), Sense::click());
                card(ui, r, &res);
                let page = Rect::from_center_size(r.center_top() + vec2(0., 42.), vec2(52., 52.));
                let name_row = Rect::from_min_size(r.left_bottom() + vec2(8., -48.), vec2(w - 16., 18.));
                let size_row = name_row.translate(vec2(0., 19.));
                let (name, dims, label) = match preset {
                    Some(p) => {
                        let shape = vec2(p.width as f32, p.height as f32);
                        let k = 52. / shape.x.max(shape.y).max(1.);
                        let page = Rect::from_center_size(page.center(), (shape * k).max(vec2(6., 6.)));
                        ui.painter().rect(page, compact::ICON, Color32::from_gray(58), Stroke::new(1., Color32::from_gray(120)), StrokeKind::Inside);
                        (short(&p.name), size(p), dialogs::preset_name(&p.name))
                    }
                    None => {
                        icon(ui, page, "plus", DIM, 20.);
                        (tl!("Custom size…"), tl!("Any size or unit").to_string(), tl!("Custom size…"))
                    }
                };
                line(ui, name_row, name, FG, compact::BODY, true);
                line(ui, size_row, &dims, DIM, compact::LABEL, true);
                res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
                if res.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    chosen = Some(preset.map_or(Do("file.newDialog", json!({})), new));
                }
            }
        });
    }
    chosen
}

/// What can be done with a recent file, on its `…` button and a right click.
fn file_menu(app: &VectorcraftApp, ui: &mut Ui, path: &str, found: bool, chosen: &mut Option<Do>) {
    crate::varos::theme::lite_appearance::menu(ui);
    ui.spacing_mut().item_spacing.y = 0.;
    for (label, action, on) in [
        (tl!("Open"), "open", true),
        (tl!("Show in Finder"), "reveal", found && app.services.reveal.is_some()),
        (tl!("Remove from Recents"), "removeRecent", true),
    ] {
        if on && menu::row(ui, label, "", 180.).clicked() {
            *chosen = Some(Do("app.home", json!({"action": action, "path": path})));
            ui.close();
        }
    }
}

fn recent(app: &VectorcraftApp, ui: &mut Ui, files: &Files) -> Option<Do> {
    let mut chosen = None;
    let (n, w) = FILE_CARD.row(ui.available_width());
    let rows: Vec<_> = files.paths.iter().zip(&files.items).collect();
    for row in rows.chunks(n) {
        ui.horizontal(|ui| {
            for (path, item) in row {
                let (r, res) = ui.allocate_exact_size(vec2(w, FILE_CARD.height), Sense::click());
                let listed = item.as_ref().map(|(f, _)| f);
                let name = std::path::Path::new(path).file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
                let name = name.strip_suffix(".varos").unwrap_or(&name);
                res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                if !ui.is_rect_visible(r) {
                    continue;
                }
                card(ui, r, &res);
                let found = listed.is_none_or(|f| f.found);
                let thumb = r.with_max_y(r.bottom() - 50.).shrink(6.);
                ui.painter().rect_filled(thumb, compact::CONTROL, Color32::from_gray(17));
                if let Some(picture) = item.as_ref().and_then(|(_, t)| t.as_ref()) {
                    let size = picture.size_vec2();
                    let k = ((thumb.width() - 12.) / size.x.max(1.)).min((thumb.height() - 12.) / size.y.max(1.));
                    let at = Rect::from_center_size(thumb.center(), size * k);
                    ui.painter().image(picture.id(), at, Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)), Color32::WHITE);
                } else {
                    icon(ui, thumb, "file", Color32::from_gray(80), 22.);
                }
                let title = Rect::from_min_size(r.left_bottom() + vec2(10., -46.), vec2(w - 44., 20.));
                top::title(ui, title, name, if found { FG } else { DIM });
                let under = match listed {
                    Some(f) if !f.found => tl!("Not found").to_string(),
                    Some(f) => crate::varos::home::edited(f.modified, std::time::SystemTime::now()),
                    None => String::new(),
                };
                line(ui, title.translate(vec2(0., 20.)).with_max_x(r.right() - 10.), &under, DIM, compact::LABEL, false);
                let more = Rect::from_center_size(r.right_bottom() - vec2(20., 36.), vec2(24., 22.));
                let options = ui.interact(more, Id::unique(("lite-home-file", path)), Sense::click());
                if options.hovered() {
                    ui.painter().rect_filled(more, compact::CONTROL, Color32::from_gray(58));
                }
                icon(ui, more, "ellipsis", if options.hovered() { FG } else { DIM }, 14.);
                options.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {name}", tl!("File options"))));
                egui::Popup::menu(&options).frame(menu::frame(ui)).show(|ui| file_menu(app, ui, path, found, &mut chosen));
                egui::Popup::context_menu(&res).frame(menu::frame(ui)).show(|ui| file_menu(app, ui, path, found, &mut chosen));
                if res.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(path.as_str()).clicked() {
                    chosen = Some(Do("app.home", json!({"action": "open", "path": path})));
                }
            }
        });
    }
    chosen
}

pub(super) fn show(app: &mut VectorcraftApp, ui: &mut Ui, area: Rect) {
    app.canvas_rect = None;
    rounded(ui, area, BG);
    let mut chosen = None;
    let ctx = ui.ctx().clone();
    let inner = area.shrink(1.);
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt("lite-home").max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(inner);
    child.spacing_mut().scroll = crate::widgets::list_scroll_style();
    egui::ScrollArea::vertical().id_salt("lite-home-scroll").auto_shrink([false, false]).show(&mut child, |ui| {
        let width = (ui.available_width() - 56.).min(1060.);
        let side = ((ui.available_width() - width) * 0.5).floor();
        ui.add_space(26.);
        ui.horizontal(|ui| {
            ui.add_space(side);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = vec2(GAP, GAP);
                let kind_id = Id::unique("lite-home-kind");
                let kind = ctx.data(|d| d.get_temp::<usize>(kind_id)).unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    heading(ui, tl!("New"));
                    for (i, name) in KINDS.iter().enumerate() {
                        let name = crate::i18n::t(name);
                        if button(ui, name, wide(ui, name), false, i == kind).clicked() {
                            ctx.data_mut(|d| d.insert_temp(kind_id, i));
                        }
                    }
                    let open = tl!("Open…");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if button(ui, open, wide(ui, open), true, false).clicked() {
                            chosen = Some(Do("file.open", json!({})));
                        }
                    });
                });
                let presets = KINDS.get(kind).and_then(|k| newdoc::category(&app.session, k)).unwrap_or_default();
                chosen = sizes(ui, &presets).or(chosen.take());
                ui.add_space(18.);
                heading(ui, tl!("Recent files"));
                let files = files(app, &ctx);
                if let Ok(files) = files.lock() {
                    if files.paths.is_empty() {
                        let (r, _) = ui.allocate_exact_size(vec2(width, 96.), Sense::hover());
                        ui.painter().rect_stroke(r, compact::POPUP, Stroke::new(1., EDGE), StrokeKind::Inside);
                        text(ui, r, tl!("Files you open or save show here."), DIM, compact::BODY);
                    } else {
                        chosen = recent(app, ui, &files).or(chosen.take());
                    }
                }
                ui.add_space(20.);
            });
        });
    });
    act(app, chosen);
}

/// The `+` button's menu: a quick canvas first, then the sizes Home has.
pub(super) fn new_menu(app: &mut VectorcraftApp, ui: &mut Ui) {
    const W: f32 = 236.;
    crate::varos::theme::lite_appearance::menu(ui);
    ui.set_min_width(W);
    ui.spacing_mut().item_spacing.y = 0.;
    ui.spacing_mut().interact_size = vec2(W, 26.);
    let mut chosen = None;
    // A free canvas, without an artboard: the Artboard tool adds one where it is needed.
    if menu::row(ui, tl!("Quick canvas"), "", W).clicked() {
        chosen = Some(Do("file.newBoard", json!({})));
    }
    menu::rule(ui, W);
    for kind in KINDS {
        ui.menu_button(crate::i18n::t(kind), |ui| {
            crate::varos::theme::lite_appearance::menu(ui);
            ui.spacing_mut().item_spacing.y = 0.;
            for preset in newdoc::category(&app.session, kind).unwrap_or_default() {
                if menu::row(ui, short(&preset.name), &size(&preset), 270.).clicked() {
                    chosen = Some(new(&preset));
                }
            }
        });
    }
    menu::rule(ui, W);
    if menu::row(ui, tl!("Custom size…"), &shortcut("file.newDialog"), W).clicked() {
        chosen = Some(Do("file.newDialog", json!({})));
    }
    if menu::row(ui, tl!("Open…"), &shortcut("file.open"), W).clicked() {
        chosen = Some(Do("file.open", json!({})));
    }
    if chosen.is_some() {
        ui.close();
    }
    act(app, chosen);
}
fn shortcut(id: &str) -> String {
    menus::shortcut_of(id).map(menus::pretty_shortcut).unwrap_or_default()
}

/// How many recent files show their picture.
#[cfg(all(test, feature = "lite-tests"))]
pub(super) fn pictures(ctx: &egui::Context) -> usize {
    let files = ctx.data(|d| d.get_temp::<Arc<Mutex<Files>>>(Id::unique("lite-home-files")));
    files.and_then(|f| f.lock().ok().map(|f| f.items.iter().flatten().filter(|(_, t)| t.is_some()).count())).unwrap_or(0)
}
