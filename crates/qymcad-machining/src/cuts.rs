//! A cut of the Machining's section - a 2D contour, a 2D pocket, flat areas, a facing, a slot - as a request names it:
//! the curves picked on a copy or of a sketch ([`crate::taken`]), the depth from the top of the stock, the cutter's
//! diameter, the step down and the stepover in their fields, the side in its switch. The one job owned here: a request
//! on a cut read into the operation it asks ([`qymcad_cam::OperationKind`]) and the setup it is cut in - the one
//! reading the operation of the section and the preview of the tool make.

use qymcad_cam::{
    CamRefusal, CamSection, CamTool, ContourRecord, ContourSide, CurvesTaken, FaceRecord, FaceTo, FlatsRecord, GivenBy,
    HeightAt, HeightFrom, OpHeights, OpZero, OperationDraft, OperationKind, PartCopyId, PartEntry, PocketRecord,
    SetupId, SetupSide, SlotRecord,
};
use qymcad_doc::Refusal;
use qymcad_math::{Length, tol};
use qymcad_phrase::{Notice, Phrase, Said, Tone, key};
use qymcad_tool::{Lit, SectionRequest};
use qymcad_toolpath::{Coolant, CutterSwept, CutterUse, Direction, FaceRows};

use crate::chain::{ChainRead, CopyIndexed, copy_indexed};
use crate::flats::FlatsSaid;
use crate::kept::OwnSection;
use crate::named::OperationSort;
use crate::section::{told, typed};
use crate::swept::{CutOver, OffWalls, PartUnder, Swept};
use crate::taken::{CurvesAsk, TakenOn, curves_asked, one_taken, one_to_a_part};

/// The field of the depth, from the top of the stock down to the bottom of the cut.
pub(crate) const DEPTH: &str = "depth";
/// The field of the cutter's diameter.
pub(crate) const DIAMETER: &str = "diameter";
/// The field of the step down of a pass.
pub(crate) const STEP: &str = "step-down";
/// The field of the stepover: how far each ring of a pocket, each row of a facing stands from the one before.
pub(crate) const STEPOVER: &str = "stepover";
/// The switch that runs every row of a facing one way, climbing, rather than there and back.
pub(crate) const ONE_WAY: &str = "one-way";

/// Why a request on a cut names nothing the CAM can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CutSaid {
    /// A value is typed as a formula over names: the tool works it out before it asks.
    NotNumber,
}

impl Said for CutSaid {
    fn phrase(&self) -> Phrase {
        match self {
            CutSaid::NotNumber => Phrase::new(key!("cam-cut-not-number")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            CutSaid::NotNumber => Tone::Refusal,
        }
    }
}

/// An operation as a request asks it: the setup it is cut in, and what it does.
#[derive(Clone, Debug)]
pub(crate) struct OperationAsked {
    /// The setup it is cut in ([`crate::op_setup::of_parts`]).
    pub(crate) setup: SetupId,
    /// The tool it cuts with.
    pub(crate) tool: CamTool,
    /// The record of its kind.
    pub(crate) kind: OperationKind,
    /// What cools its cut ([`crate::op_coolant::COOLANT`]).
    pub(crate) coolant: Coolant,
    /// The way the spindle turns as it cuts ([`crate::op_spindle::SPINDLE_TURN`]).
    pub(crate) turn: qymcad_toolpath::SpindleTurn,
    /// Where its tool is touched off for its Z zero ([`crate::op_zero::asked`]).
    pub(crate) zero: OpZero,
    /// How high over its chain the part a cut goes into stands ([`crate::swept::PartUnder::highest`]); `None` where it
    /// goes into nothing, and for a hole drilled and letters cut.
    pub(crate) part_at: Option<StandsAt>,
    /// The parts a contour is held against along its ways onto the walls and off them
    /// ([`crate::past_part::into_part_on_ways`]) and flat areas along all of their path
    /// ([`crate::past_part::in_the_way`]); none for any other operation.
    pub(crate) beside: Vec<PartUnder>,
    /// The other parts of the setup held along all of the path ([`crate::past_part::in_the_way`]) against flat areas,
    /// at the level of the lowest, and against a contour that clears the stock to its edge; none for any other
    /// operation.
    pub(crate) neighbours: Vec<PartUnder>,
    /// The bottom offered to a cut where none is typed ([`bottom_offered`]); `None` for a hole drilled and letters cut.
    pub(crate) bottom: Option<HeightAt>,
    /// What there is to say of the rates the program offers it ([`crate::op_rates::rated`]).
    pub(crate) said: Vec<Notice>,
}

/// How high a part stands over the curves a cut goes into it along.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StandsAt {
    /// How high over their chain.
    pub(crate) over: Length,
    /// The place of the curves among those of the operation: each taking of a pocket has a bottom and a chain of its
    /// own.
    pub(crate) place: usize,
}

