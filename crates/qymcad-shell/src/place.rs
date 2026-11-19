//! The kinds of place an interface has and the shape of the container a panel asks for.
//!
//! The size, the resizing, the frame and the separator are properties of the CONTAINER, not of what is drawn in it:
//! the same panel in a different place gets a different container and does not notice.

use qymcad_phrase::{Key, key};

/// The kinds of place an interface has. Not a list of panels: a KIND, of which there may be many.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Slot {
    /// Above everything. Not in the layout: nobody moves or hides it.
    Menu,
    /// A bar across the top.
    Top,
    /// A strip down the left.
    Left,
    /// A strip down the right.
    Right,
    /// A bar across the bottom.
    Bottom,
    /// What is left in the middle. Opened LAST, which is the toolkit's rule for its central panel.
    Centre,
}

impl Slot {
    /// The order the frame opens the kinds in: the menu first, the middle last.
    pub const ORDER: [Slot; 6] = [Slot::Menu, Slot::Top, Slot::Bottom, Slot::Left, Slot::Right, Slot::Centre];

    /// The edge this kind stands at; the menu and the middle stand at none.
    #[must_use]
    pub fn edge(self) -> Option<Edge> {
        match self {
            Slot::Top => Some(Edge::Top),
            Slot::Left => Some(Edge::Left),
            Slot::Right => Some(Edge::Right),
            Slot::Bottom => Some(Edge::Bottom),
            Slot::Menu | Slot::Centre => None,
        }
    }
}

/// THE EDGES OF THE WINDOW a panel can stand at.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default, Hash)]
pub enum Edge {
    /// The left side.
    #[default]
    Left,
    /// The right side.
    Right,
    /// The top.
    Top,
    /// The bottom.
    Bottom,
}

impl Edge {
    /// Every edge, in the order a list of them is shown.
    pub const ALL: [Edge; 4] = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom];

    /// The catalogue key of this edge's name, for the layout settings.
    #[must_use]
    pub fn name(self) -> Key {
        match self {
            Edge::Left => key!("slot-left"),
            Edge::Right => key!("slot-right"),
            Edge::Top => key!("slot-top"),
            Edge::Bottom => key!("slot-bottom"),
        }
    }

    /// Do the panels of a strip at this edge stand one under another? At a side they do; at the top and the bottom
    /// they stand side by side.
    #[must_use]
    pub fn upright(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }

    /// The kind of place of this edge.
    #[must_use]
    pub fn slot(self) -> Slot {
        match self {
            Edge::Left => Slot::Left,
            Edge::Right => Slot::Right,
            Edge::Top => Slot::Top,
            Edge::Bottom => Slot::Bottom,
        }
    }
}

/// Is a panel shown?
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Seen {
    /// Shown.
    #[default]
    Shown,
    /// Hidden; it keeps its place and comes back to it.
    Hidden,
    /// Folded into a square button at its edge, over the view: a press on the button shows it again where it stood.
    Folded,
}

/// Does a panel at the top or the bottom take a strip of its own, or stand over the view?
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Over {
    /// A strip of its own: the view is narrowed by it.
    #[default]
    Beside,
    /// Over the edge of the view, which is not narrowed; only at the top and the bottom.
    Over,
}

/// MAY A PLACE BE MOVED to another edge? One a person looks for in one place - the line of messages at the bottom -
/// stays at its edge; it is still shown on the diagram of the layout, locked, and may still be hidden.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pin {
    /// The person may move it.
    Movable,
    /// It stays where it was registered.
    Pinned,
}

/// MAY A PLACE BE HIDDEN? One that answers for what the person is doing right now - the bar of the command in hand -
/// is not: a tool with its bar hidden waits for something nobody can see it asking for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hiding {
    /// The person may hide it.
    Allowed,
    /// It is always shown.
    Refused,
}

/// WHAT THE CONTENT OF A PLACE TAKES ACROSS ITS STRIP, without the frame, when that is known ahead (a bar of buttons):
/// at a side, and at the top or the bottom.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ContentSize {
    /// Across a strip at a side, in points.
    pub side: f32,
    /// Across a strip at the top or the bottom, in points.
    pub flat: f32,
}

/// THE SIZE OF A PLACE ACROSS ITS STRIP.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Size {
    /// What the content takes (or [`ContentSize`] when it is given); a strip at a side with neither gets a resizable
    /// default width.
    Natural,
    /// Exactly this, never resized by hand.
    Fixed {
        /// The size across, in points.
        across: f32,
    },
    /// Starts at this and is resized by dragging its border.
    Resizable {
        /// The starting size across, in points.
        start: f32,
    },
}

