//! The toolpath of an operation, computed from its record, the setup it is cut in and the part its chain lies on.
//! The one job owned here: the values of a record made the checked inputs of a strategy of `qymcad-toolpath` and the
//! strategy run, so every reader of a path - the preview of the tool, the path laid at rest, the program written -
//! gets the same moves for the same record. A path is no data of the document: it is computed again from what the
//! document keeps.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Frames, Map2, TaggedEdge};
use qymcad_math::{Angle, Frame3, Handedness, Length, Placement, Plane, Point2, Point3, Unit3, tol};
use qymcad_toolpath::{
    DrawnRun, Entry, FlatArea, FlatsJob, Heights, HeightsSpec, InnerCorners, InputRefusal, PocketJob, PocketRefusal,
    ProfileJob, ProfileRefusal, Side, SidedChain, SpindleTurn, Toolpath,
};

use crate::curves::{RunsSorted, contours_of, regions_bound};
use crate::{
    CamRefusal, CamSection, CamTool, ContourRecord, ContourSide, CurvesTaken, FlatPasses, FlatTaken, FlatsRecord,
    HeightAt, HeightFrom, ImportedPart, OpHeights, OperationKind, PartCopyId, PartPoint, PocketRecord, SetupId,
    SetupLaid, SlotRecord,
};

/// What a path is computed from: the operation, the setup it is cut in as measured, the part its chain lies on.
#[derive(Clone, Copy, Debug)]
pub struct PathInput<'a> {
    /// The record of the contour.
    pub contour: &'a ContourRecord,
    /// The tool it cuts with.
    pub tool: &'a CamTool,
    /// The setup as it stands: its stock and its zero.
    pub setup: SetupLaid,
    /// The parts the chains lie on: where the copy of each stands in the world.
    pub parts: &'a OperationParts,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    pub turn: SpindleTurn,
}

/// THE PARTS AN OPERATION CUTS, read off the section: what its path reads where the copy of each stands - kept by
/// itself, so a path computed apart holds these parts and not the whole section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OperationParts {
    parts: Vec<PartEntryOwned>,
}

/// A part of the section with its id, owned.
#[derive(Clone, Debug, PartialEq)]
struct PartEntryOwned {
    id: PartCopyId,
    part: ImportedPart,
}

impl OperationParts {
    /// The parts of the section `section` the operation of `kind` was taken on, each once; one gone from the section is
    /// left out, and its path refused for it.
    #[must_use]
    pub fn of(section: &CamSection, kind: &OperationKind) -> OperationParts {
        let mut parts: Vec<PartEntryOwned> = Vec::new();
        for taken in kind.taken() {
            if parts.iter().any(|held| held.id == taken.part) {
                continue;
            }
            if let Some(part) = section.part(taken.part) {
                parts.push(PartEntryOwned { id: taken.part, part: part.clone() });
            }
        }
        OperationParts { parts }
    }

    /// The part `id`, if the operation cuts it.
    #[must_use]
    pub fn part(&self, id: PartCopyId) -> Option<&ImportedPart> {
        self.parts.iter().find(|held| held.id == id).map(|held| &held.part)
    }

    /// Every part, in the order the operation took them.
    pub fn parts(&self) -> impl Iterator<Item = &ImportedPart> {
        self.parts.iter().map(|held| &held.part)
    }
}

/// What a path was computed as, in the frame of the setup - its zero the origin, the axes of the world, as the machine
/// reads them - and where that zero stands in the world.
#[derive(Clone, Debug, PartialEq)]
pub struct PathOf {
    /// The moves or the cycles, in the frame of the setup.
    pub work: PathWork,
    /// The axes of the setup in the world: a point of a move stands at `frame.point(p)`.
    pub frame: Placement,
}

/// What a path holds: the moves of a cut, or the cycles of a drilling.
#[derive(Clone, Debug, PartialEq)]
pub enum PathWork {
    /// The moves of a cut: a contour, a pocket, a facing, an engraving.
    Moves(Toolpath),
    /// The cycles of a drilling.
    Cycles(crate::DrillCycles),
}

impl PathOf {
    /// THE PATH DRAWN: its runs as the toolpath's one drawing lays them ([`Toolpath::drawn`]), the cycles of a drilling
    /// by the moves they stand for, in the frame of the setup.
    #[must_use]
    pub fn drawn(&self, sag: Length) -> Vec<DrawnRun> {
        match &self.work {
            PathWork::Moves(toolpath) => toolpath.drawn(sag),
            PathWork::Cycles(cycles) => cycles.drawn.iter().flat_map(|toolpath| toolpath.drawn(sag)).collect(),
        }
    }
}

