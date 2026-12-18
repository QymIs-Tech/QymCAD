//! THE HOLES AT POINTS AND CIRCLES OF A SKETCH on a part brought in: each place the picks make
//! ([`qymcad_ops::sketch_spots`]) carried into the frame of its part, drilled down the Z of the setup through the whole
//! part under it as its copy is drawn. The one job owned here: picks of a sketch read as the holes of an operation, for
//! the operation asked, for the watch of a sketch changed and for the holes taken again alike.

use qymcad_cam::{
    CamTool, HoleEndKept, HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, OperationEntry, PartCopyId, PartEntry,
    SetupId, SketchPick, SketchSource, holes_print,
};
use qymcad_doc::{AnyId, Refusal};
use qymcad_math::{AxisLine, Frame3, Length, Point2, Unit3, tol};
use qymcad_ops::{SketchRead, SketchSpot, SketchSpots, sketch_spots};
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::kit::builtin;
use qymcad_tool::{Aim, CurveCase, CurveKind, ModeOutcome, RefusalKind};
use qymcad_toolpath::HoleCutter;

use crate::chain::{ChainRead, copy_drawn};
use crate::drills::HolesRead;
use crate::section::told;
use crate::taken::{
    CurvesSaid, Freshness, PartWanted, PlaneInPart, SketchLaid, part_drawn_in, plane_in_part, unplaced,
};

/// The diameter a lone point is read at, until the cutter is known ([`HolesRead::drilled_by`]): 5 mm, the drill of an
/// M6 tap and the clearance of an M4 screw, the most drilled size of a router table.
const POINT_HOLE: Length = Length::mm(5.0);

/// Why points and circles of a sketch make no hole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SpotsSaid {
    /// The plane of the sketch does not lie square to the Z of the setup.
    NotLevel,
    /// Nothing of the part stands under a place.
    NothingUnder,
    /// A lone point is picked for a cut that goes round a circle: a boring, a thread.
    NoCircle,
}

impl Said for SpotsSaid {
    fn phrase(&self) -> Phrase {
        match self {
            SpotsSaid::NotLevel => Phrase::new(key!("cam-sketch-holes-not-level")),
            SpotsSaid::NothingUnder => Phrase::new(key!("cam-sketch-hole-nothing-under")),
            SpotsSaid::NoCircle => Phrase::new(key!("cam-sketch-hole-no-circle")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SpotsSaid::NotLevel | SpotsSaid::NothingUnder | SpotsSaid::NoCircle => Tone::Refusal,
        }
    }
}

/// What picks of a sketch are read as holes against.
#[derive(Clone, Copy)]
pub(crate) struct SpotsAsk<'a> {
    /// The records picked, all of one sketch.
    pub(crate) picks: &'a [AnyId],
    /// The setup they are drilled in, when it is known.
    pub(crate) setup: Option<SetupId>,
    /// The parts an operation read again lies on; none for a fresh taking.
    pub(crate) kept: &'a [PartCopyId],
}

/// A place carried onto the copy: the line down it and how wide the hole is.
struct Placed {
    line: AxisLine,
    across: Option<Length>,
}

