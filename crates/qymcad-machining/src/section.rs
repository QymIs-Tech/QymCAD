//! The Machining's section of the document: the parts brought in as copies of shapes of the CAD. The one job owned
//! here: turn a request on the section - the bodies, the sketches or the parts a tool or a row of the plan names - into
//! the operation of the data of the CAM ([`qymcad_cam::CamOp`]) against the document and the facts of its rebuild, and
//! its answer into the change of the section. The data, its invariants and its bytes are `qymcad-cam`'s.

use std::sync::Arc;

use crate::chain::{ChainRead, SectionHeld};
use crate::cuts::operation_asked;
use crate::drills::found_asked;
use crate::import_rows::{source_picked, sources_now};
use crate::kept::OwnSection;
use crate::kit::{
    KitAt, KitFrom, KitPicked, KitSaid, asked_again, held_by, kept_bytes, kit_asked, limits_of, machine_asked_of,
    machine_of,
};
use crate::named::{OperationSort, every_named, named};
use crate::plan_asks::{record_carried, renamed, step_changed};
use crate::setups::{MaterialPicked, SetupRead, asked, material_asked};
use crate::sheet::{SheetSaid, SheetSeen};
use crate::tools::{renumbered, replaced, updated};
use qymcad_cam::{
    Bring, CamOp, CamRefusal, CamSection, CopyHeld, FixtureChangeAsk, ImportAsk, KitAsk, KitHome, OperationChangeAsk,
    OperationDraft, OperationId, OwnOutlines, PartCopyId, PartSource, ProgramChangeAsk, RecordOp, ReimportAsk,
    RemoveAsk, RowUse, RowsCarryAsk, RowsUseAsk, Setup, SetupAsk, SetupChangeAsk, SetupCopyAsk, SetupId, ShapeSource,
    SheetSource, SourceOf,
};
use qymcad_doc::{AnyId, BodyRef, Id, Refusal, RefusalPlace, Section, SectionChange, SketchRec, part_of_body};
use qymcad_math::{Box3, Frame3, Length};
use qymcad_ops::{PlateAsk, ShapeOf, ShownBody, SketchRead};
use qymcad_phrase::{Key, Phrase, Said, Tone, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{OpCode, SectionCtx, SectionOp, SectionOpHead, SectionRequest};
use qymcad_toolpath::MachineLimits;

/// What an operation of the section does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CamStep {
    /// Bring the bodies and the sheets of the sketches picked in, as one step.
    Import,
    /// Bring the part picked in again, as its part stands now.
    Reimport,
    /// Take the part picked out.
    Remove,
    /// Lay the part picked again: moved along the table and turned about its upright line.
    LayPart,
    /// Choose the machine and the controller of the project.
    ChooseKit,
    /// Make a setup of the copies picked.
    AddSetup,
    /// Change the setup named to what the request asks.
    ChangeSetup,
    /// Remove the setup named and its operations.
    RemoveSetup,
    /// Make the setup named the active one: new operations go into it.
    ActivateSetup,
    /// Put the operations of the setup named in the order of their cutters, every rule of the work kept.
    OrderByTools,
    /// Make an operation of the sort of what is picked on a copy, in the setup of its part.
    Add(OperationSort),
    /// Change the operation of the sort named to what the request asks.
    Change(OperationSort),
    /// Add a manual step of the words asked to a setup.
    AddManual,
    /// Change the manual step named to what the request asks.
    ChangeManual,
    /// Take the curves of the operation named again, as its part or its sketch stands now.
    TakeAgain,
    /// Take the holes of the operation named again, as its part or its sketch stands now.
    TakeHolesAgain,
    /// Remove the rows of the plan named, operations and manual steps.
    RemoveOperation,
    /// Carry the row of the plan named before or after another.
    MoveOperation,
    /// Carry the setup named before or after another.
    MoveSetup,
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
    /// Lay the template chosen on the part picked: its rows added in the setup asked, as one step.
    LayTemplate,
    /// Lay the operations named at copies, or cut them once again, as one step.
    ChangeCopies,
    /// Take the tool of the table named out: one no operation cuts with.
    RemoveTool,
    /// Copy the cutter of the library the tool of the table named came from again, as the library holds it now.
    UpdateTool,
    /// Put the cutter of a library chosen in place of the tool of the table named, in every operation that cuts with
    /// it.
    ReplaceTool,
    /// Give the tool of the table named another number.
    NumberTool,
    /// Put a clamp into a setup.
    AddFixture,
    /// Change the clamp named to what the request asks.
    ChangeFixture,
    /// Take the clamps named out.
    RemoveFixtures,
    /// Make a program of a setup.
    AddProgram,
    /// Change a program.
    ChangeProgram,
    /// Remove a program.
    RemoveProgram,
    /// Choose the folder of programs.
    ChooseFolder,
}