/// What the path of any operation is computed from: the operation, its setup as measured, the parts it cuts.
#[derive(Clone, Copy, Debug)]
pub struct OperationInput<'a> {
    /// What the operation does.
    pub kind: &'a OperationKind,
    /// The tool it cuts with.
    pub tool: &'a CamTool,
    /// Its setup as it stands.
    pub setup: SetupLaid,
    /// The parts its records name ([`OperationParts::of`]).
    pub parts: &'a OperationParts,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    pub turn: SpindleTurn,
}

/// THE PATH OF AN OPERATION, whatever its kind: the one door the preview of its tool, the view at rest and the program
/// written read a path by, each kind computed by its strategy ([`contour_path`], [`pocket_path`],
/// [`crate::drill_cycles`]).
///
/// # Errors
///
/// The refusal of the strategy of its kind.
pub fn operation_path(input: OperationInput<'_>) -> Result<PathOf, CamRefusal> {
    let OperationInput { kind, tool, setup, parts, turn } = input;
    // an operation of one part reads its part by the id its record names; a contour and a pocket read the part of
    // each taking
    let one = |part: PartCopyId| parts.part(part).ok_or(CamRefusal::NoSuchPart { part });
    match kind {
        OperationKind::Contour(contour) => contour_path(PathInput { contour, tool, setup, parts, turn }),
        OperationKind::Pocket(pocket) => pocket_path(PocketInput { pocket, tool, setup, parts, turn }),
        OperationKind::Flats(flats) => flats_path(FlatsInput { flats, tool, setup, parts, turn }),
        OperationKind::Face(face) => crate::face_path::face_path(crate::face_path::FaceInput {
            face,
            tool,
            setup,
            part: one(face.to.part())?,
            turn,
        }),
        OperationKind::Slot(slot) => slot_path(SlotInput { slot, tool, setup, part: one(slot.curves.part)?, turn }),
        OperationKind::Engrave(engrave) => {
            // an engraver and a cone cut at their point
            let line = LineCut {
                curves: &engrave.curves,
                heights: engrave.heights,
                values: engrave.job_values(tool).map_err(|value| CamRefusal::Value { value })?,
                entry: Entry::Plunge,
                between: engrave.between,
                turn,
            };
            line_path(line, setup, one(engrave.curves.part)?)
        }
        OperationKind::VCarve(carve) => {
            crate::carve::vcarve_path(crate::carve::CarveInput { carve, tool, setup, part: one(carve.curves.part)? })
        }
        OperationKind::Chamfer(chamfer) => {
            crate::carve::chamfer_path(crate::carve::ChamferInput { chamfer, tool, setup, parts, turn })
        }
        OperationKind::Drill(drill) => {
            let cycles = crate::drill_cycles(crate::DrillInput { drill, tool, setup, part: one(drill.holes.part)? })?;
            Ok(PathOf { work: PathWork::Cycles(cycles), frame: setup.frame })
        }
        OperationKind::Bore(record) => crate::helical::bore_path(crate::helical::HelicalInput {
            record,
            tool,
            setup,
            part: one(record.holes.part)?,
            turn,
        }),
        OperationKind::Thread(record) => crate::helical::thread_path(crate::helical::HelicalInput {
            record,
            tool,
            setup,
            part: one(record.holes.part)?,
            turn,
        }),
    }
}

/// THE PATH OF A CONTOUR: its curves laid in the XY plane of its setup, its heights resolved against the top of the
/// stock, the chain and the zero, the 2D profile run.
///
/// # Errors
///
/// [`CamRefusal::ChainNotOfCopy`] for a chain taken from an earlier copy of the part, [`CamRefusal::ChainNotLevel`] for
/// one not square to the axis of the setup, [`CamRefusal::ChainNotClosed`], [`CamRefusal::Value`] for a value or the
/// order of the heights refused, [`CamRefusal::Path`] for the refusal of the strategy.
pub fn contour_path(input: PathInput<'_>) -> Result<PathOf, CamRefusal> {
    let PathInput { contour, tool, setup, parts, turn } = input;
    let laid = contour_laid(SidesAsked { curves: &contour.curves, side: contour.side }, setup, parts)?;
    let value = |value| CamRefusal::Value { value };
    let values = contour.job_values(tool).map_err(value)?;
    let job = ProfileJob {
        chains: &laid.chains,
        tool: values.tool,
        heights: heights_of(contour.heights.deeper(contour.overcut), laid.refs).map_err(value)?,
        step_down: values.step_down,
        stock_to_leave: contour.stock_to_leave,
        finish: contour.finishing().map_err(value)?,
        feeds: values.feeds,
        leads: contour.leads().map_err(value)?,
        tabs: contour.tabs().map_err(value)?,
        entry: contour.entry.entry().map_err(value)?,
        start: contour.start.map(|start| start_laid(start, setup, parts)).transpose()?,
        corners: contour.corners,
        direction: contour.direction,
        spindle: turn,
        compensation: contour.compensation,
        between: contour.between,
    };
    let toolpath = job.toolpath().map_err(|path| CamRefusal::Path { path: as_typed(path, contour.overcut) })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}

