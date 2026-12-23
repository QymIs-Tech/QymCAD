//! The operations on the records of the CAM section that copy no shape: choose the machine; make, change and remove a
//! setup; add, change and remove an operation of a setup or a manual step between them. The one job owned here: the
//! check of each and the change of the section it makes - those on the rows of the plan as they stand handed to
//! [`crate::rows`] - and the one check of a record of an operation, for an operation of the section and for a file
//! read.

use qymcad_doc::{SideName, SidePut};

use crate::{
    CamOperation, CamRefusal, CamSection, CamTool, CamToolId, CopiesOrder, Fixture, FixtureChangeAsk, FixtureId,
    KitAsk, KitHome, Made, ManualStep, MoveAsk, NcProgram, OpCopies, OpZero, OperationDraft, OperationId,
    OperationKind, PlanRow, ProgramChangeAsk, ProgramId, ProgramsFolder, RenameAsk, RowsCarryAsk, RowsUseAsk, Setup,
    SetupCopyAsk, SetupId, TakenFrom, TouchFault, rows,
};

/// A ROW OF THE PLAN TO BE ADDED: an operation, its tool found in the table or put in, or a manual step.
#[derive(Clone, Debug, PartialEq)]
pub enum RowDraft {
    /// An operation.
    Operation(Box<OperationDraft>),
    /// A manual step.
    Manual(ManualStep),
}

impl From<OperationDraft> for RowDraft {
    fn from(draft: OperationDraft) -> RowDraft {
        RowDraft::Operation(Box::new(draft))
    }
}

/// A setup asked: what it is made of, and the kit of the project to be chosen with it where none is yet.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupAsk {
    /// What it is made of.
    pub setup: Setup,
    /// The machine or the controller the project is written for from now on, when none was chosen for it: the one the
    /// person works with. A project with one chosen keeps it.
    pub first: Option<KitAsk>,
}

impl SetupAsk {
    /// `setup` asked with nothing chosen for the project.
    #[must_use]
    pub fn plain(setup: Setup) -> SetupAsk {
        SetupAsk { setup, first: None }
    }
}

/// Change the setup `id` to `setup`.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupChangeAsk {
    /// Which.
    pub id: SetupId,
    /// What it is now: a machine of its own only the one it keeps.
    pub setup: Setup,
}

/// What a record operation made, and the side files it puts and drops: the copies of kits.
pub(crate) struct RecordStep {
    /// What it made.
    pub(crate) made: Made,
    /// The side files put.
    pub(crate) put: Vec<SidePut>,
    /// The side files dropped.
    pub(crate) drop: Vec<SideName>,
}

impl RecordStep {
    /// A step that made `made` and touched no side file.
    pub(crate) fn of(made: Made) -> RecordStep {
        RecordStep { made, put: Vec::new(), drop: Vec::new() }
    }
}

/// Change the operation `id` to `op`: its place in the plan kept.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationChangeAsk {
    /// Which.
    pub id: OperationId,
    /// What it is now.
    pub op: OperationDraft,
}

/// Change the manual step `id` to `step`: its place in the plan kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManualChangeAsk {
    /// Which.
    pub id: OperationId,
    /// What it is now.
    pub step: ManualStep,
}

