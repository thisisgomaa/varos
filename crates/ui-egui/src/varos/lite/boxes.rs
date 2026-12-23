//! Every panel of Lite in one system of boxes: a box holds one panel, or several as tabs, in a
//! column at a side of the window or floating over the canvas. Properties and Layers are panels
//! like the rest.
//!
//! The parts are the Varos box shell's ([`crate::varos::shell`]): a box is its [`PanelBox`] (tabs,
//! one in front), a floating one its [`Float`], every panel has one owner, and a drag changes
//! nothing until it is released, which Escape or a lost pointer prevents. A column is a list, not
//! the shell's ratio tree: a box is as tall as its contents (or as its divider made it) and a
//! column that doesn't fit scrolls.
use super::*;
use crate::theme::Tokens;
use crate::varos::shell::floats::{self, Float};
use crate::varos::shell::tree::{PanelBox, SEAM};
use egui::{Vec2, lerp};
use std::collections::HashMap;

/// A box's title row.
pub(super) const HEAD: f32 = 36.;
/// Around a box's contents: at the sides, under the title row and at the bottom.
const PAD: Vec2 = vec2(10., 8.);
/// Between a column and the canvas.
const GAP: f32 = 7.;
/// The canvas keeps this width between two columns: the tool strip's shortest, and its margins.
const MIN_CANVAS: f32 = 270.;
/// A divider makes no box lower than this.
const MIN_H: f32 = 96.;
/// Boxes taller than this (or half the column) give way, in a full column, before it scrolls.
const SOFT: f32 = 300.;
/// A box whose contents were never drawn, and the least one of [`FILLS`] takes.
const GUESS: f32 = 220.;
const FILL_H: f32 = 260.;
/// Panels as tall as they are given: their own list scrolls, over a bottom bar.
const FILLS: &[&str] = &["layers", "glyphs", "libraries"];
/// A floating box when it is made, and its narrowest.
const FLOAT: Vec2 = vec2(300., 380.);
const FLOAT_MIN_W: f32 = 260.;
/// Between a floating panel and the strips.
const CLEAR: f32 = 8.;
/// A docked or listed panel let go this near where it was taken stays.
const SLOP: f32 = 24.;

