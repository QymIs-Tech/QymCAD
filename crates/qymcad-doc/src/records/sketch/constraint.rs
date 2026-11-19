//! The constraints and dimensions of a sketch.
//!
//! A [`ConstraintRec`] is a [`ConstraintKind`] (geometry references only) and, for the eight kinds that measure, one
//! [`Dimension`] holding the typed value, whether it drives, and where its label stands. One struct for all eight, so
//! setting, evaluating, the driven switch and the label are written once. A dimension's identity is the id of its
//! record; every field that tells two dimensions apart (the axis of a distance, the sides of an edge distance) is in
//! its kind, never recovered from a sorted list of points.

use super::{
    ArcPoints, CurveSide, Deserialize, EllipseFrame, EllipseSpan, EntityRec, Id, LinePoints, Serialize, SketchPointRec,
};

use qymcad_math::{Angle, Length, Relative};

use crate::Value;

/// A constraint or a dimension of a sketch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ConstraintRec {
    /// The id; for a dimension, its identity (formulas and names address it as `ValueKey::Dimension(id)`).
    pub id: Id<ConstraintRec>,
    /// What it ties and how.
    pub kind: ConstraintKind,
    /// The value, mode and label of a dimension; `None` for a constraint that measures nothing. Present exactly for
    /// the kinds [`ConstraintKind::Distance`], [`ConstraintKind::Angle`], [`ConstraintKind::AngleLines`],
    /// [`ConstraintKind::Diameter`], [`ConstraintKind::DistancePL`], [`ConstraintKind::EdgeDistance`],
    /// [`ConstraintKind::CurveDistance`] and [`ConstraintKind::ArcLength`]; the audit checks it.
    pub dimension: Option<Dimension>,
}

impl ConstraintRec {
    /// The dimension this record carries, if it is one.
    #[must_use]
    pub fn dimension(&self) -> Option<&Dimension> {
        self.dimension.as_ref()
    }
}

/// What a dimension holds besides the geometry it measures.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dimension {
    /// The typed value: a length in sketch units, an angle in degrees ([`ConstraintKind::Angle`],
    /// [`ConstraintKind::AngleLines`]), a radius or a diameter as [`RoundSize`] says.
    pub value: Value,
    /// Whether it holds the geometry or only shows what it measures.
    pub mode: DimMode,
    /// Where its label stands, relative to the geometry it measures.
    pub label: DimLabel,
    /// THE FORMULA A REFERENCE KEEPS for when it drives again: what it was typed as while it drove, its value standing
    /// at what it measures meanwhile - the released dimension kept its `expr` beside the number it measured, and the
    /// formula drove again when the dimension did. `None` for a driving dimension and a reference never typed as a
    /// formula. Renamed with the names it reads; never worked out while kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept: Option<qymcad_value::Formula>,
}

/// Whether a dimension drives the geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DimMode {
    /// It holds the geometry at its value.
    Driving,
    /// A reference: it constrains nothing and shows the measured value. Laid where a driving one would be redundant.
    Driven,
}

/// Where the label of a dimension stands, in sketch units and shares only, so it follows the geometry it measures and
/// looks the same at every zoom. The view chooses the place of a label left at the defaults.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct DimLabel {
    /// How far the dimension line or arc stands from what it measures.
    pub stand: LabelStand,
    /// Where the text stands along the dimension line or arc.
    pub along: LabelAlong,
}

/// How far the dimension line or arc of a dimension stands from what it measures.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LabelStand {
    /// Where the view puts it.
    Default,
    /// A distance in sketch units: the shift of a linear dimension's line square to what it measures, or the radius
    /// of an angle's or an arc length's arc from its vertex or centre.
    Off(Length),
    /// The direction of a radius or diameter leader from the centre, in the sketch plane.
    Toward(Angle),
}

