//! THE SHELL DRAWN: the menu, the strips of each edge as the toolkit's panels, the panels of a strip one after another
//! with a border that is dragged, the middle, and the panels standing over the view.
//!
//! What the drawing must remember from one frame to the next - where each panel stood, the length its content took,
//! the panels laid over the view - is kept in the shell's [`Record`], never in the toolkit's memory, so it belongs to
//! the one shell and to the frame that drew it. A drag of a border becomes a [`ShellChange`] among the frame's
//! requests, applied after drawing like every other.
//!
//! A panel with panels standing as its tabs is drawn with a row of their names over it and the one chosen under it; a
//! floating panel in a window of its own over the program, where the person left it. While the layout is edited by
//! hand ([`LayoutMode::Editing`]) the movable panels and the view are drawn by the dock ([`crate::dock`]) and only the
//! pinned panels stand at their edges as usual.

use std::collections::BTreeMap;

use egui::{Id, Rect, Ui, UiBuilder, UiStackInfo};
use qymcad_settings::PanelKey;

use crate::ask::{ShellAsk, ShellRequest};
use crate::contribution::{Content, Live, PanelView};
use crate::dock::Docked;
use crate::layout::{EdgeStrip, Layout, LayoutMode, Resize, ShellChange, Tabs};
use crate::place::{Edge, FrameKind, Over, Pin, Place, Seen, Separator, Size, Slot};
use crate::shell::{CardEntry, Filled, Shell};

/// The gap between two panels of one strip; the border is dragged in it.
const GAP: f32 = 7.0;

/// THE THICKNESS OF A STRIP AT A SIDE when none of its panels says one: a bar made for the top, put at a side, is as
/// wide as its row of fields otherwise, and the view is squeezed to nothing.
const SIDE: f32 = 240.0;

/// The least length a panel of a strip is squeezed to, so that a border dragged too far still leaves it a handle.
const LEAST: f32 = 40.0;

/// HALF A POINT: a difference of sizes below it is the toolkit's rounding, not a size anybody chose. A strip whose
/// width differs from the asked one by less is not a dragged border (keeping it would write a record of a layout
/// nobody changed), and room over by less is not taken from any panel.
const HAIR: f32 = 0.5;

/// The tag on a panel's `Ui` that names the edge it stands at.
const EDGE_TAG: &str = "qymcad-shell-edge";

/// The tag on the middle's `Ui` that holds the view clear of the panels laid over it.
const CLEAR_TAG: &str = "qymcad-shell-clear-view";

/// THE EDGE THE PANEL DRAWING INTO `ui` STANDS AT, so that a bar lays itself out in a row or a column; `None` in the
/// menu, the middle and outside the shell.
#[must_use]
pub fn edge_of(ui: &Ui) -> Option<Edge> {
    ui.stack().iter().find_map(|frame| frame.tags().get_downcast::<Edge>(EDGE_TAG).copied())
}

/// THE VIEW CLEAR OF WHAT LIES OVER IT, for the panel of the middle: its rect less the panels the last frame laid over
/// it at its edges - a bar at the top takes the top off, one at the right the right side. What is drawn in a corner of
/// the view (the cube of the view) stands there and not under a bar seen through. `None` outside the middle.
#[must_use]
pub fn clear_view_of(ui: &Ui) -> Option<Rect> {
    ui.stack().iter().find_map(|frame| frame.tags().get_downcast::<Rect>(CLEAR_TAG).copied())
}

/// A panel drawn in a strip over the view, and the edge of the strip.
#[derive(Clone, Debug)]
pub(crate) struct DrawnOver {
    pub(crate) key: PanelKey,
    pub(crate) edge: Edge,
}

/// A panel laid over the view at one of its edges, as a frame laid it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LaidOver {
    pub(crate) edge: Edge,
    pub(crate) rect: Rect,
}

/// WHAT THE DRAWING REMEMBERS between frames.
#[derive(Debug, Default)]
pub(crate) struct Record {
    /// Where each panel stood in the last frame.
    laid: BTreeMap<PanelKey, Rect>,
    /// The length along its strip the content of a stacked panel took, measured in the last frame.
    natural: BTreeMap<PanelKey, f32>,
    /// The panels the last frame laid over the view.
    overs: Vec<LaidOver>,
    /// The strips this frame laid over the view, joined to [`Self::overs`] once the frame is drawn.
    pub(crate) strip_overs: Vec<LaidOver>,
    /// Where the view was drawn under the panels this frame; `None` while it is drawn in the middle alone.
    pub(crate) under: Option<Rect>,
    /// The panels drawn in strips over the view this frame: each takes a button that folds it.
    pub(crate) drawn_over: Vec<DrawnOver>,
    /// The tab chosen in a container of tabs, by the panel the others stand with; the first when none was chosen.
    active: BTreeMap<PanelKey, PanelKey>,
    /// The dock while the layout is edited by hand.
    pub(crate) dock: Option<Docked>,
}