/// A docked box, and the height its divider gave it (`None`: its contents').
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Docked {
    #[serde(rename = "box")]
    panels: PanelBox,
    #[serde(default)]
    height: Option<f32>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Boxes {
    /// The left and right columns, top to bottom, and their widths.
    columns: [Vec<Docked>; 2],
    widths: [f32; 2],
    floats: Vec<Float>,
}
impl Default for Boxes {
    fn default() -> Self {
        let mut b = Self::empty([350., 297.]);
        b.dock(0, group(&["layers"], 0), None);
        b.dock(1, group(&["properties"], 0), None);
        b
    }
}

/// A box of `tabs`; it gets its id where it lands.
pub(super) fn group<S: AsRef<str>>(tabs: &[S], active: usize) -> PanelBox {
    PanelBox { id: 0, tabs: tabs.iter().map(|t| t.as_ref().to_string()).collect(), active, collapsed: false }
}

impl Boxes {
    pub(super) fn empty(widths: [f32; 2]) -> Self {
        Self { columns: [vec![], vec![]], widths, floats: vec![] }
    }
    pub(super) fn set_width(&mut self, side: usize, width: f32) {
        if let Some(w) = self.widths.get_mut(side) {
            *w = width;
        }
    }
    fn all(&self) -> impl Iterator<Item = &PanelBox> {
        self.columns.iter().flatten().map(|d| &d.panels).chain(self.floats.iter().map(|f| &f.panels))
    }
    fn all_mut(&mut self) -> impl Iterator<Item = &mut PanelBox> {
        self.columns.iter_mut().flatten().map(|d| &mut d.panels).chain(self.floats.iter_mut().map(|f| &mut f.panels))
    }
    /// Every panel with a box, behind another tab or not.
    pub(super) fn placed(&self) -> Vec<String> {
        self.all().flat_map(|b| b.tabs.iter().cloned()).collect()
    }
    pub(super) fn has(&self, panel: &str) -> bool {
        self.find(panel).is_some()
    }
    /// The box `panel` is in.
    pub(super) fn find(&self, panel: &str) -> Option<u32> {
        self.all().find(|b| b.tabs.iter().any(|t| t == panel)).map(|b| b.id)
    }
    fn get(&self, id: u32) -> Option<&PanelBox> {
        self.all().find(|b| b.id == id)
    }
    /// The column box `id` is in, and where.
    fn at(&self, id: u32) -> Option<(usize, usize)> {
        self.columns.iter().enumerate().find_map(|(side, c)| Some((side, c.iter().position(|d| d.panels.id == id)?)))
    }
    pub(super) fn is_docked(&self, id: u32) -> bool {
        self.at(id).is_some()
    }
    /// Put `panel` in front of its box.
    pub(super) fn show(&mut self, panel: &str) -> Option<u32> {
        self.all_mut().find_map(|b| {
            b.active = b.tabs.iter().position(|t| t == panel)?;
            Some(b.id)
        })
    }
    fn next_id(&self) -> u32 {
        self.all().map(|b| b.id).max().unwrap_or(0).saturating_add(1)
    }
    pub(super) fn take(&mut self, panel: &str) {
        for b in self.all_mut() {
            if let Some(i) = b.tabs.iter().position(|t| t == panel) {
                b.tabs.remove(i);
                if b.active > i || b.active >= b.tabs.len() {
                    b.active = b.active.saturating_sub(1);
                }
            }
        }
        for column in &mut self.columns {
            column.retain(|d| !d.panels.tabs.is_empty());
        }
        self.floats.retain(|f| !f.panels.tabs.is_empty());
    }
    /// `moved`'s panels out of their boxes, as one box with an id: its own when it is a whole box.
    fn lift(&mut self, mut moved: PanelBox) -> PanelBox {
        let own = self.all().find(|b| b.tabs == moved.tabs).map(|b| b.id);
        moved.id = own.unwrap_or_else(|| self.next_id());
        for panel in &moved.tabs {
            self.take(panel);
        }
        moved
    }
    /// The tab of `from` shows `to`; with `to` in a box already, that one stays alone.
    pub(super) fn rename(&mut self, from: &str, to: &str) {
        if self.has(to) {
            return self.take(from);
        }
        for tab in self.all_mut().flat_map(|b| b.tabs.iter_mut()).filter(|t| *t == from) {
            *tab = to.to_string();
        }
    }
    /// What a saved layout may hold: each panel `known` and once, in boxes with ids of their own.
    pub(super) fn keep(&mut self, known: &dyn Fn(&str) -> bool) {
        let mut seen: Vec<String> = vec![];
        let mut id = 0;
        for b in self.all_mut() {
            let front = b.front().map(str::to_string);
            b.tabs.retain(|p| {
                let good = known(p) && !seen.contains(p);
                if good {
                    seen.push(p.clone());
                }
                good
            });
            b.active = b.tabs.iter().position(|t| Some(t) == front.as_ref()).unwrap_or(0);
            b.collapsed = false;
            id += 1;
            b.id = id;
        }
        for column in &mut self.columns {
            column.retain(|d| !d.panels.tabs.is_empty());
            for d in column {
                d.height = d.height.filter(|h| h.is_finite());
            }
        }
        self.floats.retain(|f| !f.panels.tabs.is_empty());
        self.widths = self.widths.map(|w| if w.is_finite() { w } else { 300. });
    }

    /// Put `moved` in the column at `side`: at its bottom, or beside a box (`true`: under it).
    pub(super) fn dock(&mut self, side: usize, moved: PanelBox, beside: Option<(u32, bool)>) -> u32 {
        let panels = self.lift(moved);
        let id = panels.id;
        let at = beside.and_then(|(b, under)| self.at(b).map(|(s, i)| (s, i + usize::from(under))));
        let end = self.columns.get(side).map_or(0, Vec::len);
        let (side, i) = at.unwrap_or((side, end));
        if let Some(column) = self.columns.get_mut(side) {
            column.insert(i.min(column.len()), Docked { panels, height: None });
        }
        id
    }
    pub(super) fn float(&mut self, moved: PanelBox, rect: Rect) -> u32 {
        let panels = self.lift(moved);
        let id = panels.id;
        self.floats.push(Float { panels, rect: [rect.left(), rect.top(), rect.width(), rect.height()], owner_area: 0 });
        id
    }
    /// `moved`'s panels become tabs of box `id` from `index` on, its front one in front; for tabs
    /// of `id` itself, `index` counts the others.
    fn join(&mut self, id: u32, moved: PanelBox, index: usize) {
        let front = moved.front().map(str::to_string);
        // The box must outlive its tabs' way out of it.
        if self.get(id).is_none_or(|b| b.tabs.iter().all(|t| moved.tabs.contains(t))) {
            return;
        }
        for panel in &moved.tabs {
            self.take(panel);
        }
        if let Some(b) = self.all_mut().find(|b| b.id == id) {
            let index = index.min(b.tabs.len());
            b.tabs.splice(index..index, moved.tabs);
            b.active = b.tabs.iter().position(|t| Some(t) == front.as_ref()).unwrap_or(0);
        }
    }
}

/// How tall a docked box wants to be.
#[derive(Clone, Copy)]
struct Want {
    height: f32,
    /// What its contents need.
    own: f32,
    /// A divider set it.
    fixed: bool,
    /// It takes what the others leave.
    fill: bool,
}
/// The heights of a column's boxes in `room`: what they want; what is left goes to the ones that
/// fill; what is missing comes off the tall ones, down to [`SOFT`]. The rest scrolls. The last one
/// has no divider under it, so a height from when it had one doesn't hold.
fn heights(wants: &[Want], room: f32) -> Vec<f32> {
    let mut wants = wants.to_vec();
    if let Some(last) = wants.last_mut().filter(|w| w.fixed) {
        *last = Want { height: last.own, fixed: false, ..*last };
    }
    let wants = &wants[..];
    let free = room - SEAM * wants.len().saturating_sub(1) as f32;
    let mut out: Vec<f32> = wants.iter().map(|w| w.height.min(room).max(HEAD).ceil()).collect();
    let left = free - out.iter().sum::<f32>();
    if left > 0. {
        let fills = wants.iter().filter(|w| w.fill && !w.fixed).count().max(1) as f32;
        for (h, _) in out.iter_mut().zip(wants).filter(|(_, w)| w.fill && !w.fixed) {
            *h += (left / fills).floor();
        }
    } else {
        let soft = SOFT.min((free / 2.).floor());
        let spare = |h: f32, w: &Want| if w.fixed { 0. } else { (h - soft).max(0.) };
        let total: f32 = out.iter().zip(wants).map(|(h, w)| spare(*h, w)).sum();
        for (h, w) in out.iter_mut().zip(wants) {
            *h = (*h + left.max(-total) * spare(*h, w) / total.max(1.)).floor();
        }
    }
    out
}

/// The height each panel's contents had when they were last drawn.
fn natural_id() -> Id {
    Id::unique("lite-natural")
}
fn natural(ctx: &egui::Context, panel: &str) -> Option<f32> {
    ctx.data(|d| d.get_temp::<HashMap<String, f32>>(natural_id())).and_then(|m| m.get(panel).copied())
}
fn float_height(ctx: &egui::Context, panel: &str, room: f32) -> f32 {
    natural(ctx, panel).map_or(FLOAT.y, |h| (HEAD + 2. * PAD.y + h).ceil()).min(room - 2. * CLEAR).max(200.)
}
fn want(ctx: &egui::Context, d: &Docked) -> Want {
    let front = d.panels.front().unwrap_or_default();
    let fill = FILLS.contains(&front);
    let own = if fill { FILL_H } else { natural(ctx, front).map_or(GUESS, |h| HEAD + 2. * PAD.y + h) };
    Want { height: d.height.map_or(own, |h| h.max(MIN_H)), own, fixed: d.height.is_some(), fill }
}

fn accent_id() -> Id {
    Id::unique("lite-box-accent")
}
/// The accent chosen in Preferences, and the stronger one for white text: Lite's own chrome is grey
/// ([`crate::varos::theme::lite_appearance`]), which would not stand out over a panel.
pub(super) fn accent(ctx: &egui::Context) -> (Color32, Color32) {
    ctx.data(|d| d.get_temp(accent_id())).unwrap_or_else(|| {
        let t = Tokens::get(ctx);
        (t.accent, t.accent_strong)
    })
}
pub(super) fn set_accent(ctx: &egui::Context, chosen: crate::theme::Accent) {
    let t = Tokens::get(ctx).with_accent(chosen);
    ctx.data_mut(|d| d.insert_temp(accent_id(), (t.accent, t.accent_strong)));
}

/// One docked box: its id and where it is; in a column that scrolls, partly or wholly beyond it.
pub(super) struct Slot {
    id: u32,
    rect: Rect,
    column: usize,
}
struct Column {
    rect: Rect,
    /// The boxes' height with their dividers, and how far they are scrolled.
    total: f32,
    offset: f32,
}
/// A frame's arrangement of the window under the bars.
pub(super) struct Geometry {
    pub full: Rect,
    pub canvas: Rect,
    /// Where floating panels stay: all but the strips and what is beyond them.
    pub region: Rect,
    slots: Vec<Slot>,
    columns: [Option<Column>; 2],
    widths: [f32; 2],
}
fn offset_id(side: usize) -> Id {
    Id::unique(("lite-column-offset", side))
}
fn scroll_id() -> Id {
    Id::unique("lite-column-scroll-to")
}
/// Scroll box `id` into view, over the frames its height takes to settle.
fn scroll_to(ctx: &egui::Context, id: u32) {
    ctx.data_mut(|d| d.insert_temp(scroll_id(), (id, 4_u8)));
    ctx.request_repaint();
}

impl Geometry {
    /// Open beside the right column. Stagger titles so earlier floats remain reachable.
    pub(super) fn open(&self, ctx: &egui::Context, boxes: &mut Boxes, panel: &str) -> u32 {
        let canvas = self.canvas.intersect(self.region);
        let room = if canvas.width() >= FLOAT_MIN_W { canvas } else { self.region };
        let size = vec2(FLOAT.x.min(room.width()), float_height(ctx, panel, room.height()));
        let origin = pos2(canvas.right() - CLEAR - size.x, room.top() + CLEAR);
        let mut rect = floats::clamp_into(Rect::from_min_size(origin, size), room);
        for step in 1..=16 {
            if boxes.floats.iter().all(|f| floats::clamp_into(f.rect(), self.region).min.distance(rect.min) >= HEAD - 1.) {
                break;
            }
            let offset = vec2(-HEAD, HEAD) * step as f32;
            rect = floats::clamp_into(Rect::from_min_size(origin + offset, size), room);
        }
        let id = boxes.float(group(&[panel], 0), rect);
        ctx.move_to_top(float_layer(id));
        ctx.request_repaint();
        id
    }

    /// `docked`: whether the columns show; `strips`: whether the strips do.
    pub(super) fn new(ctx: &egui::Context, full: Rect, l: &Layout, docked: bool, strips: bool) -> Self {
        let mut widths = l.boxes.widths.map(|w| w.clamp(MIN_W, MAX_W).min(full.width() - 24.));
        let [left, right] = l.boxes.columns.each_ref().map(|c| if docked { c.as_slice() } else { &[] });
        let both = !left.is_empty() && !right.is_empty();
        // Two columns first give the canvas what they have over their narrowest.
        let spare = widths.map(|w| (w - MIN_W).max(0.));
        let short = widths[0] + widths[1] + 2. * GAP + MIN_CANVAS - full.width();
        if both && short > 0. && short <= spare[0] + spare[1] {
            for (w, spare_w) in widths.iter_mut().zip(spare) {
                *w -= short * spare_w / (spare[0] + spare[1]);
            }
        }
        // No room for two columns: the one with Properties (or the right one) takes the other's
        // boxes under its own, until the window is wide again. The saved layout stays.
        let merged = both && full.width() - widths[0] - widths[1] - 2. * GAP < MIN_CANVAS - 0.5;
        let home = if left.iter().any(|d| d.panels.tabs.iter().any(|t| t == "properties")) { 0 } else { 1 };
        let shown: [Vec<&Docked>; 2] = match (merged, home) {
            (true, 0) => [left.iter().chain(right).collect(), vec![]],
            (true, _) => [vec![], right.iter().chain(left).collect()],
            _ => [left.iter().collect(), right.iter().collect()],
        };
        let mut g = Self { full, canvas: full, region: full, slots: vec![], columns: [None, None], widths };
        let goal = ctx.data(|d| d.get_temp::<(u32, u8)>(scroll_id()));
        for ((side, boxes), column) in shown.iter().enumerate().zip(&mut g.columns) {
            if boxes.is_empty() {
                continue;
            }
            let w = if side == 0 { widths[0] } else { widths[1] };
            let x = if side == 0 { full.left() } else { full.right() - w };
            let rect = Rect::from_min_size(pos2(x, full.top()), vec2(w, full.height()));
            let wants: Vec<Want> = boxes.iter().map(|d| want(ctx, d)).collect();
            let heights = heights(&wants, rect.height());
            let total = heights.iter().sum::<f32>() + SEAM * heights.len().saturating_sub(1) as f32;
            let mut offset = ctx.data(|d| d.get_temp::<f32>(offset_id(side))).unwrap_or(0.);
            let mut tops = vec![];
            let mut top = 0.;
            for (d, h) in boxes.iter().zip(&heights) {
                if goal.is_some_and(|(id, _)| id == d.panels.id) {
                    offset = offset.max(top + h - rect.height()).min(top);
                }
                tops.push((d.panels.id, top, *h));
                top += h + SEAM;
            }
            offset = offset.min(total - rect.height()).max(0.);
            ctx.data_mut(|d| d.insert_temp(offset_id(side), offset));
            for (id, top, h) in tops {
                let rect = Rect::from_min_size(rect.min + vec2(0., top - offset), vec2(w, h));
                g.slots.push(Slot { id, rect, column: side });
            }
            if side == 0 {
                g.canvas.min.x = rect.right() + GAP;
            } else {
                g.canvas.max.x = rect.left() - GAP;
            }
            *column = Some(Column { rect, total, offset });
        }
        if let Some((id, frames)) = goal {
            ctx.data_mut(|d| match frames.checked_sub(1) {
                Some(frames) => {
                    d.insert_temp(scroll_id(), (id, frames));
                }
                None => {
                    d.remove::<(u32, u8)>(scroll_id());
                }
            });
        }
        if strips {
            let (tools, ..) = strip_rect(g.canvas, l, false);
            let (zoom, ..) = strip_rect(g.canvas, l, true);
            let r = &mut g.region;
            match l.edge {
                // Boxes may be over a free strip.
                _ if l.free.is_some() => {}
                0 => r.min.y = tools.bottom() + CLEAR,
                1 => r.max.x = tools.left() - CLEAR,
                3 => r.min.x = tools.right() + CLEAR,
                _ => r.max.y = tools.top() - CLEAR,
            }
            if l.corner < 2 {
                r.min.y = r.min.y.max(zoom.bottom() + CLEAR);
            } else {
                r.max.y = r.max.y.min(zoom.top() - CLEAR);
            }
        }
        g
    }
    fn column(&self, side: usize) -> Option<&Column> {
        self.columns.get(side).and_then(Option::as_ref)
    }
    /// The part of `slot` on screen.
    fn seen(&self, slot: &Slot) -> Rect {
        self.column(slot.column).map_or(Rect::NOTHING, |c| slot.rect.intersect(c.rect))
    }
    /// How wide the column at `side` can get: the canvas keeps its room.
    fn widest(&self, side: usize) -> f32 {
        let other = self.column(1 - side.min(1)).map_or(0., |c| c.rect.width() + GAP);
        (self.full.width() - other - GAP - MIN_CANVAS).clamp(MIN_W, MAX_W)
    }
    /// Whether the empty `side` can hold a column of its own.
    fn free(&self, side: usize) -> bool {
        self.column(side).is_none() && (self.column(1 - side.min(1)).is_none() || self.full.width() - 2. * (MIN_W + GAP) >= MIN_CANVAS)
    }
    /// The column a drop on the empty `side` makes.
    fn empty_side(&self, side: usize) -> Rect {
        let w = self.widths.get(side).copied().unwrap_or(MIN_W).min(self.widest(side));
        let x = if side == 0 { self.full.left() } else { self.full.right() - w };
        Rect::from_min_size(pos2(x, self.full.top()), vec2(w, self.full.height()))
    }
}

/// What was clicked in a box's title row.
enum Act {
    Front(String),
    Close(String),
}
fn act(l: &mut Layout, act: Option<Act>) {
    match act {
        Some(Act::Front(panel)) => {
            l.boxes.show(&panel);
        }
        Some(Act::Close(panel)) => l.boxes.take(&panel),
        None => {}
    }
}

/// Properties uses the approved compact card; all other Lite boxes keep their existing chrome.
fn card_style(ui: &Ui, properties: bool) -> (u8, Color32, Color32) {
    if properties {
        let t = Tokens::get(ui.ctx());
        (details::selection::BOX_RADIUS, t.panel, t.border)
    } else {
        (compact::PANEL, BG, EDGE)
    }
}

/// The docked boxes: each column one rounded card as high as the workspace, one line between two
/// boxes in it, and a bar beside a column that scrolls.
pub(super) fn columns(app: &mut VectorcraftApp, ui: &mut Ui, g: &Geometry, l: &mut Layout) {
    for (side, column) in g.columns.iter().enumerate() {
        let Some(column) = column else { continue };
        let properties = g
            .slots
            .iter()
            .filter(|slot| slot.column == side)
            .any(|slot| l.boxes.get(slot.id).is_some_and(|panel| panel.tabs.iter().any(|tab| tab == "properties")));
        let (radius, background, border) = card_style(ui, properties);
        ui.painter().rect(column.rect, radius, background, Stroke::new(1.0, border), StrokeKind::Inside);
        ui.interact(column.rect, Id::unique(("lite-column", side)), Sense::click_and_drag());
        let mut inner = ui.new_child(egui::UiBuilder::new().id_salt(("lite-column", side)).max_rect(column.rect));
        inner.set_clip_rect(column.rect.intersect(ui.clip_rect()));
        for slot in g.slots.iter().filter(|s| s.column == side) {
            let Some(b) = l.boxes.get(slot.id).cloned() else { continue };
            if g.seen(slot).is_positive() {
                act(l, show(app, &mut inner, slot.rect, &b));
            } else if let Some(front) = b.front() {
                app.ui.varos_lite_shown.push(front.to_string());
            }
            if slot.rect.bottom() < column.rect.top() + column.total - column.offset - 0.5 {
                inner.painter().rect_filled(divider(slot), 0, EDGE);
            }
        }
        scroll(&mut inner, side, column);
        // What scrolls past the card's round corners is covered there, then its outline drawn.
        let over = Stroke::new(5., BLACK);
        inner.painter().rect_stroke(column.rect, radius, over, StrokeKind::Outside);
        inner.painter().rect_stroke(column.rect, radius, Stroke::new(1., border), StrokeKind::Inside);
    }
}
/// The line under a box that has another under it.
fn divider(slot: &Slot) -> Rect {
    Rect::from_min_size(slot.rect.left_bottom(), vec2(slot.rect.width(), SEAM))
}
/// Move a column by the wheel, once nothing in its boxes took it, or by its bar.
fn scroll(ui: &mut Ui, side: usize, c: &Column) {
    let over = c.total - c.rect.height();
    if over < 0.5 {
        return;
    }
    let ctx = ui.ctx().clone();
    let mut offset = c.offset;
    let here = ctx.input(|i| i.pointer.latest_pos()).filter(|p| c.rect.contains(*p));
    if here.is_some_and(|p| ctx.layer_id_at(p).is_none_or(|layer| layer == ui.layer_id())) {
        offset -= ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
    }
    let rail = Rect::from_min_max(pos2(c.rect.right() - 9., c.rect.top() + 4.), pos2(c.rect.right() - 4., c.rect.bottom() - 4.));
    let len = (rail.height() * c.rect.height() / c.total).max(24.);
    let room = (rail.height() - len).max(1.);
    let thumb = Rect::from_min_size(rail.min + vec2(0., room * c.offset / over), vec2(rail.width(), len));
    let grip = ui.interact(thumb, Id::unique(("lite-column-bar", side)), Sense::drag());
    if grip.dragged() {
        offset += grip.drag_delta().y * over / room;
    }
    let shade = if grip.hovered() || grip.dragged() { 110 } else { 62 };
    ui.painter().rect_filled(thumb.shrink2(vec2(1., 0.)), compact::ICON, Color32::from_gray(shade));
    let offset = offset.clamp(0., over);
    if offset != c.offset {
        ctx.data_mut(|d| d.insert_temp(offset_id(side), offset));
        ctx.request_repaint();
    }
}

/// Draw box `b` in `r`: its title row and its front panel.
fn show(app: &mut VectorcraftApp, ui: &mut Ui, r: Rect, b: &PanelBox) -> Option<Act> {
    let front = b.front()?.to_string();
    let mut out = None;
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(("lite-box", &front)).max_rect(r).layout(egui::Layout::top_down(egui::Align::Min)));
    details::styled(&mut child, ("lite-box", &front), |ui| {
        out = header(app, ui, r.with_max_y(r.top() + HEAD), b);
        let content = Rect::from_min_max(r.min + vec2(PAD.x, HEAD + PAD.y), r.max - PAD);
        if !content.is_positive() {
            return;
        }
        let mut body = ui.new_child(egui::UiBuilder::new().max_rect(content).layout(egui::Layout::top_down(egui::Align::Min)));
        body.set_clip_rect(content.intersect(ui.clip_rect()));
        if let Some(h) = details::body(app, &mut body, &front)
            && natural(ui.ctx(), &front).is_none_or(|old| (old - h).abs() > 0.5)
        {
            ui.ctx().data_mut(|d| d.get_temp_mut_or_default::<HashMap<String, f32>>(natural_id()).insert(front.clone(), h));
            ui.ctx().request_repaint();
        }
    });
    app.ui.varos_lite_shown.push(front);
    let ctx = ui.ctx();
    // Taken away: its place dims. Just asked for while it was open: an outline.
    if ctx.data(|d| d.get_temp::<Drag>(drag_id())).is_some_and(|d| d.moved.tabs == b.tabs) {
        ui.painter().rect_filled(r, 0, Color32::from_black_alpha(90));
    }
    if let Some((_, until)) = ctx.data(|d| d.get_temp::<(u32, f64)>(reveal_id())).filter(|(id, _)| *id == b.id) {
        let left = (until - ctx.input(|i| i.time)) as f32;
        if left > 0. {
            ctx.request_repaint();
            let col = accent(ctx).0.gamma_multiply((left * 5.).min(1.));
            ui.painter().rect_stroke(r.intersect(ui.clip_rect()), compact::PANEL, Stroke::new(1.5, col), StrokeKind::Inside);
        }
    }
    out
}

