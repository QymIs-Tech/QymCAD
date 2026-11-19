//! A BODY MOVED TWICE: a turn and then a shift land in one move node, the shift along the world's axes - it acts on the
//! result of the turn, not along the axes the body had before it. Composed the other way, the shift of a body turned a
//! quarter about Z went along the world Y.

use qymcad_doc::{Combine, FeatureKind, Id, MoveBy, Node, Target, Value, XyzValues};
use qymcad_math::{Box3, Vec3};
use qymcad_ops::{FeatureOp, MoveBody, OpRequest};

use crate::bench::{Bench, Block};

/// How near a corner of the moved body stands to where it should, mm.
const WITHIN: f64 = 1e-6;

/// Three numbers as values.
fn xyz(at: Vec3) -> XyzValues {
    XyzValues { x: Value::literal(at.x), y: Value::literal(at.y), z: Value::literal(at.z) }
}

/// The move of the body of `node` by `step`.
fn moved(bench: &mut Bench, node: Id<Node>, step: MoveBy) {
    let body = Bench::body_ref(node);
    bench.run(&OpRequest::Feature(FeatureOp::MoveBody(Box::new(MoveBody { body, part: bench.part(), step }))));
    bench.settle();
}

#[test]
fn a_shift_after_a_turn_goes_along_the_world_and_both_stay_in_one_node() {
    let mut bench = Bench::new("move_twice");
    let size = Vec3 { x: 20.0, y: 10.0, z: 5.0 };
    let block = bench.box_primitive(Block { size, at: Vec3::ZERO, combine: Combine::Add(Target::PartBody) });
    moved(&mut bench, block, MoveBy { shift: xyz(Vec3::ZERO), turn: xyz(Vec3 { x: 0.0, y: 0.0, z: 90.0 }) });
    moved(&mut bench, block, MoveBy { shift: xyz(Vec3 { x: 10.0, y: 0.0, z: 0.0 }), turn: xyz(Vec3::ZERO) });
    let moves = bench.doc(|view| view.timeline().in_order().filter(|n| matches!(n.kind, FeatureKind::Move(_))).count());
    assert_eq!(moves, 1, "the two moves of one body are one node");
    let part = bench.part();
    let Box3::Spanned(span) = bench.part_body(part).expect("the body").built.mesh().bounds() else {
        panic!("the moved body has no extent")
    };
    // the box stands about its middle, 20 x 10: turned a quarter about Z it spans x -5..5, y -10..10, and the shift
    // along the world X takes it to x 5..15; along its old X it would have gone to y 0..20
    let want_min = Vec3 { x: 5.0, y: -10.0, z: 0.0 };
    let want_max = Vec3 { x: 15.0, y: 10.0, z: 5.0 };
    let off = (span.min.to_vec() - want_min).length().max((span.max.to_vec() - want_max).length());
    assert!(off < WITHIN, "the body spans {:?}..{:?}, not {want_min:?}..{want_max:?}", span.min, span.max);
}
