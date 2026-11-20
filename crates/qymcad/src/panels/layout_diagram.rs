//! THE DIAGRAM OF THE WINDOW on the page of the panels: the menu band above, the view in the middle, and at each edge
//! its strips with the panels in them. A panel is dragged onto another to stand beside it in its strip (before it or
//! after it by the half the pointer is in), onto a seam to take a strip of its own; its eye hides it; a panel at the
//! top or the bottom may stand over the view. The menu, the view and a pinned panel stay where they are. A panel with
//! panels standing as its tabs is one tile naming them all; a panel floating in a window of its own is a tile in the
//! view, carried to an edge to stand there again.
//!
//! Everything is read from the layout of the shell, so a panel a workbench adds later is on the diagram without a line
//! here changed; the diagram answers the shell's own changes, which the program carries out as a drag in the window
//! would.

use egui::{Align2, FontId, Id, Pos2, Rect, RichText, Sense, StrokeKind, Ui, UiBuilder, pos2, vec2};
use egui_phosphor::regular as ph;
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_settings::PanelKey;
use qymcad_shell::{Edge, Hiding, Layout, Over, Pin, Seen, ShellChange, Tabs, Target};
use qymcad_ui::glyph_words;
use qymcad_words::Words;

/// What the diagram is drawn from.
pub(crate) struct LayoutDiagramView<'a> {
    /// The layout of the window.
    pub(crate) layout: &'a Layout,
    /// The words of a panel by its key.
    pub(crate) names: &'a dyn Fn(&PanelKey) -> String,
    /// The words of the page.
    pub(crate) words: &'a Words,
}

/// A panel carried on the diagram, by its key.
#[derive(Clone, Debug)]
struct Carried {
    key: PanelKey,
}

/// The thickness of a strip on the diagram at a side, points.
const SIDE_STRIP: f32 = 104.0;
/// The thickness of a strip at the top or the bottom, points.
const FLAT_STRIP: f32 = 30.0;
/// The height of the diagram: room for two strips at the top, one at the bottom and a stack of two at a side, every
/// name whole.
const DIAGRAM_HEIGHT: f32 = 300.0;
/// The side of a switch on a tile: the eye, the place over the view.
const SWITCH: f32 = 16.0;
/// The words on a tile, small enough for the longest name to stand in two lines of a strip at a side.
const TILE_TEXT: f32 = 11.0;
/// The band of the menu at the top of the diagram.
const MENU_BAND: f32 = 18.0;
/// The seam a panel is dropped on to stand in a strip of its own.
const SEAM: f32 = 8.0;
/// The narrowest the diagram is drawn.
const LEAST_WIDTH: f32 = 360.0;
/// The widest the diagram is drawn.
const MOST_WIDTH: f32 = 640.0;

/// The edges in the order the window lays them: the top and the bottom across the whole width, the sides between.
const EDGES: [Edge; 4] = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right];

/// The rectangle of the `nth` strip of `edge` inside `room`, counted from the edge inward.
fn strip_rect(edge: Edge, nth: usize, room: Rect) -> Rect {
    let k = qymcad_math::single(qymcad_value::real(nth));
    match edge {
        Edge::Top => Rect::from_min_size(pos2(room.min.x, room.min.y + k * FLAT_STRIP), vec2(room.width(), FLAT_STRIP)),
        Edge::Bottom => {
            Rect::from_min_size(pos2(room.min.x, room.max.y - (k + 1.0) * FLAT_STRIP), vec2(room.width(), FLAT_STRIP))
        }
        Edge::Left => {
            Rect::from_min_size(pos2(room.min.x + k * SIDE_STRIP, room.min.y), vec2(SIDE_STRIP, room.height()))
        }
        Edge::Right => {
            Rect::from_min_size(pos2(room.max.x - (k + 1.0) * SIDE_STRIP, room.min.y), vec2(SIDE_STRIP, room.height()))
        }
    }
}

/// What is left of `room` inside `count` strips of `edge`.
fn inside_of(edge: Edge, count: usize, room: Rect) -> Rect {
    let k = qymcad_math::single(qymcad_value::real(count));
    match edge {
        Edge::Top => Rect::from_min_max(pos2(room.min.x, room.min.y + k * FLAT_STRIP), room.max),
        Edge::Bottom => Rect::from_min_max(room.min, pos2(room.max.x, room.max.y - k * FLAT_STRIP)),
        Edge::Left => Rect::from_min_max(pos2(room.min.x + k * SIDE_STRIP, room.min.y), room.max),
        Edge::Right => Rect::from_min_max(room.min, pos2(room.max.x - k * SIDE_STRIP, room.max.y)),
    }
}

