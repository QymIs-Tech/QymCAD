//! THE LAYOUT EDITED BY HAND. While the layout is open to change ([`crate::LayoutMode::Editing`]) every movable panel
//! that is shown, and the view in the middle, are drawn by a dock (`egui_dock`): each panel carries a tab that is
//! dragged near an edge of another container (a strip of its own there), into its middle (a tab of it) or between the
//! two (a window of its own); the borders between containers are dragged. The menu and the pinned panels stand at
//! their edges as usual. What fills a tab is the same `fill` of the panel as in the fixed layout.
//!
//! ONE LAYOUT. The dock is built from the shell's [`Layout`] and what the person did to it is read back as the places
//! it now shows, sent as one [`ShellChange::Restore`] among the frame's requests: the window and the diagram of the
//! settings draw that one value, and the program keeps it as it keeps any change of the layout. The dock is kept
//! between frames and built again only when the layout differs from what it last showed (a change on the diagram, the
//! default layout put back, a panel coming or going). A dock the layout cannot say - the view dragged into a window or
//! sharing its container with a panel - is not read back; the next frame builds it again from the layout.

use std::collections::{BTreeMap, BTreeSet};

use egui::{Id, Rect, Ui, WidgetText};
use egui_dock::{DockArea, DockState, Node, NodeIndex, OverlayType, Split, Style, Surface, TabViewer};
use qymcad_settings::PanelKey;

use crate::ask::{ShellAsk, ShellRequest};
use crate::draw::{Drawer, Placed};
use crate::layout::{EDGE_ORDER, EdgeStrip, Layout, PanelPlace, ShellChange};
use crate::place::{Edge, Over, Pin, Seen, Size};
use crate::saved::SavedLayout;

/// The thickness of a strip at a side whose panels say none: what the fixed window gives such a strip.
const SIDE: f32 = 240.0;

/// The thickness of a strip at the top or the bottom whose panels say none: a row of a bar.
const FLAT: f32 = 48.0;

/// The height of the dock's row of tabs over each container, points (`egui_dock`'s own): a strip at the top or the
/// bottom is that much thicker in the dock, so its panel keeps its height.
const TAB_ROW: f32 = 24.0;

/// The least share of its room either side of a split starts with, so no container starts squeezed to nothing.
const LEAST_SHARE: f32 = 0.1;

/// The least length a panel along a strip starts with, points.
const LEAST_ALONG: f32 = 40.0;

/// The least the view keeps across, points, when the strips around it are thicker than the window: the strips of that
/// axis shrink in one proportion until it does. A window 1000 wide holding a tree of 260, properties of 290 and a bar
/// at the side of 210 left the view 30 and laid the panels over one another past the edge.
const LEAST_VIEW: f32 = 200.0;

/// A fraction of a split moved by less than this is the toolkit's rounding, not a border the person dragged.
const MOVED: f32 = 1.0e-4;

/// THE DOCK KEPT between frames: its state, and the places of its panels it last showed, as built or as read back.
#[derive(Debug)]
pub(crate) struct Docked {
    state: DockState<PanelKey>,
    shown: BTreeMap<PanelKey, PanelPlace>,
}

/// One container read back from the dock: its panels, the first the one the others stand with, and its rectangle.
struct Container {
    keys: Vec<PanelKey>,
    rect: Rect,
    /// Whether a border along the strip next to it was dragged this frame.
    along_dragged: bool,
}

/// What the reading of the dock compares with.
struct Reading<'r> {
    layout: &'r Layout,
    /// The places the dock showed before this frame.
    before: &'r BTreeMap<PanelKey, PanelPlace>,
    /// The splits of the main surface whose border was dragged this frame.
    dragged: &'r BTreeSet<usize>,
    /// Where the toolkit laid the windows of the dock.
    ctx: &'r egui::Context,
}

