//! THE PROGRAMS OF THE SECTION AS RECORDS: a program number is taken from 1 to 99 999 and its files count up from it
//! without passing it; a folder of programs is read only as one beside the project and finds the folder it names; a
//! setup with no program made is written whole, numbered by the place of each operation in the plan; a program added,
//! changed and removed is one step each, leaves the rows and the setups as they were and reads back from its bytes;
//! rows that leave a setup leave its programs; after any seeded sequence of steps the programs as written agree with
//! the records; every refusal of a program is met where its check says; a section with programs and a folder reads
//! back as written, and one without them writes neither field; and the programs of a plan four times as long are read
//! by four times the work.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::path::{Path, PathBuf};

use common::{SetUp, kit_of, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    Applied, CamOp, CamOperation, CamRefusal, CamSection, FolderChosen, KitAsk, Made, MoveAsk, NcProgram, OperationId,
    ProgramChangeAsk, ProgramFile, ProgramId, ProgramNumber, ProgramOf, ProgramOps, ProgramUnread, ProgramsFolder,
    RecordOp, RowPlace, RowUse, RowsCarryAsk, RowsUseAsk, Setup, SetupAsk, SetupCopyAsk, SetupId, apply, check,
    read_section, write_section,
};
use qymcad_doc::Name;
use qymcad_math::work::{WorkKind, counted};

/// The number before the first file of a setup with no program made: the file at the place `n` of the plan (from 1) is
/// `1000 + n`, the numbers a setup was written under before programs were records.
const FIRST_IMPLICIT: u32 = 1000;

/// A section of three setups - one of each part, one of both - with two contours on the first and one on the second.
struct Plan {
    /// The section, its parts and the setups of each part.
    held: SetUp,
    /// The setup of both parts: rows carried there leave the setup of their part.
    both: SetupId,
    /// The first contour of the first setup.
    first: OperationId,
    /// The second contour of the first setup.
    second: OperationId,
    /// The contour of the second setup.
    third: OperationId,
}

/// The plan of [`Plan`].
fn plan() -> Plan {
    let mut held = set_up(2);
    let add = CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(held.parts.clone())))));
    let applied = apply(&held.section, &add).expect("a setup of both parts");
    held.section = applied.section;
    let Made::Setup(both) = applied.made else { panic!("a setup made") };
    let first = held.add_row(RecordOp::AddOperation(Box::new(held.contour(0))));
    let second = held.add_row(RecordOp::AddOperation(Box::new(held.contour(0))));
    let third = held.add_row(RecordOp::AddOperation(Box::new(held.contour(1))));
    Plan { held, both, first, second, third }
}

/// `op` applied to `section`, which must take it.
fn step(section: &CamSection, op: RecordOp) -> Applied {
    apply(section, &CamOp::Record(op)).expect("the step is taken")
}

/// The file of `operation` at `place` of its program, under `number`.
fn file(operation: OperationId, place: usize, number: Option<u32>) -> ProgramFile {
    ProgramFile { operation, cut: qymcad_cam::CopyCut::Every, place, number }
}

/// A program of `setup` writing `ops` under `number`, named by its setup.
fn program_of(setup: SetupId, ops: ProgramOps, number: u32) -> NcProgram {
    NcProgram { name: None, setup, ops, number: ProgramNumber::new(number).expect("a number a program takes") }
}

