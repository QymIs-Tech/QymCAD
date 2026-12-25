//! A TRIM KEEPS WHAT HELD THE CURVE AND TAKES ONLY WHAT IS UNDER THE CLICK: a point held on a spline stays on what is
//! left of it after its far end is trimmed, and follows it as a node moves; a circle crossed by two uprights trimmed
//! at its top keeps its radius dimension, which still drives it, and the ends of the arc left stay on the uprights as
//! the radius grows; an arc trimmed at a line across it is shorter; a line and a circle trimmed either way make a
//! notch; a construction line bounds a trim; the pieces of a line cut by a circle stay on its straight; a click of
//! Trim on every case of the matrix leaves nothing under it; a point placed at the middle of a line and a reference
//! dimension of it outlive its trim.

use qymcad_doc::{
    ConstraintKind, CurveRef, DimensionValue, DistanceAxis, EntityKind, EntityRec, EntityUse, Id, PointMade, RoundSize,
    SketchPointRec, SketchRec, SplineEnds, Turning, ValueInput, ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{
    ArcBy, DragPoints, HeldSize, HeldTie, OpRequest, RectBy, Reference, ReferencePoint, Shape, SketchOp, SplineBy, Spot,
};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, at, curves, points};
use crate::kit::{Leg, SAME, circle, constraint_made, ends, kinds, line, point_at, trim};
use crate::ties::{constrain, dimension};

