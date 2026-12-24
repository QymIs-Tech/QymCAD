//! A drilling of the Machining's section as a request names it: the holes picked on a copy - the wall of a hole or the
//! circle of its rim - the drill's diameter, the peck, the pause and the width at the top in their fields, the cycle
//! and the bottom chosen. The one job
//! owned here: a request on a drilling read into the operation it asks ([`qymcad_cam::DrillRecord`]) and the setup it
//! is drilled in - the one reading the operation of the section and the preview of the tool make.

use qymcad_cam::{
    CamTool, DeepHole, Diameters, DrillBottom, DrillCycleKind, DrillRecord, HoleEndKept, HoleMouthKept, HoleTaken,
    HolesFrom, HolesTaken, OperationKind, PartCopyId, SetupId,
};
use qymcad_curve2::thread::ThreadSide;
use qymcad_doc::{AnyId, NameId, Refusal, TopoKind};
use qymcad_kernel_port::Drawn;
use qymcad_math::{Length, Unit3};
use qymcad_ops::{
    BodyDrawn, HoleEnd, HoleGroup, HoleMouth, HoleStep, HolesAsk, HolesFound, RoundHole, holes_along, line_named,
    rods_along,
};
use qymcad_phrase::{Key, Phrase, Said, Tone, key};
use qymcad_pick::{PickScope, SketchKind, WantKind, Wants};
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    Need, Reset, RowKind, SectionRequest, Shown, SlotKey, SlotPut, SlotSpec, SlotValue, Takes, TakesBefore,
};

use crate::card_fields::{Choosable, Offered};
use crate::chain::{ChainRead, PickedCopy, of_free_form, picked_copy};
use crate::cuts::{CutSaid, OperationAsked};
use crate::helicals::THREAD_SIDE;
use crate::kept::OwnSection;
use crate::laid::{copy_item, part_of_copy};
use crate::named::{operation_named, picks_in};
use crate::op_choice::OpChoice;
use crate::section::{told, typed};
use crate::sketch_holes::{SpotsAsk, spot_holes};
use crate::taken::{CurvesSaid, record};

/// The slot the holes are put in.
pub(crate) const HOLES: &str = "holes";
/// The slot the copy whose holes are found is put in.
pub(crate) const COPY: &str = "copy";
/// The field of the drill's diameter.
pub(crate) const DRILL_DIAMETER: &str = "drill-diameter";
/// The field of the peck.
pub(crate) const PECK: &str = "peck";
/// The field of the pause at the bottom, seconds.
pub(crate) const DWELL: &str = "dwell";
/// The field of the width a cone stands at the top of a hole.
pub(crate) const ACROSS: &str = "across";
/// The field of the depth a drilling goes to under the mouth of each hole.
pub(crate) const DEPTH: &str = "depth";
/// The cycles a drilling is chosen from on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CycleChoice {
    /// The one the cutter and the depth of the holes ask ([`DrillCycleKind::by_tool`]).
    ByTool,
    /// In one stroke.
    Drill,
    /// In one stroke with a pause at the bottom.
    Dwell,
    /// In pecks out to the retract plane.
    Peck,
    /// In pecks backing off a little.
    ChipBreak,
    /// Tapped.
    Tap,
    /// Reamed, fed out.
    Ream,
    /// Reamed with a pause at the bottom, fed out.
    ReamDwell,
}

impl CycleChoice {
    /// The choice of the cycle `cycle` of a record.
    pub(crate) fn of(cycle: DrillCycleKind) -> CycleChoice {
        match cycle {
            DrillCycleKind::Drill => CycleChoice::Drill,
            DrillCycleKind::Dwell { .. } => CycleChoice::Dwell,
            DrillCycleKind::Peck { .. } => CycleChoice::Peck,
            DrillCycleKind::ChipBreak { .. } => CycleChoice::ChipBreak,
            DrillCycleKind::Tap => CycleChoice::Tap,
            DrillCycleKind::Ream => CycleChoice::Ream,
            DrillCycleKind::ReamDwell { .. } => CycleChoice::ReamDwell,
        }
    }
}