/// THE PROGRAMS AS WRITTEN AGREE WITH THE RECORDS: setup by setup in their order, the ones made of a setup, or the one
/// that stands for it when none is; every file an operation worked of its setup, in the order of the plan, numbered
/// by its place; every chosen operation one of its program's setup; and the section reads back from its bytes, the
/// read checking every program whole.
fn assert_plans_hold(section: &CamSection) {
    let plans = section.program_plans();
    let mut wanted: Vec<ProgramOf> = Vec::new();
    for setup in section.setups() {
        let made: Vec<ProgramId> = section.programs_of(setup.id).map(|entry| entry.id).collect();
        if made.is_empty() {
            wanted.push(ProgramOf::Implicit(setup.id));
        } else {
            wanted.extend(made.into_iter().map(ProgramOf::Made));
        }
    }
    let of: Vec<ProgramOf> = plans.iter().map(|plan| plan.of).collect();
    assert_eq!(of, wanted, "the programs as written, setup by setup");
    let in_plan: Vec<OperationId> = section.operations().map(|entry| entry.id).collect();
    for plan in &plans {
        let worked = section.worked_in(plan.setup).map(|entry| entry.id);
        match plan.of {
            ProgramOf::Implicit(setup) => {
                assert_eq!(setup, plan.setup, "the setup of a whole setup written");
                let ops: Vec<OperationId> = plan.files.iter().map(|file| file.operation).collect();
                assert_eq!(ops, worked.collect::<Vec<OperationId>>(), "the files of a whole setup");
                let in_setup: Vec<OperationId> = section.operations_of(setup).map(|entry| entry.id).collect();
                for file in &plan.files {
                    let place = in_setup.iter().position(|id| *id == file.operation).expect("of its setup");
                    assert_eq!(file.place, place, "the place of a file among the operations of its setup");
                    let at = in_plan.iter().position(|id| *id == file.operation).expect("in the plan");
                    let number = u32::try_from(at + 1).ok().map(|n| FIRST_IMPLICIT + n);
                    assert_eq!(file.number, number, "the number of a file of a whole setup");
                }
            }
            ProgramOf::Made(id) => {
                let program = section.program(id).expect("a program made is held");
                assert_eq!(program.setup, plan.setup, "the setup of a program");
                if let ProgramOps::Chosen(ids) = &program.ops {
                    assert!(!ids.is_empty(), "a program of chosen operations with none chosen");
                    for chosen in ids {
                        let op = section.operation(*chosen).expect("a chosen operation is held");
                        assert_eq!(op.setup, program.setup, "a chosen operation of another setup");
                    }
                }
                let written = |op: &OperationId| match &program.ops {
                    ProgramOps::Whole => true,
                    ProgramOps::Chosen(ids) => ids.contains(op),
                };
                let ops: Vec<OperationId> = worked.filter(written).collect();
                let files: Vec<OperationId> = plan.files.iter().map(|file| file.operation).collect();
                assert_eq!(files, ops, "the files of a program");
                for (place, file) in plan.files.iter().enumerate() {
                    assert_eq!(file.place, place, "the place of a file of a program");
                    assert_eq!(file.number, program.number.at(place), "the number of a file of a program");
                }
            }
        }
    }
    let bytes = write_section(section).expect("written");
    assert_eq!(read_section(&bytes).expect("read back"), *section, "the section read back");
}

/// The operations of `section` with their ids, in the order of the plan: what a step on a program leaves alone.
struct Rows {
    /// The ids.
    ids: Vec<OperationId>,
    /// The operations.
    ops: Vec<CamOperation>,
    /// The setups.
    setups: Vec<Setup>,
}

/// The rows and the setups of `section`.
fn rows_of(section: &CamSection) -> Rows {
    Rows {
        ids: section.operations().map(|entry| entry.id).collect(),
        ops: section.operations().map(|entry| entry.op.clone()).collect(),
        setups: section.setups().map(|entry| entry.setup.clone()).collect(),
    }
}

/// THE STEP `op` ON A PROGRAM, ONE UNDO STEP: taken from `before`, it leaves the rows and the setups as they were, its
/// bytes read back into the section after it, the same step taken again from `before` (a redo) makes the same section,
/// and `before` - what an undo puts back - reads back from its own bytes.
fn program_step(before: &CamSection, op: RecordOp) -> Applied {
    assert_eq!(check(before, &CamOp::Record(op.clone())), None, "the step is taken");
    let applied = step(before, op.clone());
    assert_ne!(applied.section, *before, "the step changes the section");
    let kept = rows_of(before);
    let now = rows_of(&applied.section);
    assert_eq!(now.ids, kept.ids, "a step on a program moves no row");
    assert_eq!(now.ops, kept.ops, "a step on a program changes no operation");
    assert_eq!(now.setups, kept.setups, "a step on a program changes no setup");
    assert_eq!(read_section(&applied.change.main).expect("its bytes"), applied.section, "the bytes of the step");
    assert_eq!(step(before, op).section, applied.section, "the step taken again");
    let undone = read_section(&write_section(before).expect("written")).expect("read back");
    assert_eq!(undone, *before, "the section an undo puts back");
    assert_plans_hold(&applied.section);
    applied
}