/// An operation on a setup or a row of the plan of the section.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordOp {
    /// Choose the machine and the controller of the project: every setup is written for it.
    ChooseKit(KitAsk),
    /// Make a setup.
    AddSetup(Box<SetupAsk>),
    /// Change a setup.
    ChangeSetup(Box<SetupChangeAsk>),
    /// Remove a setup and the rows of the plan that stand in it.
    RemoveSetup(SetupId),
    /// Make a setup the one new work goes into ([`CamSection::active_setup`]).
    ActivateSetup(SetupId),
    /// Add an operation after the last, its tool found in the table or put in.
    AddOperation(Box<OperationDraft>),
    /// Add rows of the plan after the last, operations and manual steps in their order, as one step: the drillings of
    /// the holes found on a part, the steps of a template laid.
    AddRows(Vec<RowDraft>),
    /// Change an operation.
    ChangeOperation(Box<OperationChangeAsk>),
    /// Lay operations at copies, or cut them once again, as one step.
    ChangeCopies(CopiesAsk),
    /// Add a manual step after the last row of the plan.
    AddManual(ManualStep),
    /// Change a manual step.
    ChangeManual(ManualChangeAsk),
    /// Remove rows of the plan, operations or manual steps, as one step.
    RemoveRows(Vec<OperationId>),
    /// Carry a row of the plan, an operation or a manual step, to another place of the plan.
    MoveOperation(MoveAsk<OperationId>),
    /// Carry a setup before or after another.
    MoveSetup(MoveAsk<SetupId>),
    /// Name a setup or an operation.
    Rename(RenameAsk),
    /// Work rows of the plan or leave them out.
    UseRows(RowsUseAsk),
    /// Copy a row of the plan right after itself.
    DuplicateRow(OperationId),
    /// Copy a setup with its rows.
    DuplicateSetup(SetupCopyAsk),
    /// Put rows of the plan into another setup, after its last.
    CarryRows(RowsCarryAsk),
    /// Change a tool of the table: every operation naming it cuts with the tool as it is now.
    ChangeTool(Box<ToolChangeAsk>),
    /// Remove a tool of the table no operation names.
    RemoveTool(CamToolId),
    /// Put the operations of a setup in the order of their cutters, every rule of the work kept
    /// ([`CamSection::tool_order`]).
    OrderByTools(SetupId),
    /// Put a clamp into a setup.
    AddFixture(Fixture),
    /// Change a clamp.
    ChangeFixture(FixtureChangeAsk),
    /// Take clamps out, as one step.
    RemoveFixtures(Vec<FixtureId>),
    /// Make a program of operations of a setup.
    AddProgram(NcProgram),
    /// Change a program: its name, its number, its operations.
    ChangeProgram(ProgramChangeAsk),
    /// Remove a program; a setup with none left is written whole again.
    RemoveProgram(ProgramId),
    /// Choose the folder the programs of the document are written into.
    ChooseFolder(ProgramsFolder),
}

/// Change the tool `id` of the table to `tool`: its id kept, every operation naming it cutting with it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolChangeAsk {
    /// Which.
    pub id: CamToolId,
    /// What it is now.
    pub tool: CamTool,
}

/// Which copies of its part a chain may be taken from: an operation made or changed now cuts on the copy the part
/// holds now; one kept by the section may be of a copy before it, stale since its part came in again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainAge {
    /// Of the copy the part holds now.
    Current,
    /// Of the copy the part holds now or of one before it.
    Kept,
}

