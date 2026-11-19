//! AN ASSEMBLY SOLVE FINISHES, NEVER CORRUPTS, AND SOLVES EACH GROUP ALONE. A body started 6 000 mm away and turned
//! 2.9 rad comes home; two joints that cannot both hold are named with the size of the miss and leave the body where it
//! stood; a pose at no number comes out finite in well under a second; a joint on a body the problem lacks is refused;
//! a chain of two sliders driven step by step moves as one, back and forth, and a second solve changes nothing; a
//! hinge through holes of different depth does not travel along its axis; two independent pairs are two groups, a
//! conflict in one leaves the other exact, and a repeated joint is reported in its own group; 800 bodies apart from one
//! joint cost nothing and stay put; a group grounded nowhere gathers round its first body. The rows of every joint are
//! zero exactly where it holds: a driven angle at its angle, a cylinder anywhere along its axis but not across it, a
//! revolute not fooled by its axis turned half about; a problem of grounded bodies has no unknowns.

use qymcad_math::{Angle, Length, Placement, Point3, Vec3};
use qymcad_solver::assembly::{
    Amount, Anchoring, AsmProblem, AsmRefusal, AsmSolution, AsmVerdict, BodyKey, Drive, JointKind, MateKey, SolveStart,
    joint_rows, solve,
};

use crate::fixtures::{Assembly, Both, Ends, anchor, at, poses, request, turn};

/// The two bodies a joint between their origins joins.
#[derive(Clone, Copy)]
struct Joined {
    first: BodyKey,
    second: BodyKey,
}

fn origin_ends(bodies: Joined) -> Ends {
    Ends { first: anchor(bodies.first, Placement::IDENTITY), second: anchor(bodies.second, Placement::IDENTITY) }
}

fn same_bits(both: Both<Placement>) -> bool {
    let Both { one, other } = both;
    let bits = |p: Placement| {
        let x = p.rotation.apply(Vec3 { x: 1.0, y: 0.0, z: 0.0 });
        let y = p.rotation.apply(Vec3 { x: 0.0, y: 1.0, z: 0.0 });
        [p.shift.x, p.shift.y, p.shift.z, x.x, x.y, x.z, y.x, y.y, y.z].map(f64::to_bits)
    };
    bits(one) == bits(other)
}

fn finite(pose: Placement) -> bool {
    let x = pose.rotation.apply(Vec3 { x: 1.0, y: 0.0, z: 0.0 });
    pose.shift.is_finite() && x.is_finite()
}

#[test]
fn a_body_started_far_and_turned_comes_home_and_a_point_lands_on_its_target() {
    let far = Placement {
        rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, 2.9),
        shift: Vec3 { x: 5_000.0, y: -3_000.0, z: 900.0 },
    };
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let body = a.body(far, Anchoring::Free);
    a.joint(JointKind::Rigid, origin_ends(Joined { first: ground, second: body }));
    let solution = solve(&a.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held, "{:?}", solution.groups());
    assert!(poses(&solution)[1].shift.length() < 1e-6, "the body stands at {:?}", poses(&solution)[1].shift);

    let mut b = Assembly::new();
    let ground = b.body(Placement::IDENTITY, Anchoring::Grounded);
    let body = b.body(at(Vec3 { x: 80.0, y: 30.0, z: 15.0 }), Anchoring::Free);
    let target = at(Vec3 { x: 5.0, y: 0.0, z: 0.0 });
    let on_body = Vec3 { x: 0.0, y: 0.0, z: 2.0 };
    b.joint(JointKind::Ball, Ends { first: anchor(ground, target), second: anchor(body, at(on_body)) });
    let landed = poses(&solve(&b.problem, &request(1)))[1].point(Point3::from_vec(on_body));
    let miss = landed.distance(Point3 { x: 5.0, y: 0.0, z: 0.0 });
    assert!(miss < 1e-6, "the anchor landed at {landed:?}, {miss:.3e} off its target");
}