/// The frame a place is drawn in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FrameKind {
    /// The toolkit's plain frame of a panel.
    Plain,
    /// The program's frame of a bar ([`crate::FrameHost::bar_frame`]), which carries the colours of the scheme.
    Bar,
}

/// The hairline between a place and its neighbour.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Separator {
    /// Drawn.
    Line,
    /// Not drawn.
    Bare,
}

/// HOW OPAQUE THE GROUND OF A PLACE IS, from 0 to 1. A place seen through stands over the view: beside it, it would
/// show the empty window and not the model, which is what the transparency is for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Opacity(f32);

impl Opacity {
    /// Wholly opaque.
    pub const OPAQUE: Opacity = Opacity(1.0);

    /// An opacity from 0 to 1; none outside that or not finite.
    #[must_use]
    pub fn new(share: f32) -> Option<Opacity> {
        (share.is_finite() && (0.0..=1.0).contains(&share)).then_some(Opacity(share))
    }

    /// An opacity from a whole percent, as the settings keep it; none above 100.
    #[must_use]
    pub fn from_percent(percent: u32) -> Option<Opacity> {
        let whole = u16::try_from(percent).ok()?;
        Opacity::new(f32::from(whole) / 100.0)
    }

    /// The share from 0 to 1.
    #[must_use]
    pub fn get(self) -> f32 {
        self.0
    }
}

/// A PLACE ASKED FOR: the kind it goes in and what its container looks like. Built from [`Place::new`] and the
/// methods that change one property each.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub(crate) slot: Slot,
    pub(crate) size: Size,
    pub(crate) frame: FrameKind,
    pub(crate) separator: Separator,
    pub(crate) hiding: Hiding,
    pub(crate) content: Option<ContentSize>,
    pub(crate) pin: Pin,
    pub(crate) margin: Option<i8>,
    pub(crate) opacity: Opacity,
    pub(crate) icon: Option<&'static str>,
}

impl Place {
    /// A place of the kind `slot`: natural size, plain frame, a separator, hideable, movable, opaque.
    #[must_use]
    pub fn new(slot: Slot) -> Place {
        Place {
            slot,
            size: Size::Natural,
            frame: FrameKind::Plain,
            separator: Separator::Line,
            hiding: Hiding::Allowed,
            content: None,
            pin: Pin::Movable,
            margin: None,
            opacity: Opacity::OPAQUE,
            icon: None,
        }
    }

    /// Exactly `across` points across its strip.
    #[must_use]
    pub fn fixed(mut self, across: f32) -> Place {
        self.size = Size::Fixed { across };
        self
    }

    /// Starts `start` points across its strip; the person drags its border.
    #[must_use]
    pub fn resizable(mut self, start: f32) -> Place {
        self.size = Size::Resizable { start };
        self
    }

    /// Drawn in the program's frame of a bar.
    #[must_use]
    pub fn framed(mut self) -> Place {
        self.frame = FrameKind::Bar;
        self
    }

    /// Without the hairline to its neighbour.
    #[must_use]
    pub fn bare(mut self) -> Place {
        self.separator = Separator::Bare;
        self
    }

    /// Never hidden.
    #[must_use]
    pub fn never_hidden(mut self) -> Place {
        self.hiding = Hiding::Refused;
        self
    }

    /// Stays at the edge it is registered at.
    #[must_use]
    pub fn pinned(mut self) -> Place {
        self.pin = Pin::Pinned;
        self
    }

    /// The same margin inside its frame on every side, in points.
    #[must_use]
    pub fn margin(mut self, margin: i8) -> Place {
        self.margin = Some(margin);
        self
    }

    /// As thick as its content says, plus its frame: neither resized by hand nor started at a guess.
    #[must_use]
    pub fn content(mut self, size: ContentSize) -> Place {
        self.content = Some(size);
        self
    }

    /// How opaque its ground is.
    #[must_use]
    pub fn opacity(mut self, opacity: Opacity) -> Place {
        self.opacity = opacity;
        self
    }

    /// The glyph of the icon the place folds into: a place with one can be folded into a square button at its edge.
    #[must_use]
    pub fn icon(mut self, glyph: &'static str) -> Place {
        self.icon = Some(glyph);
        self
    }

    /// The kind of place it was registered in.
    #[must_use]
    pub fn slot(&self) -> Slot {
        self.slot
    }

    /// May the person hide it? Only a place at an edge that did not refuse it.
    #[must_use]
    pub fn hiding(&self) -> Hiding {
        if self.slot.edge().is_some() { self.hiding } else { Hiding::Refused }
    }

    /// May the person move it?
    #[must_use]
    pub fn pin(&self) -> Pin {
        self.pin
    }

    /// How opaque its ground is.
    #[must_use]
    pub fn ground(&self) -> Opacity {
        self.opacity
    }
}