/// THE CYCLE OF A DRILLING, by its cutter and the depth of its holes until chosen.
pub(crate) const CYCLE: OpChoice<CycleChoice> = OpChoice {
    group: "cycle",
    caption: key!("cam-drill-cycle"),
    all: &[
        Offered::new(CycleChoice::ByTool, Choosable { code: "by-tool", word: key!("cam-drill-cycle-by-tool") }),
        Offered::new(CycleChoice::Drill, Choosable { code: "drill", word: key!("cam-drill-cycle-drill") }),
        Offered::new(CycleChoice::Dwell, Choosable { code: "dwell", word: key!("cam-drill-cycle-dwell") }),
        Offered::new(CycleChoice::Peck, Choosable { code: "peck", word: key!("cam-drill-cycle-peck") }),
        Offered::new(
            CycleChoice::ChipBreak,
            Choosable { code: "chip-break", word: key!("cam-drill-cycle-chip-break") },
        ),
        Offered::new(CycleChoice::Tap, Choosable { code: "tap", word: key!("cam-drill-cycle-tap") }),
        Offered::new(CycleChoice::Ream, Choosable { code: "ream", word: key!("cam-drill-cycle-ream") }),
        Offered::new(
            CycleChoice::ReamDwell,
            Choosable { code: "ream-dwell", word: key!("cam-drill-cycle-ream-dwell") },
        ),
    ],
    usual: CycleChoice::ByTool,
};

/// Where the cutter of a drilling stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BottomChoice {
    /// At the bottom of the hole, past it where the hole comes out.
    Hole,
    /// Where a cone stands as wide as typed at the top: a spot, a countersink.
    Across,
    /// The depth typed under the mouth of each hole.
    Depth,
}

/// THE BOTTOM OF A DRILLING: the bottom of its holes until a width at the top or a depth is chosen.
pub(crate) const BOTTOM: OpChoice<BottomChoice> = OpChoice {
    group: "bottom",
    caption: key!("cam-drill-bottom"),
    all: &[
        Offered::new(BottomChoice::Hole, Choosable { code: "hole", word: key!("cam-drill-bottom-hole") }),
        Offered::new(BottomChoice::Across, Choosable { code: "across", word: key!("cam-drill-bottom-across") }),
        Offered::new(BottomChoice::Depth, Choosable { code: "depth", word: key!("cam-drill-bottom-depth") }),
    ],
    usual: BottomChoice::Hole,
};

/// How far a spot stands wider than its hole on each side until another width is typed: a chamfer of 0.2 mm, which
/// takes the burr off the mouth and leads the drill in.
const SPOT_CHAMFER: Length = Length::mm(0.2);

/// THE WIDTH A CONE IS FED TO AT THE TOP of `hole` until another is typed: the top of its countersink, the hole and a
/// chamfer of [`SPOT_CHAMFER`] about it else.
pub(crate) fn fresh_across(hole: &HoleTaken) -> Length {
    match hole.mouth {
        HoleMouthKept::Countersink { across, .. } => across,
        HoleMouthKept::Plain | HoleMouthKept::UnderStep { .. } => Length::mm(hole.diameter.mm + 2.0 * SPOT_CHAMFER.mm),
    }
}

/// The pause at the bottom of a cycle that pauses until another is typed, seconds: half a second cleans the floor of a
/// hole a twist drill left.
pub(crate) const FRESH_DWELL: f64 = 0.5;

/// Why the picks of a drilling name no hole of a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HolesSaid {
    /// A thing picked is no wall or rim of a hole drilled from the top of the setup.
    NotAHole,
    /// A thing picked is no wall or rim of a rod reached from the top of the setup.
    NotARod,
    /// The copy has no hole to drill from the top of its setup.
    NoneFound,
    /// The copy is a free form ([`of_free_form`]): no round wall is told in it.
    FreeForm,
}

/// `said` of the copy `drawn`, or that the copy is a free form: another pick finds no hole in it.
fn missed_in(drawn: &Drawn, said: HolesSaid) -> HolesSaid {
    if of_free_form(drawn) { HolesSaid::FreeForm } else { said }
}

