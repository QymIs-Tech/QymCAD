//! THE CURVES PICKED FOR AN OPERATION, whatever they are picked on: a flat face or edges of a copy of a part, or
//! curves, texts, contours and whole sketches of a part brought in. The one job owned here: picks read into the one
//! record of curves taken ([`CurvesTaken`]) - for the preview of a tool, for the operation of the section and for the
//! watch of a sketch changed alike - with the slot they are put in and the picks a record gives back.

use qymcad_cam::{
    CamOperation, CamRefusal, CamSection, CopyPick, CopyTaken, CurveRun, CurvesFrom, CurvesTaken, FlatsRecord,
    HolesFrom, HolesTaken, OperationChangeAsk, OperationId, OperationKind, PartCopyId, PartEntry, SetupId, SketchPick,
    SketchSource, SourceOf, TakenFrom, WindowsIn,
};
use qymcad_curve2::Closure;
use qymcad_doc::{AnyId, DocView, Id, ItemRef, NameId, Refusal, SketchRec, TopoKind, item_owner};
use qymcad_math::{Frame3, Length, Placement, Point3};
use qymcad_ops::{DerivedFacts, RegionRuns, RunsAsk, RunsRefused, SketchRead, sketch_picked, sketch_runs};
use qymcad_phrase::{Key, Notice, Phrase, Said, Tone, key};
use qymcad_pick::{PickScope, SketchKind, WantKind, Wants};
use qymcad_select::Picked;
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    Aim, CurveCase, CurveKind, ModeOutcome, Need, Outcome, RefusalKind, Reset, RowCode, RowKind, SectionRequest, Shown,
    SlotKey, SlotSpec, SlotValue, Takes, TakesBefore, Watched,
};

use crate::chain::{ChainRead, LoopsAsk, LoopsOf, PickedCopy, copies_picked, copy_loops, drawn_copy};
use crate::cuts::CutAgain;
use crate::flats::FlatsAgain;
use crate::kept::OwnSection;
use crate::laid::{copy_item, part_of_copy};
use crate::named::{OperationSort, RowSort, SectionRecord, operation_named, picks_in};
use crate::section::told;
use crate::sketch_rows::DrawnIn;
use crate::surface_sorts::SurfaceSort;
use crate::swept::PartUnder;

/// The slot the curves of an operation are put in.
pub(crate) const CURVES: &str = "curves";

/// Whether an operation takes runs that do not close.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenRuns {
    /// It runs along them.
    Taken,
    /// It runs beside those of a sketch; an edge of a part stands for the loop it lies in.
    OfSketch,
    /// It cuts round or inside what its curves bound: every run closes.
    Refused,
}

/// What walls of a copy give an operation where none of them rises from or to a level face - the round side of a
/// cylinder laid down, the end of it standing up, a slope - so they have no loop of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RimlessWalls {
    /// The outline of the whole part as the spindle sees it ([`crate::chain::LoopsOf::Outline`]).
    OutlineOfPart,
    /// Nothing: the operation cuts along an edge that is there, and such walls are refused in words.
    Refused,
}

/// What an operation asks of its curves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CurvesAsk {
    /// What a face or a region clicked gives: its outline, or the loops inside it too.
    pub(crate) region: RegionRuns,
    /// Whether runs that do not close are taken.
    pub(crate) open: OpenRuns,
    /// Whether the holes going down from a face are gone round too.
    pub(crate) windows: WindowsIn,
    /// What walls with no loop of their own give.
    pub(crate) rimless: RimlessWalls,
}

impl CurvesAsk {
    /// An asking that passes over the holes going down from a face and refuses walls with no loop of their own.
    const fn over(region: RegionRuns, open: OpenRuns) -> CurvesAsk {
        CurvesAsk { region, open, windows: WindowsIn::PassedOver, rimless: RimlessWalls::Refused }
    }

    /// A chamfer runs along the outline of a face or a region, or beside a line of a sketch: along an edge that is
    /// there.
    pub(crate) const CHAMFER: CurvesAsk = CurvesAsk::over(RegionRuns::Outline, OpenRuns::OfSketch);
    /// A contour runs round what a chamfer does, and round the outline of a part whose walls have no loop.
    pub(crate) const CONTOUR: CurvesAsk = CurvesAsk { rimless: RimlessWalls::OutlineOfPart, ..CurvesAsk::CHAMFER };
    /// A facing goes down to the level of a face: its outline says it.
    pub(crate) const FACE: CurvesAsk = CurvesAsk::over(RegionRuns::Outline, OpenRuns::Refused);
    /// A V-carving carves a region round what stands inside it.
    pub(crate) const CARVE: CurvesAsk = CurvesAsk::over(RegionRuns::WithInside, OpenRuns::Refused);
    /// A pocket clears what a V-carving carves, and the outline of a part whose walls have no loop.
    pub(crate) const POCKET: CurvesAsk = CurvesAsk { rimless: RimlessWalls::OutlineOfPart, ..CurvesAsk::CARVE };
    /// An engraving and a slot run along any curve.
    pub(crate) const LINE: CurvesAsk = CurvesAsk::over(RegionRuns::Outline, OpenRuns::Taken);