impl Record {
    pub(crate) fn laid(&self, key: &PanelKey) -> Option<Rect> {
        self.laid.get(key).copied()
    }

    /// A frame begins: what it lays out replaces what the last one laid.
    pub(crate) fn begin(&mut self) {
        self.laid.clear();
    }

    pub(crate) fn note(&mut self, key: &PanelKey, rect: Rect) {
        self.laid.insert(key.clone(), rect);
    }

    pub(crate) fn clear_of_overs(&self, view: Rect) -> Rect {
        clear_of(&self.overs, view)
    }

    /// The view clear of the strips this frame laid over it so far.
    pub(crate) fn clear_of_strips(&self, view: Rect) -> Rect {
        clear_of(&self.strip_overs, view)
    }
}

/// `view` less what `overs` cover at its edges.
fn clear_of(overs: &[LaidOver], view: Rect) -> Rect {
    overs.iter().filter(|over| over.rect.intersects(view)).fold(view, |clear, over| match over.edge {
        Edge::Top => Rect::from_min_max(egui::pos2(clear.min.x, clear.min.y.max(over.rect.max.y)), clear.max),
        Edge::Bottom => Rect::from_min_max(clear.min, egui::pos2(clear.max.x, clear.max.y.min(over.rect.min.y))),
        Edge::Left => Rect::from_min_max(egui::pos2(clear.min.x.max(over.rect.max.x), clear.min.y), clear.max),
        Edge::Right => Rect::from_min_max(clear.min, egui::pos2(clear.max.x.min(over.rect.min.x), clear.max.y)),
    })
}

/// Where a panel is drawn, as its `Ui` is told.
#[derive(Clone, Copy)]
pub(crate) enum Placed {
    /// In the menu.
    Menu,
    /// At an edge.
    Edge(Edge),
    /// In the middle, with the view clear of what lies over it.
    Centre { clear: Rect },
}

/// A strip of an edge: the edge and its number from the edge inward.
#[derive(Clone, Copy)]
struct StripAt {
    edge: Edge,
    index: usize,
    pass: Pass,
}

/// Which strips a pass of the edges draws: those that never stand over the view (the line of messages), drawn before
/// the view, or every other, drawn over it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    Pinned,
    Over,
}

/// The length a panel takes along its strip.
#[derive(Clone, Copy)]
enum Length {
    /// What its content needs, as the last frame measured it; not yet measured on the first frame.
    Content(Option<f32>),
    /// The length the person dragged it to.
    Kept(f32),
    /// A share of what is left.
    Share,
}

/// One border of a stack, between the panel `index` and the next.
struct Border<'m> {
    edge: Edge,
    members: &'m [PanelKey],
    lengths: &'m [f32],
    index: usize,
    before: Rect,
}

/// A FRAME'S DRAWING OF THE PLACES: the parts of the shell it needs, the program's view, the frame of a bar, and the
/// requests the panels returned.
pub(crate) struct Drawer<'s, A> {
    pub(crate) layout: &'s Layout,
    contents: &'s mut BTreeMap<PanelKey, Filled<A>>,
    cards: &'s mut [CardEntry<A>],
    pub(crate) record: &'s mut Record,
    view: &'s dyn PanelView,
    bar: egui::Frame,
    /// The name of a panel, on its tab.
    pub(crate) titles: &'s dyn Fn(&PanelKey) -> String,
    pub(crate) asks: Vec<A>,
}

/// What a frame's drawing is handed besides the shell: the program's view, the frame of a bar, the names of the panels.
#[derive(Clone, Copy)]
pub(crate) struct DrawWith<'s> {
    pub(crate) view: &'s dyn PanelView,
    pub(crate) bar: egui::Frame,
    pub(crate) titles: &'s dyn Fn(&PanelKey) -> String,
}

impl<A> Shell<A> {
    /// The drawing of one phase of a frame.
    pub(crate) fn drawer<'s>(&'s mut self, with: DrawWith<'s>) -> Drawer<'s, A> {
        Drawer {
            layout: &self.layout,
            contents: &mut self.contents,
            cards: &mut self.cards,
            record: &mut self.record,
            view: with.view,
            bar: with.bar,
            titles: with.titles,
            asks: Vec::new(),
        }
    }
}

