//! Lite's menus: the Home menu, grouped from the menu registry ([`crate::menus::menu_tree`]),
//! and the Panels list, which opens any panel in the inspector.
use super::*;
use crate::menus::Item;
use serde_json::Value;

/// What a Home group lists, looked up in the menu registry by command id or submenu path, so
/// labels, shortcuts, checks and enabled state are the registry's.
pub(super) enum Pick {
    Cmd(&'static str),
    /// A registry submenu as it is: its path from the top menu.
    Sub(&'static [&'static str]),
    /// A Lite group of picks.
    Group(&'static str, &'static [Pick]),
    /// What is left of a registry menu once every other pick is taken: nothing goes missing.
    More(&'static str),
    Sep,
}
use Pick::{Cmd, Group, More, Sep, Sub};

/// The Export button's menu and Home › Export.
pub(super) const EXPORT: &[Pick] = &[
    Cmd("file.export.png"),
    Cmd("file.export.svg"),
    Cmd("file.export.pdf"),
    Sep,
    Cmd("file.exportAs"),
    Cmd("file.exportForScreens"),
    Cmd("file.exportSelection"),
];

pub(super) const HOME: &[Pick] = &[
    Cmd("file.newDialog"),
    Cmd("file.open"),
    Sub(&["File", "Open Recent Files"]),
    Cmd("file.save"),
    Cmd("file.saveAs"),
    Group("Export", EXPORT),
    Sep,
    Group(
        "File",
        &[
            Cmd("file.place"),
            Cmd("file.saveCopy"),
            Cmd("file.revert"),
            Sep,
            Cmd("file.documentSetup"),
            Sub(&["File", "Document Color Mode"]),
            Cmd("file.info"),
            Cmd("file.print"),
            Sep,
            Cmd("file.close"),
            More("File"),
        ],
    ),
    Group(
        "Edit",
        &[
            Cmd("edit.undo"),
            Cmd("edit.redo"),
            Sep,
            Cmd("edit.cut"),
            Cmd("edit.copy"),
            Cmd("edit.paste"),
            Cmd("edit.pasteInFront"),
            Cmd("edit.pasteInPlace"),
            Cmd("edit.clear"),
            Sep,
            Cmd("edit.findReplace"),
            Sub(&["Edit", "Edit Colors"]),
            Cmd("edit.preferences"),
            More("Edit"),
        ],
    ),
    Group(
        "Object",
        &[
            Sub(&["Object", "Transform"]),
            Sub(&["Object", "Arrange"]),
            Sub(&["Object", "Align"]),
            Sep,
            Cmd("object.group"),
            Cmd("object.ungroup"),
            Sub(&["Object", "Lock"]),
            Cmd("object.unlockAll"),
            Sub(&["Object", "Hide"]),
            Cmd("object.showAll"),
            Sep,
            Sub(&["Object", "Path"]),
            Sub(&["Object", "Clipping Mask"]),
            Sub(&["Object", "Compound Path"]),
            Sub(&["Object", "Artboards"]),
            Sep,
            Cmd("ui.expandDialog"),
            Cmd("object.rasterize"),
            More("Object"),
        ],
    ),
    Group(
        "Type",
        &[
            Sub(&["Type", "Font"]),
            Sub(&["Type", "Size"]),
            Sub(&["Type", "Change Case"]),
            Sep,
            Cmd("type.createOutlines"),
            Cmd("type.findFont"),
            Cmd("type.convertToAreaType"),
            Cmd("type.convertToPointType"),
            Cmd("type.fillPlaceholder"),
            More("Type"),
        ],
    ),
    Group(
        "Select",
        &[
            Cmd("select.all"),
            Cmd("select.allOnArtboard"),
            Cmd("select.none"),
            Cmd("select.reselect"),
            Cmd("select.inverse"),
            Sep,
            Sub(&["Select", "Same"]),
            Sub(&["Select", "Object"]),
            More("Select"),
        ],
    ),
    Sub(&["Effect"]),
    Group(
        "View",
        &[
            Cmd("view.zoomIn"),
            Cmd("view.zoomOut"),
            Cmd("view.fitArtboard"),
            Cmd("view.fitAll"),
            Cmd("view.actualSize"),
            Sep,
            Cmd("view.outline"),
            Cmd("view.pixelPreview"),
            Cmd("view.presentation"),
            Sep,
            Sub(&["View", "Rulers"]),
            Sub(&["View", "Guides"]),
            Cmd("view.smartGuides"),
            Cmd("view.grid"),
            Cmd("view.snapToPoint"),
            Cmd("view.snapToGrid"),
            More("View"),
        ],
    ),
    Group("Help", &[Cmd("edit.keyboardShortcuts"), Cmd("help.about"), More("Help")]),
];
/// The Window menu's libraries, beside the Panels list.
const LIBRARIES: &[Pick] = &[More("Window")];

/// The Control bar's switch: Home › Layout has it, not the libraries beside the other Window items.
const CONTROL: &str = "window.control";

/// Registry commands Lite has nothing to show for, left out of its menus and the macOS menu bar.
const INERT: &[&str] = &[
    "edit.findNext",        // needs the text that only Find and Replace asks for
    "help.checkForUpdates", // there is no update channel yet
    "help.gettingStarted",  // the full Home's tips
    "view.screenMode",      // the toolbars it hides; Focus (Tab) and Presentation stand in.
    "window.newWindow",     // opens no window yet
    "window.collapseDock",  // the full app's docks
    "window.floatTools",    // its tool palettes
    "window.panel.collapse",
    "window.panel.layout",
    "window.panel.move",
    "window.taskBar",         // the Contextual Task Bar
    "window.toolbar",         // the full toolbar
    "window.toolbarAdvanced", // its layout
    "window.toolbarColumns",
];

pub(super) fn inert(id: &str) -> bool {
    // Workspaces arrange the docks, `toolbar.*` the full toolbar; the panel preview is a prototype.
    INERT.contains(&id) || ["window.workspace", "window.taskBar.", "toolbar.", "ui.panelReview"].iter().any(|of| id.starts_with(of))
}

/// The menu registry as Lite's menus and the macOS menu bar list it: without the roadmap rows and
/// the commands Lite has no surface for.
pub(crate) fn tree(tree: Vec<(&'static str, Vec<Item>)>) -> Vec<(&'static str, Vec<Item>)> {
    fn live(items: Vec<Item>) -> Vec<Item> {
        let kept = items.into_iter().filter_map(|it| match it {
            Item::Todo(..) => None,
            Item::Cmd(_, id, _) if inert(id) => None,
            Item::Sub(label, children) => Some(live(children)).filter(|c| !c.is_empty()).map(|c| Item::Sub(label, c)),
            other => Some(other),
        });
        tidy(kept.collect())
    }
    tree.into_iter().map(|(name, items)| (name, live(items))).collect()
}

/// `items` without separators at the ends or beside each other.
fn tidy(items: Vec<Item>) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    for it in items {
        if !matches!(it, Item::Sep) || !matches!(out.last(), None | Some(Item::Sep)) {
            out.push(it);
        }
    }
    if matches!(out.last(), Some(Item::Sep)) {
        out.pop();
    }
    out
}

fn find_cmd<'a>(items: &'a [Item], id: &str) -> Option<&'a Item> {
    items.iter().find_map(|it| match it {
        Item::Cmd(_, cmd, _) if *cmd == id => Some(it),
        Item::Sub(_, children) => find_cmd(children, id),
        _ => None,
    })
}

