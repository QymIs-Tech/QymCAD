//! A curve trimmed, broken or extended: a trim takes the piece its preview shows, a break keeps what held the curve
//! and leaves the curve's own id on its first piece, an extension runs each end asked to the line it is asked to and
//! leaves an end joined to other geometry where it stands; a circle trimmed is an arc of its centre and radius.

use qymcad_curve2::Curve;
use qymcad_doc::{ConstraintKind, DistanceAxis, EntityKind, EntityRec, Id, SketchRec, SplineEnds, Turning};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, ArcBy, BreakAt, CircleBy, EllipseBy, ExtendCurve, ExtendEnds, ExtendTill, HeldSize, HeldTie, LineBy,
    OpRequest, Shape, SketchOp, SplineBy, Spot, TrimAt, trim_lines,
};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Circle, curves};
use crate::kit::{Leg, SAME, ends, kinds, lines};
use crate::ties::dimension;

/// Where a level line starts and ends along X.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    start: f64,
    end: f64,
}

impl Run {
    /// Whether it starts and ends where `other` does.
    fn is(self, other: Run) -> bool {
        (self.start - other.start).abs() < SAME && (self.end - other.end).abs() < SAME
    }

    /// The same run from its left end.
    fn rightwards(self) -> Run {
        Run { start: self.start.min(self.end), end: self.start.max(self.end) }
    }
}

/// Where a line of `sketch` starts and ends, along X.
fn ends_x(sketch: &SketchRec, line: Id<EntityRec>) -> Run {
    let at = ends(sketch, line);
    let x = |p| sketch.points.get(p).map(|q| q.at.x).expect("the point");
    Run { start: x(at.start), end: x(at.end) }
}

/// A line (0, 0) -> (10, 0) and an upright line from -5 to 5 at every X of `across`: the line and the uprights.
struct Crossed {
    bench: Bench,
    sketch: Id<SketchRec>,
    line: Id<EntityRec>,
    across: Vec<Id<EntityRec>>,
}

fn crossed(name: &str, across: &[f64]) -> Crossed {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } }])[0];
    let uprights: Vec<Leg> =
        across.iter().map(|x| Leg { from: Point2 { x: *x, y: -5.0 }, to: Point2 { x: *x, y: 5.0 } }).collect();
    let across = lines(&mut bench, sketch, &uprights);
    Crossed { bench, sketch, line, across }
}

/// One extension of the table: the uprights, where the pointer stands along X, the upright it is over (by its place
/// among them), which ends go, and where the line's two ends stand after.
struct Stretch {
    name: &'static str,
    across: &'static [f64],
    pointer: f64,
    over: Option<usize>,
    ends: ExtendEnds,
    after: Run,
}