impl OperationAsked {
    /// The operation asked, before it is made: unnamed, in its setup, its tool whole.
    pub(crate) fn operation(&self) -> OperationDraft {
        OperationDraft {
            setup: self.setup,
            name: None,
            tool: self.tool.clone(),
            kind: self.kind.clone(),
            coolant: self.coolant,
            turn: self.turn,
            copies: qymcad_cam::OpCopies::One,
            zero: self.zero,
        }
    }
}

/// The values every cut takes: as typed, `None` where the field is not typed, and its bottom with who gave it.
#[derive(Clone, Copy, Debug)]
struct CutTyped {
    step: Option<Length>,
    bottom: HeightAt,
    bottom_by: GivenBy,
}

impl CutTyped {
    /// `heights` with the bottom of the cut.
    fn deep(self, heights: OpHeights) -> OpHeights {
        OpHeights { bottom: self.bottom, bottom_by: self.bottom_by, ..heights }
    }
}

/// THE OPERATION OF `sort` `request` ASKS - a drilling read by [`crate::drills::drill_asked`] - and for a cut: the
/// curves its picks make ([`curves_asked`]), cut in the setup chosen ([`crate::op_setup::of_parts`]); the cutter of
/// the diameter typed (6 mm untyped) stepping down half of it, at most its flutes, unless typed; down from the top
/// of the stock by the depth typed - kept against the chain, so it stays in the part whatever the stock becomes
/// ([`qymcad_cam::HeightRefs::at_depth`]) - to the one offered where none is ([`bottom_offered`]). A contour runs
/// on the side of its curves chosen ([`crate::cut_side`]); a pocket clears inside the chain round its islands, stepping
/// over 0.4 of the flat of the cutter unless a stepover is typed; a facing takes the whole top of the stock off down
/// to the level of the chain, stepping over 0.7 of the flat of the cutter, its rows there and back, or one way where
/// its switch is on; a slot runs along the chain, half of the cutter deep until typed. The way in and out of each is
/// read by [`crate::entry_fields`]. The rest of the record is the defaults of a fresh one.
///
/// # Errors
///
/// The picks make no chain, its part is in no setup, a value is a formula over names.
pub(crate) fn operation_asked(
    request: &SectionRequest,
    read: ChainRead<'_>,
    sort: OperationSort,
) -> Result<OperationAsked, Refusal> {
    let asked = match sort {
        OperationSort::Contour => cut_asked(request, read, CutSort::Contour),
        OperationSort::Pocket => cut_asked(request, read, CutSort::Pocket),
        OperationSort::Flats => cut_asked(request, read, CutSort::Flats),
        OperationSort::Face => cut_asked(request, read, CutSort::Face),
        OperationSort::Slot => cut_asked(request, read, CutSort::Slot),
        OperationSort::Drill => crate::drills::drill_asked(request, read),
        OperationSort::Engrave => crate::engraves::line_asked(request, read, crate::engraves::LineSort::Engrave),
        OperationSort::VCarve => crate::engraves::line_asked(request, read, crate::engraves::LineSort::VCarve),
        OperationSort::Chamfer => crate::chamfers::chamfer_asked(request, read),
        OperationSort::Bore => crate::helicals::helical_asked(request, read, crate::helicals::HelicalSort::Bore),
        OperationSort::Thread => crate::helicals::helical_asked(request, read, crate::helicals::HelicalSort::Thread),
        OperationSort::Surface(sort) => crate::surfaces::surface_asked(request, read, sort),
    }?;
    let zero = crate::op_zero::asked(request, read, asked.setup)?;
    crate::op_heights::raised(crate::op_rates::rated(OperationAsked { zero, ..asked }, request, read)?, request)
}

/// THE OPERATIONS AN ADD OF `sort` MAKES, as one step: the one `request` asks ([`operation_asked`]); for holes
/// picked on several copies, a drilling, a boring or a thread milling to each copy ([`crate::drills::by_copy`]), each
/// in the setup of its copy.
///
/// # Errors
///
/// The refusal of the reading of any of them.
pub(crate) fn operations_added(
    request: &SectionRequest,
    read: ChainRead<'_>,
    sort: OperationSort,
) -> Result<qymcad_cam::RecordOp, Refusal> {
    let asked = asks_of(request, read.own, sort)
        .iter()
        .map(|one| operation_asked(one, read, sort))
        .collect::<Result<Vec<OperationAsked>, Refusal>>()?;
    if let [one] = asked.as_slice() {
        return Ok(qymcad_cam::RecordOp::AddOperation(Box::new(one.operation())));
    }
    Ok(qymcad_cam::RecordOp::AddRows(asked.iter().map(|one| qymcad_cam::RowDraft::from(one.operation())).collect()))
}

