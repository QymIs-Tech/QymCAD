//! THE ORDER OF THE ROWS OF THE PLAN: an operation or a manual step carried before or after another row of its setup
//! takes that place, and none is carried into another setup.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::set_up;
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, ManualStep, OperationId, OperationMoveAsk, RecordOp, RowPlace, StepWords, apply,
    check,
};

#[test]
fn a_row_carried_before_or_after_another_of_its_setup_takes_that_place_and_none_crosses_setups() {
    let mut plan = set_up(2);
    // an operation, a manual step and an operation of the first setup, an operation of the second
    let words = StepWords::new("turn the clamp").expect("words");
    let step = RecordOp::AddManual(ManualStep { setup: plan.setups[0], words });
    let cut = |at| RecordOp::AddOperation(plan.contour(at));
    let rows = [cut(0), step, cut(0), cut(1)];
    let ids: Vec<OperationId> = rows.into_iter().map(|row| plan.add_row(row)).collect();
    let held = plan.section;
    let order = |of: &CamSection| of.rows().map(|entry| entry.id).collect::<Vec<OperationId>>();
    let carry = |id, onto, place| CamOp::Record(RecordOp::MoveOperation(OperationMoveAsk { id, onto, place }));
    let start = order(&held);
    let mut faults = Vec::new();
    // every row of the first setup carried before and after every other one, against the order wanted: taken
    // out, put back before or after the one let go on
    for id in &ids[..3] {
        for onto in &ids[..3] {
            for place in [RowPlace::Before, RowPlace::After] {
                let mut wanted: Vec<OperationId> = start.iter().copied().filter(|other| other != id).collect();
                let at = wanted.iter().position(|other| other == onto).map(|at| match place {
                    RowPlace::Before => at,
                    RowPlace::After => at + 1,
                });
                let applied = apply(&held, &carry(*id, *onto, place));
                match at {
                    Some(at) if id != onto => wanted.insert(at, *id),
                    Some(_) | None => wanted = start.clone(),
                }
                let got = match applied {
                    Ok(done) => order(&done.section),
                    Err(CamRefusal::OperationUnchanged { .. }) => start.clone(),
                    Err(refusal) => {
                        faults.push(format!("{id:?} {place:?} {onto:?}: refused {refusal:?}"));
                        continue;
                    }
                };
                if got != wanted {
                    faults.push(format!("{id:?} {place:?} {onto:?}: {got:?}, not {wanted:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    // where it stands already, onto a row of the other setup, onto none
    let unchanged = check(&held, &carry(ids[1], ids[0], RowPlace::After));
    assert_eq!(unchanged, Some(CamRefusal::OperationUnchanged { operation: ids[1] }));
    let across = check(&held, &carry(ids[0], ids[3], RowPlace::Before));
    assert_eq!(across, Some(CamRefusal::CarriedAcrossSetups { operation: ids[3] }));
    let gone = OperationId::of_raw(99);
    assert_eq!(
        check(&held, &carry(ids[0], gone, RowPlace::Before)),
        Some(CamRefusal::NoSuchOperation { operation: gone })
    );
}
