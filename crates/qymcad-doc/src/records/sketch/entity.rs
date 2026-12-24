//! The curves of a sketch and the groups of points they stand on. The kind of a curve is told apart here only; every
//! other reader takes a curve through the point groups named here or as the exact geometry it is (`qymcad_curve2`).

use super::{Deserialize, Id, Serialize, SketchPointRec};

use qymcad_math::{Length, Vec2};

use crate::Value;

/// A curve of a sketch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntityRec {
    /// The id.
    pub id: Id<EntityRec>,
    /// What curve it is and the points it stands on.
    pub kind: EntityKind,
    /// Whether it is geometry or a construction aid.
    pub usage: EntityUse,
}

/// Whether a curve is geometry or a construction aid. Geometry by default: what a file that does not say holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EntityUse {
    /// Geometry: it bounds contours and reaches profiles.
    #[default]
    Geometry,
    /// A construction aid: never part of a profile, only a support for snapping and constraints; drawn dashed. A
    /// construction line still bounds what Trim cuts.
    Construction,
}

/// The kinds of curve of a sketch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum EntityKind {
    /// A segment between two points.
    Line(LinePoints),
    /// An arc of a circle around a centre from its start to its end.
    Arc(ArcPoints),
    /// A whole circle around a centre.
    Circle {
        /// The centre.
        centre: Id<SketchPointRec>,
        /// The radius as the last solve left it. The solver holds it as a variable of the centre; a radius a person
        /// types is a dimension ([`crate::ConstraintKind::Diameter`]), not this field.
        radius: Length,
    },
    /// An ellipse, or an arc of one. A real analytic curve with five degrees of freedom, not a polygon: the semi-axes
    /// are kept perpendicular by a constraint the curve holds itself by; the major semi-axis is |centre - major|, the
    /// minor |centre - minor|, and its turn is the direction from the centre to the major end.
    Ellipse {
        /// The centre and the ends of the semi-axes.
        frame: EllipseFrame,
        /// The stretch an arc of the ellipse takes; `None` for the whole ellipse.
        span: Option<EllipseSpan>,
        /// The typed sizes and turn, where a person gave them. Boxed: three values are many times the size of the
        /// other kinds of curve.
        values: Box<EllipseValues>,
    },
    /// A cubic Hermite spline through its nodes, in order.
    Spline {
        /// The nodes with the tangents at each.
        nodes: Vec<SplineNode>,
        /// Whether the spline closes on itself.
        ends: SplineEnds,
    },
}

impl EntityKind {
    /// The centre a round curve is held by: the circle's or the arc's; `None` for a line, an ellipse or a spline.
    #[must_use]
    pub fn round_centre(&self) -> Option<Id<SketchPointRec>> {
        match self {
            EntityKind::Arc(arc) => Some(arc.centre),
            EntityKind::Circle { centre, .. } => Some(*centre),
            EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
        }
    }

    /// Every point the curve stands on: the ends of a line, the centre and ends of an arc, the centre of a circle, the
    /// centre and the ends of the axes of an ellipse with the ends of its span, the nodes of a spline. THE door for
    /// "which points does this curve hold", so a point is lone, shared or free to delete by one rule everywhere.
    #[must_use]
    pub fn points(&self) -> Vec<Id<SketchPointRec>> {
        let mut count = 0;
        self.each_point(|_| count += 1);
        let mut out = Vec::with_capacity(count);
        self.each_point(|point| out.push(point));
        out
    }

    /// Whether the curve stands on a point `asked` takes, with no list of its points made: asked of every curve of a
    /// drawing at every frame of a drag.
    #[must_use]
    pub fn stands_on(&self, asked: impl Fn(Id<SketchPointRec>) -> bool) -> bool {
        let mut stands = false;
        self.each_point(|point| stands = stands || asked(point));
        stands
    }

