//! A JOINT BRINGS ITS PART TO WHERE IT HOLDS IT AND NO FURTHER: a rigid joint between the top of one block and the
//! bottom of another pushed away brings the bottom onto the top; a planar, a slider and a cylindrical joint between
//! the same edge of two blocks standing together move nothing as they are made, and a travel driven 10 and back to 0
//! brings the part back to where it came from; a slider chosen to slide along X runs
//! along the face it stands on.

use qymcad_doc::{Node, TopoRef};
use qymcad_math::{Point3, Vec3};
use qymcad_rebuild::BodyKey;

use super::flip::block_in;
use super::*;
use crate::bench::{DOWN, UP};

/// Two blocks, the first grounded, the second standing at `second_at`; answers them.
pub(crate) struct Blocks {
    pub(crate) first: Id<ComponentRec>,
    pub(crate) second: Id<ComponentRec>,
    pub(crate) first_node: Id<Node>,
    pub(crate) second_node: Id<Node>,
}

pub(crate) fn blocks(bench: &mut Bench, second_at: Placement) -> Blocks {
    let first = bench.part();
    let first_node = block_in(bench, first);
    let second = bench.new_part(second_at);
    let second_node = block_in(bench, second);
    bench.ground(first);
    bench.settle();
    Blocks { first, second, first_node, second_node }
}

/// The connectors a joint is laid between.
pub(crate) struct Picks {
    pub(crate) first: ConnectorPick,
    pub(crate) second: ConnectorPick,
}

/// A joint of `kind` between the connectors of `picks`, laid and settled.
pub(crate) fn laid(bench: &mut Bench, kind: JointKind, picks: Picks) -> Id<JointRec> {
    let Picks { first, second } = picks;
    let joint =
        NewJoint { kind, first, second, hold: JointHold::Align, scope: JointScope::Local, slide: qymcad_doc::Axis3::Z };
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
    bench.settle();
    made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint")
}

/// A RIGID JOINT BETWEEN TWO FACES BRINGS ONE ONTO THE OTHER: the second block, pushed to (20, 15, 30), held by a rigid
/// joint from the top of the first to its own bottom, stands with its bottom - its origin - on the top of the first,
/// at (0, 0, 10), not left aside.
#[test]
fn a_rigid_joint_between_two_faces_brings_one_onto_the_other() {
    let mut bench = Bench::new("rigid-faces-meet");
    let b = blocks(&mut bench, Placement::shift(Vec3 { x: 20.0, y: 15.0, z: 30.0 }));
    let top = bench.face_anchor(BodyKey::own(b.first_node), bench.face_towards(b.first_node, UP));
    let bottom = bench.face_anchor(BodyKey::own(b.second_node), bench.face_towards(b.second_node, DOWN));
    let _joint = laid(
        &mut bench,
        JointKind::Rigid,
        Picks { first: connector_on(b.first, top), second: connector_on(b.second, bottom) },
    );
    let stands = pose(&bench, b.second).expect("the second block placed").origin;
    let want = Point3 { x: 0.0, y: 0.0, z: 10.0 };
    assert!(
        stands.distance(want) < 1e-6,
        "the bottom of the second block stands at {stands:?}, not on the top at {want:?}"
    );
}

/// The edge anchor on the top edge of the front of the block of `node`, along X.
pub(crate) fn front_edge(bench: &Bench, node: Id<Node>) -> ConnectorAnchor {
    let edge = bench
        .body(node)
        .built
        .edges()
        .iter()
        .find(|e| {
            e.is_straight()
                && e.tangent.get().x.abs() > 0.99
                && (e.middle - Point3 { x: 0.0, y: -15.0, z: 10.0 }).length() < 1e-6
        })
        .expect("the top edge of the front");
    ConnectorAnchor::EdgeMiddle { body: Bench::body_ref(node), edge: TopoRef::one(bench.pick(node, edge.name)) }
}

