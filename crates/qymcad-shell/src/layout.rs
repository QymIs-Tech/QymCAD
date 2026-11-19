//! THE LAYOUT MODEL: the places as registered, plus wherever the person has since moved them.
//!
//! The person's changes are kept apart from the registration, so that "put it back" is a deletion and not a second
//! copy of the defaults that would drift from them; a place put back where it was registered leaves no record. The
//! layout changes only through [`ShellChange`]; a change that cannot be honoured is a typed refusal and changes nothing.
//!
//! Besides standing alone in a strip, a panel may stand as a TAB with another panel (both in one container, one shown
//! at a time) or FLOAT in a window of its own over the program; both come from the layout edited by hand in the window
//! ([`LayoutMode::Editing`]), and the diagram of the settings draws a panel and its tabs as one tile.

use std::collections::BTreeMap;

use qymcad_settings::PanelKey;

use crate::frame::LayoutNews;
use crate::place::{ContentSize, Edge, Hiding, Opacity, Over, Pin, Place, Seen, Size, Slot};
use crate::refusal::ShellRefusal;
use crate::saved::SavedLayout;

/// WHERE ONE PANEL STANDS. Kept by the key of the panel, and only when it differs from where it was registered.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct PanelPlace {
    /// The edge.
    pub edge: Edge,
    /// Which strip at the edge, from the edge inward. Only the order of the numbers counts, not their values.
    pub strip: u32,
    /// Where in its strip, along the edge. Again only the order counts.
    pub order: u32,
    /// The thickness of its strip across the edge, once the person dragged the border of the strip.
    pub across: Option<f32>,
    /// Its length along the strip, once the person dragged the border to its neighbour.
    pub along: Option<f32>,
    /// Shown or hidden.
    pub seen: Seen,
    /// Beside the view or over it.
    pub over: Over,
    /// The panel it stands as a tab with: it is then drawn in that panel's container, wherever that one stands, and
    /// its own edge, strip and order only say where it goes back to. `None` for a panel standing alone.
    pub tab: Option<PanelKey>,
    /// The window it floats in over the program, in points of the window; `None` for a panel at its edge, which its
    /// edge, strip and order say.
    pub float: Option<egui::Rect>,
    /// How far in from the window its strip stands among the strips of every edge, as the layout edited by hand nested
    /// them: the strip of the smallest depth takes the corners, the next stands between it and the view. `None` stands
    /// it by its edge - the top, the bottom, the left, the right - as the program lays it.
    pub depth: Option<u32>,
}

impl PanelPlace {
    /// The place with what an edge cannot hold put right: a panel at a side never stands over the view.
    pub(crate) fn normalised(self) -> PanelPlace {
        if self.edge.upright() { PanelPlace { over: Over::Beside, ..self } } else { self }
    }
}

/// HOW THE LAYOUT IS DRAWN: fixed as the person left it, or open to be changed by hand in the window - every movable
/// panel then carries a tab that is dragged to an edge, onto another panel to stand as its tab, or out into a window.
/// Not saved: every start draws the layout fixed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LayoutMode {
    /// Drawn as kept; only the borders are dragged.
    #[default]
    Fixed,
    /// Changed by hand in the window.
    Editing,
}

/// A NEW SIZE A PERSON DRAGGED a panel to, in points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Resize {
    /// The thickness of its whole strip.
    Across(f32),
    /// Its own length along the strip.
    Along(f32),
}

/// WHERE A PANEL IS TAKEN TO at an edge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    /// A strip of its own, before the strip `before` counted from the edge (the count of strips puts it innermost).
    NewStrip {
        /// The edge.
        edge: Edge,
        /// The strip it goes before.
        before: usize,
    },
    /// Into the strip `strip` counted from the edge, before its panel `before` (the count of them puts it last).
    Into {
        /// The edge.
        edge: Edge,
        /// The strip it joins.
        strip: usize,
        /// The panel of that strip it goes before.
        before: usize,
    },
}

impl Target {
    fn edge(self) -> Edge {
        match self {
            Target::NewStrip { edge, .. } | Target::Into { edge, .. } => edge,
        }
    }
}

