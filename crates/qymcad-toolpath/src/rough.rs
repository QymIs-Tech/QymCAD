//! THE ROUGHING OF A PART BY LAYERS: the stock taken away level by level down to what is left on the part, round it and
//! in its hollows alike. At every level the centre of the cutter may stand where its tip rests on nothing of the part
//! at that height ([`Dropped::free_at`]); each such room is cleared of the material that stands in it by the rings or
//! the adaptive walk of the 2D pocket ([`StockRooms`]). The one job owned here: which rooms are cleared and at which
//! levels ([`levels`]).

mod ahead;
mod levels;
mod rings_ahead;

use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Span2, tol};
use qymcad_threads::Handed;

use crate::adaptive::Standing;
use crate::input::positive;
use crate::link::{TooHigh, under_flight};
use crate::stock_rooms::{Begun, Looked, Planned, RoomsRefusal, StockRooms, Weighed};
use crate::{
    Between, BlockLeft, ClearBy, Direction, Dropped, EndMill, Entry, FeedTable, FreeAsk, Heights, InputRefusal, Leave,
    MoveRefusal, PocketRefusal, SpindleTurn, StepDown, Stepover, Surface, SurfaceRefusal, Toolpath, ToolpathWriter,
};
use ahead::{Descent, Found, Place};
use levels::{LevelAsk, levels};

/// Whether the level floors of the part are given levels of their own. Kept by the record of an operation in the
/// document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FlatLevels {
    /// Every floor the flat of the cutter stands on is cut at its height and what is left on it.
    #[default]
    Cut,
    /// The levels of the step down alone.
    Passed,
}

/// Which room is cut next. Kept by the record of an operation in the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RoughOrder {
    /// One hollow or side of the part to its bottom before the next: the shortest way through the air.
    #[default]
    ByRegion,
    /// Every room of a level before the next level: thin walls are cut down on both sides alike.
    ByDepth,
}

/// A roughing by layers asked, in the axes of the setup.
#[derive(Clone, Copy, Debug)]
pub struct RoughJob<'a> {
    /// The part.
    pub part: &'a Surface,
    /// The stock as the operation finds it: the untouched block, or what the ones before left.
    pub stock: &'a BlockLeft,
    /// The thinnest layer left on a wall by the operations before that is cut, along the level; none (0) for a stock no
    /// operation cut.
    pub ignored: Length,
    /// The cutter.
    pub tool: EndMill,
    /// The heights: the top of what is cut, the bottom the lowest level.
    pub heights: Heights,
    /// How deep each level cuts below the one before.
    pub step_down: StepDown,
    /// How far apart the steps are left on a slope between two levels, cut from the lower one up; `None` for the steps
    /// of the levels alone.
    pub fine_step: Option<StepDown>,
    /// Whether the level floors have levels of their own.
    pub flats: FlatLevels,
    /// How far each pass stands from the one before; of an adaptive clearing its load.
    pub stepover: Stepover,
    /// By rings or adaptive.
    pub clearing: ClearBy,
    /// What is left on the part.
    pub leave: Leave,
    /// How far the rooms read off the part may stray from it: into what is left of it, never past it on a leave as
    /// thick.
    pub tolerance: Length,
    /// How the cutter goes down where no side of the material is open.
    pub entry: Entry,
    /// The feeds the moves name.
    pub feeds: FeedTable,
    /// Climb or conventional.
    pub direction: Direction,
    /// The way the spindle turns.
    pub spindle: SpindleTurn,
    /// Which room is cut next.
    pub order: RoughOrder,
    /// Whether the cutter goes over a floor just cleared to the next room or up every time.
    pub between: Between,
}

/// A roughing laid.
#[derive(Clone, Debug, PartialEq)]
pub struct RoughPath {
    /// Its moves.
    pub path: Toolpath,
    /// How many rooms with material in them the cutter did not get into.
    pub unreached: usize,
}

/// Why a roughing was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoughRefusal {
    /// Nothing of the stock stands over what is left on the part between the heights.
    NothingToCut,
    /// Material stands, and the cutter gets into none of it.
    NotReached {
        /// The diameter of the cutter.
        diameter: Length,
    },
    /// The steps between the levels are no finer than the levels.
    FineStepPastStep {
        /// The fine step asked.
        fine: Length,
        /// The step down.
        step: Length,
    },
    /// The levels, those of the floors and the fine steps with them, are more than a roughing is cut by.
    TooManyLevels {
        /// The most.
        most: u32,
    },
    /// The passes stand so far apart that the round of the tip leaves high ridges between them.
    StepoverLeavesRidges {
        /// The stepover asked.
        stepover: Length,
        /// The most taken by this cutter at this step down.
        most: Length,
    },
    /// The part stands as high as the height the cutter feeds from: a rapid would go through it.
    PartOverRetract {
        /// The highest the tip runs over it, Z.
        part: f64,
        /// The height the cutter feeds from, Z.
        feed: f64,
    },
    /// Given up as asked.
    Stopped,
    /// The part was not read at a level.
    Surface(SurfaceRefusal),
    /// A room was not cleared.
    Pocket(PocketRefusal),
    /// A value refused as an input.
    Input(InputRefusal),
    /// A move was refused: a fault of the strategy.
    Move(MoveRefusal),
}