    /// What the operation `kind` asked: that of its sort, with what it does with windows.
    pub(crate) fn of_kind(kind: &OperationKind) -> Option<CurvesAsk> {
        let ask = CurvesAsk::of(OperationSort::of(kind))?;
        Some(match kind {
            OperationKind::Pocket(pocket) => CurvesAsk { windows: pocket.windows, ..ask },
            OperationKind::Surface(_)
            | OperationKind::Contour(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_)
            | OperationKind::Slot(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_) => ask,
        })
    }

    /// What the operations of `sort` ask; `None` for a drilling, a boring and a thread milling, which take holes, and
    /// for flat areas, found by themselves ([`crate::flats`]).
    pub(crate) fn of(sort: OperationSort) -> Option<CurvesAsk> {
        match sort {
            OperationSort::Contour => Some(CurvesAsk::CONTOUR),
            OperationSort::Chamfer => Some(CurvesAsk::CHAMFER),
            OperationSort::Face => Some(CurvesAsk::FACE),
            OperationSort::Pocket => Some(CurvesAsk::POCKET),
            OperationSort::VCarve => Some(CurvesAsk::CARVE),
            OperationSort::Engrave | OperationSort::Slot | OperationSort::Surface(SurfaceSort::Project) => {
                Some(CurvesAsk::LINE)
            }
            OperationSort::Drill
            | OperationSort::Bore
            | OperationSort::Thread
            | OperationSort::Flats
            | OperationSort::Surface(
                SurfaceSort::Rough | SurfaceSort::Waterline | SurfaceSort::Parallel | SurfaceSort::Pencil,
            ) => None,
        }
    }
}

/// Why picks make no curves of an operation, beyond what the reading of a copy and of a sketch says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CurvesSaid {
    /// The sketch is of no part brought into the machining.
    NotOfPart,
    /// A run of a sketch does not close, for an operation that cuts round or inside it.
    Open,
    /// One operation is asked both of a sketch and of the part itself.
    Mixed,
}

impl Said for CurvesSaid {
    fn phrase(&self) -> Phrase {
        match self {
            CurvesSaid::NotOfPart => Phrase::new(key!("cam-sketch-not-of-part")),
            CurvesSaid::Open => Phrase::new(key!("cam-curves-open")),
            CurvesSaid::Mixed => Phrase::new(key!("cam-curves-mixed")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CurvesSaid::NotOfPart | CurvesSaid::Open | CurvesSaid::Mixed => Tone::Refusal,
        }
    }
}

/// THE SLOT OF THE CURVES OF AN OPERATION, asking with `ask`: a flat face of a copy or its edges, a curve, a text or a
/// contour of a sketch, a sketch by its row; what was selected before the command is taken at once.
pub(crate) fn curves_slot(key: &SlotKey, ask: Key) -> SlotSpec {
    SlotSpec {
        key: key.clone(),
        ask: builtin(ask),
        readout: builtin(key!("opt-selected-n")),
        wants: Wants {
            kinds: vec![
                WantKind::Face,
                WantKind::Edge,
                WantKind::Laid,
                WantKind::Sketch(SketchKind::Curve),
                WantKind::Sketch(SketchKind::Text),
                WantKind::Contour,
            ],
            scope: PickScope::AnyVisible,
        },
        // a sketch selected by its row: every curve and text of it
        rows: vec![RowKind::Sketch],
        takes: Takes::Many { max: None },
        need: Need::Required,
        before: TakesBefore::FromSelection,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
    }
}

/// THE SLOT OF THE LOOPS OF AN OPERATION that takes a whole rim by one edge of it, asking with `ask`: the empty middle
/// of a window for its rim, else as [`curves_slot`]. An operation that runs along an edge alone does not take a window:
/// of a click in the middle of one it would cut a single side.
pub(crate) fn loops_slot(key: &SlotKey, ask: Key) -> SlotSpec {
    let mut slot = curves_slot(key, ask);
    slot.wants.kinds.push(WantKind::Opening);
    slot
}

/// THE SLOT OF THE FACES OF AN OPERATION that takes no curve, asking with `ask`: faces of copies, else as
/// [`curves_slot`].
pub(crate) fn faces_slot(key: &SlotKey, ask: Key) -> SlotSpec {
    let wants = Wants { kinds: vec![WantKind::Face, WantKind::Laid], scope: PickScope::AnyVisible };
    SlotSpec { wants, rows: Vec::new(), ..curves_slot(key, ask) }
}

/// What a click on nothing is told while a tool of curves is in hand.
pub(crate) fn curves_missed() -> Refusal {
    Refusal::said(Phrase::new(key!("cam-cut-missed")), qymcad_doc::RefusalPlace::Whole)
}

/// Where the contract clicks the curve of the harness drawn on the top of the block on its setup: every kind passes it.
const ON_THE_CURVE: Point3 = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };

