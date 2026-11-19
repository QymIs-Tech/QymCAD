//! FLIPPING THE SIDE OF A JOINT ANCHORED TO CORNERS TURNS THE PART: two blocks 40 x 30 x 10, the first grounded at the
//! origin and the second at x = 60, held by a rigid joint on the vertex at the corner (20, -15, 10) of each. The side of
//! the joint turned to the other facing from the one in effect, the second block stands elsewhere. Reported behaviour:
//! "flip the axis" answered "Done" and the part neither moved nor turned, even with the anchors in corners, where half
//! a turn shows.
//!
//! A rigid mate of faces takes the nearest side, and its toggle turns the part over (the probe below).

use qymcad_doc::{AnchorEnd, JointSide, Node, SideChoice, SideFacing, TopoRef};
use qymcad_math::{Point3, Vec3};
use qymcad_rebuild::BodyKey;

use super::drives::{self, Picks, blocks};
use super::*;
use crate::bench::{DOWN, UP};

/// A block 40 x 30 x 10 built in `part`, standing on its XY plane about its origin; answers its node.
pub(crate) fn block_in(bench: &mut Bench, part: Id<ComponentRec>) -> Id<Node> {
    let node = bench.block_in(part, Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    bench.in_root();
    bench.settle();
    node
}

/// The vertex anchor of the block of `node` at its own corner `at`: an end of an edge that ends there.
fn corner(bench: &Bench, node: Id<Node>, at: Point3) -> ConnectorAnchor {
    let edge = bench
        .body(node)
        .built
        .edges()
        .iter()
        .find(|e| e.start.distance(at) < 1e-6 || e.end.distance(at) < 1e-6)
        .expect("an edge ending at the corner");
    let end = if edge.start.distance(at) < 1e-6 { AnchorEnd::Start } else { AnchorEnd::Finish };
    ConnectorAnchor::Vertex { body: Bench::body_ref(node), edge: TopoRef::one(bench.pick(node, edge.name)), end }
}

/// The second of two blocks a rigid joint holds, and the joint.
struct Pair {
    second: Id<ComponentRec>,
    joint: Id<JointRec>,
}

/// Where a pair's second block stands and what the joint takes on each block.
struct Laid {
    second_at: Vec3,
    anchors: fn(&Bench, [Id<Node>; 2]) -> [ConnectorAnchor; 2],
}

/// Two blocks, the first grounded at the origin and the second at `laid.second_at`, and a rigid joint between the
/// anchors `laid.anchors` reads off the blocks' nodes.
fn rigid_pair(bench: &mut Bench, laid: &Laid) -> Pair {
    let b = blocks(bench, Placement::shift(laid.second_at));
    let [on_first, on_second] = (laid.anchors)(bench, [b.first_node, b.second_node]);
    let picks = Picks { first: connector_on(b.first, on_first), second: connector_on(b.second, on_second) };
    let joint = drives::laid(bench, JointKind::Rigid, picks);
    Pair { second: b.second, joint }
}

/// The side of `joint` turned to the other facing from the one in effect, as the toggle of the bar does it.
fn flip_side(bench: &mut Bench, joint: Id<JointRec>) -> OpOutcome {
    let in_effect = {
        let read = bench.session.read();
        let record = read.doc().joint(joint).expect("the joint").clone();
        qymcad_ops::side_in_effect(&record, &read.facts())
    };
    let facing = match in_effect.facing {
        SideFacing::Kept => SideFacing::Turned,
        SideFacing::Turned => SideFacing::Kept,
    };
    let flipped = SideChoice { facing, roll: in_effect.roll };
    let flip = ChangeJoint { joint, change: JointChange::Side(JointSide::Decided(flipped)) };
    let outcome = bench.outcome(&OpRequest::Assembly(AssemblyOp::ChangeJoint(flip)));
    bench.settle();
    outcome
}

/// The corner of each block the joint on corners stands on.
const TIP: Point3 = Point3 { x: 20.0, y: -15.0, z: 10.0 };

#[test]
fn flipping_the_side_of_a_joint_on_corners_turns_the_part() {
    let mut bench = Bench::new("flip-on-corners");
    let pair = rigid_pair(
        &mut bench,
        &Laid {
            second_at: Vec3 { x: 60.0, y: 0.0, z: 0.0 },
            anchors: |bench, [first, second]| [corner(bench, first, TIP), corner(bench, second, TIP)],
        },
    );
    let before = pose(&bench, pair.second).expect("the second block placed");
    let outcome = flip_side(&mut bench, pair.joint);
    assert!(matches!(outcome, OpOutcome::Done { .. }), "the flip refused: {outcome:?}");
    let after = pose(&bench, pair.second).expect("the second block placed");
    let moved = after.origin.distance(before.origin).max((after.x - before.x).length());
    assert!(moved > 1e-6, "flipping the side of a joint at {TIP:?} left the part where it stood: {before:?}");
}

/// The top of the first block and the bottom of the second: two faces looking at each other.
fn top_to_bottom(bench: &Bench, [first, second]: [Id<Node>; 2]) -> [ConnectorAnchor; 2] {
    [
        bench.face_anchor(BodyKey::own(first), bench.face_towards(first, UP)),
        bench.face_anchor(BodyKey::own(second), bench.face_towards(second, DOWN)),
    ]
}

/// The tops of both blocks: two faces looking the same way.
fn top_to_top(bench: &Bench, [first, second]: [Id<Node>; 2]) -> [ConnectorAnchor; 2] {
    [
        bench.face_anchor(BodyKey::own(first), bench.face_towards(first, UP)),
        bench.face_anchor(BodyKey::own(second), bench.face_towards(second, UP)),
    ]
}

/// A RIGID MATE OF FACES TAKES THE NEAREST SIDE AND THE TOGGLE TURNS THE PART OVER: two blocks 40 x 30 x 10, the
/// second 30 above the first. The top of the first held to the bottom of the second - faces looking at each other -
/// brings the second down onto the first, its bottom at z = 10, unturned; the tops of both held - faces looking the
/// same way - make them coplanar, the second's top at z = 10, unturned. In either case the side flipped turns the
/// second's Z axis over.
#[test]
fn a_rigid_mate_of_faces_takes_the_nearest_side_and_the_toggle_turns_the_part_over() {
    struct Case {
        name: &'static str,
        anchors: fn(&Bench, [Id<Node>; 2]) -> [ConnectorAnchor; 2],
        origin_z: f64,
    }
    let cases = [
        Case { name: "faces looking at each other", anchors: top_to_bottom, origin_z: 10.0 },
        Case { name: "faces looking the same way", anchors: top_to_top, origin_z: 0.0 },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut bench = Bench::new(&format!("flip-face-mate-{}", case.name));
        let pair = rigid_pair(&mut bench, &Laid { second_at: Vec3 { x: 0.0, y: 0.0, z: 30.0 }, anchors: case.anchors });
        let Some(mated) = pose(&bench, pair.second) else {
            faults.push(format!("{}: the second block is not placed", case.name));
            continue;
        };
        let at = Point3 { x: 0.0, y: 0.0, z: case.origin_z };
        if mated.origin.distance(at) > 1e-6 || mated.x.x < 1.0 - 1e-9 || mated.z.z < 1.0 - 1e-9 {
            faults.push(format!("{}: mated, the second block stands {mated:?}, not unturned at {at:?}", case.name));
        }
        let outcome = flip_side(&mut bench, pair.joint);
        if !matches!(outcome, OpOutcome::Done { .. }) {
            faults.push(format!("{}: the flip refused: {outcome:?}", case.name));
            continue;
        }
        match pose(&bench, pair.second) {
            Some(flipped) if flipped.z.dot(mated.z) < -0.99 => {}
            other => faults.push(format!("{}: flipped, the second block's Z is not turned over: {other:?}", case.name)),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