impl<A: ShellAsk> Drawer<'_, A> {
    /// THE DOCK in the room of the middle: built from the layout when that differs from what it last showed, drawn,
    /// and what the person did read back into one change of the layout.
    pub(crate) fn dock(&mut self, centre: &PanelKey, ui: &mut Ui) {
        let keys: Vec<PanelKey> = self.layout.movable().into_iter().filter(|key| self.in_dock(key)).cloned().collect();
        let now: BTreeMap<PanelKey, PanelPlace> =
            keys.iter().filter_map(|key| Some((key.clone(), self.layout.place_of(key)?))).collect();
        let mut docked = match self.record.dock.take() {
            Some(docked) if docked.shown == now => docked,
            _ => Docked { state: build(self.layout, &keys, centre, ui), shown: now },
        };
        let before = fractions(&docked.state);
        let edges: BTreeMap<PanelKey, Edge> =
            docked.shown.iter().map(|(key, place)| (key.clone(), place.edge)).collect();
        let mut style = Style::from_egui(ui.style());
        style.overlay.overlay_type = OverlayType::HighlightedAreas;
        // the dock's own least room beside a border is 175 points: a bar of one row is thinner, and the dock would
        // widen it at the first frame
        style.separator.extra = LEAST_ALONG;
        let mut viewer = Viewer { drawer: self, centre, edges: &edges };
        DockArea::new(&mut docked.state)
            .id(Id::new("shell-dock"))
            .style(style)
            .show_close_buttons(false)
            .show_add_buttons(false)
            .tab_context_menus(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_secondary_button_hint(false)
            .secondary_button_context_menu(false)
            .show_inside(ui, &mut viewer);
        // a border moves under the hand only while the button is held or let go
        let held = ui.input(|input| input.pointer.primary_down() || input.pointer.primary_released());
        let dragged = if held { dragged_splits(&before, &docked.state) } else { BTreeSet::new() };
        let reading = Reading { layout: self.layout, before: &docked.shown, dragged: &dragged, ctx: ui.ctx() };
        match read_back(&docked.state, centre, &reading) {
            Read::Places(places) if places != docked.shown => {
                let mut all = self.layout.saved().places().clone();
                all.extend(places.clone());
                let change = ShellChange::Restore(SavedLayout::from_places(all));
                self.asks.push(A::from(ShellRequest::Layout(change)));
                docked.shown = places;
                self.record.dock = Some(docked);
            }
            Read::Places(_) | Read::NotYet => self.record.dock = Some(docked),
            Read::Unsaid => self.record.dock = None,
        }
    }

    /// Is the panel in the dock: shown and wanted this frame? A hidden panel keeps its place until it is shown again.
    fn in_dock(&self, key: &PanelKey) -> bool {
        self.layout.place_of(key).is_some_and(|place| place.seen != Seen::Hidden) && self.live(key)
    }
}

/// WHAT FILLS THE DOCK: the panels' own drawing under the names the program gives them.
struct Viewer<'v, 's, A> {
    drawer: &'v mut Drawer<'s, A>,
    centre: &'v PanelKey,
    edges: &'v BTreeMap<PanelKey, Edge>,
}

impl<A: ShellAsk> TabViewer for Viewer<'_, '_, A> {
    type Tab = PanelKey;

    fn title(&mut self, tab: &mut PanelKey) -> WidgetText {
        (self.drawer.titles)(tab).into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut PanelKey) {
        let placed = if tab == self.centre {
            Placed::Centre { clear: ui.max_rect() }
        } else {
            Placed::Edge(self.edges.get(tab).copied().unwrap_or(Edge::Left))
        };
        self.drawer.record.note(tab, ui.max_rect());
        self.drawer.fill(tab, ui, placed);
    }

    fn id(&mut self, tab: &mut PanelKey) -> Id {
        Id::new("shell-dock-tab").with(&*tab)
    }

    /// The tab is named for the reader of the screen as it is written, so a person who cannot see it finds it too.
    fn on_tab_button(&mut self, tab: &mut PanelKey, response: &egui::Response) {
        let title = (self.drawer.titles)(tab);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
    }

    fn is_closeable(&self, _tab: &PanelKey) -> bool {
        false
    }

    fn closeable(&mut self, _tab: &mut PanelKey) -> bool {
        false
    }

    fn allowed_in_windows(&self, tab: &mut PanelKey) -> bool {
        tab != self.centre
    }