/// A body pulled by two ball joints to (0, 0, 0) and to (100, 0, 0): the group is not held, a joint is named violated
/// by tens of millimetres, and the body stands where it stood.
#[test]
fn two_joints_that_cannot_both_hold_are_named_and_leave_the_body_where_it_stood() {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let start = at(Vec3 { x: 10.0, y: 0.0, z: 0.0 });
    let body = a.body(start, Anchoring::Free);
    a.joint(JointKind::Ball, origin_ends(Joined { first: ground, second: body }));
    let far_target = at(Vec3 { x: 100.0, y: 0.0, z: 0.0 });
    a.joint(JointKind::Ball, Ends { first: anchor(ground, far_target), second: anchor(body, Placement::IDENTITY) });
    let solution = solve(&a.problem, &request(1));
    let group = &solution.groups()[0];
    assert!(matches!(group.verdict, AsmVerdict::NotHeld { .. }), "{:?}", group.verdict);
    let worst = group.violated.iter().map(|v| v.residual).fold(0.0, f64::max);
    assert!(worst > 1.0, "the miss is named with its size, tens of millimetres: {:?}", group.violated);
    assert!(
        same_bits(Both { one: poses(&solution)[1], other: start }),
        "the body left where it stood: {:?}",
        poses(&solution)[1]
    );
}

/// The work of a solve of a body standing at `place`, held by a ball joint to the ground, and the solution.
fn ball_held_at(place: Placement) -> qymcad_math::work::Counted<AsmSolution> {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let body = a.body(place, Anchoring::Free);
    a.joint(JointKind::Ball, origin_ends(Joined { first: ground, second: body }));
    qymcad_math::work::counted(|| solve(&a.problem, &request(1)))
}

/// A body standing at no number, held by a ball joint to the ground: the solve does no more than three times the work
/// of the same body standing a metre off the ground, every pose it gives is finite, and its report says it started
/// from a guess, as it says of one at a finite pose that it started from where it stood.
#[test]
fn a_pose_at_no_number_comes_out_finite_and_with_no_steps_for_nothing() {
    let mut failures = Vec::new();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let qymcad_math::work::Counted { answer: solution, work } = ball_held_at(at(Vec3 { x: bad, y: bad, z: bad }));
        let finite_start = ball_held_at(at(Vec3 { x: 1000.0, y: 0.0, z: 0.0 })).work;
        let grown = work.grown_past(finite_start, 3);
        if !grown.is_empty() {
            failures.push(format!("{bad}: the solve against one from a metre off: {grown:?}"));
        }
        if !poses(&solution).iter().all(|p| finite(*p)) {
            failures.push(format!("{bad}: a pose at no number left the solve: {:?}", poses(&solution)));
        }
        if let AsmVerdict::NotHeld { residual } = solution.groups()[0].verdict
            && !residual.is_finite()
        {
            failures.push(format!("{bad}: the residual is {residual}"));
        }
        if solution.groups()[0].start != SolveStart::Guessed {
            failures.push(format!("{bad}: the report does not say the solve started from a guess"));
        }
    }
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let body = a.body(at(Vec3 { x: 3.0, y: 0.0, z: 0.0 }), Anchoring::Free);
    a.joint(JointKind::Ball, origin_ends(Joined { first: ground, second: body }));
    let stood = solve(&a.problem, &request(1)).groups()[0].start;
    if stood != SolveStart::AsStood {
        failures.push(format!("a body at a finite pose: the solve is said to start {stood:?}"));
    }
    assert!(failures.is_empty(), "a pose at no number:\n  {}", failures.join("\n  "));
}