/// THE REQUESTS AN ADD OF `sort` IS READ AS: one to each copy its holes lie on for an operation of holes
/// ([`crate::drills::by_copy`]); `request` itself for any other.
pub(crate) fn asks_of(request: &SectionRequest, own: &OwnSection, sort: OperationSort) -> Vec<SectionRequest> {
    match sort {
        OperationSort::Drill | OperationSort::Bore | OperationSort::Thread => crate::drills::by_copy(request, own),
        OperationSort::Contour
        | OperationSort::Pocket
        | OperationSort::Face
        | OperationSort::Flats
        | OperationSort::Slot
        | OperationSort::Engrave
        | OperationSort::VCarve
        | OperationSort::Chamfer
        | OperationSort::Surface(_) => vec![request.clone()],
    }
}

/// THE FACING DOWN TO THE TOP OF `part` `request` ASKS where the faces picked on its copy have no level to go down to
/// ([`crate::chain::top_faced`]): the whole top of the stock taken off down to the top of that part
/// ([`FaceTo::TopOf`]), the depth typed counted from the top of the stock as for a facing down to a face.
///
/// # Errors
///
/// The setup, the tool or a number refused; the part not measured.
fn face_top_asked(request: &SectionRequest, read: ChainRead<'_>, part: PartCopyId) -> Result<OperationAsked, Refusal> {
    let setup = crate::op_setup::of_parts(request, read.section, &[part])?;
    let tool = tool_asked(request, read)?;
    let offered = AT_THE_CURVES;
    let refs = read.section.top_refs(setup, part).map_err(|refusal| told(&refusal))?;
    let depth = length_typed(request, DEPTH)?;
    let bottom = depth.map_or(offered, |depth| refs.at_depth(depth));
    let typed = CutTyped { step: length_typed(request, STEP)?, bottom, bottom_by: given_by(depth) };
    let kind = crate::entry_fields::of_kind(request, face_asked(request, FaceTo::TopOf(part), &tool, typed)?, &tool)?;
    let coolant = crate::op_coolant::COOLANT.asked(request);
    // the other parts of the setup standing higher are faced down to this top too: said as a cut into a part
    let parts = read.section.setup(setup).map(|held| held.parts.clone()).unwrap_or_default();
    let chain = refs.level(offered);
    let tops = parts.iter().filter_map(|other| read.section.part_levels(setup, *other).ok());
    let part_at = tops.map(|levels| levels.top - chain).reduce(f64::max);
    let part_at = part_at.map(|over| StandsAt { over: Length::mm(over), place: 0 });
    let bottom = Some(offered);
    let turn = crate::op_spindle::SPINDLE_TURN.asked(request);
    Ok(OperationAsked {
        setup,
        tool,
        kind,
        coolant,
        turn,
        zero: OpZero::AsSetup,
        part_at,
        beside: Vec::new(),
        neighbours: Vec::new(),
        bottom,
        said: Vec::new(),
    })
}

/// THE TOOL `request` CUTS WITH: the one chosen, else a fresh end mill of the diameter typed - the field of the
/// diameter stands hidden while another tool is chosen.
fn tool_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<CamTool, Refusal> {
    let chosen = crate::tools::chosen(request, read)?;
    let diameter = if chosen.is_none() { length_typed(request, DIAMETER)? } else { None };
    Ok(chosen.unwrap_or_else(|| CamTool::fresh_end_mill().typed(diameter)))
}

/// THE FACING DOWN TO `to` WITH `tool` `request` ASKS: the step down and the bottom `typed`, the stepover and the way
/// of the rows in their fields.
fn face_asked(request: &SectionRequest, to: FaceTo, tool: &CamTool, typed: CutTyped) -> Result<OperationKind, Refusal> {
    let mut record = FaceRecord::of(to, tool);
    record.step_down = typed.step.unwrap_or_else(|| tool.step_down());
    record.heights = typed.deep(record.heights);
    record.stepover = length_typed(request, STEPOVER)?.unwrap_or(record.stepover);
    record.rows = rows_of(request);
    Ok(OperationKind::Face(record))
}

