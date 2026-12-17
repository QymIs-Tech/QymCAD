//! The 2D pocket: the material inside a region - an outline less its islands - cleared down to a depth, level by level,
//! the cutter running rings of the region shrunk by its radius, then by every stepover more, from the innermost out:
//! down into an innermost loop, across the floor from ring to ring. The one job owned here: the moves of a
//! pocket.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Closure, Contour, OffsetRefusal, OffsetSide};
use qymcad_math::{Length, Point2, Point3};

use crate::cut::{Along, Layer, Stand, Way, layers, rapid, run, way_round};
use crate::entry::{Meet, RampOn, Turning, WayDown, go_down, plunge};
use crate::piece::{Piece, begun_mid_longest, pieces_of, reversed};
use crate::relief::{Spur, Walls, relieved};
use crate::rings::{Reach, Room, Rooms, Round, Visit};
use crate::{
    Direction, EndMill, Entry, FeedRef, FeedTable, Heights, HelixEntry, InnerCorners, InputRefusal, Motion, Move,
    MoveKind, MoveRefusal, SpindleTurn, StepDown, Stepover, Toolpath, ToolpathWriter,
};

/// The most rings a pocket is cleared by: a region a thousand times its stepover across, past any part of a router's
/// table cleared by a cutter of a millimetre; more is a stepover typed far too small.
const MOST_RINGS: usize = 1000;

/// A 2D pocket asked.
#[derive(Clone, Copy, Debug)]
pub struct PocketJob<'a, T: Copy> {
    /// The regions cleared, each its outline and its islands, in the plane of the cut, in the order cut.
    pub regions: &'a [Region<T>],
    /// The cutter.
    pub tool: EndMill,
    /// The heights.
    pub heights: Heights,
    /// How deep each pass cuts below the one before.
    pub step_down: StepDown,
    /// How far each ring stands from the one before: at most the radius of the cutter's flat, so the whole region is
    /// cleared.
    pub stepover: Stepover,
    /// How much material is left on the walls and round the islands.
    pub stock_to_leave: Length,
    /// How the cutter goes down where nothing is cut yet: at an innermost loop.
    pub entry: Entry,
    /// What is done at the inner corners of the walls and round the islands.
    pub corners: InnerCorners,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns, which decides the way round for a direction.
    pub spindle: SpindleTurn,
}