/// A tab's inside: before its name, and for its × after it; a tab is never narrower than `TAB_MIN`,
/// and tabs that then don't fit are in the menu of a `MORE` wide button.
const TAB_PAD: f32 = 10.;
const TAB_X: f32 = 22.;
const TAB_GAP: f32 = 2.;
const TAB_MIN: f32 = 62.;
const MORE: f32 = 26.;
/// Which of the tabs with names `names` wide show in `room`, from the first one on, and how wide
/// each is: they shrink, the longest first, before any goes to the menu.
fn tab_widths(names: &[f32], active: usize, room: f32) -> (usize, Vec<f32>) {
    let own: Vec<f32> = names.iter().map(|w| w + TAB_PAD + TAB_X).collect();
    let fit = |own: &[f32], room: f32| {
        let mut left = room - TAB_GAP * own.len().saturating_sub(1) as f32;
        let mut sorted = own.to_vec();
        sorted.sort_by(f32::total_cmp);
        let mut cap = f32::INFINITY;
        for (i, w) in sorted.iter().enumerate() {
            let share = left / (own.len() - i).max(1) as f32;
            if *w > share {
                cap = share;
                break;
            }
            left -= w;
        }
        cap.floor()
    };
    let cap = fit(&own, room);
    if cap >= TAB_MIN {
        return (0, own.iter().map(|w| w.min(cap)).collect());
    }
    let room = room - MORE - TAB_GAP;
    let count = (((room + TAB_GAP) / (TAB_MIN + TAB_GAP)).floor() as usize).clamp(1, own.len().max(1));
    let first = (active + 1).saturating_sub(count);
    let shown: Vec<f32> = own.iter().copied().skip(first).take(count).collect();
    let cap = fit(&shown, room);
    (first, shown.iter().map(|w| w.min(cap)).collect())
}

