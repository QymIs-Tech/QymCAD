//! THE FLAT AREAS OF THE COPIES PICKED: the level faces looking up the spindle with nothing of the part over them, all
//! of them or the ones picked, each with the loops of what the part holds just over its level. The one job owned here:
//! picks on copies read into the areas an operation clears, for its tool, for the operation made and for one taken
//! again alike.

use qymcad_cam::{
    CamSection, CamTool, CopyPick, CopyTaken, CurveRun, CurvesFrom, CurvesTaken, FlatPasses, FlatTaken, FlatsOf,
    FlatsRecord, OperationDraft, SetupSide,
};
use qymcad_curve2::{Contour, Curve, Segment2};
use qymcad_doc::{NameId, Refusal};
use qymcad_math::{Angle, Frame3, Length, Placement, Plane, Point2, Unit3, tol};
use qymcad_ops::{BodyDrawn, FaceDrawn, FaceLaidOn, face_outline};
use qymcad_phrase::{Arg, Notice, Phrase, Said, Tone, key};
use qymcad_tool::{Lit, SectionRequest, SlotValue, ToolState};

use crate::chain::{ChainRead, CopyPicked, PickedCopy, copies_picked, drawn_copy, level, of_free_form};
use crate::cuts::switched;
use crate::laid::up_in_copy;
use crate::rim::{LevelUp, levels_up};
use crate::section::told;
use crate::swept::{CutOver, OffWalls, PartUnder, Swept};
use crate::taken::{CURVES, TakenOn};
use crate::tool_parts::with_switch;

/// The switch that takes the faces picked alone rather than every area of their parts.
pub(crate) const PICKED: &str = "only-picked";
/// The switch that cuts the last level alone.
pub(crate) const LAST: &str = "last-pass";

/// How far over its level the part is looked at for what stands round an area, mm: past the weld of the mesh of a part
/// ten metres long, under the height of any step worth keeping off.
const JUST_OVER: f64 = 0.02;

/// Why picks name no flat area, and what is said of those found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FlatsSaid {
    /// A face picked does not lie level or looks down.
    NotUp,
    /// A part of the body stands over the face picked.
    Covered,
    /// The parts picked have no area to clear.
    NoneFound,
    /// The parts picked are free forms ([`of_free_form`]): there is no flat area in them.
    FreeForm,
    /// A part is picked where its faces alone are taken.
    NoFace,
    /// The mesh of the part is open at the level of an area: what stands over it is not known.
    Open,
    /// The areas the operation takes.
    Found {
        /// How many.
        count: usize,
    },
    /// Level faces the part hangs over, left out where every area is taken.
    LeftCovered {
        /// How many.
        count: usize,
    },
    /// The part hangs beside an area, in the way of the cutter.
    Hangs,
    /// Another part of the setup stands in the way of the cutter past the edge of an area.
    Neighbour,
    /// The cutter does not get over some of them.
    Unreached {
        /// How many.
        count: usize,
    },
}

impl Said for FlatsSaid {
    fn phrase(&self) -> Phrase {
        match *self {
            FlatsSaid::NotUp => Phrase::new(key!("cam-flats-not-up")),
            FlatsSaid::Covered => Phrase::new(key!("cam-flats-covered")),
            FlatsSaid::NoneFound => Phrase::new(key!("cam-flats-none")),
            FlatsSaid::FreeForm => Phrase::new(key!("cam-flats-free-form")),
            FlatsSaid::NoFace => Phrase::new(key!("cam-flats-no-face")),
            FlatsSaid::Hangs => Phrase::new(key!("cam-flats-hangs")),
            FlatsSaid::Neighbour => Phrase::new(key!("cam-flats-neighbour")),
            FlatsSaid::LeftCovered { count } => {
                Phrase::new(key!("cam-flats-left-covered")).with("count", Arg::count(count))
            }
            FlatsSaid::Open => Phrase::new(key!("cam-flats-open")),
            FlatsSaid::Found { count } => Phrase::new(key!("cam-flats-found")).with("count", Arg::count(count)),
            FlatsSaid::Unreached { count } => Phrase::new(key!("cam-flats-unreached")).with("count", Arg::count(count)),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FlatsSaid::Found { .. } | FlatsSaid::LeftCovered { .. } => Tone::Info,
            FlatsSaid::Unreached { .. } | FlatsSaid::Hangs | FlatsSaid::Neighbour => Tone::Warning,
            FlatsSaid::NotUp
            | FlatsSaid::Covered
            | FlatsSaid::NoneFound
            | FlatsSaid::FreeForm
            | FlatsSaid::NoFace
            | FlatsSaid::Open => Tone::Refusal,
        }
    }
}