#[test]
fn a_joint_on_a_body_the_problem_lacks_is_refused_before_solving() {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let ghost = BodyKey { raw: 404 };
    let mate = a.joint(JointKind::Ball, origin_ends(Joined { first: ground, second: ghost }));
    let solution = solve(&a.problem, &request(1));
    assert!(
        solution.refusals().contains(&AsmRefusal::UnknownBody { mate, body: ghost }),
        "a broken reference is skipped silently: {:?}",
        solution.refusals()
    );
}

/// Three bodies in a chain: A grounded, A to B a slider along X, B to C a slider along Z.
struct Chain {
    problem: AsmProblem,
    across: MateKey,
}

fn chain() -> Chain {
    let mut a = Assembly::new();
    let base = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let middle = a.body(Placement::IDENTITY, Anchoring::Free);
    let top = a.body(Placement::IDENTITY, Anchoring::Free);
    let along_x =
        Placement { rotation: turn(Vec3 { x: 0.0, y: 1.0, z: 0.0 }, core::f64::consts::FRAC_PI_2), shift: Vec3::ZERO };
    let across = a.joint(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends { first: anchor(base, along_x), second: anchor(middle, along_x) },
    );
    a.joint(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        origin_ends(Joined { first: middle, second: top }),
    );
    Chain { problem: a.problem, across }
}

fn drive_across(chain: &mut Chain, mm: f64) {
    let place = chain.problem.mates.iter().position(|m| m.key == chain.across).expect("the joint across");
    chain.problem.mates[place].drive = Drive { second: Some(Amount::Travel(Length::mm(mm))), ..Drive::default() };
}

/// The chain driven 7.5 mm a step out to 60 and back to 0, each solve from where the last left it: the top body has
/// no freedom across, so it stands over the middle one after every step. Reported behaviour: the third part trailed
/// the second and caught up over later frames.
#[test]
fn a_chain_of_two_sliders_moves_as_one_every_step_and_back() {
    let mut chain = chain();
    let mut failures = Vec::new();
    let out: Vec<f64> = (1..=8_u32).map(|k| 7.5 * f64::from(k)).collect();
    for want in out.iter().copied().chain([45.0, 30.0, 15.0, 0.0]) {
        drive_across(&mut chain, want);
        let solution = solve(&chain.problem, &request(1));
        let stood = poses(&solution);
        if (stood[1].shift.x - want).abs() > 1e-3 {
            failures.push(format!("driven to {want}: the middle body at {:?}", stood[1].shift));
        }
        let lag = Vec3 { x: stood[2].shift.x - stood[1].shift.x, y: stood[2].shift.y - stood[1].shift.y, z: 0.0 };
        let lag = lag.length();
        if lag > 1e-3 {
            failures.push(format!("driven to {want}: the top body trails by {lag:.4} mm"));
        }
        for (body, pose) in chain.problem.bodies.iter_mut().zip(&stood) {
            body.pose = *pose;
        }
    }
    assert!(failures.is_empty(), "the chain comes apart:\n  {}", failures.join("\n  "));
}

#[test]
fn a_second_solve_of_a_driven_chain_changes_nothing() {
    let mut chain = chain();
    drive_across(&mut chain, 60.0);
    let first = poses(&solve(&chain.problem, &request(1)));
    for (body, pose) in chain.problem.bodies.iter_mut().zip(&first) {
        body.pose = *pose;
    }
    let second = poses(&solve(&chain.problem, &request(1)));
    for k in 1..3 {
        let moved = (second[k].shift - first[k].shift).length();
        assert!(moved < 1e-6, "a repeated solve moved body {k} by {moved:.3e}");
    }
}

