//! The identity of the curves and contours of a sketch does not change from ordinary work: a point moved, a constraint
//! added, a solve again, a neighbour added and taken away, a radius changed, a corner rounded.
//!
//! The released identity held the source curves of every contour edge; here it is the ids of the curves and of the
//! contours the sketch holds.

use qymcad_doc::{ConstraintKind, ContourRec, EntityKind, EntityRec, Id, RoundSize, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, CircleBy, CornerSet, CornerTool, DeleteItems, DragPoints, HeldSize, HeldTie, OpRequest, RectBy,
    Shape, SketchItems, SketchOp, Spot,
};

use crate::bench::{Bench, curves};
use crate::kit::{Leg, corner_cut, lines};
use crate::ties::dimension;

/// What a sketch is known by: the ids of its curves and of its contours, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    curves: Vec<Id<EntityRec>>,
    contours: Vec<Id<ContourRec>>,
}

fn identity(sketch: &SketchRec) -> Identity {
    Identity { curves: sketch.entities.ids().collect(), contours: sketch.contours.ids().collect() }
}

/// A bench and the sketch it drew.
struct Drawn {
    bench: Bench,
    sketch: Id<SketchRec>,
}

/// A rectangle 20 x 10 at the origin and a circle of 3 about (40, 5).
fn rect_and_circle(name: &str) -> Drawn {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 20.0, y: 10.0 },
        }),
    );
    bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 40.0, y: 5.0 }),
            rim: Point2 { x: 43.0, y: 5.0 },
        }),
    );
    Drawn { bench, sketch }
}

/// An ordinary step of work on the sketch.
#[derive(Clone, Copy, Debug)]
enum Step {
    MoveAPoint,
    AddAConstraint,
    SolveAgain,
    AddAndRemoveANeighbour,
    ChangeARadius,
}

#[test]
fn every_curve_and_contour_keeps_its_id_through_ordinary_work() {
    let mut faults = Vec::new();
    let steps =
        [Step::MoveAPoint, Step::AddAConstraint, Step::SolveAgain, Step::AddAndRemoveANeighbour, Step::ChangeARadius];
    for step in steps {
        let Drawn { mut bench, sketch } = rect_and_circle(&format!("ported-ids-{step:?}"));
        let before = identity(&bench.sketch_held(sketch));
        let s = bench.sketch_held(sketch);
        let corner = s.entities.iter().find_map(|e| match e.kind {
            EntityKind::Line(l) => Some(l.start),
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                None
            }
        });
        let centre = s.entities.iter().find_map(|e| match e.kind {
            EntityKind::Circle { centre, .. } => Some(centre),
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
        });
        match step {
            Step::MoveAPoint => {
                let point = corner.expect("a corner");
                let from = s.point_at(point).expect("the corner");
                bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
                    sketch,
                    grip: vec![point],
                    to: Point2 { x: from.x + 3.0, y: from.y - 1.5 },
                })));
            }
            Step::AddAConstraint => {
                bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
                    sketch,
                    kind: ConstraintKind::Fixed { point: centre.expect("the centre") },
                    if_held: HeldTie::Refused,
                })));
            }
            Step::SolveAgain => {
                for _ in 0..3 {
                    bench.settle();
                }
            }
            Step::AddAndRemoveANeighbour => {
                let extra = lines(
                    &mut bench,
                    sketch,
                    &[Leg { from: Point2 { x: -10.0, y: -10.0 }, to: Point2 { x: -5.0, y: -8.0 } }],
                );
                let with = identity(&bench.sketch_held(sketch));
                if !with.curves.starts_with(&before.curves) {
                    faults.push(format!("{step:?}: a neighbour added reshuffled the curves: {with:?}"));
                }
                let items = SketchItems { entities: extra, ..SketchItems::default() };
                bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems { sketch, items })));
            }
            Step::ChangeARadius => {
                let kind = ConstraintKind::Diameter { centre: centre.expect("the centre"), size: RoundSize::Radius };
                bench.run(&dimension(sketch, kind, 5.0, HeldSize::Refused));
                let held = bench.sketch_held(sketch);
                let radius = held
                    .entities
                    .iter()
                    .find(|e| matches!(e.kind, EntityKind::Circle { .. }))
                    .and_then(|e| held.radius_of(e))
                    .map(|r| r.mm);
                if !radius.is_some_and(|r| (r - 5.0).abs() < 1e-6) {
                    faults.push(format!("{step:?}: the radius laid stands at {radius:?}, not 5"));
                }
            }
        }
        let after = identity(&bench.sketch_held(sketch));
        if after != before {
            faults.push(format!("{step:?}: {before:?} -> {after:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_corner_rounded_keeps_every_curve_it_had() {
    let Drawn { mut bench, sketch } = rect_and_circle("ported-ids-fillet");
    let s = bench.sketch_held(sketch);
    let sides: Vec<Id<EntityRec>> =
        s.entities.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).map(|e| e.id).collect();
    let before: Vec<Id<EntityRec>> = s.entities.ids().collect();
    let near = Point2 { x: 20.0, y: 0.0 };
    let corners = CornerSet::Pair { first: sides[0], second: sides[1], near };
    let made =
        bench.run(&corner_cut(sketch, corners, CornerTool::Fillet { radius: qymcad_doc::ValueInput::Literal(2.0) }));
    assert!(!curves(&made).is_empty(), "the rounding laid no curve");
    let after = bench.sketch_held(sketch);
    let lost: Vec<Id<EntityRec>> = before.into_iter().filter(|id| after.entities.get(*id).is_none()).collect();
    assert!(lost.is_empty(), "the rounding took the ids of curves it had: {lost:?}");
}