/// Why `op` may not run on `section`, or `None` when it may.
pub(crate) fn refused(section: &CamSection, op: &RecordOp) -> Option<CamRefusal> {
    match op {
        RecordOp::ChooseKit(ask) => section.kit_refused(ask),
        RecordOp::AddSetup(ask) => setup_made_refused(section, ask),
        RecordOp::ChangeSetup(ask) => setup_change_refused(section, ask),
        RecordOp::RemoveSetup(id) => section.setup(*id).is_none().then_some(CamRefusal::NoSuchSetup { setup: *id }),
        RecordOp::ActivateSetup(id) => activation_refused(section, *id),
        RecordOp::AddOperation(op) => draft_refused(section, op),
        RecordOp::AddRows(rows) => match rows.first() {
            None => Some(CamRefusal::NothingToAdd),
            Some(_) => rows.iter().find_map(|row| match row {
                RowDraft::Operation(op) => draft_refused(section, op),
                RowDraft::Manual(step) => section.stands_refused(step.setup),
            }),
        },
        RecordOp::ChangeOperation(ask) => operation_change_refused(section, ask),
        RecordOp::ChangeCopies(ask) => copies_refused(section, ask),
        RecordOp::RemoveRows(ids) => rows::removal_refused(section, ids),
        RecordOp::AddManual(step) => section.stands_refused(step.setup),
        RecordOp::ChangeManual(ask) => step_change_refused(section, ask),
        RecordOp::MoveOperation(ask) => rows::move_refused(section, *ask),
        RecordOp::MoveSetup(ask) => rows::setup_move_refused(section, *ask),
        RecordOp::Rename(ask) => rows::rename_refused(section, ask),
        RecordOp::UseRows(ask) => rows::use_refused(section, ask),
        RecordOp::DuplicateRow(id) => {
            section.row(*id).is_none().then_some(CamRefusal::NoSuchOperation { operation: *id })
        }
        RecordOp::DuplicateSetup(ask) => rows::setup_copy_refused(section, ask),
        RecordOp::CarryRows(ask) => rows::carry_refused(section, ask),
        RecordOp::ChangeTool(ask) => tool_change_refused(section, ask),
        RecordOp::RemoveTool(id) => tool_removal_refused(section, *id),
        RecordOp::OrderByTools(id) => order_refused(section, *id),
        RecordOp::AddFixture(fixture) => section.fixture_refused(fixture),
        RecordOp::ChangeFixture(ask) => match section.fixture(ask.id) {
            None => Some(CamRefusal::NoSuchFixture { fixture: ask.id }),
            Some(held) if *held == ask.fixture => Some(CamRefusal::FixtureUnchanged { fixture: ask.id }),
            Some(_) => section.fixture_refused(&ask.fixture),
        },
        RecordOp::RemoveFixtures(ids) => ids.is_empty().then_some(CamRefusal::NothingToAdd).or_else(|| {
            let gone = ids.iter().find(|id| section.fixture(**id).is_none());
            gone.map(|id| CamRefusal::NoSuchFixture { fixture: *id })
        }),
        RecordOp::AddProgram(program) => section.program_refused(program),
        RecordOp::ChangeProgram(ask) => section.program_change_refused(ask),
        RecordOp::RemoveProgram(id) => {
            section.program(*id).is_none().then_some(CamRefusal::NoSuchProgram { program: *id })
        }
        RecordOp::ChooseFolder(folder) => {
            (section.programs_folder() == Some(folder)).then_some(CamRefusal::FolderUnchanged)
        }
    }
}

/// Why the setup `id` may not be made the active one: none such, or it is already.
fn activation_refused(section: &CamSection, id: SetupId) -> Option<CamRefusal> {
    if section.setup(id).is_none() {
        return Some(CamRefusal::NoSuchSetup { setup: id });
    }
    let active = section.active_setup().is_some_and(|entry| entry.id == id);
    active.then_some(CamRefusal::SetupUnchanged { setup: id })
}

/// Why the setup `id` may not be put in the order of its cutters: none such, or its rows stand in that order already.
fn order_refused(section: &CamSection, id: SetupId) -> Option<CamRefusal> {
    if section.setup(id).is_none() {
        return Some(CamRefusal::NoSuchSetup { setup: id });
    }
    let given: Vec<OperationId> =
        section.rows().filter(|entry| entry.row.setup() == id).map(|entry| entry.id).collect();
    let ordered = section.by_tools(id).map(|order| order.rows);
    ordered.is_none_or(|rows| rows == given).then_some(CamRefusal::OrderUnchanged { setup: id })
}

/// Why the manual step of `ask` may not change: no step of its id, asked as it is, or its setup gone.
fn step_change_refused(section: &CamSection, ask: &ManualChangeAsk) -> Option<CamRefusal> {
    match section.row(ask.id).and_then(PlanRow::manual) {
        None => Some(CamRefusal::NoSuchOperation { operation: ask.id }),
        Some(held) if *held == ask.step => Some(CamRefusal::OperationUnchanged { operation: ask.id }),
        Some(_) => section.stands_refused(ask.step.setup),
    }
}