/// THE SEAM BEFORE THE STRIP `before` of an edge: a panel dropped there takes a strip of its own in that place.
fn seam(edge: Edge, strips: &[Rect], before: usize, room: Rect) -> Rect {
    let half = SEAM / 2.0;
    let line = match (strips.get(before), strips.last()) {
        (Some(strip), _) => match edge {
            Edge::Top => strip.min.y,
            Edge::Bottom => strip.max.y,
            Edge::Left => strip.min.x,
            Edge::Right => strip.max.x,
        },
        (None, Some(last)) => match edge {
            Edge::Top => last.max.y,
            Edge::Bottom => last.min.y,
            Edge::Left => last.max.x,
            Edge::Right => last.min.x,
        },
        (None, None) => match edge {
            Edge::Top => room.min.y + half,
            Edge::Bottom => room.max.y - half,
            Edge::Left => room.min.x + half,
            Edge::Right => room.max.x - half,
        },
    };
    if edge.upright() {
        Rect::from_min_max(pos2(line - half, room.min.y), pos2(line + half, room.max.y))
    } else {
        Rect::from_min_max(pos2(room.min.x, line - half), pos2(room.max.x, line + half))
    }
}

/// Draws the diagram; answers the changes of the layout the person made on it.
pub(crate) fn layout_diagram(ui: &mut Ui, view: &LayoutDiagramView<'_>) -> Vec<ShellChange> {
    let words = view.words;
    let mut changes = Vec::new();
    // The scroll bar of the page floats over the right of its rows: the diagram stops short of it, or the bar takes
    // the clicks meant for the switches of the tiles at the right edge. Measured: the eye of the properties lay at
    // x 925..941 under a bar at 933..943, and a click on it moved the bar.
    let bar = ui.spacing().scroll;
    let beside_bar = ui.available_width() - (bar.bar_width + bar.bar_inner_margin + bar.bar_outer_margin);
    let width = beside_bar.clamp(LEAST_WIDTH, MOST_WIDTH);
    // A block of its own: claimed whole first, everything on it laid in a child bounded by it, so nothing after it can
    // stand over it. Reported behaviour: the sliders of the bar lay over the tiles of the diagram.
    let (whole, _claimed) = ui.allocate_exact_size(vec2(width, DIAGRAM_HEIGHT), Sense::hover());
    let mut block = ui.new_child(UiBuilder::new().max_rect(whole).id_salt("layout-diagram"));
    block.set_clip_rect(whole.intersect(ui.clip_rect()));
    let ui = &mut block;
    let painter = ui.painter_at(whole);
    let visuals = ui.visuals().clone();
    painter.rect_filled(whole, 4.0, visuals.extreme_bg_color);
    let menu = Rect::from_min_size(whole.min, vec2(whole.width(), MENU_BAND));
    painter.rect_filled(menu, 0.0, visuals.faint_bg_color);
    let _menu = painter.text(
        menu.left_center() + vec2(6.0, 0.0),
        Align2::LEFT_CENTER,
        glyph_words(ph::LOCK_SIMPLE, &words.say_key(key!("settings-layout-menu"))),
        FontId::proportional(TILE_TEXT),
        visuals.weak_text_color(),
    );
    let mut room = Rect::from_min_max(pos2(whole.min.x, menu.max.y), whole.max);
    for edge in EDGES {
        let strips = view.layout.strips(edge);
        let rects: Vec<Rect> = (0..strips.len()).map(|nth| strip_rect(edge, nth, room)).collect();
        for (nth, (strip, band)) in strips.iter().zip(&rects).enumerate() {
            let count = qymcad_math::single(qymcad_value::real(strip.panels.len().max(1)));
            for (place, tabs) in strip.panels.iter().enumerate() {
                let Some(key) = tabs.head() else { continue };
                let k = qymcad_math::single(qymcad_value::real(place));
                let tile = if edge.upright() {
                    Rect::from_min_size(
                        pos2(band.min.x, band.min.y + k * band.height() / count),
                        vec2(band.width(), band.height() / count),
                    )
                } else {
                    Rect::from_min_size(
                        pos2(band.min.x + k * band.width() / count, band.min.y),
                        vec2(band.width() / count, band.height()),
                    )
                }
                .shrink(2.0);
                // dropped on a panel: into its strip, before or after it; nothing joins the strip of a pinned one. The
                // zone is laid before the tile, so the eye and the handle of the tile stand over it.
                if !pinned(view.layout, key) {
                    let zone = ui.interact(tile, Id::new(("layout-tile-drop", key.0.as_str())), Sense::hover());
                    if let Some(carried) = zone.dnd_release_payload::<Carried>() {
                        let at = ui.ctx().pointer_interact_pos().unwrap_or(tile.center());
                        let after = if edge.upright() { at.y > tile.center().y } else { at.x > tile.center().x };
                        let to = Target::Into { edge, strip: nth, before: place + usize::from(after) };
                        changes.push(ShellChange::Move { key: carried.key.clone(), to });
                    }
                    if zone.dnd_hover_payload::<Carried>().is_some() {
                        painter.rect_stroke(tile, 3.0, visuals.selection.stroke, StrokeKind::Inside);
                    }
                }
                changes.extend(tile_ui(ui, view, tabs, tile));
            }
        }
        for before in 0..=strips.len() {
            let gap = seam(edge, &rects, before, room).intersect(room);
            let zone = ui.interact(gap, Id::new(("layout-seam", edge, before)), Sense::hover());
            if zone.dnd_hover_payload::<Carried>().is_some() {
                painter.rect_filled(gap, 0.0, visuals.selection.bg_fill);
            }
            if let Some(carried) = zone.dnd_release_payload::<Carried>() {
                changes.push(ShellChange::Move { key: carried.key.clone(), to: Target::NewStrip { edge, before } });
            }
        }
        room = inside_of(edge, strips.len(), room);
    }
    // the floating panels stand in the view, one under another from its top left corner
    for (nth, tabs) in view.layout.floating().iter().enumerate() {
        let at = pos2(
            room.min.x + 6.0,
            room.min.y + 6.0 + qymcad_math::single(qymcad_value::real(nth)) * (FLAT_STRIP + 4.0),
        );
        let tile = Rect::from_min_size(at, vec2((room.width() - 12.0).min(SIDE_STRIP * 1.5), FLAT_STRIP));
        changes.extend(tile_ui(ui, view, tabs, tile));
    }
    let _view = painter.text(
        room.center(),
        Align2::CENTER_CENTER,
        glyph_words(ph::LOCK_SIMPLE, &words.say_key(key!("settings-layout-view"))),
        FontId::proportional(12.0),
        visuals.weak_text_color(),
    );
    changes
}

