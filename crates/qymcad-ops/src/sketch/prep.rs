//! What a constraint asked does to the sketch besides being laid, the check that judges it and the write that lays it
//! alike: a line given a direction is turned to it first, an ellipse turned whole; two circles that each carry a
//! driving size made equal leave the second one's size a reference; a constraint met only by shrinking a curve to
//! nothing is refused; and once it is laid, the relations among its points it makes redundant are lifted.

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimMode, EntityKind, Evaluation, Id, LinePoints, RoundSize, SketchPointRec,
    SketchRec, StoreEdit,
};
use qymcad_math::{Angle, Vec2, tol};
use qymcad_solver::sketch::SketchResult;

use crate::TrialProbe;

/// Which way a line is turned to lie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    /// Level.
    Horizontal,
    /// Upright.
    Vertical,
}

/// A level or upright constraint: which way, and the two points it names.
#[derive(Clone, Copy)]
struct Levelled {
    level: Level,
    pair: LinePoints,
}

/// The way and the two points of a level or upright constraint.
fn levelled(kind: &ConstraintKind) -> Option<Levelled> {
    match *kind {
        ConstraintKind::Horizontal { first, second } => {
            Some(Levelled { level: Level::Horizontal, pair: LinePoints { start: first, end: second } })
        }
        ConstraintKind::Vertical { first, second } => {
            Some(Levelled { level: Level::Vertical, pair: LinePoints { start: first, end: second } })
        }
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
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
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => None,
    }
}

/// Prepares the sketch for the constraint `kind`.
///
/// A LINE MADE HORIZONTAL OR VERTICAL IS TURNED TO IT FIRST, about its middle (about an end that is held), keeping its
/// length: the solve takes the least movement of the points, and bringing both ends to one height is less than
/// turning a steep line - a line at 80 deg given Horizontal came out 5 mm long of 30. AN ELLIPSE MADE HORIZONTAL OR
/// VERTICAL by its axis is turned to it whole about its centre: its axis turned alone would bend it out of its shape.
/// EQUAL ON TWO CIRCLES THAT EACH CARRY THEIR RADIUS: the second one's size becomes a reference and follows the first -
/// one radius, not a contradiction. Reported behaviour: the circle tool gives each circle its dimension, and Equal on
/// two of them left the sketch over-defined.
pub(super) fn prepare(sketch: &mut SketchRec, kind: &ConstraintKind) {
    polygon_gives_turn(sketch, kind);
    if let Some(Levelled { level, pair }) = levelled(kind) {
        let line = sketch.entities.iter().any(|e| {
            matches!(e.kind, EntityKind::Line(l) if (l.start == pair.start && l.end == pair.end) || (l.start == pair.end && l.end == pair.start))
        });
        let axis = sketch.entities.iter().find_map(|e| match &e.kind {
            EntityKind::Ellipse { frame, .. } if frame.centre == pair.start && frame.major == pair.end => {
                Some(e.kind.points())
            }
            EntityKind::Ellipse { .. }
            | EntityKind::Line(_)
            | EntityKind::Arc(_)
            | EntityKind::Circle { .. }
            | EntityKind::Spline { .. } => None,
        });
        if line {
            turn_line(sketch, pair, level);
        } else if let Some(points) = axis {
            turn_whole(sketch, &Turned { centre: pair.start, major: pair.end, points }, level);
        }
    }
    if let ConstraintKind::EqualRadius { first_centre, second_centre } = *kind {
        let driving = |sketch: &SketchRec, centre: Id<SketchPointRec>| {
            sketch
                .constraints
                .iter()
                .find(|c| {
                    matches!(c.kind, ConstraintKind::Diameter { centre: at, size: RoundSize::Radius | RoundSize::Diameter } if at == centre)
                        && c.dimension.as_ref().is_some_and(|d| d.mode == DimMode::Driving)
                })
                .map(|c| c.id)
        };
        if driving(sketch, first_centre).is_some()
            && let Some(second) = driving(sketch, second_centre)
            && let Some(d) = StoreEdit::over(&mut sketch.constraints).get_mut(second).and_then(|c| c.dimension.as_mut())
        {
            d.mode = DimMode::Driven;
        }
    }
}

/// Whether a point is held where it stands: pinned, of the frame, or driven by a projection.
fn held(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    sketch.frame.holds(point)
        || sketch.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::Fixed { point: p } if p == point))
        || sketch.projections.iter().any(|p| super::project::drives(p) && p.points.contains(&point))
}

