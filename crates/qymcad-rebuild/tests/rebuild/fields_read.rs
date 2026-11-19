//! THE NUMBERS A NODE HOLDS ARE THE NUMBERS ITS BUILD READS: on every file the released program shipped, opened, every
//! node that builds a body through the kernel reads, while it is translated, exactly the numbers of it the document
//! stores - none stored and passed over (a field a person types that changes nothing), none read that the node does
//! not hold. The released program held its tables of declared fields against what its rebuild read.

use std::collections::BTreeSet;

use qymcad_doc::{AnyId, ValueKey, value_keys};
use qymcad_rebuild::{body_operation, values_read};

use crate::bench::Bench;

/// The files the released program shipped.
const EXAMPLES: [&str; 4] = ["cooler.qcad", "Filter-v2.qcad", "propeller.qcad", "QymBoxPc-Case.qcad"];

/// Whether `key` is a number of `node` itself.
fn of_node(key: &ValueKey, node: qymcad_doc::Id<qymcad_doc::Node>) -> bool {
    matches!(key, ValueKey::Feature(feature) if feature.node == node)
}

#[test]
fn every_node_of_the_examples_reads_exactly_the_numbers_it_holds() {
    let mut faults = Vec::new();
    for name in EXAMPLES {
        let mut bench = Bench::new(&format!("fields-read-{name}"));
        bench.example_opened(name);
        let read = bench.session.read();
        let state = read.state();
        let derived = read.derived();
        let view = state.view();
        let mut checked = 0;
        for node in view.timeline().in_order() {
            if !matches!(body_operation(state, derived, node.id), Ok(Some(_))) {
                continue;
            }
            let stored: BTreeSet<ValueKey> =
                value_keys(&view).map(|keyed| keyed.key).filter(|key| of_node(key, node.id)).collect();
            let Ok(asked) = values_read(state, derived, node.id) else { continue };
            let asked: BTreeSet<ValueKey> = asked.into_iter().filter(|key| of_node(key, node.id)).collect();
            checked += 1;
            let passed_over: Vec<_> = stored.difference(&asked).collect();
            let not_held: Vec<_> = asked.difference(&stored).collect();
            if !passed_over.is_empty() || !not_held.is_empty() {
                faults.push(format!(
                    "{name}, node {:?} ({:?}): stored and not read {passed_over:?}, read and not stored {not_held:?}",
                    AnyId::Node(node.id),
                    node.kind.code()
                ));
            }
        }
        if checked == 0 {
            faults.push(format!("{name}: GUARD: no node translated"));
        }
    }
    assert!(faults.is_empty(), "{} faults:\n  {}", faults.len(), faults.join("\n  "));
}