impl Said for HolesSaid {
    fn phrase(&self) -> Phrase {
        match self {
            HolesSaid::NotAHole => Phrase::new(key!("cam-holes-not-a-hole")),
            HolesSaid::NotARod => Phrase::new(key!("cam-thread-not-a-rod")),
            HolesSaid::NoneFound => Phrase::new(key!("cam-find-holes-none")),
            HolesSaid::FreeForm => Phrase::new(key!("cam-holes-free-form")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            HolesSaid::NotAHole | HolesSaid::NotARod | HolesSaid::NoneFound | HolesSaid::FreeForm => Tone::Refusal,
        }
    }
}

/// The holes picks name, before the cutter is known, with the setup they are drilled in.
pub(crate) struct HolesRead {
    /// The holes picked: a lone point of a sketch at a diameter of its own.
    pub(crate) taken: HolesTaken,
    /// The places among them of the lone points of a sketch, drilled at the diameter of the cutter.
    pub(crate) lone: Vec<usize>,
    /// The setup they are cut in.
    pub(crate) setup: SetupId,
}

impl HolesRead {
    /// THE HOLES CUT WITH EVERY LONE POINT `lone` ACROSS ([`crate::sketch_holes::point_hole`]), the print of a sketch
    /// taken over them as cut - so the same places cut by the same cutter print alike.
    pub(crate) fn drilled_by(self, lone: Length) -> HolesTaken {
        let HolesRead { mut taken, lone: places, .. } = self;
        for at in places {
            if let Some(hole) = taken.holes.get_mut(at) {
                hole.diameter = lone;
            }
        }
        let print = qymcad_cam::holes_print(&taken.holes);
        match &mut taken.from {
            HolesFrom::Sketch(source) => source.print = print,
            HolesFrom::Copy { .. } => {}
        }
        taken
    }
}

/// THE HOLES `request` NAMES: walls or rims of holes of a copy ([`copy_read`]), or points and circles of a sketch
/// ([`crate::sketch_holes::spot_holes`]), in the setup chosen.
///
/// # Errors
///
/// Picks of a copy beside picks of a sketch; the refusal of the reading of either.
pub(crate) fn holes_read(request: &SectionRequest, read: ChainRead<'_>) -> Result<HolesRead, Refusal> {
    let picks = picks_in(request, HOLES);
    let records: Vec<AnyId> = picks.iter().filter_map(record).collect();
    if records.is_empty() {
        let CopyRead { taken, setup, .. } = copy_read(request, read)?;
        return Ok(HolesRead { taken, lone: Vec::new(), setup });
    }
    if records.len() != picks.len() {
        return Err(told(&CurvesSaid::Mixed));
    }
    let kept: Vec<PartCopyId> = operation_named(request, read.section).map(|op| op.kind.parts()).unwrap_or_default();
    let setup = crate::op_setup::asked(request, read.section)?.of_plan(read.section, None);
    let ask = SpotsAsk { picks: &records, setup, kept: &kept };
    spot_holes(ask, |part| crate::op_setup::of_parts(request, read.section, &[part.id]), read)
}

/// THE REQUEST `request` SPLIT BY THE COPIES ITS HOLES LIE ON: a request to a copy, each holding the picks of the holes
/// on that copy and the rest of `request` as it is, in the order the copies were first picked
/// ([`crate::chain::copies_picked`]); `request` alone where its holes lie on one copy, or are not all picks of copies
/// (points of a sketch), which its own reading judges.
pub(crate) fn by_copy(request: &SectionRequest, own: &OwnSection) -> Vec<SectionRequest> {
    let Ok(copies) = crate::chain::copies_picked(&picks_in(request, HOLES), own) else { return vec![request.clone()] };
    if copies.len() < 2 {
        return vec![request.clone()];
    }
    copies
        .iter()
        .map(|copy| {
            let on = |put: &&SlotPut| {
                put.slot.as_str() != HOLES || crate::setups::picked_copy(&put.value, own) == Some(copy.part)
            };
            SectionRequest { picks: request.picks.iter().filter(on).cloned().collect(), ..request.clone() }
        })
        .collect()
}

/// The holes picks name on a copy, with every hole of the copy found and the setup they are drilled in.
pub(crate) struct CopyRead {
    /// The holes picked.
    pub(crate) taken: HolesTaken,
    /// Every hole of the copy.
    pub(crate) found: HolesFound,
    /// The setup they are cut in.
    setup: SetupId,
}

/// THE HOLES `request` NAMES on a copy, drilled from the top of their setup: every hole of the copy along the way down
/// the Z of the setup carried into the copy ([`holes_along`]) whose wall, or a circle of whose rim, is picked, in the
/// order found; with every hole of the copy and that setup ([`crate::op_setup::of_parts`]). For a thread on a rod the
/// rods of the copy stand for its holes ([`rods_along`]).
///
/// # Errors
///
/// A pick of no copy or of two, the copy not drawn, no setup of it, a pick of no such hole.
pub(crate) fn copy_read(request: &SectionRequest, read: ChainRead<'_>) -> Result<CopyRead, Refusal> {
    let copy = picked_copy(&picks_in(request, HOLES), read)?;
    let CopyHoles { found, down, setup } = copy_holes(&copy, request, read)?;
    let PickedCopy { picked, imported, drawn, .. } = copy;
    let missed = match THREAD_SIDE.asked(request) {
        ThreadSide::Internal => missed_in(&drawn, HolesSaid::NotAHole),
        ThreadSide::External => HolesSaid::NotARod,
    };
    // a copy picked whole names no hole
    if picked.faces.is_empty() && picked.edges.is_empty() {
        return Err(told(&missed));
    }
    let rim_faces = |edge: &NameId| line_named(&drawn.lines, *edge).map(|line| line.faces.clone());
    let mut faces: Vec<NameId> = picked.faces.clone();
    for edge in &picked.edges {
        faces.extend(rim_faces(edge).unwrap_or_default());
    }
    // every face picked is the wall of a hole found, every edge a rim of one
    let walls = |face: &NameId| found.holes.iter().any(|hole| hole.faces.contains(face));
    let rims = |edge: &NameId| rim_faces(edge).is_some_and(|faces| faces.iter().any(walls));
    if !picked.faces.iter().all(walls) || !picked.edges.iter().all(rims) {
        return Err(told(&missed));
    }
    let holes = found.holes.iter().filter(|hole| hole.faces.iter().any(|face| faces.contains(face)));
    let taken = HolesTaken {
        part: picked.part,
        holes: holes.map(|hole| taken(hole, down)).collect(),
        from: HolesFrom::Copy { imports: imported.imports },
    };
    Ok(CopyRead { taken, found, setup })
}

/// The holes of a copy drilled from the top of a setup of it, the way down in the frame of the copy, and that setup.
struct CopyHoles {
    found: HolesFound,
    down: Unit3,
    setup: SetupId,
}

/// The holes of the copy picked along the way down the Z of the setup carried into the copy ([`holes_along`]): the
/// setup the operation `request` asks goes into ([`crate::op_setup::of_parts`]), turned by its side.
fn copy_holes(copy: &PickedCopy<'_>, request: &SectionRequest, read: ChainRead<'_>) -> Result<CopyHoles, Refusal> {
    let setup = crate::op_setup::of_parts(request, read.section, &[copy.picked.part])?;
    let CopyHoles { found, down, setup } = holes_found(copy, setup, read);
    let found = match THREAD_SIDE.asked(request) {
        ThreadSide::Internal => found,
        ThreadSide::External => rods_along(along_of(copy, down)),
    };
    Ok(CopyHoles { found, down, setup })
}

/// The holes of the copy `copy` along the way down the Z of the setup `setup` carried into the copy, turned by its
/// side.
fn holes_found(copy: &PickedCopy<'_>, setup: SetupId, read: ChainRead<'_>) -> CopyHoles {
    let side = read.section.side_of(setup);
    let down = crate::laid::up_in_copy(copy.imported.placed, side).reversed();
    CopyHoles { found: holes_along(along_of(copy, down)), down, setup }
}

/// The copy `copy` as its holes and its rods along `down` are looked for in it.
fn along_of<'a>(copy: &'a PickedCopy<'_>, down: Unit3) -> HolesAsk<'a> {
    let body = BodyDrawn { built: &copy.drawn.built, lines: &copy.drawn.lines };
    HolesAsk { body, kinds: &copy.drawn.faces, down }
}

/// THE HOLES OR THE RODS `was` HOLDS, TAKEN AGAIN on the copy of its part as it stands for the setup `setup`: every one
/// a wall of `walls` belongs to - the walls of `was` carried onto that copy ([`crate::carry::walls_carried`]).
///
/// # Errors
///
/// The copy not drawn, or none of the walls a hole of it.
pub(crate) fn holes_on(
    walls: Vec<NameId>,
    was: &HolesTaken,
    setup: SetupId,
    read: ChainRead<'_>,
) -> Result<HolesTaken, Refusal> {
    let copy =
        crate::chain::drawn_copy(crate::chain::CopyPicked { part: was.part, faces: walls, edges: Vec::new() }, read)?;
    let CopyHoles { found, down, .. } = holes_found(&copy, setup, read);
    // the walls are those of what was taken, so a rod among them is one of the rods of a thread
    let rods = rods_along(along_of(&copy, down));
    let holes: Vec<HoleTaken> = found
        .holes
        .iter()
        .chain(&rods.holes)
        .filter(|hole| hole.faces.iter().any(|face| copy.picked.faces.contains(face)))
        .map(|hole| taken(hole, down))
        .collect();
    if holes.is_empty() {
        return Err(told(&missed_in(&copy.drawn, HolesSaid::NotAHole)));
    }
    Ok(HolesTaken { part: was.part, holes, from: HolesFrom::Copy { imports: copy.imported.imports } })
}

/// The holes of `found` of the diameter `across` ([`Diameters::same`]).
pub(crate) fn across_of(found: &HolesFound, across: Length) -> impl Iterator<Item = &RoundHole> {
    found.holes.iter().filter(move |hole| Diameters { one: hole.diameter, other: across }.same())
}

/// EVERY HOLE OF THE DIAMETER `across` OF THE COPY OF THE PART `part`, drilled from the top of the setup `setup`: what
/// a step of a template of the holes of one diameter takes on the part it is laid on.
///
/// # Errors
///
/// The copy not drawn; no hole of it of that diameter.
pub(crate) fn holes_across(
    part: PartCopyId,
    across: Length,
    setup: SetupId,
    read: ChainRead<'_>,
) -> Result<HolesTaken, Refusal> {
    let copy = crate::chain::drawn_copy(crate::chain::CopyPicked { part, faces: Vec::new(), edges: Vec::new() }, read)?;
    let CopyHoles { found, down, .. } = holes_found(&copy, setup, read);
    let holes: Vec<HoleTaken> = across_of(&found, across).map(|hole| taken(hole, down)).collect();
    if holes.is_empty() {
        return Err(told(&missed_in(&copy.drawn, HolesSaid::NotAHole)));
    }
    Ok(HolesTaken { part, holes, from: HolesFrom::Copy { imports: copy.imported.imports } })
}

/// THE SLOT OF THE HOLES of a drilling, a boring and a thread milling, asking `ask`: the wall of a hole of a copy or a
/// circle of its rim, or a point, a circle or the row of a sketch; what was selected before the command is taken at
/// once.
pub(crate) fn holes_slot(holes: &SlotKey, ask: Key) -> SlotSpec {
    SlotSpec {
        key: holes.clone(),
        ask: builtin(ask),
        readout: builtin(key!("opt-selected-n")),
        wants: Wants {
            kinds: vec![
                WantKind::Face,
                WantKind::Edge,
                WantKind::Laid,
                WantKind::Sketch(SketchKind::Point),
                WantKind::Sketch(SketchKind::Curve),
            ],
            scope: PickScope::AnyVisible,
        },
        // a sketch selected by its row: every lone point and circle of it
        rows: vec![RowKind::Sketch],
        takes: Takes::Many { max: None },
        need: Need::Required,
        before: TakesBefore::FromSelection,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
    }
}

/// THE WALLS OF `holes` AS PICKS on their copy, or what was picked of their sketch: what the tool reopened on an
/// operation of holes shows picked.
pub(crate) fn walls_of(own: &OwnSection, holes: &HolesTaken) -> Vec<SlotValue> {
    if let Some(source) = holes.sketch() {
        return crate::taken::sketch_picks(&source.picks);
    }
    let copy = copy_item(own, holes.part);
    holes
        .holes
        .iter()
        .flat_map(|hole| hole.faces.iter())
        .map(|face| part_of_copy(copy, TopoKind::Face, *face))
        .collect()
}

/// The hole `hole` found as a drilling keeps it.
fn taken(hole: &RoundHole, down: Unit3) -> HoleTaken {
    HoleTaken {
        faces: hole.faces.clone(),
        top: hole.top,
        down,
        diameter: hole.diameter,
        depth: hole.depth,
        end: match hole.end {
            HoleEnd::Through => HoleEndKept::Through,
            HoleEnd::Flat => HoleEndKept::Flat,
            HoleEnd::Tip { length } => HoleEndKept::Tip { length },
        },
        mouth: match hole.mouth {
            HoleMouth::Plain => HoleMouthKept::Plain,
            HoleMouth::Countersink { across, angle, rise } => HoleMouthKept::Countersink { across, angle, rise },
            HoleMouth::UnderStep { across } => HoleMouthKept::UnderStep { across },
        },
    }
}

/// THE DRILLING `request` ASKS: the holes its picks name ([`holes_read`]), a lone point of a sketch the hole the cutter
/// is meant for, drilled in the setup chosen; the cutter chosen or the drill of the diameter typed (the holes' own
/// untyped), the cycle chosen on the bar with its peck (a diameter untyped) or its pause (half a second untyped), the
/// bottom chosen with its width at the top ([`fresh_across`] untyped); the rest the defaults of a fresh drilling.
///
/// # Errors
///
/// The picks name no hole of a copy, its part is in no setup, a value is a formula over names.
pub(crate) fn drill_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<OperationAsked, Refusal> {
    let holes = holes_read(request, read)?;
    let setup = holes.setup;
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let fresh = CamTool::fresh_drill_of(&holes.taken).ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => fresh.typed(number(DRILL_DIAMETER)?.map(Length::mm)),
    };
    let cutter = tool.hole_cutter().map_err(|refused| told(&refused))?;
    // a lone point of a sketch is the hole the cutter is meant for
    let holes = holes.drilled_by(crate::sketch_holes::point_hole(&tool));
    let mut record = DrillRecord::of(holes).ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let step = number(PECK)?.map_or(tool.diameter(), Length::mm);
    let deep = DeepHole { depth: record.holes.deepest(), cutter };
    let pause = || number(DWELL).map(|typed| typed.unwrap_or(FRESH_DWELL));
    // by the cutter and the depth where no cycle is chosen, as the bar offers it
    record.cycle = match CYCLE.asked(request) {
        CycleChoice::ByTool => DrillCycleKind::by_tool(deep),
        CycleChoice::Drill => DrillCycleKind::Drill,
        CycleChoice::Dwell => DrillCycleKind::Dwell { seconds: pause()? },
        CycleChoice::Peck => DrillCycleKind::Peck { step },
        CycleChoice::ChipBreak => DrillCycleKind::ChipBreak { step },
        CycleChoice::Tap => DrillCycleKind::Tap,
        CycleChoice::Ream => DrillCycleKind::Ream,
        CycleChoice::ReamDwell => DrillCycleKind::ReamDwell { seconds: pause()? },
    };
    match BOTTOM.asked(request) {
        BottomChoice::Hole => {}
        BottomChoice::Across => {
            let first = record.holes.holes.first().ok_or_else(|| told(&HolesSaid::NotAHole))?;
            let across = number(ACROSS)?.map_or_else(|| fresh_across(first), Length::mm);
            record.heights.bottom = DrillBottom::AcrossMouth { across };
        }
        BottomChoice::Depth => {
            let depth = number(DEPTH)?.map_or_else(|| record.holes.deepest(), Length::mm);
            record.heights.bottom = DrillBottom::Depth { depth };
        }
    }
    Ok(OperationAsked {
        setup,
        tool,
        kind: OperationKind::Drill(record),
        coolant: crate::op_coolant::COOLANT.asked(request),
        turn: crate::op_spindle::SPINDLE_TURN.asked(request),
        zero: qymcad_cam::OpZero::AsSetup,
        part_at: None,
        beside: Vec::new(),
        neighbours: Vec::new(),
        bottom: None,
        said: Vec::new(),
    })
}