/// Turns the line `pair` to lie `level`, keeping its length and the way it runs from its first point to its second.
fn turn_line(sketch: &mut SketchRec, pair: LinePoints, level: Level) {
    let at = |s: &SketchRec, p: Id<SketchPointRec>| s.point_at(p);
    let (Some(a), Some(b)) = (at(sketch, pair.start), at(sketch, pair.end)) else { return };
    let len = a.distance(b);
    if len < tol::SAME_POINT.mm {
        return;
    }
    let way = match level {
        Level::Horizontal => Vec2 { x: if b.x < a.x { -len } else { len }, y: 0.0 },
        Level::Vertical => Vec2 { x: 0.0, y: if b.y < a.y { -len } else { len } },
    };
    let (na, nb) = if held(sketch, pair.start) {
        (a, a + way)
    } else if held(sketch, pair.end) {
        (b - way, b)
    } else {
        let middle = a.lerp(b, 0.5);
        (middle - way * 0.5, middle + way * 0.5)
    };
    let mut points = StoreEdit::over(&mut sketch.points);
    let mut put = |point: Id<SketchPointRec>, to: qymcad_math::Point2| {
        if let Some(q) = points.get_mut(point) {
            q.at = to;
        }
    };
    put(pair.start, na);
    put(pair.end, nb);
}

/// An ellipse to turn whole: its centre, the end of its major axis, and every point it stands on.
struct Turned {
    centre: Id<SketchPointRec>,
    major: Id<SketchPointRec>,
    points: Vec<Id<SketchPointRec>>,
}

/// Turns an ellipse whole about its centre until its major axis lies `level`, the nearer way round.
fn turn_whole(sketch: &mut SketchRec, turned: &Turned, level: Level) {
    let at = |p: Id<SketchPointRec>| sketch.point_at(p);
    let (Some(c), Some(m)) = (at(turned.centre), at(turned.major)) else { return };
    let now = (m - c).heading().to_radians();
    let quarter = std::f64::consts::FRAC_PI_2;
    let want = match level {
        Level::Horizontal => (now / (2.0 * quarter)).round() * 2.0 * quarter,
        Level::Vertical => ((now - quarter) / (2.0 * quarter)).round() * 2.0 * quarter + quarter,
    };
    let map = qymcad_curve2::Map2::turn(c, Angle::radians(want - now));
    let mut points = StoreEdit::over(&mut sketch.points);
    for point in turned.points.iter().filter(|p| **p != turned.centre) {
        if let Some(q) = points.get_mut(*point) {
            q.at = map.point(q.at);
        }
    }
}

/// The length of every curve of the sketch, read from where its points stand.
fn sizes(sketch: &SketchRec) -> Vec<f64> {
    sketch.entities.iter().map(|e| sketch.curve(e).map_or(0.0, |c| c.length())).collect()
}

/// A CONSTRAINT MET BY SHRINKING A SHAPE TO NOTHING IS NOT MET: Horizontal over Vertical on one line is satisfied
/// exactly by a line of no length, and both stood green while the line was gone. Whether the sketch solved with the
/// constraint `with` (its row in it) brings a curve that had a length to none; `false` where no solve answered.
pub(super) fn shrinks(
    sketch: &SketchRec,
    evaluation: &Evaluation,
    with: &ConstraintKind,
    probe: &dyn TrialProbe,
) -> bool {
    let Some(row) = super::translate::solver_row(sketch, with, None) else { return false };
    let mut problem = probe.sketch_problem(sketch, evaluation);
    problem.constraints.push(qymcad_solver::sketch::KeyedConstraint {
        key: super::translate::RowKey::Candidate.key(0),
        constraint: row,
        role: qymcad_solver::sketch::Role::Driving,
    });
    let Some(solution) =
        super::solve::solution_by(&problem, crate::ProblemOf::Sketch, super::solve::Solver::Probe(probe))
    else {
        return false;
    };
    let geometry = match solution.result() {
        SketchResult::Solved { geometry } => geometry,
        SketchResult::Unsolved { best, .. } => best,
    };
    let mut after = sketch.clone();
    super::solve::write_back(&mut after, &problem, geometry);
    sizes(sketch).iter().zip(sizes(&after)).any(|(before, now)| *before > SHRUNK && now < SHRUNK)
}

/// A curve shorter than this has shrunk to nothing, mm.
const SHRUNK: f64 = 1e-6;

