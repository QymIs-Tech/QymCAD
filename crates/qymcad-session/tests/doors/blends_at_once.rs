//! TWO BLENDS BUILT AT ONCE GIVE WHAT EACH GIVES ALONE: the chamfers 5128 and 11963 of the released case example,
//! their sizes changed together so one rebuild builds both side by side, fifty times in turn between two sizes; at
//! each size chamfer 11963 holds the edges and says the notes it held the first time it stood at that size - the two
//! did not reach into each other while built at once.

use qymcad_doc::{FeatureField, FeatureValue, ValueInput, ValueKey};

use crate::bench::{Bench, Jobs};

/// What chamfer 11963 holds after a round: its edges and the words of its notes.
#[derive(Debug, PartialEq)]
struct Held {
    edges: usize,
    notes: Vec<String>,
}

/// A size of the two chamfers: the first, 5128, and the second, 11963.
struct Sizes {
    first: f64,
    second: f64,
}

#[test]
fn two_blends_built_at_once_give_what_each_gives_alone() {
    let mut bench = Bench::with_jobs("blends-at-once", Jobs::OnWorkers);
    bench.example_opened("QymBoxPc-Case.qcad");
    let first = bench.node_numbered(5128);
    let second = bench.node_numbered(11963);
    let size = |node| ValueKey::Feature(FeatureValue { node, field: FeatureField::ChamferDistance });
    let sizes = [Sizes { first: 2.0, second: 3.0 }, Sizes { first: 2.1, second: 3.1 }];
    let mut seen: Vec<Option<Held>> = vec![None, None];
    let mut faults = Vec::new();
    for round in 0..50_usize {
        let at = round % 2;
        let to = &sizes[at];
        {
            let _hold = bench.hold_workers();
            let _first = bench.set(size(first), ValueInput::Literal(to.first));
            let _second = bench.set(size(second), ValueInput::Literal(to.second));
        }
        bench.settle();
        let held = Held {
            edges: bench.body(second).built.edges().len(),
            notes: bench
                .derived()
                .node(second)
                .map(|n| n.notes.iter().map(|note| format!("{note:?}")).collect())
                .unwrap_or_default(),
        };
        match &seen[at] {
            None => seen[at] = Some(held),
            Some(was) if *was == held => {}
            Some(was) => faults.push(format!("round {round}: chamfer 11963 holds {held:?}, the first time {was:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