/// Where the text of a dimension stands along its line or arc.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum LabelAlong {
    /// In the middle (on the bisector of an angle), or on a shelf past the second arrow when it does not fit between
    /// the arrows; on the shelf past the knee for a radius or a diameter.
    Default,
    /// A share of the line from its first end (of an angle, from its first side towards its second): 0.5 in the
    /// middle, below 0 or above 1 past an arrow, the line then running on to the text as a shelf. A share rather than
    /// a direction, so the label keeps its place when the sides turn.
    Share(Relative),
}

/// What a constraint ties, by the points and curves of its sketch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ConstraintKind {
    /// Pins a point where it stands at the solve. It carries no coordinates: a tool that moves a pinned point first
    /// and solves after gets a pin satisfied at the new place, so editing tools leave pinned points alone.
    Fixed {
        /// The pinned point.
        point: Id<SketchPointRec>,
    },
    /// The radius of the circle about `centre` held as it stands: what a fix of a whole circle holds besides its
    /// centre, as a fix of an arc holds its centre and its ends. Like a pin it carries no value of its own.
    FixedRadius {
        /// The centre of the circle.
        centre: Id<SketchPointRec>,
    },
    /// Two points share one height (equal y).
    Horizontal {
        /// The first point.
        first: Id<SketchPointRec>,
        /// The second point.
        second: Id<SketchPointRec>,
    },
    /// Two points share one vertical (equal x).
    Vertical {
        /// The first point.
        first: Id<SketchPointRec>,
        /// The second point.
        second: Id<SketchPointRec>,
    },
    /// The turn of a rectangle: its side stands at `turn` to the X axis. The rectangle holds it itself; it is never
    /// drawn nor typed. A dragged corner changes the size and leaves the turn, the Rotate tool changes the turn, and an
    /// angle dimension put on a side takes its place. Without it a rectangle held by parallel and square sides turned
    /// under a dragged corner.
    Orientation {
        /// The side.
        side: LinePoints,
        /// Its turn from the X axis.
        turn: Angle,
    },
    /// Two points coincide.
    Coincident {
        /// The first point.
        first: Id<SketchPointRec>,
        /// The second point.
        second: Id<SketchPointRec>,
    },
    /// Dimension: the distance between two points, measured along `axis`.
    Distance {
        /// The first point.
        first: Id<SketchPointRec>,
        /// The second point.
        second: Id<SketchPointRec>,
        /// What is measured; part of the dimension's identity.
        axis: DistanceAxis,
    },
    /// Two segments are parallel.
    Parallel {
        /// The first segment.
        first: LinePoints,
        /// The second segment.
        second: LinePoints,
    },
    /// Two segments are perpendicular.
    Perpendicular {
        /// The first segment.
        first: LinePoints,
        /// The second segment.
        second: LinePoints,
    },
    /// Two segments have equal length.
    Equal {
        /// The first segment.
        first: LinePoints,
        /// The second segment.
        second: LinePoints,
    },
    /// Dimension: the angle at `vertex` between the rays to `from` and to `to`, in degrees.
    Angle {
        /// The end of the first ray.
        from: Id<SketchPointRec>,
        /// The vertex.
        vertex: Id<SketchPointRec>,
        /// The end of the second ray.
        to: Id<SketchPointRec>,
    },
    /// Two segments lie on one straight line.
    Collinear {
        /// The first segment.
        first: LinePoints,
        /// The second segment.
        second: LinePoints,
    },
    /// A point is the midpoint of a segment.
    Midpoint {
        /// The point.
        point: Id<SketchPointRec>,
        /// The segment.
        of: LinePoints,
    },
    /// A point is the midpoint of an arc: on its circle, halfway along its sweep. A kind of its own, so the solve
    /// never has to guess whether two points name the ends of a line or of an arc.
    MidpointOnArc {
        /// The point.
        point: Id<SketchPointRec>,
        /// The arc.
        of: ArcPoints,
    },
    /// A line touches the circle about `centre`. The radius is the circle's solver variable when the centre has one.
    Tangent {
        /// The line.
        line: LinePoints,
        /// The centre of the circle or arc.
        centre: Id<SketchPointRec>,
        /// The radius used when the centre carries no radius variable (an arc projected from a body).
        fallback_radius: Length,
    },
    /// Two circles or arcs touch: the distance of their centres is the sum of the radii, or their difference.
    CircleTangent {
        /// The centre of the first.
        first_centre: Id<SketchPointRec>,
        /// The centre of the second.
        second_centre: Id<SketchPointRec>,
        /// Whether they touch from outside or one inside the other.
        touch: Touch,
    },
    /// Two points are symmetric about a line.
    Symmetric {
        /// The first point.
        first: Id<SketchPointRec>,
        /// The second point.
        second: Id<SketchPointRec>,
        /// The axis of symmetry.
        axis: LinePoints,
    },
    /// A point lies on the infinite line through a segment: an edge, an axis or a construction line.
    PointOnLine {
        /// The point.
        point: Id<SketchPointRec>,
        /// The line.
        line: LinePoints,
    },
    /// Two circles or arcs have equal radii.
    EqualRadius {
        /// The centre of the first.
        first_centre: Id<SketchPointRec>,
        /// The centre of the second.
        second_centre: Id<SketchPointRec>,
    },
    /// A point lies on the circle or arc about `centre`. It also keeps the ends of an arc on its circle, as a
    /// constraint the arc holds itself by.
    PointOnCircle {
        /// The point.
        point: Id<SketchPointRec>,
        /// The centre of the circle.
        centre: Id<SketchPointRec>,
    },
    /// A point lies on an ellipse. It keeps the ends of an arc of an ellipse on it.
    PointOnEllipse {
        /// The point.
        point: Id<SketchPointRec>,
        /// The ellipse.
        ellipse: EllipseFrame,
    },
    /// A point lies on a curve of any kind: a spline above all, which has no equation of its own.
    PointOnCurve {
        /// The point.
        point: Id<SketchPointRec>,
        /// The curve.
        curve: CurveRef,
    },
    /// Two curves touch: they meet where they run the same way, on one side of each other.
    TangentCurves {
        /// The first curve.
        first: CurveRef,
        /// The second curve.
        second: CurveRef,
        /// Where they touched after the last solve, a parameter along each: the next solve takes the touching place
        /// nearest it, where two curves could touch at several places.
        near: Option<TouchPlaces>,
        /// The end of one of them the two touch at, where they touch at an end: the directions there are held alike,
        /// and the end is held on the other curve by a constraint of its own.
        at_end: Option<Id<SketchPointRec>>,
    },
    /// Two centres coincide. A kind of its own with its own glyph, not coincidence of ordinary points.
    Concentric {
        /// The first centre.
        first_centre: Id<SketchPointRec>,
        /// The second centre.
        second_centre: Id<SketchPointRec>,
    },
    /// Dimension: the angle between two segments that share no vertex, in degrees.
    AngleLines {
        /// The first segment.
        first: LinePoints,
        /// The second segment.
        second: LinePoints,
    },
    /// Dimension: the radius or the diameter of the circle or arc about `centre`.
    Diameter {
        /// The centre.
        centre: Id<SketchPointRec>,
        /// Whether the value is a radius or a diameter.
        size: RoundSize,
    },
    /// Dimension: the square distance from a point to the line through a segment. Covers point-to-line,
    /// line-to-parallel-line and distance-to-axis dimensions.
    DistancePL {
        /// The point.
        point: Id<SketchPointRec>,
        /// The line.
        line: LinePoints,
        /// The side of the line the point stands on, set where the dimension is laid and kept, as the released
        /// dimension kept it in the sign of its value: a step that carries the point across the line in one go does
        /// not turn the dimension over.
        #[serde(default)]
        side: CurveSide,
    },
    /// Dimension: the distance between two centres, each end taken at the centre or at the near or far edge of its
    /// circle. The residual is `dist(c1, c2) + s1 r1 + s2 r2 - value`, with `s` = -1 near, 0 centre, +1 far.
    EdgeDistance {
        /// The first end.
        first: EdgeEnd,
        /// The second end.
        second: EdgeEnd,
    },
    /// Dimension: the least distance between a point or a curve and a curve of any kind: to a line, to the whole
    /// straight it lies on; between two curves, where they run the same way.
    CurveDistance {
        /// The point or curve measured from.
        from: CurveRef,
        /// The curve measured to.
        to: CurveRef,
    },
    /// Dimension: the length of an arc, radius times swept angle.
    ArcLength {
        /// The arc.
        arc: ArcPoints,
    },
}