proptest! {
    /// A PROGRAM NUMBER IS 1 TO 99 999, AND ITS FILES COUNT UP FROM IT WITHOUT PASSING IT: any number, any place.
    #[test]
    fn a_program_number_is_one_to_99999_and_its_files_count_up_from_it_without_passing_it(
        number in prop_oneof![0u32..=100_010, any::<u32>()],
        place in prop_oneof![0usize..=100_010, any::<usize>()],
    ) {
        let taken = ProgramNumber::new(number);
        prop_assert_eq!(taken.is_some(), (1..=ProgramNumber::LAST).contains(&number));
        prop_assert_eq!(ProgramNumber::try_from(number).ok(), taken);
        match taken {
            None => {
                prop_assert_eq!(ProgramNumber::try_from(number), Err(ProgramUnread::Number { number }));
            }
            Some(taken) => {
                prop_assert_eq!(taken.get(), number);
                prop_assert_eq!(u32::from(taken), number);
                let wanted = u64::from(number).saturating_add(u64::try_from(place).unwrap_or(u64::MAX));
                let counted = (wanted <= u64::from(ProgramNumber::LAST)).then(|| u32::try_from(wanted).ok()).flatten();
                prop_assert_eq!(taken.at(place), counted, "the file at {} of {}", place, number);
            }
        }
    }

    /// A FOLDER BESIDE THE PROJECT READS BACK AS ITS SPELLING AND FINDS THE FOLDER IT NAMES: any depth of the project,
    /// any climb, any names down.
    #[test]
    fn a_folder_beside_the_project_reads_back_from_its_spelling_and_is_found_again_from_the_folder_it_names(
        depth in 1usize..=10,
        up in 0usize..=8,
        down in prop::collection::vec("[ab][a-o0-9_]{0,5}", 0..4),
    ) {
        let project: PathBuf = (0..depth).fold(PathBuf::from("/"), |at, n| at.join(format!("p{n}")));
        let spelled: Vec<String> = std::iter::repeat_n("..".to_owned(), up).chain(down.iter().cloned()).collect();
        let text = if spelled.is_empty() { ".".to_owned() } else { spelled.join("/") };
        let folder = ProgramsFolder::parse(&text).expect("a folder beside the project");
        prop_assert_eq!(String::from(folder.clone()), text.clone(), "its spelling");
        prop_assert_eq!(ProgramsFolder::try_from(text.clone()), Ok(folder.clone()));
        let under = folder.under(&project);
        if up > depth {
            prop_assert_eq!(under, None, "a climb past the root");
        } else {
            let climbed = (0..depth - up).fold(PathBuf::from("/"), |at, n| at.join(format!("p{n}")));
            let wanted = down.iter().fold(climbed, |at, name| at.join(name));
            prop_assert_eq!(under.clone(), Some(wanted), "the folder it names");
            let found = ProgramsFolder::beside(FolderChosen { project: &project, chosen: &under.expect("a folder") });
            prop_assert_eq!(found, Some(folder), "the folder found again from where it is");
        }
    }
}

/// A folder typed and how it reads: its spelling, or refused.
struct Typed {
    /// What is typed.
    text: &'static str,
    /// Its spelling once read; `None`: refused.
    read: Option<&'static str>,
}

/// Every kind of folder typed: plain names, climbs, the folder of the project itself, separators of both systems, an
/// absolute path, a drive, a server, a detour, a climb past eight, names no file takes.
const TYPED: &[Typed] = &[
    Typed { text: "NC", read: Some("NC") },
    Typed { text: "../out/NC", read: Some("../out/NC") },
    Typed { text: "", read: Some(".") },
    Typed { text: ".", read: Some(".") },
    Typed { text: "NC/.", read: Some("NC") },
    Typed { text: "./NC//sub/", read: Some("NC/sub") },
    Typed { text: "NC\\sub", read: Some("NC/sub") },
    Typed { text: "Программы", read: Some("Программы") },
    Typed { text: "../../../../../../../../x", read: Some("../../../../../../../../x") },
    Typed { text: "../../../../../../../../../x", read: None },
    Typed { text: "a/../b", read: None },
    Typed { text: "/abs/NC", read: None },
    Typed { text: "\\abs\\NC", read: None },
    Typed { text: "\\\\server\\share", read: None },
    Typed { text: "C:/NC", read: None },
    Typed { text: "C:NC", read: None },
    Typed { text: "...", read: None },
    Typed { text: "a*b", read: None },
    Typed { text: " NC", read: None },
    Typed { text: "CON", read: None },
];

/// A FOLDER OF PROGRAMS IS READ ONLY AS ONE BESIDE THE PROJECT, every one spelled one way: a table over every kind of
/// folder typed; the same refusals from a file, and the folder found under a project and past its root.
#[test]
fn a_folder_of_programs_is_read_only_as_one_beside_the_project_and_spelled_one_way() {
    for typed in TYPED {
        let read = ProgramsFolder::parse(typed.text);
        assert_eq!(read.clone().map(String::from).as_deref(), typed.read, "{:?}", typed.text);
        let from_file = ProgramsFolder::try_from(typed.text.to_owned());
        assert_eq!(from_file.ok(), read, "{:?} read from a file", typed.text);
    }
    assert_eq!(ProgramsFolder::try_from("/abs".to_owned()), Err(ProgramUnread::Folder));
    let project = Path::new("/home/someone/parts");
    let out = ProgramsFolder::parse("../out/NC").expect("beside");
    assert_eq!(out.under(project), Some(PathBuf::from("/home/someone/out/NC")));
    let past = ProgramsFolder::parse("../../../NC").expect("beside");
    assert_eq!(past.under(Path::new("/home")), None, "a climb past the root");
    assert_eq!(
        ProgramsFolder::beside(FolderChosen { project, chosen: Path::new("relative/NC") }),
        None,
        "nothing shared"
    );
}

