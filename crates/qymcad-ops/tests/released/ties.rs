//! A constraint or a dimension does what it says, is refused in words, or is laid as a reference, never
//! over-defining the sketch in silence; a dimension's value is judged by its kind; a point held on a curve of any kind
//! lies on it; the gap between round edges and the length of an arc are measured as typed; a circle asked to touch two
//! curves at a radius is laid touching both.
//!
//! The Equal on two circles each with its radius is refused here: the Sketch workbench's tool makes the second radius
//! a reference in the same step, the request alone must not lay an Equal the radii contradict.

use qymcad_doc::{
    ConstraintKind, CurveRef, DimLabel, DimMode, DimensionValue, DistanceAxis, EdgeEnd, EdgeSide, EntityKind,
    EntityRec, EntityUse, Id, LabelAlong, LabelStand, RoundSize, SketchPointRec, SketchRec, SplineEnds, Turning,
    ValueInput, ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, AddDimension, ArcBy, CircleBy, DragPoints, DrawShape, EllipseBy, HeldSize, HeldTie, LineBy,
    OpRequest, SetValue, Shape, SketchOp, SplineBy, Spot, Ties, ValueOp,
};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, curves, points};
use crate::kit::{Leg, ends, freedom, lines};

/// The request of a dimension of `kind` and `value`, driving, doing `if_held` when the sketch holds what it measures.
pub(crate) fn dimension(sketch: Id<SketchRec>, kind: ConstraintKind, value: f64, if_held: HeldSize) -> OpRequest {
    OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch,
        kind,
        value: ValueInput::Literal(value),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held,
    }))
}

/// The request of a constraint of `kind`, doing `if_held` when the sketch holds it already.
pub(crate) fn constrain(sketch: Id<SketchRec>, kind: ConstraintKind, if_held: HeldTie) -> OpRequest {
    OpRequest::Sketch(SketchOp::Constrain(AddConstraint { sketch, kind, if_held }))
}

/// The places of every point of `sketch`, in order.
fn places(sketch: &SketchRec) -> Vec<Point2> {
    sketch.points.iter().map(|p| p.at).collect()
}

/// A slanted line (0, 0) -> (30, 10) of a fresh sketch.
struct Slanted {
    bench: Bench,
    sketch: Id<SketchRec>,
    line: Id<EntityRec>,
}

fn slanted(name: &str) -> Slanted {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let leg = Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 10.0 } };
    let line = lines(&mut bench, sketch, &[leg])[0];
    Slanted { bench, sketch, line }
}

#[test]
fn a_constraint_takes_one_freedom_and_a_repeat_is_refused_or_left_out_as_asked() {
    let Slanted { mut bench, sketch, line } = slanted("ported-ties-repeat");
    let at = ends(&bench.sketch_held(sketch), line);
    let level = ConstraintKind::Horizontal { first: at.start, second: at.end };
    let before = freedom(&bench, sketch);
    bench.run(&constrain(sketch, level.clone(), HeldTie::Refused));
    let after = freedom(&bench, sketch);
    assert!(after.free + 1 == before.free && after.redundant == 0, "{before:?} -> {after:?}");
    let count = |bench: &Bench| bench.sketch_held(sketch).constraints.len();
    let laid = count(&bench);
    let _again = bench.refused(&constrain(sketch, level.clone(), HeldTie::Refused));
    let _left = bench.session.run(&constrain(sketch, level, HeldTie::LeftOut));
    bench.settle();
    assert_eq!(count(&bench), laid, "a constraint the sketch holds already was laid twice");
}