/// Which faces `request` asks for.
pub(crate) fn of_asked(request: &SectionRequest) -> FlatsOf {
    match switched(request, PICKED) {
        Lit::On => FlatsOf::Picked,
        Lit::Off => FlatsOf::Every,
    }
}

/// How `request` asks to get down to each area.
pub(crate) fn passes_asked(request: &SectionRequest) -> FlatPasses {
    match switched(request, LAST) {
        Lit::On => FlatPasses::Last,
        Lit::Off => FlatPasses::FromTop,
    }
}

/// `state` with the switches of the flat areas `record` as they stood.
pub(crate) fn reopened(state: ToolState, record: &FlatsRecord) -> ToolState {
    let state = with_switch(state, PICKED, if record.of == FlatsOf::Picked { Lit::On } else { Lit::Off });
    with_switch(state, LAST, if record.passes == FlatPasses::Last { Lit::On } else { Lit::Off })
}

/// The faces looked for, and the side of the parts their setup cuts from.
#[derive(Clone, Copy)]
pub(crate) struct FlatsAsk {
    pub(crate) of: FlatsOf,
    pub(crate) from: SetupSide,
}

/// The faces taken as flat areas.
pub(crate) struct FlatsTaken {
    /// The faces, the highest over the table first.
    pub(crate) areas: Vec<TakenOn>,
    /// How many level faces were left out because the part hangs over them.
    pub(crate) covered: usize,
}

/// THE FACES OF THE FLAT AREAS `request` ASKS FOR, the highest first, each laid in its own plane ([`taken_on`]).
///
/// # Errors
///
/// A pick of no copy, parts of no one setup, the refusal of [`taken_on`].
pub(crate) fn taken(request: &SectionRequest, read: ChainRead<'_>) -> Result<FlatsTaken, Refusal> {
    let picks = crate::named::picks_in(request, CURVES);
    let copies = copies_picked(&picks, read.own)?;
    let parts: Vec<_> = copies.iter().map(|copy| copy.part).collect();
    let setup = crate::op_setup::of_parts(request, read.section, &parts)?;
    let from = read.section.side_of(setup);
    taken_on(copies, FlatsAsk { of: of_asked(request), from }, read)
}

/// THE FLAT AREAS OF THE RECORD `record` TAKEN AGAIN on the copies their parts hold now, `picks` the picks it was made
/// of.
///
/// # Errors
///
/// The refusal of [`taken_on`].
pub(crate) fn again(record: &FlatsRecord, picks: &[SlotValue], on: FlatsAgain<'_>) -> Result<FlatsRecord, Refusal> {
    let ask = FlatsAsk { of: record.of, from: on.from };
    let FlatsTaken { areas: taken, .. } = taken_on(copies_picked(picks, on.read.own)?, ask, on.read)?;
    Ok(FlatsRecord { strays: strays(&taken), areas: areas(&taken, on.from)?, ..record.clone() })
}

/// What the areas of a record are taken again on.
#[derive(Clone, Copy)]
pub(crate) struct FlatsAgain<'a> {
    pub(crate) read: ChainRead<'a>,
    /// The side of the parts their setup cuts from.
    pub(crate) from: SetupSide,
}