    fn clear_background(&self, tab: &PanelKey) -> bool {
        tab != self.centre
    }

    fn scroll_bars(&self, _tab: &PanelKey) -> [bool; 2] {
        [false, false]
    }
}

/// THE DOCK OF THE LAYOUT: the view in the middle; the strips of the top, the bottom, the left and the right around
/// it, outermost first, each container split along its strip; the floating panels in windows of their own.
fn build(layout: &Layout, keys: &[PanelKey], centre: &PanelKey, ui: &Ui) -> DockState<PanelKey> {
    let area = ui.max_rect();
    let mut state = DockState::new(vec![centre.clone()]);
    let docked = |key: &&PanelKey| keys.contains(key);
    let strips: Vec<StripShown> = layout
        .strips_from_outside()
        .into_iter()
        .filter_map(|EdgeStrip { edge, strip, .. }| {
            let containers: Vec<Vec<PanelKey>> = strip
                .panels
                .iter()
                .map(|tabs| tabs.keys.iter().filter(docked).cloned().collect::<Vec<PanelKey>>())
                .filter(|keys| !keys.is_empty())
                .collect();
            (!containers.is_empty()).then(|| StripShown {
                edge,
                thick: thickness(layout, &containers, edge),
                containers,
            })
        })
        .collect();
    let fits = Fits::of(&strips, area);
    let mut inner = NodeIndex::root();
    let mut room = area;
    for StripShown { edge, containers, thick } in &strips {
        let edge = *edge;
        // a strip is shown only with a container: the first opens its split
        let Some(first) = containers.first() else { continue };
        let extent = across(room, edge).max(1.0);
        let thick = thick * fits.of_edge(edge);
        let share = (thick / extent).clamp(LEAST_SHARE, 1.0 - LEAST_SHARE);
        let [old, new] = state.main_surface_mut().split_tabs(inner, split_towards(edge), 0.5, first.clone());
        let outer_first = matches!(edge, Edge::Top | Edge::Left);
        set_fraction(&mut state, inner, if outer_first { share } else { 1.0 - share });
        lay_along(&mut state, new, containers, &Along { layout, edge, length: along(room, edge) });
        room = inside(room, edge, share * extent);
        inner = old;
    }
    for tabs in layout.floating() {
        let shown: Vec<PanelKey> = tabs.keys.iter().filter(docked).cloned().collect();
        let window = tabs.head().and_then(|head| layout.place_of(head)).and_then(|place| place.float);
        let (false, Some(window)) = (shown.is_empty(), window) else { continue };
        let surface = state.add_window(shown);
        if let Some(window_state) = state.get_window_state_mut(surface) {
            let inner = inner_of(window, ui.style());
            let _placed = window_state.set_position(window.min).set_size(inner.size());
        }
    }
    state
}

/// A strip with a panel shown: its edge, its containers - one at least - and the thickness they ask for.
struct StripShown {
    edge: Edge,
    containers: Vec<Vec<PanelKey>>,
    thick: f32,
}

/// How much the strips of each axis keep of the thickness they ask for, so the view keeps [`LEAST_VIEW`] across: 1
/// where they fit.
#[derive(Clone, Copy)]
struct Fits {
    /// The strips at the left and the right.
    upright: f32,
    /// The strips at the top and the bottom.
    flat: f32,
}

impl Fits {
    fn of(strips: &[StripShown], area: Rect) -> Fits {
        // the strips standing along the axis of `side`, against the room across it
        let fit = |side: Edge| {
            let asked: f32 = strips.iter().filter(|s| s.edge.upright() == side.upright()).map(|s| s.thick).sum();
            let left = (across(area, side) - LEAST_VIEW).max(0.0);
            if asked > left && asked > 0.0 { left / asked } else { 1.0 }
        };
        Fits { upright: fit(Edge::Left), flat: fit(Edge::Top) }
    }

    /// The share of its thickness a strip at `edge` keeps.
    fn of_edge(self, edge: Edge) -> f32 {
        if edge.upright() { self.upright } else { self.flat }
    }
}

/// What the containers of one strip are laid along.
struct Along<'a> {
    layout: &'a Layout,
    edge: Edge,
    length: f32,
}

