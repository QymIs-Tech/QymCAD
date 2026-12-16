//! The Machining's section of the document: the parts brought in as copies of bodies of the CAD. The one job owned
//! here: turn a request on the section - the bodies or the parts a tool or a row of the plan names - into the operation
//! of the data of the CAM ([`qymcad_cam::CamOp`]) against the document and the facts of its rebuild, and its answer
//! into the change of the section. The data, its invariants and its bytes are `qymcad-cam`'s.

use std::sync::Arc;

use crate::chain::{ChainRead, SectionHeld};
use crate::cuts::operation_asked;
use crate::drills::found_asked;
use crate::kept::OwnSection;
use crate::kit::{KitAt, kept_bytes};
use crate::named::{OperationSort, every_named, named, named_in};
use crate::setups::{asked, machine_asked};
use crate::tools::{renumbered, updated};
use qymcad_cam::{
    Bring, CamOp, CamSection, CopyHeld, ImportAsk, ManualChangeAsk, OperationChangeAsk, OperationDraft, OperationId,
    OperationMoveAsk, PartCopyId, PartSource, PlanRow, RecordOp, ReimportAsk, RemoveAsk, RenameAsk, Renamed, RowUse,
    RowsCarryAsk, RowsUseAsk, Setup, SetupAsk, SetupChangeAsk, SetupCopyAsk, SetupId,
};
use qymcad_doc::{AnyId, BodyRef, ItemRef, Refusal, RefusalPlace, Section, SectionChange, part_of_body};
use qymcad_math::Box3;
use qymcad_phrase::{Key, Phrase, Said, Tone, key};
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{OpCode, SectionCtx, SectionOp, SectionOpHead, SectionRequest, SlotValue};

/// What an operation of the section does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CamStep {
    /// Bring the bodies picked in, as one step.
    Import,
    /// Bring the part picked in again, as its part stands now.
    Reimport,
    /// Take the part picked out.
    Remove,
    /// Make a setup of the copies picked.
    AddSetup,
    /// Change the setup named to what the request asks.
    ChangeSetup,
    /// Remove the setup named and its operations.
    RemoveSetup,
    /// Make the setup named the active one: new operations go into it.
    ActivateSetup,
    /// Make an operation of the sort of what is picked on a copy, in the setup of its part.
    Add(OperationSort),
    /// Change the operation of the sort named to what the request asks.
    Change(OperationSort),
    /// Add a manual step of the words asked to a setup.
    AddManual,
    /// Change the manual step named to what the request asks.
    ChangeManual,
    /// Remove the rows of the plan named, operations and manual steps.
    RemoveOperation,
    /// Carry the row of the plan named before or after another.
    MoveOperation,
    /// Put the rows of the plan named into the setup named, after its last.
    CarryRows,
    /// Name the setup or the operation named.
    Rename,
    /// Leave the rows of the plan named out of the work.
    LeaveOut,
    /// Work the rows of the plan named that are left out.
    Work,
    /// Copy the row of the plan named right after itself.
    DuplicateRow,
    /// Copy the setup named with its rows and its machine.
    DuplicateSetup,
    /// Find every hole of the copy picked and add a drilling to each diameter, as one step.
    FindHoles,
    /// Take the tool of the table named out: one no operation cuts with.
    RemoveTool,
    /// Copy the cutter of the library the tool of the table named came from again, as the library holds it now.
    UpdateTool,
    /// Give the tool of the table named another number.
    NumberTool,
}