/// THE CUT OF `sort` `request` ASKS ([`operation_asked`]).
fn cut_asked(request: &SectionRequest, read: ChainRead<'_>, sort: CutSort) -> Result<OperationAsked, Refusal> {
    let picked = || curves_asked(request, read, sort.asks(request)?);
    // a contour runs along the curves of every part picked, a pocket clears inside them; a facing goes down to one
    // plane, a slot stands under one; flat areas are found on the parts picked
    let mut said = Vec::new();
    let taken = match sort {
        CutSort::Contour => picked()?,
        CutSort::Pocket => one_to_a_part(picked()?)?,
        CutSort::Flats => {
            let crate::flats::FlatsTaken { areas, covered } = crate::flats::taken(request, read)?;
            said.extend((covered > 0).then(|| Notice::of(&FlatsSaid::LeftCovered { count: covered })));
            areas
        }
        CutSort::Face => match crate::chain::top_faced(&crate::named::picks_in(request, crate::taken::CURVES), read) {
            Some(part) => return face_top_asked(request, read, part),
            None => vec![one_taken(picked()?)?],
        },
        CutSort::Slot => vec![one_taken(picked()?)?],
    };
    let parts: Vec<PartCopyId> = taken.iter().map(|one| one.curves.part).collect();
    let setup = crate::op_setup::of_parts(request, read.section, &parts)?;
    let depth = length_typed(request, DEPTH)?;
    let tool = tool_asked(request, read)?;
    let cut = CutIn { setup, sort, half: tool.radius() };
    let BottomsOffered { bottom: offered, each: offered_each } = bottoms_offered(read.section, cut, &taken);
    if depth.is_none() && !offered_each.is_empty() {
        said.push(Notice { tone: Tone::Info, phrase: Phrase::new(key!("cam-pocket-own-bottoms")) });
    }
    let bottom = match depth {
        Some(depth) => bottom_at(&taken, read.section, DepthIn { setup, depth })?,
        None => offered,
    };
    let typed = CutTyped { step: length_typed(request, STEP)?, bottom, bottom_by: given_by(depth) };
    let under = match sort {
        CutSort::Contour | CutSort::Pocket | CutSort::Flats | CutSort::Slot => None,
        CutSort::Face => taken.first().map(|one| faced(read, setup, one)),
    };
    let from = read.section.side_of(setup);
    let kind = kind_asked(request, Cutting { sort, tool: &tool, typed, taken: &taken, from })?;
    let each = match depth {
        Some(_) => bottoms_each(read.section, cut, BottomsAsk { taken: &taken, depth }),
        None => offered_each,
    };
    let kind = started(crate::entry_fields::of_kind(request, kind, &tool)?, request, read);
    let kind = down_each(kind, each);
    let band = Band {
        side: crate::cut_side::asked(request),
        from,
        cutter: tool.record.shape.swept(),
        off: crate::wall_fields::off_walls(&kind),
        // the bottom is kept against the chain, typed or offered
        bottom: kind.cut().map_or(typed.bottom, |cut| cut.under().bottom).offset,
    };
    let beside = match sort {
        CutSort::Contour => taken.iter().filter_map(|one| one.part.clone()).collect(),
        CutSort::Flats => crate::flats::lowest_of_each_part(&taken),
        CutSort::Pocket | CutSort::Face | CutSort::Slot => Vec::new(),
    };
    let neighbours = match (sort, taken.last()) {
        // the lowest of the areas is taken last
        (CutSort::Flats, Some(lowest)) => others_at(read, LevelIn { setup, on: lowest, taken: &parts }),
        // the curves of a contour stand at one level
        (CutSort::Contour, Some(any)) if matches!(&kind, OperationKind::Contour(contour) if contour.clears_stock()) => {
            others_at(read, LevelIn { setup, on: any, taken: &parts })
        }
        (CutSort::Flats | CutSort::Contour | CutSort::Pocket | CutSort::Face | CutSort::Slot, _) => Vec::new(),
    };
    let own = |place| Band { bottom: kind.bottom_over(place).map_or(band.bottom, |own| own.offset), ..band };
    let part_at = deepest_in(taken.iter().chain(under.iter().flatten()), sort, own);
    let coolant = crate::op_coolant::COOLANT.asked(request);
    let turn = crate::op_spindle::SPINDLE_TURN.asked(request);
    Ok(OperationAsked {
        setup,
        tool,
        kind,
        coolant,
        turn,
        zero: OpZero::AsSetup,
        part_at,
        beside,
        neighbours,
        bottom: Some(offered),
        said,
    })
}

/// Where a part stands over the curves `held` of a cut of `sort`, each held against the cut `own` says of its place:
/// the one the cut goes the deepest into its part at.
fn deepest_in<'a>(
    held: impl Iterator<Item = &'a TakenOn>,
    sort: CutSort,
    own: impl Fn(usize) -> Band,
) -> Option<StandsAt> {
    let standing = held.enumerate().filter_map(|(place, one)| {
        let over = part_at(one, sort, own(place))?;
        Some(StandsAt { over, place })
    });
    let into = |one: &StandsAt| one.over.mm - own(one.place).bottom.mm;
    standing.max_by(|one, other| into(one).total_cmp(&into(other)))
}