/// Where `start` stands in the XY plane of its setup, its part where its copy stands now.
fn start_laid(start: PartPoint, setup: SetupLaid, parts: &OperationParts) -> Result<Point2, CamRefusal> {
    let part = parts.part(start.part).ok_or(CamRefusal::NoSuchPart { part: start.part })?;
    Ok(setup.in_setup(part.placed.point(start.at)).flat())
}

/// The refusal `path` in the numbers the person typed: tabs and a depth measured from the bottom asked, the path
/// measuring both from `overcut` under it.
fn as_typed(path: ProfileRefusal, overcut: Length) -> ProfileRefusal {
    let ProfileRefusal::Input(InputRefusal::TabsPastDepth { height, depth }) = path else { return path };
    let over = |from_under: Length| Length::mm(from_under.mm - overcut.mm);
    ProfileRefusal::Input(InputRefusal::TabsPastDepth { height: over(height), depth: over(depth) })
}

/// The chains of a contour laid in its setup, each on its side, in the order cut.
pub(crate) struct ContourLaid {
    pub(crate) chains: Vec<SidedChain<u32>>,
    /// What the heights are measured from.
    pub(crate) refs: HeightRefs,
}

/// The curves a cut runs beside and the side of them it runs on: of a contour and of a chamfer.
#[derive(Clone, Copy)]
pub(crate) struct SidesAsked<'a> {
    /// The takings, in the order cut.
    pub(crate) curves: &'a [CurvesTaken],
    /// Outside or inside their outlines.
    pub(crate) side: ContourSide,
}

/// Curves of one taking laid in their setup.
struct TakingLaid<'a> {
    /// The curves as taken.
    curves: &'a CurvesTaken,
    /// The map they are laid by.
    map: Map2,
    /// Their runs, in the XY plane of the setup.
    runs: Vec<Contour<u32>>,
}

/// The takings of an operation laid in its setup, in the order taken.
struct LaidTakings<'a> {
    takings: Vec<TakingLaid<'a>>,
    /// What the heights are measured from: the level of them all.
    refs: HeightRefs,
}

/// THE TAKINGS OF AN OPERATION LAID IN ITS SETUP, each from its own part, all at the level of the first.
fn takings_laid<'a>(
    curves: &'a [CurvesTaken],
    setup: SetupLaid,
    parts: &OperationParts,
) -> Result<LaidTakings<'a>, CamRefusal> {
    let mut first: Option<HeightRefs> = None;
    let mut takings = Vec::new();
    for curves in curves {
        let part = parts.part(curves.part).ok_or(CamRefusal::NoSuchPart { part: curves.part })?;
        let laid = plane_laid(curves, setup, part)?;
        if first.is_some_and(|first| (first.chain - laid.refs.chain).abs() > tol::SAME_POINT.mm) {
            return Err(CamRefusal::ChainsAtLevels);
        }
        first.get_or_insert(laid.refs);
        takings.push(TakingLaid { curves, map: laid.map, runs: runs_laid(curves, laid)? });
    }
    Ok(LaidTakings { takings, refs: first.ok_or(CamRefusal::NoChain)? })
}

/// THE CURVES OF A CONTOUR LAID IN ITS SETUP ([`takings_laid`]): within one taking the pieces standing in holes first,
/// then every region its holes, on the other side of their walls, and its outline - whatever is cut still stands in its
/// stock - and a taking standing inside another before it ([`inside_first`]). Loops of two takings are not weighed
/// against each other for their sides: two faces taken one inside the other are each cut on the side asked. Runs of a
/// sketch that do not close are run beside, before the loops drawn with them.
pub(crate) fn contour_laid(
    asked: SidesAsked<'_>,
    setup: SetupLaid,
    parts: &OperationParts,
) -> Result<ContourLaid, CamRefusal> {
    let SidesAsked { curves: taken, side: asked_side } = asked;
    let LaidTakings { takings, refs } = takings_laid(taken, setup, parts)?;
    let mut sided: Vec<Vec<SidedChain<u32>>> = Vec::new();
    for TakingLaid { curves, map, runs } in takings {
        let RunsSorted { beside, round } = curves.sorted(runs);
        let side = side_along(asked_side, map);
        let mut chains: Vec<SidedChain<u32>> = beside.into_iter().map(|chain| SidedChain { chain, side }).collect();
        chains.extend(round_regions(&round, asked_side)?);
        sided.push(chains);
    }
    Ok(ContourLaid { chains: inside_first(sided), refs })
}