/// The drillings of every hole of a copy, as a request asks them: one to a diameter, in one setup.
#[derive(Clone, Debug)]
pub(crate) struct FoundAsked {
    /// A drilling to a diameter, the narrowest first, each followed by the countersinking of its countersunk holes;
    /// each says first what it makes ([`FoundSaid::Group`]).
    pub(crate) drillings: Vec<OperationAsked>,
    /// How many round holes of the copy are left out: tilted, opening below, of an end no drill leaves.
    pub(crate) left: usize,
}

impl FoundAsked {
    /// The operations the drillings found are, before they are made: unnamed, in their setup, each with its drill.
    pub(crate) fn operations(&self) -> Vec<qymcad_cam::OperationDraft> {
        self.drillings.iter().map(OperationAsked::operation).collect()
    }

    /// The operations found as the rows of the plan they are added as.
    pub(crate) fn rows(&self) -> Vec<qymcad_cam::RowDraft> {
        self.operations().into_iter().map(qymcad_cam::RowDraft::from).collect()
    }
}

/// One drilling found, before it is rated: its cutter, its record and what it is said as.
struct FoundOne {
    tool: CamTool,
    record: DrillRecord,
    said: FoundSaid,
}

/// THE DRILLINGS OF THE HOLES OF THE COPY `request` PICKS: every hole of it drilled from the top of its setup
/// ([`holes_along`]), grouped by diameter, a fresh drilling of each group - by a counterbore where the group is the
/// flat step a narrower hole opens under, by a drill else - and after it the countersinking of its countersunk holes to
/// the top of their cones, in the setup chosen.
///
/// # Errors
///
/// A pick of no copy or of two, the copy not drawn, its part in no setup, no hole to drill from the top.
pub(crate) fn found_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<FoundAsked, Refusal> {
    let copy = picked_copy(&picks_in(request, COPY), read)?;
    let CopyHoles { found, down, setup } = copy_holes(&copy, request, read)?;
    let mut ones: Vec<FoundOne> = found
        .by_diameter()
        .iter()
        .flat_map(|group| of_group(group, DrilledIn { found: &found, down, copy: &copy }))
        .collect();
    if ones.is_empty() {
        return Err(told(&missed_in(&copy.drawn, HolesSaid::NoneFound)));
    }
    // a counterbore first: the narrow hole under it is then drilled from its floor, the depth its drill is checked for
    ones.sort_by_key(|one| match one.said {
        FoundSaid::Group { kind: FoundKind::Counterbore, .. } => 0,
        FoundSaid::Group { kind: FoundKind::Drill | FoundKind::Countersink, .. } | FoundSaid::Left { .. } => 1,
    });
    let coolant = crate::op_coolant::COOLANT.asked(request);
    let turn = crate::op_spindle::SPINDLE_TURN.asked(request);
    let drillings = ones
        .into_iter()
        .map(|FoundOne { tool, record, said }| {
            let drilling = OperationAsked {
                setup,
                tool,
                kind: OperationKind::Drill(record),
                coolant,
                turn,
                zero: qymcad_cam::OpZero::AsSetup,
                part_at: None,
                beside: Vec::new(),
                neighbours: Vec::new(),
                bottom: None,
                said: vec![qymcad_notice::Notice::of(&said)],
            };
            crate::op_heights::raised(crate::op_rates::rated(drilling, request, read)?, request)
        })
        .collect::<Result<_, Refusal>>()?;
    Ok(FoundAsked { drillings, left: found.left.len() })
}

