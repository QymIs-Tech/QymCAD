//! THE ORDER OF THE ROWS OF THE PLAN: an operation or a manual step carried before or after another row of its setup
//! takes that place, one let go on a row of another setup goes into it when that setup holds its part.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::set_up;
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, ManualStep, MoveAsk, OperationId, RecordOp, RestStock, RowPlace, Setup, SetupAsk,
    SetupChangeAsk, SetupId, StepWords, Stock, apply, check, read_section, write_section,
};

#[test]
fn a_row_carried_before_or_after_another_takes_that_place_and_crosses_only_into_a_setup_that_holds_its_part() {
    let mut plan = set_up(2);
    // an operation, a manual step and an operation of the first setup, an operation of the second
    let words = StepWords::new("turn the clamp").expect("words");
    let step = RecordOp::AddManual(ManualStep { setup: plan.setups[0], words });
    let cut = |at| RecordOp::AddOperation(Box::new(plan.contour(at)));
    let rows = [cut(0), step, cut(0), cut(1)];
    let ids: Vec<OperationId> = rows.into_iter().map(|row| plan.add_row(row)).collect();
    let held = plan.section;
    let order = |of: &CamSection| of.rows().map(|entry| entry.id).collect::<Vec<OperationId>>();
    let carry = |id, onto, place| CamOp::Record(RecordOp::MoveOperation(MoveAsk { id, onto, place }));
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
    let stranger = CamRefusal::PartNotInSetup { part: plan.parts[0], setup: plan.setups[1] };
    assert_eq!(across, Some(stranger), "an operation in a setup without its part");
    // a manual step cuts no part: let go beside the last row it stands by already, it goes into that setup
    let last_of_first = apply(&held, &carry(ids[1], ids[2], RowPlace::After)).expect("the step carried last").section;
    let crossed = apply(&last_of_first, &carry(ids[1], ids[3], RowPlace::Before)).expect("the step crosses").section;
    assert_eq!(order(&crossed), vec![ids[0], ids[2], ids[1], ids[3]]);
    assert_eq!(crossed.row(ids[1]).map(qymcad_cam::PlanRow::setup), Some(plan.setups[1]), "it stayed in its setup");
    let gone = OperationId::of_raw(99);
    assert_eq!(
        check(&held, &carry(ids[0], gone, RowPlace::Before)),
        Some(CamRefusal::NoSuchOperation { operation: gone })
    );
}

/// The setups of `section` in the order they are worked in.
fn setups(section: &CamSection) -> Vec<SetupId> {
    section.setups().map(|entry| entry.id).collect()
}

/// The setup carried as `ask` says.
fn carried(ask: MoveAsk<SetupId>) -> CamOp {
    CamOp::Record(RecordOp::MoveSetup(ask))
}

/// A SETUP CARRIED BEFORE OR AFTER ANOTHER TAKES THAT PLACE, whichever of the two and on whichever side: against the
/// order got by taking it out and putting it back; one carried where it stands is refused as unchanged. The order is
/// written to the file and read back, a section never carried writes none, and a setup made after a carry stands last.
#[test]
fn a_setup_carried_before_or_after_another_takes_that_place_and_the_file_keeps_it() {
    let plan = set_up(4);
    let start = setups(&plan.section);
    let text = String::from_utf8(write_section(&plan.section).expect("written")).expect("text");
    assert!(!text.contains("setup_order"), "a section never carried writes an order:\n{text}");
    let mut faults = Vec::new();
    for id in &start {
        for onto in &start {
            for place in [RowPlace::Before, RowPlace::After] {
                let mut wanted: Vec<SetupId> = start.iter().copied().filter(|other| other != id).collect();
                if let Some(at) = wanted.iter().position(|other| other == onto) {
                    wanted.insert(if place == RowPlace::Before { at } else { at + 1 }, *id);
                } else {
                    wanted.clone_from(&start);
                }
                let applied = apply(&plan.section, &carried(MoveAsk { id: *id, onto: *onto, place }));
                let right = match &applied {
                    Ok(done) => {
                        let bytes = write_section(&done.section).expect("written");
                        let read = read_section(&bytes).expect("read back");
                        wanted != start
                            && setups(&done.section) == wanted
                            && done.section.whole()
                            && read == done.section
                    }
                    Err(refusal) => wanted == start && *refusal == CamRefusal::SetupUnchanged { setup: *id },
                };
                if !right {
                    let got = applied.map(|done| setups(&done.section));
                    faults.push(format!("{id:?} {place:?} {onto:?}: {got:?}, not {wanted:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    let turned = apply(&plan.section, &carried(MoveAsk { id: start[3], onto: start[0], place: RowPlace::Before }))
        .expect("carried")
        .section;
    let ask = SetupAsk::plain(Setup::of(vec![plan.parts[0]]));
    let more = apply(&turned, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup more").section;
    let order = setups(&more);
    assert_eq!(order[..4], [start[3], start[0], start[1], start[2]], "a setup made changes the order of the others");
    assert!(!start.contains(&order[4]), "the setup made does not stand last: {order:?}");
    let before: Vec<SetupId> = more.setups_before(Some(start[1])).map(|entry| entry.id).collect();
    assert_eq!(before, [start[3], start[0]], "the setups before one are not those worked before it");
    let gone = SetupId::of_raw(99);
    assert_eq!(
        check(&plan.section, &carried(MoveAsk { id: start[0], onto: gone, place: RowPlace::After })),
        Some(CamRefusal::NoSuchSetup { setup: gone })
    );
}

/// THE REST OF A SETUP STANDS AFTER THE SETUP THAT LEAVES IT, whichever way the two are put otherwise: carried past it
/// from either end, or its stock changed to the rest of a setup worked later - which after a carry may be one made
/// earlier.
#[test]
fn no_setup_takes_the_rest_of_one_worked_after_it() {
    let plan = set_up(3);
    let ids = setups(&plan.section);
    let rest = |at: usize, after: SetupId| {
        let stock = Stock::Rest(RestStock { after });
        let setup = Setup { stock, ..Setup::of(vec![plan.parts[at]]) };
        CamOp::Record(RecordOp::ChangeSetup(Box::new(SetupChangeAsk { id: ids[at], setup })))
    };
    let refused = |setup| Some(CamRefusal::RestNotBefore { setup });
    let rested = apply(&plan.section, &rest(1, ids[0])).expect("the rest of the setup before").section;
    for (id, onto, place) in [(1, 0, RowPlace::Before), (0, 1, RowPlace::After), (0, 2, RowPlace::After)] {
        let asked = carried(MoveAsk { id: ids[id], onto: ids[onto], place });
        assert_eq!(check(&rested, &asked), refused(ids[0]), "setup {id} carried {place:?} setup {onto}");
    }
    let free = check(&rested, &carried(MoveAsk { id: ids[2], onto: ids[0], place: RowPlace::Before }));
    assert_eq!(free, None, "a setup the rest does not touch is held by it");
    assert_eq!(check(&plan.section, &rest(1, ids[2])), refused(ids[2]), "the rest of a setup worked later is taken");
    // the last made carried first: it may leave its rest to the others, and takes none of theirs
    let turned = apply(&plan.section, &carried(MoveAsk { id: ids[2], onto: ids[0], place: RowPlace::Before }))
        .expect("carried")
        .section;
    assert_eq!(check(&turned, &rest(1, ids[2])), None, "the rest of a setup worked earlier, though made later");
    assert_eq!(check(&turned, &rest(2, ids[0])), refused(ids[0]), "the rest of a setup made earlier, but worked later");
}