#[test]
fn a_line_is_extended_to_where_it_is_asked() {
    let wide: &[f64] = &[-15.0, 20.0, 30.0];
    let rows = [
        Stretch {
            name: "the nearer end to the nearest",
            across: wide,
            pointer: 9.0,
            over: None,
            ends: ExtendEnds::Nearer,
            after: Run { start: 0.0, end: 20.0 },
        },
        Stretch {
            name: "the start, the pointer nearer it",
            across: wide,
            pointer: 1.0,
            over: None,
            ends: ExtendEnds::Nearer,
            after: Run { start: -15.0, end: 10.0 },
        },
        Stretch {
            name: "to the farther line pointed at",
            across: wide,
            pointer: 30.0,
            over: Some(2),
            ends: ExtendEnds::Nearer,
            after: Run { start: 0.0, end: 30.0 },
        },
        Stretch {
            name: "both ends, each to its nearest",
            across: wide,
            pointer: 5.0,
            over: None,
            ends: ExtendEnds::Both,
            after: Run { start: -15.0, end: 20.0 },
        },
        Stretch {
            name: "both ends, the far line on its side",
            across: wide,
            pointer: 30.0,
            over: Some(2),
            ends: ExtendEnds::Both,
            after: Run { start: -15.0, end: 30.0 },
        },
        Stretch {
            name: "both ends, nothing before the start",
            across: &[20.0, 30.0],
            pointer: 5.0,
            over: None,
            ends: ExtendEnds::Both,
            after: Run { start: 0.0, end: 20.0 },
        },
        Stretch {
            name: "the start, nothing on its side",
            across: &[20.0],
            pointer: 1.0,
            over: None,
            ends: ExtendEnds::Nearer,
            after: Run { start: 0.0, end: 10.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let Crossed { mut bench, sketch, line, across } = crossed(&format!("ported-extend-{}", row.name), row.across);
        let till = row.over.map_or(ExtendTill::Next, |k| ExtendTill::Curve(across[k]));
        let request = OpRequest::Sketch(SketchOp::Extend(ExtendCurve {
            sketch,
            entity: line,
            near: Point2 { x: row.pointer, y: 0.0 },
            ends: row.ends,
            till,
        }));
        // an end with nothing on its way is no extension: the request is refused and the line stays
        let _outcome = bench.session.run(&request);
        bench.settle();
        let got = ends_x(&bench.sketch_held(sketch), line);
        if !got.is(row.after) {
            faults.push(format!("{}: the line runs {got:?}, wanted {:?}", row.name, row.after));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What holds the end (10, 0) of the line before it is extended.
#[derive(Clone, Copy, Debug)]
enum Joined {
    AnotherLineEndsThere,
    ADimensionHoldsIt,
}

#[test]
fn an_end_joined_to_other_geometry_is_not_extended_and_the_free_end_is() {
    let mut faults = Vec::new();
    for joined in [Joined::AnotherLineEndsThere, Joined::ADimensionHoldsIt] {
        let Crossed { mut bench, sketch, line, across: _ } =
            crossed(&format!("ported-extend-{joined:?}"), &[-15.0, 20.0]);
        let at = ends(&bench.sketch_held(sketch), line);
        match joined {
            Joined::AnotherLineEndsThere => {
                let on = LineBy { from: Spot::On(at.end), to: Spot::At(Point2 { x: 10.0, y: 8.0 }) };
                bench.draw(sketch, Shape::Line(on));
            }
            Joined::ADimensionHoldsIt => {
                bench.run(&dimension(
                    sketch,
                    ConstraintKind::Distance { first: at.start, second: at.end, axis: DistanceAxis::Aligned },
                    10.0,
                    HeldSize::Refused,
                ));
            }
        }
        let before = bench.sketch_held(sketch).points;
        let nearer = |x| {
            OpRequest::Sketch(SketchOp::Extend(ExtendCurve {
                sketch,
                entity: line,
                near: Point2 { x, y: 0.0 },
                ends: ExtendEnds::Nearer,
                till: ExtendTill::Next,
            }))
        };
        match bench.session.run(&nearer(9.0)) {
            OpOutcome::Refused(_) | OpOutcome::Unchanged => {}
            other @ (OpOutcome::Done { .. } | OpOutcome::Pending | OpOutcome::Busy) => {
                faults.push(format!("{joined:?}: the joined end was extended: {other:?}"));
            }
        }
        bench.settle();
        if bench.sketch_held(sketch).points != before {
            faults.push(format!("{joined:?}: asking for the joined end moved the sketch"));
        }
        if matches!(joined, Joined::AnotherLineEndsThere) {
            bench.run(&nearer(1.0));
            let start = ends_x(&bench.sketch_held(sketch), line).start;
            if (start + 15.0).abs() > SAME {
                faults.push(format!("{joined:?}: the free end runs to {start}, not to the line at -15"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_broken_level_line_is_two_level_lines_and_its_first_half_is_the_line_it_was() {
    let mut bench = Bench::new("ported-break-level");
    let sketch = bench.sketch();
    let leg = Leg { from: Point2 { x: -20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } };
    let line = lines(&mut bench, sketch, &[leg])[0];
    let at = ends(&bench.sketch_held(sketch), line);
    bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
        sketch,
        kind: ConstraintKind::Horizontal { first: at.start, second: at.end },
        if_held: HeldTie::Refused,
    })));
    bench.run(&OpRequest::Sketch(SketchOp::Break(BreakAt { sketch, entity: line, at: Point2 { x: 5.0, y: 0.0 } })));
    let s = bench.sketch_held(sketch);
    assert_eq!(kinds(&s).lines, 2, "two halves");
    for half in s.entities.iter() {
        let EntityKind::Line(l) = half.kind else { continue };
        let level = s.constraints.iter().any(|c| {
            matches!(c.kind, ConstraintKind::Horizontal { first, second }
                if [first, second] == [l.start, l.end] || [first, second] == [l.end, l.start])
        });
        assert!(level, "the half {:?} is not held level: {:?}", half.id, s.constraints);
    }
    let start = ends_x(&s, line).start;
    assert!((start + 20.0).abs() < SAME, "the half keeping the id starts at {start}, not at the start of the line");
}

/// A curve of one kind to break: how it is drawn and where it is clicked.
struct Broken {
    name: &'static str,
    shape: Shape,
    click: Point2,
}

#[test]
fn the_first_piece_of_a_broken_curve_of_every_kind_keeps_its_id() {
    let rows = [
        Broken {
            name: "an arc",
            shape: Shape::Arc(ArcBy::Centre {
                centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
                end: Point2 { x: -10.0, y: 0.0 },
                turning: Turning::CounterClockwise,
            }),
            click: Point2 { x: 0.0, y: 10.0 },
        },
        Broken {
            name: "a circle",
            shape: Shape::Circle(CircleBy::Centre {
                centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                rim: Point2 { x: 10.0, y: 0.0 },
            }),
            click: Point2 { x: 0.0, y: 10.0 },
        },
        Broken {
            name: "an ellipse",
            shape: Shape::Ellipse(EllipseBy {
                centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                major: Point2 { x: 12.0, y: 0.0 },
                through: Point2 { x: 0.0, y: 6.0 },
            }),
            click: Point2 { x: 0.0, y: 6.0 },
        },
        Broken {
            name: "a spline",
            shape: Shape::Spline(SplineBy {
                nodes: vec![
                    Spot::At(Point2 { x: -10.0, y: 0.0 }),
                    Spot::At(Point2 { x: 0.0, y: 5.0 }),
                    Spot::At(Point2 { x: 10.0, y: 0.0 }),
                ],
                ends: SplineEnds::Open,
            }),
            click: Point2 { x: 0.0, y: 5.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-break-first-{}", row.name));
        let sketch = bench.sketch();
        let curve = curves(&bench.draw(sketch, row.shape))[0];
        let shape = |s: &SketchRec| s.entities.get(curve).and_then(|e| s.curve(e));
        let before = shape(&bench.sketch_held(sketch)).expect("the curve drawn");
        // the piece keeping the id starts where an open curve starts and where a closed one is clicked
        let start = if before.is_closed() { row.click } else { before.ends().expect("an open curve").start };
        bench.run(&OpRequest::Sketch(SketchOp::Break(BreakAt { sketch, entity: curve, at: row.click })));
        let s = bench.sketch_held(sketch);
        let pieces = s.entities.len();
        let kept: Option<Curve> = shape(&s);
        let started = kept.as_ref().and_then(Curve::ends).is_some_and(|e| e.start.distance(start) < SAME);
        if pieces != 2 || !started {
            faults.push(format!("{}: {pieces} pieces, the id on {kept:?}, from its start {started}", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_trim_takes_away_the_piece_its_preview_shows_and_leaves_the_rest() {
    let mut bench = Bench::new("ported-trim-shown");
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } }])[0];
    let _across = lines(
        &mut bench,
        sketch,
        &[
            Leg { from: Point2 { x: 10.0, y: -5.0 }, to: Point2 { x: 10.0, y: 5.0 } },
            Leg { from: Point2 { x: 20.0, y: -5.0 }, to: Point2 { x: 20.0, y: 5.0 } },
        ],
    );
    let trim = TrimAt { sketch, entity: line, near: Point2 { x: 15.0, y: 0.0 } };
    let shown = trim_lines(&bench.sketch_held(sketch), &trim);
    let [piece] = shown.as_slice() else { panic!("one piece shown: {shown:?}") };
    let ends = piece.ends().expect("a piece of a line has two ends");
    let Run { start: first, end: last } = Run { start: ends.start.x, end: ends.end.x };
    assert!((first.min(last) - 10.0).abs() < SAME && (first.max(last) - 20.0).abs() < SAME, "shown {piece:?}");
    bench.run(&OpRequest::Sketch(SketchOp::Trim(trim)));
    let s = bench.sketch_held(sketch);
    let mut level: Vec<Run> = s
        .entities
        .iter()
        .filter_map(|e| match e.kind {
            EntityKind::Line(_) => Some(ends_x(&s, e.id).rightwards()),
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                None
            }
        })
        .filter(|run| run.end - run.start > SAME)
        .collect();
    level.sort_by(|a, b| a.start.total_cmp(&b.start));
    let want = [Run { start: 0.0, end: 10.0 }, Run { start: 20.0, end: 30.0 }];
    let same = level.len() == 2 && level.iter().zip(want).all(|(got, want)| got.is(want));
    assert!(same, "the level pieces left: {level:?}, wanted {want:?}");
}

/// A CIRCLE TRIMMED IS AN ARC OF ITS CENTRE: a circle of 10 about the origin crossed by a line along X, trimmed at its
/// top, leaves the lower half, one arc on the circle's own centre point, at the origin, its ends on the circle of 10
/// where the line crossed it.
#[test]
fn a_circle_trimmed_leaves_an_arc_of_its_centre_and_radius() {
    let mut bench = Bench::new("ported-trim-circle");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 10.0 });
    let _across =
        lines(&mut bench, sketch, &[Leg { from: Point2 { x: -20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } }]);
    let held = bench.sketch_held(sketch);
    let drawn = held.entities.iter().find(|e| matches!(e.kind, EntityKind::Circle { .. })).expect("the circle");
    let EntityKind::Circle { centre, .. } = drawn.kind else { unreachable!("the circle found is a circle") };
    let circle = drawn.id;
    bench.run(&OpRequest::Sketch(SketchOp::Trim(TrimAt { sketch, entity: circle, near: Point2 { x: 0.0, y: 10.0 } })));
    let s = bench.sketch_held(sketch);
    let arcs: Vec<qymcad_doc::ArcPoints> =
        s.entities.iter().filter_map(|e| if let EntityKind::Arc(arc) = e.kind { Some(arc) } else { None }).collect();
    let [arc] = arcs.as_slice() else { panic!("one arc left of the circle: {arcs:?}") };
    let place = |p| crate::bench::at(&bench, sketch, p);
    assert_eq!(arc.centre, centre, "the arc stands on another centre than the circle's");
    assert!(place(arc.centre).distance(Point2::ORIGIN) < SAME, "the arc's centre stands at {:?}", place(arc.centre));
    for end in [arc.start, arc.end] {
        let at = place(end);
        assert!((at.distance(Point2::ORIGIN) - 10.0).abs() < SAME && at.y.abs() < SAME, "an end of the arc at {at:?}");
    }
    assert!(!s.entities.iter().any(|e| matches!(e.kind, EntityKind::Circle { .. })), "the circle stayed whole");
    // the top, clicked, went: the half left runs under the line
    let left = s.entities.iter().find(|e| matches!(e.kind, EntityKind::Arc(_))).and_then(|e| s.curve(e));
    let middle = left.map(|c| c.half_way().point);
    assert!(middle.is_some_and(|m| m.distance(Point2 { x: 0.0, y: -10.0 }) < SAME), "the arc left runs by {middle:?}");
}

/// AN ARC IS EXTENDED ALONG ITS CIRCLE TO THE CURVE ON ITS WAY: a quarter of R10 about the origin from (10, 0) round
/// to (0, 10), an upright line at x = -5, the arc's end near (0, 10) extended to the next: it ends where its circle
/// meets the line, at (-5, 8.66), its centre and radius kept.
#[test]
fn an_arc_is_extended_along_its_circle_to_the_curve_on_its_way() {
    let mut bench = Bench::new("ported-extend-arc");
    let sketch = bench.sketch();
    let arc = curves(&bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
            end: Point2 { x: 0.0, y: 10.0 },
            turning: Turning::CounterClockwise,
        }),
    ))[0];
    let _upright =
        lines(&mut bench, sketch, &[Leg { from: Point2 { x: -5.0, y: -20.0 }, to: Point2 { x: -5.0, y: 20.0 } }]);
    let request = OpRequest::Sketch(SketchOp::Extend(ExtendCurve {
        sketch,
        entity: arc,
        near: Point2 { x: 0.0, y: 10.0 },
        ends: ExtendEnds::Nearer,
        till: ExtendTill::Next,
    }));
    let outcome = bench.session.run(&request);
    assert!(matches!(outcome, OpOutcome::Done { .. }), "the extension of the arc: {outcome:?}");
    bench.settle();
    let held = bench.sketch_held(sketch);
    let curve = held.entities.get(arc).and_then(|entity| held.curve(entity)).expect("the arc stays");
    let ends = curve.ends().expect("an arc has two ends");
    let Curve::Round(extended) = curve else { panic!("the arc stays an arc") };
    let met = Point2 { x: -5.0, y: 75.0_f64.sqrt() };
    let reaches = ends.start.distance(met) < SAME || ends.end.distance(met) < SAME;
    assert!(reaches, "the arc ends at {ends:?}, not where it meets the line at {met:?}");
    assert!((extended.radius - 10.0).abs() < SAME, "the arc's radius is {}", extended.radius);
    assert!(extended.centre.distance(Point2::ORIGIN) < SAME, "the arc's centre moved to {:?}", extended.centre);
}

/// THE INSIDE OF A DUMBBELL OF TANGENT LINES IS TRIMMED AWAY TO ITS OUTLINE: a circle of 20 about the origin, circles of
/// 10 about (40, 0) and (-40, 0), and the four lines tangent to the middle one and to each side one; the middle circle
/// trimmed at its east and its west, each side circle at the point facing the middle: one closed contour is left, the
/// outline of the dumbbell, of 2 x hull - pi 20^2.
#[test]
fn the_inside_of_a_dumbbell_of_tangent_lines_trims_away_to_its_outline() {
    use std::f64::consts::PI;
    let big = 20.0_f64;
    let small = 10.0_f64;
    let apart = 40.0_f64;
    let turn = ((big - small) / apart).acos();
    let mut bench = Bench::new("ported-dumbbell-trim");
    let sketch = bench.sketch();
    let circle = |bench: &mut Bench, round: Circle| {
        let rim = Point2 { x: round.centre.x + round.radius, y: round.centre.y };
        curves(&bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(round.centre), rim })))[0]
    };
    let middle = circle(&mut bench, Circle { centre: Point2::ORIGIN, radius: big });
    let right = circle(&mut bench, Circle { centre: Point2 { x: apart, y: 0.0 }, radius: small });
    let left = circle(&mut bench, Circle { centre: Point2 { x: -apart, y: 0.0 }, radius: small });
    for side in [1.0, -1.0] {
        for up in [1.0, -1.0] {
            let from = Point2 { x: side * big * turn.cos(), y: up * big * turn.sin() };
            let to = Point2 { x: side * (apart + small * turn.cos()), y: up * small * turn.sin() };
            bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) }));
        }
    }
    let trim = |bench: &mut Bench, entity, x: f64| {
        let _trimmed =
            bench.outcome(&OpRequest::Sketch(SketchOp::Trim(TrimAt { sketch, entity, near: Point2 { x, y: 0.0 } })));
    };
    trim(&mut bench, middle, big);
    // the middle circle is an arc now: the curve of the sketch about the origin
    let held = bench.sketch_held(sketch);
    let about_origin = held
        .entities
        .iter()
        .find(|e| matches!(held.curve(e), Some(Curve::Round(arc)) if arc.centre.distance(Point2::ORIGIN) < 1e-6))
        .map(|e| e.id)
        .expect("the middle circle trimmed once is an arc about the origin");
    trim(&mut bench, about_origin, -big);
    trim(&mut bench, right, apart - small);
    trim(&mut bench, left, -apart + small);
    let held = bench.sketch_held(sketch);
    let areas = crate::kit::closed_areas(&held);
    let hull = big * big * (PI - turn)
        + small * small * turn
        + (big + small) * (apart * apart - (big - small) * (big - small)).sqrt();
    let want = 2.0 * hull - PI * big * big;
    assert!(
        areas.len() == 1 && (areas[0] - want).abs() <= 0.02 * want,
        "the dumbbell trimmed: {areas:?}, not one of {want:.2}"
    );
}