impl<A: ShellAsk> Drawer<'_, A> {
    /// THE EDGES: the menu, then the strips from the window inward ([`Layout::strips_from_outside`]). The
    /// middle is not drawn here; it comes after the dialogs, last, as the toolkit wants its central panel.
    pub(crate) fn edges(mut self, ui: &mut Ui) -> Vec<A> {
        self.record.strip_overs.clear();
        self.record.drawn_over.clear();
        self.record.under = None;
        self.menu(ui);
        // the strips that never stand over the view first, then the view under every other, then those over it
        for pass in [Pass::Pinned, Pass::Over] {
            self.strips_in_order(ui, pass);
            if pass == Pass::Pinned {
                self.under(ui);
            }
        }
        self.asks
    }

    /// THE MIDDLE and the panels over it and floating in windows; while the layout is edited by hand, the dock. One
    /// central panel: a second place registered in the middle is not drawn.
    pub(crate) fn centre(mut self, ui: &mut Ui) -> Vec<A> {
        let Some(key) = self.layout.keys_in(Slot::Centre).into_iter().find(|key| self.live(key)) else {
            return self.asks;
        };
        if self.layout.mode() == LayoutMode::Editing {
            self.record.overs.clear();
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.dock(&key, ui));
            return self.asks;
        }
        self.record.dock = None;
        // the view drawn under the panels in the phase of the edges: the middle is the toolkit's central panel alone,
        // painting nothing over it
        if let Some(under) = self.record.under {
            let _middle = egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |_| ());
            self.folded(under, ui);
            self.over_the_view(under, ui);
            self.fold_buttons(ui);
            self.floating(ui);
            return self.asks;
        }
        let shown = egui::CentralPanel::default().show(ui, |ui| {
            let clear = self.record.clear_of_overs(ui.max_rect());
            self.fill(&key, ui, Placed::Centre { clear });
        });
        self.record.note(&key, shown.response.rect);
        // over the view itself, not over the margin of the middle round it: a bar laid on that margin shows a dark
        // band under it, not the model
        let margin = egui::Frame::central_panel(ui.style()).total_margin();
        let rect = shown.response.rect;
        let inside = Rect::from_min_max(rect.min + margin.left_top(), rect.max - margin.right_bottom());
        self.over_the_view(inside, ui);
        self.floating(ui);
        self.asks
    }

    /// THE PANELS FLOATING IN WINDOWS where the person left them, each with the panels standing as its tabs. While the
    /// layout is fixed a window is not moved or sized: that is done by editing the layout.
    fn floating(&mut self, ui: &Ui) {
        for tabs in self.layout.floating() {
            let shown = self.shown_of(&tabs);
            let Some(head) = tabs.head() else { continue };
            let Some(place) = self.layout.place_of(head) else { continue };
            let (Some(rect), false) = (place.float, shown.keys.is_empty()) else { continue };
            let Some(drawn) = self.chosen(head, &shown) else { continue };
            let title = (self.titles)(&drawn);
            let inner = crate::dock::inner_of(rect, ui.style());
            let window = egui::Window::new(title)
                .id(Id::new("shell-float").with(head))
                .fixed_pos(rect.min)
                .fixed_size(inner.size())
                .collapsible(false)
                .resizable(false)
                .movable(false);
            let _shown = window.show(ui.ctx(), |ui| self.fill_tabs(head, &shown, ui, Placed::Edge(place.edge)));
        }
    }

    /// THE PANELS OF A CONTAINER the frame shows: wanted and shown; the panels the person hid are not drawn.
    fn shown_of(&self, tabs: &Tabs) -> Tabs {
        let keys = tabs
            .keys
            .iter()
            .filter(|key| self.layout.place_of(key).is_some_and(|place| place.seen == Seen::Shown) && self.live(key))
            .cloned()
            .collect();
        Tabs { keys }
    }

    /// The tab of a container shown now: the one chosen last while it is still among them, or the first.
    fn chosen(&self, head: &PanelKey, shown: &Tabs) -> Option<PanelKey> {
        self.record.active.get(head).filter(|chosen| shown.keys.contains(chosen)).or(shown.keys.first()).cloned()
    }

    /// FILL A CONTAINER: its one panel, or a row of the names of its tabs and the tab chosen under it. The panel drawn
    /// is noted where its container stood.
    fn fill_tabs(&mut self, head: &PanelKey, shown: &Tabs, ui: &mut Ui, placed: Placed) {
        let Some(mut drawn) = self.chosen(head, shown) else { return };
        if shown.keys.len() > 1 {
            let _row = ui.horizontal(|ui| {
                for key in &shown.keys {
                    let title = (self.titles)(key);
                    if ui.selectable_label(*key == drawn, title).clicked() {
                        drawn = key.clone();
                    }
                }
            });
            self.record.active.insert(head.clone(), drawn.clone());
        }
        self.record.note(&drawn, ui.max_rect());
        self.fill(&drawn, ui, placed);
    }

    fn menu(&mut self, ui: &mut Ui) {
        for key in self.layout.keys_in(Slot::Menu) {
            if self.live(&key) {
                let shown = egui::Panel::top(Id::new("shell-menu").with(&key)).show(ui, |ui| {
                    self.fill(&key, ui, Placed::Menu);
                });
                self.record.note(&key, shown.response.rect);
            }
        }
    }

    /// Is the place wanted this frame?
    pub(crate) fn live(&self, key: &PanelKey) -> bool {
        match self.contents.get(key).map(|filled| &filled.content) {
            Some(Content::Panel(panel)) => panel.live(self.view) == Live::Wanted,
            Some(Content::Cards) => true,
            None => false,
        }
    }

    /// FILL A PLACE, under the id of its own key: the ids of all it draws come from the key alone.
    ///
    /// A scope seeded the usual way mixes the salt with the parent's id but gives its widgets ids that also carry the
    /// count of what the parent drew before it. Whatever stands in a strip or a stack whose other parts come and go is
    /// drawn after a different count from one frame to the next, and the toolkit marks its widgets with a red frame -
    /// "the rectangle changed its id". An explicit id keeps them; every key is drawn once a frame.
    pub(crate) fn fill(&mut self, key: &PanelKey, ui: &mut Ui, placed: Placed) {
        let info = match placed {
            Placed::Menu => UiStackInfo::default(),
            Placed::Edge(edge) => UiStackInfo::default().with_tag_value(EDGE_TAG, edge),
            Placed::Centre { clear } => UiStackInfo::default().with_tag_value(CLEAR_TAG, clear),
        };
        let builder = UiBuilder::new().id(Id::new("shell-member").with(key)).ui_stack_info(info);
        let view = self.view;
        let asks = ui
            .scope_builder(builder, |ui| match self.contents.get_mut(key).map(|filled| &mut filled.content) {
                Some(Content::Panel(panel)) => panel.fill(ui, view),
                Some(Content::Cards) => cards(&mut *self.cards, ui, view),
                None => Vec::new(),
            })
            .inner;
        self.asks.extend(asks);
    }

    /// THE STRIPS FROM THE WINDOW INWARD: every strip takes its number, drawn or not, and every pass the same count.
    ///
    /// The toolkit numbers a panel by the panels opened before it, and a bar of a command coming up at the top, or a
    /// panel giving way, renumbered every panel after it; each was then marked with a red frame - "the widget changed
    /// its id" - in the frames of the change. Measured on the line of messages on entering a sketch: 17 frames with
    /// another id. The toolkit does the same for a panel it hides (`skip_ahead_auto_ids`).
    fn strips_in_order(&mut self, ui: &mut Ui, pass: Pass) {
        let mut taken = 0;
        let editing = self.layout.mode() == LayoutMode::Editing;
        for EdgeStrip { edge, index, strip } in self.layout.strips_from_outside() {
            let pinned = strip.keys().all(|key| self.pinned(key));
            if pinned != (pass == Pass::Pinned) {
                ui.skip_ahead_auto_ids(1);
                taken += 1;
                continue;
            }
            // while the layout is edited by hand, the dock draws every panel that moves
            let members: Vec<Tabs> = strip
                .panels
                .iter()
                .map(|tabs| Tabs {
                    keys: tabs
                        .keys
                        .iter()
                        .filter(|key| self.drawn_beside(key) && (!editing || self.pinned(key)))
                        .cloned()
                        .collect(),
                })
                .filter(|tabs| !tabs.keys.is_empty())
                .collect();
            if members.is_empty() {
                ui.skip_ahead_auto_ids(1);
            } else {
                self.strip(StripAt { edge, index, pass }, &members, ui);
            }
            taken += 1;
        }
        let all = self.layout.at_edges().len();
        ui.skip_ahead_auto_ids(all.saturating_sub(taken));
    }

    /// Does the panel stay at its edge whatever the layout?
    pub(crate) fn pinned(&self, key: &PanelKey) -> bool {
        self.layout.registered(key).is_some_and(|place| place.pin() == Pin::Pinned)
    }

    /// Is the panel drawn in a strip this frame: wanted, shown and not over the view?
    fn drawn_beside(&self, key: &PanelKey) -> bool {
        self.layout.place_of(key).is_some_and(|place| place.seen == Seen::Shown && place.over != Over::Over)
            && self.live(key)
    }

    /// THE FRAME OF A PLACE: the program's bar frame or the plain one of a panel, with the place's own margin.
    fn frame_of(&self, places: &[Place], style: &egui::Style) -> egui::Frame {
        let framed = places.iter().all(|place| place.frame == FrameKind::Bar);
        let frame = if framed { self.bar } else { egui::Frame::side_top_panel(style) };
        match places.iter().find_map(|place| place.margin) {
            Some(margin) => frame.inner_margin(egui::Margin::same(margin)),
            None => frame,
        }
    }

    /// ONE STRIP: a panel of the toolkit at the edge, and in it the panels of the strip.
    fn strip(&mut self, at: StripAt, members: &[Tabs], ui: &mut Ui) {
        let StripAt { edge, index, pass } = at;
        let keys: Vec<&PanelKey> = members.iter().flat_map(|tabs| tabs.keys.iter()).collect();
        let places: Vec<Place> = keys.iter().filter_map(|key| self.layout.registered(key).copied()).collect();
        // THE PANEL IS THE STRIP, the n-th from the edge, whatever stands in it: a panel joining it or leaving it does
        // not make another panel of the toolkit - which would be marked with a red frame and forget its width
        let id = Id::new("shell-strip").with(edge).with(index);
        let kept = keys.iter().find_map(|key| self.layout.place_of(key).and_then(|place| place.across));
        let registered = places.iter().filter_map(|place| across_of(place.size)).reduce(f32::max);
        let resizable = places.iter().any(|place| matches!(place.size, Size::Resizable { .. }));
        let frame = self.frame_of(&places, ui.style());
        let margin = frame.total_margin().sum();
        let content = places
            .iter()
            .filter_map(|place| place.content)
            .map(|content| if edge.upright() { content.side + margin.x } else { content.flat + margin.y })
            .reduce(f32::max);
        let registered = registered.or(content);
        let side_default = registered.is_none() && edge.upright();
        let resizable = resizable || side_default;
        let size = kept.or(registered).or(side_default.then_some(SIDE));
        let mut panel = match edge {
            Edge::Left => egui::Panel::left(id),
            Edge::Right => egui::Panel::right(id),
            Edge::Top => egui::Panel::top(id),
            Edge::Bottom => egui::Panel::bottom(id),
        };
        // where the strip stood last frame: a press begun on its border drags its thickness
        let last = egui::containers::panel::PanelState::load(ui.ctx(), id).map(|state| state.outer_rect);
        let dragged = last.is_some_and(|outer| {
            ui.ctx().input(|input| input.pointer.primary_down()) && border_pressed(ui, edge, outer)
        });
        if let Some(across) = size {
            panel = if resizable && dragged {
                panel.default_size(across).resizable(true)
            } else if resizable {
                // held at the thickness of the layout: words wider than it (another language) wrap and do not widen
                // the strip for good; Reported behaviour: the properties stood half again as wide after the language
                // went there and back
                panel.default_size(across).size_range(across..=across).resizable(true)
            } else {
                panel.exact_size(across).resizable(false)
            };
        }
        let opacity = places.iter().map(|place| place.opacity.get()).fold(1.0, f32::min);
        panel = panel.frame(ground(frame, opacity));
        if places.iter().all(|place| place.separator == Separator::Bare) {
            panel = panel.show_separator_line(false);
        }
        let shown = panel.show(ui, |ui| {
            // a strip over the view covers it: a click, a drag or the wheel on the strip is not the view's
            if pass == Pass::Over {
                let covered = ui.max_rect() + frame.total_margin();
                let _covers = ui.interact(covered, id.with("covers"), egui::Sense::click());
            }
            if let [only] = members {
                if let Some(head) = only.head() {
                    self.fill_tabs(head, only, ui, Placed::Edge(edge));
                }
                Vec::new()
            } else {
                self.stack(edge, members, ui)
            }
        });
        let outer = shown.response.rect;
        if pass == Pass::Over {
            self.record.strip_overs.push(LaidOver { edge, rect: outer });
            let drawn = members.iter().filter_map(|tabs| tabs.head().and_then(|head| self.chosen(head, tabs)));
            let drawn: Vec<DrawnOver> = drawn.map(|key| DrawnOver { key, edge }).collect();
            self.record.drawn_over.extend(drawn);
        }
        self.note_members(edge, members, outer, &shown.inner);
        // a thickness is the person's only while the border of this strip is dragged: a press elsewhere (a list of the
        // settings picked, the language changed) kept whatever width the strip stood at that frame
        if resizable && dragged {
            let now = if edge.upright() { outer.width() } else { outer.height() };
            if let Some(first) = members.first().and_then(Tabs::head)
                && size.is_none_or(|asked| (asked - now).abs() > HAIR)
            {
                let change = ShellChange::Resize { key: first.clone(), size: Resize::Across(now) };
                self.asks.push(A::from(ShellRequest::Layout(change)));
            }
        }
    }

    /// WHERE EACH PANEL OF A STRIP STOOD. A panel of a stack reaches across to the edges of the strip, and along to the
    /// middle of the border on either side of it: that is where a person sees it end and where the border is taken.
    fn note_members(&mut self, edge: Edge, members: &[Tabs], outer: Rect, spans: &[Rect]) {
        if let [only] = members {
            if let Some(drawn) = only.head().and_then(|head| self.chosen(head, only)) {
                self.record.note(&drawn, outer);
            }
            return;
        }
        let upright = edge.upright();
        let (low, high) = if upright { (outer.min.y, outer.max.y) } else { (outer.min.x, outer.max.x) };
        for (number, (tabs, span)) in members.iter().zip(spans).enumerate() {
            let Some(key) = tabs.head().and_then(|head| self.chosen(head, tabs)) else { continue };
            let start = if number == 0 { low } else { (if upright { span.min.y } else { span.min.x }) - GAP / 2.0 };
            let last = number + 1 == members.len();
            let end = if last { high } else { (if upright { span.max.y } else { span.max.x }) + GAP / 2.0 };
            let rect = if upright {
                Rect::from_x_y_ranges(outer.x_range(), start..=end)
            } else {
                Rect::from_x_y_ranges(start..=end, outer.y_range())
            };
            self.record.note(&key, rect);
        }
    }

    /// THE PANELS OF A STRIP one after another along the edge, with a dragged border between them; where each was laid.
    fn stack(&mut self, edge: Edge, members: &[Tabs], ui: &mut Ui) -> Vec<Rect> {
        let full = ui.available_rect_before_wrap();
        let upright = edge.upright();
        let total = if upright { full.height() } else { full.width() };
        let room = (total - GAP * qymcad_math::single(qymcad_value::real(members.len().saturating_sub(1)))).max(0.0);
        let wants: Vec<Length> = members
            .iter()
            .filter_map(Tabs::head)
            .map(|key| {
                let resizable =
                    self.layout.registered(key).is_some_and(|place| matches!(place.size, Size::Resizable { .. }));
                match self.layout.place_of(key).and_then(|place| place.along) {
                    Some(length) => Length::Kept(length),
                    None if resizable => Length::Share,
                    None => Length::Content(self.record.natural.get(key).copied()),
                }
            })
            .collect();
        let lengths = share_out(&wants, room);
        let mut at = if upright { full.min.y } else { full.min.x };
        let mut rects = Vec::new();
        for (tabs, length) in members.iter().zip(&lengths) {
            let Some(key) = tabs.head() else { continue };
            let rect = if upright {
                Rect::from_min_size(egui::pos2(full.min.x, at), egui::vec2(full.width(), *length))
            } else {
                Rect::from_min_size(egui::pos2(at, full.min.y), egui::vec2(*length, full.height()))
            };
            let builder = UiBuilder::new().max_rect(rect).layout(*ui.layout()).id(Id::new("shell-stacked").with(key));
            let mut child = ui.new_child(builder);
            child.set_clip_rect(rect.intersect(ui.clip_rect()));
            self.fill_tabs(key, tabs, &mut child, Placed::Edge(edge));
            let used = child.min_rect();
            self.record.natural.insert(key.clone(), if upright { used.height() } else { used.width() });
            rects.push(rect);
            at += length + GAP;
        }
        for (index, before) in rects.iter().enumerate().take(members.len().saturating_sub(1)) {
            let heads: Vec<PanelKey> = members.iter().filter_map(Tabs::head).cloned().collect();
            self.border(&Border { edge, members: &heads, lengths: &lengths, index, before: *before }, ui);
        }
        // the content of a strip of bars is as thick as its thickest bar; a strip of resizable panels fills what it was
        // given
        let thick = rects.iter().map(|rect| if upright { rect.width() } else { rect.height() }).fold(0.0, f32::max);
        let claim = if upright {
            Rect::from_min_size(full.min, egui::vec2(thick, total))
        } else {
            Rect::from_min_size(full.min, egui::vec2(total, thick))
        };
        ui.allocate_rect(claim, egui::Sense::hover());
        rects
    }

    /// THE BORDER after a panel of a stack: a hairline, and a handle the person drags to change the lengths.
    fn border(&mut self, border: &Border<'_>, ui: &Ui) {
        let upright = border.edge.upright();
        let before = border.before;
        let gap = if upright {
            Rect::from_min_max(egui::pos2(before.min.x, before.max.y), egui::pos2(before.max.x, before.max.y + GAP))
        } else {
            Rect::from_min_max(egui::pos2(before.max.x, before.min.y), egui::pos2(before.max.x + GAP, before.max.y))
        };
        let Some(key) = border.members.get(border.index) else { return };
        let response = ui.interact(gap, Id::new("shell-border").with(key), egui::Sense::drag());
        let stroke = if response.hovered() || response.dragged() {
            ui.visuals().widgets.active.bg_stroke
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke
        };
        if upright {
            ui.painter().hline(gap.x_range(), gap.center().y, stroke);
        } else {
            ui.painter().vline(gap.center().x, gap.y_range(), stroke);
        }
        if response.hovered() || response.dragged() {
            let icon = if upright { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal };
            ui.ctx().set_cursor_icon(icon);
        }
        if response.dragged() {
            let moved = if upright { response.drag_delta().y } else { response.drag_delta().x };
            let length = border.lengths.get(border.index).copied().unwrap_or(LEAST);
            if moved.abs() > f32::EPSILON {
                let change = ShellChange::Resize { key: key.clone(), size: Resize::Along((length + moved).max(LEAST)) };
                self.asks.push(A::from(ShellRequest::Layout(change)));
            }
        }
    }

    /// THE PANELS STANDING OVER THE VIEW: at its top edge going down, at its bottom edge going up, at its sides going
    /// inward; the view under them is not narrowed, and their ground lets it show through as much as the place says.
    fn over_the_view(&mut self, view: Rect, ui: &Ui) {
        let mut laid_over = Vec::new();
        for edge in Edge::ALL {
            let mut room = view;
            for key in self
                .layout
                .strips(edge)
                .into_iter()
                .flat_map(|strip| strip.panels)
                .filter_map(|tabs| tabs.head().cloned())
            {
                let wanted = self
                    .layout
                    .place_of(&key)
                    .is_some_and(|place| place.seen == Seen::Shown && place.over == Over::Over);
                if !wanted || !self.live(&key) {
                    continue;
                }
                let Some(place) = self.layout.registered(&key).copied() else { continue };
                let frame = ground(self.frame_of(&[place], ui.style()), place.opacity.get());
                let margin = frame.total_margin().sum();
                // across the edge: what the content says it takes, or what was registered
                let across = place
                    .content
                    .map(|content| if edge.upright() { content.side + margin.x } else { content.flat + margin.y })
                    .or(across_of(place.size));
                let (pivot, position) = match edge {
                    Edge::Top | Edge::Left => (egui::Align2::LEFT_TOP, room.left_top()),
                    Edge::Bottom => (egui::Align2::LEFT_BOTTOM, room.left_bottom()),
                    Edge::Right => (egui::Align2::RIGHT_TOP, room.right_top()),
                };
                let inner = if edge.upright() {
                    egui::vec2(across.unwrap_or(SIDE) - margin.x, room.height() - margin.y)
                } else {
                    egui::vec2(room.width() - margin.x, across.map_or(0.0, |across| across - margin.y))
                };
                let shown = egui::Area::new(Id::new("shell-over").with(&key))
                    .order(egui::Order::Middle)
                    .pivot(pivot)
                    .fixed_pos(position)
                    .constrain(false)
                    .show(ui.ctx(), |ui| {
                        frame.show(ui, |ui| {
                            ui.set_min_size(inner);
                            if edge.upright() {
                                ui.set_max_size(inner);
                            } else {
                                ui.set_max_width(inner.x);
                            }
                            self.fill(&key, ui, Placed::Edge(edge));
                        });
                    });
                let rect = shown.response.rect;
                self.record.note(&key, rect);
                laid_over.push(LaidOver { edge, rect });
                room = match edge {
                    Edge::Top => Rect::from_min_max(egui::pos2(room.min.x, rect.max.y), room.max),
                    Edge::Bottom => Rect::from_min_max(room.min, egui::pos2(room.max.x, rect.min.y)),
                    Edge::Left => Rect::from_min_max(egui::pos2(rect.max.x, room.min.y), room.max),
                    Edge::Right => Rect::from_min_max(room.min, egui::pos2(rect.min.x, room.max.y)),
                };
            }
        }
        laid_over.append(&mut self.record.strip_overs);
        self.record.overs = laid_over;
    }
}

