//! Two curves of a sketch made to touch ([`tangency`]): the constraint chosen by the kinds of the two in one place,
//! and the end of either put on the other where the place they touch at lies past that end, so the curve lengthens to
//! touch. A line and a round curve touch by the line touching the circle; two round curves by their centres, from
//! outside or inside as they stand; any other pair (an ellipse, a spline) where the two run the same way, at the end
//! they share when they share one. The one job owned here: where two curves touch, read off the sketch as it stands,
//! by the solver's reading of curves ([`touching_places`]) for every pair that has no equation of its own.

use qymcad_doc::{
    ConstraintKind, ConstraintRec, CurveRef, EllipseFrame, EntityKind, EntityRec, Evaluation, Id, LinePoints, Refusal,
    SketchPointRec, SketchRec, StoreEdit, Touch, TouchPlaces,
};
use qymcad_math::{Length, tol};
use qymcad_solver::sketch::{CurvePair, SketchProblem, TouchPlaces as SolverPlaces, touching_places};

use super::caught::Caught;
use super::geometry::ends_of;
use super::index::ConstraintIndex;
use super::translate::{curve_var, sketch_problem};

/// How far a place on a curve may stand past its end, as a share of the curve, and still be read as on it: the share
/// a touching was read on its line by, so a curve whose end already touches is not lengthened.
const ON_THE_CURVE: f64 = 1e-6;

/// Two curves of a sketch to be made to touch, as a tool picks them: a line or an axis of the sheet by its ends, a
/// circle by its centre, an arc as it is drawn, an ellipse or an arc of one by its frame and span, a spline by its id.
#[derive(Clone, Debug, PartialEq)]
pub struct TouchPair {
    /// One curve.
    pub first: CurveRef,
    /// The other.
    pub second: CurveRef,
}

/// The constraints that make two curves touch ([`tangency`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Tangency {
    /// The touching itself, chosen by the kinds of the two curves, with the place it stands at now.
    pub touching: ConstraintKind,
    /// The end of one curve held on the other, where the place the two touch at lies past that end: the curve
    /// lengthens to touch. `None` where the place is on both curves, or the end is a point of the other curve already
    /// (the joint of a tangent arc, a fillet), or a point of the sheet's frame.
    pub held: Option<ConstraintKind>,
}

/// The constraints that make the two curves of `pair` touch, read off the sketch as it stands: a line and a circle or
/// an arc by the line touching the circle, the end of the line the foot of the centre falls past held on the circle;
/// two round curves by their centres, from outside when the distance of the centres is nearer the sum of the radii
/// than their difference; any other pair where they run the same way, at the end they share when they share one, else
/// at the places the solver reads them touching, the end of the first of them that place lies past held on the
/// other. `None` for two straights (they cross or run along each other), a point, or a curve the sketch does not hold.
#[must_use]
pub fn tangency(sketch: &SketchRec, pair: &TouchPair) -> Option<Tangency> {
    let first = Side::of(sketch, &pair.first)?;
    let second = Side::of(sketch, &pair.second)?;
    match (&first.held, &second.held) {
        (Shape::Straight(line), Shape::Round(round)) | (Shape::Round(round), Shape::Straight(line)) => {
            let (straight, circle) =
                if matches!(first.held, Shape::Straight(_)) { (&first, &second) } else { (&second, &first) };
            Some(line_and_round(sketch, *line, *round, &Owned { line: straight, round: circle }))
        }
        (Shape::Straight(_), Shape::Straight(_)) => None,
        (Shape::Round(one), Shape::Round(two)) => {
            let gap = sketch.point_at(one.centre)?.distance(sketch.point_at(two.centre)?);
            let outside = (gap - (one.radius + two.radius)).abs();
            let inside = (gap - (one.radius - two.radius).abs()).abs();
            let touch = if outside <= inside { Touch::External } else { Touch::Internal };
            let touching = ConstraintKind::CircleTangent { first_centre: one.centre, second_centre: two.centre, touch };
            Some(Tangency { touching, held: None })
        }
        (Shape::Straight(_) | Shape::Round(_) | Shape::Other, Shape::Straight(_) | Shape::Round(_) | Shape::Other) => {
            Some(curves_touching(sketch, Sides { first: &first, second: &second }))
        }
    }
}

