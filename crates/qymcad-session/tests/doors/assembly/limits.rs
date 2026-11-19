//! The limits of a joint: where a slot reads at its limit, a drive past a limit refused, typed or stopped at it, and
//! the range a play of a slot runs over, between its limits or over what it has.

use super::flip::block_in;
use super::*;

/// A slider driven over its range from 0 to 10 mm stands at the lower limit at 0, at none between, at the upper at 10;
/// the reading is the solve's, the limits the document's.
#[test]
fn a_joint_is_read_at_the_limit_its_slot_stands_at() {
    let mut limited = Limited::new("limits");
    let drives = [
        Drive { at: 0.0, reached: vec![LimitEnd::Lower] },
        Drive { at: 5.0, reached: vec![] },
        Drive { at: 10.0, reached: vec![LimitEnd::Upper] },
    ];
    for drive in drives {
        limited.set(SlotRole::Drive, drive.at);
        assert_eq!(limited.read().ends, drive.reached, "driven to {}", drive.at);
    }
}

/// A DRIVE PAST A LIMIT OF ITS SLOT: a plain number typed outside the limits is refused with the range and writes no
/// step, the slider staying where it was driven; a formula that works out past a limit is taken, and the solve holds the
/// slider at the limit, the row marked there; a limit narrowed under a drive holds the slider at the new limit
///. Reported behaviour: a slider limited to 0..10 mm and driven to 30 mm stood at 30 mm.
#[test]
fn a_drive_past_a_limit_is_refused_typed_and_stopped_at_the_limit_otherwise() {
    let mut limited = Limited::new("past-limits");
    let mut failures = Vec::new();
    let missed = |what: &str, got: Stands, end: Option<LimitEnd>, at: f64| {
        let stands = got.reading.is_some_and(|mm| (mm - at).abs() < 1e-6);
        (got.ends != end.into_iter().collect::<Vec<_>>() || !stands)
            .then(|| format!("{what}: limits {:?}, reading {:?} mm; wanted {end:?} at {at} mm", got.ends, got.reading))
    };
    limited.set(SlotRole::Drive, 5.0);
    for typed in [30.0, -4.0] {
        let steps = limited.bench.session.read().names().undo.len();
        let outcome = limited.typed(SlotRole::Drive, ValueInput::Literal(typed));
        let said = match &outcome {
            OpOutcome::Refused(refusal) => format!("{:?} {:?}", refusal.cause, refusal.phrase()),
            other @ (OpOutcome::Done { .. } | OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Busy) => {
                format!("not refused: {other:?}")
            }
        };
        // the words give the range, from the lower limit to the upper one
        if !said.contains("DriveOutsideLimits { min: 0.0, max: 10.0 }") || !said.contains("value-drive-outside-limits")
        {
            failures.push(format!("typed {typed} mm: {said}"));
        }
        if limited.bench.session.read().names().undo.len() != steps {
            failures.push(format!("typed {typed} mm: a step was written"));
        }
        failures.extend(missed(&format!("typed {typed} mm, refused"), limited.read(), None, 5.0));
    }
    let formula = ValueInput::of_text("15 * 2").expect("a formula");
    let outcome = limited.typed(SlotRole::Drive, formula);
    if !matches!(outcome, OpOutcome::Done { .. }) {
        failures.push(format!("a formula giving 30 mm: {outcome:?}"));
    }
    failures.extend(missed("a formula giving 30 mm", limited.read(), Some(LimitEnd::Upper), 10.0));
    limited.set(SlotRole::Drive, 8.0);
    limited.set(SlotRole::LimitMax, 5.0);
    failures.extend(missed("8 mm, the upper limit lowered to 5 mm", limited.read(), Some(LimitEnd::Upper), 5.0));
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A DRIVE PAST THE ONE LIMIT A SLOT HAS is refused naming that limit alone: the upper limit taken off, 30 mm typed
/// passes nothing and is taken; -4 mm is refused "below the least, 0" (`value-below-min`) and writes no step; the lower
/// limit taken off and the upper one 10 mm again, 30 mm is refused "above the most, 10" (`value-above-max`).
#[test]
fn a_drive_past_the_one_limit_a_slot_has_is_refused_naming_that_limit() {
    let mut limited = Limited::new("past-one-limit");
    let mut failures = Vec::new();
    let clear = |limited: &mut Limited, role: SlotRole| {
        let key = ValueKey::Joint(JointValue { joint: limited.joint, slot: limited.slot, role });
        let outcome = limited.bench.session.run(&OpRequest::Value(ValueOp::ClearValue(key)));
        limited.bench.settle();
        assert!(matches!(outcome, OpOutcome::Done { .. }), "{role:?} cleared: {outcome:?}");
    };
    let refused_with = |limited: &mut Limited, typed: f64| {
        let steps = limited.bench.session.read().names().undo.len();
        let outcome = limited.typed(SlotRole::Drive, ValueInput::Literal(typed));
        let written = limited.bench.session.read().names().undo.len() != steps;
        match outcome {
            OpOutcome::Refused(refusal) if !written => format!("{:?}", refusal.phrase()),
            other @ (OpOutcome::Refused(_)
            | OpOutcome::Done { .. }
            | OpOutcome::Unchanged
            | OpOutcome::Pending
            | OpOutcome::Busy) => format!("not refused or written: {other:?}"),
        }
    };
    limited.set(SlotRole::Drive, 5.0);
    clear(&mut limited, SlotRole::LimitMax);
    let past_none = limited.typed(SlotRole::Drive, ValueInput::Literal(30.0));
    if !matches!(past_none, OpOutcome::Done { .. }) {
        failures.push(format!("30 mm with no upper limit: {past_none:?}"));
    }
    let below = refused_with(&mut limited, -4.0);
    if !below.contains("value-below-min") || below.contains("value-drive-outside-limits") {
        failures.push(format!("-4 mm past the lower limit alone: {below}"));
    }
    clear(&mut limited, SlotRole::LimitMin);
    limited.set(SlotRole::Drive, 5.0);
    limited.set(SlotRole::LimitMax, 10.0);
    let above = refused_with(&mut limited, 30.0);
    if !above.contains("value-above-max") || above.contains("value-drive-outside-limits") {
        failures.push(format!("30 mm past the upper limit alone: {above}"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A SLIDER HELD AS BUILT TRAVELS BY ITS DRIVE as a slider aligned does: the part a slider places as it stood is moved
/// along the slider's axis by the drive set on its travel, 10 mm for a drive of 10, from where it stood.
#[test]
fn a_slider_held_as_built_travels_by_its_drive() {
    let mut faults = Vec::new();
    for as_built in [false, true] {
        let mut bench = Bench::new("as-built-drive");
        let first = bench.part();
        let root = bench.session.read().doc().root();
        let stands = Placement::shift(qymcad_math::Vec3 { x: 60.0, y: 0.0, z: 0.0 });
        let second = made(
            &mut bench,
            &OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: stands })),
        );
        assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
        let hold = if as_built {
            qymcad_ops::as_built_hold(qymcad_solver::assembly::WorldFrames {
                first: Placement::IDENTITY,
                second: stands,
            })
            .expect("a finite arrangement")
        } else {
            JointHold::Align
        };
        let joint = NewJoint {
            kind: JointKind::Slider,
            first: at_origin(first),
            second: at_origin(second),
            hold,
            scope: JointScope::Local,
            slide: qymcad_doc::Axis3::Z,
        };
        let made = bench.run(&OpRequest::Assembly(AssemblyOp::AddJoint(Box::new(joint))));
        let joint = made.iter().find_map(|id| if let AnyId::Joint(j) = id { Some(*j) } else { None }).expect("a joint");
        bench.settle();
        let at = |bench: &Bench| {
            bench.session.read().derived().assembly().poses.get(&second).map(|p| p.point(qymcad_math::Point3::ORIGIN))
        };
        let was = at(&bench).expect("the second part placed");
        let slot = slider_travel();
        let key = ValueKey::Joint(JointValue { joint, slot, role: SlotRole::Drive });
        let _set = bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue { key, input: ValueInput::Literal(10.0) })));
        bench.settle();
        let now = at(&bench).expect("the second part placed");
        let went = now.distance(was);
        if (went - 10.0).abs() > 1e-6 {
            faults.push(format!("as built {as_built}: a drive of 10 moved the part {went:.6} ({was:?} -> {now:?})"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The range `limited`'s slot is swept over when its motion is played, as the joint panel asks it.
fn swept(limited: &Limited) -> Option<qymcad_ops::DriveSweep> {
    swept_of(&limited.bench, RelationSlot { joint: limited.joint, slot: limited.slot })
}

/// The range `slot` is swept over when its motion is played, as the joint panel asks it.
fn swept_of(bench: &Bench, slot: RelationSlot) -> Option<qymcad_ops::DriveSweep> {
    let read = bench.session.read();
    let facts = read.facts();
    qymcad_ops::drive_sweep(qymcad_ops::SweepAsk {
        view: read.doc(),
        evaluation: read.head().evaluation.as_ref(),
        facts: &facts,
        slot,
    })
}

/// THE PLAY OF A SLOT RUNS BETWEEN ITS LIMITS: a slider limited to 0..10 mm is swept from 0 to 10; the upper limit
/// lowered to 4 sweeps it 0..4; equal limits, 4..4, leave no range and give no sweep.
#[test]
fn the_play_of_a_slot_runs_between_its_limits_and_limits_with_no_range_give_none() {
    let mut limited = Limited::new("sweep-limits");
    let mut failures = Vec::new();
    let mut check = |limited: &Limited, wanted: Option<qymcad_ops::DriveSweep>, what: &str| {
        let got = swept(limited);
        if got != wanted {
            failures.push(format!("{what}: {got:?}, not {wanted:?}"));
        }
    };
    check(&limited, Some(qymcad_ops::DriveSweep { from: 0.0, to: 10.0 }), "limits 0..10");
    limited.set(SlotRole::LimitMax, 4.0);
    check(&limited, Some(qymcad_ops::DriveSweep { from: 0.0, to: 4.0 }), "limits 0..4");
    limited.set(SlotRole::LimitMin, 4.0);
    check(&limited, None, "limits 4..4");
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A block 40 x 30 x 10 in a part at the origin joined by `kind` at its origin to a grounded part: the joint.
fn joined_block(bench: &mut Bench, kind: JointKind) -> Id<JointRec> {
    let first = bench.part();
    let second = bench.new_part(Placement::IDENTITY);
    let _block = block_in(bench, second);
    bench.ground(first);
    let joint = joined(bench, kind, Ends { first, second });
    bench.settle();
    joint
}

/// A limit of `slot` typed as `at`.
fn limit(bench: &mut Bench, slot: RelationSlot, role: SlotRole, at: f64) {
    let key = ValueKey::Joint(JointValue { joint: slot.joint, slot: slot.slot, role });
    let _limit = bench.set(key, ValueInput::Literal(at));
    bench.settle();
}

/// THE PLAY OF A SLOT WITHOUT BOTH LIMITS RUNS OVER WHAT IT HAS: a hinge with no limits sweeps a whole turn, 0..360;
/// with a lower limit alone it gives no sweep, an angle past its limit being no end; a hinge has no travel and its
/// travel gives none. A slider driving a block 10 high along its travel with a lower limit of 0 alone sweeps 0..10,
/// the block's own height, and with an upper limit of 45 alone 0..45 from where it stands.
#[test]
fn the_play_of_a_slot_without_both_limits_runs_over_what_it_has() {
    let mut failures = Vec::new();
    let mut check = |got: Option<qymcad_ops::DriveSweep>, wanted: Option<[f64; 2]>, what: &str| {
        let wanted = wanted.map(|[from, to]| qymcad_ops::DriveSweep { from, to });
        if got != wanted {
            failures.push(format!("{what}: {got:?}, not {wanted:?}"));
        }
    };
    let mut bench = Bench::new("sweep-hinge");
    let hinge = joined_block(&mut bench, JointKind::Revolute);
    let turn = RelationSlot { joint: hinge, slot: hinge_turn() };
    check(swept_of(&bench, turn), Some([0.0, 360.0]), "a hinge with no limits");
    check(swept_of(&bench, RelationSlot { joint: hinge, slot: slider_travel() }), None, "the travel of a hinge");
    limit(&mut bench, turn, SlotRole::LimitMin, 0.0);
    check(swept_of(&bench, turn), None, "a hinge with a lower limit alone");
    let mut bench = Bench::new("sweep-slider-lower");
    let slider = RelationSlot { joint: joined_block(&mut bench, JointKind::Slider), slot: slider_travel() };
    limit(&mut bench, slider, SlotRole::LimitMin, 0.0);
    check(swept_of(&bench, slider), Some([0.0, 10.0]), "a slider with a lower limit alone");
    let mut bench = Bench::new("sweep-slider-upper");
    let slider = RelationSlot { joint: joined_block(&mut bench, JointKind::Slider), slot: slider_travel() };
    limit(&mut bench, slider, SlotRole::LimitMax, 45.0);
    check(swept_of(&bench, slider), Some([0.0, 45.0]), "a slider with an upper limit alone");
    assert!(failures.is_empty(), "{failures:#?}");
}