/// A cylindrical joint between anchors at the middles of a 10 mm and a 140 mm hole, 65 mm apart along the axis, and a
/// body started 37, -12, 5 off: the anchors come onto one axis exactly, nothing pulls the body along it, and two
/// freedoms are left. A second joint saying the same leaves the answer finite and the freedom reported.
#[test]
fn a_hinge_through_holes_of_different_depth_does_not_travel_along_its_axis() {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let body = a.body(Placement::IDENTITY, Anchoring::Free);
    let short_hole = at(Vec3 { x: 0.0, y: 0.0, z: 5.0 });
    let long_hole = Vec3 { x: 0.0, y: 0.0, z: 70.0 };
    let ends = Ends { first: anchor(ground, short_hole), second: anchor(body, at(long_hole)) };
    a.joint(JointKind::Cylindrical, ends);
    let solution = solve(&a.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held);
    let along = poses(&solution)[1].shift.z;
    assert!(along.abs() < 1e-3, "the body went {along} along the axis");
    assert_eq!(solution.groups()[0].freedom, 2, "the travel along the axis and the turn about it");

    a.problem.bodies[1].pose = at(Vec3 { x: 37.0, y: -12.0, z: 5.0 });
    let off = solve(&a.problem, &request(1));
    let anchor_at = poses(&off)[1].point(Point3::from_vec(long_hole));
    assert!(anchor_at.x.abs() < 1e-6 && anchor_at.y.abs() < 1e-6, "the anchor is off the axis: {anchor_at:?}");

    a.joint(JointKind::Cylindrical, ends);
    let twice = solve(&a.problem, &request(1));
    assert!(poses(&twice).iter().all(|p| finite(*p)), "a repeated joint spoilt the poses");
    assert!(twice.groups()[0].freedom > 0, "an underdefined problem reports its freedom");
}

/// Two pairs, each a grounded body and a body on a ball joint, with nothing between the pairs.
struct TwoPairs {
    assembly: Assembly,
    bodies: [BodyKey; 4],
}

fn two_pairs() -> TwoPairs {
    let mut assembly = Assembly::new();
    let bodies = [
        assembly.body(Placement::IDENTITY, Anchoring::Grounded),
        assembly.body(at(Vec3 { x: 50.0, y: 0.0, z: 0.0 }), Anchoring::Free),
        assembly.body(at(Vec3 { x: 0.0, y: 100.0, z: 0.0 }), Anchoring::Grounded),
        assembly.body(at(Vec3 { x: 50.0, y: 100.0, z: 0.0 }), Anchoring::Free),
    ];
    TwoPairs { assembly, bodies }
}

#[test]
fn independent_pairs_are_two_groups_and_a_conflict_in_one_leaves_the_other_exact() {
    let TwoPairs { mut assembly, bodies } = two_pairs();
    assembly.joint(JointKind::Ball, origin_ends(Joined { first: bodies[0], second: bodies[1] }));
    assembly.joint(JointKind::Ball, origin_ends(Joined { first: bodies[2], second: bodies[3] }));
    let solution = solve(&assembly.problem, &request(1));
    assert_eq!(solution.groups().len(), 2, "two unconnected pairs: {:?}", solution.groups());
    let at_rest = poses(&solution);
    assert!(at_rest[1].shift.length() < 1e-6, "the first pair: {:?}", at_rest[1].shift);
    assert!((at_rest[3].shift - Vec3 { x: 0.0, y: 100.0, z: 0.0 }).length() < 1e-6, "the second pair");

    let TwoPairs { mut assembly, bodies } = two_pairs();
    assembly.joint(JointKind::Ball, origin_ends(Joined { first: bodies[0], second: bodies[1] }));
    let pulled_away = at(Vec3 { x: 200.0, y: 0.0, z: 0.0 });
    let ends = Ends { first: anchor(bodies[0], pulled_away), second: anchor(bodies[1], Placement::IDENTITY) };
    assembly.joint(JointKind::Ball, ends);
    assembly.joint(JointKind::Ball, origin_ends(Joined { first: bodies[2], second: bodies[3] }));
    let solution = solve(&assembly.problem, &request(1));
    assert!(matches!(solution.groups()[0].verdict, AsmVerdict::NotHeld { .. }), "the conflict is visible");
    let healthy = poses(&solution)[3].shift - Vec3 { x: 0.0, y: 100.0, z: 0.0 };
    assert!(healthy.length() < 1e-6, "the healthy group is spoilt by the conflict next door: {healthy:?}");
}

