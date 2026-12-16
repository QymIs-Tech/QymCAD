//! The operations on the records of the CAM section that copy no shape: make, change and remove a setup; add, change
//! and remove an operation of a setup or a manual step between them. The one job owned here: the check of each and the
//! change of the section it makes, and the one check of a record of an operation, for an operation of the section and
//! for a file read.

use qymcad_doc::{SideName, SidePut};

use crate::kit::{KitAsked, kit_files, kit_refused, kit_step};
use crate::{
    CamOperation, CamRefusal, CamSection, CamTool, CamToolId, KitBytes, Made, ManualStep, OperationDraft, OperationId,
    OperationKind, PlanRow, Setup, SetupId,
};

/// A setup asked: what it is made of, and the bytes of the machine and the controller to keep a copy of, if a copy is
/// taken now. With a copy the section writes the kit of the setup from it; with none the kit asked stands - a kit of
/// no machine, or the copy the setup keeps.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupAsk {
    /// What it is made of.
    pub setup: Setup,
    /// The bytes of a copy taken now.
    pub copy: Option<KitBytes>,
}

impl SetupAsk {
    /// `setup` asked with no copy taken: its kit stands as asked.
    #[must_use]
    pub fn plain(setup: Setup) -> SetupAsk {
        SetupAsk { setup, copy: None }
    }

    /// The kit asked.
    fn kit(&self) -> KitAsked<'_> {
        KitAsked { kit: &self.setup.kit, copy: self.copy.as_ref() }
    }
}

/// Change the setup `id` to what `ask` asks.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupChangeAsk {
    /// Which.
    pub id: SetupId,
    /// What it is now.
    pub ask: SetupAsk,
}

/// What a record operation made, and the side files it puts and drops: the copies of the kits of setups.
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
    fn of(made: Made) -> RecordStep {
        RecordStep { made, put: Vec::new(), drop: Vec::new() }
    }
}

/// Where a row of the plan is carried to in the order of its setup: before the one it is let go on, or after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowPlace {
    /// Before it.
    Before,
    /// After it.
    After,
}

/// Carry the row `id` of the plan - an operation or a manual step - before or after the row `onto` of its setup: the
/// order the work is done in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OperationMoveAsk {
    /// The row carried.
    pub id: OperationId,
    /// The row it is let go on.
    pub onto: OperationId,
    /// Before it or after it.
    pub place: RowPlace,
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
    /// Make a setup.
    AddSetup(SetupAsk),
    /// Change a setup.
    ChangeSetup(SetupChangeAsk),
    /// Remove a setup and the rows of the plan that stand in it.
    RemoveSetup(SetupId),
    /// Make a setup the one new work goes into ([`CamSection::active_setup`]).
    ActivateSetup(SetupId),
    /// Add an operation after the last, its tool found in the table or put in.
    AddOperation(OperationDraft),
    /// Add operations after the last, in their order, as one step: the drillings of the holes found on a part.
    AddOperations(Vec<OperationDraft>),
    /// Change an operation.
    ChangeOperation(OperationChangeAsk),
    /// Add a manual step after the last row of the plan.
    AddManual(ManualStep),
    /// Change a manual step.
    ChangeManual(ManualChangeAsk),
    /// Remove a row of the plan, an operation or a manual step.
    RemoveOperation(OperationId),
    /// Carry a row of the plan, an operation or a manual step, to another place in the order of its setup.
    MoveOperation(OperationMoveAsk),
    /// Change a tool of the table: every operation naming it cuts with the tool as it is now.
    ChangeTool(ToolChangeAsk),
    /// Remove a tool of the table no operation names.
    RemoveTool(CamToolId),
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
        RecordOp::AddSetup(ask) => section.setup_refused(&ask.setup).or_else(|| kit_refused(None, &ask.kit())),
        RecordOp::ChangeSetup(ask) => setup_change_refused(section, ask),
        RecordOp::RemoveSetup(id) => section.setup(*id).is_none().then_some(CamRefusal::NoSuchSetup { setup: *id }),
        RecordOp::ActivateSetup(id) => activation_refused(section, *id),
        RecordOp::AddOperation(op) => section.record_refused(&op.checked(), ChainAge::Current),
        RecordOp::AddOperations(ops) => match ops.first() {
            None => Some(CamRefusal::NothingToAdd),
            Some(_) => ops.iter().find_map(|op| section.record_refused(&op.checked(), ChainAge::Current)),
        },
        RecordOp::ChangeOperation(ask) => operation_change_refused(section, ask),
        RecordOp::RemoveOperation(id) => {
            section.row(*id).is_none().then_some(CamRefusal::NoSuchOperation { operation: *id })
        }
        RecordOp::AddManual(step) => section.step_refused(step),
        RecordOp::ChangeManual(ask) => step_change_refused(section, ask),
        RecordOp::MoveOperation(ask) => move_refused(section, *ask),
        RecordOp::ChangeTool(ask) => tool_change_refused(section, ask),
        RecordOp::RemoveTool(id) => tool_removal_refused(section, *id),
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