impl CamStep {
    /// Every step, in the order they are registered.
    pub(crate) const ALL: [CamStep; 59] = [
        CamStep::Import,
        CamStep::Reimport,
        CamStep::Remove,
        CamStep::LayPart,
        CamStep::ChooseKit,
        CamStep::AddSetup,
        CamStep::ChangeSetup,
        CamStep::RemoveSetup,
        CamStep::ActivateSetup,
        CamStep::OrderByTools,
        CamStep::Add(OperationSort::Contour),
        CamStep::Change(OperationSort::Contour),
        CamStep::Add(OperationSort::Pocket),
        CamStep::Change(OperationSort::Pocket),
        CamStep::Add(OperationSort::Flats),
        CamStep::Change(OperationSort::Flats),
        CamStep::Add(OperationSort::Face),
        CamStep::Change(OperationSort::Face),
        CamStep::Add(OperationSort::Slot),
        CamStep::Change(OperationSort::Slot),
        CamStep::Add(OperationSort::Drill),
        CamStep::Change(OperationSort::Drill),
        CamStep::Add(OperationSort::Engrave),
        CamStep::Change(OperationSort::Engrave),
        CamStep::Add(OperationSort::VCarve),
        CamStep::Change(OperationSort::VCarve),
        CamStep::Add(OperationSort::Chamfer),
        CamStep::Change(OperationSort::Chamfer),
        CamStep::Add(OperationSort::Bore),
        CamStep::Change(OperationSort::Bore),
        CamStep::Add(OperationSort::Thread),
        CamStep::Change(OperationSort::Thread),
        CamStep::AddManual,
        CamStep::ChangeManual,
        CamStep::TakeAgain,
        CamStep::TakeHolesAgain,
        CamStep::RemoveOperation,
        CamStep::MoveOperation,
        CamStep::MoveSetup,
        CamStep::CarryRows,
        CamStep::Rename,
        CamStep::LeaveOut,
        CamStep::Work,
        CamStep::DuplicateRow,
        CamStep::DuplicateSetup,
        CamStep::FindHoles,
        CamStep::LayTemplate,
        CamStep::ChangeCopies,
        CamStep::RemoveTool,
        CamStep::UpdateTool,
        CamStep::ReplaceTool,
        CamStep::NumberTool,
        CamStep::AddFixture,
        CamStep::ChangeFixture,
        CamStep::RemoveFixtures,
        CamStep::AddProgram,
        CamStep::ChangeProgram,
        CamStep::RemoveProgram,
        CamStep::ChooseFolder,
    ];