/// Why the tool `id` may not be taken out: none such, or an operation names it.
fn tool_removal_refused(section: &CamSection, id: CamToolId) -> Option<CamRefusal> {
    if section.tool(id).is_none() {
        return Some(CamRefusal::NoSuchTool { tool: id });
    }
    section
        .operations()
        .find(|entry| entry.op.tool == id)
        .map(|entry| CamRefusal::ToolInUse { tool: id, operation: entry.id })
}

/// Why the tool of `ask` may not change: none such, asked as it is (where it came from too), a tool that is none, the
/// same tool as another of the table - two of one number and one cutter are one - a number another cutter holds, or an
/// operation naming it that the tool asked would not cut: a kind it does not serve, a hole it is wider than.
fn tool_change_refused(section: &CamSection, ask: &ToolChangeAsk) -> Option<CamRefusal> {
    let Some(held) = section.tool(ask.id) else { return Some(CamRefusal::NoSuchTool { tool: ask.id }) };
    if *held == ask.tool {
        return Some(CamRefusal::ToolUnchanged { tool: ask.id });
    }
    if let Some(value) = ask.tool.refused() {
        return Some(CamRefusal::Value { value });
    }
    if let Some(other) = section.tools().find(|entry| entry.id != ask.id && entry.tool.same(&ask.tool)) {
        return Some(CamRefusal::ToolTwice { tool: ask.id, held: other.id });
    }
    if ask.tool.number != held.number && section.holder_of(ask.tool.number).is_some() {
        return Some(CamRefusal::NumberHeld { number: ask.tool.number });
    }
    section.operations().filter(|entry| entry.op.tool == ask.id).find_map(|entry| {
        let checked = Checked { setup: entry.op.setup, kind: &entry.op.kind, tool: &ask.tool, zero: entry.op.zero };
        section.record_refused(&checked, ChainAge::Kept)
    })
}

/// Why the setup of `ask` may not be made: its values, a machine of its own, a machine chosen with it of no bytes.
fn setup_made_refused(section: &CamSection, ask: &SetupAsk) -> Option<CamRefusal> {
    section
        .setup_refused(&ask.setup)
        .or_else(|| ask.setup.kit.is_some().then_some(CamRefusal::KitNotHeld))
        .or_else(|| ask.first.as_ref().and_then(KitAsk::refused))
}

/// Why the setup of `ask` may not change: none such, asked as it is, a machine of its own it does not keep, its
/// values, or a part left out an operation of the setup cuts on - the operation would be left on a part its setup no
/// longer holds.
fn setup_change_refused(section: &CamSection, ask: &SetupChangeAsk) -> Option<CamRefusal> {
    let Some(held) = section.setup(ask.id) else { return Some(CamRefusal::NoSuchSetup { setup: ask.id }) };
    if held.kit != ask.setup.kit {
        return Some(CamRefusal::KitNotHeld);
    }
    if *held == ask.setup.kept() {
        return Some(CamRefusal::SetupUnchanged { setup: ask.id });
    }
    let setup = &ask.setup;
    let order: Vec<SetupId> = section.setups().map(|entry| entry.id).collect();
    // a rest the setup holds already is not weighed again: another value of it may change whatever its file held
    let taken = (setup.stock != held.stock).then_some(rows::StockOf { setup: ask.id, stock: setup.stock });
    let rested = taken.and_then(|of| rows::rest_refused(&order, of));
    rested.or_else(|| section.setup_refused(setup)).or_else(|| {
        section.operations_of(ask.id).find_map(|entry| {
            let left = entry.op.parts().into_iter().find(|part| !setup.parts.contains(part));
            left.map(|part| CamRefusal::PartCut { part, operation: entry.id })
        })
    })
}

