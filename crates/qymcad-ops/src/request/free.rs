//! The requests on the free contours of a document ([`qymcad_doc::FreeContourRec`]): copies laid beside a contour by
//! an offset, a mirror and a row, the union, the cut and the common part of two closed contours laid as new contours,
//! a contour moved, turned and scaled in place, and contours deleted. Every number is a plain number, as the card of a
//! contour gives it.

use qymcad_doc::{ContourRec, FreeContourRec, Id, SketchRec};
use qymcad_math::{Angle, Length, Vec2};

/// A change of the free contours.
#[derive(Clone, Debug, PartialEq)]
pub enum FreeContourOp {
    /// The copies of a closed contour offset outwards or inwards, laid as new contours.
    Offset(FreeOffset),
    /// A copy of a contour mirrored across a line through its centre, laid as a new contour.
    Mirror(FreeMirror),
    /// Copies of a contour in a row, each a step further, laid as new contours.
    Row(FreeRow),
    /// The union, the cut or the common part of two closed contours, laid as new contours; the two stay.
    Combine(FreeCombine),
    /// A contour moved.
    Move(FreeMove),
    /// A contour turned about its centre.
    Turn(FreeTurn),
    /// A contour scaled about its centre.
    Scale(FreeScale),
    /// Contours deleted.
    Delete(FreeDelete),
}

/// A contour a copy or a combination is taken from: a free contour, or a contour of a sketch, read in the sketch's own
/// coordinates (the copies stand as free contours on the XY plane of the world at those coordinates, as the contours of
/// a sketch and the free ones shared one plane of the sheet).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContourFrom {
    /// A free contour.
    Free(Id<FreeContourRec>),
    /// A contour of a sketch.
    Sketch(SketchContourAt),
}

/// A contour of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SketchContourAt {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The contour.
    pub contour: Id<ContourRec>,
}

/// Which way an offset of a closed contour goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OffsetWay {
    /// Out of it: the copies enclose more.
    Outwards,
    /// Into it: the copies enclose less.
    Inwards,
}

/// The copies of a closed contour offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeOffset {
    /// The contour.
    pub contour: ContourFrom,
    /// How far.
    pub distance: Length,
    /// Which way.
    pub way: OffsetWay,
}

/// The line through the centre of a contour a mirror flips it across.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MirrorAcross {
    /// The upright line: left and right change places.
    Upright,
    /// The level line: top and bottom change places.
    Level,
}

/// A mirrored copy of a contour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeMirror {
    /// The contour.
    pub contour: ContourFrom,
    /// Across which line through its centre.
    pub across: MirrorAcross,
}

/// A row of copies of a contour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeRow {
    /// The contour.
    pub contour: ContourFrom,
    /// How many in the row, the contour counted: 2 or more.
    pub count: u32,
    /// The step from one to the next.
    pub step: Vec2,
}

/// How two closed contours are combined.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CombineHow {
    /// What the first covers and the second does not.
    Cut,
    /// What either covers.
    Union,
    /// What both cover.
    Intersect,
}

/// Two closed contours combined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeCombine {
    /// The first.
    pub first: ContourFrom,
    /// The second.
    pub second: ContourFrom,
    /// How.
    pub how: CombineHow,
}

/// A contour moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeMove {
    /// The contour.
    pub contour: Id<FreeContourRec>,
    /// By how much.
    pub by: Vec2,
}

/// A contour turned about its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeTurn {
    /// The contour.
    pub contour: Id<FreeContourRec>,
    /// The turn, counter-clockwise when positive.
    pub by: Angle,
}

/// A contour scaled about its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeScale {
    /// The contour.
    pub contour: Id<FreeContourRec>,
    /// The factor, above zero.
    pub factor: f64,
}

/// Free contours deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FreeDelete {
    /// The contours.
    pub contours: Vec<Id<FreeContourRec>>,
}