fn find_sub<'a>(items: &'a [Item], path: &[&str]) -> Option<&'a Item> {
    let (first, rest) = path.split_first()?;
    let it = items.iter().find(|it| matches!(it, Item::Sub(label, _) if label == first))?;
    match (it, rest.is_empty()) {
        (_, true) => Some(it),
        (Item::Sub(_, children), false) => find_sub(children, rest),
        _ => None,
    }
}

type Tree = [(&'static str, Vec<Item>)];

/// The registry item of `pick`, for a command or a submenu; `None` when the registry has none.
fn find<'a>(tree: &'a Tree, pick: &Pick) -> Option<&'a Item> {
    match pick {
        Cmd(id) => tree.iter().find_map(|(_, items)| find_cmd(items, id)),
        Sub(path) => {
            let (top, rest) = path.split_first()?;
            let (_, items) = tree.iter().find(|(name, _)| name == top)?;
            find_sub(items, rest)
        }
        _ => None,
    }
}

/// `items` (the registry menu at `path`) without what [`HOME`] and [`EXPORT`] pick, the panels
/// (the Panels list has them) and Quit (the application menu has it).
fn leftover(items: &[Item], path: &mut Vec<&'static str>, taken: &Taken) -> Vec<Item> {
    let mut out = Vec::new();
    for it in items {
        match it {
            Item::Cmd(_, id, p) => {
                let panel = *id == "window.panel" && p.get("toggle").is_some();
                if !panel && *id != "app.quit" && *id != CONTROL && !taken.commands.iter().any(|(c, q)| c == id && *q == p) {
                    out.push(it.clone());
                }
            }
            Item::Sub(label, children) => {
                path.push(label);
                if !taken.menus.contains(&path.as_slice()) {
                    let rest = leftover(children, path, taken);
                    if !rest.is_empty() {
                        out.push(Item::Sub(label, rest));
                    }
                }
                path.pop();
            }
            other => out.push(other.clone()),
        }
    }
    tidy(out)
}