/// THE ONE WAY THE LAYOUT CHANGES.
#[derive(Clone, Debug, PartialEq)]
pub enum ShellChange {
    /// Take a panel to another strip or edge; its sizes are dropped, they belonged to where it stood.
    Move {
        /// The panel.
        key: PanelKey,
        /// Where to.
        to: Target,
    },
    /// Keep a size the person dragged a panel to.
    Resize {
        /// The panel.
        key: PanelKey,
        /// The size.
        size: Resize,
    },
    /// Show or hide a panel.
    Seen {
        /// The panel.
        key: PanelKey,
        /// Shown or hidden.
        seen: Seen,
    },
    /// Let a panel at the top or the bottom stand over the view, or beside it.
    Over {
        /// The panel.
        key: PanelKey,
        /// Over or beside.
        over: Over,
    },
    /// How opaque the ground of a panel is. Not a saved change: the settings hold the opacity of the bars and say it
    /// again at every start.
    Opacity {
        /// The panel.
        key: PanelKey,
        /// The opacity.
        opacity: Opacity,
    },
    /// What the content of a panel takes across its strip (the buttons of a bar at their size and rows). Not a saved
    /// change: the settings hold the shape of the bars and say it again whenever it changes.
    Content {
        /// The panel.
        key: PanelKey,
        /// What the content takes.
        size: ContentSize,
    },
    /// Restore a saved layout: records of panels nobody registers are dropped, a pinned panel keeps its edge and one
    /// that may not be hidden stays shown.
    Restore(SavedLayout),
}

/// ONE STRIP AT AN EDGE: its panels along the edge, in order, each with the panels standing as its tabs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Strip {
    /// The containers along the edge, from its start.
    pub panels: Vec<Tabs>,
}

/// A strip with the edge it stands at and its place among the strips of that edge, from the edge inward.
#[derive(Clone, Debug)]
pub struct EdgeStrip {
    /// The edge.
    pub edge: Edge,
    /// Its place among the strips of the edge.
    pub index: usize,
    /// The strip.
    pub strip: Strip,
}

/// The edges in the order the program lays their strips when the person nested none: the top and the bottom take the
/// corners, the sides stand between them.
pub(crate) const EDGE_ORDER: [Edge; 4] = [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right];

/// Whether a panel registered as `place` keeps a thickness dragged at `edge`: a resizable one, and a side panel of no
/// content of its own, as wide as it is dragged; a bar is as thick as what it holds.
fn keeps_thickness(place: &Place, edge: Edge) -> bool {
    match place.size {
        Size::Resizable { .. } => true,
        Size::Natural => edge.upright() && place.content.is_none(),
        Size::Fixed { .. } => false,
    }
}

/// The rank past every depth a strip nested by hand can have: a strip laid by its edge stands after them.
const UNNESTED: u64 = 1 << 32;

impl Strip {
    /// Every panel of the strip, the tabs after the panel they stand with.
    pub fn keys(&self) -> impl Iterator<Item = &PanelKey> {
        self.panels.iter().flat_map(|tabs| tabs.keys.iter())
    }
}

/// ONE CONTAINER: a panel and the panels standing as its tabs, in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabs {
    /// The panels; the first is the one the others stand with.
    pub keys: Vec<PanelKey>,
}

impl Tabs {
    /// The panel the others stand with.
    #[must_use]
    pub fn head(&self) -> Option<&PanelKey> {
        self.keys.first()
    }
}

/// A registered place under its key.
#[derive(Clone, Debug)]
struct Entry {
    key: PanelKey,
    place: Place,
}

/// A panel with what puts it in order at its edge.
struct Ranked<'k> {
    key: &'k PanelKey,
    strip: u32,
    order: u32,
    registered: usize,
}

/// THE LAYOUT: the places as registered, plus the person's changes.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    places: Vec<Entry>,
    moved: BTreeMap<PanelKey, PanelPlace>,
    mode: LayoutMode,
}

