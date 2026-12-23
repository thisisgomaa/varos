//! Varos Lite, a single-canvas workspace over the native document and tool pipeline.
mod boxes;
pub(crate) mod control_bar;
pub(crate) mod details;
pub(crate) mod field;
mod home;
pub(crate) mod menu;
mod old;
mod properties_paint;
mod scripts;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_appearance_footer;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_canvas_look;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_commands;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_control_bar;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_fields;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_frame;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_free_canvas;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_home;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_screens;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_shortcuts;
#[cfg(all(test, feature = "lite-tests"))]
mod tests_toolbar;
mod toolbar;
mod tools;
mod top;
use crate::varos::theme_components::compact;
use crate::{VectorcraftApp, dialogs, icons, menus, widgets};
use egui::{Align2, Color32, Id, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};
use serde_json::json;
/// Lite is off in tests unless the `lite-tests` feature turns it on (Lite-only frame tests).
pub(crate) const ENABLED: bool = super::names::LITE_ENABLED || cfg!(feature = "lite-tests");
const FG: Color32 = Color32::from_gray(230);
const DIM: Color32 = Color32::from_gray(172);
const BG: Color32 = Color32::from_gray(22);
const BLACK: Color32 = Color32::from_gray(9);
const EDGE: Color32 = Color32::from_gray(46);

/// What commands and Preferences, which have no egui context, ask of Lite's layout and see of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    /// The tool strip's edge ([`Layout::edge`]) unless it is free, and the one Preferences asks for.
    pub(crate) edge: Option<u8>,
    pub(crate) free: bool,
    pub(crate) set_edge: Option<u8>,
    /// The panels with a box, and the ones to close or, a library, to show another in.
    placed: Vec<String>,
    close: Vec<String>,
    swap: Vec<(String, String)>,
    /// Whether the tool strip is in edit mode, and whether it is asked to be.
    editing: bool,
    edit: Option<bool>,
}