/// Lay the operations `rows` at the copies `copies`; [`OpCopies::One`] cuts them once again.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiesAsk {
    /// The operations.
    pub rows: Vec<OperationId>,
    /// Where they are cut.
    pub copies: OpCopies,
    /// In what order the copies of those standing one after another are cut.
    pub order: CopiesOrder,
}

/// Why the operations of `ask` may not be laid at its copies: none named, one not an operation, the copies none, or
/// every operation laid so already.
fn copies_refused(section: &CamSection, ask: &CopiesAsk) -> Option<CamRefusal> {
    let Some(first) = ask.rows.first() else { return Some(CamRefusal::NothingToAdd) };
    let gone = ask.rows.iter().find(|id| section.operation(**id).is_none());
    if let Some(id) = gone {
        return Some(CamRefusal::NoSuchOperation { operation: *id });
    }
    let mut kinds = ask.rows.iter().filter_map(|id| section.operation(*id)).map(|op| &op.kind);
    if let Some(refusal) = kinds.find_map(|kind| ask.copies.refused_for(kind)) {
        return Some(refusal);
    }
    let same = ask
        .rows
        .iter()
        .all(|id| section.operation(*id).is_some_and(|op| op.copies == ask.copies && op.order == ask.order));
    same.then_some(CamRefusal::OperationUnchanged { operation: *first })
}

/// Why the operation of `ask` may not change: none such, asked as it is, or its record.
fn operation_change_refused(section: &CamSection, ask: &OperationChangeAsk) -> Option<CamRefusal> {
    // all of the record is compared but the tool, which is the same under another id or number
    let unchanged = |held: &CamOperation| {
        section.draft(held).is_some_and(|held| {
            held.tool.same(&section.numbered(&ask.op.tool))
                && ask.op == OperationDraft { tool: ask.op.tool.clone(), copies: ask.op.copies.clone(), ..held }
        })
    };
    match section.operation(ask.id) {
        None => Some(CamRefusal::NoSuchOperation { operation: ask.id }),
        Some(held) if unchanged(held) => Some(CamRefusal::OperationUnchanged { operation: ask.id }),
        // a request of one kind names an operation of another: the tool of its kind changes it
        Some(held) if std::mem::discriminant(&held.kind) != std::mem::discriminant(&ask.op.kind) => {
            Some(CamRefusal::KindChanged { operation: ask.id })
        }
        Some(_) => draft_refused(section, &ask.op),
    }
}

/// Why the operation `op` may not be written: its name ([`rows::name_refused`]), or its record of chains taken now.
fn draft_refused(section: &CamSection, op: &OperationDraft) -> Option<CamRefusal> {
    rows::name_refused(op.name.as_ref()).or_else(|| section.record_refused(&op.checked(), ChainAge::Current))
}