/// Whether a place stays at its edge.
fn pinned(layout: &Layout, key: &PanelKey) -> bool {
    layout.registered(key).is_some_and(|place| place.pin() == Pin::Pinned)
}

/// Whether a place may be hidden.
fn hideable(layout: &Layout, key: &PanelKey) -> bool {
    layout.registered(key).is_some_and(|place| place.hiding() != Hiding::Refused)
}

/// A switch on a tile of the diagram.
#[derive(Clone, Copy)]
enum Switch {
    Eye,
    Over,
}

/// ONE PANEL ON THE DIAGRAM: its whole name to carry it by, its eye, at the top or the bottom its place over the view.
/// A pinned panel wears a lock and is not carried; one that neither moves nor hides is drawn as the menu is.
fn tile_ui(ui: &mut Ui, view: &LayoutDiagramView<'_>, tabs: &Tabs, tile: Rect) -> Vec<ShellChange> {
    let Some(key) = tabs.head() else { return Vec::new() };
    let Some(place) = view.layout.place_of(key) else { return Vec::new() };
    let name = tile_name(view, tabs, &place);
    let lock = if pinned(view.layout, key) { Lock::Pinned } else { Lock::Free };
    let switches = switches_of(view.layout, key, &place, lock);
    let row = SWITCH * qymcad_math::single(qymcad_value::real(switches.len()));
    let body = if place.edge.upright() {
        Rect::from_min_max(pos2(tile.min.x, tile.min.y + SWITCH), tile.max)
    } else {
        Rect::from_min_max(tile.min, pos2(tile.max.x - row, tile.max.y))
    };
    if lock == Lock::Pinned && !hideable(view.layout, key) {
        fixed_tile(ui, tile, &name);
        return Vec::new();
    }
    let carried = Id::new(("layout-tile", key.0.as_str()));
    let lift = if ui.ctx().is_being_dragged(carried) { Lift::Lifted } else { Lift::Resting };
    let at = TileAt {
        key,
        tabs,
        over: place.over,
        tile,
        body,
        row,
        name,
        seen: tile_seen(view.layout, tabs),
        lock,
        carried,
        lift,
    };
    tile_face(ui, view, &at);
    tile_switches(ui, view, &at, &switches)
}