fn strip_id(id: u32) -> Id {
    Id::unique(("lite-box-tabs", id))
}
/// The one title row of every box, docked or floating: the panel's name, or a tab for each panel;
/// then the options of the panel in front, when it has any, and a ×. The name and the row's empty
/// part take the box, a tab takes its panel.
fn header(app: &mut VectorcraftApp, ui: &mut Ui, r: Rect, b: &PanelBox) -> Option<Act> {
    let front = b.front()?.to_string();
    let title = details::panel_title(app, &front);
    let close = Rect::from_center_size(pos2(r.right() - 21., r.center().y), vec2(26., 26.));
    let options = close.translate(vec2(-28., 0.));
    let has_options = details::has_options(&front);
    let room = Rect::from_min_max(r.min + vec2(8., 0.), pos2(if has_options { options.left() } else { close.left() } - 6., r.bottom()));
    let mut out = None;
    let grip = ui.interact(room, Id::unique(("lite-box-title", b.id)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Grab);
    if grip.drag_started() {
        let title = if b.tabs.len() > 1 { format!("{title} +{}", b.tabs.len() - 1) } else { title.clone() };
        begin(ui.ctx(), b.clone(), title, false);
    }
    let font = crate::theme::semibold(compact::HEADING);
    let name = |ui: &Ui, text: &str, col: Color32, w: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font.clone(), col);
        job.wrap = egui::text::TextWrapping::truncate_at_width(w.max(0.));
        ui.painter().layout_job(job)
    };
    let mut tabs: Vec<(String, Rect)> = vec![];
    let mut text_y = 0.;
    if b.tabs.len() < 2 {
        let galley = name(ui, &title, Color32::from_gray(232), room.width() - 8.);
        let at = pos2(room.left() + 8., r.center().y - galley.size().y * 0.5);
        text_y = at.y;
        ui.painter().galley(at, galley, FG);
        tabs.push((front.clone(), room));
    } else {
        // Some of the row is always left to take the whole box by.
        let strip = room.with_max_x(room.right() - 14.);
        let names: Vec<String> = b.tabs.iter().map(|p| details::panel_title(app, p)).collect();
        let widths: Vec<f32> = names.iter().map(|n| name(ui, n, FG, f32::INFINITY).size().x.ceil()).collect();
        let active = b.active.min(b.tabs.len() - 1);
        let (first, shown) = tab_widths(&widths, active, strip.width());
        let mut x = strip.left();
        for ((i, (panel, label)), w) in b.tabs.iter().zip(&names).enumerate().skip(first).zip(&shown) {
            let tab = Rect::from_min_size(pos2(x, r.center().y - 13.), vec2(*w, 26.));
            x = tab.right() + TAB_GAP;
            let res = ui.interact(tab, Id::unique(("lite-box-tab", panel)), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Grab);
            res.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, i == active, label));
            if res.drag_started() {
                begin(ui.ctx(), group(&[panel], 0), label.clone(), false);
            } else if res.clicked() {
                out = Some(Act::Front(panel.clone()));
            }
            let cross = Rect::from_center_size(pos2(tab.right() - 12., tab.center().y), vec2(16., 16.));
            let x_res = ui.interact(cross, Id::unique(("lite-box-tab-close", panel)), Sense::click());
            x_res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {label}", tl!("Close tab"))));
            if x_res.clicked() {
                out = Some(Act::Close(panel.clone()));
            }
            let hovered = res.hovered() || x_res.hovered();
            if i == active || hovered {
                ui.painter().rect_filled(tab, compact::CONTROL, Color32::from_gray(if i == active { 48 } else { 33 }));
                if x_res.hovered() {
                    ui.painter().rect_filled(cross, compact::CHIP, Color32::from_gray(72));
                }
                icon(ui, cross, "x", if x_res.hovered() { FG } else { DIM }, 11.);
            }
            let galley = name(ui, label, if i == active { FG } else { DIM }, tab.width() - TAB_PAD - TAB_X);
            text_y = tab.center().y - galley.size().y * 0.5;
            ui.painter().galley(pos2(tab.left() + TAB_PAD, text_y), galley, FG);
            tabs.push((panel.clone(), tab));
        }
        if shown.len() < b.tabs.len() {
            let more = Rect::from_min_size(pos2(strip.right() - MORE, r.center().y - 13.), vec2(MORE, 26.));
            let res = button(ui, more, "chevron-down", "lite-box-more", tl!("More tabs").to_string());
            egui::Popup::menu(&res).align(egui::RectAlign::BOTTOM_END).show(|ui| {
                ui.set_min_width(150.);
                for (i, (panel, label)) in b.tabs.iter().zip(&names).enumerate() {
                    if (i < first || i >= first + shown.len()) && ui.button(label).clicked() {
                        out = Some(Act::Front(panel.clone()));
                        ui.close();
                    }
                }
            });
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(strip_id(b.id), tabs));
    if has_options {
        let res = button(ui, options, "ellipsis", "lite-panel-options", format!("{}: {title}", tl!("Panel options")));
        egui::Popup::menu(&res).align(egui::RectAlign::BOTTOM_END).show(|ui| {
            widgets::menu_scroll(ui, |ui| {
                ui.set_min_width(200.);
                crate::panels::panel_menu_items(app, ui, &front);
            });
        });
    }
    if button(ui, close, "x", "lite-box-close", format!("{} {title}", tl!("Close"))).clicked() {
        out = Some(Act::Close(front.clone()));
    }
    ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - SEAM), r.max), 0, EDGE);
    if cfg!(test) {
        let parts = [r, close, if has_options { options } else { Rect::NOTHING }, Rect::from_min_size(pos2(room.left(), text_y), Vec2::ZERO)];
        ui.ctx().data_mut(|d| d.insert_temp(Id::unique(("lite-test-head", &front)), parts));
    }
    out
}
/// A title row's button. It has no tooltip: that would cover the panel.
fn button(ui: &mut Ui, at: Rect, name: &str, id: &str, label: String) -> egui::Response {
    let res = ui.interact(at, ui.scope_id().with(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if res.hovered() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&res)) {
        ui.painter().rect_filled(at, compact::CONTROL, Color32::from_gray(44));
    }
    icon(ui, at, name, Color32::from_gray(200), 15.);
    res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    res
}