/// THE CONTAINERS OF A STRIP one after another along it: the first in `node`, each next one split off the one before,
/// a length the person dragged kept and the rest shared out.
fn lay_along(state: &mut DockState<PanelKey>, node: NodeIndex, containers: &[Vec<PanelKey>], along: &Along<'_>) {
    let kept: Vec<Option<f32>> = containers
        .iter()
        .map(|keys| keys.first().and_then(|head| along.layout.place_of(head)).and_then(|place| place.along))
        .collect();
    let taken: f32 = kept.iter().flatten().sum();
    let free = kept.iter().filter(|kept| kept.is_none()).count();
    let each = if free == 0 {
        0.0
    } else {
        ((along.length - taken) / qymcad_math::single(qymcad_value::real(free))).max(LEAST_ALONG)
    };
    let lengths: Vec<f32> = kept.iter().map(|kept| kept.unwrap_or(each).max(LEAST_ALONG)).collect();
    let mut at = node;
    for (index, keys) in containers.iter().enumerate().skip(1) {
        let rest: f32 = lengths.iter().skip(index - 1).sum();
        let share = lengths.get(index - 1).map_or(0.5, |length| (length / rest.max(1.0)).clamp(LEAST_SHARE, 1.0));
        let split = if along.edge.upright() { Split::Below } else { Split::Right };
        let [_, new] = state.main_surface_mut().split_tabs(at, split, 0.5, keys.clone());
        set_fraction(state, at, share.min(1.0 - LEAST_SHARE));
        at = new;
    }
}

/// The split that puts a new container at `edge` of the old one.
fn split_towards(edge: Edge) -> Split {
    match edge {
        Edge::Top => Split::Above,
        Edge::Bottom => Split::Below,
        Edge::Left => Split::Left,
        Edge::Right => Split::Right,
    }
}

/// Set the share of the first (left or top) side of a split of the main surface.
fn set_fraction(state: &mut DockState<PanelKey>, node: NodeIndex, share: f32) {
    if let Node::Horizontal(split) | Node::Vertical(split) = &mut state.main_surface_mut()[node] {
        split.fraction = share;
    }
}

/// THE THICKNESS A STRIP STARTS WITH: what the person dragged it to, else what its panels registered or their content
/// takes, else the fixed window's own; a strip at the top or the bottom adds the row of tabs.
fn thickness(layout: &Layout, containers: &[Vec<PanelKey>], edge: Edge) -> f32 {
    let keys = || containers.iter().flatten();
    let kept = keys().filter(|key| layout.keeps_across(key)).find_map(|key| layout.place_of(key)?.across);
    let registered = keys()
        .filter_map(|key| layout.registered(key))
        .filter_map(|place| match place.size {
            Size::Fixed { across } | Size::Resizable { start: across } => Some(across),
            Size::Natural => place.content.map(|content| if edge.upright() { content.side } else { content.flat }),
        })
        .reduce(f32::max);
    let thick = kept.or(registered).unwrap_or(if edge.upright() { SIDE } else { FLAT });
    if edge.upright() { thick } else { thick + TAB_ROW }
}

/// The room across an edge.
fn across(room: Rect, edge: Edge) -> f32 {
    if edge.upright() { room.width() } else { room.height() }
}

/// The room along an edge.
fn along(room: Rect, edge: Edge) -> f32 {
    if edge.upright() { room.height() } else { room.width() }
}

/// What is left of `room` inside a strip of `thick` at `edge`.
fn inside(room: Rect, edge: Edge, thick: f32) -> Rect {
    match edge {
        Edge::Top => Rect::from_min_max(egui::pos2(room.min.x, room.min.y + thick), room.max),
        Edge::Bottom => Rect::from_min_max(room.min, egui::pos2(room.max.x, room.max.y - thick)),
        Edge::Left => Rect::from_min_max(egui::pos2(room.min.x + thick, room.min.y), room.max),
        Edge::Right => Rect::from_min_max(room.min, egui::pos2(room.max.x - thick, room.max.y)),
    }
}

/// A split of the dock and the share of its first side.
#[derive(Clone, Copy, PartialEq)]
struct Share {
    surface: usize,
    node: usize,
    fraction: f32,
}