/// THE CASES OF THE CURVES AN OPERATION TAKES, for the contract of its tool: one curve of each kind drawn on the top of
/// the block on its setup and clicked there makes `made` - or, where the operation cuts round or inside its curves, a
/// curve that does not close is refused in words.
pub(crate) fn curve_cases(sort: OperationSort, made: &Outcome) -> Vec<CurveCase> {
    let closes = CurvesAsk::of(sort).is_some_and(|ask| ask.open == OpenRuns::Refused);
    curve_kinds(|curve| match curve {
        CurveKind::Line | CurveKind::Arc | CurveKind::Spline if closes => {
            ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("cam-curves-open"))))
        }
        CurveKind::Line | CurveKind::Arc | CurveKind::Spline | CurveKind::Circle | CurveKind::Ellipse => {
            ModeOutcome::Builds(made.clone())
        }
    })
}

/// THE CASES OF THE CURVES A TOOL TAKES, each refused by the words `said`: the curve clicked, the tool stands and Enter
/// is refused so.
pub(crate) fn curves_refused(said: Key) -> Vec<CurveCase> {
    curve_kinds(|_| ModeOutcome::Refuses(RefusalKind::Said(builtin(said))))
}

/// The case of each kind of curve, its outcome said by `outcome`.
pub(crate) fn curve_kinds(outcome: impl Fn(CurveKind) -> ModeOutcome) -> Vec<CurveCase> {
    let case = |curve| CurveCase { curve, picks: vec![Aim::Edge(ON_THE_CURVE)], outcome: outcome(curve) };
    CurveKind::ALL.into_iter().map(case).collect()
}

/// Curves picked and the part they were picked on.
#[derive(Clone, Debug)]
pub(crate) struct TakenOn {
    /// The curves, as the record keeps them.
    pub(crate) curves: CurvesTaken,
    /// The copy as drawn, for curves that are its own: what a cut that goes into it is told by. `None` for curves of a
    /// sketch, which are drawn to be cut.
    pub(crate) part: Option<PartUnder>,
    /// How far the walls of the part go down from curves taken by their edges or walls; `None` for a face and a sketch.
    pub(crate) walls_down: Option<Length>,
}

/// THE CURVES `request` ASKS: those its picks make ([`curves_taken`]), on the parts the operation it changes lies on
/// while they are of them, else on those of the setup it asks.
///
/// # Errors
///
/// The setup asked is gone; the refusal of [`curves_taken`].
pub(crate) fn curves_asked(
    request: &SectionRequest,
    read: ChainRead<'_>,
    ask: CurvesAsk,
) -> Result<Vec<TakenOn>, Refusal> {
    // an operation changed stays on the part it lies on, though another was brought in from the same component since
    let kept = operation_named(request, read.section).map(|op| op.kind.parts()).unwrap_or_default();
    let picks = picks_in(request, CURVES);
    let parts: Vec<PartCopyId> = copies_picked(&on_copies(&picks), read.own)?.iter().map(|copy| copy.part).collect();
    // the copies picked say the setup the operation goes into, and so the side it cuts from; a sketch is laid on the
    // part of the setup asked
    let of_parts = if parts.is_empty() { None } else { crate::op_setup::of_parts(request, read.section, &parts).ok() };
    let setup = match of_parts {
        Some(setup) => Some(setup),
        None => crate::op_setup::asked(request, read.section)?.of_plan(read.section, None),
    };
    let on = TakeRead { chain: read, part: PartWanted { kept: &kept, setup } };
    curves_taken(&picks, on, ask)
}