/// Where a group of holes is drilled: the holes found on the copy, down which way, the copy.
#[derive(Clone, Copy)]
struct DrilledIn<'a> {
    found: &'a HolesFound,
    down: Unit3,
    copy: &'a PickedCopy<'a>,
}

/// The drilling of the holes of `group` - by a counterbore where every one is the flat step a narrower hole opens
/// under, by a drill else - and after it the countersinking of its countersunk holes to the top of their cones.
fn of_group(group: &HoleGroup, on: DrilledIn<'_>) -> Vec<FoundOne> {
    let DrilledIn { found, down, copy } = on;
    let of = |holes: Vec<HoleTaken>| HolesTaken {
        part: copy.picked.part,
        holes,
        from: HolesFrom::Copy { imports: copy.imported.imports },
    };
    let round: Vec<&RoundHole> = group.holes.iter().filter_map(|place| found.holes.get(*place)).collect();
    let stepped = round.iter().all(|hole| hole.step == HoleStep::OverNarrower);
    let holes: Vec<HoleTaken> = round.into_iter().map(|hole| taken(hole, down)).collect();
    let kind = if stepped { FoundKind::Counterbore } else { FoundKind::Drill };
    let tool = match kind {
        FoundKind::Counterbore => CamTool::fresh_counterbore(group.diameter),
        FoundKind::Drill | FoundKind::Countersink => CamTool::fresh_drill(group.diameter),
    };
    let sunk: Vec<HoleTaken> = holes.iter().filter(|hole| !hole.mouth.plain()).cloned().collect();
    let count = holes.len();
    let drilled = fed(&tool, of(holes)).map(|record| FoundOne {
        tool,
        record,
        said: FoundSaid::Group { kind, diameter: group.diameter, count },
    });
    let sinks = countersinks(sunk).into_iter().filter_map(|sink| {
        let tool = CamTool::fresh_countersink(sink.across, sink.angle);
        let count = sink.holes.len();
        let mut record = fed(&tool, of(sink.holes))?;
        record.heights.bottom = DrillBottom::AcrossMouth { across: sink.across };
        let said = FoundSaid::Group { kind: FoundKind::Countersink, diameter: sink.across, count };
        Some(FoundOne { tool, record, said })
    });
    drilled.into_iter().chain(sinks).collect()
}

