//! The requests of the patterns of a sketch: a row, a grid of rows or a turn of copies of curves, its layout and the
//! pattern it makes or changes.

use qymcad_doc::{
    EntityRec, Id, PathFill, PathTurn, PatternRec, RowFrom, RowWay, SketchPointRec, SketchRec, ValueInput,
};
use qymcad_math::Point2;

/// One direction of a linear pattern of curves.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternRowBy {
    /// How many, the source counted.
    pub count: ValueInput,
    /// The distance from one copy to the next.
    pub spacing: ValueInput,
    /// The way the copies run.
    pub direction: RowDirectionBy,
}

/// The way a row of a linear pattern runs, as [`qymcad_doc::RowDirection`] stores it.
#[derive(Clone, Debug, PartialEq)]
pub struct RowDirectionBy {
    /// What the angle is measured from: an axis of the sketch or a line of it.
    pub from: RowFrom,
    /// The angle from it, in degrees, counter-clockwise.
    pub angle: ValueInput,
    /// Which way along it.
    pub way: RowWay,
}

/// A row of curves, or a grid of rows.
#[derive(Clone, Debug, PartialEq)]
pub struct LinearLayout {
    /// The first direction.
    pub first: PatternRowBy,
    /// The second direction, for a grid.
    pub second: Option<PatternRowBy>,
}

/// The layout of a pattern of curves.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternLayout {
    /// In a row, or a grid of rows. Boxed: two rows of values are many times the size of a circular layout.
    Linear(Box<LinearLayout>),
    /// Turned about a centre.
    Circular {
        /// The centre.
        centre: Point2,
        /// How many, the source counted.
        count: ValueInput,
        /// The angle the copies spread over.
        total_angle: ValueInput,
    },
    /// Along a path of curves of the sketch.
    Path(PathLayout),
}

/// Copies along a path, as [`qymcad_doc::PathPattern`] stores them.
#[derive(Clone, Debug, PartialEq)]
pub struct PathLayout {
    /// The curves of the path, joined end to end.
    pub path: Vec<Id<EntityRec>>,
    /// How many, the source counted.
    pub count: ValueInput,
    /// The distance along the path between copies.
    pub spacing: ValueInput,
    /// How the copies are spread.
    pub fill: PathFill,
    /// Whether the copies turn as the path does.
    pub turn: PathTurn,
    /// Which way along the path.
    pub way: RowWay,
}

/// A pattern of curves and points standing alone made, or changed when `pattern` names one.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchPattern {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The pattern changed; `None` makes a new one.
    pub pattern: Option<Id<PatternRec>>,
    /// The curves copied.
    pub source: Vec<Id<EntityRec>>,
    /// The points standing alone copied, a free point laid at the image of each, as [`super::MirrorItems::points`] does.
    pub points: Vec<Id<SketchPointRec>>,
    /// The layout.
    pub layout: PatternLayout,
}

/// A pattern of a sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternAt {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The pattern.
    pub pattern: Id<PatternRec>,
}