    /// The name of the step of the document it makes.
    pub(crate) fn name(self) -> Key {
        match self {
            CamStep::Import => key!("cam-step-import"),
            CamStep::Reimport => key!("cam-step-reimport"),
            CamStep::Remove => key!("cam-step-remove"),
            CamStep::LayPart => key!("cam-step-lay-part"),
            CamStep::ChooseKit => key!("cam-step-machine"),
            CamStep::AddSetup => key!("cam-step-setup-add"),
            CamStep::ChangeSetup => key!("cam-step-setup-change"),
            CamStep::RemoveSetup => key!("cam-step-setup-remove"),
            CamStep::ActivateSetup => key!("cam-step-setup-activate"),
            CamStep::OrderByTools => key!("cam-step-order-by-tools"),
            CamStep::Add(OperationSort::Contour) => key!("cam-step-contour"),
            CamStep::Change(OperationSort::Contour) => key!("cam-step-contour-change"),
            CamStep::Add(OperationSort::Pocket) => key!("cam-step-pocket"),
            CamStep::Change(OperationSort::Pocket) => key!("cam-step-pocket-change"),
            CamStep::Add(OperationSort::Flats) => key!("cam-step-flats"),
            CamStep::Change(OperationSort::Flats) => key!("cam-step-flats-change"),
            CamStep::Add(OperationSort::Face) => key!("cam-step-face"),
            CamStep::Change(OperationSort::Face) => key!("cam-step-face-change"),
            CamStep::Add(OperationSort::Slot) => key!("cam-step-slot"),
            CamStep::Change(OperationSort::Slot) => key!("cam-step-slot-change"),
            CamStep::Add(OperationSort::Drill) => key!("cam-step-drill"),
            CamStep::Change(OperationSort::Drill) => key!("cam-step-drill-change"),
            CamStep::Add(OperationSort::Engrave) => key!("cam-step-engrave"),
            CamStep::Change(OperationSort::Engrave) => key!("cam-step-engrave-change"),
            CamStep::Add(OperationSort::VCarve) => key!("cam-step-v-carve"),
            CamStep::Change(OperationSort::VCarve) => key!("cam-step-v-carve-change"),
            CamStep::Add(OperationSort::Chamfer) => key!("cam-step-chamfer"),
            CamStep::Change(OperationSort::Chamfer) => key!("cam-step-chamfer-change"),
            CamStep::Add(OperationSort::Bore) => key!("cam-step-bore"),
            CamStep::Change(OperationSort::Bore) => key!("cam-step-bore-change"),
            CamStep::Add(OperationSort::Thread) => key!("cam-step-thread"),
            CamStep::Change(OperationSort::Thread) => key!("cam-step-thread-change"),
            CamStep::AddManual => key!("cam-step-manual"),
            CamStep::ChangeManual => key!("cam-step-manual-change"),
            CamStep::TakeAgain => key!("cam-step-take-again"),
            CamStep::TakeHolesAgain => key!("cam-step-take-holes-again"),
            CamStep::RemoveOperation => key!("cam-step-operation-remove"),
            CamStep::MoveOperation => key!("cam-step-operation-move"),
            CamStep::MoveSetup => key!("cam-step-setup-move"),
            CamStep::CarryRows => key!("cam-step-rows-carry"),
            CamStep::Rename => key!("cam-step-rename"),
            CamStep::LeaveOut => key!("cam-step-leave-out"),
            CamStep::Work => key!("cam-step-work"),
            CamStep::DuplicateRow => key!("cam-step-operation-copy"),
            CamStep::DuplicateSetup => key!("cam-step-setup-copy"),
            CamStep::FindHoles => key!("cam-step-find-holes"),
            CamStep::LayTemplate => key!("cam-step-lay-template"),
            CamStep::ChangeCopies => key!("cam-step-change-copies"),
            CamStep::RemoveTool => key!("cam-step-tool-remove"),
            CamStep::UpdateTool => key!("cam-step-tool-update"),
            CamStep::ReplaceTool => key!("cam-step-tool-replace"),
            CamStep::NumberTool => key!("cam-step-tool-number"),
            CamStep::AddFixture => key!("cam-step-fixture-add"),
            CamStep::ChangeFixture => key!("cam-step-fixture-change"),
            CamStep::RemoveFixtures => key!("cam-step-fixture-remove"),
            CamStep::AddProgram => key!("cam-step-program-add"),
            CamStep::ChangeProgram => key!("cam-step-program-change"),
            CamStep::RemoveProgram => key!("cam-step-program-remove"),
            CamStep::ChooseFolder => key!("cam-step-programs-folder"),
        }
    }