impl CamStep {
    /// Every step, in the order they are registered.
    pub(crate) const ALL: [CamStep; 29] = [
        CamStep::Import,
        CamStep::Reimport,
        CamStep::Remove,
        CamStep::AddSetup,
        CamStep::ChangeSetup,
        CamStep::RemoveSetup,
        CamStep::ActivateSetup,
        CamStep::Add(OperationSort::Contour),
        CamStep::Change(OperationSort::Contour),
        CamStep::Add(OperationSort::Pocket),
        CamStep::Change(OperationSort::Pocket),
        CamStep::Add(OperationSort::Drill),
        CamStep::Change(OperationSort::Drill),
        CamStep::Add(OperationSort::Engrave),
        CamStep::Change(OperationSort::Engrave),
        CamStep::AddManual,
        CamStep::ChangeManual,
        CamStep::RemoveOperation,
        CamStep::MoveOperation,
        CamStep::CarryRows,
        CamStep::Rename,
        CamStep::LeaveOut,
        CamStep::Work,
        CamStep::DuplicateRow,
        CamStep::DuplicateSetup,
        CamStep::FindHoles,
        CamStep::RemoveTool,
        CamStep::UpdateTool,
        CamStep::NumberTool,
    ];

    /// The name of the step of the document it makes.
    pub(crate) fn name(self) -> Key {
        match self {
            CamStep::Import => key!("cam-step-import"),
            CamStep::Reimport => key!("cam-step-reimport"),
            CamStep::Remove => key!("cam-step-remove"),
            CamStep::AddSetup => key!("cam-step-setup-add"),
            CamStep::ChangeSetup => key!("cam-step-setup-change"),
            CamStep::RemoveSetup => key!("cam-step-setup-remove"),
            CamStep::ActivateSetup => key!("cam-step-setup-activate"),
            CamStep::Add(OperationSort::Contour) => key!("cam-step-contour"),
            CamStep::Change(OperationSort::Contour) => key!("cam-step-contour-change"),
            CamStep::Add(OperationSort::Pocket) => key!("cam-step-pocket"),
            CamStep::Change(OperationSort::Pocket) => key!("cam-step-pocket-change"),
            CamStep::Add(OperationSort::Drill) => key!("cam-step-drill"),
            CamStep::Change(OperationSort::Drill) => key!("cam-step-drill-change"),
            CamStep::Add(OperationSort::Engrave) => key!("cam-step-engrave"),
            CamStep::Change(OperationSort::Engrave) => key!("cam-step-engrave-change"),
            CamStep::AddManual => key!("cam-step-manual"),
            CamStep::ChangeManual => key!("cam-step-manual-change"),
            CamStep::RemoveOperation => key!("cam-step-operation-remove"),
            CamStep::MoveOperation => key!("cam-step-operation-move"),
            CamStep::CarryRows => key!("cam-step-rows-carry"),
            CamStep::Rename => key!("cam-step-rename"),
            CamStep::LeaveOut => key!("cam-step-leave-out"),
            CamStep::Work => key!("cam-step-work"),
            CamStep::DuplicateRow => key!("cam-step-operation-copy"),
            CamStep::DuplicateSetup => key!("cam-step-setup-copy"),
            CamStep::FindHoles => key!("cam-step-find-holes"),
            CamStep::RemoveTool => key!("cam-step-tool-remove"),
            CamStep::UpdateTool => key!("cam-step-tool-update"),
            CamStep::NumberTool => key!("cam-step-tool-number"),
        }
    }

    /// The code of the operation.
    pub(crate) fn code(self) -> &'static str {
        match self {
            CamStep::Import => "import",
            CamStep::Reimport => "reimport",
            CamStep::Remove => "remove",
            CamStep::AddSetup => "setup-add",
            CamStep::ChangeSetup => "setup-change",
            CamStep::RemoveSetup => "setup-remove",
            CamStep::ActivateSetup => "setup-activate",
            CamStep::Add(OperationSort::Contour) => "contour",
            CamStep::Change(OperationSort::Contour) => "contour-change",
            CamStep::Add(OperationSort::Pocket) => "pocket",
            CamStep::Change(OperationSort::Pocket) => "pocket-change",
            CamStep::Add(OperationSort::Drill) => "drill",
            CamStep::Change(OperationSort::Drill) => "drill-change",
            CamStep::Add(OperationSort::Engrave) => "engrave",
            CamStep::Change(OperationSort::Engrave) => "engrave-change",
            CamStep::AddManual => "manual",
            CamStep::ChangeManual => "manual-change",
            CamStep::RemoveOperation => "operation-remove",
            CamStep::MoveOperation => "operation-move",
            CamStep::CarryRows => "rows-carry",
            CamStep::Rename => "rename",
            CamStep::LeaveOut => "leave-out",
            CamStep::Work => "work",
            CamStep::DuplicateRow => "operation-copy",
            CamStep::DuplicateSetup => "setup-copy",
            CamStep::FindHoles => "find-holes",
            CamStep::RemoveTool => "tool-remove",
            CamStep::UpdateTool => "tool-update",
            CamStep::NumberTool => "tool-number",
        }
    }
}

