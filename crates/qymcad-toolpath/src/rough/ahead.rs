//! The rooms of a roughing looked at ahead: level after level, each room as if those before it were cut. The one job
//! owned here: which room comes next and what the stock holds for it by then, so many are planned at once.

use std::sync::Arc;

use qymcad_curve2::arrange::Region;
use qymcad_math::{Box2, Length, Span2};
use qymcad_threads::Handed;

use super::{FreeAt, RoughJob, RoughRefusal};
use crate::stock_rooms::{Looked, PAST_STOCK, RoomAsk, RoomAt, StockRooms, clear_at, wanted};
use crate::{BlockLeft, Dropped};

/// The most tiles of the stock held for the rooms looked at ahead, 16 KiB each: half a gigabyte. The wide room of a
/// level of a relief of 500 mm is planned in 3.5 s and the rest of the level in as much together, so the levels are
/// planned abreast, all twenty of them at once; that relief holds 5000 tiles for them.
const TILES_AHEAD: usize = 32_768;

/// What a roughing goes down by.
pub(super) struct Descent<'a> {
    /// The levels, from the top.
    pub(super) levels: Vec<f64>,
    /// The cutter over the part.
    pub(super) part: Dropped<'a>,
    /// How the rooms are cleared.
    pub(super) rooms: StockRooms,
    /// The levels read ahead of the stock, by their places; `None` for one read when its turn comes.
    pub(super) read: Vec<Option<Arc<Level>>>,
}

/// The rooms of a level.
pub(super) struct Level {
    /// Its place among the levels.
    number: usize,
    z: f64,
    /// The box they were read in.
    over: Span2,
    rooms: Vec<Region<()>>,
}

/// Where the look ahead goes on from.
#[derive(Clone)]
pub(super) struct Place {
    /// The stock with every room before it cut.
    pub(super) stock: BlockLeft,
    /// The level its rooms are read of; `None` before the first.
    level: Option<Arc<Level>>,
    /// Which level is read next.
    next_level: usize,
    /// Which room of the level is looked at next.
    next_room: usize,
}

/// A room looked at.
pub(super) struct Found {
    /// What the stock holds for it.
    pub(super) looked: Looked,
    level: Arc<Level>,
    room: usize,
}

impl Place {
    /// Before the first level of the untouched `stock`.
    pub(super) fn first(stock: BlockLeft) -> Place {
        Place { stock, level: None, next_level: 0, next_room: 0 }
    }

    /// After the room `found`, over the stock it left.
    pub(super) fn past(found: &Found, stock: BlockLeft) -> Place {
        Place {
            stock,
            level: Some(Arc::clone(&found.level)),
            next_level: found.level.number + 1,
            next_room: found.room + 1,
        }
    }
}

impl Found {
    /// The room.
    pub(super) fn at(&self) -> Option<RoomAt<'_>> {
        let Level { number, z, over, .. } = *self.level;
        let room = self.level.rooms.get(self.room)?;
        Some(RoomAt { ask: RoomAsk { room, z, over }, level: number, turn: number })
    }

    /// How long its outer wall is, mm: how much work it is beside the others.
    pub(super) fn around(&self) -> f64 {
        self.at().map_or(0.0, |at| at.ask.room.outer.length())
    }
}