/// A SETUP WITH NO PROGRAM MADE IS WRITTEN WHOLE, numbered as a setup was before programs were records: each file the
/// place of its operation among those of its setup, the number 1000 and its place in the plan; an operation left out
/// writes no file and keeps the numbers of the others; a new program is offered the number past the last written.
#[test]
fn a_setup_with_no_program_made_is_written_whole_numbered_by_its_place_in_the_plan() {
    let Plan { held, both, first, second, third } = plan();
    let plans = held.section.program_plans();
    assert_eq!(plans.len(), 3, "one program a setup");
    assert_eq!(plans[0].files, vec![file(first, 0, Some(1001)), file(second, 1, Some(1002))]);
    assert_eq!(plans[1].files, vec![file(third, 0, Some(1003))]);
    assert_eq!(plans[2].of, ProgramOf::Implicit(both));
    assert!(plans[2].files.is_empty(), "a setup of no operation writes no file");
    assert_eq!(held.section.next_program_number().get(), 1004);
    assert_plans_hold(&held.section);
    let left = step(&held.section, RecordOp::UseRows(RowsUseAsk { rows: vec![first], used: RowUse::Suppressed }));
    let plans = left.section.program_plans();
    assert_eq!(plans[0].files, vec![file(second, 1, Some(1002))], "an operation left out keeps the place");
    assert_eq!(plans[1].files, vec![file(third, 0, Some(1003))]);
    assert_plans_hold(&left.section);
    let empty = CamSection::default();
    assert!(empty.program_plans().is_empty(), "a section of no setup writes nothing");
    assert_eq!(empty.next_program_number().get(), FIRST_IMPLICIT + 1);
}

/// A PROGRAM ADDED, CHANGED AND REMOVED IS ONE STEP EACH: each leaves the rows and the setups as they were and reads
/// back from its bytes; while a program is made of a setup it stands in place of the whole setup, writing only what it
/// chose in the order of the plan from its own number; once removed, the setup is written whole as before.
#[test]
fn a_program_added_changed_and_removed_is_one_step_each_and_leaves_the_rows_as_they_were() {
    let Plan { held, first, second, .. } = plan();
    let start = held.section.clone();
    let setup = held.setups[0];
    // chosen against the order of the plan: written in the order of the plan
    let asked = program_of(setup, ProgramOps::Chosen(vec![second, first]), 2000);
    let made = program_step(&start, RecordOp::AddProgram(asked.clone()));
    let Made::Program(id) = made.made else { panic!("a program made") };
    assert_eq!(made.section.program(id), Some(&asked));
    let plans = made.section.program_plans();
    assert_eq!(plans[0].of, ProgramOf::Made(id), "the program stands in place of the whole setup");
    let wanted = vec![file(first, 0, Some(2000)), file(second, 1, Some(2001))];
    assert_eq!(plans[0].files, wanted, "in the order of the plan");
    assert_eq!(made.section.next_program_number().get(), 2002, "past the last number written");
    // every change of a program: its name, its operations, its number
    let changes = [
        NcProgram { name: Some(Name::Given("Top side".to_owned())), ..asked.clone() },
        NcProgram { ops: ProgramOps::Chosen(vec![second]), ..asked.clone() },
        NcProgram { ops: ProgramOps::Whole, ..asked.clone() },
        program_of(setup, ProgramOps::Whole, ProgramNumber::LAST),
    ];
    let mut section = made.section.clone();
    for program in changes {
        let ask = ProgramChangeAsk { id, program: program.clone() };
        let stepped = program_step(&section, RecordOp::ChangeProgram(ask));
        assert_eq!(stepped.made, Made::Program(id));
        assert_eq!(stepped.section.program(id), Some(&program));
        section = stepped.section;
    }
    // a file past the widest number has none
    let last = section.program_plans();
    assert_eq!(last[0].files, vec![file(first, 0, Some(ProgramNumber::LAST)), file(second, 1, None)]);
    let removed = program_step(&section, RecordOp::RemoveProgram(id));
    assert_eq!(removed.made, Made::Nothing);
    assert_eq!(removed.section.program(id), None);
    assert_eq!(removed.section.program_plans(), start.program_plans(), "the setup written whole as before");
}