/// The chains of one taking and how many other takings they stand inside.
struct Nested {
    inside: usize,
    chains: Vec<SidedChain<u32>>,
}

/// THE CHAINS OF SEVERAL TAKINGS IN THE ORDER CUT: one standing whole inside a loop of another before it - a part laid
/// in the window of another goes with the piece it stands in once that is cut out - and the rest as taken.
fn inside_first(takings: Vec<Vec<SidedChain<u32>>>) -> Vec<SidedChain<u32>> {
    let holds = |outer: &[SidedChain<u32>], inner: &[SidedChain<u32>]| {
        outer.iter().any(|cut| inner.iter().all(|chain| cut.chain.holds_whole(&chain.chain)))
    };
    let inside = |at: usize| {
        let others = takings.iter().enumerate().filter(|(other, _)| *other != at);
        others.filter(|(_, outer)| takings.get(at).is_some_and(|inner| holds(outer, inner))).count()
    };
    let inside: Vec<usize> = (0..takings.len()).map(inside).collect();
    let mut nested: Vec<Nested> =
        inside.into_iter().zip(takings).map(|(inside, chains)| Nested { inside, chains }).collect();
    nested.sort_by_key(|taking| std::cmp::Reverse(taking.inside));
    nested.into_iter().flat_map(|taking| taking.chains).collect()
}

/// The loops `round` of one taking cut on `side`: of every region its holes first, on the other side of their walls,
/// then its outline.
fn round_regions(round: &[Contour<u32>], side: ContourSide) -> Result<Vec<SidedChain<u32>>, CamRefusal> {
    let side_of = |side| match side {
        ContourSide::Outside => Side::Outside,
        ContourSide::Inside => Side::Inside,
    };
    let mut chains = Vec::new();
    for Region { outer, holes } in regions_bound(round)? {
        let of_hole = side_of(side.of_hole());
        chains.extend(holes.into_iter().map(|chain| SidedChain { chain, side: of_hole }));
        chains.push(SidedChain { chain: outer, side: side_of(side) });
    }
    Ok(chains)
}

/// The side of a run that does not close a contour kept on `side` runs on, the run carried by `map`: the one the sketch
/// shows, so the hands change over where the setup sees the sketch from behind.
fn side_along(side: ContourSide, map: Map2) -> Side {
    match (side, map.handedness()) {
        (ContourSide::Outside, Handedness::Kept) | (ContourSide::Inside, Handedness::Mirrored) => Side::Left,
        (ContourSide::Outside, Handedness::Mirrored) | (ContourSide::Inside, Handedness::Kept) => Side::Right,
    }
}

/// What the path of a pocket is computed from: the record, the setup it is cut in as measured, the parts its curves
/// lie on.
#[derive(Clone, Copy, Debug)]
pub struct PocketInput<'a> {
    /// The record of the pocket.
    pub pocket: &'a PocketRecord,
    /// The tool it cuts with.
    pub tool: &'a CamTool,
    /// The setup as it stands: its stock and its zero.
    pub setup: SetupLaid,
    /// The parts the curves lie on.
    pub parts: &'a OperationParts,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    pub turn: SpindleTurn,
}

/// THE PATH OF A POCKET: its curves laid in the XY plane of its setup, each taking from its own part, all at the level
/// of the first, the regions they bound cleared by the 2D pocket in the order taken, its heights resolved as a
/// contour's are.
///
/// # Errors
///
/// [`CamRefusal::ChainNotOfCopy`], [`CamRefusal::ChainNotLevel`], [`CamRefusal::ChainNotClosed`] or
/// [`CamRefusal::LoopsCross`] for the curves, [`CamRefusal::ChainsAtLevels`] for takings at two levels,
/// [`CamRefusal::Value`] for a value or the order of the heights refused,
/// [`CamRefusal::Pocket`] for the refusal of the strategy.
pub fn pocket_path(input: PocketInput<'_>) -> Result<PathOf, CamRefusal> {
    let PocketInput { pocket, tool, setup, parts, turn } = input;
    let LaidTakings { takings, refs } = takings_laid(&pocket.curves, setup, parts)?;
    let mut regions: Vec<Region<u32>> = Vec::new();
    for taking in takings {
        regions.extend(regions_bound(&taking.runs)?);
    }
    let value = |value| CamRefusal::Value { value };
    let values = pocket.job_values(tool).map_err(value)?;
    let job = PocketJob {
        regions: &regions,
        tool: values.tool,
        heights: heights_of(pocket.heights, refs).map_err(value)?,
        step_down: values.step_down,
        stepover: pocket.stepover(tool).map_err(value)?,
        clearing: pocket.clearing,
        stock_to_leave: pocket.stock_to_leave,
        finish: pocket.finishing(tool).map_err(value)?,
        entry: pocket.entry.entry().map_err(value)?,
        corners: pocket.corners,
        feeds: values.feeds,
        direction: pocket.direction,
        spindle: turn,
        between: pocket.between,
    };
    let toolpath = job.toolpath().map_err(|refusal| CamRefusal::Pocket { pocket: refusal })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}