/// THE CARDS that are wanted this frame, one under another in a list that scrolls and fills its container.
fn cards<A>(cards: &mut [CardEntry<A>], ui: &mut Ui, view: &dyn PanelView) -> Vec<A> {
    let mut asks = Vec::new();
    egui::ScrollArea::vertical().id_salt("shell-cards").auto_shrink(egui::Vec2b::FALSE).show(ui, |ui| {
        for (drawn, entry) in cards.iter_mut().filter(|entry| entry.card.wanted(view) == Live::Wanted).enumerate() {
            if drawn > 0 {
                ui.separator();
            }
            let builder = UiBuilder::new().id(Id::new("shell-card").with(&entry.key));
            asks.extend(ui.scope_builder(builder, |ui| entry.card.fill(ui, view)).inner);
        }
    });
    asks
}

/// The size across a strip a place registered, when it said one.
fn across_of(size: Size) -> Option<f32> {
    match size {
        Size::Fixed { across } | Size::Resizable { start: across } => Some(across),
        Size::Natural => None,
    }
}

/// THE GROUND OF A PLACE with its opacity.
fn ground(frame: egui::Frame, opacity: f32) -> egui::Frame {
    if opacity >= 1.0 {
        return frame;
    }
    frame.fill(frame.fill.gamma_multiply(opacity.clamp(0.0, 1.0)))
}

