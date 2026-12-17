//! THE ROWS OF THE PLAN AS THEY STAND: named, left out, copied, carried into another setup and taken out - what each
//! does to the plan, what is worked after it, and a file of none of it written as it was before any of it could be.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::sync::Arc;

use common::{SetUp, as_version, set_up};
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, KitBytes, KitPart, Made, ManualStep, OperationChangeAsk, OperationDraft,
    OperationId, OperationKind, PlanRow, RecordOp, RenameAsk, Renamed, ResourceText, RowUse, RowsCarryAsk, RowsUseAsk,
    SECTION_VERSION, Setup, SetupAsk, SetupCopyAsk, SetupId, StepWords, StepsAround, apply, check, kit_name,
    read_section, write_section,
};
use qymcad_doc::Name;
use qymcad_home::ResourceId;
use qymcad_math::Length;
use qymcad_toolpath::Coolant;

/// A plan of an operation, a manual step and another operation on the first setup, and a third setup that holds both
/// parts.
struct Plan {
    held: SetUp,
    rows: Vec<OperationId>,
    both: SetupId,
}

fn plan() -> Plan {
    let mut held = set_up(2);
    let words = StepWords::new("turn the clamp").expect("words");
    let step = RecordOp::AddManual(ManualStep { setup: held.setups[0], words });
    let cut = RecordOp::AddOperation(Box::new(held.contour(0)));
    let rows = [cut.clone(), step, cut].into_iter().map(|row| held.add_row(row)).collect();
    let add = CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(Setup::of(held.parts.clone()))));
    let applied = apply(&held.section, &add).expect("a setup of both parts");
    held.section = applied.section;
    let Made::Setup(both) = applied.made else { panic!("a setup made") };
    Plan { held, rows, both }
}

fn done(section: &CamSection, op: RecordOp) -> CamSection {
    apply(section, &CamOp::Record(op)).expect("done").section
}

fn rename(of: Renamed, name: &str) -> RecordOp {
    RecordOp::Rename(RenameAsk { of, name: name.to_owned() })
}

fn names(section: &CamSection) -> Vec<Option<Name>> {
    section.operations().map(|entry| entry.op.name.clone()).collect()
}

fn given(text: &str) -> Name {
    Name::Given(text.to_owned())
}

