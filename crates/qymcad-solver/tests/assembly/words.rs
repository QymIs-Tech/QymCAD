//! The words and refusals of the assembly solver, and the one rule for a side: every verdict, refusal and outcome of a
//! pull has words of its own; a value given in the wrong motion is refused by name; of the four sides the one nearest
//! to how the frames stand is chosen.

use qymcad_math::{Angle, Placement, Vec3};
use qymcad_phrase::{MessageKey, Said};
use qymcad_solver::assembly::{
    Amount, Anchoring, AsmRefusal, AsmVerdict, BodyKey, Drive, JointKind, MateKey, PullOutcome, Side, SlotIndex,
    WorldFrames, nearest_side, solve,
};

use crate::fixtures::{Assembly, Ends, anchor, request, turn};

#[test]
fn every_verdict_refusal_and_pull_outcome_has_words_of_the_assembly() {
    let mate = MateKey { raw: 1 };
    let body = BodyKey { raw: 2 };
    let said: Vec<Box<dyn Said>> = vec![
        Box::new(AsmVerdict::Held),
        Box::new(AsmVerdict::NotHeld { residual: 1.0 }),
        Box::new(AsmVerdict::Stuck),
        Box::new(PullOutcome::Moved),
        Box::new(PullOutcome::Held),
        Box::new(PullOutcome::Grounded),
        Box::new(PullOutcome::UnknownBody),
        Box::new(AsmRefusal::UnknownBody { mate, body }),
        Box::new(AsmRefusal::OneBody { mate }),
        Box::new(AsmRefusal::NotOfSlot { mate, slot: SlotIndex::First }),
        Box::new(AsmRefusal::LooseRelation { relation: mate }),
        Box::new(AsmRefusal::DuplicateBody { body }),
    ];
    let mut keys: Vec<&str> = Vec::new();
    for s in &said {
        let MessageKey::Builtin(key) = s.phrase().key else { panic!("a plugin key") };
        assert!(key.as_str().starts_with("assembly-"), "{}", key.as_str());
        keys.push(key.as_str());
    }
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), said.len(), "every variant its own words: {keys:?}");
}

#[test]
fn a_turn_given_for_a_travel_is_refused_by_name() {
    let mut a = Assembly::new();
    let ground = a.body(Placement::IDENTITY, Anchoring::Grounded);
    let carriage = a.body(Placement::IDENTITY, Anchoring::Free);
    let ends = Ends { first: anchor(ground, Placement::IDENTITY), second: anchor(carriage, Placement::IDENTITY) };
    let drive = Drive { second: Some(Amount::Turn(Angle::degrees(10.0))), ..Drive::default() };
    let mate = a.joint_driven(JointKind::Slider(qymcad_solver::assembly::AxisIndex::Z), ends, drive);
    let solution = solve(&a.problem, &request(1));
    assert_eq!(solution.refusals(), &[AsmRefusal::NotOfSlot { mate, slot: SlotIndex::Second }]);
}

/// A second frame and the side it should be laid by.
struct SideCase {
    second: Placement,
    side: Side,
}

#[test]
fn the_side_nearest_to_how_the_frames_stand_is_chosen() {
    let x = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    let y = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
    let z = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let frame = |axis: Vec3, radians: f64| Placement { rotation: turn(axis, radians), shift: Vec3::ZERO };
    let cases = [
        SideCase { second: frame(z, 0.1), side: Side::AsIs },
        SideCase { second: frame(x, core::f64::consts::PI - 0.1), side: Side::MainReversed },
        SideCase { second: frame(z, core::f64::consts::PI - 0.1), side: Side::RollReversed },
        SideCase { second: frame(y, core::f64::consts::PI - 0.1), side: Side::BothReversed },
    ];
    for case in cases {
        let side = nearest_side(WorldFrames { first: Placement::IDENTITY, second: case.second });
        assert_eq!(side, case.side, "{:?}", case.second);
    }
}
