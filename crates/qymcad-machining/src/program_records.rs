//! A PROGRAM OF THE SECTION AS THE WINDOW "PROGRAMS" READS AND CHANGES IT: its record (the one made, or the whole
//! setup), its name, and its operations ticked. The one job owned here: a program told and its operations turned;
//! the window ([`crate::programs_window`]) lays them out.

use qymcad_cam::{CamSection, NcProgram, OperationId, ProgramNumber, ProgramOf, ProgramOps, SetupId};
use qymcad_doc::Name;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ItemTick, ListItem, RowCode};

use crate::named::{name_of_setup, operations_named};
use crate::window_rows::plain;

/// The beginning of the code of the row of an operation ticked for a program.
pub(crate) const OPERATION_ROW: &str = "programs-operation-";

/// The program `of` as a record: the one made, or the whole setup numbered from the number its first file has.
pub(crate) fn record_of(section: &CamSection, of: ProgramOf) -> Option<NcProgram> {
    match of {
        ProgramOf::Made(id) => section.program(id).cloned(),
        ProgramOf::Implicit(setup) => {
            let plan = section.program_plans().into_iter().find(|plan| plan.of == of)?;
            let first = plan.files.first().and_then(|file| file.number);
            let number = first.and_then(ProgramNumber::new).unwrap_or_else(|| section.next_program_number());
            Some(NcProgram { name: None, setup, ops: ProgramOps::Whole, number })
        }
    }
}

/// The name of the program `held`: the one typed, else its setup's with its first number.
pub(crate) fn program_name(section: &CamSection, held: &NcProgram) -> Phrase {
    if let Some(Name::Given(text)) = &held.name {
        return Phrase::new(key!("choice-named")).with("name", Arg::Text(text.clone()));
    }
    let setup = name_of_setup(section, held.setup).unwrap_or_else(|| Phrase::new(key!("cam-cell-none")));
    Phrase::new(key!("cam-program-row"))
        .with("setup", Arg::Phrase(Box::new(setup)))
        .with("number", Arg::count(held.number.get()))
}

/// The name of the operation `id` as its row of the plan shows it.
pub(crate) fn operation_said(section: &CamSection, id: OperationId) -> Phrase {
    let setup = section.operation(id).map(|op| op.setup);
    let named = setup.and_then(|setup| operations_named(section, setup).find(|named| named.entry.id == id));
    named.map_or_else(|| Phrase::new(key!("cam-cell-none")), |named| named.name)
}

/// The operations of the setup of `program`, ticked when it writes them.
pub(crate) fn operation_items(section: &CamSection, program: &NcProgram) -> Vec<ListItem> {
    operations_named(section, program.setup)
        .filter_map(|named| {
            let id = RowCode::numbered(OPERATION_ROW, named.entry.id.raw())?;
            let mut item = plain(id, named.name);
            item.extras.tick = match &program.ops {
                ProgramOps::Whole => ItemTick::On,
                ProgramOps::Chosen(ids) if ids.contains(&named.entry.id) => ItemTick::On,
                ProgramOps::Chosen(_) => ItemTick::Off,
            };
            Some(item)
        })
        .collect()
}

/// The operations of `held` with the tick of `id` turned: a program of the whole setup becomes one of every operation
/// of it but that one.
pub(crate) fn ticked(section: &CamSection, held: &NcProgram, id: OperationId) -> ProgramOps {
    let mut chosen = match &held.ops {
        ProgramOps::Whole => section.worked_in(held.setup).map(|entry| entry.id).collect(),
        ProgramOps::Chosen(ids) => ids.clone(),
    };
    if chosen.contains(&id) {
        chosen.retain(|held| *held != id);
    } else {
        chosen.push(id);
    }
    ProgramOps::Chosen(chosen)
}

/// `ops`, a list of none read as every operation worked of `setup`: the toggle "Whole setup" let go keeps them all.
pub(crate) fn whole_or_all(section: &CamSection, setup: SetupId, ops: ProgramOps) -> ProgramOps {
    match ops {
        ProgramOps::Chosen(ids) if ids.is_empty() => {
            ProgramOps::Chosen(section.worked_in(setup).map(|entry| entry.id).collect())
        }
        ProgramOps::Whole | ProgramOps::Chosen(_) => ops,
    }
}