#[test]
fn a_repeated_joint_is_named_in_its_own_group() {
    let TwoPairs { mut assembly, bodies } = two_pairs();
    assembly.joint(JointKind::Ball, origin_ends(Joined { first: bodies[0], second: bodies[1] }));
    let second = assembly.joint(JointKind::Ball, origin_ends(Joined { first: bodies[2], second: bodies[3] }));
    let repeated = assembly.joint(JointKind::Ball, origin_ends(Joined { first: bodies[2], second: bodies[3] }));
    let solution = solve(&assembly.problem, &request(1));
    let own = solution.groups().iter().find(|g| g.bodies.contains(&bodies[3])).expect("the group of the second pair");
    assert_eq!(own.verdict, AsmVerdict::Held, "a repeated joint is no reason not to hold");
    assert!(!own.redundant.is_empty(), "the repeated joint is not named");
    assert!(own.redundant.iter().all(|k| *k == second || *k == repeated), "named {:?}", own.redundant);
    let other = solution.groups().iter().find(|g| g.bodies.contains(&bodies[1])).expect("the group of the first pair");
    assert!(other.redundant.is_empty(), "the first group names {:?}", other.redundant);
}

/// A body held to the ground by a rigid joint, `apart` bodies standing free beside them: the work of the solve, and
/// the solution.
fn rigid_among(apart: u32) -> qymcad_math::work::Counted<AsmSolution> {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let body = a.body(at(Vec3 { x: 80.0, y: 30.0, z: 15.0 }), Anchoring::Free);
    for k in 0..apart {
        a.body(at(Vec3 { x: f64::from(k), y: 0.0, z: 0.0 }), Anchoring::Free);
    }
    a.joint(JointKind::Rigid, origin_ends(Joined { first: ground, second: body }));
    qymcad_math::work::counted(|| solve(&a.problem, &request(1)))
}

/// 800 bodies standing apart from the one rigid joint of the problem: the solve takes the two bodies of the joint
/// alone, for no more than three times the work of the two alone, and a body outside it stays exactly where it stands.
#[test]
fn hundreds_of_bodies_apart_from_one_joint_cost_nothing_and_stay_put() {
    let qymcad_math::work::Counted { answer: solution, work } = rigid_among(800);
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held);
    let grown = work.grown_past(rigid_among(0).work, 3);
    assert!(grown.is_empty(), "802 bodies and one joint against 2: {grown:?}");
    assert!(
        same_bits(Both { one: poses(&solution)[500], other: at(Vec3 { x: 498.0, y: 0.0, z: 0.0 }) }),
        "a body outside moved"
    );
}

#[test]
fn a_group_grounded_nowhere_gathers_round_its_first_body() {
    let mut a = Assembly::new();
    let first = a.body(at(Vec3 { x: 10.0, y: 20.0, z: 30.0 }), Anchoring::Free);
    let second = a.body(at(Vec3 { x: -99.0, y: 0.0, z: 0.0 }), Anchoring::Free);
    let _lone = a.body(at(Vec3 { x: 77.0, y: -3.0, z: 9.0 }), Anchoring::Free);
    a.joint(JointKind::Ball, origin_ends(Joined { first, second }));
    let solution = solve(&a.problem, &request(1));
    assert_eq!(solution.groups()[0].verdict, AsmVerdict::Held);
    let at_rest = poses(&solution);
    let gathered = Vec3 { x: 10.0, y: 20.0, z: 30.0 };
    assert!((at_rest[0].shift - gathered).length() < 1e-9, "the first body moved: {:?}", at_rest[0].shift);
    assert!((at_rest[1].shift - gathered).length() < 1e-6, "the second did not come: {:?}", at_rest[1].shift);
    assert!(
        same_bits(Both { one: at_rest[2], other: at(Vec3 { x: 77.0, y: -3.0, z: 9.0 }) }),
        "a body with no joint moved"
    );
}

