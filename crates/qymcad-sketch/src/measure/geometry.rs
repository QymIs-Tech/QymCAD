//! The numbers a dimension is laid with, read off the sketch as it stands: the value it measures (what the field
//! offers before anything is typed), which way a distance measures by where its label is put, how far its line stands
//! off, and the angle between two lines taken as their opening. The one job owned here: a dimension laid untouched
//! holds what the sketch already measures, so laying it moves nothing.

use qymcad_curve2::Segment2;
use qymcad_doc::{
    ConstraintKind, CurveSide, DimLabel, DistanceAxis, Id, LabelAlong, LabelStand, LinePoints, SketchPointRec,
};
use qymcad_math::{Angle, Length, Point2, tol};
use qymcad_ops::{LineFrom, SketchApart, farther_end, least_distance};

use super::shared::{Sheet, Straight, StraightOf};

/// How much more one way the label must lie than the other for a distance to measure only that way: to the side
/// gives the upright distance, above or below the level one, anything between the length along the line. 1.7 is
/// the ratio the placing of a distance was tuned to by hand (about 60 deg from the line).
const ONE_WAY: f64 = 1.7;

/// Below this share of the length along the line a distance across one axis measures nothing, and the other axis is
/// taken, then the length: led to the side of a level line a distance turned upright and measured 0.0, drawn red.
const NOTHING_ACROSS: f64 = 1e-3;

/// The two ends of a straight, as they stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Ends {
    /// The first end.
    pub(super) start: Point2,
    /// The second end.
    pub(super) end: Point2,
}

impl Ends {
    /// The way from the first end to the second, unscaled.
    fn run(self) -> Point2 {
        Point2 { x: self.end.x - self.start.x, y: self.end.y - self.start.y }
    }

    /// The length.
    fn length(self) -> f64 {
        self.start.distance(self.end)
    }
}

/// Which way a distance between `a` and `b` measures when its label is put at `place`.
pub(super) fn axis_by_place(between: Ends, place: Option<Point2>) -> DistanceAxis {
    let Some(place) = place else { return DistanceAxis::Aligned };
    let mid = between.start.lerp(between.end, 0.5);
    let off_x = (place.x - mid.x).abs();
    let off_y = (place.y - mid.y).abs();
    let wanted = if off_x > off_y * ONE_WAY {
        DistanceAxis::Vertical
    } else if off_y > off_x * ONE_WAY {
        DistanceAxis::Horizontal
    } else {
        return DistanceAxis::Aligned;
    };
    let other = if wanted == DistanceAxis::Vertical { DistanceAxis::Horizontal } else { DistanceAxis::Vertical };
    let nothing = NOTHING_ACROSS * between.length();
    if along(between, wanted) > nothing {
        wanted
    } else if along(between, other) > nothing {
        other
    } else {
        DistanceAxis::Aligned
    }
}

/// The distance between two points along `axis`.
fn along(between: Ends, axis: DistanceAxis) -> f64 {
    match axis {
        DistanceAxis::Aligned => between.length(),
        DistanceAxis::Horizontal => (between.start.x - between.end.x).abs(),
        DistanceAxis::Vertical => (between.start.y - between.end.y).abs(),
    }
}

/// The signed distance of `p` from the straight through `line`, positive to its left; `None` for a line whose ends
/// stand at one place.
fn across(p: Point2, line: Ends) -> Option<f64> {
    let length = line.length();
    let run = line.run();
    (length > tol::SAME_POINT.mm).then(|| (run.x * (p.y - line.start.y) - run.y * (p.x - line.start.x)) / length)
}

/// Two straights as they stand, in the order picked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TwoEnds {
    /// The first.
    pub(super) first: Ends,
    /// The second.
    pub(super) second: Ends,
}

/// Whether two straights run the same way for a dimension.
pub(super) fn parallel(pair: TwoEnds) -> bool {
    let TwoEnds { first, second } = pair;
    let u = first.run();
    let v = second.run();
    let lengths = first.length() * second.length();
    lengths > tol::SAME_POINT.mm && ((u.x * v.y - u.y * v.x) / lengths).abs() < tol::DIMENSION_PARALLEL
}

