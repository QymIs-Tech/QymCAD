//! WHAT THE SETTLE KEEPS FROM RUN TO RUN ANSWERS AS THE SETTLE FROM NOTHING: one chain of steps a person makes on a
//! sketch of rectangles, lines, circles and arcs - constraints and dimensions laid, a curve moved and one deleted, a
//! point dragged frame by frame - run on a session whose settle keeps the solved parts, the problems and the regions
//! of its sketches, and on one that settles every edit from nothing ([`qymcad_session::Session::settle_from_nothing`]):
//! after every step the sketches of the two documents are alike in every record, every number by its value.

use qymcad_doc::{
    ConstraintKind, DimLabel, DimMode, DistanceAxis, Id, LabelAlong, LabelStand, SketchPointRec, SketchRec, ValueInput,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    AddConstraint, AddDimension, ArcBy, CircleBy, DeleteItems, DragPoints, HeldSize, HeldTie, ItemTransform, LineBy,
    OpRequest, Shape, SketchItems, SketchOp, Spot, TransformItems,
};
use qymcad_session::GestureStep;

use qymcad_math::work::WorkKind;

use crate::bench::{Bench, Rect, work_of};

/// A bench with its sketch of separate shapes.
struct Drawn {
    bench: Bench,
    sketch: Id<SketchRec>,
}

/// The sketch of the chain on a bench of its own: 16 rectangles, 8 lines, 4 circles and 4 arcs.
fn drawn(name: &str) -> Drawn {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    for k in 0..16_u32 {
        let centre = Point2 { x: 30.0 * f64::from(k % 4), y: 30.0 * f64::from(k / 4) };
        bench.rect(sketch, Rect { centre, half: Vec2 { x: 6.0, y: 4.0 } });
    }
    for k in 0..8_u32 {
        let y = -40.0 - 10.0 * f64::from(k);
        let line = LineBy { from: Spot::At(Point2 { x: 0.0, y }), to: Spot::At(Point2 { x: 25.0, y: y + 1.0 }) };
        let _line = bench.draw(sketch, Shape::Line(line));
    }
    for k in 0..4_u32 {
        let centre = Point2 { x: 150.0, y: 30.0 * f64::from(k) };
        let rim = Point2 { x: 155.0, y: 30.0 * f64::from(k) };
        let _circle = bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim }));
        let arc = ArcBy::Centre {
            centre: Spot::At(Point2 { x: 200.0, y: 30.0 * f64::from(k) }),
            start: Spot::At(Point2 { x: 206.0, y: 30.0 * f64::from(k) }),
            end: Point2 { x: 200.0, y: 30.0 * f64::from(k) + 6.0 },
            turning: qymcad_doc::Turning::CounterClockwise,
        };
        let _arc = bench.draw(sketch, Shape::Arc(arc));
    }
    bench.settle();
    Drawn { bench, sketch }
}

/// The two benches of the chain: the settle that keeps and the settle from nothing.
#[derive(Clone, Copy)]
struct Twins<'d> {
    kept: &'d Drawn,
    afresh: &'d Drawn,
}

/// What differs between the sketches of the two benches after `step`.
fn differs(twins: Twins<'_>, step: &str) -> Option<String> {
    let Twins { kept, afresh } = twins;
    let one = kept.bench.sketch_held(kept.sketch);
    let other = afresh.bench.sketch_held(afresh.sketch);
    (one != other).then(|| format!("{step}: the sketch kept differs from the sketch settled from nothing"))
}

/// The points of the sketch that stand on its curves, in their order.
fn own_points(drawn: &Drawn) -> Vec<Id<SketchPointRec>> {
    let held = drawn.bench.sketch_held(drawn.sketch);
    held.points.ids().filter(|p| !held.frame.holds(*p)).collect()
}

/// A step of the chain, by its name.
struct Step {
    name: &'static str,
    request: OpRequest,
}