/// The largest row of the joints of `problem` where its bodies stand.
fn worst_row(problem: &AsmProblem) -> f64 {
    joint_rows(problem).values.iter().map(|v| v.abs()).fold(0.0, f64::max)
}

/// A joint of `kind` between two origins, the moving body at `pose`.
fn rows_at(kind: JointKind, drive: Drive, pose: Placement) -> f64 {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let body = a.body(pose, Anchoring::Free);
    a.joint_driven(kind, origin_ends(Joined { first: ground, second: body }), drive);
    worst_row(&a.problem)
}

/// Whether a joint holds where its body stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    Yes,
    No,
}

/// A joint, where its body stands, and whether it holds there.
struct RowCase {
    what: &'static str,
    kind: JointKind,
    drive: Drive,
    pose: Placement,
    holds: Holds,
}

fn row_cases() -> Vec<RowCase> {
    let z = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let thirty = Drive { first: Some(Amount::Turn(Angle::degrees(30.0))), ..Drive::default() };
    let turned = Placement { rotation: turn(z, 30.0_f64.to_radians()), shift: Vec3::ZERO };
    let flipped =
        Placement { rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, core::f64::consts::PI), shift: Vec3::ZERO };
    let free = Drive::default();
    vec![
        RowCase {
            what: "revolute at its 30 deg",
            kind: JointKind::Revolute,
            drive: thirty,
            pose: turned,
            holds: Holds::Yes,
        },
        RowCase {
            what: "revolute driven 30 deg standing at 0",
            kind: JointKind::Revolute,
            drive: thirty,
            pose: Placement::IDENTITY,
            holds: Holds::No,
        },
        RowCase {
            what: "cylinder 100 along its axis",
            kind: JointKind::Cylindrical,
            drive: free,
            pose: at(z * 100.0),
            holds: Holds::Yes,
        },
        RowCase {
            what: "cylinder 1 across its axis",
            kind: JointKind::Cylindrical,
            drive: free,
            pose: at(Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
            holds: Holds::No,
        },
        RowCase {
            what: "revolute with its axis turned half about",
            kind: JointKind::Revolute,
            drive: free,
            pose: flipped,
            holds: Holds::No,
        },
        RowCase {
            what: "ball turned half about",
            kind: JointKind::Ball,
            drive: free,
            pose: flipped,
            holds: Holds::Yes,
        },
    ]
}

/// The rows of a joint read nought exactly where it holds and not where it does not: a revolute driven 30 deg at 30
/// and at 0; a cylinder moved 100 mm along its axis and 1 mm across; a revolute with its body turned half about X
/// (an axis read by its line alone would take that for held); and a problem of grounded bodies has no unknowns.
#[test]
fn the_rows_of_a_joint_are_nought_exactly_where_it_holds() {
    let mut failures = Vec::new();
    for case in row_cases() {
        let rows = rows_at(case.kind, case.drive, case.pose);
        let read = if rows < 1e-9 { Holds::Yes } else { Holds::No };
        if read != case.holds {
            failures.push(format!("{}: the rows read {rows:.3e}", case.what));
        }
    }
    let mut grounded = Assembly::new();
    let one = grounded.body(Placement::IDENTITY, Anchoring::Grounded);
    let other = grounded.body(at(Vec3 { x: 5.0, y: 0.0, z: 0.0 }), Anchoring::Grounded);
    grounded.joint(JointKind::Rigid, origin_ends(Joined { first: one, second: other }));
    let rows = joint_rows(&grounded.problem);
    assert!(rows.unknowns.is_empty(), "grounded bodies have unknowns: {:?}", rows.unknowns);
    assert!(failures.is_empty(), "the rows of the joints:\n  {}", failures.join("\n  "));
}