/// Whether a tile is pinned: it wears a lock and is not carried.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lock {
    /// Pinned.
    Pinned,
    /// Free to carry.
    Free,
}

/// Whether a tile is being carried: drawn faint, its plate under the pointer.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lift {
    /// Carried.
    Lifted,
    /// Where it stands.
    Resting,
}

/// ONE TILE AS DRAWN, read once: its panel and tabs, its place over the view, its rectangles and the width of its
/// switches, its name, whether it is hidden, pinned and carried, and the id it is carried by.
struct TileAt<'a> {
    key: &'a PanelKey,
    tabs: &'a Tabs,
    over: Over,
    tile: Rect,
    body: Rect,
    row: f32,
    name: String,
    seen: Seen,
    lock: Lock,
    carried: Id,
    lift: Lift,
}

impl TileAt<'_> {
    /// Words of the page with the tile's name in them.
    fn said(&self, words: &Words, which: Key) -> String {
        words.say(&Phrase::new(which).with("name", Arg::Text(self.name.clone())))
    }
}

/// The names of a tile's tabs, a floating window marked.
fn tile_name(view: &LayoutDiagramView<'_>, tabs: &Tabs, place: &qymcad_shell::PanelPlace) -> String {
    let names: Vec<String> = tabs.keys.iter().map(|key| (view.names)(key)).collect();
    let name = names.join(", ");
    if place.float.is_some() { format!("{}  {name}", ph::APP_WINDOW) } else { name }
}

/// Hidden when every tab of the tile is.
fn tile_seen(layout: &Layout, tabs: &Tabs) -> Seen {
    let hidden = tabs.keys.iter().all(|key| layout.place_of(key).is_none_or(|place| place.seen == Seen::Hidden));
    if hidden { Seen::Hidden } else { Seen::Shown }
}

/// The switches a tile wears: the eye where it may hide, the place over the view at the top or the bottom of one
/// docked and free.
fn switches_of(layout: &Layout, key: &PanelKey, place: &qymcad_shell::PanelPlace, lock: Lock) -> Vec<Switch> {
    let mut switches = Vec::new();
    if hideable(layout, key) {
        switches.push(Switch::Eye);
    }
    if !place.edge.upright() && lock == Lock::Free && place.float.is_none() {
        switches.push(Switch::Over);
    }
    switches
}

/// A panel that neither moves nor hides, drawn as the menu is.
fn fixed_tile(ui: &Ui, tile: Rect, name: &str) {
    let visuals = ui.visuals();
    ui.painter().rect_filled(tile, 0.0, visuals.faint_bg_color);
    let _band = ui.painter().text(
        tile.left_center() + vec2(6.0, 0.0),
        Align2::LEFT_CENTER,
        format!("{}  {name}", ph::LOCK_SIMPLE),
        FontId::proportional(TILE_TEXT),
        visuals.weak_text_color(),
    );
}

/// The face of a tile: its ground, its name, its handle to carry it (a pinned one says so under the pointer), its
/// plate while carried.
fn tile_face(ui: &mut Ui, view: &LayoutDiagramView<'_>, at: &TileAt<'_>) {
    let visuals = ui.visuals().clone();
    let hidden = at.seen == Seen::Hidden;
    let fill =
        if hidden || at.lift == Lift::Lifted { visuals.faint_bg_color } else { visuals.widgets.inactive.weak_bg_fill };
    ui.painter().rect_filled(at.tile, 3.0, fill);
    let text = if at.lock == Lock::Pinned { format!("{} {}", ph::LOCK_SIMPLE, at.name) } else { at.name.clone() };
    let shown = RichText::new(text).size(TILE_TEXT);
    let label = egui::Label::new(if hidden { shown.weak() } else { shown }).wrap().selectable(false);
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(at.body.shrink(3.0))
            .layout(egui::Layout::left_to_right(egui::Align::Center))
            .id(Id::new(("tile-name", at.key.0.as_str()))),
    );
    let _name = child.add(label);
    if at.lock == Lock::Pinned {
        let pinned = at.said(view.words, key!("settings-layout-pinned"));
        let _pinned = ui.interact(at.body, at.carried, Sense::hover()).on_hover_text(pinned);
    } else {
        let mut handle =
            ui.new_child(UiBuilder::new().max_rect(at.body).id(Id::new(("tile-handle", at.key.0.as_str()))));
        let payload = Carried { key: at.key.clone() };
        let body = at.body;
        let dragged = handle.dnd_drag_source(at.carried, payload, |ui| ui.allocate_space(body.size()));
        let _hint = dragged.response.on_hover_text(&at.name);
    }
    if at.lift == Lift::Lifted {
        carried_plate(ui.ctx(), &at.name);
    }
}

