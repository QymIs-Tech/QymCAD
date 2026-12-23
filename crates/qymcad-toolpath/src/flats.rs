//! The flat areas of a part, each cleared at its own level: where the centre of the cutter may stand over an area so
//! its flat covers the area and its side keeps off whatever stands over that level, and those places cleared ring by
//! ring by the 2D pocket. The one job owned here: the places the cutter stands over a flat area, and the areas run one
//! after another in one toolpath.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Bulge, Closure, Contour, TaggedEdge, regions_by_depth};
use qymcad_math::{Box2, Length, Point2, Span2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use crate::cut::layers;
use crate::pocket::Clearing;
use crate::{
    Direction, EndMill, Entry, FeedTable, Heights, InnerCorners, Leads, PocketJob, PocketRefusal, SpindleTurn,
    StepDown, Stepover, Toolpath, ToolpathWriter,
};

/// A flat area of a part and what stands round it.
#[derive(Clone, Debug)]
pub struct FlatArea<T: Copy> {
    /// The area, in the plane of the cut.
    pub area: Region<T>,
    /// The loops of what the part holds just over its level, in the same plane, in any order: a loop standing in an
    /// odd count of the others is round a place the part leaves free.
    pub over: Vec<Contour<T>>,
    /// The heights it is cut between, the bottom its level.
    pub heights: Heights,
}

/// The flat areas asked.
#[derive(Clone, Copy, Debug)]
pub struct FlatsJob<'a, T: Copy> {
    /// The areas, in the order cut.
    pub areas: &'a [FlatArea<T>],
    /// The cutter.
    pub tool: EndMill,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How far each ring stands from the one before: at most the radius of the cutter's flat.
    pub stepover: Stepover,
    /// How far the side of the cutter keeps off what stands over an area.
    pub keeps_off: Length,
    /// How the cutter goes down where nothing is cut yet.
    pub entry: Entry,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns.
    pub spindle: SpindleTurn,
    /// How the cutter goes from one level of an area to the next ([`crate::PocketJob::between`]).
    pub between: crate::Between,
    /// How the cutter comes onto the loops along the edges of an area and leaves them ([`crate::PocketJob::leads`]);
    /// straight across where an area has no room for them.
    pub leads: Leads,
}

/// How far past the open edges of an area the centre of the cutter goes, as a share of the radius of its flat: half of
/// it, so no lip stays along an edge and the last ring still cuts.
const PAST_EDGE: f64 = 0.5;
/// How far it goes where that leaves a ledge the cutter reaches over its edge alone: short of the whole radius, at
/// which its flat would only touch the edge.
const PAST_LEDGE: f64 = 0.95;
/// How far apart the places along the edges of an area stand that are asked whether the cutter covers them, as a share
/// of the radius of its flat: a place missed between two of them lies an eightieth of that radius past the flat at
/// most.
const ALONG_EDGE: f64 = 0.025;
/// How many of them an edge has.
const PLACES: CountRange = CountRange { min: 1, max: 10_000 };

/// The areas cut.
struct FlatsRun {
    path: Toolpath,
    /// How many of them the cutter did not get over.
    passed_over: usize,
}

/// One area cut.
struct AreaRun {
    /// How many of its rooms were cleared.
    cleared: usize,
    /// Why the others were not; `None` where all were.
    narrow: Option<PocketRefusal>,
}

