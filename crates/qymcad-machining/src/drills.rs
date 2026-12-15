//! A drilling of the Machining's section as a request names it: the holes picked on a copy - the wall of a hole or the
//! circle of its rim - the drill's diameter, the peck and the pause in their fields, the cycle chosen. The one job
//! owned here: a request on a drilling read into the operation it asks ([`qymcad_cam::DrillRecord`]) and the setup it
//! is drilled in - the one reading the operation of the section and the preview of the tool make.

use qymcad_cam::{DeepHole, DrillCycleKind, DrillRecord, HoleEndKept, HoleTaken, HolesTaken, OperationKind, SetupId};
use qymcad_doc::{ElementOf, ItemRef, NameId, Refusal, TopoKind};
use qymcad_math::{Length, Unit3, tol};
use qymcad_ops::{BodyDrawn, HoleEnd, HolesAsk, HolesFound, RoundHole, holes_along};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{SectionRequest, SlotValue};

use crate::chain::{ChainRead, PickedCopy, picked_copy};
use crate::cuts::{CutSaid, OperationAsked};
use crate::laid::copy_item;
use crate::named::picks_in;
use crate::section::{told, typed};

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
/// The group of the cycle chosen on the bar.
pub(crate) const CYCLE: &str = "cycle";

/// The cycles a drilling is chosen from on the bar, by their code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CycleChoice {
    /// The one the depth of the holes asks ([`DrillCycleKind::by_depth`]).
    ByDepth,
    /// In one stroke.
    Drill,
    /// In one stroke with a pause at the bottom.
    Dwell,
    /// In pecks out to the retract plane.
    Peck,
    /// In pecks backing off a little.
    ChipBreak,
}

impl CycleChoice {
    /// Every choice, in the order of the bar.
    pub(crate) const ALL: [CycleChoice; 5] =
        [CycleChoice::ByDepth, CycleChoice::Drill, CycleChoice::Dwell, CycleChoice::Peck, CycleChoice::ChipBreak];

    /// The code of the choice.
    pub(crate) fn code(self) -> &'static str {
        match self {
            CycleChoice::ByDepth => "by-depth",
            CycleChoice::Drill => "drill",
            CycleChoice::Dwell => "dwell",
            CycleChoice::Peck => "peck",
            CycleChoice::ChipBreak => "chip-break",
        }
    }

    /// The choice of the cycle `cycle` of a record.
    pub(crate) fn of(cycle: DrillCycleKind) -> CycleChoice {
        match cycle {
            DrillCycleKind::Drill => CycleChoice::Drill,
            DrillCycleKind::Dwell { .. } => CycleChoice::Dwell,
            DrillCycleKind::Peck { .. } => CycleChoice::Peck,
            DrillCycleKind::ChipBreak { .. } => CycleChoice::ChipBreak,
        }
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
    /// The copy has no hole to drill from the top of its setup.
    NoneFound,
}