/// How far `point` of `sketch` stands from the nearest curve of the kind `spline` picks.
fn off_the_spline(sketch: &SketchRec, point: Id<SketchPointRec>) -> f64 {
    let Some(p) = sketch.point_at(point) else { return f64::INFINITY };
    sketch
        .entities
        .iter()
        .filter(|e| matches!(e.kind, EntityKind::Spline { .. }))
        .filter_map(|e| sketch.curve(e))
        .map(|c| c.nearest(p).point.distance(p))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_point_on_a_spline_stays_on_what_is_left_of_it_after_a_trim() {
    let mut bench = Bench::new("ported-trims-spline");
    let sketch = bench.sketch();
    let nodes =
        [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 10.0, y: 6.0 }, Point2 { x: 20.0, y: 0.0 }, Point2 { x: 30.0, y: 6.0 }]
            .map(Spot::At)
            .to_vec();
    let spline = curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open })))[0];
    let leaning =
        curves(&bench.draw(sketch, line(Leg { from: Point2 { x: 5.0, y: -10.0 }, to: Point2 { x: 6.0, y: 3.0 } })))[0];
    let _upright =
        bench.draw(sketch, line(Leg { from: Point2 { x: 25.0, y: -10.0 }, to: Point2 { x: 25.0, y: 20.0 } }));
    let end = ends(&bench.sketch_held(sketch), leaning).end;
    let on = ConstraintKind::PointOnCurve { point: end, curve: CurveRef::Spline { curve: spline } };
    bench.run(&constrain(sketch, on, HeldTie::Refused));
    bench.run(&trim(sketch, spline, Point2 { x: 29.0, y: 5.0 }));
    let s = bench.sketch_held(sketch);
    let mut faults = Vec::new();
    let held =
        s.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::PointOnCurve { point, .. } if point == end));
    if !held {
        faults.push("the end of the line lost its place on the spline when its far end was trimmed".to_owned());
    }
    let first = s
        .entities
        .iter()
        .find_map(
            |e| if let EntityKind::Spline { ref nodes, .. } = e.kind { nodes.first().map(|n| n.point) } else { None },
        )
        .expect("what is left of the spline");
    let from = at(&bench, sketch, first);
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch,
        grip: vec![first],
        to: Point2 { x: from.x, y: from.y - 3.0 },
    })));
    let off = off_the_spline(&bench.sketch_held(sketch), end);
    if off > SAME {
        faults.push(format!("the end of the line stands {off:.6} off the spline after its first node moved"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A circle of R10 about the fixed origin with its radius dimensioned, crossed by uprights at x = -4 and x = 4 from
/// y = -20 to 20, its top trimmed away: the bench, the sketch, the centre and the radius.
struct Pie {
    bench: Bench,
    sketch: Id<SketchRec>,
    centre: Id<SketchPointRec>,
    radius: ValueKey,
}

/// Whether the ends of the uprights and the centre of the circle are fixed.
#[derive(Clone, Copy)]
enum Pinned {
    Free,
    Fixed,
}

fn pie(name: &str, pinned: Pinned) -> Pie {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let round = curves(&bench.draw(sketch, circle(Point2 { x: 0.0, y: 0.0 }, 10.0)))[0];
    let centre = match bench.sketch_held(sketch).entities.get(round).map(|e| e.kind.clone()) {
        Some(EntityKind::Circle { centre, .. }) => centre,
        other => panic!("a circle: {other:?}"),
    };
    let made = bench.run(&dimension(
        sketch,
        ConstraintKind::Diameter { centre, size: RoundSize::Radius },
        10.0,
        HeldSize::Refused,
    ));
    let constraint = constraint_made(&made);
    for x in [-4.0, 4.0] {
        bench.draw(sketch, line(Leg { from: Point2 { x, y: -20.0 }, to: Point2 { x, y: 20.0 } }));
    }
    if let Pinned::Fixed = pinned {
        let held = bench.sketch_held(sketch);
        let pins: Vec<_> = [
            Point2 { x: -4.0, y: -20.0 },
            Point2 { x: -4.0, y: 20.0 },
            Point2 { x: 4.0, y: -20.0 },
            Point2 { x: 4.0, y: 20.0 },
        ]
        .iter()
        .filter_map(|p| point_at(&held, *p))
        .chain([centre])
        .collect();
        for point in pins {
            bench.run(&constrain(sketch, ConstraintKind::Fixed { point }, HeldTie::Refused));
        }
    }
    bench.run(&trim(sketch, round, Point2 { x: 0.0, y: 10.0 }));
    Pie { bench, sketch, centre, radius: ValueKey::Dimension(DimensionValue { sketch, constraint }) }
}

/// The radius of the round curves of `sketch` about `centre`.
fn radius_about(bench: &Bench, sketch: Id<SketchRec>, centre: Id<SketchPointRec>) -> Option<f64> {
    let s = bench.sketch_held(sketch);
    s.entities.iter().find_map(|e| match e.kind {
        EntityKind::Arc(arc) if arc.centre == centre => {
            Some(at(bench, sketch, arc.start).distance(at(bench, sketch, centre)))
        }
        EntityKind::Circle { centre: c, radius } if c == centre => Some(radius.mm),
        EntityKind::Line(_)
        | EntityKind::Arc(_)
        | EntityKind::Circle { .. }
        | EntityKind::Ellipse { .. }
        | EntityKind::Spline { .. } => None,
    })
}

#[test]
fn a_trimmed_circle_keeps_its_radius_dimension_and_it_still_drives_it() {
    let Pie { mut bench, sketch, centre, radius } = pie("ported-trims-pie-dimension", Pinned::Free);
    let mut faults = Vec::new();
    let kept = bench.session.read().head().evaluation.number(&radius).ok();
    if kept.is_none_or(|r| (r - 10.0).abs() > SAME) {
        faults.push(format!("the radius dimension after the trim reads {kept:?}, not 10"));
    }
    let now = radius_about(&bench, sketch, centre);
    if now.is_none_or(|r| (r - 10.0).abs() > SAME) {
        faults.push(format!("the trim moved the radius to {now:?}"));
    }
    let _set = bench.set(radius, ValueInput::Literal(13.0));
    bench.settle();
    let after = radius_about(&bench, sketch, centre);
    if after.is_none_or(|r| (r - 13.0).abs() > SAME) {
        faults.push(format!("the radius set to 13 left the arc at {after:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_ends_of_a_trimmed_arc_stay_on_the_lines_that_cut_it_as_the_radius_grows() {
    let Pie { mut bench, sketch, radius, .. } = pie("ported-trims-pie-anchored", Pinned::Fixed);
    let _set = bench.set(radius, ValueInput::Literal(14.0));
    bench.settle();
    let s = bench.sketch_held(sketch);
    let ends: Vec<Point2> = s
        .entities
        .iter()
        .filter_map(|e| if let EntityKind::Arc(arc) = e.kind { Some([arc.start, arc.end]) } else { None })
        .flatten()
        .map(|p| at(&bench, sketch, p))
        .collect();
    let drifted: Vec<&Point2> = ends.iter().filter(|p| (p.x.abs() - 4.0).abs() > SAME).collect();
    assert!(
        !ends.is_empty() && drifted.is_empty(),
        "the ends of the arc at R14 stand at {ends:?}, not on x = -4 and 4"
    );
}

#[test]
fn an_arc_trimmed_at_a_line_across_it_is_shorter() {
    let mut bench = Bench::new("ported-trims-arc");
    let sketch = bench.sketch();
    let arc = curves(&bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
            end: Point2 { x: -10.0, y: 0.0 },
            turning: Turning::CounterClockwise,
        }),
    ))[0];
    bench.draw(sketch, line(Leg { from: Point2 { x: 0.0, y: -15.0 }, to: Point2 { x: 0.0, y: 15.0 } }));
    let long = |bench: &Bench| {
        let s = bench.sketch_held(sketch);
        s.entities
            .iter()
            .filter(|e| matches!(e.kind, EntityKind::Arc(_)))
            .filter_map(|e| s.curve(e))
            .map(|c| c.length())
            .sum::<f64>()
    };
    let before = long(&bench);
    bench.run(&trim(sketch, arc, Point2 { x: -7.0, y: 7.0 }));
    let after = long(&bench);
    let k = kinds(&bench.sketch_held(sketch));
    assert!(
        k.arcs == 1 && (after - before / 2.0).abs() < 1e-6,
        "{} arcs {after:.4} long after the trim, not one of half {before:.4}",
        k.arcs
    );
}

/// Which of a line and a circle is trimmed first.
#[derive(Clone, Copy, Debug)]
enum Order {
    CircleFirst,
    LineFirst,
}

#[test]
fn a_line_and_a_circle_trimmed_either_way_make_a_notch() {
    let mut faults = Vec::new();
    for order in [Order::CircleFirst, Order::LineFirst] {
        let mut bench = Bench::new(&format!("ported-trims-notch-{order:?}"));
        let sketch = bench.sketch();
        let straight = curves(
            &bench.draw(sketch, line(Leg { from: Point2 { x: -10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } })),
        )[0];
        let round = curves(&bench.draw(sketch, circle(Point2 { x: 0.0, y: 0.0 }, 5.0)))[0];
        let steps = match order {
            Order::CircleFirst => {
                [trim(sketch, round, Point2 { x: 0.0, y: 5.0 }), trim(sketch, straight, Point2 { x: 0.0, y: 0.0 })]
            }
            Order::LineFirst => {
                [trim(sketch, straight, Point2 { x: 0.0, y: 0.0 }), trim(sketch, round, Point2 { x: 0.0, y: 5.0 })]
            }
        };
        for step in &steps {
            bench.run(step);
        }
        let k = kinds(&bench.sketch_held(sketch));
        if k.arcs != 1 || k.lines != 2 {
            faults.push(format!("{order:?}: {} arcs and {} lines, not an arc and two pieces", k.arcs, k.lines));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_construction_line_bounds_a_trim() {
    let mut bench = Bench::new("ported-trims-construction");
    let sketch = bench.sketch();
    let drawn =
        curves(&bench.draw(sketch, line(Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } })))[0];
    bench.draw_as(
        sketch,
        line(Leg { from: Point2 { x: 5.0, y: -5.0 }, to: Point2 { x: 5.0, y: 5.0 } }),
        EntityUse::Construction,
    );
    bench.run(&trim(sketch, drawn, Point2 { x: 8.0, y: 0.0 }));
    let s = bench.sketch_held(sketch);
    let left: Vec<f64> = s
        .entities
        .iter()
        .filter(|e| e.usage == EntityUse::Geometry)
        .filter_map(|e| s.curve(e))
        .map(|c| c.length())
        .collect();
    assert!(
        left.len() == 1 && (left[0] - 5.0).abs() < SAME,
        "the geometry left after the trim is {left:?}, not one line of 5"
    );
}

#[test]
fn the_pieces_of_a_line_cut_by_a_circle_stay_on_its_straight() {
    let mut bench = Bench::new("ported-trims-pieces");
    let sketch = bench.sketch();
    let straight =
        curves(&bench.draw(sketch, line(Leg { from: Point2 { x: -10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } })))[0];
    bench.draw(sketch, circle(Point2 { x: 0.0, y: 0.0 }, 5.0));
    let held = bench.sketch_held(sketch);
    for p in [Point2 { x: -10.0, y: 0.0 }, Point2 { x: 10.0, y: 0.0 }] {
        let point = point_at(&held, p).expect("an end of the line");
        bench.run(&constrain(sketch, ConstraintKind::Fixed { point }, HeldTie::Refused));
    }
    bench.run(&trim(sketch, straight, Point2 { x: 0.0, y: 0.0 }));
    let mut faults = Vec::new();
    if kinds(&bench.sketch_held(sketch)).lines != 2 {
        faults.push(format!("{} lines left, not two pieces", kinds(&bench.sketch_held(sketch)).lines));
    }
    let cut = point_at(&bench.sketch_held(sketch), Point2 { x: 5.0, y: 0.0 }).expect("the cut end at (5, 0)");
    bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch,
        grip: vec![cut],
        to: Point2 { x: 5.0, y: 5.0 },
    })));
    let went = at(&bench, sketch, cut);
    if went.y.abs() > SAME {
        faults.push(format!("the cut end dragged up stands at {went:?}, off the straight of the line"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A case of the matrix of clicks: its name, what is drawn, and where Trim is clicked in turn.
struct Clicks {
    name: &'static str,
    shapes: Vec<Shape>,
    at: Vec<Point2>,
}

/// A curve and how far it stands from a place.
struct Near {
    entity: Id<EntityRec>,
    off: f64,
}

/// The nearest geometry curve of `sketch` to `p` and how far it stands.
fn nearest(sketch: &SketchRec, p: Point2) -> Option<Near> {
    sketch
        .entities
        .iter()
        .filter(|e| e.usage == EntityUse::Geometry)
        .filter_map(|e| sketch.curve(e).map(|c| Near { entity: e.id, off: c.nearest(p).point.distance(p) }))
        .min_by(|a, b| a.off.total_cmp(&b.off))
}

/// The cases of the matrix of clicks.
fn click_cases() -> Vec<Clicks> {
    let rect = |a: Point2, b: Point2| Shape::Rect(RectBy::Corners { first: Spot::At(a), opposite: b });
    let r = std::f64::consts::FRAC_1_SQRT_2 * 10.0;
    let mut grid = Vec::new();
    for k in [0.0, 10.0, 20.0] {
        grid.push(line(Leg { from: Point2 { x: -5.0, y: k }, to: Point2 { x: 25.0, y: k } }));
        grid.push(line(Leg { from: Point2 { x: k, y: -5.0 }, to: Point2 { x: k, y: 25.0 } }));
    }
    vec![
        Clicks {
            name: "a line across a rectangle",
            shapes: vec![
                rect(Point2 { x: 0.0, y: 0.0 }, Point2 { x: 40.0, y: 30.0 }),
                line(Leg { from: Point2 { x: -10.0, y: 15.0 }, to: Point2 { x: 50.0, y: 15.0 } }),
            ],
            at: vec![
                Point2 { x: -5.0, y: 15.0 },
                Point2 { x: 45.0, y: 15.0 },
                Point2 { x: 20.0, y: 15.0 },
                Point2 { x: 0.0, y: 5.0 },
            ],
        },
        Clicks {
            name: "a cross of two lines",
            shapes: vec![
                line(Leg { from: Point2 { x: -20.0, y: -20.0 }, to: Point2 { x: 20.0, y: 20.0 } }),
                line(Leg { from: Point2 { x: -20.0, y: 20.0 }, to: Point2 { x: 20.0, y: -20.0 } }),
            ],
            at: vec![
                Point2 { x: 10.0, y: 10.0 },
                Point2 { x: -10.0, y: 10.0 },
                Point2 { x: 10.0, y: -10.0 },
                Point2 { x: -10.0, y: -10.0 },
            ],
        },
        Clicks {
            name: "a grid of three by three",
            shapes: grid,
            at: vec![
                Point2 { x: 5.0, y: 10.0 },
                Point2 { x: 15.0, y: 10.0 },
                Point2 { x: 10.0, y: 5.0 },
                Point2 { x: 10.0, y: 22.5 },
                Point2 { x: -2.0, y: 20.0 },
            ],
        },
        Clicks {
            name: "a line crossing nothing",
            shapes: vec![line(Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } })],
            at: vec![Point2 { x: 15.0, y: 0.0 }],
        },
        Clicks {
            name: "a circle crossing nothing",
            shapes: vec![circle(Point2 { x: 0.0, y: 0.0 }, 10.0)],
            at: vec![Point2 { x: 10.0, y: 0.0 }],
        },
        Clicks {
            name: "an arc whose crossings are its ends",
            shapes: vec![
                Shape::Arc(ArcBy::Centre {
                    centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                    start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
                    end: Point2 { x: 0.0, y: 10.0 },
                    turning: Turning::CounterClockwise,
                }),
                line(Leg { from: Point2 { x: 10.0, y: -5.0 }, to: Point2 { x: 10.0, y: 5.0 } }),
                line(Leg { from: Point2 { x: -5.0, y: 10.0 }, to: Point2 { x: 5.0, y: 10.0 } }),
            ],
            at: vec![Point2 { x: r, y: r }],
        },
        Clicks {
            name: "a circle touched at one point",
            shapes: vec![
                circle(Point2 { x: 0.0, y: 0.0 }, 10.0),
                line(Leg { from: Point2 { x: 10.0, y: -5.0 }, to: Point2 { x: 10.0, y: 5.0 } }),
            ],
            at: vec![Point2 { x: -10.0, y: 0.0 }],
        },
    ]
}

#[test]
fn every_click_of_trim_takes_away_what_is_under_it() {
    let cases = click_cases();
    let mut faults = Vec::new();
    for case in cases {
        let mut bench = Bench::new(&format!("ported-trims-click-{}", case.name));
        let sketch = bench.sketch();
        for shape in case.shapes {
            bench.draw(sketch, shape);
        }
        for click in case.at {
            let Some(Near { entity, off: under }) = nearest(&bench.sketch_held(sketch), click) else { break };
            if under > SAME {
                faults.push(format!("{}: setup: nothing under {click:?}, the nearest {under:.4} away", case.name));
                break;
            }
            let outcome = bench.outcome(&trim(sketch, entity, click));
            let left = nearest(&bench.sketch_held(sketch), click).map_or(f64::INFINITY, |near| near.off);
            if !matches!(outcome, OpOutcome::Done { .. }) || left < 1e-3 {
                faults.push(format!(
                    "{}: a click at {click:?} answered {outcome:?} and left a curve {left:.4} from it",
                    case.name
                ));
            }
        }
    }
    assert!(faults.is_empty(), "a click of Trim left what it was on:\n{}", faults.join("\n"));
}

#[test]
fn a_point_placed_at_the_middle_of_a_line_outlives_its_trim() {
    let mut bench = Bench::new("trims-placed-middle");
    let sketch = bench.sketch();
    let run = Leg { from: Point2 { x: -10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } };
    let straight = curves(&bench.draw(sketch, line(run)))[0];
    bench.draw(sketch, line(Leg { from: Point2 { x: 5.0, y: -5.0 }, to: Point2 { x: 5.0, y: 5.0 } }));
    let point = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 0.0, y: 3.0 }))))[0];
    let of = match bench.sketch_held(sketch).entities.get(straight).map(|e| e.kind.clone()) {
        Some(EntityKind::Line(of)) => of,
        other => panic!("a line: {other:?}"),
    };
    bench.run(&constrain(sketch, ConstraintKind::Midpoint { point, of }, HeldTie::Refused));
    let was = at(&bench, sketch, point);
    bench.run(&trim(sketch, straight, Point2 { x: 8.0, y: 0.0 }));
    let stands = bench.sketch_held(sketch).point_at(point);
    assert!(
        stands.is_some_and(|now| now.distance(was) < SAME),
        "the point placed at the middle stood at {was:?} and stands at {stands:?} after the trim"
    );
}