impl Layout {
    /// Every registered key, in registration order.
    #[must_use]
    pub fn keys(&self) -> Vec<&PanelKey> {
        self.places.iter().map(|entry| &entry.key).collect()
    }

    /// THE KEYS THE PERSON MAY MOVE: every movable place at an edge, in registration order. The layout editor and the
    /// menu of panels walk this rather than a list of their own: a place any contribution adds shows up there.
    #[must_use]
    pub fn movable(&self) -> Vec<&PanelKey> {
        self.places
            .iter()
            .filter(|entry| entry.place.slot.edge().is_some() && entry.place.pin == Pin::Movable)
            .map(|entry| &entry.key)
            .collect()
    }

    /// THE KEYS SHOWN ON THE DIAGRAM OF THE LAYOUT: every place at an edge, the pinned ones among them.
    #[must_use]
    pub fn at_edges(&self) -> Vec<&PanelKey> {
        self.places.iter().filter(|entry| entry.place.slot.edge().is_some()).map(|entry| &entry.key).collect()
    }

    /// The place as it was registered.
    #[must_use]
    pub fn registered(&self, key: &PanelKey) -> Option<&Place> {
        self.places.iter().find(|entry| &entry.key == key).map(|entry| &entry.place)
    }

    /// WHERE A PLACE WAS REGISTERED: its edge, and a strip of its own after the places registered at that edge before
    /// it. `None` for the menu, the middle and a key nobody registered.
    #[must_use]
    pub fn home(&self, key: &PanelKey) -> Option<PanelPlace> {
        let place = self.registered(key)?;
        let edge = place.slot.edge()?;
        let before = self
            .places
            .iter()
            .take_while(|entry| &entry.key != key)
            .filter(|entry| entry.place.slot.edge() == Some(edge))
            .count();
        Some(PanelPlace { edge, strip: qymcad_value::count32(before), ..PanelPlace::default() })
    }

    /// Where a place stands now: what the person chose, or what was registered.
    #[must_use]
    pub fn place_of(&self, key: &PanelKey) -> Option<PanelPlace> {
        let home = self.home(key)?;
        Some(self.moved.get(key).cloned().unwrap_or(home))
    }

    /// How the layout is drawn now.
    #[must_use]
    pub fn mode(&self) -> LayoutMode {
        self.mode
    }

    /// WHETHER A DRAGGED THICKNESS OF THE PANEL IS KEPT: only for a panel registered as resizable (the tree, the
    /// properties). A bar (the path, the command, the tools) is as thick as what it holds; a thickness the dock of the
    /// edited layout gave it - hundreds of points - was kept, and the bars stood that thick after the editing.
    pub(crate) fn keeps_across(&self, key: &PanelKey) -> bool {
        let Some(edge) = self.place_of(key).map(|place| place.edge) else { return false };
        self.registered(key).is_some_and(|place| keeps_thickness(place, edge))
    }

    /// THE PANEL A PLACE STANDS AS A TAB WITH, when that one is a panel at an edge that stands alone; a tab of a panel
    /// nobody registers, or of one that is itself a tab, stands alone.
    fn host_of(&self, place: &PanelPlace) -> Option<PanelKey> {
        let host = place.tab.as_ref()?;
        let at_host = self.place_of(host)?;
        let movable = self.registered(host).is_some_and(|registered| registered.pin == Pin::Movable);
        (movable && at_host.tab.is_none()).then(|| host.clone())
    }

    /// THE PANELS FLOATING IN WINDOWS of their own, in registration order, each with the panels standing as its tabs.
    #[must_use]
    pub fn floating(&self) -> Vec<Tabs> {
        self.places
            .iter()
            .filter(|entry| {
                self.place_of(&entry.key).is_some_and(|place| place.float.is_some() && self.host_of(&place).is_none())
            })
            .map(|entry| self.with_tabs(&entry.key))
            .collect()
    }

