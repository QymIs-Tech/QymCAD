//! A pick of the tool in hand: what is under the pointer, where it is, which keys are held, which gesture it is part
//! of, and how near two places are one place at the zoom the pick was made at. The one job owned here: a tool reads
//! everything of the pointer from one value, so a drag is told from two clicks and a second click on the place of the
//! first is told from a click beside it by the same rule in every tool.

use std::time::Duration;

use qymcad_doc::{Id, SketchRec};
use qymcad_math::{Point2, Point3, tol};
use qymcad_pick::Hit;
use qymcad_select::Modifiers;

/// How far apart two clicks on the screen are one place, in logical points: 8, the reach of a curve at the normal
/// precision of the pick, the distance the points of a drawing are welded within, so the two clicks of a double click
/// land on one node. Not scaled by the person's precision: the weld of a drawing is not a reach of the pointer.
const GRAB_POINTS: f64 = 8.0;

/// A click, or the pointer resting, with a tool in hand: what is under it, where it is, which keys are held, the
/// gesture it is part of and the reach within which two places are one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    /// What the pointer is on: a thing of the view found by the one picker under the tool's wishes, a row of the
    /// tree ([`Hit::Row`]), or empty sheet or space ([`Hit::Place`]).
    pub on: Hit,
    /// Where it is.
    pub at: PointerPlace,
    /// The keys held (Shift adds to a set, toggles a corner).
    pub modifiers: Modifiers,
    /// The gesture the pick is part of. Set by the host from the event that carries the pick, so it always agrees
    /// with the event: what the frame puts here is overwritten.
    pub gesture: Gesture,
    /// How near two places are one place at the zoom of the pick.
    pub grab: GrabReach,
    /// The vertex of a body shown the one picker finds within the reach of a point of the pointer, else the point of
    /// an edge nearest the pointer, in the world: read in the 3D view over a plane ([`Hit::Plane`]) only, where a
    /// corner beside the plane is no hit of its own; `None` elsewhere. Where a new sketch on the plane puts its origin,
    /// as the released sketch ran its origin to a vertex, then to a point of an edge, over a plane too
    /// (`pick_vertex_pos`, `pick_edge_point`).
    pub corner: Option<Point3>,
}

impl Pick {
    /// A CLICK OFF THE VIEW on `on`: a row of the tree or of a list given to the tool in hand, nothing held with it -
    /// no place under the pointer, no key, the least reach, no corner.
    #[must_use]
    pub fn off_view(on: Hit) -> Pick {
        Pick {
            on,
            at: PointerPlace::Off,
            modifiers: Modifiers::NONE,
            gesture: Gesture::Click,
            grab: GrabReach::least(),
            corner: None,
        }
    }

    /// Whether the pick stands on the sheet within its reach of `other`: a second click on the place of a node just
    /// put down, a click on the first node of a spline that closes it.
    #[must_use]
    pub fn same_place(&self, other: Point2) -> bool {
        match self.at {
            PointerPlace::Sheet(place) => self.grab.joins(place.at.distance(other)),
            PointerPlace::Space(_) | PointerPlace::Off => false,
        }
    }
}

/// The gesture a pick is part of: what lets a tool tell a drag from clicks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// A click (the second click of a double click too: the double click that follows it is an event of its own).
    Click,
    /// The press that starts a drag.
    DragBegin,
    /// The pointer moved while a drag holds.
    DragStep,
    /// The release that ends a drag.
    DragEnd,
    /// The pointer resting or moving with no button held.
    Rest,
    /// A frame of the view drawn while the tool animates ([`crate::Animates::EveryFrame`]), the pointer where it
    /// stands, this long after the frame before.
    Frame {
        /// The time since the frame before, a tenth of a second at most.
        since: Duration,
    },
}

/// The distance, mm, within which two places of a pick are one place: 8 points of the screen at the zoom of the pick,
/// at most [`tol::ONE_PLACE_MOST`] and at least the weld of a sketch's points ([`tol::WELD`]); and the zoom itself, for
/// a tool that names a thing by how far from it the pointer stands on the screen (the zone of a corner).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrabReach {
    reach: f64,
    mm_per_point: f64,
}

impl GrabReach {
    /// The reach at a zoom of `mm_per_point` millimetres of the model to one logical point of the screen. A zoom that
    /// is no number gives the least reach.
    #[must_use]
    pub fn at_zoom(mm_per_point: f64) -> GrabReach {
        let reach = GRAB_POINTS * mm_per_point;
        let least = tol::WELD.mm;
        if reach.is_nan() {
            return GrabReach::least();
        }
        GrabReach { reach: reach.clamp(least, tol::ONE_PLACE_MOST.mm), mm_per_point: mm_per_point.max(0.0) }
    }

    /// The least reach: only places welded together are one (a pick with no zoom, a check of a tool); no distance of
    /// the screen reaches anything.
    #[must_use]
    pub fn least() -> GrabReach {
        GrabReach { reach: tol::WELD.mm, mm_per_point: 0.0 }
    }

    /// How long `points` logical points of the screen are on the model at the zoom of the pick, mm; nought for a pick
    /// with no zoom.
    #[must_use]
    pub fn on_screen(&self, points: f64) -> f64 {
        points * self.mm_per_point
    }

    /// The reach, mm.
    #[must_use]
    pub fn reach(&self) -> f64 {
        self.reach
    }

    /// Whether two places `distance` mm apart are one place.
    #[must_use]
    pub fn joins(&self, distance: f64) -> bool {
        distance <= self.reach
    }
}

/// Where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PointerPlace {
    /// Over the 3D view, at this point of the world (on the work plane where nothing is hit).
    Space(Point3),
    /// Over the sheet of a sketch.
    Sheet(SheetPlace),
    /// Over neither (the tree, a panel).
    Off,
}

/// A point of the sheet of a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetPlace {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The point, in sketch units.
    pub at: Point2,
}