/// THE POINT A DIMENSION STOOD ON BY ITSELF GOES WITH IT: the middle of a line, made for its distance to the line's end,
/// is no debris once a trim takes that end and the dimension with it.
#[test]
fn a_point_made_for_a_dimension_goes_with_it_when_a_trim_takes_it() {
    let mut bench = Bench::new("trims-anchor");
    let sketch = bench.sketch();
    let run = Leg { from: Point2 { x: -10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } };
    let straight = curves(&bench.draw(sketch, line(run)))[0];
    bench.draw(sketch, line(Leg { from: Point2 { x: 5.0, y: -5.0 }, to: Point2 { x: 5.0, y: 5.0 } }));
    let middle = ReferencePoint { sketch, at: Reference::Middle(straight), made: PointMade::ForDimension };
    let anchor = points(&bench.run(&OpRequest::Sketch(SketchOp::ReferencePoint(middle))))[0];
    let second = ends(&bench.sketch_held(sketch), straight).end;
    let half = ConstraintKind::Distance { first: anchor, second, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, half, 10.0, HeldSize::Refused));
    bench.run(&trim(sketch, straight, Point2 { x: 8.0, y: 0.0 }));
    let held = bench.sketch_held(sketch);
    let dimensions = held.constraints.iter().filter(|c| c.dimension.is_some()).count();
    assert_eq!(dimensions, 0, "GUARD: the dimension to the end trimmed away stands");
    assert_eq!(held.point_at(anchor), None, "the point made for the dimension stands without it");
}