/// The faces asked of `copies`, the highest over the table first.
///
/// # Errors
///
/// The copy not drawn; a face picked that does not look up the spindle or is covered; no face found.
fn taken_on(copies: Vec<CopyPicked>, ask: FlatsAsk, read: ChainRead<'_>) -> Result<FlatsTaken, Refusal> {
    let mut taken: Vec<TakenOn> = Vec::new();
    let mut covered = 0;
    let mut all_free = true;
    for picked in copies {
        let copy = drawn_copy(picked, read)?;
        all_free &= of_free_form(&copy.drawn);
        let body = BodyDrawn { built: &copy.drawn.built, lines: &copy.drawn.lines };
        let up = levels_up(body, up_in_copy(copy.imported.placed, ask.from));
        match ask.of {
            FlatsOf::Every => {
                for one in up.into_iter().filter_map(|up| area(&copy, up)) {
                    if is_covered(&one, ask.from)? { covered += 1 } else { taken.push(one) }
                }
            }
            FlatsOf::Picked => taken.extend(picked_areas(&copy, &up, ask.from)?),
        }
    }
    if taken.is_empty() {
        // a level face hung over by the part is told as found by angle, whatever the form of the part
        return Err(told(if all_free && covered == 0 { &FlatsSaid::FreeForm } else { &FlatsSaid::NoneFound }));
    }
    // the way up in the world, the parts standing as the setup turns them
    let up = ask.from.turn().apply_unit(Unit3::Z).get();
    let height = |one: &TakenOn| {
        let placed = one.part.as_ref().map_or(Placement::IDENTITY, |part| part.placed);
        placed.point(one.curves.plane.origin).to_vec().dot(up)
    };
    taken.sort_by(|one, other| height(other).total_cmp(&height(one)));
    Ok(FlatsTaken { areas: taken, covered })
}

/// The areas of the faces picked on `copy`, its level faces looking up being `up`.
///
/// # Errors
///
/// No face picked; one that is none of `up`, or that the part stands over.
fn picked_areas(copy: &PickedCopy<'_>, up: &[LevelUp], from: SetupSide) -> Result<Vec<TakenOn>, Refusal> {
    if copy.picked.faces.is_empty() {
        return Err(told(&FlatsSaid::NoFace));
    }
    let one = |face: &NameId| {
        let found = up.iter().find(|up| up.face == *face).and_then(|up| area(copy, *up));
        let missed = || if of_free_form(&copy.drawn) { FlatsSaid::FreeForm } else { FlatsSaid::NotUp };
        let found = found.ok_or_else(|| told(&missed()))?;
        if is_covered(&found, from)? { Err(told(&FlatsSaid::Covered)) } else { Ok(found) }
    };
    copy.picked.faces.iter().map(one).collect()
}

/// The parts of the areas `taken`, the highest first, each once and in the plane of the lowest of its areas.
pub(crate) fn lowest_of_each_part(taken: &[TakenOn]) -> Vec<PartUnder> {
    let mut seen = Vec::new();
    let mut parts = Vec::new();
    for one in taken.iter().rev().filter(|one| one.part.is_some()) {
        if !seen.contains(&one.curves.part) {
            seen.push(one.curves.part);
            parts.extend(one.part.clone());
        }
    }
    parts
}

/// The face `up` of `copy` as it is taken: its outline and its holes in its own plane; `None` for one of no outline, or
/// not level on the table.
fn area(copy: &PickedCopy<'_>, up: LevelUp) -> Option<TakenOn> {
    let PickedCopy { picked, imported, drawn, index } = copy;
    let LevelUp { face, plane } = up;
    let frame = level(imported.placed, plane.normal).then(|| Frame3::from_normal(plane, Angle::ZERO))?;
    let face_drawn = FaceDrawn { built: &drawn.built, lines: &drawn.lines, face };
    let outline = face_outline(&face_drawn, FaceLaidOn { frame, carry: Placement::IDENTITY })?;
    let run = |run: &Contour<NameId>| CurveRun { curves: run.edges().iter().map(|edge| edge.curve.clone()).collect() };
    let runs = std::iter::once(&outline.outer).chain(&outline.holes).map(run).collect();
    let from = CurvesFrom::Copy(CopyTaken { imports: imported.imports, picked: CopyPick::Face(face) });
    let curves = CurvesTaken { part: picked.part, plane: frame, runs, from };
    let part = PartUnder { drawn: drawn.clone(), index: index.clone(), plane: frame, placed: imported.placed };
    Some(TakenOn { curves, part: Some(part), walls_down: None })
}

