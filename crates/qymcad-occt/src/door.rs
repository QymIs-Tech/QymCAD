//! THE BUILD DOOR every operation goes through, once, for all of them: the source checked, the work at its size (the
//! exact limiting construction and the step back are the work's, through [`size::attempt`]), the result cleaned and
//! checked, the intent judged by [`judge_intent`], the faces, edges and vertices named, the display mesh laid. A trial runs the
//! same and lands nothing; the session lands what the door gives back.
//!
//! Nothing an operation would otherwise have to remember is left to it: a new operation that skipped a step of this
//! door would land a body nobody checked.

mod clean;
pub(crate) mod land;
pub(crate) mod size;

use std::collections::HashMap;

use qymcad_kernel_port::{
    BodyKey, BodyOperation, BodyVertex, DiagnosticSink, EdgeLine, GeomQuality, InputBody, Intent, KernelRefusal,
    LandingNote, NameId, NamedAfter, OpKind, PieceCount, ReadFaceName, RefusalReason, Stop, VolumeChange,
    VolumeReading, Work, judge_intent, met_to_a_percent,
};
use qymcad_mesh::Built;

use crate::bridge::{self, BodyKindOf, Context, Laying, Precision, Refused, Shape, TrianglesHeld};
use crate::memo::{KeptUnder, SharedMemo};
use crate::naming::{self, NamingAsk, Recipe};
use crate::ops::{self, Made, OpCx, SizeTaken};
use qymcad_threads::ThreadBudget;

/// What one run of the door works with: the bridge, the quality of the display meshes, the sink of developer detail, the
/// threads the program's own part of the work is spread over, and the stop it listens to between its steps.
#[derive(Clone, Copy)]
pub(crate) struct Run<'a> {
    /// The context of the session's calls.
    pub(crate) cx: &'a Context,
    /// The quality of the display meshes.
    pub(crate) quality: GeomQuality,
    /// Where developer detail goes.
    pub(crate) sink: &'a DiagnosticSink,
    /// The threads of the session.
    pub(crate) threads: &'a ThreadBudget,
    /// The stop.
    pub(crate) stop: &'a dyn Stop,
}

/// The bodies the door reads and the memory of long works it keeps.
#[derive(Clone, Copy)]
pub(crate) struct Bodies<'a> {
    /// The held shapes.
    pub(crate) shapes: &'a HashMap<BodyKey, Shape>,
    /// The factory's memory of blends and solids of meshes.
    pub(crate) memo: &'a SharedMemo,
}

/// What the door gives back: the shape to land and what the landing says.
pub(crate) struct Finished {
    /// The shape, cleaned, judged and named.
    pub(crate) shape: Shape,
    /// Its display mesh.
    pub(crate) built: Built<NameId>,
    /// How far the mesh is laid from the shape.
    pub(crate) sag: qymcad_math::Length,
    /// Its naming facts.
    pub(crate) names: NamedAfter,
    /// What the person is told in yellow.
    pub(crate) notes: Vec<LandingNote>,
    /// For a body brought in from a file: the name each face of the read solid landed as, by its place in the file.
    pub(crate) read_faces: Vec<ReadFaceName>,
    /// Every named edge as it is drawn.
    pub(crate) lines: Vec<EdgeLine>,
    /// Every vertex a named edge ends at, under the name the naming gave it.
    pub(crate) vertices: Vec<BodyVertex>,
}

/// The refusal of `op`, its developer detail noted in the sink.
pub(crate) fn refusal(sink: &DiagnosticSink, op: OpKind, refused: &Refused) -> KernelRefusal {
    sink.note(refused.diagnostic(op));
    KernelRefusal { op, reason: refused.reason() }
}

/// `Stopped` when the stop is asked.
pub(crate) fn heard(stop: &dyn Stop) -> Result<(), Refused> {
    if stop.asked() { Err(Refused::of(RefusalReason::Stopped, "door/stop")) } else { Ok(()) }
}