/// A round curve: its centre and its radius as it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Round {
    centre: Id<SketchPointRec>,
    radius: f64,
}

/// What a curve of a pair is to the choice of its touching.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shape {
    /// A line or an axis.
    Straight(LinePoints),
    /// A circle or an arc.
    Round(Round),
    /// An ellipse, an arc of one, a spline.
    Other,
}

/// One curve of a pair, read off the sketch.
#[derive(Clone, Debug, PartialEq)]
struct Side {
    /// What it is.
    held: Shape,
    /// The curve as a touching reads it: a circle or an arc as its whole circle, an ellipse whole.
    whole: CurveRef,
    /// The curve as drawn, between its ends: what a touching at an end reads.
    drawn: CurveRef,
    /// Its two ends, for a curve that has ends.
    ends: Option<LinePoints>,
    /// The points it stands on.
    own: Vec<Id<SketchPointRec>>,
}

impl Side {
    /// The curve `curve` of `sketch`; `None` for a point or a curve the sketch does not hold.
    fn of(sketch: &SketchRec, curve: &CurveRef) -> Option<Side> {
        match curve {
            CurveRef::Point { .. } => None,
            CurveRef::Line(line) => {
                let own = vec![line.start, line.end];
                let drawn = CurveRef::Line(*line);
                Some(Side { held: Shape::Straight(*line), whole: drawn.clone(), drawn, ends: Some(*line), own })
            }
            CurveRef::Round { centre } => {
                let entity =
                    entity_where(sketch, |kind| matches!(kind, EntityKind::Circle { centre: at, .. } if at == centre))?;
                let round = Round { centre: *centre, radius: sketch.radius_of(entity)?.mm };
                let whole = CurveRef::Round { centre: *centre };
                Some(Side {
                    held: Shape::Round(round),
                    whole: whole.clone(),
                    drawn: whole,
                    ends: None,
                    own: entity.kind.points(),
                })
            }
            CurveRef::Arc(arc) => {
                let entity = entity_where(sketch, |kind| matches!(kind, EntityKind::Arc(held) if held == arc))?;
                let round = Round { centre: arc.centre, radius: sketch.radius_of(entity)?.mm };
                Some(Side {
                    held: Shape::Round(round),
                    whole: CurveRef::Round { centre: arc.centre },
                    drawn: CurveRef::Arc(*arc),
                    ends: Some(LinePoints { start: arc.start, end: arc.end }),
                    own: entity.kind.points(),
                })
            }
            CurveRef::Oval { ellipse, span } => {
                let entity = entity_where(sketch, |kind| same_frame(kind, *ellipse))?;
                Some(Side {
                    held: Shape::Other,
                    whole: CurveRef::Oval { ellipse: *ellipse, span: None },
                    drawn: CurveRef::Oval { ellipse: *ellipse, span: *span },
                    ends: span.map(|s| LinePoints { start: s.from, end: s.to }),
                    own: entity.kind.points(),
                })
            }
            CurveRef::Spline { curve: id } => {
                let entity = sketch.entities.get(*id)?;
                let EntityKind::Spline { .. } = entity.kind else { return None };
                let ends = ends_of(&entity.kind).map(|e| LinePoints { start: e.start, end: e.end });
                let curve = CurveRef::Spline { curve: *id };
                Some(Side { held: Shape::Other, whole: curve.clone(), drawn: curve, ends, own: entity.kind.points() })
            }
        }
    }
}

/// The first curve of the sketch whose kind passes `test`.
fn entity_where(sketch: &SketchRec, test: impl Fn(&EntityKind) -> bool) -> Option<&EntityRec> {
    sketch.entities.iter().find(|e| test(&e.kind))
}