fn reveal_id() -> Id {
    Id::unique("lite-box-reveal")
}
/// Show an existing panel in its own box without disturbing its placement.
pub(super) fn reveal(ctx: &egui::Context, l: &mut Layout, panel: &str) -> Option<u32> {
    let id = l.boxes.show(panel)?;
    let until = ctx.input(|i| i.time) + 0.8;
    ctx.data_mut(|d| d.insert_temp(reveal_id(), (id, until)));
    if l.boxes.is_docked(id) {
        scroll_to(ctx, id);
    } else {
        ctx.move_to_top(float_layer(id));
    }
    Some(id)
}
fn float_layer(id: u32) -> egui::LayerId {
    egui::LayerId::new(egui::Order::Middle, Id::unique(("lite-box-float", id)))
}

/// The dividers under docked boxes, which set the height of the one above (twice clicked: its
/// contents' again), and the gap between a column and the canvas, which sets the column's width.
/// The one under the pointer takes the accent. Drawn after the canvas, which they reach into.
pub(super) fn handles(ui: &mut Ui, g: &Geometry, l: &mut Layout) {
    let line_col = accent(ui.ctx()).0;
    for slot in &g.slots {
        let Some(column) = g.column(slot.column) else { continue };
        let line = divider(slot);
        // Nothing to move a last box's end to.
        let last = g.slots.iter().rfind(|s| s.column == slot.column).is_some_and(|s| s.id == slot.id);
        if last || line.top() >= column.rect.bottom() - 1. || line.top() < column.rect.top() {
            continue;
        }
        let id = Id::unique(("lite-box-seam", slot.id));
        let grip = ui.interact(line.expand2(vec2(0., 3.)), id, Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let docked = l.boxes.columns.iter_mut().flatten().find(|d| d.panels.id == slot.id);
        if let Some(docked) = docked {
            if grip.double_clicked() {
                docked.height = None;
            } else if grip.dragged()
                && let Some(p) = grip.interact_pointer_pos()
            {
                docked.height = Some((p.y - slot.rect.top()).round().clamp(MIN_H, column.rect.height().max(MIN_H)));
            }
        }
        if grip.hovered() || grip.dragged() {
            ui.painter().rect_filled(line, 0, line_col);
        }
    }
    for (side, column) in g.columns.iter().enumerate() {
        let Some(column) = column else { continue };
        let x = if side == 0 { column.rect.right() + GAP * 0.5 } else { column.rect.left() - GAP * 0.5 };
        let line = Rect::from_center_size(pos2(x, column.rect.center().y), vec2(SEAM, column.rect.height() - 2. * f32::from(compact::PANEL)));
        let grip = ui
            .interact(line.expand2(vec2(3., 0.)), Id::unique(("lite-box-edge", side)), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if grip.dragged()
            && let Some(p) = grip.interact_pointer_pos()
            && let Some(width) = l.boxes.widths.get_mut(side)
        {
            *width = (if side == 0 { p.x - g.full.left() } else { g.full.right() - p.x } - GAP * 0.5).round().clamp(MIN_W, g.widest(side));
        }
        if grip.hovered() || grip.dragged() {
            ui.painter().rect_filled(line, 0, line_col);
        }
    }
}

/// The floating boxes, cards over the canvas and the columns, resized by their right edge and corner.
pub(super) fn floats(app: &mut VectorcraftApp, ctx: &egui::Context, g: &Geometry, l: &mut Layout, opened: Option<u32>) {
    for float in l.boxes.floats.clone() {
        let id = float.panels.id;
        // Only shown inside the region: a small window doesn't change where it is in a large one.
        let r = floats::clamp_into(float.rect(), g.region);
        let layer = float_layer(id);
        let mut out = None;
        let mut resized = None;
        egui::Area::new(layer.id).order(layer.order).movable(false).constrain(false).fixed_pos(r.min).default_size(r.size()).show(ctx, |ui| {
            ui.set_min_size(r.size());
            let properties = float.panels.front() == Some("properties");
            let (radius, background, border) = card_style(ui, properties);
            if !properties {
                ui.painter().with_clip_rect(ctx.content_rect()).add(compact::popup_shadow().as_shape(r, radius));
            }
            ui.painter().rect(r, radius, background, Stroke::new(1.0, border), StrokeKind::Inside);
            // Nothing under the box takes its clicks.
            ui.interact(r, Id::unique(("lite-box-back", id)), Sense::click_and_drag());
            out = show(app, ui, r, &float.panels);
            let corner = Rect::from_min_max(r.max - vec2(14., 14.), r.max);
            let edge = Rect::from_min_max(pos2(r.right() - 5., r.top() + HEAD), pos2(r.right(), corner.top()));
            for (at, name, cursor) in [(edge, "edge", egui::CursorIcon::ResizeHorizontal), (corner, "corner", egui::CursorIcon::ResizeNwSe)] {
                let grip = ui.interact(at, Id::unique(("lite-box-size", id, name)), Sense::drag()).on_hover_cursor(cursor);
                if grip.dragged()
                    && let Some(p) = grip.interact_pointer_pos()
                {
                    resized = Some(floats::resized(r, p, name == "corner", g.region, FLOAT_MIN_W));
                }
            }
            for step in [4., 8.] {
                let c = r.max - vec2(3., 3.);
                ui.painter().line_segment([c - vec2(step, 0.), c - vec2(0., step)], Stroke::new(1., Color32::from_gray(80)));
            }
        });
        act(l, out);
        // Fit once after measuring the new panel. A drag, resize or saved layout owns its size thereafter.
        if opened == Some(id)
            && resized.is_none()
            && let Some(front) = float.panels.front()
        {
            let size = vec2(r.width(), float_height(ctx, front, g.region.height()));
            resized = Some(floats::clamp_into(Rect::from_min_size(r.min, size), g.region));
        }
        if let Some(r) = resized
            && let Some(f) = l.boxes.floats.iter_mut().find(|f| f.panels.id == id)
        {
            f.set_rect(r);
        }
    }
}

/// What is being dragged: a panel, or a whole box of them.
#[derive(Clone)]
struct Drag {
    moved: PanelBox,
    title: String,
    /// Where the pointer went down.
    origin: Pos2,
    /// Taken out of the Panels list.
    listed: bool,
}
fn drag_id() -> Id {
    Id::unique("lite-box-drag")
}
/// A drag of `moved` began: the pointer is down on its row, its title or its tab.
pub(super) fn begin(ctx: &egui::Context, moved: PanelBox, title: String, listed: bool) {
    let Some(origin) = ctx.input(|i| i.pointer.press_origin().or(i.pointer.latest_pos())) else { return };
    ctx.data_mut(|d| d.insert_temp(drag_id(), Drag { moved, title, origin, listed }));
    ctx.request_repaint();
}
pub(super) fn dragging(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Drag>(drag_id())).is_some()
}
pub(super) fn stop(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Drag>(drag_id()));
}