/// THE OPERATION `id` WITH ITS CURVES OR ITS HOLES OF A SKETCH TAKEN AGAIN: the curves its picks make ([`picks_of`])
/// as the part or the sketch stands now, on the part they lie on, or the points and circles of its sketch read again
/// ([`crate::sketch_holes::holes_again`]); everything else of it stays.
///
/// # Errors
///
/// The operation is gone or takes no curves and no holes of a sketch; the refusal of [`curves_taken`] or of
/// [`crate::sketch_holes::holes_again`].
pub(crate) fn taken_again(id: OperationId, read: ChainRead<'_>) -> Result<OperationChangeAsk, Refusal> {
    let gone = || told(&CamRefusal::NoSuchOperation { operation: id });
    let was = read.section.operation(id).ok_or_else(gone)?;
    let mut op = read.section.draft(was).ok_or_else(gone)?;
    op.zero = crate::op_zero::again(was.zero, was.setup, read)?;
    // an operation stale by the face it is touched off on alone keeps its geometry as it is: read again, a sketch
    // changed since would change the cut unasked
    let old = |taken: TakenFrom| read.section.part(taken.part).is_some_and(|part| taken.of_other_copy(part));
    if op.zero != was.zero && !was.kind.taken().into_iter().any(old) {
        return Ok(OperationChangeAsk { id, op });
    }
    if let OperationKind::Flats(record) = &was.kind {
        op.kind = OperationKind::Flats(flats_again(record, was, read)?);
        return Ok(OperationChangeAsk { id, op });
    }
    match op.kind.holes_mut() {
        Some(holes) if holes.sketch().is_some() => *holes = sketch_holes_again(holes, OperationRead { id, was, read })?,
        Some(holes) if matches!(holes.from, HolesFrom::Copy { .. }) => {
            let walls = crate::carry::walls_now(read, holes)?;
            *holes = crate::drills::holes_on(walls, holes, was.setup, read)?;
        }
        _ => curves_again(&mut op.kind, was, read)?,
    }
    Ok(OperationChangeAsk { id, op })
}

/// The flat areas `record` of the operation `was` taken again from its picks as the part stands now.
///
/// # Errors
///
/// The refusal of [`picks_now`] or of [`crate::flats::again`].
fn flats_again(record: &FlatsRecord, was: &CamOperation, read: ChainRead<'_>) -> Result<FlatsRecord, Refusal> {
    let mut picks: Vec<SlotValue> = Vec::new();
    for curves in was.kind.curves() {
        picks.extend(picks_now(read, curves)?);
    }
    let from = read.section.side_of(was.setup);
    crate::flats::again(record, &picks, FlatsAgain { read, from })
}

/// The holes of a sketch `holes` of the operation `of` read again from the points and circles of its sketch.
///
/// # Errors
///
/// The tool of `was` is gone or `holes` takes no sketch; the refusal of [`crate::sketch_holes::holes_again`].
fn sketch_holes_again(holes: &HolesTaken, of: OperationRead<'_>) -> Result<HolesTaken, Refusal> {
    let OperationRead { id, was, read } = of;
    let gone = || told(&CamRefusal::NoSuchOperation { operation: id });
    let point = read.section.tool(was.tool).map(crate::sketch_holes::point_hole).ok_or_else(gone)?;
    let source = holes.sketch().cloned().ok_or_else(gone)?;
    let again = crate::sketch_holes::Again { setup: was.setup, point, part: holes.part, source: &source };
    crate::sketch_holes::holes_again(again, read)
}

/// An operation of the section and what its picks are read against.
#[derive(Clone, Copy)]
struct OperationRead<'a> {
    id: OperationId,
    was: &'a CamOperation,
    read: ChainRead<'a>,
}

/// Every run of curves of `kind` taken again from its picks as the part or the sketch stands now, the bottom the
/// program offered it offered anew along them ([`crate::cuts::bottom_again`]).
///
/// # Errors
///
/// `kind` takes no curves; the refusal of [`picks_now`], [`curves_taken`] or [`one_taken`].
fn curves_again(kind: &mut OperationKind, was: &CamOperation, read: ChainRead<'_>) -> Result<(), Refusal> {
    let ask = CurvesAsk::of_kind(&was.kind).ok_or_else(|| told(&CamRefusal::NoChain))?;
    let mut taken = Vec::new();
    for curves in kind.curves_mut() {
        let part = PartWanted { kept: &[curves.part], setup: Some(was.setup) };
        let on = TakeRead { chain: read, part };
        let picks = picks_now(read, curves)?;
        let now = one_taken(curves_taken(&picks, on, ask)?)?;
        *curves = now.curves.clone();
        taken.push(now);
    }
    if let Some(tool) = read.section.tool(was.tool) {
        crate::cuts::bottom_again(kind, read.section, CutAgain { setup: was.setup, tool, taken: &taken });
    }
    Ok(())
}

/// The record of the document `value` picks; `None` for a pick on a copy.
pub(crate) fn record(value: &SlotValue) -> Option<AnyId> {
    let SlotValue::Item(Picked { item: ItemRef::Record(id), .. }) = value else { return None };
    Some(*id)
}

/// The picks on copies among `picks`.
fn on_copies(picks: &[SlotValue]) -> Vec<SlotValue> {
    picks.iter().filter(|value| record(value).is_none()).copied().collect()
}

/// What picks are read against.
#[derive(Clone, Copy)]
struct TakeRead<'a> {
    chain: ChainRead<'a>,
    /// The part a sketch is laid on.
    part: PartWanted<'a>,
}