/// One operation of the Machining's section.
pub(crate) struct CamSectionOp {
    step: CamStep,
    code: OpCode,
    section: OwnSection,
}

impl CamSectionOp {
    /// The operation of `step`.
    ///
    /// # Errors
    ///
    /// Its code is no code: a fault of this crate's own data.
    pub(crate) fn new(step: CamStep, section: &OwnSection) -> Result<CamSectionOp, KitFault> {
        Ok(CamSectionOp { step, code: OpCode::new(step.code())?, section: section.clone() })
    }
}

/// Why a request on the section names nothing the CAM can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MachiningSaid {
    /// A thing picked is no body of a part.
    PickNoBody,
    /// The body of a part is not built.
    BodyUnbuilt,
    /// The part picked is not in the machining.
    PartAbsent,
}

impl Said for MachiningSaid {
    fn phrase(&self) -> Phrase {
        match self {
            MachiningSaid::PickNoBody => Phrase::new(key!("cam-pick-not-a-part-body")),
            MachiningSaid::BodyUnbuilt => Phrase::new(key!("cam-body-not-built")),
            MachiningSaid::PartAbsent => Phrase::new(key!("cam-part-not-brought-in")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MachiningSaid::PickNoBody | MachiningSaid::BodyUnbuilt | MachiningSaid::PartAbsent => Tone::Refusal,
        }
    }
}

/// A refusal of the request as a whole.
pub(crate) fn told(said: &dyn Said) -> Refusal {
    Refusal::told(said, RefusalPlace::Whole)
}

/// THE NUMBER TYPED INTO THE FIELD `field`, if the request sets it: a number, or a formula of no name; a formula over
/// names is refused with `said` - the tool works it out before it asks, as the section reads no names.
pub(crate) fn typed(request: &SectionRequest, field: &str, said: &dyn Said) -> Result<Option<f64>, Refusal> {
    let Some(set) = request.values.iter().find(|set| set.field.as_str() == field) else { return Ok(None) };
    set.input.plain_number().map(Some).ok_or_else(|| told(said))
}

/// THE BODIES THE PICKS OF `request` NAME, each once, in the order picked: a body picked, the body of a face or an edge
/// picked, or the body a part picked whole stands for now (a click on a part of an assembly picks the part).
///
/// # Errors
///
/// A thing picked whole that stands for no body of a part (a sub-assembly, a part with no body yet).
fn brought(request: &SectionRequest, ctx: &SectionCtx<'_>) -> Result<Vec<BodyRef>, Refusal> {
    let mut bodies: Vec<BodyRef> = Vec::new();
    for put in &request.picks {
        let body =
            if let SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Component(part)), sub: None }) = &put.value {
                Some(ctx.facts.part_body(*part).ok_or_else(|| told(&MachiningSaid::PickNoBody))?)
            } else {
                put.value.body()
            };
        if let Some(body) = body.filter(|body| !bodies.contains(body)) {
            bodies.push(body);
        }
    }
    Ok(bodies)
}