    /// The code of the operation.
    pub(crate) fn code(self) -> &'static str {
        match self {
            CamStep::Import => "import",
            CamStep::Reimport => "reimport",
            CamStep::Remove => "remove",
            CamStep::LayPart => "lay-part",
            CamStep::ChooseKit => "machine",
            CamStep::AddSetup => "setup-add",
            CamStep::ChangeSetup => "setup-change",
            CamStep::RemoveSetup => "setup-remove",
            CamStep::ActivateSetup => "setup-activate",
            CamStep::OrderByTools => "order-by-tools",
            CamStep::Add(OperationSort::Contour) => "contour",
            CamStep::Change(OperationSort::Contour) => "contour-change",
            CamStep::Add(OperationSort::Pocket) => "pocket",
            CamStep::Change(OperationSort::Pocket) => "pocket-change",
            CamStep::Add(OperationSort::Flats) => "flats",
            CamStep::Change(OperationSort::Flats) => "flats-change",
            CamStep::Add(OperationSort::Face) => "face",
            CamStep::Change(OperationSort::Face) => "face-change",
            CamStep::Add(OperationSort::Slot) => "slot",
            CamStep::Change(OperationSort::Slot) => "slot-change",
            CamStep::Add(OperationSort::Drill) => "drill",
            CamStep::Change(OperationSort::Drill) => "drill-change",
            CamStep::Add(OperationSort::Engrave) => "engrave",
            CamStep::Change(OperationSort::Engrave) => "engrave-change",
            CamStep::Add(OperationSort::VCarve) => "v-carve",
            CamStep::Change(OperationSort::VCarve) => "v-carve-change",
            CamStep::Add(OperationSort::Chamfer) => "chamfer",
            CamStep::Change(OperationSort::Chamfer) => "chamfer-change",
            CamStep::Add(OperationSort::Bore) => "bore",
            CamStep::Change(OperationSort::Bore) => "bore-change",
            CamStep::Add(OperationSort::Thread) => "thread",
            CamStep::Change(OperationSort::Thread) => "thread-change",
            CamStep::AddManual => "manual",
            CamStep::ChangeManual => "manual-change",
            CamStep::TakeAgain => "take-again",
            CamStep::TakeHolesAgain => "take-holes-again",
            CamStep::RemoveOperation => "operation-remove",
            CamStep::MoveOperation => "operation-move",
            CamStep::MoveSetup => "setup-move",
            CamStep::CarryRows => "rows-carry",
            CamStep::Rename => "rename",
            CamStep::LeaveOut => "leave-out",
            CamStep::Work => "work",
            CamStep::DuplicateRow => "operation-copy",
            CamStep::DuplicateSetup => "setup-copy",
            CamStep::FindHoles => "find-holes",
            CamStep::LayTemplate => "lay-template",
            CamStep::ChangeCopies => "change-copies",
            CamStep::RemoveTool => "tool-remove",
            CamStep::UpdateTool => "tool-update",
            CamStep::ReplaceTool => "tool-replace",
            CamStep::NumberTool => "tool-number",
            CamStep::AddFixture => "fixture-add",
            CamStep::ChangeFixture => "fixture-change",
            CamStep::RemoveFixtures => "fixture-remove",
            CamStep::AddProgram => "program-add",
            CamStep::ChangeProgram => "program-change",
            CamStep::RemoveProgram => "program-remove",
            CamStep::ChooseFolder => "programs-folder",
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

/// The sources the picks of `request` name, each once, in the order picked.
fn picked_sources(request: &SectionRequest) -> Vec<SourceOf> {
    let mut sources: Vec<SourceOf> = Vec::new();
    for of in request.picks.iter().filter_map(|put| source_picked(&put.value)) {
        if !sources.contains(&of) {
            sources.push(of);
        }
    }
    sources
}

/// THE SHAPES `request` BRINGS IN: the bodies picked, and the sketches picked as sheets of the thickness typed, or of
/// the first one offered.
fn brought(request: &SectionRequest) -> Result<Vec<ShapeSource>, Refusal> {
    let of_thickness = |sketch| sheet_of(sketch, sheet_thickness(request)?.unwrap_or(SheetSource::FIRST));
    let shape = |of| match of {
        SourceOf::Body(body) => Ok(ShapeSource::Body(body)),
        SourceOf::Sketch(sketch) => of_thickness(sketch).map(ShapeSource::Sheet),
    };
    picked_sources(request).into_iter().map(shape).collect()
}

/// The thickness of the sheets `request` types, if it does.
fn sheet_thickness(request: &SectionRequest) -> Result<Option<Length>, Refusal> {
    Ok(typed(request, THICKNESS, &CamRefusal::ThicknessOutOfRange)?.map(Length::mm))
}

/// The sheet of `sketch`, `thickness` thick, refused in words past the range of one.
fn sheet_of(sketch: Id<SketchRec>, thickness: Length) -> Result<SheetSource, Refusal> {
    SheetSource::new(sketch, thickness).ok_or_else(|| told(&CamRefusal::ThicknessOutOfRange))
}

/// The shape as the program copies it.
pub(crate) fn shape_of(source: ShapeSource) -> ShapeOf {
    match source {
        ShapeSource::Body(body) => ShapeOf::Body(body),
        ShapeSource::Sheet(sheet) => ShapeOf::Plate(PlateAsk { sketch: sheet.sketch(), thickness: sheet.thickness() }),
    }
}

/// The shape `source` of the CAD to bring in: its part and the name of it now, the recipe or the print that stands for
/// it, where it lies, and its copy when the program took it.
fn bring(ctx: &SectionCtx<'_>, shown: &[ShownBody], source: ShapeSource) -> Result<Bring, Refusal> {
    let mut bring = match source {
        ShapeSource::Body(body) => bring_body(ctx, shown, body)?,
        ShapeSource::Sheet(sheet) => bring_sheet(ctx, sheet)?,
    };
    let of = shape_of(source);
    if let Some(copy) = ctx.copies.iter().find(|copy| copy.of == of) {
        bring.copy = CopyHeld::Taken(Arc::clone(&copy.bytes));
        // read as the step is made, not by every check of a draft: each outline walks every point of the shape
        let placed = bring.placed;
        bring.sides = match source {
            ShapeSource::Body(body) => OwnOutlines::of(|plane| ctx.facts.body_outline(body, plane.moved(placed))),
            ShapeSource::Sheet(sheet) => crate::sheet::sides(sketches_of(ctx), sheet)?,
        };
    }
    Ok(bring)
}

/// The sketches of the document of `ctx` to read.
fn sketches_of<'a>(ctx: &SectionCtx<'a>) -> SketchRead<'a> {
    SketchRead { doc: ctx.doc, facts: ctx.facts, evaluation: ctx.evaluation }
}