    /// A panel and the panels standing as its tabs, in their order.
    fn with_tabs(&self, head: &PanelKey) -> Tabs {
        let mut tabs: Vec<Ranked<'_>> = self
            .places
            .iter()
            .enumerate()
            .filter_map(|(registered, entry)| {
                let place = self.place_of(&entry.key)?;
                (self.host_of(&place).as_ref() == Some(head)).then_some(Ranked {
                    key: &entry.key,
                    strip: 0,
                    order: place.order,
                    registered,
                })
            })
            .collect();
        tabs.sort_by_key(|ranked| (ranked.order, ranked.registered));
        let mut keys = vec![head.clone()];
        keys.extend(tabs.into_iter().map(|ranked| ranked.key.clone()));
        Tabs { keys }
    }

    /// The kind of place a key stands in now; `None` for a key nobody registered.
    #[must_use]
    pub fn slot_of(&self, key: &PanelKey) -> Option<Slot> {
        match self.place_of(key) {
            Some(place) => Some(place.edge.slot()),
            None => self.registered(key).map(|place| place.slot),
        }
    }

    /// THE STRIPS OF EVERY EDGE FROM THE WINDOW INWARD, the order they are laid in: the first laid takes the corners
    /// of the window. Strips the person nested by hand stand by their depth, the outermost first; strips laid as the
    /// program lays them stand by their edge - the top, the bottom, the left, the right.
    #[must_use]
    pub fn strips_from_outside(&self) -> Vec<EdgeStrip> {
        let mut all: Vec<EdgeStrip> = EDGE_ORDER
            .into_iter()
            .flat_map(|edge| {
                self.strips(edge).into_iter().enumerate().map(move |(index, strip)| EdgeStrip { edge, index, strip })
            })
            .collect();
        // a strip nested by hand by its depth; one with none by its edge, after every nested one of a smaller rank
        let rank = |at: &EdgeStrip| -> u64 {
            let depth = at.strip.keys().filter_map(|key| self.place_of(key)?.depth).min();
            let edge = EDGE_ORDER.iter().position(|edge| *edge == at.edge).unwrap_or(0);
            let wide = |n: usize| u64::try_from(n).unwrap_or(u64::MAX >> 40);
            depth.map_or(UNNESTED + (wide(edge) << 16) + wide(at.index), u64::from)
        };
        all.sort_by_key(rank);
        all
    }

    /// THE STRIPS AT AN EDGE, from the edge inward, each with its panels along the edge - every panel placed there,
    /// shown or hidden, with the panels standing as its tabs; a floating panel is in no strip. Two places with the same
    /// numbers stand in the order they were registered.
    #[must_use]
    pub fn strips(&self, edge: Edge) -> Vec<Strip> {
        let mut at: Vec<Ranked<'_>> = self
            .places
            .iter()
            .enumerate()
            .filter_map(|(registered, entry)| {
                let place = self.place_of(&entry.key).filter(|place| place.edge == edge)?;
                if place.float.is_some() || self.host_of(&place).is_some() {
                    return None;
                }
                Some(Ranked { key: &entry.key, strip: place.strip, order: place.order, registered })
            })
            .collect();
        at.sort_by_key(|ranked| (ranked.strip, ranked.order, ranked.registered));
        let mut out: Vec<Strip> = Vec::new();
        let mut last = None;
        for ranked in at {
            match out.last_mut() {
                Some(strip) if last == Some(ranked.strip) => strip.panels.push(self.with_tabs(ranked.key)),
                _ => {
                    out.push(Strip { panels: vec![self.with_tabs(ranked.key)] });
                    last = Some(ranked.strip);
                }
            }
        }
        out
    }

    /// The person's layout, for saving: only the CHANGES. The defaults come from the code and would otherwise be frozen
    /// into a file and go stale the moment a panel is added.
    #[must_use]
    pub fn saved(&self) -> SavedLayout {
        SavedLayout::from_places(self.moved.clone())
    }

    /// The keys registered in a kind of place, in registration order.
    pub(crate) fn keys_in(&self, slot: Slot) -> Vec<PanelKey> {
        self.places.iter().filter(|entry| entry.place.slot == slot).map(|entry| entry.key.clone()).collect()
    }

    /// Register a place. The caller checked that the key is free.
    pub(crate) fn add(&mut self, key: PanelKey, place: Place) {
        self.places.push(Entry { key, place });
    }