/// A fresh drilling of `holes` by `tool`, in the cycle its cutter and their depth ask; `None` for no hole or a tool
/// that goes down no hole.
fn fed(tool: &CamTool, holes: HolesTaken) -> Option<DrillRecord> {
    let cutter = tool.hole_cutter().ok()?;
    let mut record = DrillRecord::of(holes)?;
    record.cycle = DrillCycleKind::by_tool(DeepHole { depth: record.holes.deepest(), cutter });
    Some(record)
}

/// Countersunk holes of one countersink: its width at the top and its angle.
struct Countersunk {
    across: Length,
    angle: qymcad_math::Angle,
    holes: Vec<HoleTaken>,
}

/// The countersunk holes of `sunk` grouped by their countersinks: alike in the width at the top
/// ([`Diameters::same`]) and within a degree in the angle.
fn countersinks(sunk: Vec<HoleTaken>) -> Vec<Countersunk> {
    let mut groups: Vec<Countersunk> = Vec::new();
    for hole in sunk {
        let HoleMouthKept::Countersink { across, angle, .. } = hole.mouth else { continue };
        let alike = |group: &&mut Countersunk| {
            Diameters { one: group.across, other: across }.same()
                && (group.angle.to_degrees() - angle.to_degrees()).abs() <= ONE_DEGREE
        };
        match groups.iter_mut().find(alike) {
            Some(group) => group.holes.push(hole),
            None => groups.push(Countersunk { across, angle, holes: vec![hole] }),
        }
    }
    groups
}

