//! The verdicts of a group and the motions the solver chooses: a joint between two grounded bodies that do not meet is
//! not held, whatever the count of unknowns (reported behaviour: such a joint was silently taken as held); the lead of
//! the pointer is no row, so it is never redundant nor violated, and a body asked to move is moved or told why; a
//! cylinder standing on a plane, or hanging under it, lies down without help; free motions keep where a body stood;
//! the same document gives the same bits every time and on any thread count.

use qymcad_math::{Length, Placement, Point3, Vec3};
use qymcad_solver::assembly::{
    Anchoring, AsmBody, AsmProblem, AsmRequest, AsmResult, AsmVerdict, BodyKey, Contact, JointKind, Pull, PullOutcome,
    Tangency, joint_rows, solve,
};

use crate::fixtures::{Assembly, Ends, anchor, at, far, freedom, poses, request, turn};

#[test]
fn a_joint_between_two_grounded_bodies_that_do_not_meet_is_not_held() {
    let mut a = Assembly::new();
    let one = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let other = a.body(at(Vec3 { x: 50.0, y: 0.0, z: 0.0 }), Anchoring::Grounded);
    a.joint(
        JointKind::Rigid,
        Ends { first: anchor(one, Placement::IDENTITY), second: anchor(other, Placement::IDENTITY) },
    );
    let solution = solve(&a.problem, &request(1));
    let group = &solution.groups()[0];
    assert!(matches!(group.verdict, AsmVerdict::NotHeld { residual } if residual > 49.0), "{:?}", group.verdict);
    assert_eq!(group.freedom, 0, "no unknowns");
    assert!(matches!(solution.result(), AsmResult::Partly { .. }));

    let mut met = Assembly::new();
    let one = met.body(Placement::IDENTITY, Anchoring::Grounded);
    let other = met.body(at(Vec3 { x: 50.0, y: 0.0, z: 0.0 }), Anchoring::Grounded);
    met.joint(
        JointKind::Rigid,
        Ends { first: anchor(one, at(Vec3 { x: 50.0, y: 0.0, z: 0.0 })), second: anchor(other, Placement::IDENTITY) },
    );
    assert_eq!(solve(&met.problem, &request(1)).groups()[0].verdict, AsmVerdict::Held, "anchors that meet hold");
}

/// A door on a hinge about world Z through the origin.
struct Hinge {
    problem: AsmProblem,
    door: BodyKey,
}

fn hinge() -> Hinge {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let door = a.body(Placement::IDENTITY, Anchoring::Free);
    a.joint(
        JointKind::Revolute,
        Ends { first: anchor(ground, Placement::IDENTITY), second: anchor(door, Placement::IDENTITY) },
    );
    Hinge { problem: a.problem, door }
}

#[test]
fn the_pull_of_the_pointer_is_never_redundant_nor_violated() {
    let Hinge { problem, door } = hinge();
    let pull = Pull { body: door, grip: Point3 { x: 100.0, y: 0.0, z: 0.0 }, to: Point3 { x: 0.0, y: 100.0, z: 0.0 } };
    let solution = solve(&problem, &AsmRequest { pull: Some(pull), ..request(1) });
    let group = &solution.groups()[0];
    assert_eq!(group.verdict, AsmVerdict::Held);
    assert!(group.redundant.is_empty(), "redundant: {:?}", group.redundant);
    assert!(group.violated.is_empty(), "violated: {:?}", group.violated);
    assert_eq!(solution.pull(), Some(PullOutcome::Moved));
    let door_pose = poses(&solution)[1];
    let grip = door_pose.point(pull.grip);
    assert!(grip.y > 50.0, "the door turned towards the pointer: {grip:?}");
    assert!(door_pose.shift.length() < 1e-6, "the hinge holds the door's origin: {:?}", door_pose.shift);
}

#[test]
fn every_body_asked_to_move_is_moved_or_told_why() {
    let mut problem = hinge().problem;
    let ground = problem.bodies[0].key;
    let loose_key = BodyKey { raw: 7 };
    problem.bodies.push(AsmBody { key: loose_key, pose: Placement::IDENTITY, anchoring: Anchoring::Free });
    let ask = |body| AsmRequest {
        pull: Some(Pull { body, grip: Point3 { x: 0.0, y: 0.0, z: 0.0 }, to: Point3 { x: 5.0, y: 5.0, z: 5.0 } }),
        ..request(1)
    };
    assert_eq!(solve(&problem, &ask(ground)).pull(), Some(PullOutcome::Grounded));
    assert_eq!(solve(&problem, &ask(BodyKey { raw: 404 })).pull(), Some(PullOutcome::UnknownBody));
    let loose = solve(&problem, &ask(loose_key));
    assert_eq!(loose.pull(), Some(PullOutcome::Moved));
    assert!(
        (poses(&loose)[2].shift - Vec3 { x: 5.0, y: 5.0, z: 5.0 }).length() < 1e-12,
        "a body in no joint follows whole"
    );
}

