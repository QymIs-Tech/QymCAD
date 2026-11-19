//! Generated assemblies: chains of every joint kind from one grounded body, bodies started anywhere and turned any
//! way, a joint laid again over bodies already joined (which may ask the impossible). Every answer is finite; the
//! grounded body never moves; a group that does not hold leaves its bodies exactly where they stood; a group that
//! holds has its joints holding as their kinds say (the frames of a rigid joint one, the origins of a revolute and a
//! ball joint one, the main axes of a revolute, a cylindrical joint and a slider one line), and a second solve from
//! its answer changes nothing; the same answer comes on any number of threads. An assembly solve of a chain takes
//! about half a second here, so the usual count is small and a release run raises it with `PROPTEST_CASES`.

use proptest::prelude::*;
use qymcad_math::{Length, Placement};
use qymcad_solver::assembly::{AsmProblem, AsmResult, AsmSolution, AsmVerdict, JointKind, solve};

use crate::strategies::{asm_request, assemble, chain, config};

/// Where a joint's frames must meet once it holds, scaled by the reach of the chain (bodies start up to 500 mm out).
const MEET: f64 = 1e-6;

fn poses(solution: &AsmSolution) -> Vec<Placement> {
    match solution.result() {
        AsmResult::Held { poses, .. } | AsmResult::Partly { poses, .. } => poses.to_vec(),
    }
}

fn finite(pose: &Placement) -> bool {
    pose.rows().values.iter().all(|value| value.is_finite())
}

/// The world frames of the two ends of every joint of `problem` at `poses`.
fn ends(problem: &AsmProblem, poses: &[Placement], mate: usize) -> [Placement; 2] {
    let at = |key| problem.bodies.iter().position(|b| b.key == key).unwrap();
    let joint = &problem.mates[mate];
    [joint.first.local.then(poses[at(joint.first.body)]), joint.second.local.then(poses[at(joint.second.body)])]
}

/// Whether the joint at `mate` holds at `poses` as its kind says, where the kind says something checkable.
fn joint_holds(problem: &AsmProblem, poses: &[Placement], mate: usize) -> Result<(), TestCaseError> {
    let [first, second] = ends(problem, poses, mate);
    let gap = (first.shift - second.shift).length();
    let across = first.rotation.matrix().z.cross(second.rotation.matrix().z).length();
    let along = (second.shift - first.shift).cross(first.rotation.matrix().z).length();
    let kind = problem.mates[mate].kind;
    match kind {
        JointKind::Rigid => prop_assert!(first.same_as(second, Length::mm(MEET * 1e3)), "{:?} {:?}", first, second),
        JointKind::Revolute | JointKind::Ball => prop_assert!(gap <= MEET * 1e3, "{:?}: origins {} apart", kind, gap),
        JointKind::Cylindrical | JointKind::Slider(_) => {
            prop_assert!(across <= MEET && along <= MEET * 1e3, "{:?}: axes {} across, {} off", kind, across, along);
        }
        JointKind::Planar | JointKind::PinSlot | JointKind::Parallel | JointKind::Tangent(_) => {}
    }
    if kind == JointKind::Revolute {
        prop_assert!(across <= MEET, "revolute axes {} across", across);
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(8))]

    #[test]
    fn every_assembly_answer_is_finite_the_same_on_any_threads_and_a_group_not_held_stays_where_it_stood(
        chain in chain(),
    ) {
        let problem = assemble(&chain);
        let solution = solve(&problem, &asm_request(1));
        prop_assert_eq!(&solution, &solve(&problem, &asm_request(3)), "the same bits on any number of threads");
        let placed = poses(&solution);
        prop_assert!(placed.iter().all(finite), "{:?}", placed);
        prop_assert_eq!(placed[0], problem.bodies[0].pose, "the grounded body never moves");
        for group in solution.groups() {
            let held = group.verdict == AsmVerdict::Held;
            prop_assert_eq!(held, group.violated.is_empty(), "{:?}", group);
            if !held {
                for body in &group.bodies {
                    let at = problem.bodies.iter().position(|b| b.key == *body).unwrap();
                    prop_assert_eq!(placed[at], problem.bodies[at].pose, "a body of a group not held moved");
                }
            }
        }
    }

    #[test]
    fn a_group_that_holds_has_its_joints_holding_and_a_second_solve_changes_nothing(chain in chain()) {
        let problem = assemble(&chain);
        let solution = solve(&problem, &asm_request(1));
        let placed = poses(&solution);
        let held: Vec<bool> = problem.bodies.iter().map(|body| {
            solution.groups().iter().any(|g| g.verdict == AsmVerdict::Held && g.bodies.contains(&body.key))
        }).collect();
        for (mate, joint) in problem.mates.iter().enumerate() {
            let at = problem.bodies.iter().position(|b| b.key == joint.second.body).unwrap();
            if held[at] {
                joint_holds(&problem, &placed, mate)?;
            }
        }
        let mut again = problem.clone();
        for (body, pose) in again.bodies.iter_mut().zip(&placed) {
            body.pose = *pose;
        }
        let second = solve(&again, &asm_request(1));
        let replaced = poses(&second);
        for (k, keep) in held.iter().enumerate() {
            if *keep {
                let still = replaced[k].same_as(placed[k], Length::mm(MEET * 1e3));
                prop_assert!(still, "body {} moved: {:?} -> {:?}", k, placed[k], replaced[k]);
            }
        }
        let verdicts: Vec<AsmVerdict> = solution.groups().iter().map(|g| g.verdict).collect();
        let again_held: Vec<bool> = second.groups().iter().map(|g| g.verdict == AsmVerdict::Held).collect();
        let first_held: Vec<bool> = verdicts.iter().map(|v| *v == AsmVerdict::Held).collect();
        prop_assert_eq!(again_held, first_held);
    }
}