/// Why the manual step of `ask` may not change: no step of its id, asked as it is, or its setup gone.
fn step_change_refused(section: &CamSection, ask: &ManualChangeAsk) -> Option<CamRefusal> {
    match section.row(ask.id).and_then(PlanRow::manual) {
        None => Some(CamRefusal::NoSuchOperation { operation: ask.id }),
        Some(held) if *held == ask.step => Some(CamRefusal::OperationUnchanged { operation: ask.id }),
        Some(_) => section.step_refused(&ask.step),
    }
}

/// Why the row of `ask` may not be carried: either gone, the two of other setups, or carried where it stands in
/// the plan.
fn move_refused(section: &CamSection, ask: OperationMoveAsk) -> Option<CamRefusal> {
    let Some(held) = section.row(ask.id) else { return Some(CamRefusal::NoSuchOperation { operation: ask.id }) };
    let Some(onto) = section.row(ask.onto) else {
        return Some(CamRefusal::NoSuchOperation { operation: ask.onto });
    };
    if held.setup() != onto.setup() {
        return Some(CamRefusal::CarriedAcrossSetups { operation: ask.onto });
    }
    section.carried_to(ask).is_none().then_some(CamRefusal::OperationUnchanged { operation: ask.id })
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
        let checked = Checked { setup: entry.op.setup, kind: &entry.op.kind, tool: &ask.tool };
        section.record_refused(&checked, ChainAge::Kept)
    })
}

/// Why the setup of `ask` may not change: none such, asked as it is, its values, or a part left out an operation of
/// the setup cuts on - the operation would be left on a part its setup no longer holds.
fn setup_change_refused(section: &CamSection, ask: &SetupChangeAsk) -> Option<CamRefusal> {
    let Some(held) = section.setup(ask.id) else { return Some(CamRefusal::NoSuchSetup { setup: ask.id }) };
    if let Some(refusal) = kit_refused(Some(&held.kit), &ask.ask.kit()) {
        return Some(refusal);
    }
    // the kit as the section would write it: a copy of the bytes kept is no change
    let kit = match kit_step(ask.id, Some(&held.kit), &ask.ask.kit()) {
        Ok(step) => step.kit,
        Err(refusal) => return Some(refusal),
    };
    if *held == (Setup { kit, ..ask.ask.setup.kept() }) {
        return Some(CamRefusal::SetupUnchanged { setup: ask.id });
    }
    let setup = &ask.ask.setup;
    section.setup_refused(setup).or_else(|| {
        section.operations_of(ask.id).find_map(|entry| {
            let left = entry.op.parts().into_iter().find(|part| !setup.parts.contains(part));
            left.map(|part| CamRefusal::PartCut { part, operation: entry.id })
        })
    })
}

/// Why the operation of `ask` may not change: none such, asked as it is, or its record.
fn operation_change_refused(section: &CamSection, ask: &OperationChangeAsk) -> Option<CamRefusal> {
    let unchanged = |held: &CamOperation| {
        held.setup == ask.op.setup
            && held.name == ask.op.name
            && held.kind == ask.op.kind
            && section.tool(held.tool).is_some_and(|tool| tool.same(&section.numbered(&ask.op.tool)))
    };
    match section.operation(ask.id) {
        None => Some(CamRefusal::NoSuchOperation { operation: ask.id }),
        Some(held) if unchanged(held) => Some(CamRefusal::OperationUnchanged { operation: ask.id }),
        // a request of one kind names an operation of another: the tool of its kind changes it
        Some(held) if std::mem::discriminant(&held.kind) != std::mem::discriminant(&ask.op.kind) => {
            Some(CamRefusal::KindChanged { operation: ask.id })
        }
        Some(_) => section.record_refused(&ask.op.checked(), ChainAge::Current),
    }
}

/// The setup `id` put as `ask` asks it, which kept `held` before: its kit written by the section, the side files of its
/// copy put and dropped.
fn setup_put(section: &mut CamSection, id: SetupId, ask: &SetupAsk) -> Result<RecordStep, CamRefusal> {
    let held = section.setup(id).map(|held| held.kit.clone());
    let step = kit_step(id, held.as_ref(), &ask.kit())?;
    section.put_setup(id, Setup { kit: step.kit, ..ask.setup.kept() });
    Ok(RecordStep { made: Made::Setup(id), put: step.put, drop: step.drop })
}