/// ROWS THAT LEAVE A SETUP LEAVE ITS PROGRAMS: a row taken out or carried into another setup leaves the programs that
/// chose it, a program left with none goes and its setup is written whole again, and a setup taken out takes its
/// programs with it; the programs agree with the records after every step.
#[test]
fn rows_that_leave_a_setup_leave_its_programs_and_a_program_left_with_none_goes() {
    let Plan { held, both, first, second, .. } = plan();
    let both_rows = program_of(held.setups[0], ProgramOps::Chosen(vec![first, second]), 2000);
    let made = step(&held.section, RecordOp::AddProgram(both_rows));
    let Made::Program(chosen) = made.made else { panic!("a program made") };
    let whole = step(&made.section, RecordOp::AddProgram(program_of(held.setups[1], ProgramOps::Whole, 3000)));
    let Made::Program(whole_id) = whole.made else { panic!("a program made") };
    assert_plans_hold(&whole.section);
    let removed = step(&whole.section, RecordOp::RemoveRows(vec![second]));
    let held_now = removed.section.program(chosen).expect("the program stays").ops.clone();
    assert_eq!(held_now, ProgramOps::Chosen(vec![first]), "a row taken out leaves the program");
    assert_plans_hold(&removed.section);
    let carried = step(&removed.section, RecordOp::CarryRows(RowsCarryAsk { rows: vec![first], setup: both }));
    assert_eq!(carried.section.program(chosen), None, "a program left with none goes");
    assert_eq!(carried.section.program_plans()[0].of, ProgramOf::Implicit(held.setups[0]));
    assert_plans_hold(&carried.section);
    let gone = step(&carried.section, RecordOp::RemoveSetup(held.setups[1]));
    assert_eq!(gone.section.program(whole_id), None, "the programs of a setup taken out go with it");
    assert_plans_hold(&gone.section);
}

/// A PROGRAM MADE KEEPS ITS NUMBERS WHEN ROWS OF THE PLAN MOVE: its first file is written under its own number
/// whatever the order of the plan, the files following the order.
#[test]
fn a_program_made_keeps_its_numbers_when_rows_of_the_plan_move() {
    let Plan { held, first, second, third, .. } = plan();
    let made = step(&held.section, RecordOp::AddProgram(program_of(held.setups[0], ProgramOps::Whole, 2000)));
    let ask = MoveAsk { id: second, onto: first, place: RowPlace::Before };
    let moved = step(&made.section, RecordOp::MoveOperation(ask));
    let plans = moved.section.program_plans();
    assert_eq!(plans[0].files, vec![file(second, 0, Some(2000)), file(first, 1, Some(2001))]);
    assert_eq!(plans[1].files, vec![file(third, 0, Some(1003))], "a whole setup numbered by its place in the plan");
    assert_plans_hold(&moved.section);
}

/// A step on the programs drawn by the seed; the picks are taken modulo what the section holds when it is taken.
#[derive(Clone, Debug)]
enum Drawn {
    /// A program of a whole setup, under the number offered.
    AddWhole { setup: usize },
    /// A program of the operations of a setup picked by the bits of `pick`, under the number offered.
    AddChosen { setup: usize, pick: u8 },
    /// A program given another number.
    Renumber { program: usize, number: u32 },
    /// A program taken out.
    RemoveProgram { program: usize },
    /// A row taken out.
    RemoveRow { row: usize },
    /// A row carried into the setup of both parts.
    CarryRow { row: usize },
    /// A row left out.
    LeaveOut { row: usize },
    /// A row carried before another.
    MoveRow { row: usize, onto: usize },
    /// A contour of a part added to its setup.
    AddContour { part: usize },
    /// A setup taken out.
    RemoveSetup { setup: usize },
    /// A machine chosen for the project, its copy marked by the number.
    ChooseKit { mark: u8 },
    /// A row copied after itself.
    CopyRow { row: usize },
    /// A setup copied with its rows.
    CopySetup { setup: usize },
}

/// The steps a seed draws.
fn drawn() -> impl Strategy<Value = Drawn> {
    prop_oneof![
        3 => any::<usize>().prop_map(|setup| Drawn::AddWhole { setup }),
        3 => (any::<usize>(), any::<u8>()).prop_map(|pair| Drawn::AddChosen { setup: pair.0, pick: pair.1 }),
        2 => (any::<usize>(), 1u32..=ProgramNumber::LAST)
            .prop_map(|pair| Drawn::Renumber { program: pair.0, number: pair.1 }),
        1 => any::<usize>().prop_map(|program| Drawn::RemoveProgram { program }),
        1 => any::<usize>().prop_map(|row| Drawn::RemoveRow { row }),
        2 => any::<usize>().prop_map(|row| Drawn::CarryRow { row }),
        1 => any::<usize>().prop_map(|row| Drawn::LeaveOut { row }),
        2 => (any::<usize>(), any::<usize>()).prop_map(|pair| Drawn::MoveRow { row: pair.0, onto: pair.1 }),
        2 => any::<usize>().prop_map(|part| Drawn::AddContour { part }),
        1 => any::<usize>().prop_map(|setup| Drawn::RemoveSetup { setup }),
        1 => any::<u8>().prop_map(|mark| Drawn::ChooseKit { mark }),
        2 => any::<usize>().prop_map(|row| Drawn::CopyRow { row }),
        1 => any::<usize>().prop_map(|setup| Drawn::CopySetup { setup }),
    ]
}