impl RoughJob<'_> {
    /// THE ROUGHING LAID: at every level, from the top down, every room where the tip may stand that holds material,
    /// cleared; between two levels, from the lower one up, the floors of the part and the fine steps on its slopes.
    /// The material round the part is come into from beside the stock, a closed hollow by the entry asked.
    ///
    /// # Errors
    ///
    /// [`RoughRefusal`], one for each value or shape it does not take; [`RoughRefusal::Stopped`] once `stopped`, asked
    /// at every level and every room, says so.
    pub fn toolpath(&self, stopped: &dyn Fn() -> bool) -> Result<RoughPath, RoughRefusal> {
        self.checked()?;
        let rooms = self.clearing();
        let planned = self.planned(rooms, stopped)?;
        let unreached = planned.unreached();
        if planned.nodes.is_empty() {
            return Err(if unreached > 0 {
                RoughRefusal::NotReached { diameter: self.tool.diameter().length() }
            } else {
                RoughRefusal::NothingToCut
            });
        }
        let part = self.over_part(rooms)?;
        under_flight(&part, self.heights)
            .map_err(|TooHigh { part, feed }| RoughRefusal::PartOverRetract { part, feed })?;
        let mut writer = ToolpathWriter::new(self.feeds);
        rooms.write(&mut writer, &planned.nodes, stopped)?;
        Ok(RoughPath { path: writer.finish(), unreached })
    }

    /// How its rooms are cleared.
    fn clearing(&self) -> StockRooms {
        StockRooms {
            tool: self.tool,
            heights: self.heights,
            step_down: self.step_down,
            stepover: self.stepover,
            clearing: self.clearing,
            entry: self.entry,
            feeds: self.feeds,
            direction: self.direction,
            spindle: self.spindle,
            order: self.order,
            between: self.between,
            ignored: self.ignored,
        }
    }

    /// The values checked against each other.
    fn checked(&self) -> Result<(), RoughRefusal> {
        let step = self.step_down.length();
        self.tool.reaches(step).map_err(RoughRefusal::Input)?;
        for leave in [self.leave.side, self.leave.floor] {
            if !(leave.mm == 0.0 || positive(leave.mm)) {
                return Err(RoughRefusal::Input(InputRefusal::LeaveBelowZero { leave }));
            }
        }
        if let Some(fine) = self.fine_step.map(StepDown::length).filter(|fine| fine.mm >= step.mm) {
            return Err(RoughRefusal::FineStepPastStep { fine, step });
        }
        let most = self.clearing().clears();
        let stepover = self.stepover.length();
        if stepover.mm > most.mm + tol::SAME_POINT.mm {
            return Err(RoughRefusal::StepoverLeavesRidges { stepover, most });
        }
        Ok(())
    }

    /// The cutter over the part with what it leaves on it.
    fn over_part(&self, rooms: StockRooms) -> Result<Dropped<'_>, RoughRefusal> {
        Dropped::new(self.part, rooms.cutter(), self.leave).map_err(RoughRefusal::Surface)
    }

    /// EVERY ROOM PLANNED, level after level. The stock is sunk under each room as it is planned, so the next one finds
    /// what is left of it: what no room reached - over the part, in a nook - stands on.
    ///
    /// Rooms are looked at ahead, each as if those before it were cut, and planned abreast on the threads of the part;
    /// after one the cutter does not get into the look ahead is thrown away and taken again from the stock as it
    /// stands, so the plans are those of one room after another.
    fn planned(&self, rooms: StockRooms, stopped: &dyn Fn() -> bool) -> Result<Planned, RoughRefusal> {
        let ask = LevelAsk {
            heights: self.heights,
            step: self.step_down,
            fine: self.fine_step,
            floors: match self.flats {
                FlatLevels::Cut => Some(self.leave.floor),
                FlatLevels::Passed => None,
            },
            least_floor: std::f64::consts::PI * self.tool.flat_radius().mm.powi(2),
        };
        let levels = levels(ask, self.part)?;
        let part = self.over_part(rooms)?;
        let read = self.levels_ahead(&levels, &part, stopped)?;
        let descent = Descent { levels, part, rooms, read };
        let mut planned = Planned::default();
        let mut place = Place::first(self.stock.clone());
        loop {
            let found = self.look_ahead(&descent, place.clone(), stopped)?;
            if found.is_empty() {
                return Ok(planned);
            }
            let plans = self.plans(&found, rooms, stopped)?;
            place = settled(rooms, &mut planned, place, Ahead { found, plans })?;
        }
    }

    /// The plans of the rooms `found` ahead, each in its place, made on the threads of the part, the widest first;
    /// `None` for a room of no place.
    fn plans(
        &self,
        found: &[Found],
        rooms: StockRooms,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Option<Result<Standing, RoomsRefusal>>>, RoughRefusal> {
        let begun = self.rings_ahead(found, rooms, stopped)?;
        let ready: Vec<Ready<'_>> = found.iter().zip(begun).map(|(found, begun)| Ready { found, begun }).collect();
        let weight = |one: &Ready<'_>| one.found.around();
        let plan = |one: &Ready<'_>| {
            let at = one.found.at()?;
            Some(rooms.plan(at.ask, &one.found.looked, one.begun.as_ref()))
        };
        self.part.abreast(&ready, Handed::Heaviest(&weight), stopped, plan).ok_or(RoughRefusal::Stopped)
    }

    /// Where the centre of the cutter may stand over `part` with its tip at the level of `at`.
    fn free_at(
        &self,
        part: &Dropped<'_>,
        at: FreeAt,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Region<()>>, RoughRefusal> {
        let FreeAt { z, over } = at;
        // a third of the tolerance goes to a coarser edge
        let off = Length::mm(self.tolerance.mm / 3.0);
        let ask = FreeAsk { z, over, tolerance: Length::mm(self.tolerance.mm - off.mm) };
        part.free_drawn(ask, off, stopped).map_err(RoughRefusal::from)
    }
}

