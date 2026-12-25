//! A CONTOUR READ PAST A CIRCLE THAT TOUCHES IT STAYS READ SO: the case of the shipped example holds a plate whose
//! contour, kept by an earlier program, names its edges and not the circle of R5 tangent to one from inside; dimensions
//! that move neither are changed, and the hole cut through the disc still cuts it. Reported behaviour: any of ten such
//! dimensions of that sketch changed, and the hole went red with nothing to remove.

use qymcad_doc::{ConstraintRec, DimensionValue, Id, SketchRec, ValueInput, ValueKey};
use qymcad_session::OpOutcome;

use crate::bench::Bench;

/// The sketch of the plate.
const SKETCH: u64 = 4861;

/// The dimensions of the sketch that move neither the edge nor the circle, and what each is made of itself.
const CHANGED: [Changed; 10] = [
    Changed { constraint: 12_053, times: 1.1 },
    Changed { constraint: 12_055, times: 0.9 },
    Changed { constraint: 12_058, times: 1.1 },
    Changed { constraint: 12_064, times: 1.1 },
    Changed { constraint: 12_066, times: 0.9 },
    Changed { constraint: 12_072, times: 1.1 },
    Changed { constraint: 12_084, times: 0.9 },
    Changed { constraint: 12_091, times: 1.1 },
    Changed { constraint: 12_101, times: 0.9 },
    Changed { constraint: 12_110, times: 0.9 },
];

/// A dimension by its number in the file, and what it is made of itself.
struct Changed {
    constraint: u64,
    times: f64,
}

#[test]
fn a_plate_read_past_a_circle_tangent_to_its_edge_keeps_the_disc_when_a_dimension_changes() {
    let mut bench = Bench::new("plate-touching-circle");
    bench.example_opened("QymBoxPc-Case.qcad");
    bench.built_anew();
    let sketches = bench.doc(|doc| doc.sketches().ids().collect::<Vec<Id<SketchRec>>>());
    let sketch = sketches.into_iter().find(|sketch| sketch.raw() == SKETCH).expect("the sketch of the plate");
    let constraints: Vec<Id<ConstraintRec>> = bench.sketch_held(sketch).constraints.ids().collect();
    let before = bench.failed_nodes();
    let mut faults = Vec::new();
    for Changed { constraint: raw, times } in CHANGED {
        let constraint = *constraints.iter().find(|id| id.raw() == raw).expect("the dimension");
        let key = ValueKey::Dimension(DimensionValue { sketch, constraint });
        let value = bench.session.read().head().evaluation.number(&key).expect("the number of the dimension");
        let outcome = bench.set(key, ValueInput::Literal(value * times));
        if !matches!(outcome, OpOutcome::Done { .. }) {
            faults.push(format!("{raw}: {outcome:?}"));
            continue;
        }
        bench.settle();
        let red = bench.newly_failed(&before);
        if !red.is_empty() {
            faults.push(format!("{raw}, {value} x {times}: {red:?}"));
        }
        bench.undo_steps(1);
        bench.settle();
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