/// The steps of the chain, laid from the points and curves of `drawn`.
fn steps(drawn: &Drawn) -> Vec<Step> {
    let sketch = drawn.sketch;
    let points = own_points(drawn);
    let held = drawn.bench.sketch_held(sketch);
    let curves: Vec<_> = held.entities.ids().collect();
    let tie = |first: usize, second: usize| ConstraintKind::Vertical { first: points[first], second: points[second] };
    let dimension = AddDimension {
        sketch,
        kind: ConstraintKind::Distance { first: points[4], second: points[9], axis: DistanceAxis::Aligned },
        value: ValueInput::Literal(40.0),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Refused,
    };
    vec![
        Step {
            name: "a tie",
            request: OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
                sketch,
                kind: tie(0, 20),
                if_held: HeldTie::Refused,
            })),
        },
        Step { name: "a dimension", request: OpRequest::Sketch(SketchOp::Dimension(dimension)) },
        Step {
            name: "a curve moved",
            request: OpRequest::Sketch(SketchOp::Transform(TransformItems {
                sketch,
                entities: vec![curves[70]],
                texts: Vec::new(),
                points: Vec::new(),
                how: ItemTransform::Move { by: Vec2 { x: 0.0, y: 2.0 } },
            })),
        },
        Step {
            name: "a curve deleted",
            request: OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
                sketch,
                items: SketchItems { entities: vec![curves[66]], ..SketchItems::default() },
            })),
        },
        Step {
            name: "another tie",
            request: OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
                sketch,
                kind: tie(2, 45),
                if_held: HeldTie::Refused,
            })),
        },
    ]
}

/// The frames of a drag of `point` 1, 2 and 3 mm up and right, and its release.
fn dragged(drawn: &mut Drawn, point: Id<SketchPointRec>) {
    let sketch = drawn.sketch;
    let from = drawn.bench.sketch_held(sketch).point_at(point).expect("the point dragged");
    let drag = |to: Point2| OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![point], to }));
    let _began = drawn.bench.session.gesture(GestureStep::Begin(drag(from + Vec2 { x: 0.5, y: 0.5 })));
    for k in 1..=3_u32 {
        let by = Vec2 { x: 1.0, y: 1.0 } * f64::from(k);
        let _frame = drawn.bench.session.gesture(GestureStep::Update(drag(from + by)));
    }
    let _done = drawn.bench.session.gesture(GestureStep::Finish);
    drawn.bench.settle();
}

/// A count of work of the steps through each settle.
#[derive(Default)]
struct Walked {
    kept: u64,
    afresh: u64,
}

/// The start point of the first arc of the sketch.
fn start_of_an_arc(drawn: &Drawn) -> Id<SketchPointRec> {
    let held = drawn.bench.sketch_held(drawn.sketch);
    let start = held.entities.iter().find_map(|e| match &e.kind {
        qymcad_doc::EntityKind::Arc(arc) => Some(arc.start),
        qymcad_doc::EntityKind::Line(_)
        | qymcad_doc::EntityKind::Circle { .. }
        | qymcad_doc::EntityKind::Ellipse { .. }
        | qymcad_doc::EntityKind::Spline { .. } => None,
    });
    start.expect("an arc")
}

#[test]
fn what_the_settle_keeps_answers_as_the_settle_from_nothing() {
    let mut kept = drawn("remembered-kept");
    let mut afresh = drawn("remembered-afresh");
    afresh.bench.session.settle_from_nothing();
    let mut wrong: Vec<String> =
        differs(Twins { kept: &kept, afresh: &afresh }, "the sketch drawn").into_iter().collect();
    let mut walked = Walked::default();
    let mut posed = Walked::default();
    for Step { name, request } in steps(&kept) {
        let mut made = Vec::new();
        let done = work_of(|| made = kept.bench.run(&request));
        walked.kept += done.of(WorkKind::RecordWalked);
        posed.kept += done.of(WorkKind::PointPosed);
        let mut again = Vec::new();
        let done = work_of(|| again = afresh.bench.run(&request));
        walked.afresh += done.of(WorkKind::RecordWalked);
        posed.afresh += done.of(WorkKind::PointPosed);
        if made != again {
            wrong.push(format!("{name}: made {made:?} kept, {again:?} from nothing"));
        }
        wrong.extend(differs(Twins { kept: &kept, afresh: &afresh }, name));
    }
    let first = own_points(&kept)[0];
    dragged(&mut kept, first);
    dragged(&mut afresh, first);
    wrong.extend(differs(Twins { kept: &kept, afresh: &afresh }, "a point dragged"));
    let arc_start = start_of_an_arc(&kept);
    dragged(&mut kept, arc_start);
    dragged(&mut afresh, arc_start);
    wrong.extend(differs(Twins { kept: &kept, afresh: &afresh }, "the start of an arc dragged"));
    // the problems patched walk the records the steps wrote, the problems built whole walk the sketch
    if walked.kept >= walked.afresh {
        wrong.push(format!(
            "the kept settle walked {} records, as many as from nothing ({})",
            walked.kept, walked.afresh
        ));
    }
    // the parts a step touches are posed to the solver, not the sketch
    if posed.kept >= posed.afresh {
        wrong.push(format!("the kept settle posed {} points, as many as from nothing ({})", posed.kept, posed.afresh));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