/// The body `body` of the CAD to bring in: its part, the name of the part now, the recipe that left it, and its copy
/// when the program took it.
fn bring(ctx: &SectionCtx<'_>, body: BodyRef) -> Result<Bring, Refusal> {
    // the component the body stands for, placed as the view places it: a copy of a pattern of components stands for
    // the body the rebuild made for it, not for the part of the pattern's node
    let standing = ctx.doc.components().store().ids().find(|id| ctx.facts.part_body(*id) == Some(body));
    let component = standing.or_else(|| part_of_body(ctx.doc, body)).ok_or_else(|| told(&MachiningSaid::PickNoBody))?;
    let name =
        ctx.doc.component(component).map(|part| part.name.clone()).ok_or_else(|| told(&MachiningSaid::PickNoBody))?;
    let recipe = ctx.facts.body_recipe(body).ok_or_else(|| told(&MachiningSaid::BodyUnbuilt))?;
    let copy = ctx
        .copies
        .iter()
        .find(|copy| copy.body == body)
        .map_or(CopyHeld::Pending, |copy| CopyHeld::Taken(Arc::clone(&copy.bytes)));
    let placed = qymcad_ops::seen_world(ctx.doc, ctx.facts, AnyId::Component(component))?;
    // the box of the body's mesh where it stands in the world: where its copy is laid, so the stock of a setup grows
    // from it
    let extent = match ctx.facts.body_facts(body).map(|facts| facts.bounds) {
        Some(Box3::Spanned(span)) => span,
        Some(Box3::Empty) | None => return Err(told(&MachiningSaid::BodyUnbuilt)),
    };
    Ok(Bring { source: PartSource { component, body }, name, recipe, copy, placed, extent })
}

/// The part of the section the first body picked was copied from, and the body that stands for its part in the CAD
/// now: a row of the plan names its part by that body, one part to a body.
fn picked_part(request: &SectionRequest, held: &CamSection, ctx: &SectionCtx<'_>) -> Result<PickedPart, Refusal> {
    let body = brought(request, ctx)?.into_iter().next().ok_or_else(|| told(&MachiningSaid::PartAbsent))?;
    let part = held.part_of(body).ok_or_else(|| told(&MachiningSaid::PartAbsent))?;
    let component =
        held.part(part).map(|entry| entry.source.component).ok_or_else(|| told(&MachiningSaid::PartAbsent))?;
    Ok(PickedPart { part, now: ctx.facts.part_body(component) })
}

/// A part of the section picked, and the body that stands for its part in the CAD now (none when it is gone).
struct PickedPart {
    part: PartCopyId,
    now: Option<BodyRef>,
}

impl CamSectionOp {
    /// The setup `request` asks, changing `was`, with the copy of the machine chosen taken off the shelf.
    fn setup_asked(&self, request: &SectionRequest, was: &Setup, ctx: &SectionCtx<'_>) -> Result<SetupAsk, Refusal> {
        let setup = asked(request, &self.section, was)?;
        crate::kit::asked_with(setup, machine_asked(request, was).as_ref(), ctx.shelves)
    }

    /// The setup `request` names made as it asks; what it does not name stays as the setup holds it: its work offset,
    /// its machine.
    fn setup_changed(
        &self,
        request: &SectionRequest,
        held: &CamSection,
        ctx: &SectionCtx<'_>,
    ) -> Result<SetupChangeAsk, Refusal> {
        let id: SetupId = named(request)?;
        let was = held.setup(id).cloned().unwrap_or_else(|| Setup::of(Vec::new()));
        Ok(SetupChangeAsk { id, ask: self.setup_asked(request, &was, ctx)? })
    }