/// What a distance dimension measures; chosen by the cursor position while it is placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DistanceAxis {
    /// The straight distance |AB|.
    Aligned,
    /// Along X: |dx|.
    Horizontal,
    /// Along Y: |dy|.
    Vertical,
}

/// Whether two circles touch from outside or one inside the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Touch {
    /// From outside: the centres are r1 + r2 apart.
    External,
    /// One inside the other: the centres are |r1 - r2| apart.
    Internal,
}

/// Where two curves touched after the last solve: a parameter along each.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TouchPlaces {
    /// The parameter along the first curve.
    pub first: f64,
    /// The parameter along the second curve.
    pub second: f64,
}

/// Whether a radius or a diameter dimension holds the radius or the diameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RoundSize {
    /// The value is the radius.
    Radius,
    /// The value is the diameter.
    Diameter,
}

/// One end of an edge distance: a centre and where on its circle the distance is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EdgeEnd {
    /// The centre.
    pub centre: Id<SketchPointRec>,
    /// Where on the circle about it.
    pub side: EdgeSide,
}

/// Where on a circle an edge distance is taken; part of the dimension's identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EdgeSide {
    /// At the centre: an ordinary point.
    Centre,
    /// At the edge nearer the other end.
    Near,
    /// At the edge farther from the other end.
    Far,
}

