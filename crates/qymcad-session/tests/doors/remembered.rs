//! WHAT THE SETTLE KEEPS FROM RUN TO RUN ANSWERS AS THE SETTLE FROM NOTHING: one chain of steps a person makes on a
//! sketch of rectangles, lines, circles and arcs - constraints and dimensions laid, a curve moved and one deleted, a
//! circle resized about its centre, a rectangle, a circle and an arc drawn, a rectangle, circles and an arc deleted, a
//! point dragged frame by frame, every step undone and done again - run on a session whose settle keeps the solved
//! parts, the problems and the regions of its sketches, and on one that settles every edit from nothing
//! ([`qymcad_session::Session::settle_from_nothing`]): after every step the sketches of the two documents are alike in
//! every record, every number by its value.

use qymcad_doc::{
    ConstraintKind, DimLabel, DimMode, DistanceAxis, EntityRec, EntityUse, Id, LabelAlong, LabelStand, SketchPointRec,
    SketchRec, ValueInput,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    AddConstraint, AddDimension, ArcBy, CircleBy, DeleteItems, DragPoints, DrawShape, HeldSize, HeldTie, ItemTransform,
    LineBy, OpRequest, RectBy, Shape, SketchItems, SketchOp, Spot, Ties, TransformItems,
};
use qymcad_session::GestureStep;

use qymcad_math::work::WorkKind;

use crate::bench::{Bench, Rect, work_of};

/// A bench with its sketch of separate shapes.
pub(crate) struct Drawn {
    pub(crate) bench: Bench,
    pub(crate) sketch: Id<SketchRec>,
}

/// The sketch of the chain on a bench of its own: 16 rectangles, 8 lines, 4 circles and 4 arcs.
pub(crate) fn drawn(name: &str) -> Drawn {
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
pub(crate) fn own_points(drawn: &Drawn) -> Vec<Id<SketchPointRec>> {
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
    let rectangle = Shape::Rect(RectBy::Corners {
        first: Spot::At(Point2 { x: 11.0, y: 12.0 }),
        opposite: Point2 { x: 19.0, y: 18.0 },
    });
    let circle = Shape::Circle(CircleBy::Centre {
        centre: Spot::At(Point2 { x: 15.0, y: 45.0 }),
        rim: Point2 { x: 18.0, y: 45.0 },
    });
    let arc = Shape::Arc(ArcBy::Centre {
        centre: Spot::At(Point2 { x: 45.0, y: 15.0 }),
        start: Spot::At(Point2 { x: 49.0, y: 15.0 }),
        end: Point2 { x: 45.0, y: 19.0 },
        turning: qymcad_doc::Turning::CounterClockwise,
    });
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
        Step {
            name: CIRCLE_RESIZED,
            request: OpRequest::Sketch(SketchOp::Transform(TransformItems {
                sketch,
                entities: vec![curves[72]],
                texts: Vec::new(),
                points: Vec::new(),
                how: ItemTransform::Scale { about: Point2 { x: 150.0, y: 0.0 }, factor: ValueInput::Literal(1.5) },
            })),
        },
        Step { name: RECTANGLE_DRAWN, request: drawing(sketch, rectangle) },
        Step { name: CIRCLE_DRAWN, request: drawing(sketch, circle) },
        Step { name: ARC_DRAWN, request: drawing(sketch, arc) },
        Step {
            name: RECTANGLE_DELETED,
            request: OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
                sketch,
                items: SketchItems { entities: curves[28..32].to_vec(), ..SketchItems::default() },
            })),
        },
    ]
}

/// The steps after them, of the rounds deleted: circles and arcs of `drawn` taken out between others.
fn rounds_deleted(drawn: &Drawn) -> Vec<Step> {
    let sketch = drawn.sketch;
    let points = own_points(drawn);
    let held = drawn.bench.sketch_held(sketch);
    let curves: Vec<_> = held.entities.ids().collect();
    vec![
        // of two circles about one centre the first goes, then one between others, then an arc between others: every
        // radius after each stands a place nearer the start
        Step {
            name: "a circle drawn about the centre of another",
            request: drawing(
                sketch,
                Shape::Circle(CircleBy::Centre {
                    centre: Spot::On(centre_of(&held, curves[72])),
                    rim: Point2 { x: 162.0, y: 0.0 },
                }),
            ),
        },
        Step { name: CONCENTRIC_DELETED, request: deleted(sketch, curves[72]) },
        Step { name: CIRCLE_DELETED, request: deleted(sketch, curves[76]) },
        Step { name: ARC_DELETED, request: deleted(sketch, curves[75]) },
        // a line drawn from the start of an arc stays when the arc goes: its point stays with it
        Step {
            name: "a line drawn from the start of an arc",
            request: drawing(
                sketch,
                Shape::Line(LineBy {
                    from: Spot::On(start_of(&held, curves[77])),
                    to: Spot::At(Point2 { x: 220.0, y: 70.0 }),
                }),
            ),
        },
        Step { name: ARC_OFF_A_LINE_DELETED, request: deleted(sketch, curves[77]) },
        Step {
            name: "a tie after the rounds deleted",
            request: OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
                sketch,
                kind: ConstraintKind::Vertical { first: points[7], second: points[50] },
                if_held: HeldTie::Refused,
            })),
        },
    ]
}

/// The step that scales the first circle about its centre: its record written, its centre where it stood.
const CIRCLE_RESIZED: &str = "a circle resized about its centre";

