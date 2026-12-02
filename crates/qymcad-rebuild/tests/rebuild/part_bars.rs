//! A PART ROLLED BACK LEAVES EVERY OTHER PART BUILT: two parts, each a block of 20 x 20 x 10 with a pocket of 6 x 6 x 3
//! cut into its top, their nodes standing in the order block A, block B, pocket A, pocket B. Every bar asked, from the
//! bars at the end, puts aside the nodes of its own part below it and no other: the pocket of A past the bar of A
//! leaves B pocketed (3892 mm^3), the bar of B at its start leaves A whole and pocketed. The bars of every part at the
//! start put every node aside, at the end build them all.

use qymcad_doc::{BarAt, ComponentRec, Id, Node};
use qymcad_math::{Length, Placement, Vec3};
use qymcad_ops::{OpRequest, TimelineOp};
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Pocket};

/// The block of each part.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };
/// The pocket of each part.
const POCKET: Pocket = Pocket { half: 3.0, depth: Length::mm(3.0) };
/// A part pocketed: the block less 6 x 6 x 3, mm^3.
const POCKETED: f64 = 4000.0 - 108.0;

/// A part and the nodes it is built of.
struct Built {
    part: Id<ComponentRec>,
    block: Id<Node>,
    pocket: Id<Node>,
}

/// A bar asked, and the nodes it puts aside.
struct Row {
    what: &'static str,
    bar: BarAt,
    aside: Vec<Id<Node>>,
}

#[test]
fn a_part_rolled_back_puts_aside_its_own_nodes_alone_and_leaves_every_other_part_built() {
    let mut bench = Bench::new("part-bars");
    let first = bench.part();
    let first_block = bench.block(BLOCK);
    let second = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    let second_block = bench.block_in(second, BLOCK);
    bench.enter(first);
    let first_pocket = bench.pocket(first_block, POCKET);
    bench.enter(second);
    let second_pocket = bench.pocket(second_block, POCKET);
    bench.in_root();
    let a = Built { part: first, block: first_block, pocket: first_pocket };
    let b = Built { part: second, block: second_block, pocket: second_pocket };
    let rows = [
        Row { what: "A after its block", bar: BarAt::After(a.block), aside: vec![a.pocket] },
        Row { what: "A at its start", bar: BarAt::StartOf(a.part), aside: vec![a.block, a.pocket] },
        Row { what: "B after its block", bar: BarAt::After(b.block), aside: vec![b.pocket] },
        Row { what: "B at its start", bar: BarAt::StartOf(b.part), aside: vec![b.block, b.pocket] },
        Row { what: "A at its end", bar: BarAt::EndOf(a.part), aside: Vec::new() },
        Row {
            what: "every part at the start",
            bar: BarAt::StartOfEvery,
            aside: vec![a.block, a.pocket, b.block, b.pocket],
        },
        Row { what: "every part at the end", bar: BarAt::EndOfEvery, aside: Vec::new() },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let _end = bench.outcome(&OpRequest::Timeline(TimelineOp::SetBar(BarAt::EndOfEvery)));
        let _bar = bench.outcome(&OpRequest::Timeline(TimelineOp::SetBar(row.bar)));
        for node in [a.block, a.pocket, b.block, b.pocket] {
            let wanted = if row.aside.contains(&node) { NodeOutcome::PastBar } else { NodeOutcome::Built };
            let stands = bench.state(node);
            if stands != Some(wanted.clone()) {
                faults.push(format!("{}: {node:?} stands {stands:?}, {wanted:?} wanted", row.what));
            }
        }
        for part in [&a, &b] {
            let whole = !row.aside.contains(&part.block) && !row.aside.contains(&part.pocket);
            let volume = bench.part_volume(part.part);
            if whole && (volume - POCKETED).abs() > 1e-6 * POCKETED {
                faults.push(format!("{}: {:?} holds {volume:.3} mm^3, {POCKETED} wanted", row.what, part.part));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