/// Preferences › User Interface › Toolbar position: its field, label and choices.
pub(crate) const PREF_KEY: &str = "__liteToolbar";
pub(crate) const PREF_LABEL: &str = "Toolbar position";
/// The choices; the last only shows that the strip is at none of them.
const EDGES: &[(&str, &str)] = &[("bottom", "Bottom"), ("left", "Left"), ("right", "Right"), (CUSTOM, "Custom")];
const CUSTOM: &str = "custom";
pub(crate) fn edges(at: &serde_json::Value) -> &'static [(&'static str, &'static str)] {
    if at.as_str() == Some(CUSTOM) { EDGES } else { EDGES.split_last().map_or(EDGES, |(_, docks)| docks) }
}
pub(crate) fn pref_field(app: &VectorcraftApp, fields: &mut serde_json::Map<String, serde_json::Value>) {
    if ENABLED {
        let at = match app.ui.varos_lite_link.edge {
            _ if app.ui.varos_lite_link.free => CUSTOM,
            Some(1) => "right",
            Some(3) => "left",
            _ => "bottom",
        };
        fields.insert(PREF_KEY.into(), json!(at));
    }
}
/// The edge asked for; `None`: the strip stays where it is.
pub(crate) fn parse_edge(value: &serde_json::Value) -> Result<Option<u8>, String> {
    match value.as_str() {
        Some("right") => Ok(Some(1)),
        Some("bottom") => Ok(Some(2)),
        Some("left") => Ok(Some(3)),
        Some(CUSTOM) => Ok(None),
        _ => Err(format!("{PREF_KEY}: expected bottom, left or right")),
    }
}
pub(crate) fn backdrop(default: Color32) -> Color32 {
    if ENABLED { Color32::from_gray(21) } else { default }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Layout {
    version: u8,
    /// The tool strip's edge, and the zoom controls' corner.
    edge: u8,
    corner: u8,
    /// Where the strip is when it is at no edge: this part of the way it can move across and down the
    /// canvas. It stays upright if `edge`, the last it was at, is the left or right.
    free: Option<[f32; 2]>,
    boxes: boxes::Boxes,
}
/// Version 2: the Control bar is drawn, and the strip is at the bottom, left or right.
/// Version 3: Properties and Layers are in boxes like any panel ([`old`] reads the ones before).
const VERSION: u8 = 3;
impl Default for Layout {
    fn default() -> Self {
        Self { version: VERSION, edge: 2, corner: 3, free: None, boxes: Default::default() }
    }
}
impl Layout {
    fn path() -> Option<std::path::PathBuf> {
        crate::varos::data_dir::file("lite-layout.json")
    }
    fn load() -> Self {
        if let Some(layout) = Self::path().and_then(|p| std::fs::read(p).ok()).and_then(|data| Self::decode(&data)) {
            return layout;
        }
        let preset = Self::default();
        preset.save();
        preset
    }
    fn decode(data: &[u8]) -> Option<Self> {
        let file: serde_json::Value = serde_json::from_slice(data).ok()?;
        // Unversioned layouts predate the preset.
        match file.get("version").and_then(serde_json::Value::as_u64)? {
            0 => None,
            1 | 2 => serde_json::from_value::<old::Layout>(file).ok().map(Self::from),
            _ => serde_json::from_value(file).ok(),
        }
    }
    fn save(&self) {
        if let Some(path) = Self::path()
            && let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_ok()
            && let Ok(data) = serde_json::to_vec(self)
        {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, data).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }
}
fn text(ui: &Ui, r: Rect, label: &str, col: Color32, size: f32) {
    ui.painter_at(r).text(r.center(), Align2::CENTER_CENTER, label, egui::FontId::proportional(size), col);
}
fn icon(ui: &Ui, r: Rect, name: &str, col: Color32, z: f32) {
    debug_assert!(!cfg!(test) || icons::exists(name), "no icon named {name}");
    icons::paint(ui, name, Rect::from_center_size(r.center(), vec2(z, z)), col);
}
fn hit(ui: &Ui, r: Rect, id: &str) -> egui::Response {
    hit_named(ui, r, id, id)
}
/// A [`hit`] whose name changes with its state, under one `id`.
fn hit_named(ui: &Ui, r: Rect, id: &str, name: &str) -> egui::Response {
    let res = ui.interact(r, ui.scope_id().with(id), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if res.hovered() {
        ui.painter().rect_filled(r, compact::CONTROL, Color32::from_gray(48));
    }
    res.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    res.on_hover_text(name)
}

/// The panels that are open, one behind another tab too, or about to be; `None` outside Lite.
pub(crate) fn shown_panels(ui: &crate::state::UiState) -> Option<Vec<String>> {
    ENABLED.then(|| ui.varos_lite_link.placed.iter().chain(&ui.open_panel).cloned().collect())
}
/// Whether `panel` is on screen, or about to be.
fn in_front(ui: &crate::state::UiState, panel: &str) -> bool {
    ui.varos_lite_shown.iter().chain(&ui.open_panel).any(|p| p == panel)
}

/// The library panel `from` now shows library `to` (Previous and Next Library).
pub(crate) fn replace_panel(app: &mut VectorcraftApp, from: &str, to: &str) {
    if ENABLED {
        app.ui.varos_lite_link.swap.push((from.into(), to.into()));
    }
}

/// Whether a panel item of a menu is on (its panel is on screen), or the Control bar.
pub(crate) fn checked(app: &VectorcraftApp, id: &str, params: &serde_json::Value) -> Option<bool> {
    if ENABLED && id == "window.control" {
        return Some(app.ui.control_bar);
    }
    if ENABLED && id == "window.editToolbar" {
        return Some(app.ui.varos_lite_link.editing);
    }
    if id != "window.panel" {
        return None;
    }
    let panel = params.get("panel").and_then(serde_json::Value::as_str).and_then(menus::normalize_panel)?;
    ENABLED.then(|| in_front(&app.ui, panel))
}

/// The panel commands in Lite, wherever they come from (the Panels list, the macOS menu bar,
/// shortcuts, a library, the control channel): the panel gets a box, or its box shows itself, even
/// when focus mode hid it. The docks and the Varos shell are not drawn in Lite, so
/// none of them answers.
pub(crate) fn command(app: &mut VectorcraftApp, id: &str, params: &serde_json::Value) -> Option<Result<serde_json::Value, String>> {
    if !ENABLED {
        return None;
    }
    let raw = params.get("panel").and_then(serde_json::Value::as_str).unwrap_or_default();
    match id {
        "window.panel" | "window.panel.activate" | "window.panel.float" | "window.panel.dock" | "window.panel.close" => {
            let Some(panel) = menus::normalize_panel(raw) else { return Some(Err(format!("unknown panel `{raw}`"))) };
            // Window sends toggle=true even for a panel obscured by another float. Reveal it.
            let close = id == "window.panel.close";
            if close {
                app.ui.open_panel.take_if(|p| p == panel);
                app.ui.varos_lite_link.close.push(panel.to_string());
            } else {
                app.ui.open_panel = Some(panel.to_string());
            }
            Some(Ok(json!({"panel": panel, "open": !close, "inspector": false})))
        }
        "window.dock" | "window.panels" => {
            let on = focused(app);
            if on {
                leave_focus(app);
            } else {
                app.ui.tab_hid = Some(crate::state::TabHid { dock: true, toolbar: true, control_bar: app.ui.control_bar });
                (app.ui.toolbar, app.ui.dock, app.ui.control_bar) = (false, false, false);
                app.ui.open_panel = None;
            }
            Some(Ok(json!(on)))
        }
        // The tool strip's edit mode, not the full toolbar's drawer.
        "window.editToolbar" => {
            if app.session.active().is_none() {
                return Some(Err(tl!("Open a document to edit the toolbar").into()));
            }
            let on = params.get("open").and_then(serde_json::Value::as_bool).unwrap_or(!app.ui.varos_lite_link.editing);
            app.ui.varos_lite_link.edit = Some(on);
            if on {
                app.ui.home = None;
                leave_focus(app);
            }
            Some(Ok(json!(on)))
        }
        // The Control bar, whichever shell is saved as on: focus mode and Presentation end to show it.
        "window.control" => {
            let on = !app.ui.control_bar;
            leave_focus(app);
            app.ui.control_bar = on;
            app.prefs_changed = true;
            Some(Ok(json!(on)))
        }
        _ => None,
    }
}

pub(crate) fn pressed_outside(ctx: &egui::Context, popup: Rect) -> bool {
    ENABLED && ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !popup.contains(p)))
}

