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

/// A PIECE A CUT PARTS OFF IS DELETED AS ITSELF: the block cut through its middle by a slab 2 thick, a body of its
/// own subtracted from it, leaves two pieces; the second deleted goes, the first stays, and undo brings the second
/// back; the first - the own body of the cut - is refused as itself, its chain the tree's to delete. Reported
/// behaviour: a body a cut parted off could not be deleted.
#[test]
fn a_piece_a_cut_parts_off_is_deleted_and_comes_back_with_undo() {
    let mut bench = Bench::new("saved-bodies-cut-piece");
    let block = bench.block(BLOCK);
    let slab = bench.box_primitive(crate::bench::Block {
        size: Vec3 { x: 2.0, y: 60.0, z: 60.0 },
        at: Vec3 { x: 0.0, y: 0.0, z: -30.0 },
        combine: qymcad_doc::Combine::NewBody,
    });
    let cut = bench.feature(FeatureKind::BodyBoolean(qymcad_doc::BodyBooleanFeature {
        base: Bench::body_ref(block),
        tool: Bench::body_ref(slab),
        op: qymcad_doc::BodyOp::Cut,
        met: qymcad_doc::ToolMet::default(),
    }));
    bench.settle();
    let second = BodyKey { node: cut, slot: BodySlot { index: 1 } };
    let both = SavedBodies::of(bench.derived());
    assert!(bench.derived().body(second).is_some(), "GUARD the cut parts the block in two: {:?}", bench.size_of(cut));
    let refused = bench.session.run(&OpRequest::Feature(FeatureOp::DeleteBody(BodyRef::from(BodyKey::own(cut)))));
    assert!(
        !matches!(refused, qymcad_session::OpOutcome::Done { .. }),
        "the own body of the cut deleted as itself: {refused:?}"
    );
    bench.run(&OpRequest::Feature(FeatureOp::DeleteBody(BodyRef::from(second))));
    bench.settle();
    assert_eq!(
        said(&both.otherwise_in(bench.derived())),
        vec![Said { key: second, change: Kind::Gone { saved: 1800 } }],
        "the second piece of the cut deleted where the file kept both"
    );
    let one = SavedBodies::of(bench.derived());
    bench.undo_steps(1);
    bench.settle();
    assert_eq!(
        said(&one.otherwise_in(bench.derived())),
        vec![Said { key: second, change: Kind::Added { now: 1800 } }],
        "the second piece of the cut back with undo"
    );
}