/// Whether `kind` is the ellipse of `frame`.
fn same_frame(kind: &EntityKind, frame: EllipseFrame) -> bool {
    matches!(kind, EntityKind::Ellipse { frame: held, .. } if *held == frame)
}

/// The straight and the round curve of a pair.
struct Owned<'s> {
    line: &'s Side,
    round: &'s Side,
}

/// A line touching a circle: the end of the line the foot of the centre falls past held on the circle, unless that end
/// is a point of the round curve already or of the sheet's frame (an axis is touched where it lies, never lengthened).
fn line_and_round(sketch: &SketchRec, line: LinePoints, round: Round, owned: &Owned<'_>) -> Tangency {
    let touching = ConstraintKind::Tangent { line, centre: round.centre, fallback_radius: Length::mm(round.radius) };
    let past = foot_share(sketch, line, round.centre).and_then(|t| end_past(owned.line.ends, t));
    let held = past
        .filter(|end| !owned.round.own.contains(end) && !sketch.frame.holds(*end))
        .map(|point| ConstraintKind::PointOnCircle { point, centre: round.centre });
    Tangency { touching, held }
}

/// Where the foot of `centre` falls on the line through `line`, as a share from its start (0) to its end (1).
pub(super) fn foot_share(sketch: &SketchRec, line: LinePoints, centre: Id<SketchPointRec>) -> Option<f64> {
    let a = sketch.point_at(line.start)?;
    let b = sketch.point_at(line.end)?;
    let c = sketch.point_at(centre)?;
    let run = b - a;
    let length = run.dot(run);
    (length > tol::SAME_POINT.mm * tol::SAME_POINT.mm).then(|| (c - a).dot(run) / length)
}

/// The end of a curve a place at share `t` along it lies past: its start below 0, its end above 1.
fn end_past(ends: Option<LinePoints>, t: f64) -> Option<Id<SketchPointRec>> {
    let ends = ends?;
    if t < -ON_THE_CURVE {
        Some(ends.start)
    } else if t > 1.0 + ON_THE_CURVE {
        Some(ends.end)
    } else {
        None
    }
}

/// Two curves of any kind touching where they run the same way: at the end they share, the ways of the two held alike
/// there; else at the places the solver reads them touching, the end of the first of them that place lies past held
/// on the other (one end held is the whole of a touching at an end; both held would be one more than the two meet).
fn curves_touching(sketch: &SketchRec, sides: Sides<'_>) -> Tangency {
    let Sides { first, second } = sides;
    let shared = first.ends.zip(second.ends).and_then(|(one, two)| {
        [one.start, one.end]
            .into_iter()
            .find(|p| [two.start, two.end].contains(p))
            .map(|end| SharedEnd { end, at: TouchPlaces { first: end_share(one, end), second: end_share(two, end) } })
    });
    // at an end they share, the places of that end itself on the two curves as drawn, not the places a search for a
    // touching finds: sought along the curves, the touching of an arc with the spline it went on from was found at
    // 0.93 of the spline, and the joint stood 0.075 rad apart
    if let Some(SharedEnd { end, at }) = shared {
        let near = Some(at);
        let touching = ConstraintKind::TangentCurves {
            first: first.drawn.clone(),
            second: second.drawn.clone(),
            near,
            at_end: Some(end),
        };
        return Tangency { touching, held: None };
    }
    let near = places(sketch, &TouchPair { first: first.whole.clone(), second: second.whole.clone() });
    let past = near.and_then(|at| past_an_end(sketch, Sides { first, second }, at));
    let at_end = past.as_ref().map(|p| p.end);
    let held = past.and_then(|p| p.held);
    let touching =
        ConstraintKind::TangentCurves { first: first.whole.clone(), second: second.whole.clone(), near, at_end };
    Tangency { touching, held }
}

/// An end a touching lies past, and the constraint that holds it on the other curve.
struct EndHeld {
    end: Id<SketchPointRec>,
    /// `None` where the end is a point of the other curve already or of the sheet's frame.
    held: Option<ConstraintKind>,
}