/// Whether Lite's command search lists an entry: nothing Lite has no surface for or
/// that can't run without parameters, and before
/// anything is typed only the commands a menu has.
pub(crate) fn palette_lists(id: &str, shown: &str, query: &str) -> bool {
    !ENABLED || (!menu::inert(id) && !scripts::needs_more(id) && (!query.trim().is_empty() || shown.contains('›')))
}

/// The command search runs `id`.
pub(crate) fn leave_home(app: &mut VectorcraftApp, id: &str) {
    if ENABLED {
        home::leave_for(app, id);
    }
}
/// Find and Replace chosen in the command search asks for its text first, as its menu item does.
/// Every other command that needs parameters has its own dialog or is left out.
pub(crate) fn palette_target(id: &str) -> Option<(String, serde_json::Value)> {
    let find = || json!({"find": "", "replace": "", "matchCase": false, "wholeWord": false});
    (ENABLED && id == "edit.findReplace").then(|| menus::click_target("Find and Replace…", id, &find()))
}

/// Focus mode (Tab, the Hide Panels button): the canvas alone.
fn focused(app: &VectorcraftApp) -> bool {
    !app.ui.toolbar && !app.ui.dock
}
/// End focus mode, with the Control bar as it was, and Presentation.
fn leave_focus(app: &mut VectorcraftApp) {
    let hid = app.ui.tab_hid.take();
    if focused(app) {
        app.ui.toolbar = true;
        app.ui.dock = true;
        app.ui.control_bar = hid.is_some_and(|h| h.control_bar);
    }
    if app.ui.screen_mode == 3 {
        app.ui.screen_mode = 0;
    }
}

