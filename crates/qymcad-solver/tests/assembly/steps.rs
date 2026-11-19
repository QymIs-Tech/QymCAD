//! THE SOLVE SETTLES WITHIN ITS STEPS: every kind of joint between a grounded body and a free one started far and
//! turned holds, and the run of its solve whose poses were kept did not spend every step it is given.

use qymcad_math::Placement;
use qymcad_solver::assembly::{Anchoring, AsmVerdict, SolveSteps, solve};

use crate::fixtures::{Assembly, Ends, anchor, far, request};
use crate::kind_anchor_slot_matrix::kinds;

#[test]
fn every_kind_of_joint_holds_from_far_within_the_steps_of_its_solve() {
    let mut faults = Vec::new();
    for kind in kinds() {
        let mut assembly = Assembly::new();
        let ground = assembly.body(Placement::IDENTITY, Anchoring::Grounded);
        let free = assembly.body(far(), Anchoring::Free);
        let ends = Ends { first: anchor(ground, Placement::IDENTITY), second: anchor(free, Placement::IDENTITY) };
        let _joint = assembly.joint(kind, ends);
        let solution = solve(&assembly.problem, &request(1));
        for group in solution.groups() {
            if group.verdict != AsmVerdict::Held {
                faults.push(format!("{kind:?}: {:?}", group.verdict));
            }
            if group.steps != SolveSteps::Within {
                faults.push(format!("{kind:?}: a run of the solve spent every step it was given"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