/// `op` applied to `section`, checked before: the record it made or changed, and the side files of the copies of kits
/// it put and dropped.
///
/// # Errors
///
/// [`CamRefusal::NoMoreIds`] when every id was given; the refusal of a record gone, which the check met first.
pub(crate) fn applied(section: &mut CamSection, op: &RecordOp) -> Result<RecordStep, CamRefusal> {
    match op {
        RecordOp::ChooseKit(ask) => section.choose_kit(ask),
        RecordOp::AddSetup(ask) => setup_made(section, ask),
        RecordOp::ChangeSetup(ask) => {
            section.put_setup(ask.id, ask.setup.kept());
            Ok(RecordStep::of(Made::Setup(ask.id)))
        }
        RecordOp::RemoveSetup(id) => {
            // the files of a machine of its own go with it, those of the project stay
            let held = section.kit_in(*id);
            section.take_setup(*id).ok_or(CamRefusal::NoSuchSetup { setup: *id })?;
            let drop = if held.home == KitHome::Project { Vec::new() } else { held.files()? };
            Ok(RecordStep { drop, ..RecordStep::of(Made::Nothing) })
        }
        RecordOp::ActivateSetup(id) => {
            section.activate(*id);
            Ok(RecordStep::of(Made::Setup(*id)))
        }
        RecordOp::AddOperation(op) => {
            let id = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
            put_draft(section, id, op)?;
            Ok(RecordStep::of(Made::Operation(id)))
        }
        RecordOp::AddRows(rows) => {
            let mut made = Vec::with_capacity(rows.len());
            for row in rows {
                let id = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
                match row {
                    RowDraft::Operation(op) => put_draft(section, id, op)?,
                    RowDraft::Manual(step) => section.put_row(id, PlanRow::Manual(step.clone())),
                }
                made.push(id);
            }
            Ok(RecordStep::of(Made::Operations(made)))
        }
        RecordOp::ChangeOperation(ask) => {
            // its copies are its own: a tool that changes what it does keeps where it is cut again
            let copies = section.operation(ask.id).map_or(&ask.op.copies, |held| &held.copies).clone();
            put_draft(section, ask.id, &OperationDraft { copies, ..ask.op.clone() })?;
            Ok(RecordStep::of(Made::Operation(ask.id)))
        }
        RecordOp::ChangeCopies(ask) => copies_changed(section, ask),
        RecordOp::AddManual(step) => {
            let id = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
            section.put_row(id, PlanRow::Manual(step.clone()));
            Ok(RecordStep::of(Made::Operation(id)))
        }
        RecordOp::ChangeManual(ask) => {
            section.put_row(ask.id, PlanRow::Manual(ask.step.clone()));
            Ok(RecordStep::of(Made::Operation(ask.id)))
        }
        RecordOp::RemoveRows(ids) => Ok(rows::remove(section, ids)),
        RecordOp::Rename(ask) => rows::rename(section, ask),
        RecordOp::UseRows(ask) => {
            section.use_rows(&ask.rows, ask.used);
            Ok(RecordStep::of(Made::Operations(ask.rows.clone())))
        }
        RecordOp::DuplicateRow(id) => rows::duplicate_row(section, *id),
        RecordOp::DuplicateSetup(ask) => rows::duplicate_setup(section, ask),
        RecordOp::CarryRows(ask) => Ok(rows::carry(section, ask)),
        RecordOp::ChangeTool(ask) => {
            section.put_tool(ask.id, ask.tool.clone());
            Ok(RecordStep::of(Made::Tool(ask.id)))
        }
        RecordOp::MoveOperation(ask) => {
            section.move_row(*ask);
            Ok(RecordStep::of(Made::Operation(ask.id)))
        }
        RecordOp::MoveSetup(ask) => {
            let order = section.setups_carried(*ask).ok_or(CamRefusal::SetupUnchanged { setup: ask.id })?;
            section.order_setups(order);
            Ok(RecordStep::of(Made::Setup(ask.id)))
        }
        RecordOp::RemoveTool(id) => {
            section.take_tool(*id).ok_or(CamRefusal::NoSuchTool { tool: *id })?;
            Ok(RecordStep::of(Made::Nothing))
        }
        RecordOp::OrderByTools(id) => ordered_by_tools(section, *id),
        RecordOp::AddFixture(fixture) => fixture_added(section, *fixture),
        RecordOp::ChangeFixture(ask) => {
            section.put_fixture(ask.id, ask.fixture);
            Ok(RecordStep::of(Made::Fixture(ask.id)))
        }
        RecordOp::RemoveFixtures(ids) => fixtures_removed(section, ids),
        RecordOp::AddProgram(program) => program_added(section, program),
        RecordOp::ChangeProgram(ask) => {
            section.put_program(ask.id, ask.program.clone());
            Ok(RecordStep::of(Made::Program(ask.id)))
        }
        RecordOp::RemoveProgram(id) => program_removed(section, *id),
        RecordOp::ChooseFolder(folder) => {
            section.put_folder(folder.clone());
            Ok(RecordStep::of(Made::Nothing))
        }
    }
}