/// The step `drawn` asked of `held` and the plan of setups `setups`; `None` when the section holds nothing to pick.
fn asked(held: &SetUp, setups: &[SetupId], drawn: &Drawn) -> Option<RecordOp> {
    let section = &held.section;
    let rows: Vec<OperationId> = section.operations().map(|entry| entry.id).collect();
    let programs: Vec<ProgramId> = section.programs().map(|entry| entry.id).collect();
    let pick = |ids: &[OperationId], at: usize| ids.get(at % ids.len().max(1)).copied();
    let setup = |at: usize| setups.get(at % setups.len().max(1)).copied();
    let number = section.next_program_number().get();
    Some(match drawn {
        Drawn::AddWhole { setup: at } => RecordOp::AddProgram(program_of(setup(*at)?, ProgramOps::Whole, number)),
        Drawn::AddChosen { setup: at, pick: bits } => {
            let setup = setup(*at)?;
            let of_setup = section.operations_of(setup).map(|entry| entry.id);
            let chosen = of_setup.enumerate().filter(|one| bits & (1 << (one.0 % 8)) != 0).map(|one| one.1).collect();
            RecordOp::AddProgram(program_of(setup, ProgramOps::Chosen(chosen), number))
        }
        Drawn::Renumber { program, number } => {
            let id = *programs.get(program % programs.len().max(1))?;
            let held = section.program(id)?.clone();
            let program = NcProgram { number: ProgramNumber::new(*number)?, ..held };
            RecordOp::ChangeProgram(ProgramChangeAsk { id, program })
        }
        Drawn::RemoveProgram { program } => RecordOp::RemoveProgram(*programs.get(program % programs.len().max(1))?),
        Drawn::RemoveRow { row } => RecordOp::RemoveRows(vec![pick(&rows, *row)?]),
        Drawn::CarryRow { row } => {
            RecordOp::CarryRows(RowsCarryAsk { rows: vec![pick(&rows, *row)?], setup: *setups.last()? })
        }
        Drawn::LeaveOut { row } => {
            RecordOp::UseRows(RowsUseAsk { rows: vec![pick(&rows, *row)?], used: RowUse::Suppressed })
        }
        Drawn::MoveRow { row, onto } => RecordOp::MoveOperation(MoveAsk {
            id: pick(&rows, *row)?,
            onto: pick(&rows, *onto)?,
            place: RowPlace::Before,
        }),
        Drawn::AddContour { part } => RecordOp::AddOperation(Box::new(held.contour(part % held.parts.len()))),
        Drawn::RemoveSetup { setup: at } => RecordOp::RemoveSetup(setup(*at)?),
        Drawn::ChooseKit { mark } => RecordOp::ChooseKit(KitAsk::Machine(kit_of(*mark))),
        Drawn::CopyRow { row } => RecordOp::DuplicateRow(pick(&rows, *row)?),
        Drawn::CopySetup { setup: at } => RecordOp::DuplicateSetup(SetupCopyAsk { id: setup(*at)?, kit: None }),
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 96, ..ProptestConfig::default() })]

    /// EVERY PROGRAM STANDS WHOLE AFTER ANY STEP: over seeded sequences of steps on programs and on the rows of the
    /// plan, each step taken or refused as its check says, the programs as written agree with the records after every
    /// one, and every step on a program alone leaves the rows as they were.
    #[test]
    fn the_programs_as_written_agree_with_the_records_after_every_step_of_a_seeded_sequence(
        steps in prop::collection::vec(drawn(), 1..24),
    ) {
        let Plan { mut held, .. } = plan();
        for drawn in &steps {
            // the copies of setups are picked with the setups they were made of
            let setups: Vec<SetupId> = held.section.setups().map(|entry| entry.id).collect();
            let Some(op) = asked(&held, &setups, drawn) else { continue };
            let refused = check(&held.section, &CamOp::Record(op.clone()));
            match apply(&held.section, &CamOp::Record(op.clone())) {
                Ok(applied) => {
                    prop_assert_eq!(refused, None, "a step taken that its check refuses");
                    let on_program = matches!(
                        op,
                        RecordOp::AddProgram(_) | RecordOp::ChangeProgram(_) | RecordOp::RemoveProgram(_)
                    );
                    if on_program {
                        program_step(&held.section, op);
                    }
                    held.section = applied.section;
                }
                Err(refusal) => prop_assert_eq!(refused, Some(refusal), "a step refused other than its check says"),
            }
            assert_plans_hold(&held.section);
        }
    }
}

