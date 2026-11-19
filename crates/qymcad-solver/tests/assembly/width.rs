//! The width mate: a tab between two walls 40 mm apart comes to stand midway, the mate holds, it takes one freedom
//! and leaves the slide and the turn in the mid-plane where the body stood; walls that move come round a grounded
//! tab the same way; a width mate on one body or on a body the problem lacks is refused.

use core::f64::consts::PI;

use qymcad_math::{Placement, Vec3};
use qymcad_solver::assembly::{Anchor, Anchoring, AsmProblem, AsmRefusal, AsmVerdict, BodyKey, WidthMate, solve};

use crate::fixtures::{Assembly, Walls, anchor, at, far, freedom, poses, request, turn};

/// The second wall 40 mm up the first wall's Z, facing it.
fn facing_wall() -> Placement {
    Placement { rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, PI), shift: Vec3 { x: 0.0, y: 0.0, z: 40.0 } }
}

/// How far the tab of `width` stands from the middle of its walls along the first wall's normal, the bodies at
/// `poses` in the order of `problem`.
fn off_centre(problem: &AsmProblem, width: &WidthMate, poses: &[Placement]) -> f64 {
    let world = |a: &Anchor| {
        let place = problem.bodies.iter().position(|b| b.key == a.body).unwrap();
        a.local.then(poses[place])
    };
    let (one, other, tab) = (world(&width.first_wall), world(&width.second_wall), world(&width.tab));
    let normal = one.rotation.apply(Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    normal.dot(tab.shift - (one.shift + other.shift) * 0.5)
}

/// One arrangement of walls and tab and the body whose freedom is counted.
struct Row {
    what: &'static str,
    problem: AsmProblem,
    moving: BodyKey,
}

fn rows() -> Vec<Row> {
    let mut channel = Assembly::new();
    let walls = channel.body(Placement::IDENTITY, Anchoring::Grounded);
    let tab = channel.body(far(), Anchoring::Free);
    channel.width(&Walls {
        first_wall: anchor(walls, Placement::IDENTITY),
        second_wall: anchor(walls, facing_wall()),
        tab: anchor(tab, Placement::IDENTITY),
    });
    let mut around = Assembly::new();
    let walls_pose =
        Placement { rotation: turn(Vec3 { x: 1.0, y: 1.0, z: 0.0 }, 0.4), ..at(Vec3 { x: 5.0, y: 0.0, z: 100.0 }) };
    let walls = around.body(walls_pose, Anchoring::Free);
    let tab = around.body(Placement::IDENTITY, Anchoring::Grounded);
    around.width(&Walls {
        first_wall: anchor(walls, Placement::IDENTITY),
        second_wall: anchor(walls, facing_wall()),
        tab: anchor(tab, at(Vec3 { x: 3.0, y: -2.0, z: 1.0 })),
    });
    vec![
        Row { what: "a tab between grounded walls", problem: channel.problem, moving: tab },
        Row { what: "free walls round a grounded tab", problem: around.problem, moving: walls },
    ]
}

#[test]
fn a_width_mate_centres_its_tab_holds_and_takes_one_freedom() {
    let mut failures = Vec::new();
    for row in rows() {
        let solution = solve(&row.problem, &request(1));
        let solved = poses(&solution);
        let group = &solution.groups()[0];
        if group.verdict != AsmVerdict::Held {
            failures.push(format!("{}: {:?}", row.what, group.verdict));
        }
        let off = off_centre(&row.problem, &row.problem.widths[0], &solved);
        if off.abs() > 1e-6 {
            failures.push(format!("{}: the tab stands {off} mm off the middle", row.what));
        }
        if group.freedom != 5 {
            failures.push(format!("{}: freedom {} in the group, want 5", row.what, group.freedom));
        }
        let own = freedom(&row.problem, row.moving);
        if own != 5 {
            failures.push(format!("{}: freedom {own} of the moving body, want 5", row.what));
        }
        if !solution.refusals().is_empty() {
            failures.push(format!("{}: refused {:?}", row.what, solution.refusals()));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");

    let channel = &rows()[0];
    let tab = poses(&solve(&channel.problem, &request(1)))[1];
    assert!((tab.shift.z - 20.0).abs() < 1e-6, "midway between 0 and 40: {:?}", tab.shift);
    let kept = |got: f64, want: f64| (got - want).abs() < 1e-3;
    assert!(
        kept(tab.shift.x, far().shift.x) && kept(tab.shift.y, far().shift.y),
        "the slide in the mid-plane keeps where the tab stood: {:?}",
        tab.shift
    );
}

#[test]
fn a_width_mate_on_one_body_or_on_a_body_not_in_the_problem_is_refused() {
    let mut one = Assembly::new();
    let body = one.body(Placement::IDENTITY, Anchoring::Free);
    let alone = one.width(&Walls {
        first_wall: anchor(body, Placement::IDENTITY),
        second_wall: anchor(body, facing_wall()),
        tab: anchor(body, at(Vec3 { x: 0.0, y: 0.0, z: 20.0 })),
    });
    assert_eq!(solve(&one.problem, &request(1)).refusals(), &[AsmRefusal::OneBody { mate: alone }]);

    let mut lacking = Assembly::new();
    let walls = lacking.body(Placement::IDENTITY, Anchoring::Grounded);
    let missing = BodyKey { raw: 404 };
    let loose = lacking.width(&Walls {
        first_wall: anchor(walls, Placement::IDENTITY),
        second_wall: anchor(walls, facing_wall()),
        tab: anchor(missing, Placement::IDENTITY),
    });
    assert_eq!(
        solve(&lacking.problem, &request(1)).refusals(),
        &[AsmRefusal::UnknownBody { mate: loose, body: missing }]
    );
}