/// The sheet `sheet` to bring in, its copy not taken: named after its sketch.
fn bring_sheet(ctx: &SectionCtx<'_>, sheet: SheetSource) -> Result<Bring, Refusal> {
    let read = sketches_of(ctx);
    let SheetSeen { component, print, placed, extent, outline, .. } = crate::sheet::seen(read, sheet)?;
    let name = ctx.doc.sketch(sheet.sketch()).map(|sketch| sketch.name.clone());
    Ok(Bring {
        source: PartSource { component, shape: ShapeSource::Sheet(sheet) },
        name: name.ok_or_else(|| told(&SheetSaid::Gone))?,
        recipe: print,
        copy: CopyHeld::Pending,
        placed,
        extent,
        outline,
        sides: OwnOutlines::default(),
    })
}

/// The body `body` of the CAD to bring in, its copy not taken: its part, the name of the part now, the recipe that left
/// it.
fn bring_body(ctx: &SectionCtx<'_>, shown: &[ShownBody], body: BodyRef) -> Result<Bring, Refusal> {
    // the component the body stands in, placed as the view places it: a body of a copy of a pattern of components
    // stands in that copy, not in the part of the pattern's node
    let standing = shown.iter().find(|one| one.body == body).map(|one| one.part);
    let component = standing.or_else(|| part_of_body(ctx.doc, body)).ok_or_else(|| told(&MachiningSaid::PickNoBody))?;
    let name =
        ctx.doc.component(component).map(|part| part.name.clone()).ok_or_else(|| told(&MachiningSaid::PickNoBody))?;
    let recipe = ctx.facts.body_recipe(body).ok_or_else(|| told(&MachiningSaid::BodyUnbuilt))?;
    let placed = qymcad_ops::seen_world(ctx.doc, ctx.facts, AnyId::Component(component))?;
    // the box of the body's mesh where it stands in the world: where its copy is laid, so the stock of a setup grows
    // from it
    let extent = match ctx.facts.body_facts(body).map(|facts| facts.bounds) {
        Some(Box3::Spanned(span)) => span,
        Some(Box3::Empty) | None => return Err(told(&MachiningSaid::BodyUnbuilt)),
    };
    let source = PartSource { component, shape: ShapeSource::Body(body) };
    let outline = ctx.facts.body_outline(body, Frame3::WORLD);
    Ok(Bring { source, name, recipe, copy: CopyHeld::Pending, placed, extent, outline, sides: OwnOutlines::default() })
}

/// The part of the section copied from the first source picked, and what stands for it in the CAD now - a sheet as
/// thick as the request types, or as it is: a row of the plan names its part by its source, one part to each.
fn picked_part(request: &SectionRequest, held: &CamSection, ctx: &SectionCtx<'_>) -> Result<PickedPart, Refusal> {
    let of = picked_sources(request).into_iter().next().ok_or_else(|| told(&MachiningSaid::PartAbsent))?;
    let part = held.part_of(of).ok_or_else(|| told(&MachiningSaid::PartAbsent))?;
    let now = match (sources_now(ctx.doc, ctx.facts, held).get(&part).copied(), sheet_thickness(request)?) {
        (Some(ShapeSource::Sheet(sheet)), Some(typed)) => Some(ShapeSource::Sheet(sheet_of(sheet.sketch(), typed)?)),
        (now, _) => now,
    };
    Ok(PickedPart { part, now })
}

/// A part of the section picked, and what stands for it in the CAD now (none when it is gone).
struct PickedPart {
    part: PartCopyId,
    now: Option<ShapeSource>,
}

/// The setup a request on a setup changes, by its id - `None` for one being made - and the section that holds it.
#[derive(Clone, Copy)]
struct SetupOf<'a> {
    held: &'a CamSection,
    id: Option<SetupId>,
}