/// How near two countersinks stand in angle to be cut by one cone, deg: the angles a mesh reads stand within a tenth
/// of a degree of the ones drawn; the cones sold step by at least 8 deg (82, 90, 100, 120).
const ONE_DEGREE: f64 = 1.0;

/// What a group of holes found is made by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FoundKind {
    /// A twist drill.
    Drill,
    /// A counterbore: the flat step a narrower hole opens under.
    Counterbore,
    /// A countersink, to the top of the cones.
    Countersink,
}

/// What the holes found on a copy are said as, while "Find holes" is in hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FoundSaid {
    /// A group of holes of one diameter, drilled by one drilling.
    Group {
        /// What makes them.
        kind: FoundKind,
        /// The diameter.
        diameter: Length,
        /// How many holes.
        count: usize,
    },
    /// Round holes left out: not drilled from the top of this setup.
    Left {
        /// How many.
        count: usize,
    },
}

impl Said for FoundSaid {
    fn phrase(&self) -> Phrase {
        match *self {
            FoundSaid::Group { kind, diameter, count } => match kind {
                FoundKind::Drill => Phrase::new(key!("cam-find-holes-group"))
                    .with("diameter", qymcad_phrase::Arg::length_digits(diameter.mm))
                    .with("count", qymcad_phrase::Arg::count(count)),
                FoundKind::Counterbore => Phrase::new(key!("cam-find-holes-counterbore"))
                    .with("diameter", qymcad_phrase::Arg::length_digits(diameter.mm))
                    .with("count", qymcad_phrase::Arg::count(count)),
                FoundKind::Countersink => Phrase::new(key!("cam-find-holes-countersink"))
                    .with("diameter", qymcad_phrase::Arg::length_digits(diameter.mm))
                    .with("count", qymcad_phrase::Arg::count(count)),
            },
            FoundSaid::Left { count } => {
                Phrase::new(key!("cam-find-holes-left")).with("count", qymcad_phrase::Arg::count(count))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FoundSaid::Group { .. } | FoundSaid::Left { .. } => Tone::Info,
        }
    }
}
