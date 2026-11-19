//! The analytic rows of every joint kind, of the width mate (walls on one body and on two) and of relations against
//! central differences of their own values, the bodies moved by the motions the solve steps by (a turn about world
//! axes through the body's origin).

use qymcad_math::linalg::Place;
use qymcad_math::{Angle, Length, Placement, Rotation3, Unit3, Vec3};
use qymcad_solver::assembly::{
    Amount, Anchoring, AsmProblem, BodyUnknown, JointKind, Motion, Relation, SlotIndex, SlotRef, joint_rows,
};

use crate::fixtures::{Assembly, Ends, Walls, anchor, far, turn};
use crate::kind_anchor_slot_matrix::kinds;

const STEP: f64 = 1e-6;

fn moved(problem: &AsmProblem, unknown: BodyUnknown, by: f64) -> AsmProblem {
    let mut out = problem.clone();
    for body in out.bodies.iter_mut().filter(|b| b.key == unknown.body) {
        let shift = |v: Vec3| Placement { shift: body.pose.shift + v * by, ..body.pose };
        let spin = |axis: Unit3| Placement {
            rotation: Rotation3::about(axis, Angle::radians(by)).after(body.pose.rotation),
            ..body.pose
        };
        body.pose = match unknown.motion {
            Motion::ShiftX => shift(Unit3::X.get()),
            Motion::ShiftY => shift(Unit3::Y.get()),
            Motion::ShiftZ => shift(Unit3::Z.get()),
            Motion::TurnX => spin(Unit3::X),
            Motion::TurnY => spin(Unit3::Y),
            Motion::TurnZ => spin(Unit3::Z),
        };
    }
    out
}

fn problems() -> Vec<AsmProblem> {
    let first_local =
        Placement { rotation: turn(Vec3 { x: 1.0, y: 0.0, z: 0.0 }, 0.3), shift: Vec3 { x: 1.0, y: 2.0, z: 3.0 } };
    let second_local =
        Placement { rotation: turn(Vec3 { x: 0.0, y: 1.0, z: 0.0 }, -0.4), shift: Vec3 { x: -2.0, y: 0.5, z: 1.0 } };
    let mut out = Vec::new();
    for kind in kinds() {
        let mut a = Assembly::new();
        let one = a.body(
            Placement { rotation: turn(Vec3 { x: 0.0, y: 0.0, z: 1.0 }, 0.7), shift: Vec3 { x: 4.0, y: -1.0, z: 2.0 } },
            Anchoring::Free,
        );
        let other = a.body(far(), Anchoring::Free);
        a.joint(kind, Ends { first: anchor(one, first_local), second: anchor(other, second_local) });
        out.push(a.problem);
    }
    let third_local =
        Placement { rotation: turn(Vec3 { x: 1.0, y: -1.0, z: 2.0 }, 0.9), shift: Vec3 { x: 0.5, y: -3.0, z: 7.0 } };
    let mut walls_apart = Assembly::new();
    let one = walls_apart.body(far(), Anchoring::Free);
    let other = walls_apart.body(
        Placement { rotation: turn(Vec3 { x: 2.0, y: 0.0, z: 1.0 }, -0.6), shift: Vec3 { x: -8.0, y: 5.0, z: 11.0 } },
        Anchoring::Free,
    );
    let tab = walls_apart.body(
        Placement { rotation: turn(Vec3 { x: 0.0, y: 1.0, z: 1.0 }, 0.5), shift: Vec3 { x: 2.0, y: 9.0, z: -4.0 } },
        Anchoring::Free,
    );
    walls_apart.width(&Walls {
        first_wall: anchor(one, first_local),
        second_wall: anchor(other, second_local),
        tab: anchor(tab, third_local),
    });
    out.push(walls_apart.problem);
    let mut channel = Assembly::new();
    let walls = channel.body(far(), Anchoring::Free);
    let tab = channel.body(
        Placement { rotation: turn(Vec3 { x: 0.0, y: 1.0, z: 1.0 }, 0.5), shift: Vec3 { x: 2.0, y: 9.0, z: -4.0 } },
        Anchoring::Free,
    );
    channel.width(&Walls {
        first_wall: anchor(walls, first_local),
        second_wall: anchor(walls, second_local),
        tab: anchor(tab, third_local),
    });
    out.push(channel.problem);
    let mut gears = Assembly::new();
    let ground = gears.body(Placement::IDENTITY, Anchoring::Grounded);
    let wheel =
        gears.body(Placement { rotation: turn(Vec3 { x: 0.0, y: 0.0, z: 1.0 }, 0.4), ..far() }, Anchoring::Free);
    let rack = gears.body(
        Placement { rotation: turn(Vec3 { x: 1.0, y: 1.0, z: 1.0 }, 0.2), shift: Vec3 { x: 3.0, y: 7.0, z: -2.0 } },
        Anchoring::Free,
    );
    let turning = gears
        .joint(JointKind::Revolute, Ends { first: anchor(ground, first_local), second: anchor(wheel, second_local) });
    let sliding = gears.joint(
        JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z),
        Ends { first: anchor(ground, second_local), second: anchor(rack, first_local) },
    );
    gears.problem.relations.push(Relation {
        key: qymcad_solver::assembly::MateKey { raw: 1 },
        driver: SlotRef { mate: turning, slot: SlotIndex::First },
        driven: SlotRef { mate: sliding, slot: SlotIndex::Second },
        ratio: 0.5,
        phase: Amount::Travel(Length::mm(1.0)),
    });
    out.push(gears.problem);
    out
}

#[test]
fn every_joint_row_has_the_derivatives_of_its_values() {
    let mut failures = Vec::new();
    for (n, problem) in problems().iter().enumerate() {
        let rows = joint_rows(problem);
        let dense = rows.jacobian.to_dense();
        assert!(!rows.values.is_empty(), "problem {n} has no rows");
        for (column, unknown) in rows.unknowns.iter().enumerate() {
            let up = joint_rows(&moved(problem, *unknown, STEP)).values;
            let down = joint_rows(&moved(problem, *unknown, -STEP)).values;
            for (row, (u, d)) in up.iter().zip(&down).enumerate() {
                let numeric = (u - d) / (2.0 * STEP);
                let analytic = dense.get(Place { row, column }).unwrap_or(0.0);
                if (numeric - analytic).abs() > 1e-5 * numeric.abs().max(1.0) {
                    failures.push(format!(
                        "problem {n} ({:?}) row {row} by {unknown:?}: {analytic:.9} against {numeric:.9}",
                        rows.owners.get(row)
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "derivatives differ:\n  {}", failures.join("\n  "));
}