/// The share of every split of the dock.
fn fractions(state: &DockState<PanelKey>) -> Vec<Share> {
    let mut out = Vec::new();
    for (surface, held) in state.iter_surfaces_indexed() {
        let (Surface::Main(nodes) | Surface::Window(nodes, _)) = held else { continue };
        for (node, at) in nodes.iter().enumerate() {
            if let Node::Horizontal(split) | Node::Vertical(split) = at {
                out.push(Share { surface: surface.0, node, fraction: split.fraction });
            }
        }
    }
    out
}

/// THE SPLITS OF THE MAIN SURFACE WHOSE BORDER WAS DRAGGED: the same splits before and after, a share moved. A dock
/// whose splits changed was rearranged, not resized.
fn dragged_splits(before: &[Share], state: &DockState<PanelKey>) -> BTreeSet<usize> {
    let after = fractions(state);
    let same = before.len() == after.len()
        && before.iter().zip(&after).all(|(was, now)| was.surface == now.surface && was.node == now.node);
    if !same {
        return BTreeSet::new();
    }
    before
        .iter()
        .zip(&after)
        .filter(|(was, now)| now.surface == 0 && (was.fraction - now.fraction).abs() > MOVED)
        .map(|(_, now)| now.node)
        .collect()
}

/// What the dock says of the layout after a frame.
enum Read {
    /// The places it shows.
    Places(BTreeMap<PanelKey, PanelPlace>),
    /// Not yet: a window let go this frame is drawn first in the next, and has no place before.
    NotYet,
    /// Nothing the layout can say: the view in a window, or in a container with a panel.
    Unsaid,
}

/// THE PLACES THE DOCK SHOWS. The splits on the way from the root to the view are the strips, outermost first: the side
/// of each split away from the view is the edge, and the containers in it stand along the strip. A window is a floating
/// panel with the others of it as its tabs.
fn read_back(state: &DockState<PanelKey>, centre: &PanelKey, reading: &Reading<'_>) -> Read {
    let nodes = state.main_surface();
    let Some((view, _)) = nodes.find_tab(centre) else { return Read::Unsaid };
    if nodes[view].tabs_count() != 1 {
        return Read::Unsaid;
    }
    let Some(out) = docked_places(state, reading, view) else { return Read::Unsaid };
    windows_read(state, reading, out)
}

/// One step of the path from the root of the dock to the view: a split and its side toward the view.
#[derive(Clone, Copy)]
struct Turn {
    parent: NodeIndex,
    toward: NodeIndex,
}

/// The splits from the root of the dock to `view`, outermost first.
fn path_from_root(view: NodeIndex) -> Vec<Turn> {
    let mut path = Vec::new();
    let mut node = view;
    while let Some(parent) = node.parent() {
        path.push(Turn { parent, toward: node });
        node = parent;
    }
    path.reverse();
    path
}

/// The side of a split away from the view and the edge it stands at; `None` for a leaf or an empty node.
fn away_of(state: &DockState<PanelKey>, turn: Turn) -> Option<Away> {
    let nodes = state.main_surface();
    let Turn { parent, toward } = turn;
    let node = if toward == parent.left() { parent.right() } else { parent.left() };
    let first = node == parent.left();
    let edge = match &nodes[parent] {
        Node::Horizontal(_) if first => Edge::Left,
        Node::Horizontal(_) => Edge::Right,
        Node::Vertical(_) if first => Edge::Top,
        Node::Vertical(_) => Edge::Bottom,
        Node::Leaf(_) | Node::Empty => return None,
    };
    Some(Away { node, edge })
}

/// The side of a split away from the view, and the edge it stands at.
#[derive(Clone, Copy)]
struct Away {
    node: NodeIndex,
    edge: Edge,
}

/// Whether the border across a strip was dragged this frame.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Drag {
    /// It was.
    Dragged,
    /// It was not.
    Still,
}

/// A strip being read: its edge, its number at the edge and its depth from the root, whether its border across was
/// dragged, and the panels in it.
struct InStrip<'a> {
    edge: Edge,
    number: u32,
    depth: u32,
    across: Drag,
    mates: BTreeSet<&'a PanelKey>,
}