/// Escape with a Lite menu, the Panels list or a tool flyout open: it closes them (egui closes its
/// own menus) and reaches no tool or selection; then Preferences, the one modeless dialog. True when
/// it was used.
pub(crate) fn escape(app: &mut VectorcraftApp, ctx: &egui::Context) -> bool {
    if !ENABLED || !ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return false;
    }
    // A panel being dragged goes back where it was.
    let ours = boxes::dragging(ctx) || menu::panels_open(ctx) || tools::flyout_open(ctx);
    if ours {
        boxes::stop(ctx);
        menu::close_panels(ctx);
        tools::close_flyout(ctx);
    }
    if ours || egui::Popup::is_any_open(ctx) || toolbar::escape(ctx) {
        return true;
    }
    let preferences = app.ui.dialog.as_ref().is_some_and(|d| d.kind == "preferences");
    if preferences {
        crate::dialogs::cancel(app);
    }
    if !preferences && home::showing(app) && app.session.active().is_some() {
        app.ui.home = None;
        return true;
    }
    preferences
}

/// Lite's dialog call-to-action colours (background, text), or `None` outside Lite.
pub(crate) fn primary_colors(enabled: bool, hovered: bool) -> Option<(Color32, Color32)> {
    (ENABLED && enabled).then_some((if hovered { Color32::WHITE } else { FG }, BG))
}

/// A tooltip delay (seconds) that never ends.
const QUIET: f32 = 1e6;
/// Tooltips never cover an open menu, popover or the colour picker.
fn quiet_tooltips(app: &VectorcraftApp, ctx: &egui::Context) {
    let busy = egui::Popup::is_any_open(ctx) || menu::panels_open(ctx) || tools::flyout_open(ctx) || app.ui.varos_picker_anchor.is_some();
    let delay = if busy { QUIET } else { egui::style::Interaction::default().tooltip_delay };
    if ctx.global_style().interaction.tooltip_delay != delay {
        ctx.all_styles_mut(|s| s.interaction.tooltip_delay = delay);
    }
}

fn dock_side(p: Pos2, r: Rect) -> u8 {
    if p.x < r.left() + 112. {
        0
    } else if p.x > r.right() - 112. {
        1
    } else {
        2
    }
}
fn rounded(ui: &Ui, r: Rect, col: Color32) {
    ui.painter().rect(r, compact::PANEL, col, Stroke::new(1., EDGE), StrokeKind::Inside);
}
fn strip_rect(area: Rect, layout: &Layout, zoom: bool) -> (Rect, bool, f32) {
    let vert = !zoom && matches!(layout.edge, 1 | 3);
    let space = if vert { area.height() } else { area.width() };
    let step = ((space - 52.) / tools::SLOTS.len() as f32).clamp(22., 35.);
    let len = if zoom { 140. } else { step * tools::SLOTS.len() as f32 + 22. };
    let cross = if zoom { 32. } else { 42. };
    let size = if vert { vec2(cross, len) } else { vec2(len, cross) };
    let anchor = if zoom {
        [Align2::LEFT_TOP, Align2::RIGHT_TOP, Align2::LEFT_BOTTOM, Align2::RIGHT_BOTTOM][usize::from(layout.corner.min(3))]
    } else {
        if let Some(at) = layout.free {
            return (toolbar::free_rect(area, size, at, strip_rect(area, layout, true).0), vert, step);
        }
        [Align2::CENTER_TOP, Align2::RIGHT_CENTER, Align2::CENTER_BOTTOM, Align2::LEFT_CENTER][usize::from(layout.edge.min(3))]
    };
    // A free strip keeps clear of the zoom controls, not they of it.
    let edge = if layout.free.is_some() { u8::MAX } else { layout.edge };
    let bounds = area.shrink(14.);
    let mut r = anchor.align_size_within_rect(size, bounds);
    if zoom && (layout.corner.is_multiple_of(2) && edge == 3 || layout.corner % 2 == 1 && edge == 1) {
        r = r.translate(vec2(if edge == 1 { -48. } else { 48. }, 0.));
    }
    // Share the gutter below (or above) the artboard before stacking over artwork.
    if (layout.corner / 2 == 0 && edge == 0) || (layout.corner / 2 == 1 && edge == 2) {
        let tools_width = ((area.width() - 52.) / tools::SLOTS.len() as f32).clamp(22., 35.) * tools::SLOTS.len() as f32 + 22.;
        // Side by side with room between them, else one over the other.
        let gap = ((bounds.width() - tools_width - 140.) * 0.5).min(24.);
        let clearance = tools_width * 0.5 + gap + 140. - bounds.width() * 0.5;
        if gap >= 12. {
            if zoom && clearance > 0. {
                r = r.translate(vec2(0., if edge == 0 { 6. } else { -6. }));
            } else if !zoom && clearance > 0. {
                r = r.translate(vec2(if layout.corner.is_multiple_of(2) { clearance } else { -clearance }, 0.));
            }
        } else if zoom {
            r = r.translate(vec2(0., if edge == 0 { 54. } else { -54. }));
        }
    }
    (r, vert, step)
}
/// The room Fit leaves at the canvas's left, top, right and bottom: clear of the tool strip and the
/// zoom controls, with the artboard's name above it.
fn fit_room(area: Rect, layout: &Layout, strips: bool) -> [f32; 4] {
    let mut room = FIT_ROOM;
    if !strips {
        return room;
    }
    let (tools, vert, _) = strip_rect(area, layout, false);
    let (zoom, ..) = strip_rect(area, layout, true);
    let [left, top, right, bottom] = &mut room;
    match (vert, layout.edge) {
        // A free one is over the artwork.
        _ if layout.free.is_some() => {}
        (true, 3) => *left = left.max(tools.right() - area.left() + 14.),
        (true, _) => *right = right.max(area.right() - tools.left() + 14.),
        (false, 0) => *top = top.max(tools.bottom() - area.top() + 38.),
        (false, _) => *bottom = bottom.max(area.bottom() - tools.top() + 14.),
    }
    if layout.corner < 2 {
        *top = top.max(zoom.bottom() - area.top() + 38.);
    } else {
        *bottom = bottom.max(area.bottom() - zoom.top() + 14.);
    }
    room
}
pub(crate) const FIT_ROOM: [f32; 4] = [30., 84., 30., 84.];

