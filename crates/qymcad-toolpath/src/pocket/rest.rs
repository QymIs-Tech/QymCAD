//! THE POCKET BY THE REST: a pocket cleared of what the operations before left in it alone - the corners and the necks
//! a bigger cutter did not reach, the wall it left stock on, a floor it did not come down to. The one job owned here:
//! the rooms of a pocket at its levels handed to the clearing against a stock ([`StockRooms`]), and what a pocket asks
//! beside that the rest does not do.

use qymcad_curve2::arrange::Region;
use qymcad_math::{Box2, Length};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};

use super::{PocketJob, PocketRefusal};
use crate::cut::layers;
use crate::stock_rooms::{PAST_STOCK, Planned, RoomAsk, RoomAt, RoomsRefusal, StockRooms, wanted};
use crate::{BlockLeft, Compensation, InnerCorners, RoughOrder, RoughPath, ToolpathWriter};

/// A 2D pocket cleared of what stands in it.
#[derive(Clone, Copy, Debug)]
pub struct RestPocket<'a, T: Copy> {
    /// The pocket.
    pub pocket: PocketJob<'a, T>,
    /// The stock as the operations before left it, in the axes of the pocket.
    pub stock: &'a BlockLeft,
    /// The thinnest layer on a wall that is cut, along the level: the cell of the stock, under which a step of its grid
    /// reads as material left.
    pub ignored: Length,
}

/// What a pocket asks that the rest does not do: it runs over stretches of rings, not round whole ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestBar {
    /// A last ring at the full depth.
    Finish,
    /// Leads onto the walls and off them.
    Leads,
    /// Relieved inner corners.
    Relief,
    /// Walls told to the controller.
    Compensation,
}

/// Why a pocket by the rest was not laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RestRefusal {
    /// The operations before left nothing in the pocket this cutter would take.
    NothingLeft,
    /// Material stands in it, and the cutter gets into none of it.
    NotReached {
        /// The diameter of the cutter.
        diameter: Length,
        /// How many rooms of it there are.
        rooms: usize,
    },
    /// The pocket asks what the rest does not do.
    Bars {
        /// What.
        what: RestBar,
    },
    /// Given up as asked.
    Stopped,
    /// The pocket itself is refused.
    Pocket(PocketRefusal),
}

impl From<RoomsRefusal> for RestRefusal {
    fn from(refusal: RoomsRefusal) -> RestRefusal {
        match refusal {
            RoomsRefusal::Stopped => RestRefusal::Stopped,
            RoomsRefusal::Pocket(refusal) => RestRefusal::Pocket(refusal),
            RoomsRefusal::Input(refusal) => RestRefusal::Pocket(PocketRefusal::Input(refusal)),
            RoomsRefusal::Move(refusal) => RestRefusal::Pocket(PocketRefusal::Move(refusal)),
        }
    }
}

impl Said for RestRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            RestRefusal::NothingLeft => Phrase::new(key!("toolpath-rest-nothing-left")),
            RestRefusal::NotReached { diameter, .. } => {
                Phrase::new(key!("toolpath-rest-not-reached")).with("diameter", Arg::length(diameter.mm))
            }
            RestRefusal::Bars { what: RestBar::Finish } => Phrase::new(key!("toolpath-rest-no-finish")),
            RestRefusal::Bars { what: RestBar::Leads } => Phrase::new(key!("toolpath-rest-no-leads")),
            RestRefusal::Bars { what: RestBar::Relief } => Phrase::new(key!("toolpath-rest-no-relief")),
            RestRefusal::Bars { what: RestBar::Compensation } => Phrase::new(key!("toolpath-rest-no-compensation")),
            RestRefusal::Stopped => Phrase::new(key!("toolpath-stopped")),
            RestRefusal::Pocket(cause) => cause.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            RestRefusal::NothingLeft
            | RestRefusal::NotReached { .. }
            | RestRefusal::Bars { .. }
            | RestRefusal::Stopped => Tone::Refusal,
            RestRefusal::Pocket(cause) => cause.tone(),
        }
    }
}

