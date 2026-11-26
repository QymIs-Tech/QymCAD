//! The bodies a file kept, compared with what a rebuild makes of them: a body standing as it was says nothing, a body
//! whose volume stands off says its slot and both volumes, a body the node makes no more is said gone and a body it
//! makes beside the kept ones is said added, each at its own slot.

use qymcad_doc::{BasePlane, BodyRef, BodySlot, FeatureKind, FeaturePlane, SplitBodyFeature, Value};
use qymcad_math::Vec3;
use qymcad_ops::{FeatureOp, OpRequest};
use qymcad_rebuild::{BodyChange, BodyKey, Otherwise, SavedBodies};

use crate::bench::Bench;

/// The block of every row: 20 x 20 x 10 mm, 4000 mm^3.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// What a row is compared to: the slot and the kind of change, the volumes to the mm^3.
#[derive(Debug, PartialEq)]
struct Said {
    key: BodyKey,
    change: Kind,
}

/// The kind of a change with its volumes rounded to the mm^3.
#[derive(Debug, PartialEq)]
enum Kind {
    Volume { saved: i64, now: i64 },
    Gone { saved: i64 },
    Added { now: i64 },
}

/// `volume` rounded to the nearest mm^3.
fn mm3(volume: qymcad_math::Volume) -> i64 {
    qymcad_value::grid_cell(volume.mm3 + 0.5, qymcad_value::CellSide::UNIT).expect("a volume of a block")
}

/// What `off` says, rounded.
fn said(off: &[Otherwise]) -> Vec<Said> {
    off.iter()
        .map(|o| Said {
            key: o.key,
            change: match o.change {
                BodyChange::Volume { saved, now } => Kind::Volume { saved: mm3(saved), now: mm3(now) },
                BodyChange::Gone { saved } => Kind::Gone { saved: mm3(saved) },
                BodyChange::Added { now } => Kind::Added { now: mm3(now) },
            },
        })
        .collect()
}

/// The block split across its middle into two pieces of 2000 mm^3; the split node.
fn split_block(bench: &mut Bench) -> qymcad_doc::Id<qymcad_doc::Node> {
    let block = bench.block(BLOCK);
    let node = bench.feature(FeatureKind::SplitBody(SplitBodyFeature {
        source: Bench::body_ref(block),
        plane: FeaturePlane::World(BasePlane::Xy),
        offset: Value::literal(5.0),
        pieces: qymcad_kernel_port::PieceCount::of(2),
        dropped: Vec::new(),
    }));
    bench.settle();
    node
}

#[test]
fn every_body_made_otherwise_than_kept_is_said_at_its_slot_and_none_that_stands() {
    let mut bench = Bench::new("saved-bodies-volume");
    let block = bench.block(BLOCK);
    let saved = SavedBodies::of(bench.derived());
    assert_eq!(said(&saved.otherwise_in(bench.derived())), Vec::new(), "the block as it was kept");
    bench.height(block, 12.0);
    bench.settle();
    assert_eq!(
        said(&saved.otherwise_in(bench.derived())),
        vec![Said { key: BodyKey::own(block), change: Kind::Volume { saved: 4000, now: 4800 } }],
        "the block made 12 high where the file kept it 10"
    );

    let mut bench = Bench::new("saved-bodies-pieces");
    let split = split_block(&mut bench);
    let both = SavedBodies::of(bench.derived());
    let second = BodyKey { node: split, slot: BodySlot { index: 1 } };
    bench.run(&OpRequest::Feature(FeatureOp::DeleteBody(BodyRef::from(second))));
    bench.settle();
    assert_eq!(
        said(&both.otherwise_in(bench.derived())),
        vec![Said { key: second, change: Kind::Gone { saved: 2000 } }],
        "the second piece deleted where the file kept both"
    );
    let one = SavedBodies::of(bench.derived());
    bench.undo_steps(1);
    bench.settle();
    assert_eq!(
        said(&one.otherwise_in(bench.derived())),
        vec![Said { key: second, change: Kind::Added { now: 2000 } }],
        "the second piece back where the file kept the first alone"
    );
}