/// The places of the docked panels, strip by strip from the root inward: a strip split off nearer the root stands
/// further out; `None` where the layout of the dock cannot say.
fn docked_places(
    state: &DockState<PanelKey>,
    reading: &Reading<'_>,
    view: NodeIndex,
) -> Option<BTreeMap<PanelKey, PanelPlace>> {
    let mut next = EDGE_ORDER.map(|edge| first_strip(reading.layout, edge));
    let mut out = BTreeMap::new();
    let mut depth: u32 = 0;
    for turn in path_from_root(view) {
        let away = away_of(state, turn)?;
        let across = if reading.dragged.contains(&turn.parent.0) { Drag::Dragged } else { Drag::Still };
        let slot = EDGE_ORDER.iter().position(|laid| *laid == away.edge).unwrap_or(0);
        for strip in strips_of(state, away.node, away.edge, reading.dragged) {
            let mates: BTreeSet<&PanelKey> = strip.iter().flat_map(|container| container.keys.iter()).collect();
            let in_strip = InStrip { edge: away.edge, number: next[slot], depth, across, mates };
            depth = depth.saturating_add(1);
            next[slot] = in_strip.number.saturating_add(1);
            strip_places(reading, &in_strip, &strip, &mut out);
        }
    }
    Some(out)
}

/// The places of the panels of one strip, each container in its order along it, its tabs after its head.
fn strip_places(
    reading: &Reading<'_>,
    strip: &InStrip<'_>,
    containers: &[Container],
    out: &mut BTreeMap<PanelKey, PanelPlace>,
) {
    for (order, container) in containers.iter().enumerate() {
        let Some(head) = container.keys.first() else { continue };
        for (rank, key) in container.keys.iter().enumerate() {
            let at = KeyAt { key, head, order, rank };
            let _kept = out.insert(key.clone(), placed(reading, strip, container, &at).normalised());
        }
    }
}

/// A key of a container: itself, the container's head, the container's order along the strip and the key's rank
/// among its tabs.
struct KeyAt<'k> {
    key: &'k PanelKey,
    head: &'k PanelKey,
    order: usize,
    rank: usize,
}

/// The place of one key of a container: its thickness across as dragged or carried from before, its length along as
/// dragged or carried, over the view as it stood at this edge.
fn placed(reading: &Reading<'_>, strip: &InStrip<'_>, container: &Container, at: &KeyAt<'_>) -> PanelPlace {
    let KeyAt { key, head, order, rank } = *at;
    let edge = strip.edge;
    let was = reading.before.get(key);
    let carried = was.filter(|was| was.edge == edge && mates_of(reading.before, was) == strip.mates);
    let across = if !reading.layout.keeps_across(key) {
        None
    } else if strip.across == Drag::Dragged {
        Some(across(container.rect, edge).round())
    } else {
        carried.and_then(|was| was.across)
    };
    let along = if container.along_dragged {
        Some(along(container.rect, edge).round())
    } else {
        carried.and_then(|was| was.along)
    };
    let over = was.filter(|was| was.edge == edge).map_or(Over::Beside, |was| was.over);
    PanelPlace {
        edge,
        strip: strip.number,
        order: qymcad_value::count32(if rank == 0 { order } else { rank }),
        across,
        along,
        seen: Seen::Shown,
        over,
        tab: (rank > 0).then(|| head.clone()),
        float: None,
        depth: Some(strip.depth),
    }
}

