//! What the 3D area answers for one frame. The one job owned here: name every outcome of the pointer over the view as
//! a typed event, so the frame of the program routes it and nothing reads the toolkit's pointer a second time.

use qymcad_pick::{BoxRule, Hit, Hover, ScreenBox};
use qymcad_raster::PictureRefused;
use qymcad_select::Modifiers;
use qymcad_view::{CameraChange, ScreenPoint};

/// One outcome of a frame of the 3D area.
#[derive(Clone, Debug, PartialEq)]
pub enum ViewportEvent {
    /// The view moves: the owner of the view state applies it through `ViewState::apply`.
    Camera(CameraChange),
    /// What is under the pointer changed: the same pick a click takes, so what lights is what a click takes.
    Hover(Hover),
    /// A click on the view: to the tool in hand, or with nothing in hand to the selection.
    Click(ClickAt),
    /// A drag of something taken: a handle of the tool in hand, or a part carried without its gizmo.
    Drag(DragAt),
    /// A box of selection was drawn and the button went up.
    BoxDone(BoxDone),
    /// The right button was clicked: the menu of what is under the pointer.
    ContextMenu(MenuAt),
    /// The frame could not be drawn: said to the person by its own words.
    PictureRefused(PictureRefused),
}

/// How many clicks in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClickCount {
    /// One click.
    Single,
    /// The second click of a double click: reopens what made the thing under it.
    Double,
}

/// A click on the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClickAt {
    /// What the click took, by the tool's wish; `None` on nothing, where the wish takes no place.
    pub hit: Option<Hit>,
    /// With nothing taken, the thing of a component beside the one worked in that lay under the pointer and that the
    /// wish would take if it looked beyond its context ([`qymcad_pick::space::beyond_context`]); `None` otherwise.
    pub beyond: Option<Hit>,
    /// Where on the screen.
    pub at: ScreenPoint,
    /// The keys held: they decide how the selection changes.
    pub modifiers: Modifiers,
    /// One click or the second of two.
    pub count: ClickCount,
}

/// A movement of the pointer on the screen within one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenMove {
    /// Where the pointer was at the frame before.
    pub from: ScreenPoint,
    /// Where it is now.
    pub to: ScreenPoint,
}

/// Where a drag stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DragPhase {
    /// The pointer moved far enough with the button down for a drag: the gesture of the document begins.
    Began,
    /// It moves on.
    Moved,
    /// The button went up: the gesture ends.
    Ended,
}

/// A drag of something taken under the pointer where the button went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragAt {
    /// What was taken: a [`Hit::Handle`] of a layout, or the [`Hit::Body`] of a part carried.
    pub grabbed: Hit,
    /// Where the drag stands.
    pub phase: DragPhase,
    /// How the pointer moved this frame.
    pub moved: ScreenMove,
    /// The keys held.
    pub modifiers: Modifiers,
    /// Where the cursor snaps on the sheet of the open sketch while the drag moves points of it
    /// ([`crate::SheetSnap::moving`]): those points are no targets, so a point dragged does not snap to itself. `None`
    /// in the 3D view, and for a drag that moves no point of a sheet.
    pub snapped: Option<qymcad_math::Point2>,
}

/// A box of selection finished.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxDone {
    /// The box, from where the button went down to where it went up.
    pub frame: ScreenBox,
    /// Its rule, by the direction it was drawn in: a window takes what lies wholly inside, a crossing what it touches.
    pub rule: BoxRule,
    /// What it took, for the tool's wish.
    pub hits: Vec<Hit>,
    /// The keys held when the button went up: they decide how the selection changes.
    pub modifiers: Modifiers,
}

/// The right-button menu asked over the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MenuAt {
    /// What is under the pointer, by the wish.
    pub hit: Option<Hit>,
    /// Where on the screen.
    pub at: ScreenPoint,
}