/// A NEW JOINT MOVES ITS PART NO FURTHER THAN IT MUST: two blocks standing together, a planar, a slider and a
/// cylindrical joint between the top edge of the front of each: made, the second stays at the origin; a travel driven
/// 10 takes it 10 away, driven back to 0 brings it back. Reported behaviour: a specified value set back to zero left
/// the body a metre away.
#[test]
fn a_new_joint_moves_the_part_no_further_than_it_must_and_back_to_zero_brings_it_back() {
    let mut failures = Vec::new();
    for kind in [JointKind::Planar, JointKind::Slider, JointKind::Cylindrical] {
        let mut bench = Bench::new(&format!("no-further-{kind:?}"));
        let b = blocks(&mut bench, Placement::IDENTITY);
        let picks = Picks {
            first: connector_on(b.first, front_edge(&bench, b.first_node)),
            second: connector_on(b.second, front_edge(&bench, b.second_node)),
        };
        let joint = laid(&mut bench, kind, picks);
        let made = pose(&bench, b.second).map(|p| p.origin.distance(Point3::ORIGIN));
        if made.is_none_or(|d| d > 1e-3) {
            failures.push(format!("{kind:?}: making the joint carried the part {made:?} mm away"));
            continue;
        }
        let travel = first_travel(&bench, joint).map(|h| h.slot);
        let Some(slot) = travel else {
            failures.push(format!("{kind:?}: no travel to drive"));
            continue;
        };
        let key = ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive });
        let _out = bench.set(key.clone(), ValueInput::Literal(10.0));
        bench.settle();
        let out = pose(&bench, b.second).map(|p| p.origin.distance(Point3::ORIGIN));
        let _back = bench.set(key, ValueInput::Literal(0.0));
        bench.settle();
        let back = pose(&bench, b.second).map(|p| p.origin.distance(Point3::ORIGIN));
        if out.is_none_or(|d| (d - 10.0).abs() > 1e-3) {
            failures.push(format!("{kind:?}: driven 10 the part stands {out:?} mm away"));
        }
        if back.is_none_or(|d| d > 1e-3) {
            failures.push(format!("{kind:?}: driven back to 0 the part stays {back:?} mm away"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A DRIVE GIVEN BY AN EXPRESSION KEEPS THE VALUE IT GIVES THROUGH A WHOLE REBUILD: a hinge between the origins of two
/// parts, its turn driven by the parameter PA = 45; the second part stands turned 45 deg; the document rebuilt whole,
/// it still does; PA set to 60, it turns to 60 - the drive is still the expression, not the number it read.
#[test]
fn a_drive_given_by_an_expression_keeps_its_value_through_a_whole_rebuild() {
    let mut bench = Bench::new("drive-expression-rebuilt");
    let first = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    bench.ground(first);
    let hinge = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    bench.param("PA", 45.0);
    let key = ValueKey::Joint(JointValue { joint: hinge, slot: hinge_turn(), role: SlotRole::Drive });
    let _driven = bench.set(key, ValueInput::of_text("PA").expect("a formula"));
    bench.settle();
    let turned = |bench: &Bench| pose(bench, second).map(|p| p.x.y.atan2(p.x.x).to_degrees().abs());
    let mut faults = Vec::new();
    let mut expect = |bench: &Bench, deg: f64, when: &str| {
        if turned(bench).is_none_or(|t| (t - deg).abs() > 1e-6) {
            faults.push(format!("{when}: the part stands turned {:?} deg, not {deg}", turned(bench)));
        }
    };
    expect(&bench, 45.0, "driven by PA = 45");
    bench.session.rebuild_everything();
    bench.settle();
    expect(&bench, 45.0, "rebuilt whole");
    bench.set_param("PA", 60.0);
    bench.settle();
    expect(&bench, 60.0, "PA set to 60");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Where the second block stands after the travel of `joint` is driven to 10 mm, as a shift from the origin.
fn driven_ten(bench: &mut Bench, joint: Id<JointRec>, part: Id<ComponentRec>) -> Option<Vec3> {
    let key = ValueKey::Joint(JointValue { joint, slot: JointSlot::Second, role: SlotRole::Drive });
    let _driven = bench.set(key, ValueInput::Literal(10.0));
    bench.settle();
    pose(bench, part).map(|p| p.origin - Point3::ORIGIN)
}

/// A SLIDER SLIDES ALONG THE AXIS CHOSEN FOR IT: two blocks standing together, a slider between their tops. Along Z,
/// the normal of the top, a travel driven 10 lifts the second block 10 off the face; chosen to slide along X, the same
/// travel takes it 10 along the face and keeps it on it, a part running along the face it stands on.
#[test]
fn a_slider_chosen_to_slide_along_x_runs_along_the_face_it_stands_on() {
    let mut bench = Bench::new("slider-along-x");
    let b = blocks(&mut bench, Placement::IDENTITY);
    let top = |node| bench.face_anchor(BodyKey::own(node), bench.face_towards(node, UP));
    let picks =
        Picks { first: connector_on(b.first, top(b.first_node)), second: connector_on(b.second, top(b.second_node)) };
    let joint = laid(&mut bench, JointKind::Slider, picks);
    let mut failures = Vec::new();
    let along_z = driven_ten(&mut bench, joint, b.second);
    if !along_z.is_some_and(|v| (v.z.abs() - 10.0).abs() < 1e-3 && v.x.hypot(v.y) < 1e-3) {
        failures.push(format!("along Z, driven 10, the block stands {along_z:?} off: not 10 off the face"));
    }
    let change = ChangeJoint { joint, change: JointChange::Slide(qymcad_doc::Axis3::X) };
    let changed = bench.outcome(&OpRequest::Assembly(AssemblyOp::ChangeJoint(change)));
    if !matches!(changed, OpOutcome::Done { .. }) {
        failures.push(format!("the slide along X was not taken: {changed:?}"));
    }
    let along_x = driven_ten(&mut bench, joint, b.second);
    if !along_x.is_some_and(|v| v.z.abs() < 1e-3 && (v.x.hypot(v.y) - 10.0).abs() < 1e-3) {
        failures.push(format!("along X, driven 10, the block stands {along_x:?} off: not 10 along the face"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