/// Whether some of its part stands over the area `taken`, its holes left out: a cutter coming down onto it would go
/// into the part.
///
/// # Errors
///
/// The refusal of [`CurvesTaken::regions`].
fn is_covered(taken: &TakenOn, from: SetupSide) -> Result<bool, Refusal> {
    let Some(part) = &taken.part else { return Ok(false) };
    let regions = taken.curves.regions().map_err(|refused| told(&refused))?;
    let none = Length::mm(0.0);
    Ok(regions.iter().any(|region| {
        let over = CutOver {
            chain: &region.outer,
            swept: Swept::Within(&region.holes),
            from,
            cutter: CamTool::fresh_end_mill().record.shape.swept(),
            off: OffWalls { near: none, more: none },
            bottom: none,
        };
        part.highest(&over).is_some()
    }))
}

/// THE AREAS OF THE FACES `taken`, each with what its part holds just over it.
///
/// # Errors
///
/// [`FlatsSaid::Open`] for a part whose mesh is open there.
pub(crate) fn areas(taken: &[TakenOn], from: SetupSide) -> Result<Vec<FlatTaken>, Refusal> {
    let of = |one: &TakenOn| Ok(FlatTaken { curves: one.curves.clone(), over: over(one, from)? });
    taken.iter().map(of).collect()
}

/// How far the facets of the parts of `taken` may stray from the outlines of the areas: the farthest of them
/// ([`qymcad_kernel_port::Drawn::strays_about`]).
pub(crate) fn strays(taken: &[TakenOn]) -> Length {
    let of = |one: &TakenOn| {
        let part = one.part.as_ref()?;
        Some(match &one.curves.from {
            CurvesFrom::Copy(CopyTaken { picked: CopyPick::Face(face), .. }) => part.drawn.strays_about(*face).mm,
            CurvesFrom::Copy(_) | CurvesFrom::Sketch(_) => part.drawn.strays.mm,
        })
    };
    Length::mm(taken.iter().filter_map(of).fold(0.0, f64::max))
}

/// The loops of the slice of the part of `taken` just over its area, in the plane of the area.
fn over(taken: &TakenOn, from: SetupSide) -> Result<Vec<CurveRun>, Refusal> {
    let Some(part) = &taken.part else { return Ok(Vec::new()) };
    let frame = taken.curves.plane;
    let up = up_in_copy(part.placed, from);
    let cap = part.drawn.built.mesh().section(Plane { origin: frame.origin + up.get() * JUST_OVER, normal: up });
    if cap.open_chains > 0 {
        return Err(told(&FlatsSaid::Open));
    }
    let rings = cap.regions.iter().flat_map(|region| std::iter::once(&region.outer).chain(&region.holes));
    let laid = |ring: &Vec<Point2>| ring.iter().map(|p| frame.project(cap.frame.lift(*p))).collect::<Vec<_>>();
    Ok(rings.filter_map(|ring| polygon(&laid(ring))).collect())
}

/// The run of straight sides through `ring`, a corner on the line between its neighbours left out: a wall is cut into
/// triangles, and a slice of it has a corner at every one; `None` for fewer than three corners.
pub(crate) fn polygon(ring: &[Point2]) -> Option<CurveRun> {
    let mut corners: Vec<Point2> = Vec::with_capacity(ring.len());
    for (place, at) in ring.iter().enumerate() {
        let before = corners.last().or(ring.last())?;
        let after = ring.get(place + 1).or(corners.first()).or(ring.first())?;
        let side = *after - *before;
        let off = side.cross(*at - *before).abs();
        if before.distance(*at) > tol::WELD.mm && off > tol::SAME_POINT.mm * side.length() {
            corners.push(*at);
        }
    }
    let next = corners.iter().cycle().skip(1);
    let sides = corners.iter().zip(next).map(|(from, to)| Curve::Line(Segment2 { from: *from, to: *to })).collect();
    (corners.len() >= 3).then_some(CurveRun { curves: sides })
}

/// WHAT IS SAID OF THE FLAT AREAS of `op` before it is made: how many are found where all are asked, and how many its
/// cutter does not get over; nothing for another operation.
pub(crate) fn said_of(op: &OperationDraft, section: &CamSection) -> Vec<Notice> {
    let qymcad_cam::OperationKind::Flats(record) = &op.kind else { return Vec::new() };
    let found = (record.of == FlatsOf::Every).then_some(FlatsSaid::Found { count: record.areas.len() });
    let left = crate::path_view::unreached(op, section).ok().filter(|left| *left > 0);
    let left = left.map(|count| FlatsSaid::Unreached { count });
    found.into_iter().chain(left).map(|said| Notice::of(&said)).collect()
}