/// A cut whose record is made.
#[derive(Clone, Copy)]
struct Cutting<'a> {
    sort: CutSort,
    tool: &'a CamTool,
    typed: CutTyped,
    /// The curves it is taken along.
    taken: &'a [TakenOn],
    /// The side of the parts its setup cuts from.
    from: SetupSide,
}

/// The record of the cut `cutting` with the values `request` types, a fresh one's where it types none: the step down
/// of [`CamTool::step_down`].
fn kind_asked(request: &SectionRequest, cutting: Cutting<'_>) -> Result<OperationKind, Refusal> {
    let Cutting { sort, tool, typed, taken, from } = cutting;
    let curves: Vec<CurvesTaken> = taken.iter().map(|one| one.curves.clone()).collect();
    let step_down = typed.step.unwrap_or_else(|| tool.step_down());
    let one = || curves.first().cloned().ok_or_else(|| told(&CamRefusal::NoChain));
    let stepover = |offered| Ok::<Length, Refusal>(length_typed(request, STEPOVER)?.unwrap_or(offered));
    Ok(match sort {
        CutSort::Contour => {
            let mut record = ContourRecord::of(curves, tool);
            record.step_down = step_down;
            record.heights = typed.deep(record.heights);
            record.side = crate::cut_side::asked(request);
            record.tabs = crate::tab_fields::asked(request)?;
            record.aside = crate::aside_fields::asked(request, crate::aside_fields::usual_stepover(tool))?;
            OperationKind::Contour(crate::wall_fields::of_contour(request, record)?)
        }
        CutSort::Pocket => {
            let mut record = PocketRecord::of(curves, tool);
            record.step_down = step_down;
            record.heights = typed.deep(record.heights);
            record.stepover = stepover(record.stepover)?;
            let record = crate::clear_fields::of_pocket(request, record);
            OperationKind::Pocket(crate::wall_fields::of_pocket(request, record)?)
        }
        CutSort::Flats => {
            let mut record = FlatsRecord::of(crate::flats::areas(taken, from)?, tool);
            record.step_down = step_down;
            record.stepover = stepover(record.stepover)?;
            record.strays = crate::flats::strays(taken);
            record.of = crate::flats::of_asked(request);
            record.passes = crate::flats::passes_asked(request);
            OperationKind::Flats(crate::wall_fields::of_flats(request, record)?)
        }
        CutSort::Face => face_asked(request, FaceTo::Plane(one()?), tool, typed)?,
        CutSort::Slot => {
            let mut record = SlotRecord::of(one()?, tool);
            record.step_down = step_down;
            record.heights = typed.deep(record.heights);
            OperationKind::Slot(crate::wall_fields::of_slot(request, tool, record)?)
        }
    })
}

/// The operation `kind`, a contour beginning at the place `request` names ([`crate::start_pick::asked`]).
fn started(kind: OperationKind, request: &SectionRequest, read: ChainRead<'_>) -> OperationKind {
    let OperationKind::Contour(record) = kind else { return kind };
    let start = crate::start_pick::asked(request, read, &record.curves);
    OperationKind::Contour(ContourRecord { start, ..record })
}

/// The way the rows of a facing run by its switch.
fn rows_of(request: &SectionRequest) -> FaceRows {
    match switched(request, ONE_WAY) {
        Lit::On => FaceRows::OneWay(Direction::Climb),
        Lit::Off => FaceRows::BothWays,
    }
}

/// THE OTHER PARTS OF `setup` A FACING DOWN TO THE CURVES `taken` GOES OVER TOO: each with the same level under it, its
/// copy as the view draws it; one not drawn yet is passed over.
fn faced(read: ChainRead<'_>, setup: SetupId, taken: &TakenOn) -> Vec<TakenOn> {
    let others = others_at(read, LevelIn { setup, on: taken, taken: &[taken.curves.part] });
    let under = |part| TakenOn { curves: taken.curves.clone(), part: Some(part), walls_down: None };
    others.into_iter().map(under).collect()
}

/// A level in a setup: that of the curves `on`, and the parts taken with them.
#[derive(Clone, Copy)]
struct LevelIn<'a> {
    setup: SetupId,
    on: &'a TakenOn,
    taken: &'a [PartCopyId],
}

/// THE OTHER PARTS OF THE SETUP, those taken left out, each with the level `at` under it, its copy as the view draws
/// it; one not drawn yet is passed over.
fn others_at(read: ChainRead<'_>, at: LevelIn<'_>) -> Vec<PartUnder> {
    let LevelIn { setup, on, taken } = at;
    let Some(own) = read.section.part(on.curves.part) else { return Vec::new() };
    let level = on.curves.plane.moved(own.placed);
    let parts = read.section.setup(setup).map(|setup| setup.parts.clone()).unwrap_or_default();
    let others = parts.into_iter().filter(|id| !taken.contains(id));
    let under = others.filter_map(|id| {
        let part = read.section.part(id)?;
        let CopyIndexed { drawn, index } = copy_indexed(PartEntry { id, part }, read).ok()?;
        Some(PartUnder { drawn, index, plane: level.moved(part.placed.inverse()), placed: part.placed })
    });
    under.collect()
}