/// `op` applied to `section`, checked before: the record it made or changed, and the side files of the copies of the
/// kits of setups it put and dropped.
///
/// # Errors
///
/// [`CamRefusal::NoMoreIds`] when every id was given; the refusal of a record gone, which the check met first.
pub(crate) fn applied(section: &mut CamSection, op: &RecordOp) -> Result<RecordStep, CamRefusal> {
    match op {
        RecordOp::AddSetup(ask) => {
            let id = section.fresh_setup().ok_or(CamRefusal::NoMoreIds)?;
            // the setup just made is the one worked in
            section.activate_last();
            setup_put(section, id, ask)
        }
        RecordOp::ChangeSetup(ask) => setup_put(section, ask.id, &ask.ask),
        RecordOp::RemoveSetup(id) => {
            let held = section.take_setup(*id).ok_or(CamRefusal::NoSuchSetup { setup: *id })?;
            Ok(RecordStep { made: Made::Nothing, put: Vec::new(), drop: kit_files(*id, &held.kit)? })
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
        RecordOp::AddOperations(ops) => {
            let mut made = Vec::with_capacity(ops.len());
            for op in ops {
                let id = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
                put_draft(section, id, op)?;
                made.push(id);
            }
            Ok(RecordStep::of(Made::Operations(made)))
        }
        RecordOp::ChangeOperation(ask) => {
            put_draft(section, ask.id, &ask.op)?;
            Ok(RecordStep::of(Made::Operation(ask.id)))
        }
        RecordOp::AddManual(step) => {
            let id = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
            section.put_row(id, PlanRow::Manual(step.clone()));
            Ok(RecordStep::of(Made::Operation(id)))
        }
        RecordOp::ChangeManual(ask) => {
            section.put_row(ask.id, PlanRow::Manual(ask.step.clone()));
            Ok(RecordStep::of(Made::Operation(ask.id)))
        }
        RecordOp::RemoveOperation(id) => {
            section.take_row(*id).ok_or(CamRefusal::NoSuchOperation { operation: *id })?;
            Ok(RecordStep::of(Made::Nothing))
        }
        RecordOp::ChangeTool(ask) => {
            section.put_tool(ask.id, ask.tool.clone());
            Ok(RecordStep::of(Made::Tool(ask.id)))
        }
        RecordOp::MoveOperation(ask) => {
            section.move_row(*ask);
            Ok(RecordStep::of(Made::Operation(ask.id)))
        }
        RecordOp::RemoveTool(id) => {
            section.take_tool(*id).ok_or(CamRefusal::NoSuchTool { tool: *id })?;
            Ok(RecordStep::of(Made::Nothing))
        }
    }
}

/// The draft `op` put under `id`, its tool found in the table or put in.
fn put_draft(section: &mut CamSection, id: OperationId, op: &OperationDraft) -> Result<(), CamRefusal> {
    let tool = section.numbered(&op.tool);
    let tool = section.tool_for(&tool).ok_or(CamRefusal::NoMoreIds)?;
    section.put_row(id, PlanRow::Operation(Box::new(op.clone().operation(tool))));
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
}

impl OperationDraft {
    /// The draft as its record is checked.
    pub(crate) fn checked(&self) -> Checked<'_> {
        Checked { setup: self.setup, kind: &self.kind, tool: &self.tool }
    }
}

impl CamSection {
    /// Why the manual step `step` may not stand in the plan: its setup is not held; its words were checked as they were
    /// made ([`crate::StepWords::new`]).
    pub(crate) fn step_refused(&self, step: &ManualStep) -> Option<CamRefusal> {
        self.setup(step.setup).is_none().then_some(CamRefusal::NoSuchSetup { setup: step.setup })
    }

    /// The check of an operation the section holds: its tool held in the table, then its record
    /// ([`CamSection::record_refused`]).
    pub(crate) fn held_refused(&self, op: &CamOperation, age: ChainAge) -> Option<CamRefusal> {
        let Some(tool) = self.tool(op.tool) else { return Some(CamRefusal::NoSuchTool { tool: op.tool }) };
        self.record_refused(&Checked { setup: op.setup, kind: &op.kind, tool }, age)
    }

    /// THE CHECK OF A RECORD of an operation: its setup held, the part it was taken on one the setup machines, taken
    /// from a copy of the age `age` allows, its tool one that serves its kind, its shape and its values taken.
    pub(crate) fn record_refused(&self, op: &Checked<'_>, age: ChainAge) -> Option<CamRefusal> {
        let Some(setup) = self.setup(op.setup) else { return Some(CamRefusal::NoSuchSetup { setup: op.setup }) };
        // every copy it was taken from: of a part the setup machines, of an age `age` allows
        for taken in op.kind.taken() {
            let Some(part) = self.part(taken.part) else { return Some(CamRefusal::NoSuchPart { part: taken.part }) };
            if !setup.parts.contains(&taken.part) {
                return Some(CamRefusal::PartNotInSetup { part: taken.part, setup: op.setup });
            }
            let of_copy = taken.imports.is_none_or(|imports| match age {
                ChainAge::Current => imports == part.imports,
                ChainAge::Kept => imports >= 1 && imports <= part.imports,
            });
            if !of_copy {
                return Some(op.kind.stale());
            }
        }
        if !op.tool.record.shape.serves(op.kind.cutter_use()) {
            return Some(CamRefusal::ToolNotFit);
        }
        if let Some(value) = op.tool.record.refused() {
            return Some(CamRefusal::Value { value });
        }
        op.kind
            .shape_refused(op.tool)
            .or_else(|| op.kind.values_refused(op.tool).map(|value| CamRefusal::Value { value }))
    }
}