/// A setup of the section held, whose machine is read.
#[derive(Clone, Copy)]
struct KitOf<'a> {
    setup: SetupId,
    held: &'a CamSection,
}

impl CamSectionOp {
    /// Where the bytes of the kits of the section are read from.
    fn kits<'a>(&'a self, ctx: &SectionCtx<'a>) -> KitFrom<'a> {
        KitFrom { sides: ctx.doc.section(self.section.code()), shelves: ctx.shelves, own: &self.section }
    }

    /// The setup `request` asks of `held`, changing the setup `changing` - a fresh one where it is `None`.
    fn setup_asked(
        &self,
        request: &SectionRequest,
        changing: SetupOf<'_>,
        ctx: &SectionCtx<'_>,
    ) -> Result<Setup, Refusal> {
        let SetupOf { held, id } = changing;
        let was = id.and_then(|id| held.setup(id)).cloned().unwrap_or_else(|| Setup::of(Vec::new()));
        let chain = ChainRead::of_section(ctx, SectionHeld { section: held, own: &self.section });
        let setup = asked(request, SetupRead { chain, was: &was, changing: id })?;
        let material = material_asked(MaterialPicked { request, was: &was }, ctx.shelves)?;
        Ok(Setup { material, ..setup })
    }

    /// THE MACHINE THE PROJECT TAKES WITH A SETUP while none is chosen for it: that of the active setup, for an older
    /// project whose setups keep their own; else the one the person works with, as `request` names it.
    fn first_kit(
        &self,
        request: &SectionRequest,
        held: &CamSection,
        ctx: &SectionCtx<'_>,
    ) -> Result<Option<KitAsk>, Refusal> {
        if held.kit().is_some() {
            return Ok(None);
        }
        let now = held_by(held);
        if now.home != KitHome::Project {
            return Ok(asked_again(&now, self.kits(ctx)));
        }
        let from = self.kits(ctx);
        KitPicked::of(&request.choices, from, Some(&now)).map(|picked| kit_asked(&picked, &now, from)).transpose()
    }

    /// The setup `request` names made as it asks; what it does not name stays as the setup holds it: its work offset.
    fn setup_changed(
        &self,
        request: &SectionRequest,
        held: &CamSection,
        ctx: &SectionCtx<'_>,
    ) -> Result<SetupChangeAsk, Refusal> {
        let id: SetupId = named(request)?;
        Ok(SetupChangeAsk { id, setup: self.setup_asked(request, SetupOf { held, id: Some(id) }, ctx)? })
    }

    /// What the machine of the setup `of` holds its rates by once `op` is applied: the machine `op` chooses for the
    /// project, else the one the setup is written for.
    fn limits_in(&self, op: &CamOp, of: KitOf<'_>, ctx: &SectionCtx<'_>) -> MachineLimits {
        let projects = || of.held.kit_in(of.setup).home == KitHome::Project;
        let asked = match op {
            CamOp::Record(RecordOp::ChooseKit(ask)) => Some(ask),
            CamOp::Record(RecordOp::AddSetup(ask)) if projects() => ask.first.as_ref(),
            CamOp::Import(_) | CamOp::Reimport(_) | CamOp::Remove(_) | CamOp::Lay(_) | CamOp::Record(_) => None,
        };
        let machine = match asked {
            Some(ask) => machine_asked_of(ask),
            None => machine_of(of.held, KitAt { setup: of.setup, from: self.kits(ctx) }),
        };
        limits_of(machine.as_deref())
    }

    /// THE BRINGING IN `request` ASKS: the bodies and sheets it picks, laid beside the copies of the view; a copy it
    /// names left out of the view takes no room.
    fn import_asked(&self, request: &SectionRequest, ctx: &SectionCtx<'_>) -> Result<CamOp, Refusal> {
        let shown = ctx.facts.shown_bodies();
        let bodies = brought(request)?.into_iter().map(|one| bring(ctx, &shown, one)).collect::<Result<_, _>>()?;
        let unseen = crate::setups::picked_parts(request, crate::import_window::UNSEEN, &self.section)?;
        Ok(CamOp::Import(ImportAsk { bodies, unseen }))
    }