impl Said for HolesSaid {
    fn phrase(&self) -> Phrase {
        match self {
            HolesSaid::NotAHole => Phrase::new(key!("cam-holes-not-a-hole")),
            HolesSaid::NoneFound => Phrase::new(key!("cam-find-holes-none")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            HolesSaid::NotAHole | HolesSaid::NoneFound => Tone::Refusal,
        }
    }
}

/// The holes picks name on a copy, with every hole of the copy found and the setup they are drilled in.
struct HolesRead {
    taken: HolesTaken,
    found: HolesFound,
    setup: SetupId,
}

/// THE HOLES `request` NAMES on a copy, drilled from the top of their setup: every hole of the copy along the way down
/// the Z of the setup carried into the copy ([`holes_along`]) whose wall, or a circle of whose rim, is picked, in the
/// order found; with every hole of the copy and that setup ([`crate::op_setup::of_parts`]).
///
/// # Errors
///
/// A pick of no copy or of two, the copy not drawn, no setup of it, a pick of no such hole.
fn holes_read(request: &SectionRequest, read: ChainRead<'_>) -> Result<HolesRead, Refusal> {
    let copy = picked_copy(&picks_in(request, HOLES), read)?;
    let CopyHoles { found, down, setup } = copy_holes(&copy, request, read)?;
    let PickedCopy { picked, imported, drawn } = copy;
    // a copy picked whole names no hole
    if picked.faces.is_empty() && picked.edges.is_empty() {
        return Err(told(&HolesSaid::NotAHole));
    }
    let rim_faces = |edge: &NameId| drawn.lines.iter().find(|line| line.name == *edge).map(|line| line.faces.clone());
    let mut faces: Vec<NameId> = picked.faces.clone();
    for edge in &picked.edges {
        faces.extend(rim_faces(edge).unwrap_or_default());
    }
    // every face picked is the wall of a hole found, every edge a rim of one
    let walls = |face: &NameId| found.holes.iter().any(|hole| hole.faces.contains(face));
    let rims = |edge: &NameId| rim_faces(edge).is_some_and(|faces| faces.iter().any(walls));
    if !picked.faces.iter().all(walls) || !picked.edges.iter().all(rims) {
        return Err(told(&HolesSaid::NotAHole));
    }
    let holes = found.holes.iter().filter(|hole| hole.faces.iter().any(|face| faces.contains(face)));
    let taken = HolesTaken {
        part: picked.part,
        imports: imported.imports,
        holes: holes.map(|hole| taken(hole, down)).collect(),
    };
    Ok(HolesRead { taken, found, setup })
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
    let side = read.section.setup(setup).map(|setup| setup.side).unwrap_or_default();
    let down = copy.imported.placed.rotation.inverse().apply_unit(side.turn().apply_unit(Unit3::Z.reversed()));
    let body = BodyDrawn { built: &copy.drawn.built, lines: &copy.drawn.lines };
    Ok(CopyHoles { found: holes_along(HolesAsk { body, kinds: &copy.drawn.faces, down }), down, setup })
}

/// EVERY HOLE OF THE COPY OF THE DIAMETER OF THE HOLES `request` NAMES, each by the first face of its wall, on the copy
/// picked: what "Same diameter" puts in the slot.
///
/// # Errors
///
/// The refusal of [`holes_read`].
pub(crate) fn same_diameter(request: &SectionRequest, read: ChainRead<'_>) -> Result<Vec<SlotValue>, Refusal> {
    let HolesRead { taken, found, .. } = holes_read(request, read)?;
    let across = taken.holes.first().map(|hole| hole.diameter).ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let copy = copy_item(read.code, taken.part);
    let alike = found.holes.iter().filter(|hole| (hole.diameter.mm - across.mm).abs() <= tol::HELD.mm);
    let walls = alike.filter_map(|hole| hole.faces.first()).map(|face| {
        let sub = SubRef::on(ElementOf::Laid(copy), TopoKind::Face, *face);
        SlotValue::Item(Picked { item: ItemRef::Laid(copy), sub: Some(sub) })
    });
    Ok(walls.collect())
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
    }
}

/// THE DRILLING `request` ASKS: the holes its picks name ([`holes_read`]), drilled in the setup chosen; the
/// drill of the diameter typed (the holes' own untyped), the cycle chosen on the bar with its peck (a diameter untyped)
/// or its pause (half a second untyped); the rest the defaults of a fresh drilling.
///
/// # Errors
///
/// The picks name no hole of a copy, its part is in no setup, a value is a formula over names.
pub(crate) fn drill_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<OperationAsked, Refusal> {
    let HolesRead { taken: holes, setup, .. } = holes_read(request, read)?;
    let number = |field| typed(request, field, &CutSaid::NotNumber);
    let fresh = qymcad_cam::CamTool::fresh_drill_of(&holes).ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let tool = match crate::tools::chosen(request, read)? {
        Some(tool) => tool,
        None => fresh.typed(number(DRILL_DIAMETER)?.map(Length::mm)),
    };
    let across = tool.diameter();
    let mut record = DrillRecord::of(holes).ok_or_else(|| told(&HolesSaid::NotAHole))?;
    let choice = request
        .choices
        .iter()
        .filter(|chosen| chosen.group.as_str() == CYCLE)
        .find_map(|chosen| CycleChoice::ALL.into_iter().find(|one| chosen.choice.as_str() == one.code()));
    let step = number(PECK)?.map_or(across, Length::mm);
    let deep = DeepHole { depth: record.holes.deepest(), diameter: across };
    // by the depth where no cycle is chosen, as the bar offers it
    record.cycle = match choice.unwrap_or(CycleChoice::ByDepth) {
        CycleChoice::ByDepth => DrillCycleKind::by_depth(deep),
        CycleChoice::Drill => DrillCycleKind::Drill,
        CycleChoice::Dwell => DrillCycleKind::Dwell { seconds: number(DWELL)?.unwrap_or(FRESH_DWELL) },
        CycleChoice::Peck => DrillCycleKind::Peck { step },
        CycleChoice::ChipBreak => DrillCycleKind::ChipBreak { step },
    };
    record.rates = crate::op_rates::drill_rates(request, record.rates)?;
    Ok(OperationAsked { setup, tool, kind: OperationKind::Drill(record) })
}