/// THE END A TOUCHING AT THE PLACES `at` LIES PAST: the end of the first curve the place lies past, else of the second,
/// with the constraint that holds it on the other curve. The one rule of a touching laid and of a touching a solve
/// carried past an end.
fn past_an_end(sketch: &SketchRec, sides: Sides<'_>, at: TouchPlaces) -> Option<EndHeld> {
    let Sides { first, second } = sides;
    let past = end_past(first.ends, at.first)
        .map(|end| Past { end, on: second })
        .or_else(|| end_past(second.ends, at.second).map(|end| Past { end, on: first }))?;
    let held = Some(&past)
        .filter(|p| !p.on.own.contains(&p.end) && !sketch.frame.holds(p.end))
        .and_then(|p| point_on(&p.on.whole, p.end));
    Some(EndHeld { end: past.end, held })
}

/// The touchings of `sketch` not held at an end, by constraint, with their curves and the places they were read at:
/// read off the index of its constraints, caught up to it ([`ConstraintIndex`]).
fn followed(sketch: &SketchRec, index: &ConstraintIndex) -> Vec<Followed> {
    index
        .touchings()
        .filter_map(|id| sketch.constraints.get(id))
        .filter_map(|c| {
            let ConstraintKind::TangentCurves { first, second, near, at_end: None } = &c.kind else { return None };
            Some(Followed {
                constraint: c.id,
                pair: TouchPair { first: first.clone(), second: second.clone() },
                near: *near,
            })
        })
        .collect()
}

/// A touching of the sketch, its curves and the places it was read at.
struct Followed {
    constraint: Id<ConstraintRec>,
    pair: TouchPair,
    near: Option<TouchPlaces>,
}

/// Where the curves of `followed` touch as the sketch stands, nearest the places they were read at.
fn touching_now(sketch: &SketchRec, problem: &SketchProblem, followed: &Followed) -> Option<TouchPlaces> {
    let near = followed.near.map(|n| SolverPlaces { first: n.first, second: n.second });
    let pair = CurvePair {
        first: curve_var(sketch, &followed.pair.first)?,
        second: curve_var(sketch, &followed.pair.second)?,
        near,
    };
    touching_places(problem, &pair).map(|t| TouchPlaces { first: t.first, second: t.second })
}

/// WHERE CURVES MADE TO TOUCH TOUCH NOW, written into their constraints before a solve: the solve takes the place of
/// touching nearest it, so two curves that could touch at more places than one keep touching where they did. A
/// touching held at an end is read at that end, and left. Read once at the place a touching was laid, a circle made to
/// touch an ellipse came away 10 deg off.
pub(super) fn touchings_follow(sketch: &mut SketchRec, kept: &mut Option<Caught<ConstraintRec, ConstraintIndex>>) {
    let follow = followed(sketch, ConstraintIndex::caught_up(kept, sketch));
    if follow.is_empty() {
        return;
    }
    let problem = sketch_problem(sketch, &Evaluation::default());
    let now: Vec<Moved> = follow
        .iter()
        .filter_map(|f| touching_now(sketch, &problem, f).map(|at| Moved { constraint: f.constraint, at }))
        .collect();
    let mut constraints = StoreEdit::over(&mut sketch.constraints);
    for Moved { constraint, at } in now {
        if let Some(ConstraintKind::TangentCurves { near, .. }) = constraints.get_mut(constraint).map(|c| &mut c.kind) {
            *near = Some(at);
        }
    }
}

/// A touching and the places it touches at now.
struct Moved {
    constraint: Id<ConstraintRec>,
    at: TouchPlaces,
}