/// What the picks name one by one.
#[derive(Default)]
struct Taken<'a> {
    commands: Vec<(&'static str, &'a Value)>,
    menus: Vec<&'static [&'static str]>,
}
impl<'a> Taken<'a> {
    fn add(&mut self, tree: &'a Tree, picks: &'static [Pick]) {
        for pick in picks {
            match pick {
                Cmd(_) => {
                    if let Some(Item::Cmd(_, id, p)) = find(tree, pick) {
                        self.commands.push((id, p));
                    }
                }
                Sub(path) => self.menus.push(path),
                Group(_, inner) => self.add(tree, inner),
                More(_) | Sep => {}
            }
        }
    }
}

/// `picks` as registry items. A pick the registry doesn't know is left out (a test keeps that from
/// happening).
pub(super) fn resolve(tree: &Tree, picks: &'static [Pick]) -> Vec<Item> {
    let mut taken = Taken::default();
    taken.add(tree, HOME);
    fn go(tree: &Tree, picks: &'static [Pick], taken: &Taken) -> Vec<Item> {
        let items = picks.iter().filter_map(|pick| match pick {
            // A whole menu is a submenu of Home.
            Sub([top]) => tree.iter().find(|(name, _)| name == top).map(|(name, items)| Item::Sub(name, items.clone())),
            Cmd(_) | Sub(_) => find(tree, pick).cloned(),
            Group(label, inner) => Some(Item::Sub(label, go(tree, inner, taken))),
            More(menu) => {
                let (name, items) = tree.iter().find(|(name, _)| name == menu)?;
                let rest = leftover(items, &mut vec![name], taken);
                (!rest.is_empty()).then_some(Item::Sub("More", rest))
            }
            Sep => Some(Item::Sep),
        });
        tidy(items.collect())
    }
    go(tree, picks, &taken)
}

/// The Window menu's libraries, without the "More" level.
fn library_items(tree: &Tree) -> Vec<Item> {
    match resolve(tree, LIBRARIES).pop() {
        Some(Item::Sub(_, items)) => items,
        _ => vec![],
    }
}

fn registry(app: &VectorcraftApp) -> Vec<(&'static str, Vec<Item>)> {
    crate::menus::menu_tree_named(app.session.prefs.font_names_in_english)
}