/// The drillings of every hole of a copy, as a request asks them: one to a diameter, in one setup.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FoundAsked {
    /// The setup they are drilled in ([`crate::op_setup::of_parts`]).
    pub(crate) setup: SetupId,
    /// A drilling to a diameter, the narrowest first.
    pub(crate) drillings: Vec<Drilling>,
    /// How many round holes of the copy are left out: tilted, opening below, of an end no drill leaves.
    pub(crate) left: usize,
}

/// A drilling found: its record and its drill.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drilling {
    /// The record.
    pub(crate) record: DrillRecord,
    /// The drill, of the diameter of its holes.
    pub(crate) tool: qymcad_cam::CamTool,
}

impl FoundAsked {
    /// The operations the drillings found are, before they are made: unnamed, in their setup, each with its drill.
    pub(crate) fn operations(&self) -> Vec<qymcad_cam::OperationDraft> {
        let operation = |drilling: &Drilling| qymcad_cam::OperationDraft {
            setup: self.setup,
            name: None,
            tool: drilling.tool.clone(),
            kind: OperationKind::Drill(drilling.record.clone()),
        };
        self.drillings.iter().map(operation).collect()
    }
}

/// THE DRILLINGS OF THE HOLES OF THE COPY `request` PICKS: every hole of it drilled from the top of its setup
/// ([`holes_along`]), grouped by diameter, a fresh drilling of each group, in the setup chosen.
///
/// # Errors
///
/// A pick of no copy or of two, the copy not drawn, its part in no setup, no hole to drill from the top.
pub(crate) fn found_asked(request: &SectionRequest, read: ChainRead<'_>) -> Result<FoundAsked, Refusal> {
    let copy = picked_copy(&picks_in(request, COPY), read)?;
    let CopyHoles { found, down, setup } = copy_holes(&copy, request, read)?;
    let drillings: Vec<Drilling> = found
        .by_diameter()
        .iter()
        .filter_map(|group| {
            let holes = group.holes.iter().filter_map(|place| found.holes.get(*place)).map(|hole| taken(hole, down));
            let holes = HolesTaken { part: copy.picked.part, imports: copy.imported.imports, holes: holes.collect() };
            let tool = qymcad_cam::CamTool::fresh_drill_of(&holes)?;
            Some(Drilling { record: DrillRecord::of(holes)?, tool })
        })
        .collect();
    if drillings.is_empty() {
        return Err(told(&HolesSaid::NoneFound));
    }
    Ok(FoundAsked { setup, drillings, left: found.left.len() })
}

/// What the holes found on a copy are said as, while "Find holes" is in hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FoundSaid {
    /// A group of holes of one diameter, drilled by one drilling.
    Group {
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
            FoundSaid::Group { diameter, count } => Phrase::new(key!("cam-find-holes-group"))
                .with("diameter", qymcad_phrase::Arg::length_digits(diameter.mm))
                .with("count", qymcad_phrase::Arg::count(count)),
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