/// What the judge of an intent reads of the bodies on each side of an operation ([`judge_intent`]): only an intent
/// that compares volumes needs the exact volume, which on spline faces is the dearest question a landing asks -
/// 43 % of the thread time of a full rebuild of the shipped propeller (5 fillets, a chamfer, cuts), every fillet
/// measured before and after though its intent ([`Intent::ChangesFaces`]) reads neither. What it reads is read to a
/// percent first, and exactly only where a percent leaves a doubt ([`met_to_a_percent`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reads {
    /// Nothing: the intent holds whatever the result is.
    Nothing,
    /// How many solids the result is.
    PiecesAfter,
    /// The volume of the result.
    VolumeAfter,
    /// The volume of the source and of the result.
    VolumeBoth,
}

impl Reads {
    /// What `intent` reads.
    fn of(intent: Intent) -> Reads {
        match intent {
            Intent::AddsVolume | Intent::RemovesVolumeInside => Reads::VolumeBoth,
            Intent::KeepsVolumeInside => Reads::VolumeAfter,
            Intent::SplitsInto { .. } => Reads::PiecesAfter,
            Intent::ChangesFaces | Intent::Places => Reads::Nothing,
        }
    }

    /// The reading of the source the intent compares with, its volume to `precision`: [`VolumeReading::NOTHING`]
    /// where it reads none.
    fn before(self, cx: &Context, source: Option<&Shape>, precision: Precision) -> Result<VolumeReading, Refused> {
        match self {
            Reads::VolumeBoth => reading(cx, source, precision),
            Reads::Nothing | Reads::PiecesAfter | Reads::VolumeAfter => Ok(VolumeReading::NOTHING),
        }
    }

    /// The reading of the result: its solids counted where the intent counts them, its volume measured where it
    /// compares it.
    fn after(self, cx: &Context, shape: &Shape, precision: Precision) -> Result<VolumeReading, Refused> {
        match self {
            Reads::VolumeBoth | Reads::VolumeAfter => reading(cx, Some(shape), precision),
            Reads::PiecesAfter => {
                let kind = bridge::kind(cx, shape)?;
                Ok(VolumeReading { pieces: PieceCount::of(kind.solids), ..VolumeReading::NOTHING })
            }
            Reads::Nothing => Ok(VolumeReading::NOTHING),
        }
    }
}

/// A body measured for the intent: its volume to `precision` (none for a sheet) and how many solids it is.
pub(crate) fn reading(cx: &Context, shape: Option<&Shape>, precision: Precision) -> Result<VolumeReading, Refused> {
    let Some(shape) = shape else { return Ok(VolumeReading::NOTHING) };
    let kind = bridge::kind(cx, shape)?;
    let volume = match kind.body {
        BodyKindOf::Solid => bridge::volume(cx, shape, precision)?,
        BodyKindOf::Sheet | BodyKindOf::Empty => qymcad_math::Volume::ZERO,
    };
    Ok(VolumeReading { volume, pieces: PieceCount::of(kind.solids), tool: qymcad_kernel_port::ToolVolume::NoTool })
}