/// An arc of a case of [`an_arc_and_an_arc_of_an_ellipse_are_extended_as_asked`]: a quarter from (10, 0) round to the
/// Y axis.
#[derive(Clone, Copy, Debug)]
enum Quarter {
    /// Of the circle of 10 about the origin.
    Round,
    /// Of the ellipse 10 by 6 about the origin.
    Oval,
}

impl Quarter {
    fn shape(self) -> Shape {
        match self {
            Quarter::Round => Shape::Arc(ArcBy::Centre {
                centre: Spot::At(Point2::ORIGIN),
                start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
                end: Point2 { x: 0.0, y: 10.0 },
                turning: Turning::CounterClockwise,
            }),
            Quarter::Oval => Shape::EllipseArc(qymcad_ops::EllipseArcBy {
                ellipse: EllipseBy {
                    centre: Spot::At(Point2::ORIGIN),
                    major: Point2 { x: 10.0, y: 0.0 },
                    through: Point2 { x: 0.0, y: 6.0 },
                },
                start: Point2 { x: 10.0, y: 0.0 },
                end: Point2 { x: 0.0, y: 6.0 },
            }),
        }
    }
}

/// What an extension is asked: both ends to the next curve, or the end nearer the pointer to the farther upright.
#[derive(Clone, Copy, Debug)]
enum Asked {
    BothSides,
    OverTheFartherLine,
}