impl<T: Copy> PocketJob<'_, T> {
    /// THE TOOLPATH OF THE POCKET, region after region, the cutter up at the clearance between them: the region
    /// shrunk by the cutter's radius and the stock, then by every stepover more until nothing is left; at every level
    /// from the top down, each loop of every ring run from the innermost ring out - an outline with the cutter on its
    /// inside, an island with the cutter outside it - the way round the direction asks. The cutter goes down at an
    /// innermost loop - a ramp along it, a helix beside it, straight down - and crosses from ring to ring on the
    /// floor ([`Rooms::turns`]), one part of the pocket to its end before the next; it rises to the retract plane
    /// only to go down at another one, or where the floor it stands on does not lead on. With the stepover at most
    /// the radius, every place of the region the cutter can reach is cut.
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::NoRegions`] for no region; [`PocketRefusal::Input`] with [`InputRefusal::DeeperThanFlutes`],
    /// [`InputRefusal::StepoverPastRing`] or [`InputRefusal::StockPastTool`] for values the pocket cannot take;
    /// [`PocketRefusal::ToolTooBig`] where nothing of a region is left for the cutter;
    /// [`PocketRefusal::HelixTooWide`] for a helix that does not fit beside an innermost loop;
    /// [`PocketRefusal::TooManyRings`] for a stepover far too small; [`PocketRefusal::Input`] for too many passes;
    /// [`PocketRefusal::Offset`], [`PocketRefusal::PieceNotLaid`] and [`PocketRefusal::Move`] for a fault of the
    /// strategy.
    pub fn toolpath(&self) -> Result<Toolpath, PocketRefusal> {
        if self.regions.is_empty() {
            return Err(PocketRefusal::NoRegions);
        }
        self.tool.reaches(self.heights.depth()).map_err(PocketRefusal::Input)?;
        self.stepover.fits(self.tool).map_err(PocketRefusal::Input)?;
        let keep = self.tool.keeps_off(self.stock_to_leave).map_err(PocketRefusal::Input)?.mm;
        let levels = layers(self.heights, self.step_down).map_err(PocketRefusal::Input)?;
        let mut writer = ToolpathWriter::new(self.feeds);
        for region in self.regions {
            let rings = self.rings(region, keep)?;
            let visits = rings.turns(self.stepover.length()).ok_or(PocketRefusal::PieceNotLaid)?;
            let spurs = self.spurs(region, keep)?;
            let mut loops = Vec::new();
            for Visit { pieces, reach, .. } in visits {
                let circle = match (&reach, self.entry) {
                    (Reach::Down, Entry::Helix(helix)) => Self::circle(&rings, &pieces, helix)?,
                    (Reach::Down | Reach::Floor { .. } | Reach::Above { .. }, _) => Vec::new(),
                };
                loops.push(Ready { pieces: relieved(&pieces, &spurs), reach, circle });
            }
            self.cut(&mut writer, &loops, &levels).map_err(PocketRefusal::Move)?;
        }
        Ok(writer.finish())
    }

    /// The rooms of every ring of `region`, the outermost ring first: the region shrunk by `keep`, then by every
    /// stepover more. A piece of the region the ring round it clears whole has no loop of its own: one so narrow that
    /// no place of it stands further from that ring than the radius of the flat - a loop too small to go down a ramp
    /// along.
    fn rings(&self, region: &Region<T>, keep: f64) -> Result<Rooms<T>, PocketRefusal> {
        let mut rooms = Rooms::new();
        let cleared = 2.0 * (self.tool.flat_radius().mm - self.stepover.length().mm);
        for place in 0..=MOST_RINGS {
            let distance = keep + self.stepover.length().mm * f64::from(qymcad_value::count32(place));
            let shrunk = region.shrunk(Length::mm(distance)).map_err(PocketRefusal::Offset)?;
            if shrunk.is_empty() {
                if rooms.is_empty() {
                    return Err(PocketRefusal::ToolTooBig { diameter: self.tool.diameter().length() });
                }
                return Ok(rooms);
            }
            let mut ring = Vec::new();
            for region in shrunk {
                let across = region.outer.bounds().size();
                if !rooms.is_empty() && across.x.min(across.y) < cleared {
                    continue;
                }
                // an outline counter-clockwise has the material it bounds on its left; an island, turned the same way,
                // on its right
                let mut loops = vec![self.ring(&region.outer, Stand::Beside(OffsetSide::Left))?];
                for hole in &region.holes {
                    loops.push(self.ring(hole, Stand::Beside(OffsetSide::Right))?);
                }
                ring.push(Room { region, loops });
            }
            rooms.push_ring(ring);
        }
        Err(PocketRefusal::TooManyRings { most: qymcad_value::count32(MOST_RINGS) })
    }

    /// The cuts out of the inner corners of the loops along the walls of `region`, kept `keep` off them; none for
    /// corners left as the cutter leaves them.
    fn spurs(&self, region: &Region<T>, keep: f64) -> Result<Vec<Spur>, PocketRefusal> {
        if self.corners == InnerCorners::Rounded {
            return Ok(Vec::new());
        }
        let walls = Walls::of(std::iter::once(&region.outer).chain(&region.holes), keep);
        let mut spurs = Vec::new();
        for room in region.shrunk(Length::mm(keep)).map_err(PocketRefusal::Offset)? {
            let mut beside = |along: &Contour<T>, side| {
                let stand = Stand::Beside(side);
                let pieces = self.ring(along, stand)?;
                let air = stand.air(way_round(self.direction, self.spindle, stand));
                spurs.extend(air.into_iter().flat_map(|air| walls.spurs(&pieces, air)));
                Ok(())
            };
            beside(&room.outer, OffsetSide::Left)?;
            room.holes.iter().try_for_each(|hole| beside(hole, OffsetSide::Right))?;
        }
        Ok(spurs)
    }

    /// The circle `helix` goes down by beside the start of the innermost loop `pieces`, on the side of it where the
    /// walls leave room.
    fn circle(rings: &Rooms<T>, pieces: &[Piece], helix: HelixEntry) -> Result<Vec<Piece>, PocketRefusal> {
        let first = pieces.first().ok_or(PocketRefusal::PieceNotLaid)?;
        let (at, way) = (first.start(), first.way_at_start().ok_or(PocketRefusal::PieceNotLaid)?);
        let turning = [OffsetSide::Left, OffsetSide::Right]
            .into_iter()
            .map(|air| Turning::beside(Meet { at, way, air }, helix))
            .find(|turning| rings.hold(Round { centre: turning.centre, radius: helix.radius().mm }))
            .ok_or(PocketRefusal::HelixTooWide { radius: helix.radius() })?;
        turning.pieces().ok_or(PocketRefusal::PieceNotLaid)
    }

    /// The loop `along`, the cutter standing `stand` of it, run the way round the direction asks from the middle of its
    /// longest piece.
    fn ring(&self, along: &Contour<T>, stand: Stand) -> Result<Vec<Piece>, PocketRefusal> {
        let pieces = pieces_of(along).ok_or(PocketRefusal::PieceNotLaid)?;
        let pieces = match way_round(self.direction, self.spindle, stand) {
            Way::Along => pieces,
            Way::Against => reversed(&pieces).ok_or(PocketRefusal::PieceNotLaid)?,
        };
        begun_mid_longest(pieces, Closure::Closed).ok_or(PocketRefusal::PieceNotLaid)
    }

    /// The moves: to the clearance over the first loop, every loop of every level in its turn, up to the clearance.
    fn cut(&self, writer: &mut ToolpathWriter, loops: &[Ready], levels: &[Layer]) -> Result<(), MoveRefusal> {
        let clearance = self.heights.clearance();
        let Some(mut over) = loops.first().and_then(Ready::start) else { return Ok(()) };
        writer.push(rapid(MoveKind::Rapid, Point3::at(over, clearance))?)?;
        for &layer in levels {
            let mut at = None;
            for ready in loops {
                let Some(start) = ready.start() else { continue };
                self.enter(writer, &Entering { ready, start, at, layer })?;
                run(writer, Along { kind: MoveKind::Cut, pieces: &ready.pieces, z: layer.z })?;
                at = Some(start);
                over = start;
            }
            self.lift(writer, at)?;
        }
        writer.push(rapid(MoveKind::Retract, Point3::at(over, clearance))?)
    }

    /// The way onto a loop: down into the material, over the floor cut already, or from above at a place of that floor.
    fn enter(&self, writer: &mut ToolpathWriter, ask: &Entering<'_>) -> Result<(), MoveRefusal> {
        let Entering { ready, start, at, layer } = *ask;
        let retract = self.heights.retract();
        let across = |writer: &mut ToolpathWriter, to: Point2| {
            let line = Motion::Line { to: Point3::at(to, layer.z), feed: FeedRef::Cut };
            writer.push(Move::new(MoveKind::LeadIn, line)?)
        };
        match &ready.reach {
            Reach::Down => {
                self.lift(writer, at)?;
                writer.push(rapid(MoveKind::Rapid, Point3::at(start, retract))?)?;
                let Layer { above, z } = layer;
                let ramp_on = RampOn::Loop(&ready.pieces);
                go_down(writer, WayDown { at: start, above, z, entry: self.entry, circle: &ready.circle, ramp_on })
            }
            Reach::Floor { by } => {
                run(writer, Along { kind: MoveKind::LeadIn, pieces: by, z: layer.z })?;
                across(writer, start)
            }
            Reach::Above { from } => {
                self.lift(writer, at)?;
                writer.push(rapid(MoveKind::Rapid, Point3::at(*from, retract))?)?;
                plunge(writer, Point3::at(*from, layer.z))?;
                across(writer, start)
            }
        }
    }

    /// Up to the retract plane from where the cutter stands at a level, if it does.
    fn lift(&self, writer: &mut ToolpathWriter, at: Option<Point2>) -> Result<(), MoveRefusal> {
        match at {
            Some(at) => writer.push(rapid(MoveKind::Retract, Point3::at(at, self.heights.retract()))?),
            None => Ok(()),
        }
    }
}

/// A loop ready to be cut: relieved at its corners, with the way down into it.
struct Ready {
    /// The loop.
    pieces: Vec<Piece>,
    /// The way onto it.
    reach: Reach,
    /// The circle of the helix down beside its start; none for another way onto it.
    circle: Vec<Piece>,
}

impl Ready {
    /// Where the loop begins and ends.
    fn start(&self) -> Option<Point2> {
        self.pieces.first().map(|piece| piece.start())
    }
}

/// A loop about to be run at a level: where it begins, and where the cutter stands at that level, if it does.
#[derive(Clone, Copy)]
struct Entering<'a> {
    ready: &'a Ready,
    start: Point2,
    at: Option<Point2>,
    layer: Layer,
}

/// Why a pocket was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PocketRefusal {
    /// No region was given.
    NoRegions,
    /// Nothing of the region is left for a cutter of this diameter.
    ToolTooBig {
        /// The diameter.
        diameter: Length,
    },
    /// The helix down beside an innermost loop cuts into a wall or an island.
    HelixTooWide {
        /// The radius of the helix.
        radius: Length,
    },
    /// More rings than a pocket is cleared by: a stepover far too small.
    TooManyRings {
        /// The most.
        most: u32,
    },
    /// A value refused as an input.
    Input(InputRefusal),
    /// The region was not offset.
    Offset(OffsetRefusal),
    /// A ring was not laid as pieces: a fault of the strategy.
    PieceNotLaid,
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}