/// The rooms looked at ahead and their plans, each in its place.
struct Ahead {
    found: Vec<Found>,
    plans: Vec<Option<Result<Standing, RoomsRefusal>>>,
}

/// The rooms `ahead` of `place` taken into `planned` one after another, up to the first whose plan leaves the stock
/// another than it was looked at with: the place to look on from.
fn settled(rooms: StockRooms, planned: &mut Planned, mut place: Place, ahead: Ahead) -> Result<Place, RoughRefusal> {
    for (mut found, standing) in ahead.found.into_iter().zip(ahead.plans) {
        let Some(standing) = standing.transpose()? else { continue };
        let looked = std::mem::replace(&mut found.looked, Looked::Clear);
        let sinks = looked.sunk().is_some();
        let Some(at) = found.at() else { continue };
        let sunk = rooms.settle(planned, at, Weighed { looked, standing });
        let as_looked = sunk.is_some() == sinks;
        place = Place::past(&found, sunk.unwrap_or(place.stock));
        if !as_looked {
            break;
        }
    }
    Ok(place)
}

/// A room to be planned, begun where its rings were shrunk ahead.
struct Ready<'a> {
    found: &'a Found,
    begun: Option<Begun>,
}

/// A level the rooms are read at, and the box they are read in.
#[derive(Clone, Copy)]
struct FreeAt {
    z: f64,
    over: Span2,
}

impl From<SurfaceRefusal> for RoughRefusal {
    fn from(refusal: SurfaceRefusal) -> RoughRefusal {
        match refusal {
            SurfaceRefusal::Stopped => RoughRefusal::Stopped,
            other @ (SurfaceRefusal::NoTriangles
            | SurfaceRefusal::NotFinite { .. }
            | SurfaceRefusal::NoCutter
            | SurfaceRefusal::NoTolerance
            | SurfaceRefusal::NoBox
            | SurfaceRefusal::TooFine { .. }
            | SurfaceRefusal::LoopOpen
            | SurfaceRefusal::LoopNotLaid { .. }) => RoughRefusal::Surface(other),
        }
    }
}

impl From<RoomsRefusal> for RoughRefusal {
    fn from(refusal: RoomsRefusal) -> RoughRefusal {
        match refusal {
            RoomsRefusal::Stopped => RoughRefusal::Stopped,
            RoomsRefusal::Pocket(refusal) => RoughRefusal::Pocket(refusal),
            RoomsRefusal::Input(refusal) => RoughRefusal::Input(refusal),
            RoomsRefusal::Move(refusal) => RoughRefusal::Move(refusal),
        }
    }
}