#[test]
fn a_cylinder_standing_on_a_plane_or_hanging_under_it_lies_down() {
    for start in [0.0, core::f64::consts::PI] {
        let mut a = Assembly::new();
        let floor = a.body(Placement::IDENTITY, Anchoring::Grounded);
        let pose = Placement {
            rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, start),
            shift: Vec3 { x: 3.0, y: 4.0, z: 20.0 },
        };
        let roller = a.body(pose, Anchoring::Free);
        let kind = JointKind::Tangent(Tangency { contact: Contact::CylinderOnPlane, distance: Length::mm(5.0) });
        a.joint(kind, Ends { first: anchor(floor, Placement::IDENTITY), second: anchor(roller, Placement::IDENTITY) });
        let rows = joint_rows(&a.problem);
        let angle_row_moves = rows.jacobian.entries().iter().any(|e| e.row == 0 && e.value.abs() > 0.5);
        assert!(angle_row_moves, "the angle row has a slope at {start} rad");
        let solution = solve(&a.problem, &request(1));
        assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "from {start} rad: {:?}", solution.groups());
        let axis = poses(&solution)[1].rotation.apply(Vec3 { x: 0.0, y: 0.0, z: 1.0 });
        assert!(axis.z.abs() < 1e-6, "the axis lies flat: {axis:?}");
    }
}

#[test]
fn a_joint_keeps_where_the_body_stood_along_what_it_leaves_free() {
    let cases = [
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        JointKind::Cylindrical,
        JointKind::Planar,
        JointKind::Parallel,
    ];
    for kind in cases {
        let mut a = Assembly::new();
        let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
        let moving = a.body(far(), Anchoring::Free);
        a.joint(kind, Ends { first: anchor(ground, Placement::IDENTITY), second: anchor(moving, Placement::IDENTITY) });
        let solution = solve(&a.problem, &request(1));
        assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{kind:?}");
        let got = poses(&solution)[1].shift;
        let want = far().shift;
        let kept = |g: f64, w: f64| (g - w).abs() < 1e-3;
        let ok = match kind {
            JointKind::Slider(_) | JointKind::Cylindrical => kept(got.z, want.z),
            JointKind::Planar => kept(got.x, want.x) && kept(got.y, want.y),
            JointKind::Parallel => kept(got.x, want.x) && kept(got.y, want.y) && kept(got.z, want.z),
            JointKind::Rigid | JointKind::Revolute | JointKind::Ball | JointKind::PinSlot | JointKind::Tangent(_) => {
                true
            }
        };
        assert!(ok, "{kind:?}: the body moved along a free motion from {want:?} to {got:?}");
    }
}

#[test]
fn the_same_document_gives_the_same_bits_every_time_and_on_any_thread_count() {
    let mut a = Assembly::new();
    for k in 0..300_u32 {
        let x = f64::from(k) * 10.0;
        let ground = a.body(at(Vec3 { x, y: 0.0, z: 0.0 }), Anchoring::Grounded);
        let pose =
            Placement { rotation: turn(Vec3 { x: 1.0, y: 1.0, z: 0.0 }, 0.2), shift: Vec3 { x, y: 3.0, z: 4.0 } };
        let arm = a.body(pose, Anchoring::Free);
        a.joint(
            JointKind::Revolute,
            Ends { first: anchor(ground, Placement::IDENTITY), second: anchor(arm, Placement::IDENTITY) },
        );
    }
    let one = solve(&a.problem, &request(1));
    assert_eq!(one, solve(&a.problem, &request(1)), "two solves differ");
    for threads in [2, 4] {
        let many = solve(&a.problem, &request(threads));
        assert_eq!(one, many, "{threads} threads differ from one");
    }
}

/// THE FREEDOM OF A BODY IN A SET ATTACHED TO NOTHING is 6: the set moves as a whole, whatever its joints hold between
/// its bodies, as the released program counted it ("a floating set is constrained by nothing"); the same joints with
/// one body grounded leave the other the freedom of the joint. Reported behaviour: two parts joined by a hinge and
/// grounded nowhere read 0 and 1 freedoms.
#[test]
fn a_body_of_a_set_attached_to_nothing_has_six_freedoms() {
    let mut failures = Vec::new();
    for kind in [
        JointKind::Rigid,
        JointKind::Revolute,
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        JointKind::Planar,
    ] {
        for grounded in [false, true] {
            let mut a = Assembly::new();
            let first_anchoring = if grounded { Anchoring::Grounded } else { Anchoring::Free };
            let one = a.body(Placement::IDENTITY, first_anchoring);
            let other = a.body(far(), Anchoring::Free);
            let third = a.body(at(Vec3 { x: 0.0, y: 60.0, z: 0.0 }), Anchoring::Free);
            let ends = |first, second| Ends {
                first: anchor(first, Placement::IDENTITY),
                second: anchor(second, Placement::IDENTITY),
            };
            a.joint(kind, ends(one, other));
            a.joint(JointKind::Rigid, ends(other, third));
            let want = |body| match (grounded, body == one) {
                (false, _) => 6,
                (true, true) => 0,
                (true, false) => u32::from(kind.free_dof()),
            };
            for body in [one, other, third] {
                let got = freedom(&a.problem, body);
                if got != want(body) {
                    failures
                        .push(format!("{kind:?}, grounded {grounded}: body {body:?} reads {got}, want {}", want(body)));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