/// EVERY TOUCHING A SOLVE CARRIED PAST AN END of a curve that has ends, held at that end: the end put on the other
/// curve (unless it is a point of that curve already or of the sheet's frame) and the touching read at it, by the rule
/// a touching is laid by. Answers whether any was, so the caller solves again. A solve moves the curves and the place
/// they touch with them: a line touching a spline at 0.83 of its length was carried 1.1 mm past its end. A constraint
/// laid at an end takes its id of `ids`: the document's for a settle, the copy's own for a check.
pub(super) fn held_past_ends(
    sketch: &mut SketchRec,
    kept: &mut Option<Caught<ConstraintRec, ConstraintIndex>>,
    ids: &mut dyn FnMut() -> Id<ConstraintRec>,
) -> Result<bool, Refusal> {
    let follow = followed(sketch, ConstraintIndex::caught_up(kept, sketch));
    if follow.is_empty() {
        return Ok(false);
    }
    let problem = sketch_problem(sketch, &Evaluation::default());
    let mut past: Vec<PastHeld> = Vec::new();
    for f in &follow {
        let (Some(first), Some(second)) = (Side::of(sketch, &f.pair.first), Side::of(sketch, &f.pair.second)) else {
            continue;
        };
        let Some(at) = touching_now(sketch, &problem, f) else { continue };
        if let Some(end) = past_an_end(sketch, Sides { first: &first, second: &second }, at) {
            past.push(PastHeld { constraint: f.constraint, end });
        }
    }
    let any = !past.is_empty();
    let mut constraints = StoreEdit::over(&mut sketch.constraints);
    for PastHeld { constraint, end } in past {
        if let Some(ConstraintKind::TangentCurves { at_end, .. }) = constraints.get_mut(constraint).map(|c| &mut c.kind)
        {
            *at_end = Some(end.end);
        }
        if let Some(kind) = end.held {
            let _held = constraints.insert(ConstraintRec { id: ids(), kind, dimension: None })?;
        }
    }
    Ok(any)
}

/// A touching carried past an end, and that end.
struct PastHeld {
    constraint: Id<ConstraintRec>,
    end: EndHeld,
}

/// The two curves of a pair, read off the sketch, in the order of the pair.
#[derive(Clone, Copy)]
struct Sides<'s> {
    first: &'s Side,
    second: &'s Side,
}

/// An end two curves share, and its places along each as drawn.
struct SharedEnd {
    /// The end.
    end: Id<SketchPointRec>,
    /// Its places along the two curves.
    at: TouchPlaces,
}

/// The place of the end `end` along a curve drawn between `ends`: its start at 0, its end at 1.
fn end_share(ends: LinePoints, end: Id<SketchPointRec>) -> f64 {
    if ends.start == end { 0.0 } else { 1.0 }
}

/// An end a touching lies past, and the curve it is held on.
struct Past<'s> {
    end: Id<SketchPointRec>,
    on: &'s Side,
}

/// Where the two curves of `pair` touch, or would, as the solver reads them with the points and radii where they
/// stand. The rows of the sketch are not read here, so the values of the document are not needed.
fn places(sketch: &SketchRec, pair: &TouchPair) -> Option<TouchPlaces> {
    let problem = sketch_problem(sketch, &Evaluation::default());
    let pair =
        CurvePair { first: curve_var(sketch, &pair.first)?, second: curve_var(sketch, &pair.second)?, near: None };
    touching_places(&problem, &pair).map(|t| TouchPlaces { first: t.first, second: t.second })
}

/// The constraint that holds `point` on the curve `on`.
fn point_on(on: &CurveRef, point: Id<SketchPointRec>) -> Option<ConstraintKind> {
    Some(match on {
        CurveRef::Point { .. } => return None,
        CurveRef::Line(line) => ConstraintKind::PointOnLine { point, line: *line },
        CurveRef::Round { centre } => ConstraintKind::PointOnCircle { point, centre: *centre },
        CurveRef::Arc(arc) => ConstraintKind::PointOnCircle { point, centre: arc.centre },
        CurveRef::Oval { ellipse, .. } => ConstraintKind::PointOnEllipse { point, ellipse: *ellipse },
        CurveRef::Spline { .. } => ConstraintKind::PointOnCurve { point, curve: on.clone() },
    })
}