/// A name typed and what the first and the second copy of its operation are called.
struct Copied {
    name: &'static str,
    copies: [&'static str; 2],
}

#[test]
fn a_copy_of_a_named_operation_takes_the_next_free_number_and_one_of_no_name_takes_none() {
    let Plan { held, rows, .. } = plan();
    let copied = done(&held.section, RecordOp::DuplicateRow(rows[0]));
    let order: Vec<OperationId> = copied.rows().map(|entry| entry.id).collect();
    assert_eq!(order.len(), 4);
    assert_eq!([order[0], order[2]], [rows[0], rows[1]], "the copy does not stand after its row");
    assert_eq!(names(&copied), vec![None, None, None]);
    let cases = [
        Copied { name: "Slot", copies: ["Slot 2", "Slot 3"] },
        Copied { name: " Slot 7 ", copies: ["Slot 7 2", "Slot 7 3"] },
        Copied { name: "7", copies: ["7 2", "7 3"] },
        Copied { name: "Slot of 8 mm", copies: ["Slot of 8 mm 2", "Slot of 8 mm 3"] },
    ];
    for case in cases {
        let named = done(&held.section, rename(Renamed::Operation(rows[0]), case.name));
        let twice = done(&done(&named, RecordOp::DuplicateRow(rows[0])), RecordOp::DuplicateRow(rows[0]));
        // the last copy stands first after its row
        let wanted =
            vec![Some(given(case.name.trim())), Some(given(case.copies[1])), Some(given(case.copies[0])), None];
        assert_eq!(names(&twice), wanted, "{:?}", case.name);
    }
}

#[test]
fn a_row_left_out_is_kept_and_neither_worked_nor_said_and_its_use_outlives_a_change_of_it() {
    let Plan { held, rows, .. } = plan();
    let setup = held.setups[0];
    let leave = |ids: &[OperationId]| RecordOp::UseRows(RowsUseAsk { rows: ids.to_vec(), used: RowUse::Suppressed });
    let worked = |of: &CamSection| of.worked_in(setup).map(|entry| entry.id).collect::<Vec<_>>();
    assert_eq!(worked(&held.section), vec![rows[0], rows[2]], "GUARD: both are worked");
    let left = done(&held.section, leave(&rows[..1]));
    assert_eq!(worked(&left), vec![rows[2]]);
    assert_eq!(left.operations_of(setup).count(), 2, "the row left out is gone from the plan");
    // the step before the operation left out and the one after it are both said by the next worked
    assert_eq!(left.steps_around(rows[2]).before.len(), 1);
    assert_eq!(left.steps_around(rows[0]), StepsAround::default(), "a row left out takes the steps of a worked one");
    let back = RecordOp::UseRows(RowsUseAsk { rows: rows.clone(), used: RowUse::Worked });
    assert_eq!(done(&left, back), held.section, "the rows worked again are not as they stood");
    let none = done(&held.section, RecordOp::RemoveRows(vec![rows[2], rows[0], rows[2]]));
    assert_eq!(none.rows().map(|entry| entry.id).collect::<Vec<_>>(), vec![rows[1]], "the rows named are not gone");
    let silent = done(&held.section, leave(&rows[1..2]));
    assert!(silent.steps_around(rows[2]).before.is_empty(), "a step left out is said");
    let named = done(&left, rename(Renamed::Operation(rows[0]), "Slot"));
    let copied = done(&named, RecordOp::DuplicateRow(rows[0]));
    assert_eq!(worked(&copied), vec![rows[2]], "a name or a copy works the row left out");
    assert_eq!(read_section(&write_section(&copied).expect("written")), Ok(copied.clone()));
    let again = CamOp::Record(leave(&rows[..1]));
    assert_eq!(check(&left, &again), Some(CamRefusal::OperationUnchanged { operation: rows[0] }));
}

#[test]
fn rows_go_only_into_a_setup_that_holds_their_parts_and_a_copied_setup_takes_every_row_with_it() {
    let Plan { held, rows, both } = plan();
    let carry = |ids: &[OperationId], setup| RecordOp::CarryRows(RowsCarryAsk { rows: ids.to_vec(), setup });
    let in_setup = |of: &CamSection, setup| {
        of.rows().filter(|entry| entry.row.setup() == setup).map(|entry| entry.id).collect::<Vec<_>>()
    };
    let carried = done(&held.section, carry(&[rows[2], rows[1]], both));
    assert_eq!(in_setup(&carried, both), vec![rows[1], rows[2]], "not in the order of the plan");
    assert_eq!(in_setup(&carried, held.setups[0]), vec![rows[0]]);
    // the second setup holds the other part: nothing of the rows goes, the step among them neither
    let stranger = CamOp::Record(carry(&[rows[1], rows[0]], held.setups[1]));
    let refused = CamRefusal::PartNotInSetup { part: held.parts[0], setup: held.setups[1] };
    assert_eq!(check(&held.section, &stranger), Some(refused));
    let named = done(&held.section, rename(Renamed::Setup(held.setups[0]), "Top"));
    let left = done(&named, RecordOp::UseRows(RowsUseAsk { rows: vec![rows[2]], used: RowUse::Suppressed }));
    let copied = apply(&left, &CamOp::Record(RecordOp::DuplicateSetup(SetupCopyAsk { id: held.setups[0], kit: None })))
        .expect("the setup copied");
    let Made::Setup(made) = copied.made else { panic!("a setup made") };
    let kinds = |setup| {
        let rows = copied.section.rows().filter(move |entry| entry.row.setup() == setup);
        rows.map(|entry| format!("{:?} {}", entry.used, matches!(entry.row, PlanRow::Manual(_)))).collect::<Vec<_>>()
    };
    assert_eq!(kinds(made), kinds(held.setups[0]), "the rows of the copy are not those of the setup");
    assert_eq!(copied.section.setup(made).and_then(|setup| setup.name.clone()), Some(given("Top 2")));
    assert_eq!(copied.section.active_setup().map(|entry| entry.id), Some(made), "the copy is not worked in");
}

#[test]
fn a_copied_setup_keeps_its_machine_in_side_files_of_its_own_and_is_refused_without_their_bytes() {
    let held = set_up(1);
    let text = |id, bytes: &str| ResourceText { id: ResourceId::declared(id), bytes: Arc::from(bytes.as_bytes()) };
    let kit = KitBytes { machine: text("my-router", "machine"), controller: text("grbl", "controller") };
    let asked = SetupAsk { setup: Setup::of(held.parts.clone()), copy: Some(kit.clone()) };
    let made = apply(&held.section, &CamOp::Record(RecordOp::AddSetup(asked))).expect("a setup of a machine");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let copy = |kit| CamOp::Record(RecordOp::DuplicateSetup(SetupCopyAsk { id: setup, kit }));
    assert_eq!(check(&made.section, &copy(None)), Some(CamRefusal::KitNotHeld));
    let other = KitBytes { machine: text("my-router", "another machine"), ..kit.clone() };
    assert_eq!(check(&made.section, &copy(Some(other))), Some(CamRefusal::KitNotHeld), "another machine goes in");
    let copied = apply(&made.section, &copy(Some(kit.clone()))).expect("the setup copied");
    let Made::Setup(second) = copied.made else { panic!("a setup made") };
    let put: Vec<String> = copied.change.put.iter().map(|put| put.name.as_str().to_owned()).collect();
    let wanted = [KitPart::Machine, KitPart::Controller].map(|part| kit_name(second, 1, part).expect("a name"));
    assert_eq!(put, wanted.map(|name| name.as_str().to_owned()), "the copy keeps no files of its own");
    assert!(copied.change.drop.is_empty(), "the files of the setup copied go");
    let bytes: Vec<_> = copied.change.put.iter().map(|put| Arc::clone(put.file.bytes())).collect();
    assert_eq!(bytes, vec![kit.machine.bytes, kit.controller.bytes]);
}

#[test]
fn a_name_is_never_blank_and_a_manual_step_is_named_by_its_words() {
    let Plan { held, rows, both } = plan();
    let refused = |op: RecordOp| check(&held.section, &CamOp::Record(op));
    assert_eq!(refused(rename(Renamed::Setup(both), " \t")), Some(CamRefusal::NameBlank));
    assert_eq!(refused(rename(Renamed::Operation(rows[0]), "")), Some(CamRefusal::NameBlank));
    assert_eq!(refused(rename(Renamed::Setup(both), "\u{200b}\u{feff}")), Some(CamRefusal::NameBlank), "unseen alone");
    let spoken = done(&held.section, rename(Renamed::Setup(both), "Top\u{7} \u{200b}side"));
    assert_eq!(spoken.setup(both).and_then(|setup| setup.name.clone()), Some(given("Top side")));
    let mut lines = held.section.setup(both).cloned().expect("a setup");
    lines.name = Some(given("Top\nG0 X0"));
    let lines = SetupAsk { setup: lines, copy: None };
    assert_eq!(refused(RecordOp::AddSetup(lines)), Some(CamRefusal::NameBlank), "a name of two lines is kept");
    let step = CamRefusal::NoSuchOperation { operation: rows[1] };
    assert_eq!(refused(rename(Renamed::Operation(rows[1]), "Slot")), Some(step));
    let named = done(&held.section, rename(Renamed::Setup(both), "Top"));
    let again = CamOp::Record(rename(Renamed::Setup(both), " Top "));
    assert_eq!(check(&named, &again), Some(CamRefusal::SetupUnchanged { setup: both }));
    assert_eq!(refused(RecordOp::RemoveRows(Vec::new())), Some(CamRefusal::NoRowsNamed));
}

#[test]
fn a_section_of_no_name_and_no_row_left_out_is_written_as_before_either_could_be() {
    let Plan { held, rows, both } = plan();
    let text = |of: &CamSection| String::from_utf8(write_section(of).expect("written")).expect("text");
    let plain = text(&held.section);
    assert!(!plain.contains("used:"), "a row worked says so: {plain}");
    let named = done(&held.section, rename(Renamed::Setup(both), "Top"));
    let left = done(&named, RecordOp::UseRows(RowsUseAsk { rows: rows.clone(), used: RowUse::Suppressed }));
    let full = text(&left);
    assert!(full.contains("used: Suppressed") && full.contains("\"Top\""), "GUARD: both are written: {full}");
    // the name of an operation was written before, as none
    let without = as_version(&full, &["used"], SECTION_VERSION).replacen("name: Some(Given(\"Top\")),\n", "", 1);
    let lines =
        |text: &str| text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(lines(&without), lines(&plain), "more than the two fields changed");
}

/// A field of an operation changed, and the operation with that one changed.
struct FieldChanged {
    field: &'static str,
    op: OperationDraft,
}

#[test]
fn an_operation_with_any_one_of_its_fields_changed_is_changed_and_asked_as_it_stands_is_not() {
    let Plan { held, rows, both } = plan();
    let op = held.section.operation(rows[0]).expect("the operation");
    let was = held.section.draft(op).expect("its draft");
    let change = |op: OperationDraft| RecordOp::ChangeOperation(Box::new(OperationChangeAsk { id: rows[0], op }));
    let as_it_stands = CamOp::Record(change(was.clone()));
    assert_eq!(check(&held.section, &as_it_stands), Some(CamRefusal::OperationUnchanged { operation: rows[0] }));
    let tool = was.tool.with_diameter(Length::mm(5.0));
    let mut kind = was.kind.clone();
    if let OperationKind::Contour(contour) = &mut kind {
        contour.step_down = Length::mm(contour.step_down.mm * 0.5);
    }
    let cases = [
        FieldChanged { field: "setup", op: OperationDraft { setup: both, ..was.clone() } },
        FieldChanged { field: "name", op: OperationDraft { name: Some(given("Slot")), ..was.clone() } },
        FieldChanged { field: "tool", op: OperationDraft { tool, ..was.clone() } },
        FieldChanged { field: "kind", op: OperationDraft { kind, ..was.clone() } },
        FieldChanged { field: "flood", op: OperationDraft { coolant: Coolant::Flood, ..was.clone() } },
        FieldChanged { field: "mist", op: OperationDraft { coolant: Coolant::Mist, ..was.clone() } },
    ];
    for FieldChanged { field, op } in cases {
        let changed = done(&held.section, change(op.clone()));
        let now = changed.operation(rows[0]).and_then(|held| changed.draft(held)).expect("the operation");
        assert!(now.tool.same(&changed.numbered(&op.tool)), "{field}: the tool");
        assert_eq!(OperationDraft { tool: op.tool.clone(), ..now }, op, "{field}");
    }
}