/// The ends of a line as they stand.
pub(super) fn ends(sheet: Sheet<'_>, line: LinePoints) -> Option<Ends> {
    Some(Ends { start: sheet.at(line.start)?, end: sheet.at(line.end)? })
}

/// Where the straights through two lines cross; `None` for two that run the same way.
fn crossing(pair: TwoEnds) -> Option<Point2> {
    let TwoEnds { first, second } = pair;
    let u = first.run();
    let v = second.run();
    let det = u.x * v.y - u.y * v.x;
    if det.abs() <= tol::DIRECTION {
        return None;
    }
    let w = Point2 { x: second.start.x - first.start.x, y: second.start.y - first.start.y };
    let t = (w.x * v.y - w.y * v.x) / det;
    Some(Point2 { x: first.start.x + u.x * t, y: first.start.y + u.y * t })
}

/// Two lines of an angle, each run outwards from where they cross.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sides {
    /// The first line.
    pub(super) first: LinePoints,
    /// The second line.
    pub(super) second: LinePoints,
}

/// The two lines of an angle with each run outwards from where they cross, so the angle laid is the opening the eye
/// sees between the segments and not its supplement (150 deg where the eye sees 30); `None` for two lines that run
/// the same way.
pub(super) fn outward(sheet: Sheet<'_>, sides: Sides) -> Option<Sides> {
    let one = ends(sheet, sides.first)?;
    let two = ends(sheet, sides.second)?;
    let vertex = crossing(TwoEnds { first: one, second: two })?;
    let out = |line: LinePoints, at: Ends| {
        if vertex.distance(at.end) >= vertex.distance(at.start) {
            line
        } else {
            LinePoints { start: line.end, end: line.start }
        }
    };
    Some(Sides { first: out(sides.first, one), second: out(sides.second, two) })
}

/// Where the label of a dimension stands when it is put at `place`: the line of a distance shifted square to what it
/// measures, the leader of a distance to a line along the line, the arc of an angle at the distance of `place` from
/// its vertex, the leader of a radius or a diameter turned to `place`; the place the view chooses for anything else, or when no place is given.
pub(super) fn label(sheet: Sheet<'_>, kind: &ConstraintKind, place: Option<Point2>) -> DimLabel {
    let free = DimLabel { stand: LabelStand::Default, along: LabelAlong::Default };
    let Some(place) = place else { return free };
    if let ConstraintKind::Diameter { centre, .. } = kind {
        // the leader of a radius or a diameter turns to where the label is put, its caption on the shelf past the knee
        let toward = sheet
            .at(*centre)
            .and_then(|c| (place - c).unit())
            .map(|way| Angle::radians(way.get().y.atan2(way.get().x)));
        return toward.map_or(free, |angle| DimLabel { stand: LabelStand::Toward(angle), along: LabelAlong::Default });
    }
    let stand = match kind {
        ConstraintKind::Distance { first, second, axis } => {
            ends(sheet, LinePoints { start: *first, end: *second }).and_then(|between| stand_off(between, *axis, place))
        }
        ConstraintKind::DistancePL { point, line, .. } => leader_stand(sheet, *point, *line, place),
        ConstraintKind::AngleLines { first, second } => ends(sheet, *first)
            .and_then(|one| crossing(TwoEnds { first: one, second: ends(sheet, *second)? }))
            .map(|vertex| vertex.distance(place)),
        ConstraintKind::Angle { from: _, vertex, to: _ } => sheet.at(*vertex).map(|vertex| vertex.distance(place)),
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
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => None,
    };
    stand.map_or(free, |off| DimLabel { stand: LabelStand::Off(Length::mm(off)), along: LabelAlong::Default })
}

