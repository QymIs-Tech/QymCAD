//! The operations on the records of the CAM section that copy no shape: make, change and remove a setup; add, change
//! and remove an operation of a setup. The one job owned here: the check of each and the change of the section it
//! makes, and the one check of a record of an operation, for an operation of the section and for a file read.

use crate::{
    CamOperation, CamRefusal, CamSection, CamTool, CamToolId, Made, OperationDraft, OperationId, OperationKind, Setup,
    SetupId,
};

/// Change the setup `id` to `setup`.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupChangeAsk {
    /// Which.
    pub id: SetupId,
    /// What it is made of now.
    pub setup: Setup,
}

/// Change the operation `id` to `op`: its place in the plan kept.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationChangeAsk {
    /// Which.
    pub id: OperationId,
    /// What it is now.
    pub op: OperationDraft,
}

/// An operation on a setup or an operation of the section.
#[derive(Clone, Debug, PartialEq)]
pub enum RecordOp {
    /// Make a setup.
    AddSetup(Setup),
    /// Change a setup.
    ChangeSetup(SetupChangeAsk),
    /// Remove a setup and its operations.
    RemoveSetup(SetupId),
    /// Add an operation after the last, its tool found in the table or put in.
    AddOperation(OperationDraft),
    /// Add operations after the last, in their order, as one step: the drillings of the holes found on a part.
    AddOperations(Vec<OperationDraft>),
    /// Change an operation.
    ChangeOperation(OperationChangeAsk),
    /// Remove an operation.
    RemoveOperation(OperationId),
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
        RecordOp::AddSetup(setup) => section.setup_refused(setup),
        RecordOp::ChangeSetup(ask) => setup_change_refused(section, ask),
        RecordOp::RemoveSetup(id) => section.setup(*id).is_none().then_some(CamRefusal::NoSuchSetup { setup: *id }),
        RecordOp::AddOperation(op) => section.record_refused(&op.checked(), ChainAge::Current),
        RecordOp::AddOperations(ops) => match ops.first() {
            None => Some(CamRefusal::NothingToAdd),
            Some(_) => ops.iter().find_map(|op| section.record_refused(&op.checked(), ChainAge::Current)),
        },
        RecordOp::ChangeOperation(ask) => operation_change_refused(section, ask),
        RecordOp::RemoveOperation(id) => {
            section.operation(*id).is_none().then_some(CamRefusal::NoSuchOperation { operation: *id })
        }
        RecordOp::ChangeTool(ask) => tool_change_refused(section, ask),
        RecordOp::RemoveTool(id) => tool_removal_refused(section, *id),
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
/// same tool as another of the table - two of one number and one cutter are one - or an operation naming it that the
/// tool asked would not cut: a kind it does not serve, a hole it is wider than.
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
    section.operations().filter(|entry| entry.op.tool == ask.id).find_map(|entry| {
        let checked = Checked { setup: entry.op.setup, kind: &entry.op.kind, tool: &ask.tool };
        section.record_refused(&checked, ChainAge::Kept)
    })
}

/// Why the setup of `ask` may not change: none such, asked as it is, its values, or a part left out an operation of
/// the setup cuts on - the operation would be left on a part its setup no longer holds.
fn setup_change_refused(section: &CamSection, ask: &SetupChangeAsk) -> Option<CamRefusal> {
    let Some(held) = section.setup(ask.id) else { return Some(CamRefusal::NoSuchSetup { setup: ask.id }) };
    if *held == ask.setup.kept() {
        return Some(CamRefusal::SetupUnchanged { setup: ask.id });
    }
    section.setup_refused(&ask.setup).or_else(|| {
        section.operations_of(ask.id).find_map(|entry| {
            let part = entry.op.part();
            (!ask.setup.parts.contains(&part)).then_some(CamRefusal::PartCut { part, operation: entry.id })
        })
    })
}

/// Why the operation of `ask` may not change: none such, asked as it is, or its record.
fn operation_change_refused(section: &CamSection, ask: &OperationChangeAsk) -> Option<CamRefusal> {
    let unchanged = |held: &CamOperation| {
        held.setup == ask.op.setup
            && held.name == ask.op.name
            && held.kind == ask.op.kind
            && section.tool(held.tool).is_some_and(|tool| tool.same(&ask.op.tool))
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

/// `op` applied to `section`, checked before: the record it made or changed.
///
/// # Errors
///
/// [`CamRefusal::NoMoreIds`] when every id was given; the refusal of a record gone, which the check met first.
pub(crate) fn applied(section: &mut CamSection, op: &RecordOp) -> Result<Made, CamRefusal> {
    match op {
        RecordOp::AddSetup(setup) => {
            let id = section.fresh_setup().ok_or(CamRefusal::NoMoreIds)?;
            section.put_setup(id, setup.kept());
            Ok(Made::Setup(id))
        }
        RecordOp::ChangeSetup(ask) => {
            section.put_setup(ask.id, ask.setup.kept());
            Ok(Made::Setup(ask.id))
        }
        RecordOp::RemoveSetup(id) => {
            section.take_setup(*id).ok_or(CamRefusal::NoSuchSetup { setup: *id })?;
            Ok(Made::Nothing)
        }
        RecordOp::AddOperation(op) => {
            let id = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
            put_draft(section, id, op)?;
            Ok(Made::Operation(id))
        }
        RecordOp::AddOperations(ops) => {
            let mut made = Vec::with_capacity(ops.len());
            for op in ops {
                let id = section.fresh_operation().ok_or(CamRefusal::NoMoreIds)?;
                put_draft(section, id, op)?;
                made.push(id);
            }
            Ok(Made::Operations(made))
        }
        RecordOp::ChangeOperation(ask) => {
            put_draft(section, ask.id, &ask.op)?;
            Ok(Made::Operation(ask.id))
        }
        RecordOp::RemoveOperation(id) => {
            section.take_operation(*id).ok_or(CamRefusal::NoSuchOperation { operation: *id })?;
            Ok(Made::Nothing)
        }
        RecordOp::ChangeTool(ask) => {
            section.put_tool(ask.id, ask.tool.clone());
            Ok(Made::Tool(ask.id))
        }
        RecordOp::RemoveTool(id) => {
            section.take_tool(*id).ok_or(CamRefusal::NoSuchTool { tool: *id })?;
            Ok(Made::Nothing)
        }
    }
}

/// The draft `op` put under `id`, its tool found in the table or put in.
fn put_draft(section: &mut CamSection, id: OperationId, op: &OperationDraft) -> Result<(), CamRefusal> {
    let tool = section.tool_for(&op.tool).ok_or(CamRefusal::NoMoreIds)?;
    section.put_operation(id, op.clone().operation(tool));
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
        let taken = op.kind.taken();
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