/// LIFTS THE RELATIONS A NEW ONE MADE REDUNDANT: among the constraints laid before `laid`, a relation between lines
/// (level, upright, parallel, square, equal, collinear) whose points are all points of the new one and whose removal
/// frees no freedom is taken away, the latest first. Collinear on three upright lines makes the Vertical of the second
/// and third follow from the first; kept, they stood yellow. Answers the relations taken away.
pub(super) fn implied(
    sketch: &SketchRec,
    evaluation: &Evaluation,
    laid: Id<ConstraintRec>,
    probe: &dyn TrialProbe,
) -> Vec<Id<ConstraintRec>> {
    let Some(new) = sketch.constraints.get(laid) else { return Vec::new() };
    let mut among = Vec::new();
    new.kind.each_point(&mut |p| among.push(p));
    let relation = |k: &ConstraintKind| {
        matches!(
            k,
            ConstraintKind::Horizontal { .. }
                | ConstraintKind::Vertical { .. }
                | ConstraintKind::Parallel { .. }
                | ConstraintKind::Perpendicular { .. }
                | ConstraintKind::Equal { .. }
                | ConstraintKind::Collinear { .. }
        )
    };
    let own: Vec<Id<ConstraintRec>> = sketch.figures.iter().flat_map(|f| f.own.iter().copied()).collect();
    let candidates: Vec<Id<ConstraintRec>> = sketch
        .constraints
        .iter()
        .filter(|c| c.id < laid && relation(&c.kind) && !own.contains(&c.id))
        .filter(|c| {
            let mut inside = true;
            c.kind.each_point(&mut |p| inside &= among.contains(&p));
            inside
        })
        .map(|c| c.id)
        .collect();
    if candidates.is_empty() {
        return Vec::new();
    }
    let freedom = |s: &SketchRec| {
        let problem = probe.sketch_problem(s, evaluation);
        let reading = super::solve::reading_by(&problem, crate::ProblemOf::Sketch, super::solve::Solver::Probe(probe))?;
        Some(reading.diagnosis.freedom.free)
    };
    let Some(free) = freedom(sketch) else { return Vec::new() };
    let mut now = sketch.clone();
    let mut gone = Vec::new();
    for id in candidates.into_iter().rev() {
        let mut without = now.clone();
        let _taken = StoreEdit::over(&mut without.constraints).remove(id);
        if freedom(&without) == Some(free) {
            now = without;
            gone.push(id);
        }
    }
    gone
}

/// A TIE OR A DIMENSION THAT TURNS A SIDE OF A POLYGON TAKES ITS TURN: each polygon a side of which `kind` turns -
/// level, upright, at a heading, parallel, square or at an angle to another line - lets go of the turn it holds as it
/// was drawn, so the person's tie holds it instead and the two do not argue. Asked before the tie or the dimension is
/// laid, as a rectangle gives its turn ([`super::rect::give_turn`]).
pub(super) fn polygon_gives_turn(sketch: &mut SketchRec, kind: &ConstraintKind) {
    let turned: Vec<LinePoints> =
        if let ConstraintKind::Horizontal { first, second } | ConstraintKind::Vertical { first, second } = kind {
            vec![LinePoints { start: *first, end: *second }]
        } else if let ConstraintKind::Orientation { side, .. } = kind {
            vec![*side]
        } else if let ConstraintKind::Parallel { first, second }
        | ConstraintKind::Perpendicular { first, second }
        | ConstraintKind::AngleLines { first, second } = kind
        {
            vec![*first, *second]
        } else {
            return;
        };
    let sides_of = |figure: &qymcad_doc::FigureRec| -> Vec<LinePoints> {
        figure
            .curves
            .iter()
            .filter_map(|c| {
                let Some(EntityKind::Line(line)) = sketch.entities.get(*c).map(|e| &e.kind) else { return None };
                Some(LinePoints { start: line.start, end: line.end })
            })
            .collect()
    };
    let same = |a: &LinePoints, b: &LinePoints| {
        (a.start == b.start && a.end == b.end) || (a.start == b.end && a.end == b.start)
    };
    let held: Vec<Id<qymcad_doc::FigureRec>> = sketch
        .figures
        .iter()
        .filter(|f| matches!(&f.shape, qymcad_doc::FigureShape::Polygon(p) if p.turn.is_some()))
        .filter(|f| sides_of(f).iter().any(|side| turned.iter().any(|t| same(side, t))))
        .map(|f| f.id)
        .collect();
    let mut figures = StoreEdit::over(&mut sketch.figures);
    for id in held {
        if let Some(figure) = figures.get_mut(id)
            && let qymcad_doc::FigureShape::Polygon(polygon) = &mut figure.shape
        {
            polygon.turn = None;
        }
    }
}