    /// The operation of the CAM `request` asks of the section `held`.
    fn cam_op(&self, request: &SectionRequest, held: &CamSection, ctx: &SectionCtx<'_>) -> Result<CamOp, Refusal> {
        let read = ChainRead::of_section(ctx, SectionHeld { section: held, own: &self.section });
        match self.step {
            CamStep::Import => self.import_asked(request, ctx),
            CamStep::Reimport => {
                let picked = picked_part(request, held, ctx)?;
                let sheet = held.part(picked.part).is_some_and(|part| part.source.shape.sheet().is_some());
                let gone = || if sheet { told(&SheetSaid::Gone) } else { told(&MachiningSaid::BodyUnbuilt) };
                let now = picked.now.ok_or_else(gone)?;
                Ok(CamOp::Reimport(ReimportAsk {
                    part: picked.part,
                    body: bring(ctx, &ctx.facts.shown_bodies(), now)?,
                }))
            }
            CamStep::Remove => Ok(CamOp::Remove(RemoveAsk { part: picked_part(request, held, ctx)?.part })),
            CamStep::LayPart => Ok(CamOp::Lay(crate::lay_tool::lay_asked(request, read)?)),
            CamStep::ChooseKit => {
                let now = held_by(held);
                let picked = KitPicked::of(&request.choices, self.kits(ctx), Some(&now));
                let ask = kit_asked(&picked.ok_or_else(|| told(&KitSaid::MachineGone))?, &now, self.kits(ctx))?;
                Ok(CamOp::Record(RecordOp::ChooseKit(ask)))
            }
            CamStep::AddSetup => {
                let setup = self.setup_asked(request, SetupOf { held, id: None }, ctx)?;
                let first = self.first_kit(request, held, ctx)?;
                Ok(CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk { setup, first }))))
            }
            CamStep::ChangeSetup => {
                Ok(CamOp::Record(RecordOp::ChangeSetup(Box::new(self.setup_changed(request, held, ctx)?))))
            }
            CamStep::RemoveSetup => Ok(CamOp::Record(RecordOp::RemoveSetup(named(request)?))),
            CamStep::ActivateSetup => Ok(CamOp::Record(RecordOp::ActivateSetup(named(request)?))),
            CamStep::OrderByTools => Ok(CamOp::Record(RecordOp::OrderByTools(named(request)?))),
            CamStep::Add(sort) => Ok(CamOp::Record(crate::cuts::operations_added(request, read, sort)?)),
            CamStep::Change(sort) => {
                Ok(CamOp::Record(RecordOp::ChangeOperation(Box::new(operation_changed(request, read, sort)?))))
            }
            CamStep::AddManual => Ok(CamOp::Record(RecordOp::AddManual(crate::manuals::asked(request, held, None)?))),
            CamStep::ChangeManual => Ok(CamOp::Record(RecordOp::ChangeManual(step_changed(request, held)?))),
            CamStep::TakeAgain | CamStep::TakeHolesAgain => Ok(CamOp::Record(RecordOp::ChangeOperation(Box::new(
                crate::taken::taken_again(named(request)?, read)?,
            )))),
            CamStep::RemoveOperation => Ok(CamOp::Record(RecordOp::RemoveRows(every_named(request)))),
            CamStep::MoveOperation => Ok(CamOp::Record(RecordOp::MoveOperation(record_carried(request)?))),
            CamStep::MoveSetup => Ok(CamOp::Record(RecordOp::MoveSetup(record_carried(request)?))),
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
                // a setup written for the machine of the project is copied with none of its own
                let own = Some(held.kit_in(id)).filter(|kit| kit.home != KitHome::Project);
                let kit = own.and_then(|own| kept_bytes(&own, self.kits(ctx)));
                Ok(CamOp::Record(RecordOp::DuplicateSetup(SetupCopyAsk { id, kit })))
            }
            CamStep::FindHoles => Ok(CamOp::Record(RecordOp::AddRows(found_asked(request, read)?.rows()))),
            CamStep::LayTemplate => {
                Ok(CamOp::Record(RecordOp::AddRows(crate::templates::template_asked(request, read)?.drafts.rows)))
            }
            CamStep::ChangeCopies => Ok(CamOp::Record(RecordOp::ChangeCopies(crate::patterns::copies_asked(request)?))),
            CamStep::RemoveTool => Ok(CamOp::Record(RecordOp::RemoveTool(named(request)?))),
            CamStep::UpdateTool => Ok(CamOp::Record(RecordOp::ChangeTool(Box::new(updated(named(request)?, read)?)))),
            CamStep::ReplaceTool => {
                Ok(CamOp::Record(RecordOp::ChangeTool(Box::new(replaced(named(request)?, request, read)?))))
            }
            CamStep::NumberTool => {
                Ok(CamOp::Record(RecordOp::ChangeTool(Box::new(renumbered(named(request)?, request, held)?))))
            }
            CamStep::AddFixture => {
                Ok(CamOp::Record(RecordOp::AddFixture(crate::fixtures::asked(request, held, &self.section)?)))
            }
            CamStep::ChangeFixture => {
                let fixture = crate::fixtures::asked(request, held, &self.section)?;
                Ok(CamOp::Record(RecordOp::ChangeFixture(FixtureChangeAsk { id: named(request)?, fixture })))
            }
            CamStep::RemoveFixtures => Ok(CamOp::Record(RecordOp::RemoveFixtures(every_named(request)))),
            CamStep::AddProgram => {
                Ok(CamOp::Record(RecordOp::AddProgram(crate::program_asks::program_asked(request, held)?)))
            }
            CamStep::ChangeProgram => {
                let program = crate::program_asks::program_asked(request, held)?;
                Ok(CamOp::Record(RecordOp::ChangeProgram(ProgramChangeAsk { id: named(request)?, program })))
            }
            CamStep::RemoveProgram => Ok(CamOp::Record(RecordOp::RemoveProgram(named(request)?))),
            CamStep::ChooseFolder => {
                Ok(CamOp::Record(RecordOp::ChooseFolder(crate::program_asks::folder_asked(request)?)))
            }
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