/// THE CURVES `picks` MAKE: those of every copy they lie on, in the order the copies were first picked, then those of
/// every sketch - one taking to a copy or a sketch, each in its own plane.
///
/// # Errors
///
/// Nothing picked, or a thing that is of no copy and of no sketch; the refusal of [`on_copy`] and of [`of_sketch`].
fn curves_taken(picks: &[SlotValue], read: TakeRead<'_>, ask: CurvesAsk) -> Result<Vec<TakenOn>, Refusal> {
    let TakeRead { chain, part } = read;
    let from = part.setup.map(|id| chain.section.side_of(id)).unwrap_or_default();
    let mut taken = Vec::new();
    for picked in copies_picked(&on_copies(picks), chain.own)? {
        let asked = LoopsAsk { curves: ask, from };
        taken.push(closed_as(on_copy(drawn_copy(picked, chain)?, asked)?, ask)?);
    }
    let sketch = SketchRead { doc: chain.doc, facts: chain.facts, evaluation: chain.evaluation };
    let on = SketchOn { sketch, section: chain.section, part };
    for group in by_sketch(chain.doc, picks.iter().filter_map(record)) {
        taken.push(closed_as(TakenOn { curves: of_sketch(&group, on, ask)?, part: None, walls_down: None }, ask)?);
    }
    if taken.is_empty() { Err(told(&crate::chain::ChainSaid::NotOfCopy)) } else { Ok(taken) }
}

/// `taken`, its runs closed where `ask` cuts round or inside them: the one check of that, said of a sketch - which can
/// be drawn on - or of the edges of a copy picked.
///
/// # Errors
///
/// A run that does not close; the refusal of [`CurvesTaken::contours`].
fn closed_as(taken: TakenOn, ask: CurvesAsk) -> Result<TakenOn, Refusal> {
    let contours = taken.curves.contours().map_err(|refused| told(&refused))?;
    if contours.iter().all(|run| run.closure() == Closure::Closed) {
        return Ok(taken);
    }
    match (ask.open, &taken.curves.from) {
        (OpenRuns::Taken, _) | (OpenRuns::OfSketch, CurvesFrom::Sketch(_)) => Ok(taken),
        (OpenRuns::OfSketch | OpenRuns::Refused, CurvesFrom::Copy(_)) => Err(told(&CamRefusal::ChainNotClosed)),
        (OpenRuns::Refused, CurvesFrom::Sketch(_)) => Err(told(&CurvesSaid::Open)),
    }
}

/// THE ONE TAKING of `taken`, for an operation in one plane.
///
/// # Errors
///
/// Two parts, two sketches, or a sketch beside a part.
pub(crate) fn one_taken(taken: Vec<TakenOn>) -> Result<TakenOn, Refusal> {
    let mut each = taken.into_iter();
    let first = each.next().ok_or_else(|| told(&CamRefusal::NoChain))?;
    let Some(other) = each.next() else { return Ok(first) };
    Err(told_apart([&first, &other]))
}

/// `taken` OF SEVERAL PARTS, one taking to a part: the loops of one part picked apart are not weighed against each
/// other, so an island of another sketch, or of a sketch drawn on a face, would be cut away.
///
/// # Errors
///
/// Two takings of one part: two sketches of it, or a sketch beside its own faces.
pub(crate) fn one_to_a_part(taken: Vec<TakenOn>) -> Result<Vec<TakenOn>, Refusal> {
    for (at, one) in taken.iter().enumerate() {
        let of_one = |other: &&TakenOn| other.curves.part == one.curves.part;
        if let Some(other) = taken.iter().skip(at + 1).find(of_one) {
            return Err(told_apart([one, other]));
        }
    }
    Ok(taken)
}

/// Why the two takings `both` are not cut as one.
fn told_apart(both: [&TakenOn; 2]) -> Refusal {
    match both.map(|one| one.curves.sketch()) {
        [None, None] => told(&crate::chain::ChainSaid::TwoCopies),
        [Some(_), Some(_)] => told(&RunsRefused::TwoSketches),
        [Some(_), None] | [None, Some(_)] => told(&CurvesSaid::Mixed),
    }
}

/// The records `picks` by the sketch they are of, in the order the sketches were first picked; one of no sketch stands
/// in a group of its own, refused where it is read.
fn by_sketch(doc: DocView<'_>, picks: impl Iterator<Item = AnyId>) -> Vec<Vec<AnyId>> {
    let mut groups: Vec<Vec<AnyId>> = Vec::new();
    for pick in picks {
        let of = sketch_picked(doc, pick);
        let held = groups.iter_mut().find(|group| group.first().is_some_and(|first| sketch_picked(doc, *first) == of));
        match held {
            Some(group) => group.push(pick),
            None => groups.push(vec![pick]),
        }
    }
    groups
}

