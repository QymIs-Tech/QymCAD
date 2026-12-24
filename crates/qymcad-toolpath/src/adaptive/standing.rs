//! The clearing of a room where material stands in places only: a block with a part in it seen at a level, what an
//! operation before left. The cutter comes in from beside the material where it can and down into it where it cannot,
//! and runs only where something stands. The one job owned here: the plan of such a room, by rings or adaptive, and
//! its moves at its level.

use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Point2, Point3, Span2};

use super::planner::{Planner, Walking};
use super::walk::{Reached, Sheet, Touched};
use super::{LaidAt, Plan, Stretch};
use crate::cut::Layer;
use crate::entry::plunge;
use crate::pocket::PocketRefusal;
use crate::rings::{NotTurned, PocketWalls, Room, Visit};
use crate::{ClearBy, MoveRefusal, PocketJob, ToolpathWriter};

/// The longest stretch of air a loop is run through at the feed, in diameters of the cutter: over a longer one the
/// cutter goes straight, or up and over.
const BRIDGED: f64 = 2.0;

/// What stands in a room and how its rings go.
#[derive(Clone, Copy)]
pub(crate) struct Stands<'a, T: Copy> {
    /// Whether material stands over the level at a place.
    pub(crate) at: &'a dyn Fn(Point2) -> bool,
    /// The box of the plane it stands in: past it all is air.
    pub(crate) over: Span2,
    /// How far off its axis the cutter leaves the floor clear: past it the round of its corner leaves a ridge.
    pub(crate) clears: Length,
    /// The way the rings go through it.
    pub(crate) rings: RingsGo,
    /// The first of the rings shrunk already ([`PocketJob::rings`]); none where the plan shrinks them all.
    pub(crate) ahead: &'a [Vec<Region<T>>],
    /// The thinnest layer on the walls that is cut, at most half the radius of the cutter; none (0) where every one is.
    pub(crate) ignored: Length,
}

/// The rings of a room to be run.
#[derive(Clone, Copy)]
struct Ringed<'a, T: Copy> {
    room: &'a Region<T>,
    go: RingsGo,
    /// Those shrunk already.
    ahead: &'a [Vec<Region<T>>],
}

/// What a room holds for the cutter.
pub(crate) enum Standing {
    /// Its plan.
    Planned(Plan),
    /// Nothing but a layer too thin to be cut.
    TooThin,
    /// Material no way of the cutter gets to.
    NotReached,
}

/// Which ring of a room is cut first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RingsGo {
    /// The innermost, those along the walls last.
    Outward,
    /// The outermost: a room with no wall, all of it open.
    Inward,
}

/// Where a level is come to from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LevelFrom {
    /// From over the top, up from where the cutter stands, if it does.
    Above(Option<Point2>),
    /// From over the start of the plan, down where the cutter stands already.
    OverStart,
}

impl Plan {
    /// Where the cutter comes to run it.
    pub(crate) fn begins(&self) -> Option<Point2> {
        self.every.first().and_then(Stretch::start)
    }

    /// Whether it goes down into the material where it begins, rather than beside it.
    pub(crate) fn sinks(&self) -> bool {
        matches!(self.every.first(), Some(Stretch::Down(_)))
    }
}

