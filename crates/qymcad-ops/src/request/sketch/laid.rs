//! The requests that touch up what is laid in a sketch already: a reference point made on a curve for a dimension or
//! a constraint, a dimension switched between a radius and a diameter or between the edges of its circles, a note
//! moved, the tangent of a node of a spline set by its handle, and the close points of curves stitched into one.

use qymcad_doc::{
    ComponentRec, ConstraintRec, EdgeSide, EntityRec, Id, NoteRec, PointMade, RoundSize, SketchPointRec, SketchRec,
};
use qymcad_math::{Length, Point2, Vec2};

/// A point made on a curve where a dimension, a three-point angle or a tangency needs a point the sketch does not
/// hold: a point of the sketch like any other, held at its place by the constraints that keep it there, so what is laid
/// on it follows the curve. A point held there already is not made twice: the request is refused, and
/// [`crate::reference_point`] names the one held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReferencePoint {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// Where on which curve.
    pub at: Reference,
    /// Who the point is made for: drawn (a constraint stands on it as on any point), or for a dimension, its own.
    pub made: PointMade,
}

/// A place on a curve a reference point stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reference {
    /// The middle of a line or of an arc, held there by a midpoint constraint.
    Middle(Id<EntityRec>),
    /// A quadrant of a circle or of an arc: where a centre line of it crosses it, held on the curve and level with its
    /// centre (right, left) or upright of it (top, bottom). A quadrant an arc does not reach has no point.
    Quadrant {
        /// The circle or the arc.
        curve: Id<EntityRec>,
        /// Which quadrant.
        side: QuadrantSide,
    },
}

/// A quadrant of a round curve, along the axes of the sketch from its centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum QuadrantSide {
    /// Along +X.
    Right,
    /// Along +Y.
    Top,
    /// Along -X.
    Left,
    /// Along -Y.
    Bottom,
}

/// A dimension laid switched to measure the same geometry another way, the geometry staying where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwitchDimension {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The dimension.
    pub constraint: Id<ConstraintRec>,
    /// What it measures now.
    pub to: DimSwitch,
}

/// What a dimension switched measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DimSwitch {
    /// A radius or diameter dimension holds the radius or the diameter: its value is halved or doubled with it (a
    /// formula kept as a term of its own, `(d) / 2`), so the circle keeps its size.
    Round(RoundSize),
    /// A gap between circles is taken at these places of its ends: its value becomes what the geometry measures there,
    /// so nothing moves, and a formula it held is let go.
    Gap(GapSides),
}

/// Where on its circle each end of a gap is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GapSides {
    /// The first end.
    pub first: EdgeSide,
    /// The second end.
    pub second: EdgeSide,
}

/// A note moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveNote {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The note.
    pub note: Id<NoteRec>,
    /// Where it stands now.
    pub to: Point2,
}

/// The tangent of a node of a spline set: what a drag of the node's handle writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NodeTangent {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The spline.
    pub spline: Id<EntityRec>,
    /// The node, by the point it passes through.
    pub node: Id<SketchPointRec>,
    /// The tangent now.
    pub tangent: TangentGiven,
}

/// The tangent a node of a spline is given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TangentGiven {
    /// The automatic one, which follows the neighbouring nodes.
    Automatic,
    /// This Hermite vector, the curve arriving and leaving by it so the node stays smooth: the span taken as a unit of
    /// its own parameter, what the handle of the node is drawn by.
    Given(Vec2),
}

/// The points of curves standing within `within` of each other made one, as two ends tied by a coincidence are: a
/// corner drawn as two points a hair apart becomes a corner of the regions and of a rounding. Two centres, two ends
/// of one curve, a point of the frame and two driven points stay apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stitch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// How near two points stand to be made one.
    pub within: Length,
}

/// A sketch moved into another component: its node keeps its id, its name and its place in the order of building,
/// so what is drawn in it and what stands on it stay as they are. A sketch on a face of a body cannot leave the
/// component of that body, and one read by a node of its component would leave that node reading across components:
/// both are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveSketch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The component it goes into.
    pub into: Id<ComponentRec>,
}