/// THE DOOR: `op` built from the held bodies, cleaned, judged, named and tessellated, nothing landed.
pub(crate) fn build(run: Run<'_>, held: Bodies<'_>, op: &BodyOperation) -> Result<Finished, KernelRefusal> {
    let Bodies { shapes, memo } = held;
    let kind = op.work.kind();
    let refuse = |refused: Refused| refusal(run.sink, kind, &refused);
    op.source_check().map_err(|reason| refuse(Refused::of(reason, "door/source")))?;
    let source = match op.source {
        Some(key) => Some(shapes.get(&key).ok_or_else(|| {
            refuse(Refused::of(RefusalReason::BodyNotHeld { input: InputBody::Source }, "door/source"))
        })?),
        None => None,
    };
    heard(run.stop).map_err(refuse)?;
    // read to a percent first: the exact volume is asked only where a percent leaves a doubt
    let before = Reads::of(op.intent).before(run.cx, source, Precision::Rough).map_err(refuse)?;
    let mut ocx = OpCx {
        cx: run.cx,
        shapes,
        source,
        memo,
        threads: run.threads,
        stop: run.stop,
        roles: &op.roles,
        keep_cleaned: None,
    };
    let made = ops::run(&mut ocx, &op.work).map_err(refuse)?;
    let kept = ocx.keep_cleaned.take().map(|under| KeepCleaned { memo, under });
    heard(run.stop).map_err(refuse)?;
    match op.work {
        Work::LandImport(_) => land_import(run, made, op).map_err(refuse),
        Work::Prism(_)
        | Work::Revolve(_)
        | Work::Sweep(_)
        | Work::Loft(_)
        | Work::Primitive(_)
        | Work::Fillet(_)
        | Work::Chamfer(_)
        | Work::Hole(_)
        | Work::Helical(_)
        | Work::Shell(_)
        | Work::Thicken(_)
        | Work::Draft(_)
        | Work::PushFace(_)
        | Work::RemoveFaces(_)
        | Work::SplitFaces(_)
        | Work::SplitBody(_)
        | Work::Pattern(_)
        | Work::FeaturePattern(_)
        | Work::Mirror(_)
        | Work::Move(_)
        | Work::Trim(_)
        | Work::CopyFaces(_)
        | Work::OffsetFaces(_)
        | Work::Patch(_)
        | Work::ReplaceFaces(_)
        | Work::Stitch(_)
        | Work::Boolean(_)
        | Work::TakeSolid(_)
        | Work::FromMesh(_)
        | Work::Recognise(_) => finish(run, Landing { made, kept, source }, op, before).map_err(refuse),
    }
}

/// What the door lands: what the work made, and where its outcome is kept once cleaned.
struct Landing<'a> {
    /// What the work made.
    made: Made,
    /// The memo and what the cleaned outcome is kept under, for a blend or a solid of a mesh the memo did not answer.
    kept: Option<KeepCleaned<'a>>,
    /// The body the work read, measured again exactly where a percent leaves a doubt.
    source: Option<&'a Shape>,
}

/// THE OUTCOME OF A BLEND, OR OF A SOLID OF A MESH, KEPT AS THE DOOR CLEANED IT. Kept as the work made it, every answer
/// of the memo was cleaned again: a fillet of the private sample vacuumCleaner leaves four cracks, and each rebuild
/// took them out again and looked for pinched faces beside them - 110 ms of the 155 ms its node took on an answer of
/// the memo, where the released program, which kept its blends as they landed, took 27 ms.
struct KeepCleaned<'a> {
    /// The factory's memory of blends and solids of meshes.
    memo: &'a SharedMemo,
    /// The input the outcome answers.
    under: KeptUnder,
}

impl KeepCleaned<'_> {
    /// `cleaned` kept with the rest of what the work made, and handed back.
    fn keep(self, cx: &Context, cleaned: Result<Shape, Refused>, parts: &Parts<'_>) -> Result<Shape, Refused> {
        let outcome = cleaned.map(|shape| Made {
            shape,
            tool: parts.tool,
            size: parts.rest.size,
            sliver: parts.sliver,
            notes: parts.rest.notes.clone(),
            blend_edges: parts.rest.blend_edges.clone(),
            sites: parts.rest.sites.clone(),
            scale: parts.rest.scale,
        });
        self.memo.keep(cx, self.under, &outcome);
        outcome.map(|made| made.shape)
    }
}

/// What a work made besides its shape, read to keep it whole.
struct Parts<'a> {
    /// The tool it brought.
    tool: qymcad_kernel_port::ToolVolume,
    /// The width of a crack.
    sliver: qymcad_math::Length,
    /// The rest.
    rest: &'a MadeRest,
}