/// The curves the faces and the edges picked on one copy make ([`copy_loops`]), as the record keeps them.
///
/// # Errors
///
/// The refusal of [`copy_loops`].
fn on_copy(copy: PickedCopy<'_>, ask: LoopsAsk) -> Result<TakenOn, Refusal> {
    let laid = copy_loops(&copy, ask)?;
    let PickedCopy { picked, imported, drawn, index } = copy;
    let edges = || laid.loops.iter().flat_map(qymcad_curve2::Contour::edges).map(|edge| edge.tag).collect();
    // a face cut down to itself is kept by its name, and the outline of the part by the wall it was asked by; other
    // walls and edges by the edges of the loops they stand for
    let of = match laid.of {
        LoopsOf::Face(face) => CopyPick::Face(face),
        LoopsOf::Outline(wall) => CopyPick::Outline(wall),
        LoopsOf::Edges => CopyPick::Edges(edges()),
    };
    // an island is found again from the rim each time: the record names the rim alone
    let runs = laid.loops.iter().chain(&laid.islands);
    let runs = runs.map(|run| CurveRun { curves: run.edges().iter().map(|edge| edge.curve.clone()).collect() });
    let from = CurvesFrom::Copy(CopyTaken { imports: imported.imports, picked: of });
    let curves = CurvesTaken { part: picked.part, plane: laid.plane, runs: runs.collect(), from };
    let part = PartUnder { drawn, index, plane: laid.plane, placed: imported.placed };
    Ok(TakenOn { curves, part: Some(part), walls_down: laid.walls_down })
}

/// Which of the parts brought in from one component a sketch is laid on.
#[derive(Clone, Copy)]
pub(crate) struct PartWanted<'a> {
    /// The parts an operation read again lies on; none for a fresh taking and for a sketch seen.
    pub(crate) kept: &'a [PartCopyId],
    /// The setup worked in.
    pub(crate) setup: Option<SetupId>,
}

/// THE PART A SKETCH IS LAID ON, of those brought in from the component it is drawn in: one the operation lies on
/// already, the sheet cut by the sketch before another; else, of those the setup holds, the sheet cut by the sketch or
/// a body; else that sheet wherever it stands, never the sheet of another sketch; else one the setup holds; else the
/// one in the most setups - the one rule of a sketch of a part, for the curves taken and for where the sketch is seen.
/// `None` for a component no part was brought in from.
pub(crate) fn part_drawn_in<'s>(
    section: &'s CamSection,
    drawn: DrawnIn,
    wanted: PartWanted<'_>,
) -> Option<PartEntry<'s>> {
    let parts = || section.parts().filter(move |entry| entry.part.source.component == drawn.component);
    let machined = wanted.setup.and_then(|id| section.setup(id));
    let held = |entry: &PartEntry<'_>| machined.is_some_and(|setup| setup.parts.contains(&entry.id));
    let kept = |entry: &PartEntry<'_>| wanted.kept.contains(&entry.id);
    // an operation over several sheets lies on each: a sketch goes back onto the sheet cut by it
    parts()
        .find(|entry| kept(entry) && cut_by(entry, drawn))
        .or_else(|| parts().find(kept))
        .or_else(|| parts().find(|entry| held(entry) && cut_by(entry, drawn)))
        .or_else(|| parts().find(|entry| held(entry) && entry.part.source.shape.sheet().is_none()))
        .or_else(|| parts().find(|entry| cut_by(entry, drawn)))
        .or_else(|| parts().find(held))
        .or_else(|| parts().max_by_key(|entry| section.setups_of(entry.id).count()))
}

/// Whether the part is the sheet cut by the sketch.
pub(crate) fn cut_by(entry: &PartEntry<'_>, drawn: DrawnIn) -> bool {
    entry.part.source.shape.of() == SourceOf::Sketch(drawn.sketch)
}

/// What picks of a sketch are laid on a part by.
#[derive(Clone, Copy)]
struct SketchOn<'a> {
    /// The document, the facts and the values.
    sketch: SketchRead<'a>,
    /// The data of the section.
    section: &'a CamSection,
    /// The part the sketch is laid on.
    part: PartWanted<'a>,
}