/// How far the line of a distance between `between` measured along `axis` stands off to reach `place`.
fn stand_off(between: Ends, axis: DistanceAxis, place: Point2) -> Option<f64> {
    let mid = between.start.lerp(between.end, 0.5);
    match axis {
        // a positive stand is down, right, or to the right of the way, as the layout of the pick reads it
        DistanceAxis::Horizontal => Some(mid.y - place.y),
        DistanceAxis::Vertical => Some(place.x - mid.x),
        DistanceAxis::Aligned => across(place, between).map(|left| -left),
    }
}

/// How far along its line the leader of a distance from `point` to `line` runs to reach `place`.
fn leader_stand(sheet: Sheet<'_>, point: Id<SketchPointRec>, line: LinePoints, place: Point2) -> Option<f64> {
    let p = sheet.at(point)?;
    let line = ends(sheet, line)?;
    let length = line.length();
    let run = line.run();
    let share = |q: Point2| ((q.x - line.start.x) * run.x + (q.y - line.start.y) * run.y) / length;
    (length > tol::SAME_POINT.mm).then(|| share(place) - share(p))
}

/// The least distance between two points or curves of the sheet, as the solver holds it.
fn least(sheet: Sheet<'_>, sides: SketchApart<'_>) -> Option<f64> {
    least_distance(sheet.rec(), &sheet.made(), sides)
}

/// What a dimension of `kind` measures on the sketch as it stands, points the step will make read as its points; `None`
/// where the sketch alone does not tell. The one measure of a dimension ([`qymcad_ops::dimension_measure`], its row of
/// the solver); a distance between curves is the least distance the solver holds ([`least_distance`]).
pub(super) fn measured(sheet: Sheet<'_>, kind: &ConstraintKind) -> Option<f64> {
    if let ConstraintKind::CurveDistance { from, to } = kind {
        return least(sheet, SketchApart { from, to });
    }
    qymcad_ops::dimension_measure(sheet.rec(), &sheet.made(), kind)
}

/// Two straights picked, in the order picked.
#[derive(Clone, Copy)]
pub(super) struct TwoStraights {
    /// The first.
    pub(super) one: Straight,
    /// The second.
    pub(super) two: Straight,
}

/// A DIMENSION OF `point` FROM THE LINE `line`, on the side of the line the point stands on the sheet now
/// ([`CurveSide::of`]): what a point and a line picked, two parallel lines and a line and an axis lay. `None` where a
/// point is not on the sheet.
pub(super) fn point_from_line(sheet: Sheet<'_>, point: Id<SketchPointRec>, line: LinePoints) -> Option<ConstraintKind> {
    let ends = ends(sheet, line)?;
    let side = CurveSide::of(Segment2 { from: ends.start, to: ends.end }, sheet.at(point)?);
    Some(ConstraintKind::DistancePL { point, line, side })
}

/// The distance two straights make: from a line to an axis, the end of the line farther from the axis measured so the
/// value is never a degenerate zero; between two parallel lines, from the first end of the first to the second;
/// nothing between two lines that cross or two axes.
pub(super) fn straights(sheet: Sheet<'_>, pair: TwoStraights) -> Option<ConstraintKind> {
    let TwoStraights { one, two } = pair;
    match [one.of, two.of] {
        [StraightOf::Drawn, StraightOf::Axis] | [StraightOf::Axis, StraightOf::Drawn] => {
            let drawn = if one.of == StraightOf::Drawn { one } else { two };
            let axis = if one.of == StraightOf::Axis { one } else { two };
            let point = farther_end(sheet.rec(), LineFrom { line: drawn.line, from: axis.line });
            point_from_line(sheet, point, axis.line)
        }
        [StraightOf::Drawn, StraightOf::Drawn] => {
            parallel(TwoEnds { first: ends(sheet, one.line)?, second: ends(sheet, two.line)? })
                .then(|| point_from_line(sheet, one.line.start, two.line))
                .flatten()
        }
        [StraightOf::Axis, StraightOf::Axis] => None,
    }
}