/// The field of the thickness of the sheets a request brings in.
pub(crate) const THICKNESS: &str = "thickness";

impl SectionOp for CamSectionOp {
    fn head(&self) -> SectionOpHead {
        SectionOpHead { op: self.code.clone(), name: builtin(self.step.name()) }
    }

    /// The shapes brought in, or the one that stands for the part brought in again now; a request the check refuses
    /// asks none.
    fn copies_of(&self, request: &SectionRequest, ctx: &SectionCtx<'_>) -> Vec<ShapeOf> {
        match self.step {
            CamStep::Import => brought(request).unwrap_or_default().into_iter().map(shape_of).collect(),
            CamStep::Reimport => self
                .section
                .held_in(ctx.doc)
                .ok()
                .and_then(|held| picked_part(request, &held, ctx).ok())
                .and_then(|picked| picked.now)
                .map(shape_of)
                .into_iter()
                .collect(),
            CamStep::Remove
            | CamStep::LayPart
            | CamStep::ChooseKit
            | CamStep::AddSetup
            | CamStep::ChangeSetup
            | CamStep::RemoveSetup
            | CamStep::ActivateSetup
            | CamStep::OrderByTools
            | CamStep::Add(_)
            | CamStep::Change(_)
            | CamStep::AddManual
            | CamStep::ChangeManual
            | CamStep::TakeAgain
            | CamStep::TakeHolesAgain
            | CamStep::RemoveOperation
            | CamStep::MoveOperation
            | CamStep::MoveSetup
            | CamStep::CarryRows
            | CamStep::Rename
            | CamStep::LeaveOut
            | CamStep::Work
            | CamStep::DuplicateRow
            | CamStep::DuplicateSetup
            | CamStep::FindHoles
            | CamStep::LayTemplate
            | CamStep::ChangeCopies
            | CamStep::RemoveTool
            | CamStep::UpdateTool
            | CamStep::ReplaceTool
            | CamStep::NumberTool
            | CamStep::AddFixture
            | CamStep::ChangeFixture
            | CamStep::RemoveFixtures
            | CamStep::AddProgram
            | CamStep::ChangeProgram
            | CamStep::RemoveProgram
            | CamStep::ChooseFolder => Vec::new(),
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
        // the rates a material offers follow the machine, the material and the cutter the step changed
        let limits = |setup: SetupId| self.limits_in(&op, KitOf { setup, held: &held }, ctx);
        // a part brought in again carries its operations onto the new copy in the same step
        let applied = qymcad_cam::apply(&held, &op).and_then(|applied| match &op {
            CamOp::Reimport(ask) => {
                let carry =
                    crate::carry::CarryIn { part: ask.part, source: &ask.body.source.shape, ctx, own: &self.section };
                crate::carry::carried_in(applied, carry)
            }
            CamOp::Import(_) | CamOp::Remove(_) | CamOp::Lay(_) | CamOp::Record(_) => Ok(applied),
        });
        let applied = applied.and_then(|applied| applied.rated(&held, &limits));
        applied.map(|applied| self.section.changed(applied)).map_err(|refusal| told(&refusal))
    }
}
