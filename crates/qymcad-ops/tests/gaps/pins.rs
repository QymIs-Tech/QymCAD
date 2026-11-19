//! A point pinned more than once is counted as the released checks counted it: each pin past the first is two rows of
//! excess, and every pin of that point repeats.

use qymcad_doc::{ConstraintKind, ConstraintRec, Id, SketchPointRec, SketchRec, StoreEdit};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, ConstraintStanding, FreedomAnswer, HeldTie, OpRequest, Shape, SketchOp, SketchStandings, Spot,
    sketch_freedom, sketch_standings,
};

use crate::bench::{Bench, points};

/// How many of the pins of the sketch are laid on its first point, and what the checks must say then.
struct Row {
    on_first: usize,
    excess: u32,
}

/// Three points, each pinned once; then the second and the third pin are laid on the first point in turn. The released
/// program on a case of a PC (QymBoxPc-Case): sketches 0, 2 and 12, whose points were pinned twice, showed an excess
/// of 8, 6 and 4, and every pin of such a point was listed redundant.
#[test]
fn a_point_pinned_twice_is_two_rows_of_excess_and_each_of_its_pins_repeats() {
    let mut bench = Bench::new("pins");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let spots = [p(0.0, 0.0), p(10.0, 5.0), p(-7.0, 3.0)];
    let made: Vec<Id<SketchPointRec>> =
        spots.iter().map(|at| points(&bench.draw(sketch, Shape::Point(Spot::At(*at))))[0]).collect();
    for point in &made {
        let _pin = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind: ConstraintKind::Fixed { point: *point },
            if_held: HeldTie::Refused,
        })));
    }
    let held: SketchRec = bench.sketch_held(sketch);
    let pins: Vec<Id<ConstraintRec>> = held.constraints.iter().map(|c| c.id).collect();
    assert_eq!(pins.len(), 3, "three pins");
    let view = bench.session.read();
    let evaluation = &view.state().evaluation;
    let trials = view.trials();
    let rows = [Row { on_first: 1, excess: 0 }, Row { on_first: 2, excess: 2 }, Row { on_first: 3, excess: 4 }];
    let mut faults = Vec::new();
    for row in rows {
        let mut judged = held.clone();
        for pin in pins.iter().take(row.on_first) {
            if let Some(c) = StoreEdit::over(&mut judged.constraints).get_mut(*pin) {
                c.kind = ConstraintKind::Fixed { point: made[0] };
            }
        }
        let freedom = sketch_freedom(&judged, evaluation, &trials);
        if !matches!(&freedom, FreedomAnswer::Counted(counted) if counted.redundant == row.excess) {
            faults.push(format!("{} pins on one point: excess {freedom:?}, wanted {}", row.on_first, row.excess));
        }
        let SketchStandings::Judged(found) = sketch_standings(&judged, evaluation, &trials) else {
            faults.push(format!("{} pins on one point: unjudged", row.on_first));
            continue;
        };
        for (place, pin) in pins.iter().enumerate() {
            let wanted = if row.on_first > 1 && place < row.on_first {
                ConstraintStanding::Redundant
            } else {
                ConstraintStanding::Holds
            };
            if found.of(*pin) != Some(wanted) {
                faults.push(format!(
                    "{} pins on one point: pin {place} {:?}, wanted {wanted:?}",
                    row.on_first,
                    found.of(*pin)
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