/// The length typed in the field `field` of a cut; `None` for one not typed.
pub(crate) fn length_typed(request: &SectionRequest, field: &str) -> Result<Option<Length>, Refusal> {
    Ok(typed(request, field, &CutSaid::NotNumber)?.map(Length::mm))
}

/// How the switch `key` of a cut stands; off for a cut that has none.
pub(crate) fn switched(request: &SectionRequest, key: &str) -> Lit {
    request.switches.iter().find(|switch| switch.key.as_str() == key).map_or(Lit::Off, |switch| switch.is)
}

/// A depth typed in a setup.
#[derive(Clone, Copy)]
struct DepthIn {
    setup: SetupId,
    depth: Length,
}

/// The bottoms of a pocket over several takings, asked for: `depth` under the top of the stock, or those offered.
#[derive(Clone, Copy)]
struct BottomsAsk<'a> {
    taken: &'a [TakenOn],
    depth: Option<Length>,
}

/// How a taking of a pocket stands in its setup: the level of its curves, and its bottom over them.
struct DownAt {
    chain: f64,
    offset: Length,
}

/// THE BOTTOM OF EACH TAKING OF A POCKET over its own curves: at the depth asked under the top of the stock, or
/// halfway through its own sheet and at the foot of its own window. None where the curves of all lie at one level and
/// go down alike, and for another cut: the one bottom of its heights is over them all.
fn bottoms_each(section: &CamSection, cut: CutIn, ask: BottomsAsk<'_>) -> Vec<Length> {
    if cut.sort != CutSort::Pocket {
        return Vec::new();
    }
    let down = |one: &TakenOn| {
        let refs = section.height_refs(cut.setup, &one.curves).ok()?;
        let offered = || {
            let to = sheet_bottom(section, cut, &one.curves).or(one.walls_down.map(|down| -down.mm));
            Length::mm(to.unwrap_or(0.0))
        };
        let offset = ask.depth.map_or_else(offered, |depth| refs.at_depth(depth).offset);
        let chain = refs.level(HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) });
        Some(DownAt { chain, offset })
    };
    let downs: Vec<DownAt> = ask.taken.iter().filter_map(down).collect();
    let near = |one: f64, other: f64| (one - other).abs() <= tol::SAME_POINT.mm;
    let alike = downs.first().is_none_or(|first| {
        downs.iter().all(|one| near(one.chain, first.chain) && near(one.offset.mm, first.offset.mm))
    });
    // a taking the setup does not measure stands at no level to go down from
    if alike || downs.len() < ask.taken.len() { Vec::new() } else { downs.iter().map(|one| one.offset).collect() }
}

/// The bottom offered to a cut: of its first taking, and of each taking of a pocket that goes down unlike.
struct BottomsOffered {
    bottom: HeightAt,
    /// As [`bottoms_each`] gives them.
    each: Vec<Length>,
}

/// The bottom `cut` is offered along `taken` ([`bottom_offered`]), and that of each taking where they are unlike.
fn bottoms_offered(section: &CamSection, cut: CutIn, taken: &[TakenOn]) -> BottomsOffered {
    let each = bottoms_each(section, cut, BottomsAsk { taken, depth: None });
    let on_chain = |offset: &Length| HeightAt { from: HeightFrom::Chain, offset: *offset };
    let bottom = each.first().map_or_else(|| bottom_offered(section, cut, taken), on_chain);
    BottomsOffered { bottom, each }
}

/// The operation `kind`, a pocket going down to the bottom of each of its takings in `each`.
fn down_each(kind: OperationKind, each: Vec<Length>) -> OperationKind {
    let OperationKind::Pocket(record) = kind else { return kind };
    OperationKind::Pocket(PocketRecord { bottoms: each, ..record })
}

/// The bottom `at` under the top of the stock of its setup, kept against the curves: the first of a contour, all its
/// curves at one level.
fn bottom_at(taken: &[TakenOn], section: &CamSection, at: DepthIn) -> Result<HeightAt, Refusal> {
    let first = taken.first().ok_or_else(|| told(&CamRefusal::NoChain))?;
    let refs = section.height_refs(at.setup, &first.curves).map_err(|refusal| told(&refusal))?;
    Ok(refs.at_depth(at.depth))
}

/// Who gave the bottom of a cut whose depth is `typed`: the person where one is.
pub(crate) fn given_by(typed: Option<Length>) -> GivenBy {
    match typed {
        Some(_) => GivenBy::Typed,
        None => GivenBy::Offered,
    }
}