impl<T: Copy> PocketJob<'_, T> {
    /// THE PLAN OF THE ROOM `room` OF THE CENTRE OF THE CUTTER, cleared of what `stands` in it: by rings
    /// ([`Planner::laps`]) or by the adaptive walk and the stretches along its walls that took something. An adaptive
    /// clearing with no room for the circle down is cleared by rings, gone down into along one of them.
    ///
    /// # Errors
    ///
    /// The refusals of [`PocketJob::toolpath`] for one region.
    pub(crate) fn plan_standing(&self, room: &Region<T>, stands: Stands<'_, T>) -> Result<Standing, PocketRefusal> {
        let radius = self.tool.radius();
        let walls = self.room(room.clone())?;
        // a layer as thin on a wall stands past the reach of a cutter that much smaller run along the same walls
        let paint = Length::mm(radius.mm - stands.ignored.mm.min(radius.mm / 2.0));
        let sheet = Sheet::standing(&walls, Reached { over: stands.over, radius, paint }, stands.at)
            .map_err(|_| PocketRefusal::PieceNotLaid)?;
        let Some(sheet) = sheet.map(|sheet| sheet.cleared_within(stands.clears)) else { return Ok(Standing::TooThin) };
        if sheet.area() <= 0.0 {
            return Ok(Standing::TooThin);
        }
        let step = self.stepover.length().mm.min(radius.mm * super::STEP_OF_RADIUS).max(2.0 * sheet.cell());
        let centres = std::slice::from_ref(room);
        let walking = Walking { load: 0.0, step, material: self.material(), circle: self.circle_down() };
        let ringed = Ringed { room, go: stands.rings, ahead: stands.ahead };
        let every = match self.clearing {
            ClearBy::Rings => self.by_laps(Planner::new(sheet, centres, walking), ringed)?,
            ClearBy::Adaptive => {
                let load = self.load_of(sheet.area(), Length::mm(step))?;
                let planner = Planner::new(sheet.clone(), centres, Walking { load, ..walking });
                match self.by_walk(planner, room, &walls) {
                    Err(PocketRefusal::HelixTooWide { .. } | PocketRefusal::NoRoomToEnter { .. }) => {
                        self.by_laps(Planner::new(sheet, centres, walking), ringed)?
                    }
                    walked => walked?,
                }
            }
        };
        if every.is_empty() {
            return Ok(Standing::NotReached);
        }
        Ok(Standing::Planned(Plan { every, last: Vec::new(), back: None }))
    }

    /// The stretches of the adaptive walk of `planner`, those along the walls of `walls` that took something, and those
    /// of the rings of `room` where a round corner left a ridge.
    fn by_walk(
        &self,
        mut planner: Planner<'_, T>,
        room: &Region<T>,
        walls: &Room<T>,
    ) -> Result<Vec<Stretch>, PocketRefusal> {
        // read before the walk: what it takes off a wall is what the ring along the wall smooths
        let along: Vec<Touched> = walls.loops.iter().map(|wall| planner.touched(wall, self.bridged())).collect();
        let mut every = planner.walk(self.entry)?;
        for (wall, touched) in walls.loops.iter().zip(along) {
            planner.lap(wall.clone(), None, touched, &mut every);
        }
        if planner.leaves_ridges() {
            every.append(&mut self.by_laps(planner, Ringed { room, go: RingsGo::Outward, ahead: &[] })?);
        }
        Ok(every)
    }

    /// The stretches of the rings of a room in their turn.
    fn by_laps(&self, mut planner: Planner<'_, T>, of: Ringed<'_, T>) -> Result<Vec<Stretch>, PocketRefusal> {
        let Ringed { room, go, ahead } = of;
        let rings = self.rings(room, 0.0, ahead)?;
        let visits = match go {
            RingsGo::Outward => rings.turns(PocketWalls::All, None).map_err(|cause| match cause {
                NotTurned::NotLaid => PocketRefusal::PieceNotLaid,
                NotTurned::NoLead => PocketRefusal::LeadHitsWall,
            })?,
            RingsGo::Inward => rings.inward().ok_or(PocketRefusal::PieceNotLaid)?,
        };
        let mut every = Vec::new();
        for Visit { lap, floor, .. } in visits {
            let touched = planner.touched(&lap.pieces, self.bridged());
            planner.lap(lap.pieces, floor, touched, &mut every);
        }
        Ok(every)
    }

    /// The longest stretch of air a loop is run through, mm.
    fn bridged(&self) -> f64 {
        self.tool.diameter().length().mm * BRIDGED
    }

    /// THE MOVES OF `plan` AT THE LEVEL OF `layer`, come to `from`; where the cutter stands after them.
    ///
    /// # Errors
    ///
    /// The refusal of a move: a fault of the strategy.
    pub(crate) fn lay_level(
        &self,
        writer: &mut ToolpathWriter,
        plan: &Plan,
        layer: Layer,
        from: LevelFrom,
    ) -> Result<Option<Point2>, MoveRefusal> {
        let standing = match from {
            LevelFrom::Above(standing) => standing,
            LevelFrom::OverStart => {
                let Some((first, rest)) = plan.every.split_first() else { return Ok(None) };
                let standing = match first {
                    Stretch::Down(round) => self.round_down(writer, round, layer)?,
                    Stretch::Over(to) | Stretch::Above(to) => {
                        plunge(writer, Point3::at(*to, layer.z))?;
                        Some(*to)
                    }
                    Stretch::Cut(_) | Stretch::Ring(_) | Stretch::Course(_) => {
                        return self.stretches(writer, &plan.every, LaidAt { layer, standing: None });
                    }
                };
                return self.stretches(writer, rest, LaidAt { layer, standing });
            }
        };
        self.stretches(writer, &plan.every, LaidAt { layer, standing })
    }
}