/// Where a drop lands.
#[derive(Clone, Copy, PartialEq)]
enum Target {
    /// An empty side.
    Side(usize),
    /// Over (`false`) or under a docked box.
    Beside(u32, bool),
    /// Among a box's tabs, from an index on.
    Join(u32, usize),
    /// Among the tabs of the box it is in, at an index of the others.
    Reorder(u32, usize),
    Float,
}
impl Target {
    fn label(self) -> &'static str {
        match self {
            Self::Side(0) => tl!("Dock left"),
            Self::Side(_) => tl!("Dock right"),
            Self::Beside(_, false) => tl!("Place above"),
            Self::Beside(_, true) => tl!("Place below"),
            Self::Join(..) => tl!("Add as tab"),
            Self::Reorder(..) => "",
            Self::Float => tl!("Float here"),
        }
    }
}

/// What a drop at `p` does, with the zone it takes; `None`: nothing (off the workspace, or on the
/// box's own place).
fn target(ctx: &egui::Context, g: &Geometry, l: &Layout, d: &Drag, p: Pos2) -> Option<(Target, Rect)> {
    if !g.full.contains(p) {
        return None;
    }
    let from = l.boxes.all().find(|b| d.moved.tabs.iter().all(|t| b.tabs.contains(t)));
    // Its own box, when all of that is moving.
    let own = from.filter(|b| b.tabs.len() == d.moved.tabs.len()).map(|b| b.id);
    let from = from.map(|b| b.id);
    let float = l.boxes.floats.iter().find(|f| Some(f.panels.id) == own).map(|f| floats::clamp_into(f.rect(), g.region));
    // The tabs of a box left of the pointer, the moving ones aside.
    let index = |id: u32| {
        let tabs = ctx.data(|c| c.get_temp::<Vec<(String, Rect)>>(strip_id(id))).unwrap_or_default();
        let all = l.boxes.get(id).map_or(&[][..], |b| b.tabs.as_slice());
        // The first of the ones that show and are right of the pointer; those before it stay before.
        let next = tabs.iter().find(|(_, r)| r.center().x > p.x).and_then(|(t, _)| all.iter().position(|a| a == t));
        let last = tabs.last().and_then(|(t, _)| all.iter().position(|a| a == t)).map_or(all.len(), |i| i + 1);
        all.iter().take(next.unwrap_or(last)).filter(|t| !d.moved.tabs.contains(t)).count()
    };
    let head = |r: Rect| r.with_max_y(r.top() + HEAD).contains(p);
    // A tab about its own strip.
    let reorder = |id: u32, r: Rect| {
        let at = index(id);
        let was = l.boxes.get(id)?.tabs.iter().position(|t| d.moved.tabs.contains(t))?;
        (at != was).then_some((Target::Reorder(id, at), r.with_max_y(r.top() + HEAD)))
    };

    let mut over: Vec<(usize, u32, Rect)> = l
        .boxes
        .floats
        .iter()
        .filter(|f| Some(f.panels.id) != own)
        .map(|f| (f.panels.id, floats::clamp_into(f.rect(), g.region)))
        .filter(|(_, r)| r.contains(p))
        .map(|(id, r)| (ctx.memory(|m| m.layer_ids().position(|layer| layer == float_layer(id)).unwrap_or(0)), id, r))
        .collect();
    over.sort_by_key(|(z, ..)| *z);
    let over = over.last().map(|(_, id, r)| (*id, *r));
    if let Some((id, r)) = over
        && Some(id) == from
        && head(r)
    {
        return reorder(id, r);
    }
    if let Some(slot) = g.slots.iter().find(|s| over.is_none() && Some(s.id) == from && own.is_none() && g.seen(s).contains(p))
        && head(slot.rect)
    {
        return reorder(slot.id, slot.rect);
    }
    if float.is_none() && p.distance(d.origin) < SLOP {
        return None;
    }

    // A floating box moves by where it was taken; anything else hangs from its title.
    let floating = match float {
        Some(r) => floats::clamp_into(r.translate(p - d.origin), g.region),
        // A new one starts over the canvas, narrower in a narrow one, where it covers no other panel.
        None => {
            let region = g.canvas.shrink(CLEAR * 0.5).intersect(g.region);
            let own = d.moved.front().map_or(FLOAT.y, |f| float_height(ctx, f, region.height()));
            let size = vec2(FLOAT.x.min(region.width()).max(FLOAT_MIN_W.min(g.region.width())), own);
            let region = if region.width() >= size.x && region.height() >= 200. { region } else { g.region };
            floats::clamp_into(Rect::from_min_size(p - vec2(90., 20.), size), region)
        }
    };
    if let Some((id, r)) = over {
        let middle = r.with_min_y(r.top() + HEAD).shrink2(vec2(0., (r.height() - HEAD) * 0.25)).contains(p);
        return Some(if Some(id) != from && (head(r) || middle) {
            (Target::Join(id, if middle { usize::MAX } else { index(id) }), r)
        } else {
            (Target::Float, floating)
        });
    }
    for (side, column) in g.columns.iter().enumerate() {
        let Some(column) = column.as_ref().filter(|c| c.rect.contains(p)) else { continue };
        let mut slots = g.slots.iter().filter(|s| s.column == side);
        let Some(slot) = slots.clone().find(|s| p.y < s.rect.bottom() + SEAM) else {
            // Under the last box.
            let last = slots.next_back()?;
            return (Some(last.id) != own).then_some((Target::Beside(last.id, true), column.rect.with_min_y(last.rect.bottom() + SEAM)));
        };
        if Some(slot.id) == own {
            return None;
        }
        let seen = g.seen(slot);
        let third = (slot.rect.height() - HEAD) / 3.;
        let y = p.y - slot.rect.top() - HEAD;
        let half = seen.center().y;
        return if y >= 0. && y < third {
            Some((Target::Beside(slot.id, false), seen.with_max_y(half)))
        } else if y >= third * 2. {
            Some((Target::Beside(slot.id, true), seen.with_min_y(half)))
        } else {
            // On its title row: where the pointer is among the tabs; on its middle: after them.
            (Some(slot.id) != from).then(|| (Target::Join(slot.id, if y < 0. { index(slot.id) } else { usize::MAX }), seen))
        };
    }
    let side = usize::from(dock_side(p, g.full));
    if side < 2 && g.free(side) {
        return Some((Target::Side(side), g.empty_side(side)));
    }
    Some((Target::Float, floating))
}