/// The bottom at the curves themselves.
pub(crate) const AT_THE_CURVES: HeightAt = HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) };

/// New curves of a cut that was made along others: the setup it is cut in, its cutter, the curves.
#[derive(Clone, Copy)]
pub(crate) struct CutAgain<'a> {
    pub(crate) setup: SetupId,
    pub(crate) tool: &'a CamTool,
    pub(crate) taken: &'a [TakenOn],
}

/// THE BOTTOM OF `kind` OFFERED ANEW along the curves `again` where the program offered the one it has
/// ([`bottom_offered`], [`OperationKind::offer_bottom`]): a contour through a sheet of 6 mm goes through one of 10 mm
/// too, a pocket of a recess goes to the floor of another; a cut over a surface goes to the foot of its parts
/// ([`crate::surfaces::foot_again`]). A bottom typed stays, and so does an operation that is no such cut.
pub(crate) fn bottom_again(kind: &mut OperationKind, section: &CamSection, again: CutAgain<'_>) {
    let CutAgain { setup, tool, taken } = again;
    match CutSort::of(OperationSort::of(kind)) {
        Some(sort) => {
            let offered = bottoms_offered(section, CutIn { setup, sort, half: tool.radius() }, taken);
            kind.offer_bottom(offered.bottom);
            if let OperationKind::Pocket(pocket) = kind
                && pocket.heights.bottom_by == GivenBy::Offered
            {
                pocket.bottoms = offered.each;
            }
        }
        None => crate::surfaces::foot_again(kind, section, setup),
    }
}

/// A cut of a sort in a setup.
#[derive(Clone, Copy)]
struct CutIn {
    /// The setup.
    setup: SetupId,
    /// The sort.
    sort: CutSort,
    /// Half the diameter of the cutter.
    half: Length,
}

/// THE BOTTOM OFFERED TO A CUT along `curves`: the curves themselves, as they lie on the part at the depth they were
/// drawn for; on a sheet, whose curves lie on a face of it, a contour goes through it to its far side, a pocket and a
/// slot to the middle of it, a facing to its near side - a contour by the deepest of several sheets; along the rim of
/// a window, to the foot of its walls, the shallowest of several, a face among them being its own level. A facing goes
/// down to the curves whatever falls away from them, a slot half the cutter under them. The takings of a pocket that
/// go down unlike have a bottom each ([`bottoms_each`]).
fn bottom_offered(section: &CamSection, cut: CutIn, taken: &[TakenOn]) -> HeightAt {
    // each of flat areas is its own level
    if cut.sort == CutSort::Flats {
        return AT_THE_CURVES;
    }
    let bottoms = taken.iter().filter_map(|one| sheet_bottom(section, cut, &one.curves));
    let window = || {
        let downs = taken.iter().map(|one| one.walls_down.map_or(0.0, |down| -down.mm));
        match cut.sort {
            CutSort::Contour | CutSort::Pocket => downs.reduce(f64::max),
            CutSort::Face | CutSort::Flats => None,
            CutSort::Slot => Some(-cut.half.mm),
        }
    };
    let of_sheets = match cut.sort {
        CutSort::Contour | CutSort::Flats | CutSort::Face | CutSort::Slot => bottoms.reduce(f64::min),
        CutSort::Pocket => bottoms.reduce(f64::max),
    };
    let offset = of_sheets.or_else(window).unwrap_or(0.0);
    HeightAt { from: HeightFrom::Chain, offset: Length::mm(offset) }
}

/// How high over `curves` the bottom offered to `cut` stands in the sheet they lie on ([`bottom_offered`]); `None` for
/// curves of a body.
fn sheet_bottom(section: &CamSection, cut: CutIn, curves: &CurvesTaken) -> Option<f64> {
    section.part(curves.part).filter(|part| part.source.shape.sheet().is_some())?;
    let Sides { near, far } = part_sides(section, cut.setup, curves)?;
    Some(match cut.sort {
        CutSort::Contour => far,
        CutSort::Pocket | CutSort::Slot => f64::midpoint(near, far),
        CutSort::Face | CutSort::Flats => near,
    })
}

/// How high the upper and the under side of a part stand over curves in a setup, below zero under them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sides {
    /// The side the spindle meets first.
    pub(crate) near: f64,
    /// The side on the table.
    pub(crate) far: f64,
}

/// THE SIDES OF THE PART `curves` LIE ON, over them in `setup`; `None` for a part not measured.
pub(crate) fn part_sides(section: &CamSection, setup: SetupId, curves: &CurvesTaken) -> Option<Sides> {
    let levels = section.part_levels(setup, curves.part).ok()?;
    let refs = section.height_refs(setup, curves).ok()?;
    let chain = refs.level(HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) });
    Some(Sides { near: levels.top - chain, far: levels.bottom - chain })
}

