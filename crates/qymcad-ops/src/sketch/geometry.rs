//! A sketch read as geometry: where a point stands and the two ends of a curve. The exact curve of a stored curve
//! ([`qymcad_doc::SketchRec::curve`]) and the points it stands on ([`qymcad_doc::EntityKind::points`]) are the
//! document's own doors, so a trim, a corner and the regions agree on what a stored curve is.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{
    ConstraintKind, CurveRef, CurveSide, EntityKind, EntityRec, Id, LinePoints, SketchPointRec, SketchRec, SplineEnds,
};
use qymcad_math::Point2;

/// A NEW DIMENSION OF `point` FROM THE LINE `line`, on the side of the line the point stands on in the sketch now
/// ([`CurveSide::of`]): the one rule a dimension laid by the operations takes its side by. A point or a line not in the
/// sketch puts it on the left.
pub(super) fn point_from_line(sketch: &SketchRec, point: Id<SketchPointRec>, line: LinePoints) -> ConstraintKind {
    let side = sketch
        .segment(line)
        .zip(sketch.point_at(point))
        .map_or(CurveSide::Left, |(segment, at)| CurveSide::of(segment, at));
    ConstraintKind::DistancePL { point, line, side }
}

/// How far `at` stands from the infinite line through the segment `line` of the sketch; `None` for a segment of no
/// length or one whose points are not there.
pub(super) fn off_line(sketch: &SketchRec, at: Point2, line: LinePoints) -> Option<f64> {
    let segment = Segment2 { from: sketch.point_at(line.start)?, to: sketch.point_at(line.end)? };
    (segment.to - segment.from).unit()?;
    Some(segment.line_distance(at))
}

/// A line of a sketch and the straight a distance to it is measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineFrom {
    /// The line.
    pub line: LinePoints,
    /// The straight.
    pub from: LinePoints,
}

/// THE END of `pair`'s line a distance from its straight is measured at: the end farther from the straight, so the
/// value of a distance from a line lying on the straight is never a degenerate zero; the start where the places are
/// not known. What the dimension tool measures between a line and an axis and a dimension on a body edge measures from
/// a straight both read.
#[must_use]
pub fn farther_end(sketch: &SketchRec, pair: LineFrom) -> Id<SketchPointRec> {
    let LineFrom { line, from } = pair;
    let gap = |point| sketch.point_at(point).and_then(|at| off_line(sketch, at, from)).unwrap_or(0.0);
    if gap(line.end) > gap(line.start) { line.end } else { line.start }
}

/// The two ends of an open curve: the point its run starts at and the one it ends at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndIds {
    /// Where the curve starts.
    pub start: Id<SketchPointRec>,
    /// Where it ends.
    pub end: Id<SketchPointRec>,
}

impl EndIds {
    /// Whether `point` is one of the two ends.
    #[must_use]
    pub fn has(self, point: Id<SketchPointRec>) -> bool {
        self.start == point || self.end == point
    }
}

/// The ends of a curve, in the order its exact curve runs; `None` for a whole circle or ellipse or a closed spline.
#[must_use]
pub fn ends_of(kind: &EntityKind) -> Option<EndIds> {
    match kind {
        EntityKind::Line(line) => Some(EndIds { start: line.start, end: line.end }),
        EntityKind::Arc(arc) => Some(EndIds { start: arc.start, end: arc.end }),
        EntityKind::Circle { .. } => None,
        EntityKind::Ellipse { span, .. } => span.map(|s| EndIds { start: s.from, end: s.to }),
        EntityKind::Spline { nodes, ends } => match ends {
            SplineEnds::Closed => None,
            SplineEnds::Open => Some(EndIds { start: nodes.first()?.point, end: nodes.last()?.point }),
        },
    }
}

/// The curve `curve` of kind `kind` as a constraint or a distance refers to it: an arc as it is drawn, a circle as its
/// whole round, an ellipse with its span.
pub(super) fn curve_ref(kind: &EntityKind, curve: Id<EntityRec>) -> CurveRef {
    match kind {
        EntityKind::Line(line) => CurveRef::Line(*line),
        EntityKind::Arc(arc) => CurveRef::Arc(*arc),
        EntityKind::Circle { centre, .. } => CurveRef::Round { centre: *centre },
        EntityKind::Ellipse { frame, span, .. } => CurveRef::Oval { ellipse: *frame, span: *span },
        EntityKind::Spline { .. } => CurveRef::Spline { curve },
    }
}

/// The two axis lines of the sketch, from the anchor to each guide.
pub(super) fn axes(sketch: &SketchRec) -> [LinePoints; 2] {
    let f = sketch.frame;
    [LinePoints { start: f.anchor, end: f.x_guide }, LinePoints { start: f.anchor, end: f.y_guide }]
}

/// How far a line is run on past each end to stand for its whole straight: past the largest sheet a sketch is drawn on
/// (10 m), as the corner door takes a line.
const WHOLE_LINE: f64 = 1e4;

/// The segment `line` run on [`WHOLE_LINE`] past each end, for the crossings of its whole straight; `None` for two
/// ends at one place.
pub(super) fn whole_line(line: Segment2) -> Option<Curve> {
    let Segment2 { from, to } = line;
    let reach = (to - from).unit()?.get() * WHOLE_LINE;
    Some(Curve::Line(Segment2 { from: from - reach, to: to + reach }))
}