impl<T: Copy> FlatsJob<'_, T> {
    /// THE TOOLPATH OF THE FLAT AREAS, in the order given: the places the centre of the cutter may stand over each
    /// cleared ring by ring from the innermost out, level by level down to the area, as a pocket is
    /// ([`PocketJob::toolpath`]). The cutter goes past the open edges of an area, so nothing is left along them, and
    /// keeps its side off what stands over it. An area it does not get over is passed over ([`FlatsJob::unreached`]).
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::NoRegions`] for no area, [`PocketRefusal::ToolTooBig`] or [`PocketRefusal::HelixTooWide`]
    /// where it gets over none of them, the refusals of [`PocketJob::toolpath`].
    pub fn toolpath(&self) -> Result<Toolpath, PocketRefusal> {
        Ok(self.run()?.path)
    }

    /// How many of the areas the cutter does not get over, whole or in part: no room over it for the cutter, or for the
    /// helix it goes down.
    ///
    /// # Errors
    ///
    /// Those of [`FlatsJob::toolpath`].
    pub fn unreached(&self) -> Result<usize, PocketRefusal> {
        Ok(self.run()?.passed_over)
    }

    /// The areas cut one after another, and how many of them were passed over.
    fn run(&self) -> Result<FlatsRun, PocketRefusal> {
        if self.areas.is_empty() {
            return Err(PocketRefusal::NoRegions);
        }
        self.stepover.fits(self.tool).map_err(PocketRefusal::Input)?;
        let mut writer = ToolpathWriter::new(self.feeds);
        let mut passed_over = 0;
        let mut refused = None;
        let mut cut = false;
        for area in self.areas {
            let AreaRun { cleared, narrow } = self.clear(&mut writer, area)?;
            cut |= cleared > 0;
            passed_over += usize::from(narrow.is_some());
            refused = refused.or(narrow);
        }
        match refused {
            Some(refusal) if !cut => Err(refusal),
            Some(_) | None => Ok(FlatsRun { path: writer.finish(), passed_over }),
        }
    }

    /// `area` cleared, room by room.
    fn clear(&self, writer: &mut ToolpathWriter, area: &FlatArea<T>) -> Result<AreaRun, PocketRefusal> {
        let rooms = self.rooms(area)?;
        if rooms.is_empty() {
            let narrow = Some(PocketRefusal::ToolTooBig { diameter: self.tool.diameter().length() });
            return Ok(AreaRun { cleared: 0, narrow });
        }
        self.tool.reaches(area.heights.depth()).map_err(PocketRefusal::Input)?;
        let levels = layers(area.heights, self.step_down).map_err(PocketRefusal::Input)?;
        let pocket = self.pocket(&rooms, area.heights);
        let mut run = AreaRun { cleared: 0, narrow: None };
        for region in &rooms {
            // the rooms are where the centre stands: the first ring runs along their walls
            let clearing = Clearing { region, keep: 0.0, levels: &levels };
            // the loops are laid before the first move of a room is written, so a room refused has written none
            let cleared = match pocket.clear(writer, clearing) {
                Err(PocketRefusal::LeadHitsWall) => {
                    PocketJob { leads: Leads::DIRECT, ..pocket }.clear(writer, clearing)
                }
                laid => laid,
            };
            match cleared {
                Ok(()) => run.cleared += 1,
                Err(narrow @ PocketRefusal::HelixTooWide { .. }) => run.narrow = Some(narrow),
                Err(refused) => return Err(refused),
            }
        }
        Ok(run)
    }

    /// The pocket that clears `rooms` between `heights`.
    fn pocket<'r>(&self, rooms: &'r [Region<T>], heights: Heights) -> PocketJob<'r, T> {
        PocketJob {
            regions: rooms,
            tool: self.tool,
            heights,
            step_down: self.step_down,
            stepover: self.stepover,
            clearing: crate::ClearBy::Rings,
            stock_to_leave: Length::mm(0.0),
            finish: None,
            entry: self.entry,
            corners: InnerCorners::Rounded,
            feeds: self.feeds,
            direction: self.direction,
            spindle: self.spindle,
            between: self.between,
            leads: self.leads,
            compensation: crate::Compensation::InComputer,
        }
    }

    /// WHERE THE CENTRE OF THE CUTTER STANDS OVER `flat`: past the edges of the area by half the radius of its flat,
    /// its side off what stands over the level; farther past them where a place of the edges is covered from there
    /// alone - a ledge along a wall narrower than the cutter. None where it does not get over the area.
    fn rooms(&self, flat: &FlatArea<T>) -> Result<Vec<Region<T>>, PocketRefusal> {
        let keep = self.tool.keeps_off(self.keeps_off).map_err(PocketRefusal::Input)?;
        let radius = self.tool.flat_radius().mm;
        let mut stands: Vec<Region<T>> = Vec::new();
        for free in self.free(flat)? {
            stands.extend(free.shrunk(keep).map_err(PocketRefusal::Offset)?);
        }
        let past = |share: f64| -> Result<Vec<Region<T>>, PocketRefusal> {
            let grown = flat.area.grown(Length::mm(radius * share)).map_err(PocketRefusal::Offset)?;
            let shared = grown.iter().flat_map(|area| stands.iter().flat_map(|stand| stand.common(area)));
            // a piece shorter round than two points that are one is no place to stand
            Ok(shared.filter(|room| room.outer.length() > tol::SKETCH_WELD.mm).collect())
        };
        let near = past(PAST_EDGE)?;
        let far = past(PAST_LEDGE)?;
        let reach = self.tool.flat_radius().mm + tol::HELD.mm;
        let mut places = along_walls(&flat.area, self.tool.flat_radius().mm * ALONG_EDGE).into_iter();
        let covers = |rooms: &[Region<T>], p| covered_from(rooms, CoverAsk { p, reach });
        Ok(if places.any(|p| !covers(&near, p) && covers(&far, p)) { far } else { near })
    }

    /// The places the part leaves free just over the level of `flat`, out to past where the cutter goes.
    fn free(&self, flat: &FlatArea<T>) -> Result<Vec<Region<T>>, PocketRefusal> {
        let past = Length::mm(4.0 * self.tool.diameter().length().mm + self.keeps_off.mm.abs());
        let with = |all: Box2, one: &Contour<T>| match one.bounds() {
            Box2::Spanned(span) => all.with(span.min).with(span.max),
            Box2::Empty => all,
        };
        let bounds = flat.over.iter().fold(flat.area.outer.bounds(), with).grown(past);
        let (Box2::Spanned(span), Some(edge)) = (bounds, flat.area.outer.edges().first()) else {
            return Err(PocketRefusal::NoRegions);
        };
        let round = box_loop(span, edge.tag).ok_or(PocketRefusal::PieceNotLaid)?;
        // the box round everything has nothing in it but the part: what stands in the box is a hole of what is free
        let loops: Vec<Contour<T>> = std::iter::once(round).chain(flat.over.iter().cloned()).collect();
        regions_by_depth(&loops).map_err(|_| PocketRefusal::PieceNotLaid)
    }
}

/// THE LOOP ROUND THE BOX `span`, counter-clockwise from its lower corner, every side of it by `tag`; `None` for a box
/// of no width.
pub(crate) fn box_loop<T: Copy>(span: Span2, tag: T) -> Option<Contour<T>> {
    let Span2 { min, max } = span;
    let corners = [min, Point2 { x: max.x, y: min.y }, max, Point2 { x: min.x, y: max.y }];
    let round = Contour::of_bulges(&corners.map(|at| Bulge { at, bulge: 0.0 }), Closure::Closed).ok()?;
    Contour::new(round.edges().iter().map(|one| TaggedEdge { curve: one.curve.clone(), tag }).collect()).ok()
}

/// A place asked whether a cutter covers it, and how far from its centre the cutter reaches, mm.
#[derive(Clone, Copy)]
pub(crate) struct CoverAsk {
    /// The place.
    pub(crate) p: Point2,
    /// How far the cutter reaches from its centre.
    pub(crate) reach: f64,
}

/// WHETHER A CUTTER WHOSE CENTRE STAYS IN `rooms` COVERS `ask.p`: the place is in a room, or no farther from one than
/// the reach.
pub(crate) fn covered_from<T: Copy>(rooms: &[Region<T>], ask: CoverAsk) -> bool {
    let CoverAsk { p, reach } = ask;
    rooms.iter().any(|room| room.contains(p) || room.distance_to(p).is_some_and(|off| off <= reach))
}

/// THE PLACES ALONG THE WALLS OF `area`, its outline and its holes, `step` apart or closer: every edge cut into even
/// parts, both ends of each taken; at most [`PLACES`] parts an edge.
pub(crate) fn along_walls<T: Copy>(area: &Region<T>, step: f64) -> Vec<Point2> {
    let edges = std::iter::once(&area.outer).chain(&area.holes).flat_map(Contour::edges);
    edges
        .flat_map(|edge| {
            let parts = steps_of(Stride { span: edge.curve.length(), step }, PLACES).unwrap_or(PLACES.max);
            (0..=parts).map(move |place| edge.curve.at(f64::from(place) / f64::from(parts)))
        })
        .collect()
}