/// The Export button's menu.
pub(super) fn export(app: &mut VectorcraftApp, ui: &mut Ui) {
    ui.set_min_width(200.);
    crate::varos::theme::lite_appearance::menu(ui);
    let mut clicked = None;
    crate::menus::render_items(app, ui, &resolve(&registry(app), EXPORT), true, &mut clicked);
    if let Some((id, p)) = clicked {
        ui.close();
        menus::invoke(app, &id, p);
    }
}

/// A submenu's label: under Lite, dim when nothing in it can run now (it still opens, to be read).
pub(crate) fn submenu_label(app: &VectorcraftApp, ui: &Ui, label: &str, items: &[Item]) -> egui::RichText {
    let text = egui::RichText::new(label);
    if super::ENABLED && !live(app, items) { text.color(crate::theme::Tokens::get(ui.ctx()).text_disabled) } else { text }
}

/// Can any command of `items` run now?
fn live(app: &VectorcraftApp, items: &[Item]) -> bool {
    items.iter().any(|it| match it {
        Item::Cmd(_, id, _) => menus::enabled(app, id),
        Item::Sub(_, children) => live(app, children),
        _ => false,
    })
}

/// The popup frame every Lite menu shares.
pub(super) fn frame(ui: &Ui) -> egui::Frame {
    egui::Frame::popup(ui.style())
        .fill(Color32::from_gray(27))
        .stroke(Stroke::new(1., Color32::from_gray(57)))
        .corner_radius(compact::POPUP)
        .inner_margin(6)
}

pub(super) fn rule(ui: &mut Ui, w: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(w, 7.), Sense::hover());
    ui.painter().hline(r.shrink(6.).x_range(), r.center().y, Stroke::new(1., Color32::from_gray(51)));
}

/// One plain row (label, then a shortcut or a chevron at the right).
pub(super) fn row(ui: &mut Ui, label: &str, right: &str, w: f32) -> egui::Response {
    let (r, response) = ui.allocate_exact_size(vec2(w, 26.), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(r, compact::CONTROL, Color32::from_gray(47));
    }
    ui.painter().text(r.left_center() + vec2(8., 0.), Align2::LEFT_CENTER, label, egui::FontId::proportional(compact::BODY), FG);
    ui.painter().text(r.right_center() - vec2(8., 0.), Align2::RIGHT_CENTER, right, egui::FontId::proportional(compact::LABEL), DIM);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    response
}

/// The main menu (the button beside the house): File, Edit, Object, Type, Select and View groups
/// from the registry, the Panels list, the command search and Lite's own layout choices.
pub(super) fn home(app: &mut VectorcraftApp, ui: &mut Ui, l: &mut Layout) {
    const W: f32 = 220.;
    ui.set_min_width(W);
    crate::varos::theme::lite_appearance::menu(ui);
    ui.spacing_mut().interact_size = vec2(W, 26.);
    let mut clicked = None;
    let tree = registry(app);
    crate::menus::render_items(app, ui, &resolve(&tree, HOME), true, &mut clicked);
    rule(ui, W);
    if app.session.active().is_some() && row(ui, tl!("Panels…"), "", W).clicked() {
        ui.close();
        app.ui.home = None;
        open_panels(ui.ctx());
    }
    ui.menu_button(tl!("Libraries"), |ui| {
        crate::widgets::menu_scroll(ui, |ui| {
            ui.set_min_width(180.);
            crate::menus::render_items(app, ui, &library_items(&tree), true, &mut clicked);
        });
    });
    ui.menu_button(tl!("Tools"), |ui| tools::menu(app, ui));
    let palette = crate::menus::shortcut_of("help.commandPalette").map(crate::menus::pretty_shortcut).unwrap_or_default();
    if row(ui, tl!("Search Commands…"), &palette, W).clicked() {
        ui.close();
        clicked = Some(("help.commandPalette".into(), json!({})));
    }
    rule(ui, W);
    ui.menu_button(tl!("Layout"), |ui| {
        crate::varos::theme::lite_appearance::menu(ui);
        ui.set_min_width(180.);
        // At no edge: none is ticked.
        let was = if l.free.is_some() { u8::MAX } else { l.edge };
        let mut edge = was;
        for (label, choices, value) in [
            (PREF_LABEL, &[("Bottom", 2), ("Left", 3), ("Right", 1)][..], &mut edge),
            ("Zoom position", &[("Top left", 0), ("Top right", 1), ("Bottom left", 2), ("Bottom right", 3)][..], &mut l.corner),
        ] {
            ui.menu_button(crate::i18n::t(label), |ui| {
                crate::varos::theme::lite_appearance::menu(ui);
                for (name, id) in choices {
                    if ui.selectable_label(*value == *id, crate::i18n::t(name)).clicked() {
                        *value = *id;
                        ui.close();
                        ui.ctx().request_repaint();
                    }
                }
            });
        }
        if edge != was {
            (l.edge, l.free) = (edge, None);
        }
        // The Window menu's Control command (`window.control`), named for where it is listed here.
        if widgets::menu_item(ui, tl!("Control bar"), true, app.ui.control_bar) {
            clicked = Some((CONTROL.into(), json!({})));
        }
        ui.separator();
        if ui.button(tl!("Reset layout")).clicked() {
            *l = Layout::default();
            leave_focus(app);
            app.ui.control_bar = false;
            app.ui.open_panel = None;
            ui.close();
            ui.ctx().request_repaint();
        }
    });
    if let Some((id, p)) = clicked {
        ui.close();
        super::home::leave_for(app, &id);
        // As a menu bar does: Cut, Copy, Paste and Select All act on a field that has the keyboard.
        menus::invoke_from_system_menu(app, ui.ctx(), &id, p);
    }
}