#[test]
fn a_dimension_repeating_another_is_laid_as_a_reference_or_refused_as_asked() {
    let Slanted { mut bench, sketch, line } = slanted("ported-ties-dim-repeat");
    let at = ends(&bench.sketch_held(sketch), line);
    let length = 1000f64.sqrt();
    let kind = ConstraintKind::Distance { first: at.start, second: at.end, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, kind.clone(), length, HeldSize::Refused));
    let before = freedom(&bench, sketch);
    let _refused = bench.refused(&dimension(sketch, kind.clone(), length, HeldSize::Refused));
    bench.run(&dimension(sketch, kind, length, HeldSize::Reference));
    let s = bench.sketch_held(sketch);
    let modes: Vec<DimMode> = s.constraints.iter().filter_map(|c| c.dimension.as_ref().map(|d| d.mode)).collect();
    assert_eq!(modes, vec![DimMode::Driving, DimMode::Driven], "the repeat is not laid as a reference");
    let after = freedom(&bench, sketch);
    assert!(after.free == before.free && after.redundant == 0, "the reference took a freedom: {before:?} -> {after:?}");
}

#[test]
fn a_parallel_against_an_angle_of_45_deg_is_refused_and_the_points_stay() {
    let mut bench = Bench::new("ported-ties-parallel-angle");
    let sketch = bench.sketch();
    let l = lines(
        &mut bench,
        sketch,
        &[
            Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
            Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 30.0 } },
        ],
    );
    let s = bench.sketch_held(sketch);
    let first = ends(&s, l[0]);
    let second = ends(&s, l[1]);
    bench.run(&dimension(sketch, ConstraintKind::AngleLines { first, second }, 45.0, HeldSize::Refused));
    let before = places(&bench.sketch_held(sketch));
    let _refused = bench.refused(&constrain(sketch, ConstraintKind::Parallel { first, second }, HeldTie::Refused));
    let s = bench.sketch_held(sketch);
    assert!(!s.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::Parallel { .. })), "the Parallel stayed");
    assert_eq!(places(&s), before, "the points did not stay where they stood");
}

/// A circle about a point of the X axis.
struct Round {
    x: f64,
    radius: f64,
}