/// What of the spline is trimmed away beside its measured end.
#[derive(Clone, Copy, Debug)]
enum Cut {
    /// The measured end itself.
    End,
    /// The middle, so the measured end is left to the second piece.
    Middle,
}

/// A REFERENCE DIMENSION HOLDS NOTHING, so a trim that changes what it measures leaves it: a point beside the end of a
/// spline, its distance to the spline laid twice - the second a reference. The end trimmed away, the driving one,
/// untrue of what is left, goes and the reference stays; the middle trimmed away, both go to the piece they are true
/// of.
#[test]
fn a_reference_dimension_to_a_curve_outlives_the_trim_that_changes_its_measure() {
    let mut faults = Vec::new();
    for cut in [Cut::End, Cut::Middle] {
        let mut bench = Bench::new(&format!("trims-reference-{cut:?}"));
        let sketch = bench.sketch();
        let nodes = [
            Point2 { x: 0.0, y: 0.0 },
            Point2 { x: 10.0, y: 6.0 },
            Point2 { x: 20.0, y: 0.0 },
            Point2 { x: 30.0, y: 6.0 },
        ];
        let by = SplineBy { nodes: nodes.map(Spot::At).to_vec(), ends: SplineEnds::Open };
        let spline = curves(&bench.draw(sketch, Shape::Spline(by)))[0];
        let uprights: &[f64] = match cut {
            Cut::End => &[25.0],
            Cut::Middle => &[12.0, 18.0],
        };
        for x in uprights.iter().copied() {
            bench.draw(sketch, line(Leg { from: Point2 { x, y: -10.0 }, to: Point2 { x, y: 20.0 } }));
        }
        let point = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 32.0, y: 12.0 }))))[0];
        let to = CurveRef::Spline { curve: spline };
        let apart = ConstraintKind::CurveDistance { from: CurveRef::Point { point }, to };
        let driving = constraint_made(&bench.run(&dimension(sketch, apart.clone(), 6.0, HeldSize::Refused)));
        let reference = constraint_made(&bench.run(&dimension(sketch, apart, 6.0, HeldSize::Reference)));
        let held = bench.sketch_held(sketch);
        let curve = held.entities.get(spline).and_then(|e| held.curve(e)).expect("the spline");
        let near = match cut {
            Cut::End => curve.ends().expect("an open spline").end,
            Cut::Middle => curve.nearest(Point2 { x: 15.0, y: 3.0 }).point,
        };
        bench.run(&trim(sketch, spline, near));
        let held = bench.sketch_held(sketch);
        let on = |tie| {
            let kind = held.constraints.get(tie).map(|c| c.kind.clone());
            let Some(ConstraintKind::CurveDistance { to: CurveRef::Spline { curve }, .. }) = kind else { return None };
            Some(curve == spline)
        };
        let wanted = match cut {
            Cut::End => [None, Some(true)],
            Cut::Middle => [Some(false), Some(false)],
        };
        let found = [on(driving), on(reference)];
        if found != wanted {
            faults.push(format!(
                "{cut:?}: whether the driving one and the reference stand on the first piece: {found:?}, not {wanted:?}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