/// A step on a program refused, and why.
struct Refused {
    /// What is checked.
    what: &'static str,
    /// The section it is asked of.
    on: CamSection,
    /// The step.
    op: RecordOp,
    /// Why it is refused.
    refusal: CamRefusal,
}

/// EVERY REFUSAL OF A PROGRAM IS MET WHERE ITS CHECK SAYS AND CHANGES NOTHING: a table over every refusal of adding,
/// changing and removing a program and of choosing the folder.
#[test]
#[expect(clippy::too_many_lines, reason = "one table of every refusal of a program, a row each")]
fn every_refusal_of_a_program_is_met_where_its_check_says_and_changes_nothing() {
    let Plan { held, first, third, .. } = plan();
    let setup = held.setups[0];
    let base = held.section.clone();
    let whole = program_of(setup, ProgramOps::Whole, 2000);
    let made = step(&base, RecordOp::AddProgram(whole.clone()));
    let Made::Program(id) = made.made else { panic!("a program made") };
    let folder = ProgramsFolder::parse("NC").expect("beside");
    let chosen = step(&made.section, RecordOp::ChooseFolder(folder.clone())).section;
    let gone_setup = SetupId::of_raw(9_999);
    let gone_op = OperationId::of_raw(9_999);
    let gone_program = ProgramId::of_raw(9_999);
    let named = |name: &str| NcProgram { name: Some(Name::Given(name.to_owned())), ..whole.clone() };
    let change = |program: NcProgram| RecordOp::ChangeProgram(ProgramChangeAsk { id, program });
    let table = vec![
        Refused {
            what: "a program of a setup gone",
            on: base.clone(),
            op: RecordOp::AddProgram(program_of(gone_setup, ProgramOps::Whole, 2000)),
            refusal: CamRefusal::NoSuchSetup { setup: gone_setup },
        },
        Refused {
            what: "a blank name",
            on: base.clone(),
            op: RecordOp::AddProgram(named("")),
            refusal: CamRefusal::NameBlank,
        },
        Refused {
            what: "a name of two lines",
            on: base.clone(),
            op: RecordOp::AddProgram(named("top\nside")),
            refusal: CamRefusal::NameBlank,
        },
        Refused {
            what: "none chosen",
            on: base.clone(),
            op: RecordOp::AddProgram(program_of(setup, ProgramOps::Chosen(Vec::new()), 2000)),
            refusal: CamRefusal::ProgramEmpty,
        },
        Refused {
            what: "an operation of another setup chosen",
            on: base.clone(),
            op: RecordOp::AddProgram(program_of(setup, ProgramOps::Chosen(vec![first, third]), 2000)),
            refusal: CamRefusal::OperationNotOfSetup { operation: third, setup },
        },
        Refused {
            what: "an operation gone chosen",
            on: base.clone(),
            op: RecordOp::AddProgram(program_of(setup, ProgramOps::Chosen(vec![gone_op]), 2000)),
            refusal: CamRefusal::NoSuchOperation { operation: gone_op },
        },
        Refused {
            what: "a program gone changed",
            on: made.section.clone(),
            op: RecordOp::ChangeProgram(ProgramChangeAsk { id: gone_program, program: whole.clone() }),
            refusal: CamRefusal::NoSuchProgram { program: gone_program },
        },
        Refused {
            what: "a program changed to what it is",
            on: made.section.clone(),
            op: change(whole.clone()),
            refusal: CamRefusal::ProgramUnchanged { program: id },
        },
        Refused {
            what: "a program moved into another setup",
            on: made.section.clone(),
            op: change(program_of(held.setups[1], ProgramOps::Whole, 2000)),
            refusal: CamRefusal::ProgramSetupChanged { program: id },
        },
        Refused {
            what: "a program changed to none chosen",
            on: made.section.clone(),
            op: change(program_of(setup, ProgramOps::Chosen(Vec::new()), 2000)),
            refusal: CamRefusal::ProgramEmpty,
        },
        Refused {
            what: "a program changed to a blank name",
            on: made.section.clone(),
            op: change(named("")),
            refusal: CamRefusal::NameBlank,
        },
        Refused {
            what: "a program gone removed",
            on: made.section.clone(),
            op: RecordOp::RemoveProgram(gone_program),
            refusal: CamRefusal::NoSuchProgram { program: gone_program },
        },
        Refused {
            what: "the folder chosen again",
            on: chosen.clone(),
            op: RecordOp::ChooseFolder(folder),
            refusal: CamRefusal::FolderUnchanged,
        },
    ];
    for row in table {
        let op = CamOp::Record(row.op);
        assert_eq!(check(&row.on, &op), Some(row.refusal), "{}: the check", row.what);
        assert_eq!(apply(&row.on, &op).err(), Some(row.refusal), "{}: the step", row.what);
    }
    // the same steps taken where they hold: a check of a program refuses only what it says
    let other = ProgramsFolder::parse("../NC").expect("beside");
    assert_eq!(check(&chosen, &CamOp::Record(RecordOp::ChooseFolder(other))), None);
    assert_eq!(check(&made.section, &CamOp::Record(RecordOp::RemoveProgram(id))), None);
}