/// The drag under way: the place under the pointer and the panel's chip; released, it lands.
/// Called once everything else of the frame is drawn.
pub(super) fn drag(app: &mut VectorcraftApp, ctx: &egui::Context, g: &Geometry, l: &mut Layout) {
    settle(ctx, g, l);
    let Some(d) = ctx.data(|d| d.get_temp::<Drag>(drag_id())) else { return glow(ctx, None) };
    let (alive, released, pos) = ctx.input(|i| {
        let gone = i.events.iter().any(|e| matches!(e, egui::Event::PointerGone));
        let released = i.pointer.primary_released();
        (i.focused && !gone && (i.pointer.primary_down() || released), released, i.pointer.latest_pos())
    });
    let Some(p) = pos.filter(|_| alive) else {
        glow(ctx, None);
        return stop(ctx);
    };
    let target = target(ctx, g, l, &d, p);
    if released {
        stop(ctx);
        ctx.request_repaint();
        let Some((target, rect)) = target else {
            glow(ctx, None);
            // A click on the list's row with a slip of the hand opens the panel, as a click does.
            if d.listed
                && p.distance(d.origin) < SLOP
                && let Some(panel) = d.moved.front()
                && let Err(e) = app.run("window.panel", json!({"panel": panel}))
            {
                app.status(e);
            }
            return;
        };
        if cfg!(test) {
            ctx.data_mut(|d| d.insert_temp(Id::unique("lite-test-drop"), rect));
        }
        let front = d.moved.front().unwrap_or_default().to_string();
        match target {
            Target::Side(side) => {
                l.boxes.dock(side, d.moved, None);
            }
            Target::Beside(id, under) => {
                l.boxes.dock(1, d.moved, Some((id, under)));
            }
            Target::Join(id, index) | Target::Reorder(id, index) => l.boxes.join(id, d.moved, index),
            Target::Float => {
                let id = l.boxes.float(d.moved, rect);
                ctx.move_to_top(float_layer(id));
            }
        }
        if let Some(id) = l.boxes.find(&front) {
            scroll_to(ctx, id);
            let since = ctx.input(|i| i.time);
            if !matches!(target, Target::Reorder(..)) {
                ctx.data_mut(|d| d.insert_temp(landing_id(), Landing { id, from: rect, since }));
            }
        }
        ctx.data_mut(|d| d.remove::<Glow>(glow_id()));
        app.ui.varos_lite_link.placed = l.boxes.placed();
        return;
    }
    match target {
        // Between two tabs: a mark there, over nothing else.
        Some((Target::Reorder(id, index), row)) => {
            glow(ctx, None);
            let tabs = ctx.data(|c| c.get_temp::<Vec<(String, Rect)>>(strip_id(id))).unwrap_or_default();
            let others: Vec<Rect> = tabs.iter().filter(|(t, _)| !d.moved.tabs.contains(t)).map(|(_, r)| *r).collect();
            let skipped = l.boxes.get(id).map_or(0, |b| b.tabs.iter().take_while(|t| tabs.first().is_some_and(|(f, _)| f != *t)).count());
            let at = others.get(index.saturating_sub(skipped)).map_or(others.last().map_or(row.left(), |r| r.right() + 1.), |r| r.left() - 1.);
            let mark = Rect::from_center_size(pos2(at, row.center().y), vec2(2., 24.));
            over(ctx).rect_filled(mark, 0, accent(ctx).0);
        }
        Some((target, rect)) => glow(ctx, Some((rect, target.label()))),
        None => glow(ctx, None),
    }
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    let painter = over(ctx);
    let name = painter.layout_no_wrap(d.title, egui::FontId::proportional(compact::BODY), FG);
    let r = Rect::from_min_size(p + vec2(14., 12.), name.size() + vec2(20., 12.));
    let r = floats::clamp_into(r, ctx.content_rect());
    painter.add(compact::popup_shadow().as_shape(r, compact::HINT));
    painter.rect(r, compact::HINT, Color32::from_gray(38), Stroke::new(1., Color32::from_gray(66)), StrokeKind::Inside);
    painter.galley(r.min + vec2(10., 6.), name, FG);
}
/// One layer for all that a drag shows, so it is drawn in order: the place, then the chip.
fn over(ctx: &egui::Context) -> egui::Painter {
    ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("lite-box-drag-over")))
}