/// What the path of a slot is computed from: the record, its tool, the setup as it stands, the part its line lies on.
#[derive(Clone, Copy)]
struct SlotInput<'a> {
    /// The record.
    slot: &'a SlotRecord,
    /// The tool.
    tool: &'a CamTool,
    /// The setup as it stands.
    setup: SetupLaid,
    /// The part the line lies on.
    part: &'a ImportedPart,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    turn: SpindleTurn,
}

/// THE PATH OF A SLOT: the centre of the cutter run along its line ([`line_path`]), or, wider than the cutter, the line
/// widened on both sides cleared by the 2D pocket, its rings the usual stepover of a pocket apart.
fn slot_path(input: SlotInput<'_>) -> Result<PathOf, CamRefusal> {
    let SlotInput { slot, tool, setup, part, turn } = input;
    let value = |value| CamRefusal::Value { value };
    let values = slot.job_values(tool).map_err(value)?;
    let (heights, entry) = (slot.heights.deeper(slot.overcut), slot.entry.entry().map_err(value)?);
    let Some(half) = slot.wide(tool).map_err(value)? else {
        return line_path(
            LineCut { curves: &slot.curves, heights, values, entry, between: slot.between, turn },
            setup,
            part,
        );
    };
    let laid = plane_laid(&slot.curves, setup, part)?;
    let mut regions: Vec<Region<u32>> = Vec::new();
    for run in runs_laid(&slot.curves, laid)? {
        let widened = run.widened(half);
        let widened = widened.map_err(|cause| CamRefusal::Pocket { pocket: PocketRefusal::Offset(cause) })?;
        // a loop that crosses itself is widened in a part of it alone
        let covered = |edge: &TaggedEdge<u32>| widened.iter().any(|region| region.contains(edge.curve.at(0.5)));
        if !run.edges().iter().all(covered) {
            return Err(CamRefusal::LoopsCross);
        }
        regions.extend(widened);
    }
    let job = PocketJob {
        regions: &regions,
        tool: values.tool,
        heights: heights_of(heights, laid.refs).map_err(value)?,
        step_down: values.step_down,
        stepover: qymcad_toolpath::Stepover::new(PocketRecord::usual_stepover(tool)).map_err(value)?,
        clearing: qymcad_toolpath::ClearBy::Rings,
        stock_to_leave: Length::mm(0.0),
        finish: None,
        entry,
        corners: InnerCorners::Rounded,
        feeds: values.feeds,
        direction: qymcad_toolpath::Direction::Climb,
        spindle: turn,
        between: slot.between,
    };
    let toolpath = job.toolpath().map_err(|refusal| CamRefusal::Pocket { pocket: refusal })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}

/// What the path of flat areas is computed from: the record, its tool, the setup as it stands, the parts of the areas.
#[derive(Clone, Copy)]
struct FlatsInput<'a> {
    /// The record.
    flats: &'a FlatsRecord,
    /// The tool.
    tool: &'a CamTool,
    /// The setup as it stands.
    setup: SetupLaid,
    /// The parts the areas lie on.
    parts: &'a OperationParts,
    /// The way the spindle turns as it cuts: climb and conventional are told from it.
    turn: SpindleTurn,
}

/// THE PATH OF FLAT AREAS: each laid in the XY plane of its setup and cleared at its own level, the cutter keeping off
/// what stands over it ([`FlatsJob::toolpath`]), the highest first.
fn flats_path(input: FlatsInput<'_>) -> Result<PathOf, CamRefusal> {
    let areas = flat_areas(input)?;
    let toolpath = flats_job(input, &areas)?.toolpath().map_err(|pocket| CamRefusal::Pocket { pocket })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: input.setup.frame })
}