impl RoughJob<'_> {
    /// THE NEXT ROOMS WITH MATERIAL IN THEM from `place` on, as many as [`TILES_AHEAD`] lets the stock be held for, and
    /// one alone where there are no threads to plan more: none once every level is passed.
    pub(super) fn look_ahead(
        &self,
        descent: &Descent<'_>,
        mut place: Place,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Found>, RoughRefusal> {
        let most = if self.part.threads().is_some() { TILES_AHEAD } else { 1 };
        let mut held = 0;
        let mut found = Vec::new();
        while held < most {
            wanted(stopped)?;
            let level = place.level.as_ref().filter(|level| place.next_room < level.rooms.len()).map(Arc::clone);
            let Some(level) = level else {
                let Some(z) = descent.levels.get(place.next_level).copied() else { break };
                let level =
                    self.level(descent, &place.stock, NumberedLevel { number: place.next_level, z }, stopped)?;
                place.level = level;
                place.next_level += 1;
                place.next_room = 0;
                continue;
            };
            let mut next = Found { looked: Looked::Clear, level, room: place.next_room };
            place.next_room += 1;
            let Some(at) = next.at() else { continue };
            let looked = descent.rooms.look(&place.stock, at.ask, self.part.threads())?;
            if matches!(looked, Looked::Clear) {
                continue;
            }
            if let Some(sunk) = looked.sunk() {
                held += sunk.tiles_apart(&place.stock).max(1);
                place.stock = sunk.clone();
            }
            next.looked = looked;
            found.push(next);
        }
        Ok(found)
    }

    /// THE LEVELS `levels` READ AHEAD, all at once on the threads of the part, each over what of the untouched stock
    /// stands over it: the rooms of a level are told by the part and that box alone, and a level under all those before
    /// it is come to with the stock over it as it was. One come to with less of it is read again. None is read ahead
    /// where there are no threads. Level after level a relief of 500 mm leaves half the threads idle. `stopped` is
    /// asked between the levels: one in hand is read to its end.
    pub(super) fn levels_ahead(
        &self,
        levels: &[f64],
        part: &Dropped<'_>,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Option<Arc<Level>>>, RoughRefusal> {
        if self.part.threads().is_none() {
            return Ok(levels.iter().map(|_| None).collect());
        }
        let mut lowest = f64::INFINITY;
        let asked: Vec<Option<NumberedLevel>> = levels
            .iter()
            .enumerate()
            .map(|(number, z)| {
                let under = *z < lowest;
                lowest = lowest.min(*z);
                under.then_some(NumberedLevel { number, z: *z })
            })
            .collect();
        // one refused is read again in its turn, and refused there
        let read = |at: &Option<NumberedLevel>| {
            let at = (*at)?;
            let over = self.over(self.stock, at.z)?;
            self.read(part, at, over, &|| false).ok().map(Arc::new)
        };
        self.part.abreast(&asked, Handed::OneByOne, stopped, read).ok_or(RoughRefusal::Stopped)
    }

    /// The box the rooms of the level `z` are read in over `stock`; `None` where nothing stands over it.
    fn over(&self, stock: &BlockLeft, z: f64) -> Option<Span2> {
        let over = stock.over_level(clear_at(stock, z))?;
        let aside = Length::mm(PAST_STOCK * self.tool.radius().mm);
        match Box2::Spanned(over).grown(aside) {
            Box2::Spanned(over) => Some(over),
            Box2::Empty => None,
        }
    }

    /// The rooms of the level `at` within `over`.
    fn read(
        &self,
        part: &Dropped<'_>,
        at: NumberedLevel,
        over: Span2,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Level, RoughRefusal> {
        let NumberedLevel { number, z } = at;
        Ok(Level { number, z, over, rooms: self.free_at(part, FreeAt { z, over }, stopped)? })
    }

    /// The rooms of a level over `stock`; `None` where nothing stands over it.
    fn level(
        &self,
        descent: &Descent<'_>,
        stock: &BlockLeft,
        at: NumberedLevel,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Option<Arc<Level>>, RoughRefusal> {
        let Some(over) = self.over(stock, at.z) else { return Ok(None) };
        if let Some(level) = descent.read.get(at.number).and_then(Option::as_ref).filter(|level| level.over == over) {
            return Ok(Some(Arc::clone(level)));
        }
        self.read(&descent.part, at, over, stopped).map(|level| Some(Arc::new(level)))
    }
}

/// A level by its place among the others.
#[derive(Clone, Copy)]
struct NumberedLevel {
    number: usize,
    z: f64,
}
