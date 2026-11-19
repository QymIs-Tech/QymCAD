//! A NAMED VALUE OF A JOINT WORKS IN FORMULAS: the travel of a slider, typed as the formula 10 + 5, held as a formula and
//! named `gap`, gives a parameter `gap * 2` the number 30, and typed again as 20 + 5 the parameter follows to 50; the travel set as a plain
//! number with no formula is read as it stands in the joint, as a number of a feature with no formula is.
//! The turn of a hinge written as a parameter turns the
//! part it drives by the parameter, and again when it changes.

use qymcad_doc::{JointValue, SlotRole, ValueInput, ValueKey, evaluate};
use qymcad_ops::{GiveName, NewParam, OpRequest, Specs, ValueOp};
use qymcad_value::Ident;

use super::*;

/// The number `key` evaluates to in the document of `bench`.
fn number(bench: &Bench, key: &ValueKey) -> Option<f64> {
    evaluate(bench.session.read().doc().doc(), &Specs).number(key).ok()
}

#[test]
fn a_named_value_of_a_joint_works_in_formulas_typed_or_plain() {
    let mut bench = Bench::new("joint-value-named");
    let first = bench.part();
    // a second part beside the one worked in: a joint ties two parts
    let second = bench.new_part(Placement::IDENTITY);
    let joint = joined(&mut bench, JointKind::Slider, Ends { first, second });
    let travel = ValueKey::Joint(JointValue { joint, slot: slider_travel(), role: SlotRole::Drive });
    let typed = ValueInput::of_text("10+5").expect("a formula");
    assert!(matches!(bench.set(travel.clone(), typed), OpOutcome::Done { .. }), "the travel typed as 10 + 5");
    let held = |bench: &Bench| {
        bench.doc(|doc| {
            doc.joint(joint).and_then(|j| j.slots.get(slider_travel()).drive.as_ref().map(|v| v.input().clone()))
        })
    };
    assert!(
        matches!(held(&bench), Some(ValueInput::Formula(_))),
        "the travel typed as 10 + 5 is held as {:?}, not as a formula",
        held(&bench)
    );
    let name = OpRequest::Value(ValueOp::NameValue(GiveName {
        key: travel.clone(),
        name: Ident::new("gap").expect("a name"),
    }));
    assert!(matches!(bench.outcome(&name), OpOutcome::Done { .. }), "the travel of a slider is not nameable");
    let twice = ValueInput::of_text("gap*2").expect("a formula");
    let param =
        OpRequest::Value(ValueOp::AddParam(NewParam { name: Ident::new("twice").expect("a name"), value: twice }));
    assert!(matches!(bench.outcome(&param), OpOutcome::Done { .. }), "a formula over the travel is not taken");
    bench.settle();
    let read = ValueKey::Param(bench.param_id("twice"));
    let mut faults = Vec::new();
    if !number(&bench, &read).is_some_and(|v| (v - 30.0).abs() < 1e-9) {
        faults.push(format!("gap * 2 over a travel typed 10 + 5 reads {:?}, not 30", number(&bench, &read)));
    }
    let _set = bench.set(travel.clone(), ValueInput::of_text("20+5").expect("a formula"));
    bench.settle();
    if !number(&bench, &read).is_some_and(|v| (v - 50.0).abs() < 1e-9) {
        faults.push(format!("gap * 2 over a travel typed 20 + 5 reads {:?}, not 50", number(&bench, &read)));
    }
    let _set = bench.set(travel, ValueInput::Literal(7.0));
    bench.settle();
    if !number(&bench, &read).is_some_and(|v| (v - 14.0).abs() < 1e-9) {
        faults.push(format!("gap * 2 over a travel of 7 with no formula reads {:?}, not 14", number(&bench, &read)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How far the X axis of the part `part` stands turned about Z from the world's, in degrees.
fn turned_by(bench: &Bench, part: Id<ComponentRec>) -> Option<f64> {
    pose(bench, part).map(|pose| pose.x.y.atan2(pose.x.x).to_degrees())
}

#[test]
fn the_turn_of_a_hinge_written_as_a_parameter_turns_its_part() {
    let mut bench = Bench::new("joint-turn-parameter");
    let first = bench.part();
    // a second part beside the one worked in: a joint ties two parts
    let second = bench.new_part(Placement::IDENTITY);
    bench.ground(first);
    let joint = joined(&mut bench, JointKind::Revolute, Ends { first, second });
    let turn = hinge_turn();
    bench.param("ang", 30.0);
    let key = ValueKey::Joint(JointValue { joint, slot: turn, role: SlotRole::Drive });
    assert!(matches!(bench.set(key, ValueInput::of_text("ang").expect("a formula")), OpOutcome::Done { .. }), "ang");
    bench.settle();
    let mut faults = Vec::new();
    let mut check = |bench: &Bench, ang: f64| {
        let got = turned_by(bench, second);
        if !got.is_some_and(|deg| (deg - ang).abs() < 1e-6) {
            faults.push(format!("the hinge of ang = {ang} turned its part by {got:?} deg"));
        }
    };
    check(&bench, 30.0);
    bench.set_param("ang", 60.0);
    check(&bench, 60.0);
    assert!(faults.is_empty(), "{faults:#?}");
}