/// HOW HIGH THE PART STANDS OVER THE CURVES `taken` where a cut of `sort` and `band` goes into it
/// ([`crate::swept::PartUnder::highest`]), the highest over its regions: a pocket inside them and off their holes, a
/// contour beside their outlines and, on the other side, beside their holes. `None` for a slot, meant to go into it,
/// and for curves of a sketch.
fn part_at(taken: &TakenOn, sort: CutSort, band: Band) -> Option<Length> {
    let Band { side, from, cutter, off, bottom } = band;
    let part = taken.part.as_ref()?;
    let over = |chain, swept| part.highest(&CutOver { chain, swept, from, cutter, off, bottom });
    let regions = taken.curves.regions().ok()?;
    let mut standing: Vec<Length> = Vec::new();
    for region in &regions {
        match sort {
            CutSort::Pocket => standing.extend(over(&region.outer, Swept::Within(&region.holes))),
            CutSort::Face => standing.extend(over(&region.outer, Swept::Over)),
            // a slot goes into what it is drawn on, flat areas keep off what stands over them
            CutSort::Slot | CutSort::Flats => {}
            CutSort::Contour => {
                standing.extend(over(&region.outer, Swept::Beside(side)));
                standing.extend(region.holes.iter().filter_map(|hole| over(hole, Swept::Beside(side.of_hole()))));
            }
        }
    }
    standing.into_iter().max_by(|one, other| one.mm.total_cmp(&other.mm))
}

/// How a cut is run along its chains: the side of a contour, the side of the parts its setup cuts from, the
/// cutter, how far off the walls it goes, and how high the bottom stands over the chain.
#[derive(Clone, Copy)]
struct Band {
    side: ContourSide,
    from: SetupSide,
    cutter: CutterSwept,
    off: OffWalls,
    bottom: Length,
}

/// The sorts of operation cut along a chain by an end mill: one tool each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CutSort {
    /// A 2D contour.
    Contour,
    /// A 2D pocket.
    Pocket,
    /// Flat areas.
    Flats,
    /// A facing.
    Face,
    /// A slot along curves.
    Slot,
}

impl CutSort {
    /// The sort of cut an operation of `sort` is; `None` for one cut otherwise.
    fn of(sort: OperationSort) -> Option<CutSort> {
        match sort {
            OperationSort::Contour => Some(CutSort::Contour),
            OperationSort::Pocket => Some(CutSort::Pocket),
            OperationSort::Flats => Some(CutSort::Flats),
            OperationSort::Face => Some(CutSort::Face),
            OperationSort::Slot => Some(CutSort::Slot),
            OperationSort::Drill
            | OperationSort::Engrave
            | OperationSort::VCarve
            | OperationSort::Chamfer
            | OperationSort::Bore
            | OperationSort::Thread
            | OperationSort::Surface(_) => None,
        }
    }

    /// The sort of the operation it makes.
    pub(crate) fn operation(self) -> OperationSort {
        match self {
            CutSort::Contour => OperationSort::Contour,
            CutSort::Pocket => OperationSort::Pocket,
            CutSort::Flats => OperationSort::Flats,
            CutSort::Face => OperationSort::Face,
            CutSort::Slot => OperationSort::Slot,
        }
    }

    /// The job it asks of its cutter: a wall run along, or a floor cleared
    /// ([`qymcad_cam::OperationKind::cutter_use`]).
    pub(crate) fn job(self) -> CutterUse {
        match self {
            CutSort::Contour | CutSort::Slot => CutterUse::Wall,
            CutSort::Pocket | CutSort::Flats => CutterUse::Floor,
            CutSort::Face => CutterUse::Top,
        }
    }

    /// The stepover a fresh cut of it by `tool` takes; `None` for one that has none.
    pub(crate) fn usual_stepover(self, tool: &CamTool) -> Option<Length> {
        match self {
            CutSort::Slot => None,
            CutSort::Contour => Some(crate::aside_fields::usual_stepover(tool)),
            CutSort::Pocket | CutSort::Flats => Some(PocketRecord::usual_stepover(tool)),
            CutSort::Face => Some(FaceRecord::usual_stepover(tool)),
        }
    }

    /// What it asks of its curves, as `request` has it.
    fn asks(self, request: &SectionRequest) -> Result<CurvesAsk, Refusal> {
        let ask = CurvesAsk::of(self.operation()).ok_or_else(|| told(&CamRefusal::NoChain))?;
        Ok(match self {
            CutSort::Pocket => CurvesAsk { windows: crate::wall_fields::windows_asked(request), ..ask },
            CutSort::Contour | CutSort::Flats | CutSort::Face | CutSort::Slot => ask,
        })
    }
}