/// HOW MANY OF THE FLAT AREAS OF AN OPERATION ITS CUTTER DOES NOT GET OVER; none of another operation.
///
/// # Errors
///
/// The refusal of the path of the areas.
pub fn flats_unreached(input: OperationInput<'_>) -> Result<usize, CamRefusal> {
    let OperationInput { kind, tool, setup, parts, turn } = input;
    let OperationKind::Flats(flats) = kind else { return Ok(0) };
    let input = FlatsInput { flats, tool, setup, parts, turn };
    let areas = flat_areas(input)?;
    flats_job(input, &areas)?.unreached().map_err(|pocket| CamRefusal::Pocket { pocket })
}

/// The areas of `input` laid in their setup between their heights. An area at the top of the stock or over it has
/// nothing to take off and is left out; between the areas the cutter travels over the highest of them.
fn flat_areas(input: FlatsInput<'_>) -> Result<Vec<FlatArea<u32>>, CamRefusal> {
    let FlatsInput { flats, setup, parts, .. } = input;
    let value = |value| CamRefusal::Value { value };
    let mut laid: Vec<AreaLaid> = Vec::new();
    for taken in &flats.areas {
        let part = parts.part(taken.curves.part).ok_or(CamRefusal::NoSuchPart { part: taken.curves.part })?;
        laid.extend(areas_laid(taken, flats, LaidOn { setup, part })?);
    }
    let first = laid.first().map(|one| one.spec).ok_or(CamRefusal::NoChain)?;
    let over = laid.iter().map(|one| one.spec).fold(first, |all, one| HeightsSpec {
        clearance: all.clearance.max(one.clearance),
        retract: all.retract.max(one.retract),
        ..all
    });
    let cuts = |one: &AreaLaid| one.spec.top - one.spec.bottom > tol::SAME_POINT.mm;
    if !laid.iter().any(cuts) {
        // nothing over any of them: the heights say so of the first
        Heights::new(first).map_err(value)?;
    }
    let mut areas = Vec::new();
    for AreaLaid { area, over: loops, spec } in laid.into_iter().filter(cuts) {
        let heights = Heights::new(HeightsSpec { clearance: over.clearance, retract: over.retract, ..spec });
        areas.push(FlatArea { area, over: loops, heights: heights.map_err(value)? });
    }
    Ok(areas)
}

/// The job of `input` over its `areas`.
fn flats_job<'a>(input: FlatsInput<'_>, areas: &'a [FlatArea<u32>]) -> Result<FlatsJob<'a, u32>, CamRefusal> {
    let FlatsInput { flats, tool, turn, .. } = input;
    let value = |value| CamRefusal::Value { value };
    let values = flats.job_values(tool).map_err(value)?;
    Ok(FlatsJob {
        areas,
        tool: values.tool,
        step_down: values.step_down,
        stepover: flats.stepover(tool).map_err(value)?,
        keeps_off: flats.keeps_off(),
        entry: flats.entry.entry().map_err(value)?,
        feeds: values.feeds,
        direction: flats.direction,
        spindle: turn,
        between: flats.between,
    })
}

/// Where a flat area is laid.
#[derive(Clone, Copy)]
struct LaidOn<'a> {
    /// The setup as it stands.
    setup: SetupLaid,
    /// The part it lies on.
    part: &'a ImportedPart,
}

/// A flat area laid in its setup.
struct AreaLaid {
    area: Region<u32>,
    /// The loops of what stands over it.
    over: Vec<Contour<u32>>,
    /// Its heights, not checked yet.
    spec: HeightsSpec,
}

/// The regions of the face `taken` of `flats` laid in their setup, each with what stands over it and its heights.
fn areas_laid(taken: &FlatTaken, flats: &FlatsRecord, on: LaidOn<'_>) -> Result<Vec<AreaLaid>, CamRefusal> {
    let LaidOn { setup, part } = on;
    let plane = plane_laid(&taken.curves, setup, part)?;
    let over: Vec<Contour<u32>> = contours_of(&taken.over)?.into_iter().map(|run| run.transformed(plane.map)).collect();
    let spec = specified(flats.heights, plane.refs);
    let top = match flats.passes {
        FlatPasses::FromTop => spec.top,
        FlatPasses::Last => spec.top.min(spec.bottom + flats.step_down.mm),
    };
    let spec = HeightsSpec { top, ..spec };
    let regions = regions_bound(&runs_laid(&taken.curves, plane)?)?;
    Ok(regions.into_iter().map(|area| AreaLaid { area, over: over.clone(), spec }).collect())
}

/// What a plane of a copy is laid in its setup from.
#[derive(Clone, Copy)]
struct LayAsk<'a> {
    /// The plane, in the frame of the copy.
    plane: Frame3,
    /// The setup as it stands.
    setup: SetupLaid,
    /// The part it lies on.
    part: &'a ImportedPart,
}