/// What the naming and the notes of a landing need of what the work made, once its shape is taken.
struct MadeRest {
    /// The notes of the work.
    notes: Vec<LandingNote>,
    /// The step back note.
    step: Option<LandingNote>,
    /// The size it was built at, which the step back note tells.
    size: SizeTaken,
    /// The edges of a blend.
    blend_edges: Vec<NameId>,
    /// The names of the hole sites.
    sites: Vec<qymcad_kernel_port::SiteName>,
    /// The factor a brought-in body came at.
    scale: f64,
}

/// The shape of what a work made, and the rest of it.
fn taken_apart(made: Made) -> TakenApart {
    let step = made.step_note();
    let Made { shape, tool, size, sliver, notes, blend_edges, sites, scale } = made;
    TakenApart { shape, tool, sliver, rest: MadeRest { notes, step, size, blend_edges, sites, scale } }
}

/// A made result taken apart.
struct TakenApart {
    /// The shape.
    shape: Shape,
    /// The tool it brought.
    tool: qymcad_kernel_port::ToolVolume,
    /// The width of a crack.
    sliver: qymcad_math::Length,
    /// The rest.
    rest: MadeRest,
}

/// WHETHER THE WORK ONLY PLACES A BODY THAT LANDED: a rigid copy is as sound, as clean and as drawn as the body it is
/// of, so it is not cleaned or judged again and carries the triangles of that body. An assembly read from a file of 248
/// bodies places them 726 times, and each copy went through the whole door and the whole mesher.
fn moves_whole(op: &BodyOperation) -> bool {
    matches!(op.work, Work::Move(_))
}

/// The result cleaned (and kept so, for a work the memo did not answer), the intent judged, the shape named and
/// tessellated.
fn finish(run: Run<'_>, landing: Landing<'_>, op: &BodyOperation, before: VolumeReading) -> Result<Finished, Refused> {
    let Landing { made, kept, source } = landing;
    let TakenApart { shape, tool, sliver, rest } = taken_apart(made);
    let cleaned = if moves_whole(op) { Ok(shape) } else { clean::clean(run, op.work.kind(), shape, sliver) };
    let cleaned = match kept {
        Some(kept) => kept.keep(run.cx, cleaned, &Parts { tool, sliver, rest: &rest }),
        None => cleaned,
    };
    // an intersection that left nothing kept nothing in common: said by the intent, as the empty result of a cut is
    // said as empty
    let shape = cleaned.map_err(|refused| {
        if op.intent == Intent::KeepsVolumeInside && matches!(refused.reason(), RefusalReason::EmptyResult) {
            Refused::of(RefusalReason::NothingInCommon, "door/intent")
        } else {
            refused
        }
    })?;
    heard(run.stop)?;
    let reads = Reads::of(op.intent);
    let rough = VolumeChange {
        before: VolumeReading { tool, ..before },
        after: reads.after(run.cx, &shape, Precision::Rough)?,
    };
    if !met_to_a_percent(op.intent, rough) {
        let before = reads.before(run.cx, source, Precision::Exact)?;
        let after = reads.after(run.cx, &shape, Precision::Exact)?;
        judge_intent(op.intent, VolumeChange { before: VolumeReading { tool, ..before }, after })
            .map_err(|reason| Refused::of(reason, "door/intent"))?;
    }
    heard(run.stop)?;
    let mut notes: Vec<LandingNote> = rest.step.iter().cloned().collect();
    notes.extend(rest.notes.iter().cloned());
    named(run, shape, op, &rest).map(|landed| Finished { notes, ..landed })
}

/// What a piece of a face alone in what `op` makes is named: the half of a split body taken asks for its whole.
fn pieces_taken(op: &BodyOperation) -> qymcad_kernel_port::PiecesTaken {
    if let Work::TakeSolid(ask) = &op.work { ask.pieces } else { qymcad_kernel_port::PiecesTaken::AsCarried }
}

