//! THE ORDER OF THE OPERATIONS OF A SETUP: an operation carried before or after another of its setup takes that place,
//! and none is carried into another setup.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, brought, chain, span};
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, CamTool, ContourRecord, Made, OperationDraft, OperationId, OperationKind,
    OperationMoveAsk, RecordOp, RowPlace, Setup, SetupAsk, apply, check,
};
use qymcad_math::{Point3, Vec3};

#[test]
fn an_operation_carried_before_or_after_another_of_its_setup_takes_that_place_and_none_crosses_setups() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit, unit]);
    let add_setup = |held: &CamSection, part| {
        apply(held, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(Setup::of(vec![part]))))).expect("a setup")
    };
    let made = add_setup(&section, parts[0]);
    let Made::Setup(first) = made.made else { panic!("a setup made") };
    let made = add_setup(&made.section, parts[1]);
    let Made::Setup(second) = made.made else { panic!("a setup made") };
    let mut held = made.section;
    let mill = CamTool::fresh_end_mill();
    let mut ids = Vec::new();
    // three operations of the first setup, one of the second
    for setup in [first, first, first, second] {
        let part = if setup == second { parts[1] } else { parts[0] };
        let draft = OperationDraft {
            setup,
            name: None,
            tool: mill.clone(),
            kind: OperationKind::Contour(ContourRecord::of(vec![chain(part, 4)], &mill)),
        };
        let made = apply(&held, &CamOp::Record(RecordOp::AddOperation(draft))).expect("an operation");
        let Made::Operation(id) = made.made else { panic!("an operation made") };
        ids.push(id);
        held = made.section;
    }
    let order = |of: &CamSection| of.operations().map(|entry| entry.id).collect::<Vec<OperationId>>();
    let carry = |id, onto, place| CamOp::Record(RecordOp::MoveOperation(OperationMoveAsk { id, onto, place }));
    let start = order(&held);
    let mut faults = Vec::new();
    // every operation of the first setup carried before and after every other one, against the order wanted: taken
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
    // where it stands already, onto an operation of the other setup, onto none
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