/// Panels grouped for the Panels list. Every panel of [`crate::state::all_panels`] is here or in
/// [`LEFT_OUT`].
pub(super) const SECTIONS: &[(&str, &[&str])] = &[
    ("Color", &["color", "swatches", "gradient", "colorGuide", "colorThemes"]),
    ("Paint", &["stroke", "transparency", "appearance", "graphicStyles", "brushes", "symbols", "patternOptions"]),
    ("Arrange", &["align", "transform", "pathfinder", "blend", "artboards", "pages", "layers", "properties"]),
    ("Type", &["character", "paragraph", "openType", "glyphs", "charStyles", "paraStyles", "tabs"]),
    ("Document", &["history", "info", "docInfo", "navigator", "links", "assetExport", "libraries", "variables", "actions"]),
    ("Advanced", &["imageTrace", "magicWand", "attributes", "separations", "flattenerPreview", "svgInteractivity", "cssProperties"]),
];
const PANELS_W: f32 = 500.;
const PANELS_LOW_W: f32 = 650.;

fn panels_id() -> Id {
    Id::unique("lite-panels-open")
}
pub(super) fn open_panels(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(panels_id(), true));
}
pub(super) fn close_panels(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<bool>(panels_id());
        d.remove::<String>(Id::unique("lite-panels-query"));
    });
}
pub(super) fn panels_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(panels_id())).unwrap_or(false)
}

fn label_of(id: &str) -> &'static str {
    crate::state::all_panels().find(|p| p.0 == id).map_or("", |p| crate::i18n::t(p.1))
}