/// THE CURVES `picks` OF ONE SKETCH MAKE ([`run_in_part`]) on the part brought in from the component the sketch is
/// drawn in ([`part_drawn_in`]), with their print.
///
/// # Errors
///
/// The refusal of the reading of the sketch; a sketch of no part brought in.
fn of_sketch(picks: &[AnyId], on: SketchOn<'_>, ask: CurvesAsk) -> Result<CurvesTaken, Refusal> {
    let SketchOn { sketch: read, section, part: wanted } = on;
    let InPart { drawn, plane, runs, .. } = run_in_part(read, RunsAsk { picks, region: ask.region })?;
    let part = part_drawn_in(section, drawn, wanted).ok_or_else(|| told(&CurvesSaid::NotOfPart))?;
    let print = qymcad_cam::runs_print(plane, &runs);
    let picks = picks.iter().filter_map(|id| SketchPick::of(*id)).collect();
    let from = CurvesFrom::Sketch(SketchSource { sketch: drawn.sketch, picks, print });
    Ok(CurvesTaken { part: part.id, plane, runs, from })
}

/// Runs of a sketch and where they lie.
pub(crate) struct InPart {
    /// The sketch and the component it is drawn in.
    pub(crate) drawn: DrawnIn,
    /// Where that component stands in the CAD now.
    pub(crate) placed: Placement,
    /// The plane of the sketch in the world.
    pub(crate) world: Frame3,
    /// The plane in the frame of the component.
    pub(crate) plane: Frame3,
    /// The runs, in the plane.
    pub(crate) runs: Vec<CurveRun>,
}

/// THE RUNS OF A SKETCH IN THE FRAME OF ITS PART: those the picks of `ask` make ([`sketch_runs`]), the plane carried
/// from the world by where the component of the sketch stands in the CAD now - so a part moved in an assembly prints
/// its curves as before.
///
/// # Errors
///
/// The refusal of the reading of the sketch; a sketch of no component.
pub(crate) fn run_in_part(read: SketchRead<'_>, ask: RunsAsk<'_>) -> Result<InPart, Refusal> {
    let runs = sketch_runs(read, ask).map_err(|refused| told(&refused))?;
    let PlaneInPart { drawn, placed, plane } =
        plane_in_part(read.doc, read.facts, SketchLaid { sketch: runs.sketch, world: runs.plane })?;
    Ok(InPart {
        drawn,
        placed,
        world: runs.plane,
        plane,
        runs: runs.runs.into_iter().map(|run| CurveRun { curves: run.curves }).collect(),
    })
}

/// A sketch and its plane in the world.
#[derive(Clone, Copy)]
pub(crate) struct SketchLaid {
    /// The sketch.
    pub(crate) sketch: Id<SketchRec>,
    /// Its plane in the world.
    pub(crate) world: Frame3,
}

/// The plane of a sketch in the frame of its component.
pub(crate) struct PlaneInPart {
    /// The sketch and the component it is drawn in.
    pub(crate) drawn: DrawnIn,
    /// Where that component stands in the CAD now.
    pub(crate) placed: Placement,
    /// The plane in the frame of the component.
    pub(crate) plane: Frame3,
}

/// THE PLANE OF A SKETCH IN THE FRAME OF ITS COMPONENT: carried from the world by where the component stands in the
/// CAD now - the one carrying of what a sketch gives, curves or places of holes, onto its part.
///
/// # Errors
///
/// A sketch of no component; the component not placed.
pub(crate) fn plane_in_part(
    doc: DocView<'_>,
    facts: &dyn DerivedFacts,
    laid: SketchLaid,
) -> Result<PlaneInPart, Refusal> {
    let component = item_owner(doc, ItemRef::Record(AnyId::Sketch(laid.sketch)));
    let component = component.map_err(|_| told(&CurvesSaid::NotOfPart))?;
    let placed = qymcad_ops::seen_world(doc, facts, AnyId::Component(component))?;
    Ok(PlaneInPart {
        drawn: DrawnIn { sketch: laid.sketch, component },
        placed,
        plane: laid.world.moved(placed.inverse()),
    })
}

/// THE PICKS `curves` WERE MADE OF: the face or the edges of the copy, or what was picked of the sketch - picked again,
/// they make the same curves as the part or the sketch stands now.
pub(crate) fn picks_of(own: &OwnSection, curves: &CurvesTaken) -> Vec<SlotValue> {
    match &curves.from {
        CurvesFrom::Copy(copy) => copy_picks(own, curves.part, &copy.picked),
        CurvesFrom::Sketch(source) => sketch_picks(&source.picks),
    }
}

/// The pick of the face `face` of the copy of `part`, as the slot of a tool holds it.
pub(crate) fn face_pick(own: &OwnSection, part: PartCopyId, face: NameId) -> SlotValue {
    part_of_copy(copy_item(own, part), TopoKind::Face, face)
}

/// The pick `picked` of the copy of `part`, as the slot of a tool holds it.
fn copy_picks(own: &OwnSection, part: PartCopyId, picked: &CopyPick) -> Vec<SlotValue> {
    let item = copy_item(own, part);
    match picked {
        CopyPick::Face(face) | CopyPick::Outline(face) => vec![part_of_copy(item, TopoKind::Face, *face)],
        CopyPick::Edges(edges) => edges.iter().map(|edge| part_of_copy(item, TopoKind::Edge, *edge)).collect(),
    }
}