/// A curve as a constraint refers to it: by the points it stands on, so the solver moves the curve by moving them. A
/// spline is referred to by its id and read off the sketch as it stands when the sketch is solved: a constraint that
/// kept a copy of the nodes held the curve as it was laid and lost it once the curve was trimmed, a node of it went or
/// a handle was dragged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum CurveRef {
    /// A point, where a dimension is measured from a point to a curve.
    Point {
        /// The point.
        point: Id<SketchPointRec>,
    },
    /// A line by its ends, taken as the whole straight it lies on.
    Line(LinePoints),
    /// A circle or arc taken as its whole circle, by its centre (the radius is the centre's solver variable).
    Round {
        /// The centre.
        centre: Id<SketchPointRec>,
    },
    /// An arc as it is drawn between its ends, where a dimension measures to the arc itself and not its circle.
    Arc(ArcPoints),
    /// An ellipse by its frame: whole, or as drawn between the ends of its span where it is an arc of one.
    Oval {
        /// The frame.
        ellipse: EllipseFrame,
        /// The span of an arc of the ellipse; `None` for the whole ellipse.
        span: Option<EllipseSpan>,
    },
    /// A spline of the sketch, by its id.
    Spline {
        /// The spline.
        curve: Id<EntityRec>,
    },
}

impl ConstraintKind {
    /// Whether the constraint ties `point` ([`ConstraintKind::each_point`]).
    #[must_use]
    pub fn ties_point(&self, point: Id<SketchPointRec>) -> bool {
        let mut tied = false;
        self.each_point(&mut |p| tied |= p == point);
        tied
    }