/// The Panels list: a search field and the panels by section, in two columns. Choosing one opens
/// its box (`window.panel`), dragging one places it ([`boxes`]). `anchor` is the button it opened from.
pub(super) fn panels(app: &mut VectorcraftApp, ctx: &egui::Context, anchor: Rect) {
    if !panels_open(ctx) {
        return;
    }
    let screen = ctx.content_rect();
    // A low window lists them in one more column, for all to show at once.
    let low = screen.bottom() - anchor.bottom() < 720. && screen.width() >= PANELS_LOW_W + 16.;
    let size = vec2(if low { PANELS_LOW_W } else { PANELS_W }.min(screen.width() - 16.), 0.);
    let columns = if low {
        4
    } else if size.x < PANELS_W {
        2
    } else {
        3
    };
    // Below the button, right edges aligned, kept on screen.
    let x = (anchor.right() - size.x).clamp(screen.left() + 8., (screen.right() - size.x - 8.).max(screen.left() + 8.));
    let pos = pos2(x, anchor.bottom() + 6.);
    let query_id = Id::unique("lite-panels-query");
    let mut query = ctx.data(|d| d.get_temp::<String>(query_id)).unwrap_or_default();
    let (mut choose, mut lift) = (None, None);
    let area = egui::Area::new(Id::unique("lite-panels")).order(egui::Order::Foreground).fixed_pos(pos).constrain(true).show(ctx, |ui| {
        frame(ui).inner_margin(10).show(ui, |ui| {
            ui.set_width(size.x - 20.);
            crate::varos::theme::lite_appearance::menu(ui);
            let field = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .hint_text(tl!("Search panels, or drag one out to place it"))
                    .desired_width(size.x - 20.)
                    .margin(egui::Margin::symmetric(8, 5))
                    .font(egui::FontId::proportional(compact::BODY)),
            );
            // Read before the focus below comes back: Enter takes it from a one-line field.
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if !field.has_focus() && ctx.memory(|m| m.focused().is_none()) {
                field.request_focus();
            }
            ui.add_space(6.);
            let q = query.to_lowercase();
            let room = (screen.bottom() - pos.y - 72.).max(60.);
            ui.spacing_mut().scroll = crate::widgets::list_scroll_style();
            egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).show(ui, |ui| {
                let mut first = None;
                for (section, ids) in SECTIONS {
                    let shown: Vec<_> = ids
                        .iter()
                        .copied()
                        .filter(|id| q.is_empty() || label_of(id).to_lowercase().contains(&q) || id.to_lowercase().contains(&q))
                        .collect();
                    if shown.is_empty() {
                        continue;
                    }
                    first = first.or(shown.first().copied());
                    ui.add_space(4.);
                    ui.label(egui::RichText::new(crate::i18n::t(section)).size(compact::CAPTION).color(DIM));
                    let col = ((ui.available_width() - 4. * (columns - 1) as f32) / columns as f32).floor();
                    for pair in shown.chunks(columns) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.;
                            for id in pair {
                                let icon_name = crate::state::rail_panel(id).map_or("layers", |p| p.2);
                                let (r, res) = ui.allocate_exact_size(vec2(col, 28.), Sense::click_and_drag());
                                if res.drag_started() {
                                    lift = Some(*id);
                                }
                                let on = app.ui.varos_lite_shown.iter().any(|p| p == id);
                                if res.hovered() || on {
                                    ui.painter().rect_filled(r, compact::CONTROL, Color32::from_gray(if res.hovered() { 50 } else { 42 }));
                                }
                                icon(ui, Rect::from_center_size(r.left_center() + vec2(15., 0.), vec2(16., 16.)), icon_name, DIM, 15.);
                                ui.painter().text(
                                    r.left_center() + vec2(30., 0.),
                                    Align2::LEFT_CENTER,
                                    label_of(id),
                                    egui::FontId::proportional(compact::BODY),
                                    FG,
                                );
                                let label = label_of(id);
                                res.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, label));
                                if res.clicked() {
                                    choose = Some(*id);
                                }
                            }
                        });
                    }
                }
                if first.is_none() {
                    ui.label(egui::RichText::new(tl!("No panel matches")).size(compact::BODY).color(DIM));
                }
                if entered {
                    choose = choose.or(first);
                }
            });
        });
    });
    let outside = ctx.input(|i| {
        // A press, not a click: the click that opened the list from the Home menu ends this frame.
        i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !anchor.contains(p))
    });
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
    if let Some(id) = choose
        && let Err(e) = app.run("window.panel", json!({"panel": id}))
    {
        app.status(e);
    }
    if let Some(id) = lift {
        // The list goes, for every place to drop it on to show.
        boxes::begin(ctx, boxes::group(&[id], 0), label_of(id).to_string(), true);
    }
    if choose.is_some() || lift.is_some() || outside || escape {
        close_panels(ctx);
    } else {
        ctx.data_mut(|d| d.insert_temp(query_id, query));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Panels the list leaves out, and why.
    const LEFT_OUT: &[(&str, &str)] = &[("ai", "roadmap rows and mirrors of tools Lite already shows")];
    fn lite_tree() -> Vec<(&'static str, Vec<Item>)> {
        tree(crate::menus::menu_tree())
    }
    fn commands(items: &[Item], out: &mut Vec<(&'static str, Value)>) {
        for it in items {
            match it {
                Item::Cmd(_, id, p) => out.push((id, p.clone())),
                Item::Sub(_, children) => commands(children, out),
                _ => {}
            }
        }
    }
    /// No menu lists a command, or a name, twice at one level (numbered slots, as recent files,
    /// and installed fonts have names that are not ours).
    #[test]
    fn lite_menus_repeat_nothing_at_one_level() {
        fn user_named(id: &str, at: &str) -> bool {
            id.ends_with(|c: char| c.is_ascii_digit()) || at.ends_with("> Font")
        }
        fn check(at: &str, items: &[Item]) {
            let mut seen: Vec<String> = Vec::new();
            for it in items {
                if matches!(it, Item::Header(_)) {
                    // Effect's two sections each have a Stylize, under their own heading.
                    seen.retain(|key| !key.starts_with("label "));
                }
                let keys = match it {
                    Item::Cmd(label, id, p) => {
                        vec![format!("{id} {p}"), if user_named(id, at) { format!("{id} {p} name") } else { format!("label {label}") }]
                    }
                    Item::Sub(label, children) => {
                        check(&format!("{at} > {label}"), children);
                        vec![format!("label {label}")]
                    }
                    _ => vec![],
                };
                for key in keys {
                    assert!(!seen.contains(&key), "{at}: {key} twice");
                    seen.push(key);
                }
            }
        }
        let tree = tree(crate::menus::menu_tree_named(false));
        check("Home", &resolve(&tree, HOME));
        check("Export", &resolve(&tree, EXPORT));
        check("Libraries", &library_items(&tree));
    }
    #[test]
    fn lite_home_picks_are_registry_items() {
        fn check(tree: &Tree, picks: &'static [Pick]) {
            for pick in picks {
                match pick {
                    Cmd(id) => assert!(find(tree, pick).is_some(), "{id}"),
                    Sub([top]) => assert!(tree.iter().any(|(name, _)| name == top), "{top}"),
                    Sub(path) => assert!(find(tree, pick).is_some(), "{path:?}"),
                    Group(_, inner) => check(tree, inner),
                    More(top) => assert!(tree.iter().any(|(name, _)| name == top), "{top}"),
                    Sep => {}
                }
            }
        }
        check(&lite_tree(), HOME);
    }
    /// Every live command of the registry is somewhere in the Home menu.
    #[test]
    fn lite_home_reaches_every_menu_command() {
        let tree = lite_tree();
        let mut home = vec![];
        commands(&resolve(&tree, HOME), &mut home);
        commands(&library_items(&tree), &mut home);
        let mut all = vec![];
        for (_, items) in &tree {
            commands(items, &mut all);
        }
        assert!(all.len() > 400, "{}", all.len());
        for (id, p) in &all {
            let elsewhere = *id == "app.quit" || *id == CONTROL || (*id == "window.panel" && p.get("toggle").is_some());
            assert!(elsewhere || home.iter().any(|(h, q)| h == id && q == p), "{id} {p} has no home");
        }
    }
    #[test]
    fn lite_panel_list_has_every_panel_once() {
        let mut listed: Vec<&str> = SECTIONS.iter().flat_map(|(_, ids)| ids.iter().copied()).chain(LEFT_OUT.iter().map(|l| l.0)).collect();
        let mut all: Vec<&str> = crate::state::all_panels().map(|p| p.0).collect();
        listed.sort_unstable();
        all.sort_unstable();
        assert_eq!(listed, all);
        assert!(LEFT_OUT.iter().all(|l| !l.1.is_empty()));
    }
}
