//! THE LOG OF WRITES OF A SKETCH SAYS WHAT A STEP CHANGED: after each step a person makes on a sketch - a constraint
//! and a dimension laid, a curve deleted, a curve moved, a frame of a drag, the curves copied - every store of the
//! sketch knows what was written into it since the revision before ([`qymcad_doc::Store::written_since`]), and every
//! record that differs between the two revisions is among the ids it knows. A step that reads the log instead of
//! comparing the sketch record by record reads the same records.

use std::collections::BTreeSet;

use qymcad_doc::{
    ConstraintKind, DimLabel, DimMode, DistanceAxis, Id, LabelAlong, LabelStand, SketchRec, Store, ValueInput, Written,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    AddConstraint, AddDimension, DeleteItems, DragPoints, HeldSize, HeldTie, ItemTransform, OpRequest, SketchItems,
    SketchOp, TransformItems,
};
use qymcad_session::GestureStep;

use crate::bench::{Bench, Rect};

/// A thing as it stood in the revision before a step, and as it stands after it.
struct Revisions<'r, T> {
    before: &'r T,
    now: &'r T,
}

impl<T> Clone for Revisions<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Revisions<'_, T> {}

/// What is wrong with the log of a store since the revision before: not known, or missing a record that differs.
fn log_wrong<T: PartialEq>(stores: Revisions<'_, Store<T>>, what: &str) -> Option<String> {
    let Revisions { before, now } = stores;
    let differ: BTreeSet<Id<T>> = before.ids().chain(now.ids()).filter(|id| before.get(*id) != now.get(*id)).collect();
    match now.written_since(before) {
        Written::Nothing if differ.is_empty() => None,
        Written::Nothing => Some(format!("{what}: shared with the revision before, {} records differ", differ.len())),
        Written::Ids(ids) => {
            let missed = differ.difference(&ids).count();
            (missed > 0).then(|| format!("{what}: {missed} of {} records that differ are not in the log", differ.len()))
        }
        Written::Unknown => Some(format!("{what}: the log is not known ({} records differ)", differ.len())),
    }
}

/// What is wrong with the logs of the stores of a sketch since the revision before.
fn logs_wrong(sketch: Revisions<'_, SketchRec>, step: &str) -> Vec<String> {
    let Revisions { before, now } = sketch;
    [
        log_wrong(Revisions { before: &before.points, now: &now.points }, "points"),
        log_wrong(Revisions { before: &before.entities, now: &now.entities }, "curves"),
        log_wrong(Revisions { before: &before.constraints, now: &now.constraints }, "constraints"),
        log_wrong(Revisions { before: &before.figures, now: &now.figures }, "figures"),
    ]
    .into_iter()
    .flatten()
    .map(|wrong| format!("{step}: {wrong}"))
    .collect()
}

/// A step a person makes, by its name.
struct Step {
    name: &'static str,
    request: OpRequest,
}

#[test]
fn the_log_of_writes_of_a_sketch_says_what_a_step_changed() {
    let mut bench = Bench::new("written");
    let sketch = bench.sketch();
    for k in 0..16_u32 {
        let centre = Point2 { x: 20.0 * f64::from(k % 4), y: 20.0 * f64::from(k / 4) };
        bench.rect(sketch, Rect { centre, half: Vec2 { x: 5.0, y: 3.0 } });
    }
    bench.settle();
    let held = bench.sketch_held(sketch);
    let own: Vec<_> = held.points.ids().filter(|p| !held.frame.holds(*p)).collect();
    let first = own[0];
    let last = own[own.len() - 1];
    let curve = held.entities.ids().next().expect("a curve");
    let steps = [
        Step {
            name: "a tie",
            request: OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
                sketch,
                kind: ConstraintKind::Vertical { first, second: last },
                if_held: HeldTie::Refused,
            })),
        },
        Step {
            name: "a dimension",
            request: OpRequest::Sketch(SketchOp::Dimension(AddDimension {
                sketch,
                kind: ConstraintKind::Distance { first, second: last, axis: DistanceAxis::Aligned },
                value: ValueInput::Literal(50.0),
                mode: DimMode::Driving,
                label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
                name: None,
                if_held: HeldSize::Refused,
            })),
        },
        Step {
            name: "a curve moved",
            request: OpRequest::Sketch(SketchOp::Transform(TransformItems {
                sketch,
                entities: vec![curve],
                texts: Vec::new(),
                points: Vec::new(),
                how: ItemTransform::Move { by: Vec2 { x: 0.0, y: 3.0 } },
            })),
        },
        Step {
            name: "the curves copied",
            request: OpRequest::Sketch(SketchOp::Transform(TransformItems {
                sketch,
                entities: held.entities.ids().collect(),
                texts: Vec::new(),
                points: Vec::new(),
                how: ItemTransform::Copy { by: Vec2 { x: 200.0, y: 0.0 } },
            })),
        },
        Step {
            name: "a curve deleted",
            request: OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
                sketch,
                items: SketchItems { entities: vec![curve], ..SketchItems::default() },
            })),
        },
    ];
    let mut wrong = Vec::new();
    for Step { name, request } in steps {
        let before = bench.sketch_held(sketch);
        let _made = bench.run(&request);
        wrong.extend(logs_wrong(Revisions { before: &before, now: &bench.sketch_held(sketch) }, name));
        bench.undo_steps(1);
    }
    let from = bench.sketch_held(sketch).point_at(first).expect("the first point");
    let drag = |to: Point2| OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![first], to }));
    let _began = bench.session.gesture(GestureStep::Begin(drag(from + Vec2 { x: 0.5, y: 0.5 })));
    let before = bench.sketch_held(sketch);
    let _frame = bench.session.gesture(GestureStep::Update(drag(from + Vec2 { x: 1.0, y: 1.0 })));
    wrong.extend(logs_wrong(Revisions { before: &before, now: &bench.sketch_held(sketch) }, "a frame of a drag"));
    let _done = bench.session.gesture(GestureStep::Finish);
    assert!(wrong.is_empty(), "{wrong:#?}");
}