    /// Hands every point the constraint ties to `f`, those inside its curve references included. A spline referred to
    /// by id stands on no point of its own here: its nodes belong to the curve.
    pub fn each_point(&self, f: &mut dyn FnMut(Id<SketchPointRec>)) {
        match self {
            ConstraintKind::Fixed { point } | ConstraintKind::FixedRadius { centre: point } => f(*point),
            ConstraintKind::Horizontal { first, second }
            | ConstraintKind::Vertical { first, second }
            | ConstraintKind::Coincident { first, second }
            | ConstraintKind::Distance { first, second, .. } => {
                f(*first);
                f(*second);
            }
            ConstraintKind::Orientation { side, .. } => line_points(side, f),
            ConstraintKind::Parallel { first, second }
            | ConstraintKind::Perpendicular { first, second }
            | ConstraintKind::Equal { first, second }
            | ConstraintKind::Collinear { first, second }
            | ConstraintKind::AngleLines { first, second } => {
                line_points(first, f);
                line_points(second, f);
            }
            ConstraintKind::Angle { from, vertex, to } => {
                f(*from);
                f(*vertex);
                f(*to);
            }
            ConstraintKind::Midpoint { point, of: line }
            | ConstraintKind::PointOnLine { point, line }
            | ConstraintKind::DistancePL { point, line, .. } => {
                f(*point);
                line_points(line, f);
            }
            ConstraintKind::Tangent { line, centre, .. } => {
                line_points(line, f);
                f(*centre);
            }
            ConstraintKind::CircleTangent { first_centre, second_centre, .. }
            | ConstraintKind::EqualRadius { first_centre, second_centre }
            | ConstraintKind::Concentric { first_centre, second_centre } => {
                f(*first_centre);
                f(*second_centre);
            }
            ConstraintKind::Symmetric { first, second, axis } => {
                f(*first);
                f(*second);
                line_points(axis, f);
            }
            ConstraintKind::PointOnCircle { point, centre } => {
                f(*point);
                f(*centre);
            }
            ConstraintKind::PointOnEllipse { point, ellipse } => {
                f(*point);
                ellipse_points(ellipse, f);
            }
            ConstraintKind::PointOnCurve { point, curve } => {
                f(*point);
                curve_points(curve, f);
            }
            ConstraintKind::TangentCurves { first, second, at_end, .. } => {
                curve_points(first, f);
                curve_points(second, f);
                if let Some(end) = at_end {
                    f(*end);
                }
            }
            ConstraintKind::CurveDistance { from, to } => {
                curve_points(from, f);
                curve_points(to, f);
            }
            ConstraintKind::Diameter { centre, .. } => f(*centre),
            ConstraintKind::EdgeDistance { first, second } => {
                f(first.centre);
                f(second.centre);
            }
            ConstraintKind::ArcLength { arc } => arc_points(arc, f),
            ConstraintKind::MidpointOnArc { point, of } => {
                f(*point);
                arc_points(of, f);
            }
        }
    }