/// The rectangle of `canvas` View › Fit shows the artwork in.
pub(crate) fn fit_rect(app: &VectorcraftApp, canvas: Rect) -> Rect {
    let [left, top, right, bottom] = if ENABLED { app.ui.varos_lite_fit } else { [30.; 4] };
    Rect::from_min_max(canvas.min + vec2(left, top), canvas.max - vec2(right, bottom))
}

/// How narrow and wide a side column gets, and the canvas between two.
const MIN_W: f32 = 288.;
const MAX_W: f32 = 520.;

/// The Control bar's height under the top bar, with the gap below it.
const CONTROL_H: f32 = control_bar::HEIGHT;
const CONTROL_GAP: f32 = 6.;
/// The Control bar, under the top bar.
fn show_control_bar(app: &mut VectorcraftApp, ui: &mut Ui, r: Rect) {
    rounded(ui, r, BG);
    ui.interact(r, Id::unique("lite-control-bar"), Sense::click());
    control_bar::show(app, ui, r);
}

/// Whether there is a panel `id`, a library's too.
fn known(app: &VectorcraftApp, id: &str) -> bool {
    crate::state::all_panels().any(|p| p.0 == id) || crate::panels::library_panel::tab_label(app, id).is_some()
}

/// What was saved before this version, and boxes of panels that no longer exist.
fn adopt(app: &mut VectorcraftApp, l: &mut Layout) {
    if l.version < 2 {
        // Lite drew no Control bar, and leaving focus mode set its flag: it starts off.
        app.ui.control_bar = false;
        app.prefs_changed = true;
        app.ui.tab_hid = app.ui.tab_hid.map(|hid| crate::state::TabHid { control_bar: false, ..hid });
        if l.edge == 0 {
            l.edge = 2;
        }
    }
    l.version = VERSION;
    l.boxes.keep(&|panel| known(app, panel));
}