/// SHARE THE ROOM OF A STRIP: what was kept and what the content measured first, the rest equally among the panels
/// that share, and the last panel takes whatever is left so the strip is filled to its end.
fn share_out(wants: &[Length], room: f32) -> Vec<f32> {
    let sharing = wants.iter().filter(|want| matches!(want, Length::Share | Length::Content(None))).count();
    let fixed: f32 = wants
        .iter()
        .map(|want| match want {
            Length::Kept(length) | Length::Content(Some(length)) => *length,
            Length::Share | Length::Content(None) => 0.0,
        })
        .sum();
    let each =
        if sharing > 0 { ((room - fixed) / qymcad_math::single(qymcad_value::real(sharing))).max(LEAST) } else { 0.0 };
    let mut out: Vec<f32> = wants
        .iter()
        .map(|want| match want {
            Length::Kept(length) | Length::Content(Some(length)) => length.max(LEAST),
            Length::Share | Length::Content(None) => each,
        })
        .collect();
    // no panel is pushed out of the strip: what is over is taken from the longest, never below the least
    let mut over = out.iter().sum::<f32>() - room;
    while over > HAIR {
        let Some(longest) = (0..out.len()).max_by(|a, b| out[*a].total_cmp(&out[*b])) else { break };
        let cut = over.min(out[longest] - LEAST);
        if cut <= 0.0 {
            break;
        }
        out[longest] -= cut;
        over -= cut;
    }
    // the last panel reaches the end of the strip
    let short = room - out.iter().sum::<f32>();
    if short > 0.0
        && let Some(last) = out.last_mut()
    {
        *last += short;
    }
    out
}

/// Whether the press held now began on the inner border of the strip `outer` at `edge`, where its thickness is dragged:
/// within the toolkit's reach of a resize handle of that line.
fn border_pressed(ui: &Ui, edge: Edge, outer: Rect) -> bool {
    let reach = ui.style().interaction.resize_grab_radius_side + HAIR;
    let Some(origin) = ui.ctx().input(|input| input.pointer.press_origin()) else { return false };
    let off = match edge {
        Edge::Left => (origin.x - outer.right()).abs(),
        Edge::Right => (origin.x - outer.left()).abs(),
        Edge::Top => (origin.y - outer.bottom()).abs(),
        Edge::Bottom => (origin.y - outer.top()).abs(),
    };
    off <= reach
}