    /// Gives `take` every point of [`EntityKind::points`], in that order.
    pub fn each_point(&self, mut take: impl FnMut(Id<SketchPointRec>)) {
        match self {
            EntityKind::Line(line) => [line.start, line.end].into_iter().for_each(take),
            EntityKind::Arc(arc) => [arc.centre, arc.start, arc.end].into_iter().for_each(take),
            EntityKind::Circle { centre, radius: _ } => take(*centre),
            EntityKind::Ellipse { frame, span, values: _ } => {
                [frame.centre, frame.major, frame.minor].into_iter().for_each(&mut take);
                if let Some(span) = span {
                    [span.from, span.to].into_iter().for_each(take);
                }
            }
            EntityKind::Spline { nodes, ends: _ } => nodes.iter().map(|n| n.point).for_each(take),
        }
    }
}

/// A segment by its two ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LinePoints {
    /// The first end.
    pub start: Id<SketchPointRec>,
    /// The second end.
    pub end: Id<SketchPointRec>,
}

/// An arc of a circle by its centre and its ends, run from `start` to `end` the way `turning` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArcPoints {
    /// The centre.
    pub centre: Id<SketchPointRec>,
    /// The end the arc starts at.
    pub start: Id<SketchPointRec>,
    /// The end the arc finishes at.
    pub end: Id<SketchPointRec>,
    /// The way the arc runs from `start` to `end`.
    pub turning: Turning,
}

/// The way an arc runs from its first end to its second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Turning {
    /// Counter-clockwise: the positive direction of the sketch plane.
    CounterClockwise,
    /// Clockwise.
    Clockwise,
}

/// The frame of an ellipse: its centre and the ends of its two semi-axes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EllipseFrame {
    /// The centre.
    pub centre: Id<SketchPointRec>,
    /// The end of the major semi-axis.
    pub major: Id<SketchPointRec>,
    /// The end of the minor semi-axis.
    pub minor: Id<SketchPointRec>,
}

/// The stretch of an ellipse an arc of it takes: from point `from` to point `to`, both held on the ellipse. The arc
/// runs between their eccentric angles - the angle `t` of the point `c + a cos t u + b sin t v` of an ellipse of
/// semi-axes `a`, `b` along `u` (to its major end) and `v` (to its minor end) - the way `turning` goes:
/// counter-clockwise is the way `t` grows, from the major end towards the minor one. Taken through a mirror the axes
/// turn over, and the arc with them, so the turning stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EllipseSpan {
    /// The point the arc starts at.
    pub from: Id<SketchPointRec>,
    /// The point the arc finishes at.
    pub to: Id<SketchPointRec>,
    /// The way the arc runs by the eccentric angle.
    pub turning: Turning,
}

/// The numbers of an ellipse a person may type. A size or turn with no value is held by the geometry alone and reads
/// as a reference; one with a value is imposed on the frame by the solve.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EllipseValues {
    /// The full width along the major axis (twice the major semi-axis).
    pub width: Option<Value>,
    /// The full height along the minor axis (twice the minor semi-axis).
    pub height: Option<Value>,
    /// The turn of the major axis from the sketch's X axis, in degrees.
    pub turn: Option<Value>,
}

/// A node of a spline with the tangents the curve arrives and leaves by, as Hermite vectors dP/dt of the spans on
/// either side. A spline cut inside a span keeps its shape only with the two pieces of that span scaled apart, which is
/// why a node may leave by a vector other than the one it arrives by. Dragging a handle sets both, so the node stays
/// smooth.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SplineNode {
    /// The point the curve passes through.
    pub point: Id<SketchPointRec>,
    /// The tangent the span before the node ends with.
    pub arrive: ArriveTangent,
    /// The tangent the span after the node starts with.
    pub leave: LeaveTangent,
}

/// The tangent a spline arrives at a node by.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ArriveTangent {
    /// The automatic Catmull-Rom tangent, which follows the neighbouring nodes.
    Automatic,
    /// A tangent the person gave.
    Given(Vec2),
}

/// The tangent a spline leaves a node by.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LeaveTangent {
    /// The one it arrives by: the node is smooth.
    AsArrived,
    /// A tangent of its own.
    Given(Vec2),
}

/// Whether a spline closes on itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SplineEnds {
    /// The last node does not join the first.
    Open,
    /// The curve is a loop.
    Closed,
}
