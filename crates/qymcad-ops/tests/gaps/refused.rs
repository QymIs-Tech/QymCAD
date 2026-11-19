//! A constraint the sketch solver refuses to take holds nothing, and its badge and the freedom of the sketch say it
//! argues: the released checks put a constraint with nothing to measure against among the conflicts.

use qymcad_doc::{ConstraintKind, EntityKind, Id, SketchPointRec, SketchRec, StoreEdit};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, CircleBy, ConstraintStanding, FreedomAnswer, HeldTie, OpRequest, Shape, SketchOp, SketchStandings,
    Spot, sketch_freedom, sketch_standings,
};

use crate::bench::{Bench, curves, points};

/// A constraint the solver cannot take, written over the pin of the sketch: what it is called and what it ties.
struct Row {
    name: &'static str,
    kind: ConstraintKind,
}

/// A circle, a point alone and a pin on it; the pin is then made each constraint of the table the solver refuses, and
/// the sketch so made is judged by the doors the badges and the line of freedom read.
#[test]
fn a_constraint_the_solver_refuses_is_said_to_argue() {
    let mut bench = Bench::new("refused");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let made = bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(p(0.0, 0.0)), rim: p(5.0, 0.0) }));
    let circle = curves(&made)[0];
    let alone: Id<SketchPointRec> = points(&bench.draw(sketch, Shape::Point(Spot::At(p(20.0, 3.0)))))[0];
    let plain: Id<SketchPointRec> = points(&bench.draw(sketch, Shape::Point(Spot::At(p(-20.0, 3.0)))))[0];
    let _pin = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
        sketch,
        kind: ConstraintKind::Fixed { point: alone },
        if_held: HeldTie::Refused,
    })));
    // a point of another sketch: one this sketch does not have
    let other = bench.sketch();
    let elsewhere: Id<SketchPointRec> = points(&bench.draw(other, Shape::Point(Spot::At(p(1.0, 1.0)))))[0];
    let held: SketchRec = bench.sketch_held(sketch);
    assert!(held.entities.get(circle).is_some_and(|e| matches!(e.kind, EntityKind::Circle { .. })), "a circle");
    let rows = [
        Row {
            name: "a point on a circle about a point no circle has",
            kind: ConstraintKind::PointOnCircle { point: alone, centre: plain },
        },
        Row {
            name: "a point kept level with a point the sketch does not have",
            kind: ConstraintKind::Horizontal { first: alone, second: elsewhere },
        },
    ];
    let pin = held.constraints.iter().next().map(|c| c.id).expect("the pin");
    let view = bench.session.read();
    let evaluation = &view.state().evaluation;
    let trials = view.trials();
    let mut faults = Vec::new();
    for row in rows {
        let mut judged = held.clone();
        if let Some(c) = StoreEdit::over(&mut judged.constraints).get_mut(pin) {
            c.kind = row.kind.clone();
        }
        let standing = sketch_standings(&judged, evaluation, &trials);
        if !matches!(&standing, SketchStandings::Judged(found) if found.of(pin) == Some(ConstraintStanding::Conflict)) {
            faults.push(format!("{}: its standing {standing:?}", row.name));
        }
        let freedom = sketch_freedom(&judged, evaluation, &trials);
        if !matches!(&freedom, FreedomAnswer::Counted(counted) if counted.conflicts >= 1) {
            faults.push(format!("{}: the freedom of the sketch {freedom:?}", row.name));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