    /// Take a registration away. The person's record of it stays, so the panel comes back where they put it when its
    /// contribution is registered again.
    pub(crate) fn remove(&mut self, key: &PanelKey) {
        self.places.retain(|entry| &entry.key != key);
    }

    /// Apply a change; a refused change changes nothing.
    pub(crate) fn change(&mut self, change: ShellChange) -> Result<LayoutNews, ShellRefusal> {
        let before = self.moved.clone();
        match change {
            ShellChange::Move { key, to } => self.move_to(&key, to)?,
            ShellChange::Resize { key, size } => self.resize(&key, size)?,
            ShellChange::Seen { key, seen } => self.set_seen(&key, seen)?,
            ShellChange::Over { key, over } => self.set_over(&key, over)?,
            ShellChange::Opacity { key, opacity } => self.set_opacity(&key, opacity)?,
            ShellChange::Content { key, size } => self.set_content(&key, size)?,
            ShellChange::Restore(saved) => self.restore(saved),
        }
        Ok(if before == self.moved { LayoutNews::Unchanged } else { LayoutNews::Changed })
    }

    /// Draw the layout fixed or open it to be changed by hand.
    pub(crate) fn set_mode(&mut self, mode: LayoutMode) {
        self.mode = mode;
    }

    /// The registration of a panel of the layout, or why it is not one.
    fn in_layout(&self, key: &PanelKey) -> Result<&Place, ShellRefusal> {
        let place = self.registered(key).ok_or_else(|| ShellRefusal::UnknownPanel { key: key.clone() })?;
        if place.slot.edge().is_none() {
            return Err(ShellRefusal::NotInLayout { key: key.clone() });
        }
        Ok(place)
    }

    /// PUT A PLACE where `place` says. A pinned place keeps where it was registered (only whether it is seen is the
    /// person's), and a place put back where it was registered leaves no record.
    fn set_place(&mut self, key: &PanelKey, place: PanelPlace) {
        let Some(home) = self.home(key) else { return };
        let pinned = self.registered(key).is_some_and(|registered| registered.pin == Pin::Pinned);
        let place = if pinned { PanelPlace { seen: place.seen, ..home.clone() } } else { place.normalised() };
        if place == home {
            self.moved.remove(key);
        } else {
            self.moved.insert(key.clone(), place);
        }
    }

    fn set_seen(&mut self, key: &PanelKey, seen: Seen) -> Result<(), ShellRefusal> {
        let place = self.in_layout(key)?;
        if seen != Seen::Shown && place.hiding() == Hiding::Refused {
            return Err(ShellRefusal::NeverHidden { key: key.clone() });
        }
        if let Some(now) = self.place_of(key) {
            self.set_place(key, PanelPlace { seen, ..now });
        }
        Ok(())
    }

    fn set_over(&mut self, key: &PanelKey, over: Over) -> Result<(), ShellRefusal> {
        self.in_layout(key)?;
        let Some(now) = self.place_of(key) else { return Ok(()) };
        if over == Over::Over && now.edge.upright() {
            return Err(ShellRefusal::OverAtSide { key: key.clone() });
        }
        self.set_place(key, PanelPlace { over, ..now });
        Ok(())
    }

    /// The registered place of a panel, to be changed as the settings say, or why there is none.
    fn registered_mut(&mut self, key: &PanelKey) -> Result<&mut Place, ShellRefusal> {
        self.places
            .iter_mut()
            .find(|entry| &entry.key == key)
            .map(|entry| &mut entry.place)
            .ok_or_else(|| ShellRefusal::UnknownPanel { key: key.clone() })
    }

    fn set_opacity(&mut self, key: &PanelKey, opacity: Opacity) -> Result<(), ShellRefusal> {
        self.registered_mut(key)?.opacity = opacity;
        Ok(())
    }

    fn set_content(&mut self, key: &PanelKey, size: ContentSize) -> Result<(), ShellRefusal> {
        self.registered_mut(key)?.content = Some(size);
        Ok(())
    }

