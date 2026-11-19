//! The reference points made on demand, and a step of a batch laid on what an earlier step made.

use qymcad_doc::{
    ConstraintKind, DimLabel, DimMode, DistanceAxis, LabelAlong, LabelStand, SketchRec, Turning, ValueInput,
};
use qymcad_math::{Point2, Vec2, tol};
use qymcad_ops::{
    AddDimension, ArcBy, Batch, BatchStep, CircleBy, HeldSize, LineBy, MadeIndex, MadePoint, MadeRecord, MadeTie,
    OnMade, OpRequest, QuadrantSide, Reference, ReferencePoint, Shape, SketchOp, Spot, StepDoes, StepIndex, TiePlace,
    reference_point,
};

use crate::bench::{Bench, at, curves, points};

/// The place a reference names, or none where the curve has no such place.
struct Row {
    reference: Reference,
    place: Option<Point2>,
}

#[test]
fn every_reference_place_makes_one_held_point_there_and_a_place_a_curve_lacks_is_refused() {
    let mut bench = Bench::new("reference-points");
    let sketch = bench.sketch();
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 20.0, y: 0.0 }) }),
    ))[0];
    let circle = curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 50.0, y: 0.0 }),
            rim: Point2 { x: 60.0, y: 0.0 },
        }),
    ))[0];
    let arc = curves(&bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: 0.0, y: 50.0 }),
            start: Spot::At(Point2 { x: 10.0, y: 50.0 }),
            end: Point2 { x: 0.0, y: 60.0 },
            turning: Turning::CounterClockwise,
        }),
    ))[0];
    let quadrant = |curve, side| Reference::Quadrant { curve, side };
    let rows = [
        Row { reference: Reference::Middle(line), place: Some(Point2 { x: 10.0, y: 0.0 }) },
        Row { reference: Reference::Middle(arc), place: Some(Point2 { x: 50f64.sqrt(), y: 50.0 + 50f64.sqrt() }) },
        Row { reference: Reference::Middle(circle), place: None },
        Row { reference: quadrant(circle, QuadrantSide::Right), place: Some(Point2 { x: 60.0, y: 0.0 }) },
        Row { reference: quadrant(circle, QuadrantSide::Top), place: Some(Point2 { x: 50.0, y: 10.0 }) },
        Row { reference: quadrant(circle, QuadrantSide::Left), place: Some(Point2 { x: 40.0, y: 0.0 }) },
        Row { reference: quadrant(circle, QuadrantSide::Bottom), place: Some(Point2 { x: 50.0, y: -10.0 }) },
        Row { reference: quadrant(arc, QuadrantSide::Top), place: Some(Point2 { x: 0.0, y: 60.0 }) },
        Row { reference: quadrant(arc, QuadrantSide::Left), place: None },
        Row { reference: quadrant(line, QuadrantSide::Right), place: None },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let request = OpRequest::Sketch(SketchOp::ReferencePoint(ReferencePoint {
            sketch,
            at: row.reference,
            made: qymcad_doc::PointMade::Drawn,
        }));
        match row.place {
            None => {
                let _refused = bench.refused(&request);
            }
            Some(place) => {
                let made = points(&bench.run(&request));
                let held = bench.doc(|doc| doc.sketch(sketch).and_then(|s| reference_point(s, row.reference)));
                if made.len() != 1 || held != made.first().copied() {
                    faults.push(format!("{:?}: made {made:?}, held {held:?}", row.reference));
                    continue;
                }
                let stands = at(&bench, sketch, made[0]);
                if stands.distance(place) > tol::SAME_POINT.mm {
                    faults.push(format!("{:?}: stands at {stands:?}, not {place:?}", row.reference));
                }
                // the place holds a point now: a second one is refused
                let _again = bench.refused(&request);
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The dimension the batch laid between a made point and `to`, read off the sketch.
fn distance_from_made(bench: &Bench, sketch: qymcad_doc::Id<SketchRec>) -> Vec<ConstraintKind> {
    bench.doc(|doc| {
        doc.sketch(sketch)
            .map(|s| {
                s.constraints
                    .iter()
                    .filter(|c| matches!(c.kind, ConstraintKind::Distance { .. }))
                    .map(|c| c.kind.clone())
                    .collect()
            })
            .unwrap_or_default()
    })
}

#[test]
fn a_dimension_on_a_reference_point_made_in_the_same_step_stands_on_that_point_in_one_undo() {
    let mut bench = Bench::new("on-made");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 20.0, y: 0.0 }) }),
    );
    let line = curves(&made)[0];
    let end = points(&made)[1];
    let origin = bench.doc(|doc| doc.sketch(sketch).map(|s| s.frame.origin).expect("the sketch"));
    let dimension = AddDimension {
        sketch,
        // the first point is a stand-in: the step puts the point the first step made in its place
        kind: ConstraintKind::Distance { first: origin, second: end, axis: DistanceAxis::Aligned },
        value: ValueInput::Literal(10.0),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Reference,
    };
    let made_point = MadePoint {
        place: TiePlace { index: 0 },
        made: MadeRecord { step: StepIndex { index: 0 }, among: MadeIndex::FIRST },
    };
    let batch = |points: Vec<MadePoint>| {
        OpRequest::Batch(Batch {
            steps: vec![
                BatchStep {
                    at: None,
                    does: StepDoes::Request(OpRequest::Sketch(SketchOp::ReferencePoint(ReferencePoint {
                        sketch,
                        at: Reference::Middle(line),
                        made: qymcad_doc::PointMade::Drawn,
                    }))),
                },
                BatchStep {
                    at: None,
                    does: StepDoes::OnMade(OnMade {
                        tie: MadeTie::Dimension(dimension.clone()),
                        points,
                        curves: Vec::new(),
                    }),
                },
            ],
        })
    };
    // a place past the points the dimension ties is refused, and nothing is written
    let wrong = MadePoint { place: TiePlace { index: 5 }, ..made_point };
    let _refused = bench.refused(&batch(vec![wrong]));
    let made = bench.run(&batch(vec![made_point]));
    let middle = points(&made)[0];
    assert_eq!(
        distance_from_made(&bench, sketch),
        vec![ConstraintKind::Distance { first: middle, second: end, axis: DistanceAxis::Aligned }]
    );
    assert!(at(&bench, sketch, middle).distance(Point2 { x: 10.0, y: 0.0 }) <= tol::SAME_POINT.mm);
    let _undone = bench.session.undo();
    assert!(distance_from_made(&bench, sketch).is_empty(), "one undo takes the point and the dimension back");
    assert!(bench.doc(|doc| doc.sketch(sketch).is_some_and(|s| !s.points.contains(middle))));
}