/// THE HOLES THE PICKS OF ONE SKETCH MAKE: every place ([`sketch_spots`]) on the part brought in from the component the
/// sketch is drawn in ([`part_drawn_in`]), its plane carried into the frame of that part ([`plane_in_part`]); each
/// drilled down the Z of `setup` from where the line down it first enters the part to where it last leaves it, so a
/// sketch over the part, on its top or under it drills alike; a circle at its diameter, a lone point at
/// [`POINT_HOLE`].
///
/// # Errors
///
/// The refusal of the reading of the sketch; a sketch of no part brought in; its plane not square to the Z of the
/// setup; the copy not drawn; nothing of the part under a place.
pub(crate) fn spot_holes(
    ask: SpotsAsk<'_>,
    setup_of: impl Fn(PartEntry<'_>) -> Result<SetupId, Refusal>,
    read: ChainRead<'_>,
) -> Result<HolesRead, Refusal> {
    let sketch = SketchRead { doc: read.doc, facts: read.facts, evaluation: read.evaluation };
    let SketchSpots { sketch: id, plane: world, spots } =
        sketch_spots(sketch, ask.picks).map_err(|refused| told(&refused))?;
    let PlaneInPart { drawn, plane, .. } = plane_in_part(read.doc, read.facts, SketchLaid { sketch: id, world })?;
    let wanted = PartWanted { kept: ask.kept, setup: ask.setup };
    let part = part_drawn_in(read.section, drawn, wanted).ok_or_else(|| told(&CurvesSaid::NotOfPart))?;
    let setup = setup_of(part)?;
    let side = read.section.side_of(setup);
    let down = crate::laid::up_in_copy(part.part.placed, side).reversed();
    if plane.normal().get().dot(down.get()).abs() < 1.0 - tol::SAME_WAY {
        return Err(told(&SpotsSaid::NotLevel));
    }
    let copy = copy_drawn(part, read).map_err(|said| told(&said))?;
    let mesh = copy.built.mesh();
    let mut holes = Vec::with_capacity(spots.len());
    let mut lone = Vec::new();
    for spot in &spots {
        let Placed { line, across } = placed(*spot, plane, down);
        let span = mesh.crossed(line).ok_or_else(|| told(&SpotsSaid::NothingUnder))?;
        if across.is_none() {
            lone.push(holes.len());
        }
        holes.push(HoleTaken {
            faces: Vec::new(),
            top: span.from,
            down,
            diameter: across.unwrap_or(POINT_HOLE),
            depth: span.length(),
            end: HoleEndKept::Through,
            mouth: HoleMouthKept::Plain,
        });
    }
    let picks = ask.picks.iter().filter_map(|id| SketchPick::of(*id)).collect();
    let print = holes_print(&holes);
    let from = HolesFrom::Sketch(SketchSource { sketch: id, picks, print });
    Ok(HolesRead { taken: HolesTaken { part: part.id, holes, from }, lone, setup })
}

/// The place `spot` of the plane `plane` as the line down it, `down` the way down the Z of the setup in the frame of
/// the part.
fn placed(spot: SketchSpot, plane: Frame3, down: Unit3) -> Placed {
    Placed { line: AxisLine { origin: plane.lift(spot.at), direction: down }, across: spot.across }
}

/// THE HOLES OF A SKETCH TAKEN AGAIN: what was picked of it ([`SketchSource::picks`]) read as the sketch and the part
/// stand now, on the part they lie on, in the setup of their operation, a lone point as wide as `again.point`.
///
/// # Errors
///
/// The refusal of [`spot_holes`].
pub(crate) fn holes_again(again: Again<'_>, read: ChainRead<'_>) -> Result<HolesTaken, Refusal> {
    let picks: Vec<AnyId> = again.source.picks.iter().map(|pick| pick.id()).collect();
    let ask = SpotsAsk { picks: &picks, setup: Some(again.setup), kept: &[again.part] };
    Ok(spot_holes(ask, |_| Ok(again.setup), read)?.drilled_by(again.point))
}

/// HOW THE HOLES OF A SKETCH OF `entry` STAND after a rebuild: read again ([`holes_again`]) and printed alike, or
/// otherwise, or no longer read; the same while the sketch is unplaced or the copy still drawn, which tell nothing of
/// the depths under the places. `None` for an operation of no holes of a sketch.
pub(crate) fn fresh_holes(entry: OperationEntry<'_>, read: ChainRead<'_>) -> Option<Freshness> {
    let holes = entry.op.kind.holes()?;
    let source = holes.sketch()?;
    let part = read.section.part(holes.part)?;
    if unplaced(read, source.sketch) || copy_drawn(PartEntry { id: holes.part, part }, read).is_err() {
        return Some(Freshness::Same);
    }
    let point = point_hole(read.section.tool(entry.op.tool)?);
    let again = Again { setup: entry.op.setup, point, part: holes.part, source };
    Some(match holes_again(again, read) {
        Ok(now) if now.sketch().is_some_and(|now| now.print == source.print) => Freshness::Same,
        Ok(_) => Freshness::Changed,
        Err(_) => Freshness::Gone,
    })
}

/// THE CASES OF THE CONTRACT of a tool that takes holes of a sketch, a curve of each kind picked in a sketch on no part:
/// a circle is a place, refused as of no part; a line, an arc, an ellipse and a spline are no place of a hole.
pub(crate) fn spot_cases() -> Vec<CurveCase> {
    let case = |curve| {
        let said = match curve {
            CurveKind::Circle => key!("cam-sketch-not-of-part"),
            CurveKind::Line | CurveKind::Arc | CurveKind::Ellipse | CurveKind::Spline => key!("sketch-runs-not-a-spot"),
        };
        CurveCase {
            curve,
            picks: vec![Aim::OnCurve(Point2 { x: 10.0, y: 0.0 })],
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(said))),
        }
    };
    CurveKind::ALL.into_iter().map(case).collect()
}

/// THE HOLE A LONE POINT IS CUT AS by `tool`: the hole its cutter is meant for ([`HoleCutter::hole_meant`]) - a tap
/// the drill of its thread, a cone a spot narrower than itself - and an end mill, which bores no lone point, its own
/// diameter.
pub(crate) fn point_hole(tool: &CamTool) -> Length {
    tool.hole_cutter().map_or_else(|_| tool.diameter(), HoleCutter::hole_meant)
}

/// What holes of a sketch are taken again from and where: the sketch and its picks, the copy they lie on, the setup of
/// their operation and the hole a lone point is cut as.
#[derive(Clone, Copy)]
pub(crate) struct Again<'a> {
    /// The sketch and what was picked of it.
    pub(crate) source: &'a SketchSource,
    /// The copy the holes lie on.
    pub(crate) part: PartCopyId,
    /// The setup.
    pub(crate) setup: SetupId,
    /// The hole a lone point is cut as ([`point_hole`]).
    pub(crate) point: Length,
}