/// A plane of a copy laid in the XY plane of its setup.
#[derive(Clone, Copy)]
pub(crate) struct LaidPlane {
    /// The map from the plane, in the copy, to the XY plane of the setup at the level of the plane.
    map: Map2,
    /// What the heights are measured from.
    pub(crate) refs: HeightRefs,
}

/// THE PLANE LAID IN ITS SETUP: carried from the copy into the world by where the copy stands, square to the Z of the
/// setup, mapped onto the XY plane of the setup - the one laying of a 2D operation's plane, for a chain of a copy and
/// the curves of a sketch alike.
fn laid_in_setup(ask: &LayAsk<'_>) -> Result<LaidPlane, CamRefusal> {
    let LayAsk { plane, setup, part } = *ask;
    // the plane carried into the world by where the copy stands, then into the axes of the setup
    let plane = plane.moved(part.placed).moved(setup.frame.inverse());
    // a 2D operation cuts at a level: its plane square to the Z of the setup, either way
    if plane.normal().get().z.abs() < 1.0 - tol::SAME_WAY {
        return Err(CamRefusal::ChainNotLevel);
    }
    let level = plane.origin.z;
    let setup_frame =
        Frame3::from_normal(Plane { origin: Point3 { x: 0.0, y: 0.0, z: level }, normal: Unit3::Z }, Angle::ZERO);
    let map = Map2::between(Frames { from: plane, to: setup_frame }).ok_or(CamRefusal::ChainNotLevel)?;
    Ok(LaidPlane { map, refs: HeightRefs { stock_top: setup.stock_top(), chain: level } })
}

/// The plane of `curves` laid in their setup ([`laid_in_setup`]): those of a copy only of the copy the part holds now.
pub(crate) fn plane_laid(curves: &CurvesTaken, setup: SetupLaid, part: &ImportedPart) -> Result<LaidPlane, CamRefusal> {
    if curves.taken().of_other_copy(part) {
        return Err(CamRefusal::ChainNotOfCopy);
    }
    laid_in_setup(&LayAsk { plane: curves.plane, setup, part })
}

/// The runs of `curves` laid in their setup.
pub(crate) fn runs_laid(curves: &CurvesTaken, laid: LaidPlane) -> Result<Vec<Contour<u32>>, CamRefusal> {
    Ok(curves.contours()?.into_iter().map(|run| run.transformed(laid.map)).collect())
}

/// WHAT THE HEIGHTS OF AN OPERATION ARE MEASURED FROM, in the frame of its setup: the one reading of a height kept as a
/// level and as a depth, for the path, the fields of a tool and the arrow of its depth alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightRefs {
    /// The top of the stock.
    pub(crate) stock_top: f64,
    /// The plane of the chain.
    pub(crate) chain: f64,
}

impl HeightRefs {
    /// The level `height` stands at.
    #[must_use]
    pub fn level(self, height: HeightAt) -> f64 {
        let base = match height.from {
            HeightFrom::StockTop => self.stock_top,
            HeightFrom::Chain => self.chain,
            HeightFrom::Zero => 0.0,
        };
        base + height.offset.mm
    }

    /// How deep `height` stands under the top of the stock.
    #[must_use]
    pub fn depth(self, height: HeightAt) -> Length {
        Length::mm(self.stock_top - self.level(height))
    }

    /// THE HEIGHT `depth` UNDER THE TOP OF THE STOCK, KEPT AGAINST THE CHAIN: a stock grown or thinned leaves it where
    /// it is in the part. One within [`tol::SAME_POINT`] of the chain is the chain's own.
    #[must_use]
    pub fn at_depth(self, depth: Length) -> HeightAt {
        let over = self.stock_top - depth.mm - self.chain;
        let offset = if over.abs() <= tol::SAME_POINT.mm { 0.0 } else { over };
        HeightAt { from: HeightFrom::Chain, offset: Length::mm(offset) }
    }
}

impl CamSection {
    /// WHAT THE HEIGHTS OF A CUT along `curves` in the setup `setup` are measured from, as that setup stands now; those
    /// of a copy of the one their part holds now, as a path takes them.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], [`CamRefusal::NoSuchPart`] for one gone from the section, the refusal of
    /// [`CamSection::measured`], [`CamRefusal::ChainNotOfCopy`] for curves of an earlier copy,
    /// [`CamRefusal::ChainNotLevel`] for one not square to the axis of the setup.
    pub fn height_refs(&self, setup: SetupId, curves: &CurvesTaken) -> Result<HeightRefs, CamRefusal> {
        let part = self.part(curves.part).ok_or(CamRefusal::NoSuchPart { part: curves.part })?;
        let setup = self.measured(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?)?;
        plane_laid(curves, setup, part).map(|laid| laid.refs)
    }