/// A shape of the table: the shape whose first place (a corner, a centre, an end) is `first`, its other places
/// counted from `base`.
struct OnOrigin {
    name: &'static str,
    shape: fn(Spot, Point2) -> Shape,
}

/// A SHAPE DRAWN ON THE ORIGIN GETS A POINT OF ITS OWN THERE, held coincident with it, as the released program laid it
/// (`detach_geometry_from_origin`): the frame of the sheet is nobody's geometry. Every shape whose first place is a
/// spot - a point, a corner, a centre, an end - drawn on the origin lays as many points of its own as the same shape drawn apart
/// from everything, the origin is none of them, and one of them is held coincident with it.
#[test]
fn every_shape_drawn_on_the_origin_has_a_point_of_its_own_held_coincident_with_it() {
    let rows = [
        OnOrigin { name: "point", shape: |at, _| Shape::Point(at) },
        OnOrigin {
            name: "rectangle by corners",
            shape: |first, base| {
                Shape::Rect(qymcad_ops::RectBy::Corners { first, opposite: base + Vec2 { x: 40.0, y: 30.0 } })
            },
        },
        OnOrigin {
            name: "rectangle from the centre",
            shape: |centre, base| {
                Shape::Rect(qymcad_ops::RectBy::Centre { centre, corner: base + Vec2 { x: 20.0, y: 15.0 } })
            },
        },
        OnOrigin {
            name: "line",
            shape: |from, base| Shape::Line(LineBy { from, to: Spot::At(base + Vec2 { x: 30.0, y: 10.0 }) }),
        },
        OnOrigin {
            name: "circle about its centre",
            shape: |centre, base| Shape::Circle(CircleBy::Centre { centre, rim: base + Vec2 { x: 10.0, y: 0.0 } }),
        },
        OnOrigin {
            name: "arc about its centre",
            shape: |centre, base| {
                Shape::Arc(ArcBy::Centre {
                    centre,
                    start: Spot::At(base + Vec2 { x: 10.0, y: 0.0 }),
                    end: base + Vec2 { x: 0.0, y: 10.0 },
                    turning: Turning::CounterClockwise,
                })
            },
        },
        OnOrigin {
            name: "polygon about its centre",
            shape: |first, base| {
                Shape::Polygon(qymcad_ops::PolygonBy {
                    first,
                    second: base + Vec2 { x: 10.0, y: 0.0 },
                    sides: ValueInput::Literal(6.0),
                    fit: qymcad_ops::PolygonFit::Inscribed,
                })
            },
        },
        OnOrigin {
            name: "slot",
            shape: |first, base| {
                Shape::Slot(qymcad_ops::SlotBy {
                    first,
                    second: base + Vec2 { x: 30.0, y: 0.0 },
                    width: ValueInput::Literal(8.0),
                })
            },
        },
        OnOrigin {
            name: "ellipse about its centre",
            shape: |centre, base| {
                Shape::Ellipse(qymcad_ops::EllipseBy {
                    centre,
                    major: base + Vec2 { x: 20.0, y: 0.0 },
                    through: base + Vec2 { x: 0.0, y: 8.0 },
                })
            },
        },
    ];
    let mut faults = Vec::new();
    for (k, row) in rows.iter().enumerate() {
        let mut bench = Bench::new("shape-on-the-origin");
        let sketch = bench.sketch();
        let origin = bench.doc(|doc| doc.sketch(sketch).map(|s| s.frame.origin)).expect("the sketch has a frame");
        let laid = points(&bench.draw(sketch, (row.shape)(Spot::On(origin), Point2::ORIGIN)));
        let base = Point2 { x: 300.0, y: 100.0 * f64::from(u32::try_from(k).unwrap_or(0)) - 400.0 };
        let apart = points(&bench.draw(sketch, (row.shape)(Spot::At(base), base)));
        if laid.len() != apart.len() {
            faults.push(format!("{}: {} points of its own on the origin, {} apart", row.name, laid.len(), apart.len()));
        }
        if laid.contains(&origin) {
            faults.push(format!("{}: the origin was made a point of the shape", row.name));
        }
        let tied = bench.doc(|doc| {
            doc.sketch(sketch).is_some_and(|s| {
                s.constraints.iter().any(|c| {
                    matches!(c.kind, ConstraintKind::Coincident { first, second }
                    if (first == origin && laid.contains(&second)) || (second == origin && laid.contains(&first)))
                })
            })
        });
        if !tied {
            faults.push(format!("{}: no point of the shape is held coincident with the origin", row.name));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A line drawn with ties into `sketch`; answers what it made.
fn tied_line(bench: &mut Bench, sketch: qymcad_doc::Id<SketchRec>, line: LineBy) -> Vec<qymcad_doc::AnyId> {
    bench.run(&OpRequest::Sketch(SketchOp::Draw(qymcad_ops::DrawShape {
        sketch,
        shape: Shape::Line(line),
        usage: qymcad_doc::EntityUse::Geometry,
        ties: qymcad_ops::Ties::Auto,
        under: Vec::new(),
    })))
}

/// A SEGMENT DRAWN NEARLY LEVEL, UPRIGHT OR SQUARE TO THE ONE BEFORE IS TIED SO, as the released line tool tied it
/// (`infer_on_segment`: a rise within 0.06 of the run, a cosine within 0.06 of square): a segment 3.3 deg off level
/// holds a level tie, one 3.1 deg off upright an upright one, and the second of a chain 2 deg off square to the first
/// a square one; the solve then sets each so.
#[test]
fn a_segment_drawn_nearly_level_upright_or_square_is_tied_so() {
    let mut faults = Vec::new();
    let mut bench = Bench::new("lined-up");
    let sketch = bench.sketch();
    let at = |x, y| Spot::At(Point2 { x, y });
    let level = tied_line(&mut bench, sketch, LineBy { from: at(62.5, 22.5), to: at(102.5, 24.8) });
    let upright = tied_line(&mut bench, sketch, LineBy { from: at(-62.5, 22.5), to: at(-60.6, 57.5) });
    let first = tied_line(&mut bench, sketch, LineBy { from: at(63.5, -23.2), to: at(93.5, -43.2) });
    let corner = points(&first).last().copied().expect("the end of the first");
    let second = tied_line(&mut bench, sketch, LineBy { from: Spot::On(corner), to: at(72.465, -72.484) });
    let held: Vec<ConstraintKind> = bench
        .doc(|doc| doc.sketch(sketch).map(|s| s.constraints.iter().map(|c| c.kind.clone()).collect()))
        .unwrap_or_default();
    let has = |want: &dyn Fn(&ConstraintKind) -> bool| held.iter().any(want);
    let made_points = |made: &[qymcad_doc::AnyId]| points(made);
    let pair = |made: &[qymcad_doc::AnyId]| {
        let p = made_points(made);
        (p.first().copied(), p.last().copied())
    };
    let (a, b) = pair(&level);
    if !has(&|k| matches!(k, ConstraintKind::Horizontal { first, second } if Some(*first) == a && Some(*second) == b)) {
        faults.push("the line 3.3 deg off level holds no level tie".to_owned());
    }
    let (a, b) = pair(&upright);
    if !has(&|k| matches!(k, ConstraintKind::Vertical { first, second } if Some(*first) == a && Some(*second) == b)) {
        faults.push("the line 3.1 deg off upright holds no upright tie".to_owned());
    }
    let second_end = points(&second).last().copied();
    if !has(
        &|k| matches!(k, ConstraintKind::Perpendicular { second, .. } if second.start == corner && Some(second.end) == second_end),
    ) {
        faults.push(format!("the second of the chain, 2 deg off square, holds no square tie: {held:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// TWO SHAPES DRAWN ON THE ORIGIN SHARE THE CORNER THERE: the first takes a point of its own held coincident with the
/// origin, the second joins that point, as the released drawing welded the points that met there into one
/// (`merge_close_points`). Two lines from the origin laid four points, so an angle between them measured two
/// corners, and the released acceptance counted three.
#[test]
fn two_lines_drawn_from_the_origin_share_their_corner() {
    let mut bench = Bench::new("corner-on-the-origin");
    let sketch = bench.sketch();
    let origin = bench.doc(|doc| doc.sketch(sketch).map(|s| s.frame.origin)).expect("the sketch has a frame");
    let first =
        bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(origin), to: Spot::At(Point2 { x: 30.0, y: 0.0 }) }));
    let second =
        bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(origin), to: Spot::At(Point2 { x: 21.0, y: 21.0 }) }));
    let corner = points(&first).first().copied();
    let made = points(&second);
    assert!(
        made.len() == 1 && corner.is_some() && !made.contains(&corner.unwrap_or(origin)),
        "the second line from the origin made the points {made:?}; the first one's corner is {corner:?}"
    );
}