/// The step that draws a rectangle among the others.
const RECTANGLE_DRAWN: &str = "a rectangle drawn";

/// The step that draws a circle among the others.
const CIRCLE_DRAWN: &str = "a circle drawn";

/// The step that draws an arc among the others.
const ARC_DRAWN: &str = "an arc drawn";

/// The step that deletes a rectangle none of the ties names.
const RECTANGLE_DELETED: &str = "a rectangle deleted";

/// The step that deletes one of two circles about one centre.
const CONCENTRIC_DELETED: &str = "a circle deleted, another about its centre";

/// The step that deletes a circle drawn between others.
const CIRCLE_DELETED: &str = "a circle deleted";

/// The step that deletes an arc drawn between others.
const ARC_DELETED: &str = "an arc deleted";

/// The step that deletes an arc whose start a line stands on.
const ARC_OFF_A_LINE_DELETED: &str = "an arc deleted, a line standing on its start";

/// The request that deletes `curve` of `sketch`.
fn deleted(sketch: Id<SketchRec>, curve: Id<EntityRec>) -> OpRequest {
    OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
        sketch,
        items: SketchItems { entities: vec![curve], ..SketchItems::default() },
    }))
}

/// The centre of the round `curve` of `held`.
fn centre_of(held: &SketchRec, curve: Id<EntityRec>) -> Id<SketchPointRec> {
    held.entities.get(curve).and_then(|e| e.kind.round_centre()).expect("a circle or an arc")
}

/// The steps whose problem the kept settle patches rather than builds whole: each walks a share of the records the
/// settle from nothing walks ([`PATCHED_SHARE`]).
const PATCHED: [&str; 9] = [
    CIRCLE_RESIZED,
    RECTANGLE_DRAWN,
    CIRCLE_DRAWN,
    ARC_DRAWN,
    RECTANGLE_DELETED,
    CONCENTRIC_DELETED,
    CIRCLE_DELETED,
    ARC_DELETED,
    ARC_OFF_A_LINE_DELETED,
];

/// The share of the records the settle from nothing walks that a patched step walks at most, as its inverse. Measured
/// on this chain: patched, a circle drawn walked 152 records and a rectangle deleted 165, against 1 000 and 961 from
/// nothing; built whole, 443 and 434.
const PATCHED_SHARE: u64 = 4;

/// The request that draws `shape` into `sketch` with nothing tied.
fn drawing(sketch: Id<SketchRec>, shape: Shape) -> OpRequest {
    OpRequest::Sketch(SketchOp::Draw(DrawShape { sketch, shape, usage: EntityUse::Geometry, ties: Ties::None }))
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
    held.entities.iter().find_map(arc_start).expect("an arc")
}

/// The start point of the arc `curve` of `held`.
fn start_of(held: &SketchRec, curve: Id<EntityRec>) -> Id<SketchPointRec> {
    held.entities.get(curve).and_then(arc_start).expect("an arc")
}

/// The point `curve` starts at, for an arc.
fn arc_start(curve: &EntityRec) -> Option<Id<SketchPointRec>> {
    match &curve.kind {
        qymcad_doc::EntityKind::Arc(arc) => Some(arc.start),
        qymcad_doc::EntityKind::Line(_)
        | qymcad_doc::EntityKind::Circle { .. }
        | qymcad_doc::EntityKind::Ellipse { .. }
        | qymcad_doc::EntityKind::Spline { .. } => None,
    }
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
    let mut drawn_alone = Vec::new();
    let chain: Vec<Step> = steps(&kept).into_iter().chain(rounds_deleted(&kept)).collect();
    for Step { name, request } in chain {
        let before = Walked { kept: walked.kept, afresh: walked.afresh };
        let mut made = Vec::new();
        let done = work_of(|| made = kept.bench.run(&request));
        walked.kept += done.of(WorkKind::RecordWalked);
        posed.kept += done.of(WorkKind::PointPosed);
        let mut again = Vec::new();
        let done = work_of(|| again = afresh.bench.run(&request));
        walked.afresh += done.of(WorkKind::RecordWalked);
        posed.afresh += done.of(WorkKind::PointPosed);
        if PATCHED.contains(&name) {
            drawn_alone.push(Counted { name, kept: walked.kept - before.kept, afresh: walked.afresh - before.afresh });
        }
        if made != again {
            wrong.push(format!("{name}: made {made:?} kept, {again:?} from nothing"));
        }
        wrong.extend(differs(Twins { kept: &kept, afresh: &afresh }, name));
        for bench in [&mut kept.bench, &mut afresh.bench] {
            bench.undo_steps(1);
        }
        wrong.extend(differs(Twins { kept: &kept, afresh: &afresh }, &format!("{name}, undone")));
        for bench in [&mut kept.bench, &mut afresh.bench] {
            bench.redo_steps(1);
        }
        wrong.extend(differs(Twins { kept: &kept, afresh: &afresh }, &format!("{name}, done again")));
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
    // a curve drawn or deleted is patched into the problem kept, not built from the whole sketch
    for Counted { name, kept, afresh } in drawn_alone {
        if kept.saturating_mul(PATCHED_SHARE) >= afresh {
            wrong.push(format!("{name}: the kept settle walked {kept} records, from nothing {afresh}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The records one step walked through each settle.
struct Counted {
    name: &'static str,
    kept: u64,
    afresh: u64,
}