    /// WHAT THE HEIGHTS OF A FACING DOWN TO THE TOP OF `part` ARE MEASURED FROM in the setup `setup`: the top of its
    /// stock, the chain the top of the part ([`crate::FaceTo::TopOf`]).
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], [`CamRefusal::NoSuchPart`], the refusal of [`CamSection::measured`],
    /// [`CamRefusal::PartUnmeasured`].
    pub fn top_refs(&self, setup: SetupId, part: PartCopyId) -> Result<HeightRefs, CamRefusal> {
        let held = self.part(part).ok_or(CamRefusal::NoSuchPart { part })?;
        let laid = self.measured(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?)?;
        crate::face_path::top_refs_laid(held, part, laid)
    }

    /// THE LEVELS OF THE COPY `part` IN `setup`, over its zero: the highest and the lowest corner of its box as the
    /// spindle sees it.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::NoSuchSetup`], [`CamRefusal::NoSuchPart`], the refusal of [`CamSection::measured`],
    /// [`CamRefusal::PartUnmeasured`].
    pub fn part_levels(&self, setup: SetupId, part: PartCopyId) -> Result<crate::PartLevels, CamRefusal> {
        let held = self.part(part).ok_or(CamRefusal::NoSuchPart { part })?;
        let laid = self.measured(self.setup(setup).ok_or(CamRefusal::NoSuchSetup { setup })?)?;
        crate::face_path::levels_of(held, part, laid)
    }
}

/// The four heights resolved, each its reference plus its offset, checked in their order by the toolpath.
pub(crate) fn heights_of(heights: OpHeights, refs: HeightRefs) -> Result<Heights, InputRefusal> {
    Heights::new(specified(heights, refs))
}

/// The four heights resolved, each its reference plus its offset.
fn specified(heights: OpHeights, refs: HeightRefs) -> HeightsSpec {
    HeightsSpec {
        clearance: refs.level(heights.clearance),
        retract: refs.level(heights.retract),
        top: refs.level(heights.top),
        bottom: refs.level(heights.bottom),
    }
}

/// A cut of the centre of the cutter along curves.
#[derive(Clone, Copy)]
struct LineCut<'a> {
    /// The curves.
    curves: &'a CurvesTaken,
    /// The heights, the bottom as low as the cutter goes.
    heights: OpHeights,
    /// The values of the record.
    values: crate::JobValues,
    /// How the cutter gets down into the material.
    entry: Entry,
    /// How the cutter goes from one level to the next.
    between: qymcad_toolpath::Between,
    /// The way the spindle turns as it cuts.
    turn: SpindleTurn,
}

/// THE PATH ALONG CURVES, of an engraving and of a slot: their plane laid in the setup ([`laid_in_setup`]), their runs
/// carried by the same map, the centre of the cutter run on them by the 2D profile - no side, direct leads, along the
/// run - the heights resolved as a contour's are, the plane of the curves the chain.
///
/// # Errors
///
/// [`CamRefusal::ChainNotLevel`], [`CamRefusal::CurvesBroken`], [`CamRefusal::Value`] for the order of the heights,
/// [`CamRefusal::Path`] for the refusal of the strategy.
fn line_path(cut: LineCut<'_>, setup: SetupLaid, part: &ImportedPart) -> Result<PathOf, CamRefusal> {
    let LineCut { curves, heights, values, entry, between, turn } = cut;
    let laid = plane_laid(curves, setup, part)?;
    let on = |chain| SidedChain { chain, side: Side::On };
    let runs: Vec<SidedChain<u32>> = runs_laid(curves, laid)?.into_iter().map(on).collect();
    let value = |value| CamRefusal::Value { value };
    let direct = qymcad_toolpath::Lead::Direct;
    let job = ProfileJob {
        chains: &runs,
        tool: values.tool,
        heights: heights_of(heights, laid.refs).map_err(value)?,
        step_down: values.step_down,
        stock_to_leave: Length::mm(0.0),
        finish: None,
        feeds: values.feeds,
        leads: qymcad_toolpath::Leads { lead_in: direct, lead_out: direct },
        tabs: None,
        entry,
        start: None,
        corners: InnerCorners::Rounded,
        direction: qymcad_toolpath::Direction::Climb,
        spindle: turn,
        compensation: qymcad_toolpath::Compensation::InComputer,
        between,
    };
    let toolpath = job.toolpath().map_err(|path| CamRefusal::Path { path })?;
    Ok(PathOf { work: PathWork::Moves(toolpath), frame: setup.frame })
}