/// The rows of the plan walked to read the programs of a plan of `count` contours in one setup.
fn walked_of(count: usize) -> u64 {
    let mut held = set_up(1);
    for _ in 0..count {
        held.add_row(RecordOp::AddOperation(Box::new(held.contour(0))));
    }
    let read = counted(|| held.section.program_plans());
    let files: usize = read.answer.iter().map(|plan| plan.files.len()).sum();
    assert_eq!(files, count, "a file for each operation");
    read.work.of(WorkKind::PlanRowWalked)
}

/// THE PROGRAMS OF A PLAN ARE READ IN WALKS OF IT, NOT IN A WALK FOR EACH OPERATION: a plan four times as long takes
/// four times the rows walked.
#[test]
fn the_programs_of_a_plan_four_times_as_long_walk_four_times_the_rows() {
    for count in [4, 16, 64] {
        let few = walked_of(count);
        let many = walked_of(4 * count);
        assert!(few > 0, "GUARD: no row of the plan is counted");
        assert!(many <= 4 * few, "{count} contours walk {few} rows, {} walk {many}", 4 * count);
    }
}

/// A SECTION WITH PROGRAMS AND A FOLDER READS BACK AS WRITTEN; ONE WITHOUT THEM WRITES NEITHER FIELD, as a file before
/// programs; a number no program takes or a folder not beside the project written in a file is refused where it
/// enters.
#[test]
fn a_section_with_programs_and_a_folder_reads_back_as_written_and_one_without_writes_neither() {
    let Plan { held, first, .. } = plan();
    let text = |section: &CamSection| String::from_utf8(write_section(section).expect("written")).expect("text");
    let before = text(&held.section);
    assert!(!before.contains("programs:"), "no field of programs in a section of none:\n{before}");
    assert!(!before.contains("next_program:"), "no counter of programs in a section of none");
    assert!(!before.contains("folder:"), "no folder in a section of none");
    let program = NcProgram {
        name: Some(Name::Given("Top side".to_owned())),
        ..program_of(held.setups[0], ProgramOps::Chosen(vec![first]), 2345)
    };
    let made = step(&held.section, RecordOp::AddProgram(program));
    let whole = step(&made.section, RecordOp::AddProgram(program_of(held.setups[1], ProgramOps::Whole, 3456)));
    let folder = ProgramsFolder::parse("../out/NC").expect("beside");
    let chosen = step(&whole.section, RecordOp::ChooseFolder(folder.clone()));
    let written = text(&chosen.section);
    let read = read_section(written.as_bytes()).expect("read back");
    assert_eq!(read, chosen.section, "the section read back");
    assert_eq!(read.programs_folder(), Some(&folder));
    assert_eq!(read.programs().count(), 2);
    assert_eq!(read.program_plans(), chosen.section.program_plans(), "the programs as written, read back");
    assert_eq!(text(&read), written, "written again byte for byte");
    // refused where it enters: a number no program takes, a folder not beside the project
    let zero = written.replacen("number: 2345", "number: 0", 1);
    assert_ne!(zero, written, "the number stands in the file");
    assert!(read_section(zero.as_bytes()).is_err(), "a program number 0 read");
    let wide = written.replacen("number: 3456", "number: 100000", 1);
    assert_ne!(wide, written, "the second number stands in the file");
    assert!(read_section(wide.as_bytes()).is_err(), "a program number past the widest read");
    let absolute = written.replacen("\"../out/NC\"", "\"/out/NC\"", 1);
    assert_ne!(absolute, written, "the folder stands in the file");
    assert!(read_section(absolute.as_bytes()).is_err(), "an absolute folder read");
}