/// THE PICKS `curves` WERE MADE OF, AS THE COPY OF THEIR PART STANDS NOW: those of the copy it holds, as they are;
/// those of an earlier copy carried onto it ([`crate::carry::copy_pick_carried`]); those of a sketch as they are.
///
/// # Errors
///
/// The copy not drawn; [`crate::carry::CarryLost`] for a pick found nowhere on it.
fn picks_now(read: ChainRead<'_>, curves: &CurvesTaken) -> Result<Vec<SlotValue>, Refusal> {
    let Some(part) = read.section.part(curves.part) else { return Ok(picks_of(read.own, curves)) };
    if !curves.taken().of_other_copy(part) {
        return Ok(picks_of(read.own, curves));
    }
    let drawn = crate::chain::copy_drawn(PartEntry { id: curves.part, part }, read).map_err(|said| told(&said))?;
    let shape = crate::carry::names_of(&drawn, read.facts);
    let Some(picked) = crate::carry::copy_pick_carried(curves, shape) else { return Ok(picks_of(read.own, curves)) };
    let picked = picked.map_err(|lost| told(&lost))?;
    Ok(copy_picks(read.own, curves.part, &picked))
}

/// WHAT WAS PICKED OF A SKETCH, picked again: each record whole - the one door a reopened operation of a sketch puts
/// its picks back in its slot by, curves, holes and the points of copies alike.
pub(crate) fn sketch_picks(picks: &[SketchPick]) -> Vec<SlotValue> {
    picks.iter().map(|pick| SlotValue::Item(Picked::whole(ItemRef::Record(pick.id())))).collect()
}

/// How the sketch curves were taken from stands against them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Freshness {
    /// It gives the curves taken.
    Same,
    /// It gives others: it changed in the CAD.
    Changed,
    /// It gives none: it is gone, or a curve picked of it.
    Gone,
}

/// Whether the sketch `id` stands in the document unplaced: the rebuild has not placed it yet, so it tells nothing of
/// what it gives.
pub(crate) fn unplaced(read: ChainRead<'_>, id: Id<SketchRec>) -> bool {
    read.doc.sketch(id).is_some() && read.facts.sketch_plane(id).is_none()
}

/// WHAT STANDS OF THE OPERATIONS ON SKETCHES after a rebuild: an operation whose curves or holes, read again from what
/// was picked as the sketch and the part stand now, print otherwise than when they were taken - the sketch changed in
/// the CAD, the part grew under a point - or no longer read - the sketch or a curve of it gone - or whose copies stand
/// at points moved or gone, with the words that say so on its row. The path keeps what was taken until it is taken
/// again.
pub(crate) fn watched(read: ChainRead<'_>) -> Vec<Watched> {
    let section = read.section;
    let sketch = SketchRead { doc: read.doc, facts: read.facts, evaluation: read.evaluation };
    let fresh = |curves: &CurvesTaken, ask: CurvesAsk| {
        let Some(source) = curves.sketch() else { return Freshness::Same };
        let picks: Vec<AnyId> = source.picks.iter().map(|pick| pick.id()).collect();
        if unplaced(read, source.sketch) {
            return Freshness::Same;
        }
        let on = SketchOn { sketch, section, part: PartWanted { kept: &[curves.part], setup: None } };
        match of_sketch(&picks, on, ask) {
            Ok(now) if now.sketch().is_some_and(|now| now.print == source.print) => Freshness::Same,
            Ok(_) => Freshness::Changed,
            Err(_) => Freshness::Gone,
        }
    };
    section
        .operations()
        .filter_map(|entry| {
            let sort = OperationSort::of(&entry.op.kind);
            let of_taken = || match CurvesAsk::of_kind(&entry.op.kind) {
                Some(ask) => match entry.op.kind.curves().into_iter().map(|curves| fresh(curves, ask)).max()? {
                    Freshness::Same => None,
                    Freshness::Changed => Some(key!("cam-curves-changed")),
                    Freshness::Gone => Some(key!("cam-curves-gone")),
                },
                None => match crate::sketch_holes::fresh_holes(entry, read)? {
                    Freshness::Same => None,
                    Freshness::Changed => Some(key!("cam-holes-changed")),
                    Freshness::Gone => Some(key!("cam-holes-gone")),
                },
            };
            let key = of_taken().or_else(|| crate::pattern_points::said(entry, read))?;
            let about = RowCode::numbered(OperationId::row(RowSort::Operation(sort)), entry.id.raw())?;
            Some(Watched { about, notice: Some(Notice { tone: Tone::Warning, phrase: Phrase::new(key) }), kept: None })
        })
        .collect()
}