/// The shape named and tessellated, with no notes yet.
fn named(run: Run<'_>, mut shape: Shape, op: &BodyOperation, rest: &MadeRest) -> Result<Finished, Refused> {
    let recipe =
        Recipe { node: op.roles.node, sources: &op.roles.sources, sites: &rest.sites, edges: &rest.blend_edges };
    let lookup = op.roles.book.lookup();
    let naming::Naming { after: mut names, positional } = naming::name(
        run.cx,
        &mut shape,
        NamingAsk { recipe, book: lookup, scale: rest.scale, pieces: pieces_taken(op) },
    )?;
    heard(run.stop)?;
    let step = land::step(run.cx, &shape, run.quality)?;
    let held = if moves_whole(op) { TrianglesHeld::Carried } else { TrianglesHeld::Dropped };
    let display = land::display(run.cx, &shape, Laying { step, held })?;
    let meetings = land::meetings(&display.list);
    let vertex_names = naming::vertices(&meetings, lookup, &mut names);
    let built = land::named(&display)?;
    let lines = land::lines(&display);
    let vertices = land::vertices(&display.list, meetings, &vertex_names);
    let read_faces = match op.work {
        Work::LandImport(_) => positional,
        Work::Prism(_)
        | Work::Revolve(_)
        | Work::Sweep(_)
        | Work::Loft(_)
        | Work::Primitive(_)
        | Work::Fillet(_)
        | Work::Chamfer(_)
        | Work::Hole(_)
        | Work::Helical(_)
        | Work::Shell(_)
        | Work::Thicken(_)
        | Work::Draft(_)
        | Work::PushFace(_)
        | Work::RemoveFaces(_)
        | Work::SplitFaces(_)
        | Work::SplitBody(_)
        | Work::Pattern(_)
        | Work::FeaturePattern(_)
        | Work::Mirror(_)
        | Work::Move(_)
        | Work::Trim(_)
        | Work::CopyFaces(_)
        | Work::OffsetFaces(_)
        | Work::Patch(_)
        | Work::ReplaceFaces(_)
        | Work::Stitch(_)
        | Work::Boolean(_)
        | Work::TakeSolid(_)
        | Work::FromMesh(_)
        | Work::Recognise(_) => Vec::new(),
    };
    Ok(Finished { shape, built, sag: step.deflection, names, notes: Vec::new(), read_faces, lines, vertices })
}

/// A BODY BROUGHT IN FROM A FILE through the door without losing it: a copy is cleaned and checked as every result is
/// and lands when it passes; refused, the body lands as it came and the refusal is said beside it. The file is all
/// there is of such a body - no recipe to build it again - so a refusal must not take it away. A stop is no refusal of
/// the body: the rebuild it breaks off is cancelled whole.
fn land_import(run: Run<'_>, made: Made, op: &BodyOperation) -> Result<Finished, Refused> {
    let TakenApart { shape, sliver, rest, .. } = taken_apart(made);
    let copy = shape.copy(run.cx, TrianglesHeld::Dropped)?;
    let tried = clean::clean(run, OpKind::LandImport, copy, sliver).and_then(|clean| {
        let landed = named(run, clean, op, &rest)?;
        let drawn = clean::Drawn { mesh: landed.built.mesh(), sag: landed.sag };
        clean::weighed_by_mesh(run, &landed.shape, drawn)?;
        Ok(landed)
    });
    match tried {
        Ok(landed) => Ok(landed),
        Err(refused) if matches!(refused.reason(), RefusalReason::Stopped) => Err(refused),
        Err(refused) => {
            run.sink.note(refused.diagnostic(OpKind::LandImport));
            let kept = named(run, shape, op, &rest)?;
            Ok(Finished { notes: vec![LandingNote::KeptAsItCame { why: refused.reason() }], ..kept })
        }
    }
}