/// How long the highlight takes to come, go and change places, and a box to settle.
const EASE: f64 = 0.15;
/// How far a motion that began at `since` is, eased out. Without interface animation: at its end.
fn eased(ctx: &egui::Context, since: f64) -> f32 {
    if ctx.global_style().animation_time == 0. {
        return 1.;
    }
    let t = ((ctx.input(|i| i.time) - since) / EASE).clamp(0., 1.) as f32;
    1. - (1. - t).powi(3)
}
fn between(a: Rect, b: Rect, t: f32) -> Rect {
    if t >= 1. { b } else { Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t)) }
}
/// The highlighted place: where it is going to and came from, and how visible it was then.
#[derive(Clone)]
struct Glow {
    from: Rect,
    to: Rect,
    alpha: f32,
    since: f64,
    label: &'static str,
    on: bool,
}
impl Glow {
    fn now(&self, ctx: &egui::Context) -> (Rect, f32) {
        let t = eased(ctx, self.since);
        (between(self.from, self.to, t), lerp(self.alpha..=if self.on { 1. } else { 0. }, t))
    }
}
fn glow_id() -> Id {
    Id::unique("lite-box-glow")
}
/// Highlight `place`, the zone a drop takes, or let the highlight go. Only painted: what a drop
/// does never waits for it.
pub(super) fn glow(ctx: &egui::Context, place: Option<(Rect, &'static str)>) {
    let old = ctx.data(|d| d.get_temp::<Glow>(glow_id()));
    let since = ctx.input(|i| i.time);
    let glow = match (old, place) {
        (None, None) => return,
        (None, Some((to, label))) => Glow { from: to.shrink2(to.size() * 0.03), to, alpha: 0., since, label, on: true },
        (Some(old), None) if !old.on => old,
        (Some(old), None) => {
            let (at, alpha) = old.now(ctx);
            Glow { from: at, to: at, alpha, since, on: false, ..old }
        }
        // A floating place goes along with the pointer: only a change of place is a motion.
        (Some(old), Some((to, label)))
            if old.on && old.label == label && (old.to.size() - to.size()).length() < 0.5 && label == Target::Float.label() =>
        {
            Glow { from: old.from.translate(to.min - old.to.min), to, ..old }
        }
        (Some(old), Some((to, label))) if old.on && old.to == to => Glow { label, ..old },
        (Some(old), Some((to, label))) => {
            let (from, alpha) = old.now(ctx);
            Glow { from, to, alpha, since, label, on: true }
        }
    };
    let (rect, alpha) = glow.now(ctx);
    if cfg!(test) {
        ctx.data_mut(|d| d.insert_temp(Id::unique("lite-test-glow"), (glow.to, rect, alpha)));
    }
    if alpha <= 0. && !glow.on {
        ctx.data_mut(|d| d.remove::<Glow>(glow_id()));
        return;
    }
    if eased(ctx, glow.since) < 1. {
        ctx.request_repaint();
    }
    tint(ctx, rect, alpha);
    let painter = over(ctx);
    let strong = accent(ctx).1;
    let name = painter.layout_no_wrap(glow.label.to_string(), crate::theme::semibold(compact::BODY), Color32::WHITE.gamma_multiply(alpha));
    let pill = Rect::from_center_size(rect.center(), name.size() + vec2(24., 12.));
    painter.rect_filled(pill, pill.height() * 0.5, strong.gamma_multiply(alpha));
    painter.galley(pill.center() - name.size() * 0.5, name, Color32::WHITE);
    ctx.data_mut(|d| d.insert_temp(glow_id(), glow));
}
/// The accent over a dimmed place.
fn tint(ctx: &egui::Context, r: Rect, alpha: f32) {
    let tint = accent(ctx).0;
    let painter = over(ctx);
    painter.rect_filled(r, compact::PANEL, Color32::from_black_alpha(70).gamma_multiply(alpha));
    painter.rect(r, compact::PANEL, tint.gamma_multiply(0.3 * alpha), Stroke::new(1.75, tint.gamma_multiply(alpha)), StrokeKind::Inside);
}

/// A box that just landed: the highlight closes in on it and goes.
#[derive(Clone)]
struct Landing {
    id: u32,
    from: Rect,
    since: f64,
}
fn landing_id() -> Id {
    Id::unique("lite-box-landing")
}
fn settle(ctx: &egui::Context, g: &Geometry, l: &Layout) {
    let Some(Landing { id, from, since }) = ctx.data(|d| d.get_temp::<Landing>(landing_id())) else { return };
    let t = eased(ctx, since);
    let float = l.boxes.floats.iter().find(|f| f.panels.id == id).map(|f| floats::clamp_into(f.rect(), g.region));
    let to = float.or_else(|| g.slots.iter().find(|s| s.id == id).map(|s| g.seen(s)));
    match to.filter(|r| t < 1. && r.is_positive()) {
        Some(to) => {
            tint(ctx, between(from, to, t), 1. - t);
            ctx.request_repaint();
        }
        None => ctx.data_mut(|d| {
            d.remove::<Landing>(landing_id());
        }),
    }
}

#[cfg(test)]
impl Geometry {
    /// What is where, for the frame tests: `full`, `canvas`, each docked box by its tabs joined by
    /// `+`, and each floating one with `float:` before that.
    pub(super) fn record(&self, ctx: &egui::Context, l: &Layout) {
        let name = |id: u32| l.boxes.get(id).map(|b| b.tabs.join("+")).unwrap_or_default();
        let docked = self.slots.iter().map(|s| (name(s.id), s.rect));
        let floats = l.boxes.floats.iter().map(|f| (format!("float:{}", name(f.panels.id)), floats::clamp_into(f.rect(), self.region)));
        let bars = [("full", self.full), ("canvas", self.canvas)].map(|(n, r)| (n.to_string(), r));
        let all: Vec<(String, Rect)> = bars.into_iter().chain(docked).chain(floats).collect();
        let cards: Vec<Rect> = self.columns.iter().flatten().map(|c| c.rect).collect();
        ctx.data_mut(|d| {
            d.insert_temp(Id::unique("lite-test-places"), all);
            d.insert_temp(Id::unique("lite-test-cards"), cards);
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn known(panel: &str) -> bool {
        crate::state::all_panels().any(|p| p.0 == panel)
    }
    fn names(b: &Boxes) -> [Vec<String>; 2] {
        b.columns.each_ref().map(|c| c.iter().map(|d| d.panels.tabs.join("+")).collect())
    }
    #[test]
    fn lite_boxes_have_one_owner_and_an_order() {
        let mut b = Boxes::empty([300.; 2]);
        let align = b.dock(0, group(&["align"], 0), None);
        b.dock(0, group(&["color"], 0), Some((align, false)));
        b.dock(1, group(&["properties"], 0), None);
        let stroke = b.dock(1, group(&["stroke"], 0), None);
        let info = b.float(group(&["info"], 0), Rect::from_min_size(pos2(400., 300.), FLOAT));
        assert_eq!(names(&b), [vec!["color", "align"], vec!["properties", "stroke"]]);
        assert_eq!(b.dock(1, group(&["info"], 0), Some((stroke, false))), info, "a whole box keeps its id");
        assert!(b.floats.is_empty());
        assert_eq!(b.placed(), ["color", "align", "properties", "info", "stroke"]);
        b.join(stroke, group(&["color"], 0), 0);
        b.join(stroke, group(&["align"], 0), 9);
        assert_eq!(names(&b), [vec![], vec!["properties", "info", "color+stroke+align"]]);
        assert_eq!(b.get(stroke).unwrap().front(), Some("align"));
        b.join(stroke, group(&["align"], 0), 0);
        assert_eq!(names(&b)[1][2], "align+color+stroke", "reordered");
        b.join(stroke, group(&["align", "color", "stroke"], 0), 0);
        assert_eq!(names(&b)[1][2], "align+color+stroke", "not into itself");
        b.show("stroke");
        b.take("align");
        assert_eq!(b.get(stroke).unwrap().front(), Some("stroke"));
        b.take("stroke");
        assert_eq!(b.get(stroke).unwrap().front(), Some("color"));
        b.rename("info", "library:x");
        assert_eq!(b.placed(), ["properties", "library:x", "color"]);
        let mut ids: Vec<u32> = b.all().map(|b| b.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), 3);
    }
    #[test]
    fn lite_boxes_load_only_what_is_sound() {
        let mut b = Boxes::empty([300., f32::NAN]);
        b.dock(0, group(&["align", "gone", "color"], 2), None);
        b.dock(0, group(&["gone too"], 0), None);
        b.float(group(&["info"], 0), Rect::from_min_size(pos2(400., 300.), FLOAT));
        b.floats.push(b.floats[0].clone());
        b.floats.push(Float { panels: group(&["align"], 7), rect: [0.; 4], owner_area: 0 });
        b.columns[0][0].height = Some(f32::INFINITY);
        b.keep(&known);
        assert_eq!(names(&b)[0], ["align+color"]);
        assert_eq!(b.placed(), ["align", "color", "info"]);
        assert_eq!((b.columns[0][0].panels.front(), b.columns[0][0].height, b.widths), (Some("color"), None, [300.; 2]));
        let read: Boxes = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        assert!(read == b);
        b.keep(&|_| false);
        assert!(b.placed().is_empty() && b.columns.iter().all(Vec::is_empty) && b.floats.is_empty());
    }
    #[test]
    fn lite_box_heights_fill_give_way_and_overflow() {
        let auto = |height| Want { height, own: height, fixed: false, fill: false };
        let fill = Want { fill: true, ..auto(FILL_H) };
        let fixed = |height| Want { fixed: true, ..auto(height) };
        assert_eq!(heights(&[auto(200.), auto(150.)], 800.), [200., 150.], "no stretching");
        assert_eq!(heights(&[auto(200.), fill], 801.), [200., 600.]);
        assert_eq!(heights(&[auto(2000.)], 800.), [800.]);
        assert_eq!(heights(&[auto(500.), fixed(200.), auto(200.)], 802.), [400., 200., 200.], "the tall one gives way");
        assert_eq!(heights(&[auto(500.), fixed(400.), auto(200.)], 802.), [300., 400., 200.], "then it scrolls");
        // The last one's contents aren't cut at the height of a divider that is gone.
        let short = |height, own| Want { own, ..fixed(height) };
        assert_eq!(heights(&[short(439., 600.)], 800.), [600.], "alone");
        assert_eq!(heights(&[auto(100.), short(439., 600.)], 801.), [100., 600.], "last");
        assert_eq!(heights(&[short(439., 600.), auto(200.)], 901.), [439., 200.], "a divider's height holds");
        assert_eq!(heights(&[short(439., 600.), fill], 801.), [439., 361.]);
    }
    #[test]
    fn lite_tabs_shrink_then_overflow() {
        let sum = |w: &[f32]| w.iter().sum::<f32>() + TAB_GAP * (w.len() - 1) as f32;
        assert_eq!(tab_widths(&[40., 50.], 0, 200.), (0, vec![72., 82.]));
        let (first, w) = tab_widths(&[40., 90., 80.], 0, 240.);
        assert!(first == 0 && w.len() == 3 && w[0] == 72. && sum(&w) <= 240., "{w:?}");
        for active in 0..6 {
            let (first, w) = tab_widths(&[70.; 6], active, 220.);
            assert!((first..first + w.len()).contains(&active) && w.len() < 6);
            assert!(w.iter().all(|w| *w >= TAB_MIN) && sum(&w) <= 220. - MORE, "{w:?}");
        }
    }
}