impl<T: Copy> RestPocket<'_, T> {
    /// THE TOOLPATH OF THE REST: at every level from the top down, room after room, the cutter taken only to where
    /// material stands in the reach of the pocket; one hollow to its bottom before the next. The stock is sunk under
    /// every room as it is planned, so a level finds what the one over it left.
    ///
    /// # Errors
    ///
    /// [`RestRefusal`], one for each value or shape it does not take; [`RestRefusal::Stopped`] once `stopped`, asked
    /// at every level of every room, says so.
    pub fn toolpath(&self, stopped: &dyn Fn() -> bool) -> Result<RoughPath, RestRefusal> {
        self.barred()?;
        let rooms = self.clearing();
        let planned = self.planned(rooms, stopped)?;
        let unreached = planned.unreached();
        if planned.nodes.is_empty() {
            return Err(if unreached > 0 {
                RestRefusal::NotReached { diameter: self.pocket.tool.diameter().length(), rooms: unreached }
            } else {
                RestRefusal::NothingLeft
            });
        }
        let mut writer = ToolpathWriter::new(self.pocket.feeds);
        rooms.write(&mut writer, &planned.nodes, stopped)?;
        Ok(RoughPath { path: writer.finish(), unreached })
    }

    /// Every room of every region planned, level after level from the top.
    fn planned(&self, rooms: StockRooms, stopped: &dyn Fn() -> bool) -> Result<Planned, RestRefusal> {
        let job = &self.pocket;
        let input = |refusal| RestRefusal::Pocket(PocketRefusal::Input(refusal));
        let levels = layers(job.heights, job.step_down).map_err(input)?;
        let mut left = self.stock.clone();
        let mut planned = Planned::default();
        let free = self.rooms(stopped)?;
        let past = Length::mm(PAST_STOCK * job.tool.radius().mm);
        let mut turn = 0;
        for (level, layer) in levels.into_iter().enumerate() {
            for room in &free {
                wanted(stopped)?;
                let Box2::Spanned(over) = room.outer.bounds().grown(past) else { continue };
                let ask = RoomAsk { room, z: layer.z, over };
                // two copies may overlap: what one room takes the next one is planned without, so near ones keep their
                // turn at one level as well
                rooms.plan_room(&mut left, &mut planned, RoomAt { ask, level, turn })?;
                turn += 1;
            }
        }
        Ok(planned)
    }

    /// Where the centre of the cutter may stand in the pocket, region after region.
    fn rooms(&self, stopped: &dyn Fn() -> bool) -> Result<Vec<Region<()>>, RestRefusal> {
        let job = &self.pocket;
        let input = |refusal| RestRefusal::Pocket(PocketRefusal::Input(refusal));
        if job.regions.is_empty() {
            return Err(RestRefusal::Pocket(PocketRefusal::NoRegions));
        }
        job.tool.reaches(job.heights.depth()).map_err(input)?;
        job.stepover.fits(job.tool).map_err(input)?;
        let keep = job.tool.keeps_off(job.stock_to_leave).map_err(input)?;
        let mut rooms = Vec::new();
        for region in job.regions {
            wanted(stopped)?;
            let centres = region.shrunk(keep).map_err(|cause| RestRefusal::Pocket(PocketRefusal::Offset(cause)))?;
            if centres.is_empty() {
                return Err(RestRefusal::Pocket(PocketRefusal::ToolTooBig { diameter: job.tool.diameter().length() }));
            }
            rooms.extend(centres.iter().map(Region::untagged));
        }
        Ok(rooms)
    }

    /// Whether the pocket asks what the rest does not do.
    fn barred(&self) -> Result<(), RestRefusal> {
        let bars = |what| Err(RestRefusal::Bars { what });
        let job = &self.pocket;
        if job.finish.is_some() {
            return bars(RestBar::Finish);
        }
        if !job.leads.is_direct() {
            return bars(RestBar::Leads);
        }
        if job.compensation != Compensation::InComputer {
            return bars(RestBar::Compensation);
        }
        match job.corners {
            InnerCorners::Rounded => Ok(()),
            InnerCorners::Relieved => bars(RestBar::Relief),
        }
    }

    /// How its rooms are cleared.
    fn clearing(&self) -> StockRooms {
        let job = &self.pocket;
        StockRooms {
            tool: job.tool,
            heights: job.heights,
            step_down: job.step_down,
            stepover: job.stepover,
            clearing: job.clearing,
            entry: job.entry,
            feeds: job.feeds,
            direction: job.direction,
            spindle: job.spindle,
            order: RoughOrder::ByRegion,
            between: job.between,
            ignored: self.ignored,
        }
    }
}