/// The windows of the dock read where the toolkit laid them, added to the places docked; not yet for a window the
/// toolkit has not laid this frame.
fn windows_read(state: &DockState<PanelKey>, reading: &Reading<'_>, mut out: BTreeMap<PanelKey, PanelPlace>) -> Read {
    for (surface, held) in state.iter_surfaces_indexed() {
        let Surface::Window(nodes, _) = held else { continue };
        let keys: Vec<PanelKey> = nodes.iter().filter_map(Node::tabs).flatten().cloned().collect();
        let Some(head) = keys.first() else { continue };
        // `egui_dock` 0.20.1 never writes the rectangle of its window state: the window is read where the toolkit laid
        // it, under the id the dock gives it
        let laid = reading.ctx.memory(|memory| memory.area_rect(Id::new(format!("window {surface:?}"))));
        let Some(shown) = laid.filter(|shown| shown.is_finite() && shown.is_positive()) else { return Read::NotYet };
        let rect = whole(shown);
        for (rank, key) in keys.iter().enumerate() {
            let Some(own) = reading.before.get(key).cloned().or_else(|| reading.layout.place_of(key)) else {
                return Read::Unsaid;
            };
            let place = if rank == 0 {
                PanelPlace { tab: None, float: Some(rect), seen: Seen::Shown, ..own }
            } else {
                let order = qymcad_value::count32(rank);
                PanelPlace { tab: Some(head.clone()), float: None, seen: Seen::Shown, order, ..own }
            };
            let _kept = out.insert(key.clone(), place);
        }
    }
    Read::Places(out)
}

/// The panels that stood in one strip with a place before this frame.
fn mates_of<'p>(before: &'p BTreeMap<PanelKey, PanelPlace>, place: &PanelPlace) -> BTreeSet<&'p PanelKey> {
    before
        .iter()
        .filter(|(_, other)| other.edge == place.edge && other.strip == place.strip && other.float.is_none())
        .map(|(key, _)| key)
        .collect()
}

/// THE FIRST STRIP NUMBER the dock's strips take at an edge: past the strips of the pinned panels there, which stay
/// outermost as the dock draws them.
fn first_strip(layout: &Layout, edge: Edge) -> u32 {
    layout
        .at_edges()
        .into_iter()
        .filter(|key| layout.registered(key).is_some_and(|place| place.pin() == Pin::Pinned))
        .filter_map(|key| layout.place_of(key))
        .filter(|place| place.edge == edge)
        .map(|place| place.strip.saturating_add(1))
        .max()
        .unwrap_or(0)
}

/// THE STRIPS IN ONE SIDE OF A SPLIT at `edge`, outermost first, each with its containers along it. A split across the
/// edge holds two strips (or more), the one nearer the edge first; a split along it holds the containers of one strip.
fn strips_of(
    state: &DockState<PanelKey>,
    node: NodeIndex,
    edge: Edge,
    dragged: &BTreeSet<usize>,
) -> Vec<Vec<Container>> {
    let nodes = state.main_surface();
    match &nodes[node] {
        Node::Leaf(leaf) => vec![vec![Container { keys: leaf.tabs.clone(), rect: leaf.rect, along_dragged: false }]],
        Node::Horizontal(_) | Node::Vertical(_) => {
            let across_split = matches!(nodes[node], Node::Horizontal(_)) == edge.upright();
            let (first, second) = (node.left(), node.right());
            if across_split {
                let near_first = matches!(edge, Edge::Left | Edge::Top);
                let (outer, inner) = if near_first { (first, second) } else { (second, first) };
                let mut strips = strips_of(state, outer, edge, dragged);
                strips.extend(strips_of(state, inner, edge, dragged));
                strips
            } else {
                let mut before: Vec<Container> = strips_of(state, first, edge, dragged).into_iter().flatten().collect();
                if dragged.contains(&node.0) {
                    for container in &mut before {
                        container.along_dragged = true;
                    }
                }
                before.extend(strips_of(state, second, edge, dragged).into_iter().flatten());
                vec![before]
            }
        }
        Node::Empty => Vec::new(),
    }
}

/// A rectangle in whole points: a window is placed by the point, and a fraction kept would write the layout again at
/// every frame the toolkit rounds it another way.
fn whole(rect: Rect) -> Rect {
    Rect::from_min_size(rect.min.round(), rect.size().round())
}

/// THE ROOM INSIDE A WINDOW whose outer rectangle is `window`: the toolkit sizes a window by what is inside its frame,
/// and the layout keeps the window as the person sees it.
pub(crate) fn inner_of(window: Rect, style: &egui::Style) -> Rect {
    let margin = egui::Frame::window(style).total_margin();
    Rect::from_min_max(window.min + margin.left_top(), window.max - margin.right_bottom())
}