    /// The operation of the CAM `request` asks of the section `held`.
    fn cam_op(&self, request: &SectionRequest, held: &CamSection, ctx: &SectionCtx<'_>) -> Result<CamOp, Refusal> {
        let read = ChainRead::of_section(ctx, SectionHeld { section: held, own: &self.section });
        match self.step {
            CamStep::Import => {
                let bodies =
                    brought(request, ctx)?.into_iter().map(|body| bring(ctx, body)).collect::<Result<_, _>>()?;
                Ok(CamOp::Import(ImportAsk { bodies }))
            }
            CamStep::Reimport => {
                let picked = picked_part(request, held, ctx)?;
                let now = picked.now.ok_or_else(|| told(&MachiningSaid::BodyUnbuilt))?;
                Ok(CamOp::Reimport(ReimportAsk { part: picked.part, body: bring(ctx, now)? }))
            }
            CamStep::Remove => Ok(CamOp::Remove(RemoveAsk { part: picked_part(request, held, ctx)?.part })),
            CamStep::AddSetup => {
                let was = Setup::of(Vec::new());
                Ok(CamOp::Record(RecordOp::AddSetup(self.setup_asked(request, &was, ctx)?)))
            }
            CamStep::ChangeSetup => Ok(CamOp::Record(RecordOp::ChangeSetup(self.setup_changed(request, held, ctx)?))),
            CamStep::RemoveSetup => Ok(CamOp::Record(RecordOp::RemoveSetup(named(request)?))),
            CamStep::ActivateSetup => Ok(CamOp::Record(RecordOp::ActivateSetup(named(request)?))),
            CamStep::Add(sort) => {
                Ok(CamOp::Record(RecordOp::AddOperation(operation_asked(request, read, sort)?.operation())))
            }
            CamStep::Change(sort) => {
                Ok(CamOp::Record(RecordOp::ChangeOperation(operation_changed(request, read, sort)?)))
            }
            CamStep::AddManual => Ok(CamOp::Record(RecordOp::AddManual(crate::manuals::asked(request, held, None)?))),
            CamStep::ChangeManual => Ok(CamOp::Record(RecordOp::ChangeManual(step_changed(request, held)?))),
            CamStep::RemoveOperation => Ok(CamOp::Record(RecordOp::RemoveRows(every_named(request)))),
            CamStep::MoveOperation => Ok(CamOp::Record(RecordOp::MoveOperation(row_carried(request)?))),
            CamStep::CarryRows => {
                let ask = RowsCarryAsk { rows: every_named(request), setup: named(request)? };
                Ok(CamOp::Record(RecordOp::CarryRows(ask)))
            }
            CamStep::Rename => Ok(CamOp::Record(RecordOp::Rename(renamed(request)?))),
            CamStep::LeaveOut | CamStep::Work => {
                let used = if self.step == CamStep::Work { RowUse::Worked } else { RowUse::Suppressed };
                Ok(CamOp::Record(RecordOp::UseRows(RowsUseAsk { rows: every_named(request), used })))
            }
            CamStep::DuplicateRow => Ok(CamOp::Record(RecordOp::DuplicateRow(named(request)?))),
            CamStep::DuplicateSetup => {
                let id: SetupId = named(request)?;
                let at = KitAt { setup: id, sides: ctx.doc.section(self.section.code()), shelves: ctx.shelves };
                let kit = held.setup(id).and_then(|setup| kept_bytes(&setup.kit, at));
                Ok(CamOp::Record(RecordOp::DuplicateSetup(SetupCopyAsk { id, kit })))
            }
            CamStep::FindHoles => Ok(CamOp::Record(RecordOp::AddOperations(found_asked(request, read)?.operations()))),
            CamStep::RemoveTool => Ok(CamOp::Record(RecordOp::RemoveTool(named(request)?))),
            CamStep::UpdateTool => Ok(CamOp::Record(RecordOp::ChangeTool(updated(named(request)?, read)?))),
            CamStep::NumberTool => Ok(CamOp::Record(RecordOp::ChangeTool(renumbered(named(request)?, request, held)?))),
        }
    }
}