/// AN EQUAL ON TWO CIRCLES EACH DRIVEN BY ITS OWN RADIUS LAYS THE SECOND RADIUS AS A REFERENCE: the released
/// `independent_of` let Equal radii pass and its caller made a radius a reference first, so the sketch holds one
/// radius, not a contradiction. Circles of 10 and 7, each with its radius; after the Equal both stand at 10, the
/// radius of the second a reference.
#[test]
fn an_equal_on_two_circles_each_driven_by_its_own_radius_lays_the_second_as_a_reference() {
    let mut bench = Bench::new("ported-ties-equal-radii");
    let sketch = bench.sketch();
    let mut centres: Vec<Id<SketchPointRec>> = Vec::new();
    for round in [Round { x: 0.0, radius: 10.0 }, Round { x: 40.0, radius: 7.0 }] {
        let made = bench.draw(
            sketch,
            Shape::Circle(CircleBy::Centre {
                centre: Spot::At(Point2 { x: round.x, y: 0.0 }),
                rim: Point2 { x: round.x + round.radius, y: 0.0 },
            }),
        );
        let centre = points(&made)[0];
        let kind = ConstraintKind::Diameter { centre, size: RoundSize::Radius };
        bench.run(&dimension(sketch, kind, round.radius, HeldSize::Refused));
        centres.push(centre);
    }
    let kind = ConstraintKind::EqualRadius { first_centre: centres[0], second_centre: centres[1] };
    bench.run(&constrain(sketch, kind, HeldTie::Refused));
    let s = bench.sketch_held(sketch);
    let radius = |centre: Id<SketchPointRec>| {
        s.entities.iter().find_map(|e| match e.kind {
            EntityKind::Circle { centre: at, radius } if at == centre => Some(radius.mm),
            EntityKind::Line(_)
            | EntityKind::Arc(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => None,
        })
    };
    let mode = |centre: Id<SketchPointRec>| {
        s.constraints.iter().find_map(|c| match c.kind {
            ConstraintKind::Diameter { centre: at, .. } if at == centre => c.dimension.as_ref().map(|d| d.mode),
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
            | ConstraintKind::PointOnCurve { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::Concentric { .. }
            | ConstraintKind::AngleLines { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::DistancePL { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::CurveDistance { .. }
            | ConstraintKind::ArcLength { .. } => None,
        })
    };
    let radii: Vec<Option<f64>> = centres.iter().map(|c| radius(*c)).collect();
    assert!(radii.iter().all(|r| r.is_some_and(|r| (r - 10.0).abs() < 1e-6)), "the radii: {radii:?}");
    assert_eq!(mode(centres[0]), Some(DimMode::Driving), "the first radius stopped driving");
    assert_eq!(mode(centres[1]), Some(DimMode::Driven), "the second radius is no reference");
}

/// A value of a dimension of the table and whether its kind takes it.
struct Judged {
    measure: Measure,
    value: f64,
    verdict: Verdict,
}

/// What the dimension of a row measures.
#[derive(Clone, Copy, Debug)]
enum Measure {
    /// The length of the first line.
    Length,
    /// The angle between the two lines.
    Angle,
}

/// Whether the value of a row is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Taken,
    Refused,
}

#[test]
fn a_length_of_zero_or_less_and_an_angle_outside_the_opening_are_refused_and_the_shape_kept() {
    let rows = [
        Judged { measure: Measure::Length, value: -1.0, verdict: Verdict::Refused },
        Judged { measure: Measure::Length, value: 0.0, verdict: Verdict::Refused },
        Judged { measure: Measure::Length, value: 60.0, verdict: Verdict::Taken },
        Judged { measure: Measure::Angle, value: -30.0, verdict: Verdict::Refused },
        Judged { measure: Measure::Angle, value: 0.0, verdict: Verdict::Refused },
        Judged { measure: Measure::Angle, value: 180.0, verdict: Verdict::Refused },
        Judged { measure: Measure::Angle, value: 30.0, verdict: Verdict::Taken },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-ties-judged-{:?}-{}", row.measure, row.value));
        let sketch = bench.sketch();
        let l = lines(
            &mut bench,
            sketch,
            &[
                Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
                Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 30.0 } },
            ],
        );
        let s = bench.sketch_held(sketch);
        let first = ends(&s, l[0]);
        let second = ends(&s, l[1]);
        let kind = match row.measure {
            Measure::Angle => ConstraintKind::AngleLines { first, second },
            Measure::Length => {
                ConstraintKind::Distance { first: first.start, second: first.end, axis: DistanceAxis::Aligned }
            }
        };
        let request = dimension(sketch, kind, row.value, HeldSize::Refused);
        let before = places(&s);
        match bench.session.run(&request) {
            OpOutcome::Done { .. } if row.verdict == Verdict::Taken => {}
            OpOutcome::Refused(_) if row.verdict == Verdict::Refused => {
                bench.settle();
                if places(&bench.sketch_held(sketch)) != before {
                    faults.push(format!("{}: refused and the shape moved", row.value));
                }
            }
            other @ (OpOutcome::Done { .. }
            | OpOutcome::Unchanged
            | OpOutcome::Pending
            | OpOutcome::Refused(_)
            | OpOutcome::Busy) => {
                faults.push(format!("{:?} {}: {other:?}, wanted {:?}", row.measure, row.value, row.verdict));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A curve of one kind and a point drawn beside it, to be held on it or at a distance from it.
struct OnCurve {
    name: &'static str,
    shape: Shape,
    beside: Point2,
}

/// A curve of every kind the sketch draws, each with a point beside it: a line, a circle, an ellipse, a spline.
fn curves_of_every_kind() -> [OnCurve; 4] {
    [
        OnCurve {
            name: "a line",
            shape: Shape::Line(LineBy {
                from: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                to: Spot::At(Point2 { x: 30.0, y: 10.0 }),
            }),
            beside: Point2 { x: 10.0, y: 8.0 },
        },
        OnCurve {
            name: "a circle",
            shape: Shape::Circle(CircleBy::Centre {
                centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                rim: Point2 { x: 10.0, y: 0.0 },
            }),
            beside: Point2 { x: 3.0, y: 12.0 },
        },
        OnCurve {
            name: "an ellipse",
            shape: Shape::Ellipse(EllipseBy {
                centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                major: Point2 { x: 12.0, y: 0.0 },
                through: Point2 { x: 0.0, y: 6.0 },
            }),
            beside: Point2 { x: 5.0, y: 8.0 },
        },
        OnCurve {
            name: "a spline",
            shape: Shape::Spline(SplineBy {
                nodes: vec![
                    Spot::At(Point2 { x: -10.0, y: 0.0 }),
                    Spot::At(Point2 { x: 0.0, y: 5.0 }),
                    Spot::At(Point2 { x: 10.0, y: 0.0 }),
                ],
                ends: SplineEnds::Open,
            }),
            beside: Point2 { x: 4.0, y: 8.0 },
        },
    ]
}

/// The reference a constraint holds `curve` of `sketch` by.
fn curve_ref(sketch: &SketchRec, curve: Id<EntityRec>) -> CurveRef {
    match sketch.entities.get(curve).map(|e| e.kind.clone()) {
        Some(EntityKind::Line(line)) => CurveRef::Line(line),
        Some(EntityKind::Circle { centre, .. }) => CurveRef::Round { centre },
        Some(EntityKind::Ellipse { frame, span, .. }) => CurveRef::Oval { ellipse: frame, span },
        Some(EntityKind::Spline { .. }) => CurveRef::Spline { curve },
        other => panic!("a curve of a kind with no reference: {other:?}"),
    }
}

#[test]
fn a_point_held_on_a_curve_of_any_kind_lies_on_it() {
    let rows = curves_of_every_kind();
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-ties-on-{}", row.name));
        let sketch = bench.sketch();
        let curve = curves(&bench.draw(sketch, row.shape))[0];
        let point = points(&bench.draw(sketch, Shape::Point(Spot::At(row.beside))))[0];
        let s = bench.sketch_held(sketch);
        let on = curve_ref(&s, curve);
        bench.run(&constrain(sketch, ConstraintKind::PointOnCurve { point, curve: on }, HeldTie::Refused));
        let s = bench.sketch_held(sketch);
        let at = s.point_at(point).expect("the point");
        let off = s.entities.get(curve).and_then(|e| s.curve(e)).map(|c| c.nearest(at).point.distance(at));
        if !off.is_some_and(|off| off < 1e-6) {
            faults.push(format!("{}: the point stands {off:?} off the curve", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A POINT IS HELD AT A DISTANCE FROM A CURVE OF ANY KIND: beside a line, a circle, an ellipse and a spline, a
/// dimension of 4 from the point to the curve leaves the point 4 from the curve's nearest point.
#[test]
fn a_point_is_held_at_its_distance_from_a_curve_of_any_kind() {
    let rows = curves_of_every_kind();
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-distance-to-{}", row.name));
        let sketch = bench.sketch();
        let curve = curves(&bench.draw(sketch, row.shape))[0];
        let point = points(&bench.draw(sketch, Shape::Point(Spot::At(row.beside))))[0];
        let s = bench.sketch_held(sketch);
        let to = curve_ref(&s, curve);
        let kind = ConstraintKind::CurveDistance { from: CurveRef::Point { point }, to };
        bench.run(&dimension(sketch, kind, 4.0, HeldSize::Refused));
        let s = bench.sketch_held(sketch);
        let at = s.point_at(point).expect("the point");
        let off = s.entities.get(curve).and_then(|e| s.curve(e)).map(|c| c.nearest(at).point.distance(at));
        if !off.is_some_and(|off| (off - 4.0).abs() < 1e-6) {
            faults.push(format!("{}: the point stands {off:?} off the curve, not 4", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_gap_between_two_round_edges_is_measured_across_and_drives_them_apart() {
    let mut bench = Bench::new("ported-ties-gap");
    let sketch = bench.sketch();
    let mut centres: Vec<Id<SketchPointRec>> = Vec::new();
    for x in [0.0, 50.0] {
        let made = bench.draw(
            sketch,
            Shape::Circle(CircleBy::Centre {
                centre: Spot::At(Point2 { x, y: 0.0 }),
                rim: Point2 { x: x + 5.0, y: 0.0 },
            }),
        );
        let centre = points(&made)[0];
        centres.push(centre);
        let kind = ConstraintKind::Diameter { centre, size: RoundSize::Radius };
        bench.run(&dimension(sketch, kind, 5.0, HeldSize::Refused));
    }
    let gap = ConstraintKind::EdgeDistance {
        first: EdgeEnd { centre: centres[0], side: EdgeSide::Near },
        second: EdgeEnd { centre: centres[1], side: EdgeSide::Near },
    };
    let made = bench.run(&dimension(sketch, gap, 40.0, HeldSize::Refused));
    let constraint = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(c) = id { Some(*c) } else { None })
        .expect("the gap");
    bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue {
        key: ValueKey::Dimension(DimensionValue { sketch, constraint }),
        input: ValueInput::Literal(50.0),
    })));
    let s = bench.sketch_held(sketch);
    let place = |p| s.point_at(p).expect("a centre");
    let apart = place(centres[0]).distance(place(centres[1]));
    assert!((apart - 60.0).abs() < 1e-6, "a gap of 50 between edges of 5 holds the centres {apart} apart, not 60");
}

#[test]
fn the_length_of_an_arc_is_measured_along_it_and_drives_it() {
    let mut bench = Bench::new("ported-ties-arc-length");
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
    let s = bench.sketch_held(sketch);
    let Some(EntityKind::Arc(ends_of_arc)) = s.entities.get(arc).map(|e| e.kind.clone()) else { panic!("an arc") };
    let quarter = 5.0 * std::f64::consts::PI;
    let length = ConstraintKind::ArcLength { arc: ends_of_arc };
    let made = bench.run(&dimension(sketch, length, quarter, HeldSize::Refused));
    let constraint = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(c) = id { Some(*c) } else { None })
        .expect("the arc length");
    bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue {
        key: ValueKey::Dimension(DimensionValue { sketch, constraint }),
        input: ValueInput::Literal(20.0),
    })));
    let s = bench.sketch_held(sketch);
    let length = s.entities.get(arc).and_then(|e| s.curve(e)).map(|c| c.length());
    assert!(length.is_some_and(|l| (l - 20.0).abs() < 1e-6), "the arc runs {length:?}, not 20");
}

/// Two curves a circle is asked to touch, drawn into a sketch, and near where its centre is asked for.
struct TouchRow {
    name: &'static str,
    first: Shape,
    second: Shape,
    near: Point2,
    chosen: Chosen,
}

/// How near the point asked the answer must stand, mm: the one of the answers by it.
#[derive(Clone, Copy, Debug)]
struct Chosen {
    within: f64,
}

/// A CIRCLE TOUCHING TWO CURVES HAS ITS RADIUS: two lines crossing, a line and a circle, two circles apart, a spline
/// and a line - a circle of radius 3 asked for near a point between the two is laid touching both, its centre 3 from
/// each, the one of the circles touching both that stands by the point, above the line or the line of the centres.
#[test]
fn a_circle_touching_two_curves_is_laid_with_its_radius() {
    let p = |x: f64, y: f64| Point2 { x, y };
    let line = |leg: Leg| Shape::Line(LineBy { from: Spot::At(leg.from), to: Spot::At(leg.to) });
    let circle = |centre: Point2, radius: f64| {
        Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim: p(centre.x + radius, centre.y) })
    };
    let spline = Shape::Spline(SplineBy {
        nodes: vec![Spot::At(p(0.0, 5.0)), Spot::At(p(15.0, 8.0)), Spot::At(p(30.0, 5.0))],
        ends: SplineEnds::Open,
    });
    let rows = [
        TouchRow {
            name: "two lines",
            first: line(Leg { from: p(0.0, 0.0), to: p(40.0, 0.0) }),
            second: line(Leg { from: p(0.0, 0.0), to: p(0.0, 40.0) }),
            near: p(4.0, 4.0),
            chosen: Chosen { within: 3.0 },
        },
        TouchRow {
            name: "a line and a circle",
            first: line(Leg { from: p(0.0, 0.0), to: p(40.0, 0.0) }),
            second: circle(p(20.0, 12.0), 8.0),
            near: p(15.0, 3.0),
            chosen: Chosen { within: 3.0 },
        },
        TouchRow {
            name: "two circles",
            first: circle(p(0.0, 0.0), 8.0),
            second: circle(p(20.0, 0.0), 8.0),
            near: p(10.0, 4.0),
            chosen: Chosen { within: 3.0 },
        },
        TouchRow {
            name: "a spline and a line",
            first: spline,
            second: line(Leg { from: p(0.0, 0.0), to: p(40.0, 0.0) }),
            // a spline over a line touches a circle of 3 on the line only where it comes down to 6, near its ends
            near: p(4.0, 3.0),
            chosen: Chosen { within: 4.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-touching-{}", row.name.replace(' ', "-")));
        let sketch = bench.sketch();
        let touched = vec![curves(&bench.draw(sketch, row.first))[0], curves(&bench.draw(sketch, row.second))[0]];
        let ask = Shape::Circle(CircleBy::Touching {
            curves: touched.clone(),
            near: row.near,
            radius: ValueInput::Literal(3.0),
        });
        let made = curves(&bench.draw(sketch, ask));
        let s = bench.sketch_held(sketch);
        let Some(EntityKind::Circle { centre, .. }) =
            made.first().and_then(|e| s.entities.get(*e)).map(|e| e.kind.clone())
        else {
            faults.push(format!("{}: no circle laid", row.name));
            continue;
        };
        let at = s.point_at(centre).expect("the centre");
        let radius = made.first().and_then(|e| s.entities.get(*e)).and_then(|e| s.radius_of(e)).map(|r| r.mm);
        let off: Vec<f64> = touched
            .iter()
            .filter_map(|e| s.entities.get(*e).and_then(|e| s.curve(e)))
            .map(|c| c.nearest(at).point.distance(at))
            .collect();
        let both = off.len() == 2 && off.iter().all(|d| (d - 3.0).abs() < 1e-4);
        // of the circles touching both, the one by the point asked: within its radius of it
        let by = at.distance(row.near) < row.chosen.within;
        if !radius.is_some_and(|r| (r - 3.0).abs() < 1e-6) || !both || at.y <= 0.0 || !by {
            faults.push(format!("{}: radius {radius:?}, the centre {at:?} stands {off:?} from the two", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The line of `leg` drawn in `sketch`, tied to what its ends land on, as the line tool draws it; its points.
fn tied_line(bench: &mut Bench, sketch: Id<SketchRec>, leg: Leg) -> Vec<Id<SketchPointRec>> {
    let shape = Shape::Line(LineBy { from: Spot::At(leg.from), to: Spot::At(leg.to) });
    let draw = DrawShape { sketch, shape, usage: EntityUse::Geometry, ties: Ties::Auto };
    points(&bench.run(&OpRequest::Sketch(SketchOp::Draw(draw))))
}

/// A LINE STARTED ON A CURVE OF ANY KIND IS HELD ON IT: from the point of a line, a circle, an ellipse and a spline
/// nearest the point beside it, a line drawn 8 out tied to what it landed on; its start led to the point beside the
/// curve comes to rest on the curve again.
#[test]
fn a_line_started_on_a_curve_of_any_kind_is_held_on_it() {
    let mut faults = Vec::new();
    for row in curves_of_every_kind() {
        let mut bench = Bench::new(&format!("ported-ties-started-on-{}", row.name));
        let sketch = bench.sketch();
        let curve = curves(&bench.draw(sketch, row.shape))[0];
        let s = bench.sketch_held(sketch);
        let on = s.entities.get(curve).and_then(|e| s.curve(e)).expect("the curve").nearest(row.beside).point;
        let ends = tied_line(&mut bench, sketch, Leg { from: on, to: Point2 { x: on.x + 8.0, y: on.y + 8.0 } });
        let s = bench.sketch_held(sketch);
        let Some(start) = ends.iter().copied().find(|p| s.points.get(*p).is_some_and(|q| q.at.distance(on) < 1e-6))
        else {
            faults.push(format!("{}: the line has no end where it was started", row.name));
            continue;
        };
        let drag = DragPoints { sketch, grip: vec![start], to: row.beside };
        let _led = bench.run(&OpRequest::Sketch(SketchOp::DragPoints(drag)));
        let s = bench.sketch_held(sketch);
        let at = s.point_at(start).expect("the start");
        let off = s.entities.get(curve).and_then(|e| s.curve(e)).map(|c| c.nearest(at).point.distance(at));
        if !off.is_some_and(|off| off < 1e-6) {
            faults.push(format!("{}: the start led off stands {off:?} off the curve", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN ARC LEAVING THE END OF A SPLINE LEAVES IT ALONG ITS TANGENT: a spline through (-10, 0), (0, 5), (10, 0), an arc
/// drawn from its end at (10, 0) to (20, 6) along the tangent there; the arc starts at that end and runs off it the way
/// the spline runs into it.
#[test]
fn an_arc_leaving_the_end_of_a_spline_leaves_it_along_its_tangent() {
    let mut bench = Bench::new("ported-ties-tangent-from-spline");
    let sketch = bench.sketch();
    let spline = Shape::Spline(SplineBy {
        nodes: vec![
            Spot::At(Point2 { x: -10.0, y: 0.0 }),
            Spot::At(Point2 { x: 0.0, y: 5.0 }),
            Spot::At(Point2 { x: 10.0, y: 0.0 }),
        ],
        ends: SplineEnds::Open,
    });
    let made = bench.draw(sketch, spline);
    let spline = curves(&made)[0];
    let s = bench.sketch_held(sketch);
    let end = points(&made)
        .into_iter()
        .find(|p| s.points.get(*p).is_some_and(|q| q.at.distance(Point2 { x: 10.0, y: 0.0 }) < 1e-6))
        .expect("the end of the spline at (10, 0)");
    let arc = ArcBy::Tangent { from: spline, at: end, end: Point2 { x: 20.0, y: 6.0 } };
    let outcome = bench.outcome(&OpRequest::Sketch(SketchOp::Draw(DrawShape {
        sketch,
        shape: Shape::Arc(arc),
        usage: EntityUse::Geometry,
        ties: Ties::Auto,
    })));
    let OpOutcome::Done { made, .. } = outcome else {
        panic!("the tangent arc from the end of the spline: {outcome:?}")
    };
    let s = bench.sketch_held(sketch);
    let curve_of = |id| s.entities.get(id).and_then(|e| s.curve(e)).expect("a curve");
    let arc = curve_of(curves(&made)[0]);
    let into = curve_of(spline);
    let start = arc.at(arc.range().from);
    let out = arc.tangent(arc.range().from).map(qymcad_math::Unit2::get);
    let arrives = into.tangent(into.range().to).map(qymcad_math::Unit2::get);
    assert!(
        start.distance(Point2 { x: 10.0, y: 0.0 }) < 1e-6,
        "the arc starts at {start:?}, not the end of the spline"
    );
    let along = out.zip(arrives).map(|(out, arrives)| out.dot(arrives));
    assert!(along.is_some_and(|d| d > 1.0 - 1e-9), "the arc leaves the spline turned: cosine {along:?}");
}

/// A LINE STARTED ON A CENTRE LINE OF A CIRCLE IS TIED TO NOTHING BUT WHAT IT TOUCHES: a circle R10 about (20, 20),
/// a line drawn out from each of its four quadrants and from two places on its dashed centre lines past the rim (the
/// upright one above, the level one to the right), tied as the line tool ties - no tie of the line's start is level or
/// upright with the centre: the centre lines are drawn to aim by, not geometry of the sketch. Reported behaviour: a
/// line from the top of a circle was held upright with its centre ("Vertical" on the centre line).
#[test]
fn a_line_started_on_a_centre_line_of_a_circle_is_tied_to_nothing_but_what_it_touches() {
    let starts = [
        Point2 { x: 30.0, y: 20.0 },
        Point2 { x: 20.0, y: 30.0 },
        Point2 { x: 10.0, y: 20.0 },
        Point2 { x: 20.0, y: 10.0 },
        Point2 { x: 20.0, y: 32.0 },
        Point2 { x: 32.0, y: 20.0 },
    ];
    let mut faults = Vec::new();
    for from in starts {
        let mut bench = Bench::new(&format!("centre-line-ties-{}-{}", from.x, from.y));
        let sketch = bench.sketch();
        let circle = Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 20.0, y: 20.0 }),
            rim: Point2 { x: 30.0, y: 20.0 },
        });
        let _circle = bench.draw(sketch, circle);
        let ends = tied_line(&mut bench, sketch, Leg { from, to: Point2 { x: from.x + 15.0, y: from.y + 9.0 } });
        let s = bench.sketch_held(sketch);
        let aligned: Vec<&ConstraintKind> = s
            .constraints
            .iter()
            .map(|c| &c.kind)
            .filter(|kind| {
                matches!(kind, ConstraintKind::Horizontal { first, second } | ConstraintKind::Vertical { first, second }
                    if ends.contains(first) || ends.contains(second))
            })
            .collect();
        if !aligned.is_empty() {
            faults.push(format!("from {from:?}: {aligned:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CIRCLE HELD AT THE ORIGIN IS NOT DEFINED UNTIL ITS RADIUS IS: a circle R10 drawn with its centre on the origin of
/// the sheet, tied to it - one freedom left, and its centre among the circles whose radius is free; its radius given
/// 10 - none left, and no radius free. Reported behaviour: the circle at the origin with no radius was drawn as
/// defined.
#[test]
fn a_circle_held_at_the_origin_is_not_defined_until_its_radius_is() {
    let mut bench = Bench::new("circle-at-origin-radius-free");
    let sketch = bench.sketch();
    let origin = bench.doc(|doc| doc.sketch(sketch).map(|s| s.frame.origin).expect("the sketch"));
    let draw = DrawShape {
        sketch,
        shape: Shape::Circle(CircleBy::Centre { centre: Spot::On(origin), rim: Point2 { x: 10.0, y: 0.0 } }),
        usage: EntityUse::Geometry,
        ties: Ties::Auto,
    };
    let made = bench.run(&OpRequest::Sketch(SketchOp::Draw(draw)));
    let s = bench.sketch_held(sketch);
    let centre = s.entities.iter().find_map(|e| match e.kind {
        EntityKind::Circle { centre, .. } => Some(centre),
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
    });
    let centre = centre.expect("GUARD: a circle drawn");
    assert!(!made.is_empty(), "GUARD: the circle is drawn");
    let loose = freedom(&bench, sketch);
    bench.run(&dimension(
        sketch,
        ConstraintKind::Diameter { centre, size: RoundSize::Radius },
        10.0,
        HeldSize::Refused,
    ));
    let sized = freedom(&bench, sketch);
    assert!(
        loose.free == 1 && loose.free_radii.contains(&centre) && sized.free == 0 && sized.free_radii.is_empty(),
        "at the origin: {loose:?}; its radius given: {sized:?}"
    );
}