    /// KEEP A SIZE the person dragged a place to. Across, it is the thickness of the whole strip, so every panel of the
    /// strip takes it: a panel moved out keeps the size.
    fn resize(&mut self, key: &PanelKey, size: Resize) -> Result<(), ShellRefusal> {
        self.in_layout(key)?;
        let Some(now) = self.place_of(key) else { return Ok(()) };
        match size {
            Resize::Along(length) => self.set_place(key, PanelPlace { along: Some(length), ..now }),
            Resize::Across(thickness) => {
                let strip = self.strips(now.edge).into_iter().find(|strip| strip.keys().any(|member| member == key));
                let members: Vec<PanelKey> = strip.map(|strip| strip.keys().cloned().collect()).unwrap_or_default();
                for member in members {
                    if let Some(place) = self.place_of(&member) {
                        self.set_place(&member, PanelPlace { across: Some(thickness), ..place });
                    }
                }
            }
        }
        Ok(())
    }

    /// TAKE A PLACE TO `to`, out of the tabs or the window it stood in. The strips of the edge it comes to are numbered
    /// afresh, so the numbers kept say the order the person sees; its sizes are dropped, as they belonged to where it
    /// stood before. The panels standing as its tabs go with it.
    fn move_to(&mut self, key: &PanelKey, to: Target) -> Result<(), ShellRefusal> {
        let place = self.in_layout(key)?;
        if place.pin == Pin::Pinned {
            return Err(ShellRefusal::Pinned { key: key.clone() });
        }
        let Some(now) = self.place_of(key) else { return Ok(()) };
        let edge = to.edge();
        let mut strips: Vec<Vec<PanelKey>> = self
            .strips(edge)
            .into_iter()
            .map(|strip| {
                strip.panels.into_iter().filter_map(|tabs| tabs.head().cloned()).filter(|head| head != key).collect()
            })
            .collect();
        // a strip left empty by taking the place out of it is no longer a strip, but the indices of the target count
        // it as the person saw it
        match to {
            Target::NewStrip { before, .. } => strips.insert(before.min(strips.len()), vec![key.clone()]),
            Target::Into { strip, before, .. } => match strips.get_mut(strip) {
                Some(members) => members.insert(before.min(members.len()), key.clone()),
                None => strips.push(vec![key.clone()]),
            },
        }
        let over = if edge.upright() { Over::Beside } else { now.over };
        for (index, strip) in strips.iter().filter(|strip| !strip.is_empty()).enumerate() {
            for (order, member) in strip.iter().enumerate() {
                let Some(place) = self.place_of(member) else { continue };
                let place = if member == key {
                    PanelPlace { edge, across: None, along: None, over, tab: None, float: None, ..place }
                } else {
                    place
                };
                self.set_place(
                    member,
                    PanelPlace { strip: qymcad_value::count32(index), order: qymcad_value::count32(order), ..place },
                );
            }
        }
        Ok(())
    }

    /// RESTORE A SAVED LAYOUT. Keys nobody registered are dropped - a panel may have been removed since - and so are
    /// the menu and the middle, which no layout moves.
    fn restore(&mut self, saved: SavedLayout) {
        let mut moved = BTreeMap::new();
        for (key, place) in saved.into_places() {
            let Some(home) = self.home(&key) else { continue };
            let Some(registered) = self.registered(&key) else { continue };
            // a panel that cannot hide stands shown, and one with no icon to fold into is not kept folded
            let hides = registered.hiding() == Hiding::Allowed;
            let seen = match place.seen {
                Seen::Folded if hides && registered.icon.is_some() => Seen::Folded,
                Seen::Hidden if hides => Seen::Hidden,
                Seen::Shown | Seen::Hidden | Seen::Folded => Seen::Shown,
            };
            let across = if keeps_thickness(registered, place.edge) { place.across } else { None };
            let kept = match registered.pin {
                Pin::Pinned => PanelPlace { seen, ..home.clone() },
                Pin::Movable => PanelPlace { across, seen, ..place }.normalised(),
            };
            if kept != home {
                moved.insert(key, kept);
            }
        }
        self.moved = moved;
    }
}