/// What was asked of the boxes since the last frame: a panel closed, a library changed, the strip
/// moved, a panel opened. A new float waits for this frame's canvas and strip bounds.
fn answer(app: &mut VectorcraftApp, ctx: &egui::Context, l: &mut Layout) -> Option<String> {
    let link = &mut app.ui.varos_lite_link;
    for panel in std::mem::take(&mut link.close) {
        l.boxes.take(&panel);
    }
    for (from, to) in std::mem::take(&mut link.swap) {
        l.boxes.rename(&from, &to);
    }
    if let Some(edge) = link.set_edge.take() {
        (l.edge, l.free) = (edge, None);
    }
    match link.edit.take() {
        Some(true) => toolbar::start(ctx),
        Some(false) => toolbar::stop(ctx),
        None => {}
    }
    app.ui.varos_lite_link.placed = l.boxes.placed();
    let panel = app.ui.open_panel.take().filter(|p| known(app, p))?;
    let existing = boxes::reveal(ctx, l, &panel);
    leave_focus(app);
    existing.is_none().then_some(panel)
}

pub(crate) fn frame(app: &mut VectorcraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    app.ui.task_bar = false;
    // A document that opened, closed or became active since Home was chosen replaces it.
    if app.ui.home.is_some_and(|key| key != menus::home_key(app)) || (app.ui.open_panel.is_some() && app.session.active().is_some()) {
        app.ui.home = None;
    }
    if home::showing(app) {
        // What opens from Home opens in the workspace.
        leave_focus(app);
    }
    widgets::set_menu_floor(&ctx, ctx.content_rect().bottom());
    let id = Id::unique("lite_layout");
    let (mut l, last) = ctx.data(|d| d.get_temp::<(Layout, Layout)>(id)).unwrap_or_else(|| {
        let saved = Layout::load();
        let mut l = saved.clone();
        adopt(app, &mut l);
        (l, saved)
    });
    let opening = answer(app, &ctx, &mut l);
    app.ui.varos_lite_shown.clear();
    quiet_tooltips(app, &ctx);
    if app.ui.screen_mode == 3 {
        // Presentation: the canvas alone (Escape ends it).
        toolbar::stop(&ctx);
        menu::close_panels(&ctx);
        tools::close_flyout(&ctx);
        app.ui.varos_lite_fit = [30.; 4];
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BLACK)).show(ui, |ui| app.canvas_area(ui));
        return;
    }
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(BLACK)).show(ui, |ui| {
        let all = ui.max_rect();
        let header = Rect::from_min_size(all.min, vec2(all.width(), 44.));
        top::show(app, ui, header, &mut l);
        let mut full = Rect::from_min_max(all.min + vec2(8., 44.), all.max - vec2(8., 8.));
        if home::showing(app) {
            boxes::stop(&ctx);
            toolbar::stop(&ctx);
            menu::close_panels(&ctx);
            tools::close_flyout(&ctx);
            home::show(app, ui, full);
            return;
        }
        let focus = focused(app);
        if app.ui.control_bar && !focus {
            show_control_bar(app, ui, Rect::from_min_size(full.min, vec2(full.width(), CONTROL_H)));
            full.min.y += CONTROL_H + CONTROL_GAP;
        }
        boxes::set_accent(&ctx, crate::theme::Accent::parse(&app.session.prefs.ui_accent).unwrap_or_default());
        let g = boxes::Geometry::new(&ctx, full, &l, !focus && full.width() > 340., !focus);
        let opened = opening.as_deref().map(|panel| g.open(&ctx, &mut l.boxes, panel));
        let canvas = g.canvas;
        #[cfg(test)]
        g.record(&ctx, &l);
        boxes::columns(app, ui, &g, &mut l);
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("lite-canvas").max_rect(canvas).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(canvas);
        app.ui.varos_lite_fit = fit_room(canvas, &l, !focus);
        app.canvas_area(&mut child);
        if toolbar::editing(&ctx) {
            // The press that ends edit mode draws and selects nothing.
            child.interact(canvas, Id::unique("lite-toolbar-outside"), Sense::click_and_drag());
        }
        if let (Some(st), Some(v), Some(r)) = (app.session.active(), app.view(), app.canvas_rect)
            && st.doc.artboards.len() == 1
            && v.rotation == 0.
            && app.session.tool_id() != "artboard"
            && app.ui.view.artboards
        {
            let ab = &st.doc.artboards[0];
            let bounds = crate::canvas::Xf::new(r, v).rect_to_screen(ab.rect);
            if bounds.width() > 220. && bounds.top() > r.top() + 23. {
                let left = bounds.left_top() - vec2(0., 14.);
                let right = bounds.right_top() - vec2(0., 14.);
                let name = st.title();
                let name = name.strip_suffix(".varos").unwrap_or(&name);
                top::title(&child, Rect::from_min_size(left - vec2(0., 10.), vec2(bounds.width() - 115., 20.)), name, DIM);
                child.painter().text(
                    right,
                    Align2::RIGHT_CENTER,
                    format!("{:.0} × {:.0}", ab.rect.width(), ab.rect.height()),
                    egui::FontId::proportional(compact::LABEL),
                    DIM,
                );
            }
        }
        ui.painter().rect_stroke(canvas.expand(3.), compact::OUTLINE, Stroke::new(7., BLACK), StrokeKind::Inside);
        ui.painter().rect_stroke(canvas, compact::POPUP, Stroke::new(1., EDGE), StrokeKind::Inside);
        boxes::handles(ui, &g, &mut l);
        if dialogs::blocks_workspace(app) || app.session.active().is_none() {
            boxes::stop(&ctx);
            toolbar::stop(&ctx);
            return;
        }
        if !focus {
            tools::strip(app, &ctx, canvas, &mut l, false);
            tools::strip(app, &ctx, canvas, &mut l, true);
        }

        if focus {
            boxes::stop(&ctx);
            toolbar::stop(&ctx);
        } else {
            boxes::floats(app, &ctx, &g, &mut l, opened);
            if toolbar::held(&ctx) {
                toolbar::feedback(&ctx, canvas, &l);
            } else {
                boxes::drag(app, &ctx, &g, &mut l);
            }
        }
    });
    if let Some(anchor) = ctx.data(|d| d.get_temp::<Rect>(Id::unique("lite-panels-anchor"))) {
        menu::panels(app, &ctx, anchor);
    }
    app.ui.varos_lite_link.edge = Some(l.edge);
    app.ui.varos_lite_link.free = l.free.is_some();
    app.ui.varos_lite_link.editing = toolbar::editing(&ctx);
    app.ui.varos_lite_link.placed = l.boxes.placed();
    if app.ui.open_panel.is_some() {
        // A link in a panel: its box is there on the next frame.
        ctx.request_repaint();
    }
    let mut saved = last;
    if l != saved && !ctx.input(|i| i.pointer.any_down()) {
        l.save();
        saved = l.clone();
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, (l, saved)));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lite_snap_and_layout_roundtrip() {
        let whole = Rect::from_min_size(pos2(8., 48.), vec2(1000., 800.));
        assert_eq!(dock_side(whole.left_center(), whole), 0);
        assert_eq!(dock_side(whole.right_center(), whole), 1);
        assert_eq!(dock_side(whole.center(), whole), 2);
        let l = Layout { version: 3, edge: 3, corner: 1, free: Some([0.25, 0.5]), boxes: boxes::Boxes::empty([340., 300.]) };
        assert!(Layout::decode(&serde_json::to_vec(&l).unwrap()).unwrap() == l);
        assert!(Layout::decode(&serde_json::to_vec(&Layout::default()).unwrap()).unwrap() == Layout::default());
    }
    #[test]
    fn lite_tool_strip_stays_fixed_when_dragged() {
        let ctx = egui::Context::default();
        let mut app = VectorcraftApp::new(vectorcraft_engine::Session::new(), crate::Services::default());
        let full = Rect::from_min_size(Pos2::ZERO, vec2(1000., 800.));
        let mut l = Layout::default();
        let mut time = 0.;
        let mut step = |events| {
            time += 0.05;
            let raw = egui::RawInput { events, focused: true, time: Some(time), screen_rect: Some(full), ..Default::default() };
            ctx.run_ui(raw, |ui| tools::strip(&mut app, ui.ctx(), full, &mut l, false)).textures_delta.clear();
        };
        let press =
            |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        let from = pos2(352., 764.);
        let to = pos2(25., 400.);
        for _ in 0..3 {
            step(vec![])
        }
        step(vec![egui::Event::PointerMoved(from), press(from, true)]);
        step(vec![egui::Event::PointerMoved(to)]);
        step(vec![press(to, false)]);
        assert_eq!(l.edge, 2);
    }
}
