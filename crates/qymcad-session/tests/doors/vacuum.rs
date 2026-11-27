//! THE ROUNDINGS OF THE PRIVATE SAMPLE vacuumCleaner TAKE ALL THEIR EDGES: rebuilt whole, the rounding R8.6 on eight
//! edges (node 177, one edge with the seam of a round corner on its end), the R2 on the four corners of the ends of the
//! slots 4 wide, at the limit their faces hold (node 251, built a hair short: 5447.918 mm^3, 5447.9 in the file), and
//! the last R2 on four corners (node 252, two beside the crack 251 leaves; 45 faces, 5453.248 mm^3) build with no edge
//! left out; and after the width of sketch 3 made 53.9 from 49 (its dimension between points 80 and 81), which moved
//! the seam of a round post onto the end of an edge of 177, the rounding 177 still takes every edge.
//! The sample cannot be given out; where it is not, the check says so and passes over.

use qymcad_doc::{ConstraintKind, DimensionValue, ValueInput, ValueKey, evaluate};
use qymcad_kernel_port::LandingNote;
use qymcad_ops::Specs;
use qymcad_rebuild::{NodeNote, NodeOutcome};
use qymcad_session::OpOutcome;

use crate::bench::Bench;

/// The rounding of eight edges.
const EIGHT: u64 = 177;

/// The rounding R2 of the four corners at the ends of the slots 4 wide, at the limit their faces hold: built a hair
/// short, as the released program built it (5447.9 mm^3).
const CORNERS: u64 = 251;

/// The last rounding, of four corners.
const LAST: u64 = 252;

/// The sample opened in a bench of its own and rebuilt whole, or `None` where it is not in this tree.
fn opened(name: &str) -> Option<Bench> {
    let mut bench = Bench::new(name);
    if !bench.sample_opened("vacuumCleaner.qcad") {
        return None;
    }
    bench.built_anew();
    Some(bench)
}

/// What is wrong with the rounding `raw`: red, or built leaving edges out.
fn fault_of(bench: &Bench, raw: u64) -> Option<String> {
    let Some(derived) = bench.derived().node(bench.node_numbered(raw)) else {
        return Some(format!("the rounding {raw} is not derived"));
    };
    if derived.outcome != NodeOutcome::Built {
        return Some(format!("the rounding {raw} came to {:?}", derived.outcome));
    }
    let dropped = derived.notes.iter().find(|note| matches!(note, NodeNote::Landing(LandingNote::EdgesDropped { .. })));
    dropped.map(|note| format!("the rounding {raw} leaves edges out: {note:?}"))
}

#[test]
fn the_roundings_of_the_vacuum_cleaner_take_all_their_edges() {
    let Some(bench) = opened("ported-vacuum") else {
        return;
    };
    let faults: Vec<String> = [EIGHT, CORNERS, LAST].into_iter().filter_map(|raw| fault_of(&bench, raw)).collect();
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_rounding_of_eight_edges_of_the_vacuum_cleaner_takes_them_all_after_a_width_changed() {
    let Some(mut bench) = opened("ported-vacuum-edited") else {
        return;
    };
    assert_eq!(fault_of(&bench, EIGHT), None, "GUARD: the rounding 177 takes every edge as drawn");
    let width = bench.doc(|doc| {
        let sketch = doc.sketches().iter().find(|s| s.id.raw() == 3)?;
        let constraint = sketch.constraints.iter().find(|c| {
            if let ConstraintKind::Distance { first, second, .. } = &c.kind {
                let mut ends = [first.raw(), second.raw()];
                ends.sort_unstable();
                ends == [80, 81]
            } else {
                false
            }
        })?;
        Some(ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: constraint.id }))
    });
    let width = width.expect("the width of sketch 3, between its points 80 and 81");
    let was = evaluate(bench.session.read().doc().doc(), &Specs).number(&width).ok();
    assert!(was.is_some_and(|was| (was - 49.0).abs() < 1e-6), "GUARD: the width stands at 49, not {was:?}");
    let set = bench.set(width, ValueInput::Literal(53.9));
    assert!(matches!(set, OpOutcome::Done { .. }), "the width made 53.9: {set:?}");
    bench.settle();
    assert_eq!(fault_of(&bench, EIGHT), None, "the rounding 177 after the width made 53.9");
}