/// The operations of `ask` laid at its copies in its order.
fn copies_changed(section: &mut CamSection, ask: &CopiesAsk) -> Result<RecordStep, CamRefusal> {
    for id in &ask.rows {
        let mut op = section.operation(*id).cloned().ok_or(CamRefusal::NoSuchOperation { operation: *id })?;
        op.copies = ask.copies.clone();
        op.order = ask.order;
        section.put_row(*id, PlanRow::Operation(Box::new(op)));
    }
    Ok(RecordStep::of(Made::Operations(ask.rows.clone())))
}

/// The operations of the setup `id` ordered by their tools.
fn ordered_by_tools(section: &mut CamSection, id: SetupId) -> Result<RecordStep, CamRefusal> {
    let order = section.by_tools(id).ok_or(CamRefusal::OrderUnchanged { setup: id })?;
    section.put_order(id, &order.rows);
    Ok(RecordStep::of(Made::Operations(order.rows)))
}

/// The program `id` taken out.
fn program_removed(section: &mut CamSection, id: ProgramId) -> Result<RecordStep, CamRefusal> {
    section.take_program(id).ok_or(CamRefusal::NoSuchProgram { program: id })?;
    Ok(RecordStep::of(Made::Nothing))
}

/// The clamp `fixture` added under a fresh id.
fn fixture_added(section: &mut CamSection, fixture: Fixture) -> Result<RecordStep, CamRefusal> {
    let id = section.fresh_fixture().ok_or(CamRefusal::NoMoreIds)?;
    section.put_fixture(id, fixture);
    Ok(RecordStep::of(Made::Fixture(id)))
}

/// The clamps `ids` taken off.
fn fixtures_removed(section: &mut CamSection, ids: &[FixtureId]) -> Result<RecordStep, CamRefusal> {
    for id in ids {
        section.take_fixture(*id).ok_or(CamRefusal::NoSuchFixture { fixture: *id })?;
    }
    Ok(RecordStep::of(Made::Nothing))
}

/// The program `program` added under a fresh id.
fn program_added(section: &mut CamSection, program: &NcProgram) -> Result<RecordStep, CamRefusal> {
    let id = section.fresh_program().ok_or(CamRefusal::NoMoreIds)?;
    section.put_program(id, program.clone());
    Ok(RecordStep::of(Made::Program(id)))
}

/// The setup of `ask` made, the one worked in from now on; the machine chosen with it the project's where none was.
fn setup_made(section: &mut CamSection, ask: &SetupAsk) -> Result<RecordStep, CamRefusal> {
    let id = section.fresh_setup().ok_or(CamRefusal::NoMoreIds)?;
    section.activate_last();
    section.put_setup(id, ask.setup.kept());
    let mut step = RecordStep::of(Made::Setup(id));
    if let Some(first) = ask.first.as_ref().filter(|_| section.kit().is_none()) {
        step.put = section.first_kit(first)?;
    }
    Ok(step)
}

/// The draft `op` put under `id`, its tool found in the table or put in; an operation held there keeps the order of its
/// copies, which a draft does not ask.
fn put_draft(section: &mut CamSection, id: OperationId, op: &OperationDraft) -> Result<(), CamRefusal> {
    let tool = section.numbered(&op.tool);
    let tool = section.tool_for(&tool).ok_or(CamRefusal::NoMoreIds)?;
    let order = section.operation(id).map_or_else(CopiesOrder::default, |held| held.order);
    let op = CamOperation { order, ..op.clone().operation(tool) };
    section.put_row(id, PlanRow::Operation(Box::new(op)));
    Ok(())
}