/// The operation of `sort` `request` names made as it asks; the name it was given stays.
fn operation_changed(
    request: &SectionRequest,
    read: ChainRead<'_>,
    sort: OperationSort,
) -> Result<OperationChangeAsk, Refusal> {
    let id: OperationId = named(request)?;
    let asked = operation_asked(request, read, sort)?;
    let name = crate::named::operation_named(request, read.section).and_then(|was| was.name.clone());
    Ok(OperationChangeAsk { id, op: OperationDraft { name, ..asked.operation() } })
}

/// The manual step `request` names made as it asks.
fn step_changed(request: &SectionRequest, held: &CamSection) -> Result<ManualChangeAsk, Refusal> {
    let id: OperationId = named(request)?;
    let step = crate::manuals::asked(request, held, held.row(id).and_then(PlanRow::manual))?;
    Ok(ManualChangeAsk { id, step })
}

/// The field of the name of a request that gives a record another.
pub(crate) const NAME: &str = "name";

/// The setup or the operation `request` names, named by its text.
fn renamed(request: &SectionRequest) -> Result<RenameAsk, Refusal> {
    let of = match named::<SetupId>(request) {
        Ok(setup) => Renamed::Setup(setup),
        Err(_) => Renamed::Operation(named(request)?),
    };
    let typed = request.words.iter().find(|set| set.field.as_str() == NAME);
    Ok(RenameAsk { of, name: typed.map(|set| set.text.clone()).unwrap_or_default() })
}

/// The row of the plan `request` names carried before or after the one it was let go on.
fn row_carried(request: &SectionRequest) -> Result<OperationMoveAsk, Refusal> {
    let place = crate::named::place_asked(request)?;
    Ok(OperationMoveAsk { id: named(request)?, onto: named_in(request, crate::named::ONTO)?, place })
}

impl SectionOp for CamSectionOp {
    fn head(&self) -> SectionOpHead {
        SectionOpHead { op: self.code.clone(), name: builtin(self.step.name()) }
    }

    /// The bodies brought in, or the body that stands for the part brought in again now.
    fn copies_of(&self, request: &SectionRequest, ctx: &SectionCtx<'_>) -> Vec<BodyRef> {
        match self.step {
            CamStep::Import => brought(request, ctx).unwrap_or_default(),
            CamStep::Reimport => self
                .section
                .held_in(ctx.doc)
                .ok()
                .and_then(|held| picked_part(request, &held, ctx).ok())
                .and_then(|picked| picked.now)
                .into_iter()
                .collect(),
            CamStep::Remove
            | CamStep::AddSetup
            | CamStep::ChangeSetup
            | CamStep::RemoveSetup
            | CamStep::ActivateSetup
            | CamStep::Add(_)
            | CamStep::Change(_)
            | CamStep::AddManual
            | CamStep::ChangeManual
            | CamStep::RemoveOperation
            | CamStep::MoveOperation
            | CamStep::CarryRows
            | CamStep::Rename
            | CamStep::LeaveOut
            | CamStep::Work
            | CamStep::DuplicateRow
            | CamStep::DuplicateSetup
            | CamStep::FindHoles
            | CamStep::RemoveTool
            | CamStep::UpdateTool
            | CamStep::NumberTool => Vec::new(),
        }
    }

    fn check(&self, request: &SectionRequest, section: &Section, ctx: &SectionCtx<'_>) -> Option<Refusal> {
        let held = match self.section.held(section) {
            Ok(held) => held,
            Err(refusal) => return Some(refusal),
        };
        match self.cam_op(request, &held, ctx) {
            Ok(op) => qymcad_cam::check(&held, &op).map(|refusal| told(&refusal)),
            Err(refusal) => Some(refusal),
        }
    }

    fn apply(
        &self,
        request: &SectionRequest,
        section: &Section,
        ctx: &SectionCtx<'_>,
    ) -> Result<SectionChange, Refusal> {
        let held = self.section.held(section)?;
        let op = self.cam_op(request, &held, ctx)?;
        qymcad_cam::apply(&held, &op).map(|applied| self.section.changed(applied)).map_err(|refusal| told(&refusal))
    }
}