/// The switches of a tile, at its top right, and what their clicks change.
fn tile_switches(ui: &mut Ui, view: &LayoutDiagramView<'_>, at: &TileAt<'_>, switches: &[Switch]) -> Vec<ShellChange> {
    let mut changes = Vec::new();
    for (nth, switch) in switches.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(at.tile.max.x - at.row + qymcad_math::single(qymcad_value::real(nth)) * SWITCH, at.tile.min.y + 1.0),
            vec2(SWITCH, SWITCH),
        );
        match switch {
            Switch::Eye => changes.extend(eye(ui, view, at, rect)),
            Switch::Over => changes.extend(over_switch(ui, view, at, rect)),
        }
    }
    changes
}

/// The eye of a tile: shows or hides every tab of it that may hide.
fn eye(ui: &mut Ui, view: &LayoutDiagramView<'_>, at: &TileAt<'_>, rect: Rect) -> Vec<ShellChange> {
    let hidden = at.seen == Seen::Hidden;
    let glyph = if hidden { ph::EYE_SLASH } else { ph::EYE };
    let hint = if hidden { key!("settings-layout-show") } else { key!("settings-layout-hide") };
    let eye = ui.put(rect, egui::Button::new(glyph).small().frame(false));
    if !eye.on_hover_text(at.said(view.words, hint)).clicked() {
        return Vec::new();
    }
    let seen = if hidden { Seen::Shown } else { Seen::Hidden };
    at.tabs
        .keys
        .iter()
        .filter(|key| hideable(view.layout, key))
        .map(|key| ShellChange::Seen { key: key.clone(), seen })
        .collect()
}

/// The place of a tile over the view, switched.
fn over_switch(ui: &mut Ui, view: &LayoutDiagramView<'_>, at: &TileAt<'_>, rect: Rect) -> Option<ShellChange> {
    let on = at.over == Over::Over;
    let hint = if on { key!("settings-layout-beside") } else { key!("settings-layout-over") };
    let button = egui::Button::new(ph::STACK_SIMPLE).small().frame(false).selected(on);
    let over = ui.put(rect, button);
    if !over.on_hover_text(at.said(view.words, hint)).clicked() {
        return None;
    }
    let over = if on { Over::Beside } else { Over::Over };
    Some(ShellChange::Over { key: at.key.clone(), over })
}

/// The widest the plate of a carried panel is, points.
const PLATE_WIDTH: f32 = 160.0;
/// How far the plate stands from the pointer, points.
const PLATE_OFFSET: f32 = 12.0;

/// THE PANEL IN HAND while it is carried: a small solid plate under the pointer with its name, kept inside the window.
/// Reported behaviour: a see-through copy of the long tile was carried, its words running out of the window.
fn carried_plate(ctx: &egui::Context, name: &str) {
    let Some(at) = ctx.pointer_interact_pos() else { return };
    let screen = ctx.content_rect();
    let pos = Pos2 {
        x: (at.x + PLATE_OFFSET).min(screen.max.x - PLATE_WIDTH - 20.0).max(screen.min.x),
        y: (at.y + PLATE_OFFSET).min(screen.max.y - 30.0).max(screen.min.y),
    };
    let _plate = egui::Area::new(Id::new("layout-carried"))
        .order(egui::Order::Tooltip)
        .fixed_pos(pos)
        .interactable(false)
        .show(ctx, |ui| {
            let frame = egui::Frame::popup(ui.style()).fill(ui.visuals().widgets.active.bg_fill.to_opaque());
            let _shown = frame.show(ui, |ui| {
                ui.set_max_width(PLATE_WIDTH);
                let strong = ui.visuals().strong_text_color();
                ui.add(egui::Label::new(RichText::new(name).size(TILE_TEXT).color(strong)).wrap());
            });
        });
}