/// What the check of a record of an operation reads: its setup, what it does, the tool it cuts with.
#[derive(Clone, Copy)]
pub(crate) struct Checked<'a> {
    /// The setup.
    setup: SetupId,
    /// What it does.
    kind: &'a OperationKind,
    /// The tool.
    tool: &'a CamTool,
    /// Where the tool is touched off.
    zero: OpZero,
}

/// A copy a record was taken from, and what is said where it is of another one.
struct TakenAs {
    taken: TakenFrom,
    stale: CamRefusal,
}

impl OperationDraft {
    /// The draft as its record is checked.
    pub(crate) fn checked(&self) -> Checked<'_> {
        Checked { setup: self.setup, kind: &self.kind, tool: &self.tool, zero: self.zero }
    }
}

impl CamSection {
    /// Why a manual step may not stand in the setup `setup`: the setup is not held; the words of a step were checked
    /// as they were made ([`crate::StepWords::new`]).
    fn stands_refused(&self, setup: SetupId) -> Option<CamRefusal> {
        self.setup(setup).is_none().then_some(CamRefusal::NoSuchSetup { setup })
    }

    /// WHY THE ROW `row` MAY NOT STAND IN THE SETUP `setup`, its own or another: the tool of an operation not held in
    /// the table, its name, its record ([`CamSection::record_refused`]), its chains of this copy or of one before; the
    /// setup not held.
    pub(crate) fn row_refused(&self, row: &PlanRow, setup: SetupId) -> Option<CamRefusal> {
        let PlanRow::Operation(op) = row else { return self.stands_refused(setup) };
        let Some(tool) = self.tool(op.tool) else { return Some(CamRefusal::NoSuchTool { tool: op.tool }) };
        rows::name_refused(op.name.as_ref())
            .or_else(|| self.record_refused(&Checked { setup, kind: &op.kind, tool, zero: op.zero }, ChainAge::Kept))
    }

    /// THE CHECK OF A RECORD of an operation: its setup held, the part it was taken on one the setup machines, taken
    /// from a copy of the age `age` allows, its tool one that serves its kind, its shape and its values taken.
    pub(crate) fn record_refused(&self, op: &Checked<'_>, age: ChainAge) -> Option<CamRefusal> {
        let Some(setup) = self.setup(op.setup) else { return Some(CamRefusal::NoSuchSetup { setup: op.setup }) };
        // every copy it was taken from: of a part the setup machines, of an age `age` allows
        let of_kind = op.kind.taken().into_iter().map(|taken| TakenAs { taken, stale: op.kind.stale() });
        let of_zero = op
            .zero
            .face()
            .map(|face| TakenAs { taken: face.taken(), stale: CamRefusal::TouchFace { fault: TouchFault::OtherCopy } });
        for TakenAs { taken, stale } in of_kind.chain(of_zero) {
            let Some(part) = self.part(taken.part) else { return Some(CamRefusal::NoSuchPart { part: taken.part }) };
            if !setup.parts.contains(&taken.part) {
                return Some(CamRefusal::PartNotInSetup { part: taken.part, setup: op.setup });
            }
            let of_copy = taken.imports.is_none_or(|imports| match age {
                ChainAge::Current => imports == part.imports,
                ChainAge::Kept => imports >= 1 && imports <= part.imports,
            });
            if !of_copy {
                return Some(stale);
            }
        }
        cutter_refused(op.tool, op.kind)
            .or_else(|| op.kind.shape_refused(op.tool, age))
            .or_else(|| op.kind.values_refused(op.tool).map(|value| CamRefusal::Value { value }))
    }
}

/// WHY `tool` MAY NOT CUT WHAT `kind` DOES: the cutter does not serve the job, or its sizes are none. `None` when it
/// may.
pub(crate) fn cutter_refused(tool: &CamTool, kind: &OperationKind) -> Option<CamRefusal> {
    if !tool.record.shape.serves(kind.cutter_use()) {
        return Some(CamRefusal::ToolNotFit);
    }
    tool.record.refused().map(|value| CamRefusal::Value { value })
}
