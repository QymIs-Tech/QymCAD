//! THE TREE OF THE WINDOW "PROGRAMS": each program over its files, with their O-numbers and how they stand in the
//! folder of programs. The one job owned here: the items of that tree; what a press of it asks is
//! [`crate::programs_window`]'s.

use qymcad_cam::{CamSection, ProgramPlan};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ItemPlace, ItemState, ListItem, RowCode, WorkState};

use crate::named::operation_names;
use crate::program_records::{program_name, record_of};
use crate::programs::{FileMade, FileStands, ProgramsMade};
use crate::programs_window::{FileAt, Shown};
use crate::window_rows::plain;

/// The beginning of the code of the row of a program in the tree: its place among the programs follows.
pub(crate) const PROGRAM_ROW: &str = "programs-program-";
/// The beginning of the code of the row of a file in the tree: its place among the files of every program follows.
pub(crate) const FILE_ROW: &str = "programs-file-";

/// What the tree is laid from.
#[derive(Clone, Copy)]
pub(crate) struct TreeOf<'a> {
    /// The section the programs are of.
    pub(crate) section: &'a CamSection,
    /// Its programs as they are written.
    pub(crate) plans: &'a [ProgramPlan],
    /// The programs made.
    pub(crate) made: &'a ProgramsMade,
    /// How every file stands, in order; `None` while it is being looked at.
    pub(crate) stands: Option<&'a [FileStands]>,
    /// The row chosen.
    pub(crate) shown: Option<Shown>,
}

/// THE ITEMS OF THE TREE: each program, its files under it with their O-number and how they stand; a program says the
/// worst of its files.
pub(crate) fn tree_items(tree: TreeOf<'_>) -> Vec<ListItem> {
    let mut items = Vec::new();
    let names = operation_names(tree.section);
    // the places of the programs and of the files among every file, as their rows are numbered
    let mut index: usize = 0;
    let mut place: u64 = 0;
    while let Some(program) = tree.made.programs.get(index) {
        let at_program = u64::try_from(index);
        index += 1;
        let Some(held) = record_of(tree.section, tree.plans, program.of) else { continue };
        let Some(id) = at_program.ok().and_then(|at| RowCode::numbered(PROGRAM_ROW, at)) else { continue };
        let mut row = plain(id, program_name(tree.section, &held));
        row.lit = crate::window_rows::lit_for(&Shown::Program(program.of), tree.shown.as_ref());
        row.extras.place = if program.files.is_empty() { ItemPlace::at(0) } else { ItemPlace::over(0) };
        row.extras.cells =
            vec![qymcad_tool::ItemCell { words: number_words(held.number.get()), hint: None, order: None }];
        let mut worst: Option<ItemState> = None;
        let mut under = Vec::new();
        for file in &program.files {
            let at = place;
            place += 1;
            let stands = usize::try_from(at).ok().and_then(|at| tree.stands?.get(at).copied());
            let Some(id) = RowCode::numbered(FILE_ROW, at) else { continue };
            let state = state_of(file, stands);
            if worst.as_ref().is_none_or(|was| rank(state.state) > rank(was.state)) {
                worst = Some(state.clone());
            }
            let text = match &file.made {
                Ok(bytes) => Phrase::new(key!("choice-named"))
                    .with("name", Arg::Text(bytes.file.stem.with_extension(&bytes.file.extension))),
                Err(_) => names.get(&file.operation).map_or_else(
                    || Phrase::new(key!("cam-cell-none")),
                    |name| crate::output::cut_name(name.clone(), file.cut),
                ),
            };
            let mut item = plain(id, text);
            item.lit = crate::window_rows::lit_for(
                &Shown::File(FileAt { of: program.of, operation: file.operation, cut: file.cut }),
                tree.shown.as_ref(),
            );
            item.extras.place = ItemPlace::at(1);
            item.extras.state = Some(state);
            if let Ok(bytes) = &file.made {
                item.extras.cells =
                    vec![qymcad_tool::ItemCell { words: number_words(bytes.number), hint: None, order: None }];
            }
            under.push(item);
        }
        row.extras.state = worst;
        items.push(row);
        items.extend(under);
    }
    items
}

/// The words of an O-number.
fn number_words(number: u32) -> Phrase {
    Phrase::new(key!("cam-program-o-number")).with("number", Arg::count(number))
}

/// How a file stands, said on its row: written, out of date, changed outside the program, never written, refused with
/// why, or no folder yet.
fn state_of(file: &FileMade, stands: Option<FileStands>) -> ItemState {
    let says = |state, word| ItemState { state, said: Phrase::new(word) };
    if let Err(why) = &file.made {
        return ItemState { state: WorkState::Refused, said: why.clone() };
    }
    match stands {
        Some(FileStands::Written) => says(WorkState::Ready, key!("cam-program-written")),
        Some(FileStands::OutOfDate) => says(WorkState::Outdated, key!("cam-program-out-of-date")),
        Some(FileStands::ChangedOutside) => says(WorkState::Warned, key!("cam-program-changed-outside")),
        Some(FileStands::NotWritten) => says(WorkState::Warned, key!("cam-program-not-written")),
        Some(FileStands::NoFolder) => says(WorkState::Warned, key!("cam-programs-folder-none")),
        Some(FileStands::Refused) => says(WorkState::Refused, key!("cam-program-refused")),
        None => says(WorkState::Computing, key!("cam-programs-making")),
    }
}

/// How much a state of a file says over another: what its program says of them.
fn rank(state: WorkState) -> u8 {
    match state {
        WorkState::Suppressed => 0,
        WorkState::Ready => 1,
        WorkState::Computing => 2,
        WorkState::Warned => 3,
        WorkState::Outdated => 4,
        WorkState::Refused => 5,
    }
}