/// AN ARC AND AN ARC OF AN ELLIPSE ARE EXTENDED AS A LINE IS: a quarter of the circle of 10 and of the ellipse 10 by 6,
/// from (10, 0) round to the Y axis, with uprights at x = -5 and x = -8 and a level line at y = -6 across their way.
/// Both ends taken each to the next curve, the end on the Y axis runs round to x = -5 and the start down to y = -6;
/// the end nearer the pointer taken to the farther upright, it runs to x = -8 and the start stays at (10, 0).
#[test]
fn an_arc_and_an_arc_of_an_ellipse_are_extended_as_asked() {
    let mut failures = Vec::new();
    for quarter in [Quarter::Round, Quarter::Oval] {
        for asked in [Asked::BothSides, Asked::OverTheFartherLine] {
            let mut bench = Bench::new(&format!("ported-extend-{quarter:?}-{asked:?}"));
            let sketch = bench.sketch();
            let curve = curves(&bench.draw(sketch, quarter.shape()))[0];
            let legs = [
                Leg { from: Point2 { x: -5.0, y: -20.0 }, to: Point2 { x: -5.0, y: 20.0 } },
                Leg { from: Point2 { x: -8.0, y: -20.0 }, to: Point2 { x: -8.0, y: 20.0 } },
                Leg { from: Point2 { x: -20.0, y: -6.0 }, to: Point2 { x: 20.0, y: -6.0 } },
            ];
            let drawn = lines(&mut bench, sketch, &legs);
            let request = match asked {
                Asked::BothSides => ExtendCurve {
                    sketch,
                    entity: curve,
                    near: Point2 { x: 5.0, y: 5.0 },
                    ends: ExtendEnds::Both,
                    till: ExtendTill::Next,
                },
                Asked::OverTheFartherLine => ExtendCurve {
                    sketch,
                    entity: curve,
                    near: Point2 { x: -8.0, y: 5.0 },
                    ends: ExtendEnds::Nearer,
                    till: ExtendTill::Curve(drawn[1]),
                },
            };
            let outcome = bench.session.run(&OpRequest::Sketch(SketchOp::Extend(request)));
            bench.settle();
            let held = bench.sketch_held(sketch);
            let ends = held.entities.get(curve).and_then(|e| held.curve(e)).and_then(|c| c.ends());
            let Some(ends) = ends else {
                failures.push(format!("{quarter:?} {asked:?}: the curve is gone ({outcome:?})"));
                continue;
            };
            let fine = match asked {
                Asked::BothSides => (ends.end.x + 5.0).abs() < SAME && (ends.start.y + 6.0).abs() < SAME,
                Asked::OverTheFartherLine => {
                    (ends.end.x + 8.0).abs() < SAME && ends.start.distance(Point2 { x: 10.0, y: 0.0 }) < SAME
                }
            };
            if !fine {
                failures.push(format!("{quarter:?} {asked:?}: it runs from {:?} to {:?}", ends.start, ends.end));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// AN ARC WHOSE END IS JOINED TO A LINE IS NOT EXTENDED FROM THAT END: a line (0, 0) - (20, 0) held 20 long by a
/// dimension, an arc about (5, -15) starting on the line's left end, and a level line at y = 0.5 across the arc's way.
/// Extended near the joined end, it is not done and no point of the sketch moves by a bit. Reported behaviour: the
/// extension answered "Done", moved the line to (0.936, 0.260) - (20.936, 0.260) and the centre to (5.006, -15.019).
#[test]
fn an_arc_whose_end_is_joined_to_a_line_is_not_extended_from_that_end() {
    let mut bench = Bench::new("ported-extend-joined-arc");
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2::ORIGIN, to: Point2 { x: 20.0, y: 0.0 } }])[0];
    let held = bench.sketch_held(sketch);
    let ends = ends(&held, line);
    let size = ConstraintKind::Distance { first: ends.start, second: ends.end, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, size, 20.0, HeldSize::Refused));
    let _across =
        lines(&mut bench, sketch, &[Leg { from: Point2 { x: -30.0, y: 0.5 }, to: Point2 { x: 30.0, y: 0.5 } }]);
    let r = 250.0_f64.sqrt();
    let arc = curves(&bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: 5.0, y: -15.0 }),
            start: Spot::On(ends.start),
            end: Point2 { x: 5.0 - r, y: -15.0 },
            turning: Turning::CounterClockwise,
        }),
    ))[0];
    bench.settle();
    let places = |bench: &Bench| {
        let held = bench.sketch_held(sketch);
        held.points.iter().map(|p| [p.at.x.to_bits(), p.at.y.to_bits()]).collect::<Vec<_>>()
    };
    let before = places(&bench);
    let request = OpRequest::Sketch(SketchOp::Extend(ExtendCurve {
        sketch,
        entity: arc,
        near: Point2 { x: -0.5, y: -0.3 },
        ends: ExtendEnds::Nearer,
        till: ExtendTill::Next,
    }));
    let outcome = bench.session.run(&request);
    bench.settle();
    assert!(
        !matches!(outcome, OpOutcome::Done { .. }) && places(&bench) == before,
        "the joined end of the arc extended: {outcome:?}, the sketch moved {}",
        places(&bench) != before
    );
}