    /// What the constraint measures, for the eight kinds that carry a dimension; `None` for a constraint that measures
    /// nothing. The one list of which kinds measure: the audit, the checks and the spec of a dimension read it.
    #[must_use]
    pub fn dimension_kind(&self) -> Option<DimensionKind> {
        match self {
            ConstraintKind::Distance { .. } => Some(DimensionKind::Distance),
            ConstraintKind::Angle { .. } => Some(DimensionKind::Angle),
            ConstraintKind::AngleLines { .. } => Some(DimensionKind::AngleLines),
            ConstraintKind::Diameter { .. } => Some(DimensionKind::Diameter),
            ConstraintKind::DistancePL { .. } => Some(DimensionKind::DistancePL),
            ConstraintKind::EdgeDistance { .. } => Some(DimensionKind::EdgeDistance),
            ConstraintKind::CurveDistance { .. } => Some(DimensionKind::CurveDistance),
            ConstraintKind::ArcLength { .. } => Some(DimensionKind::ArcLength),
            ConstraintKind::Fixed { .. }
            | ConstraintKind::FixedRadius { .. }
            | ConstraintKind::Horizontal { .. }
            | ConstraintKind::Vertical { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Coincident { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Equal { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::Midpoint { .. }
            | ConstraintKind::MidpointOnArc { .. }
            | ConstraintKind::Tangent { .. }
            | ConstraintKind::CircleTangent { .. }
            | ConstraintKind::Symmetric { .. }
            | ConstraintKind::PointOnLine { .. }
            | ConstraintKind::EqualRadius { .. }
            | ConstraintKind::PointOnCircle { .. }
            | ConstraintKind::PointOnEllipse { .. }
            | ConstraintKind::PointOnCurve { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::Concentric { .. } => None,
        }
    }

    /// Hands every point the constraint ties to `f` to be changed in place, in the order [`ConstraintKind::each_point`]
    /// gives them.
    pub fn each_point_mut(&mut self, f: &mut dyn FnMut(&mut Id<SketchPointRec>)) {
        match self {
            ConstraintKind::Fixed { point } | ConstraintKind::FixedRadius { centre: point } => f(point),
            ConstraintKind::Horizontal { first, second }
            | ConstraintKind::Vertical { first, second }
            | ConstraintKind::Coincident { first, second }
            | ConstraintKind::Distance { first, second, .. } => {
                f(first);
                f(second);
            }
            ConstraintKind::Orientation { side, .. } => line_points_mut(side, f),
            ConstraintKind::Parallel { first, second }
            | ConstraintKind::Perpendicular { first, second }
            | ConstraintKind::Equal { first, second }
            | ConstraintKind::Collinear { first, second }
            | ConstraintKind::AngleLines { first, second } => {
                line_points_mut(first, f);
                line_points_mut(second, f);
            }
            ConstraintKind::Angle { from, vertex, to } => {
                f(from);
                f(vertex);
                f(to);
            }
            ConstraintKind::Midpoint { point, of: line }
            | ConstraintKind::PointOnLine { point, line }
            | ConstraintKind::DistancePL { point, line, .. } => {
                f(point);
                line_points_mut(line, f);
            }
            ConstraintKind::Tangent { line, centre, .. } => {
                line_points_mut(line, f);
                f(centre);
            }
            ConstraintKind::CircleTangent { first_centre, second_centre, .. }
            | ConstraintKind::EqualRadius { first_centre, second_centre }
            | ConstraintKind::Concentric { first_centre, second_centre } => {
                f(first_centre);
                f(second_centre);
            }
            ConstraintKind::Symmetric { first, second, axis } => {
                f(first);
                f(second);
                line_points_mut(axis, f);
            }
            ConstraintKind::PointOnCircle { point, centre } => {
                f(point);
                f(centre);
            }
            ConstraintKind::PointOnEllipse { point, ellipse } => {
                f(point);
                ellipse_points_mut(ellipse, f);
            }
            ConstraintKind::PointOnCurve { point, curve } => {
                f(point);
                curve_points_mut(curve, f);
            }
            ConstraintKind::TangentCurves { first, second, at_end, .. } => {
                curve_points_mut(first, f);
                curve_points_mut(second, f);
                if let Some(end) = at_end {
                    f(end);
                }
            }
            ConstraintKind::CurveDistance { from, to } => {
                curve_points_mut(from, f);
                curve_points_mut(to, f);
            }
            ConstraintKind::Diameter { centre, .. } => f(centre),
            ConstraintKind::EdgeDistance { first, second } => {
                f(&mut first.centre);
                f(&mut second.centre);
            }
            ConstraintKind::ArcLength { arc } => arc_points_mut(arc, f),
            ConstraintKind::MidpointOnArc { point, of } => {
                f(point);
                arc_points_mut(of, f);
            }
        }
    }
}

impl ConstraintKind {
    /// Hands every curve the constraint refers to whole ([`CurveRef`]) to `f` to be changed in place, in the order of
    /// its fields: the curve a point lies on, the two curves that touch, the two ends of a least distance. What a
    /// step of a batch puts a curve an earlier step made in by.
    pub fn each_curve_mut(&mut self, f: &mut dyn FnMut(&mut CurveRef)) {
        match self {
            ConstraintKind::PointOnCurve { curve, .. } => f(curve),
            ConstraintKind::TangentCurves { first, second, .. } => {
                f(first);
                f(second);
            }
            ConstraintKind::CurveDistance { from, to } => {
                f(from);
                f(to);
            }
            ConstraintKind::Fixed { .. }
            | ConstraintKind::FixedRadius { .. }
            | ConstraintKind::Horizontal { .. }
            | ConstraintKind::Vertical { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Coincident { .. }
            | ConstraintKind::Distance { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Equal { .. }
            | ConstraintKind::Angle { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::Midpoint { .. }
            | ConstraintKind::MidpointOnArc { .. }
            | ConstraintKind::Tangent { .. }
            | ConstraintKind::CircleTangent { .. }
            | ConstraintKind::Symmetric { .. }
            | ConstraintKind::PointOnLine { .. }
            | ConstraintKind::EqualRadius { .. }
            | ConstraintKind::PointOnCircle { .. }
            | ConstraintKind::PointOnEllipse { .. }
            | ConstraintKind::Concentric { .. }
            | ConstraintKind::AngleLines { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::DistancePL { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::ArcLength { .. } => {}
        }
    }
}

/// What a dimension measures, by its kind alone, without the points it ties: what the spec of its value is chosen by,
/// so a check of a dimension not made yet needs no ids for points that do not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DimensionKind {
    /// [`ConstraintKind::Distance`].
    Distance,
    /// [`ConstraintKind::Angle`].
    Angle,
    /// [`ConstraintKind::AngleLines`].
    AngleLines,
    /// [`ConstraintKind::Diameter`].
    Diameter,
    /// [`ConstraintKind::DistancePL`].
    DistancePL,
    /// [`ConstraintKind::EdgeDistance`].
    EdgeDistance,
    /// [`ConstraintKind::CurveDistance`].
    CurveDistance,
    /// [`ConstraintKind::ArcLength`].
    ArcLength,
}

fn line_points(line: &LinePoints, f: &mut dyn FnMut(Id<SketchPointRec>)) {
    f(line.start);
    f(line.end);
}

fn arc_points(arc: &ArcPoints, f: &mut dyn FnMut(Id<SketchPointRec>)) {
    f(arc.centre);
    f(arc.start);
    f(arc.end);
}

fn ellipse_points(ellipse: &EllipseFrame, f: &mut dyn FnMut(Id<SketchPointRec>)) {
    f(ellipse.centre);
    f(ellipse.major);
    f(ellipse.minor);
}

fn curve_points(curve: &CurveRef, f: &mut dyn FnMut(Id<SketchPointRec>)) {
    match curve {
        CurveRef::Point { point } => f(*point),
        CurveRef::Line(line) => line_points(line, f),
        CurveRef::Round { centre } => f(*centre),
        CurveRef::Arc(arc) => arc_points(arc, f),
        CurveRef::Oval { ellipse, span } => {
            ellipse_points(ellipse, f);
            if let Some(span) = span {
                f(span.from);
                f(span.to);
            }
        }
        CurveRef::Spline { .. } => {}
    }
}

fn line_points_mut(line: &mut LinePoints, f: &mut dyn FnMut(&mut Id<SketchPointRec>)) {
    f(&mut line.start);
    f(&mut line.end);
}

fn arc_points_mut(arc: &mut ArcPoints, f: &mut dyn FnMut(&mut Id<SketchPointRec>)) {
    f(&mut arc.centre);
    f(&mut arc.start);
    f(&mut arc.end);
}

fn ellipse_points_mut(ellipse: &mut EllipseFrame, f: &mut dyn FnMut(&mut Id<SketchPointRec>)) {
    f(&mut ellipse.centre);
    f(&mut ellipse.major);
    f(&mut ellipse.minor);
}

fn curve_points_mut(curve: &mut CurveRef, f: &mut dyn FnMut(&mut Id<SketchPointRec>)) {
    match curve {
        CurveRef::Point { point } => f(point),
        CurveRef::Line(line) => line_points_mut(line, f),
        CurveRef::Round { centre } => f(centre),
        CurveRef::Arc(arc) => arc_points_mut(arc, f),
        CurveRef::Oval { ellipse, span } => {
            ellipse_points_mut(ellipse, f);
            if let Some(span) = span {
                f(&mut span.from);
                f(&mut span.to);
            }
        }
        CurveRef::Spline { .. } => {}
    }
}
