//! The rooms of a roughing looked at ahead: level after level, each room as if those before it were cut. The one job
//! owned here: which room comes next and what the stock holds for it by then, so many are planned at once.

use std::sync::Arc;

use qymcad_curve2::arrange::Region;
use qymcad_math::{Box2, Length, Span2};

use super::{FreeAt, RoughJob, RoughRefusal};
use crate::stock_rooms::{Looked, PAST_STOCK, RoomAsk, RoomAt, StockRooms, clear_at, wanted};
use crate::{BlockLeft, Dropped};

/// The most tiles of the stock held for the rooms looked at ahead, 16 KiB each: half a gigabyte. The wide room of a
/// level of a relief of 500 mm is planned in 3.5 s and the rest of the level in as much together, so the levels are
/// planned abreast, all twenty of them at once; that relief holds 5000 tiles for them.
const TILES_AHEAD: usize = 32_768;

/// How long the walls of the rooms of a hand are together, as a share of those of the widest room ([`dealt`]).
const FULL_HAND: f64 = 0.5;

/// What a roughing goes down by.
pub(super) struct Descent<'a> {
    /// The levels, from the top.
    pub(super) levels: Vec<f64>,
    /// The cutter over the part.
    pub(super) part: Dropped<'a>,
    /// How the rooms are cleared.
    pub(super) rooms: StockRooms,
}

/// The rooms of a level.
struct Level {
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
                place.level = level.map(Arc::new);
                place.next_level += 1;
                place.next_room = 0;
                continue;
            };
            let mut next = Found { looked: Looked::Clear, level, room: place.next_room };
            place.next_room += 1;
            let Some(at) = next.at() else { continue };
            let looked = descent.rooms.look(&place.stock, at.ask)?;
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

    /// The rooms of a level over `stock`; `None` where nothing stands over it.
    fn level(
        &self,
        descent: &Descent<'_>,
        stock: &BlockLeft,
        at: NumberedLevel,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Option<Level>, RoughRefusal> {
        let NumberedLevel { number, z } = at;
        let Some(over) = stock.over_level(clear_at(stock, z)) else { return Ok(None) };
        let aside = Length::mm(PAST_STOCK * self.tool.radius().mm);
        let Box2::Spanned(over) = Box2::of_points([over.min.flat(), over.max.flat()]).grown(aside) else {
            return Ok(None);
        };
        let rooms = self.free_at(&descent.part, FreeAt { z, over }, stopped)?;
        Ok(Some(Level { number, z, over, rooms }))
    }
}

/// THE PLACES OF `found` DEALT INTO HANDS of about one length of walls each, the widest rooms first and alone: a thread
/// works a hand at a time, and one given four wide rooms of a relief would be waited for by all the others.
pub(super) fn dealt(found: &[Found]) -> Vec<Vec<usize>> {
    let around = |place: usize| found.get(place).and_then(Found::at).map_or(0.0, |at| at.ask.room.outer.length());
    let mut places: Vec<usize> = (0..found.len()).collect();
    places.sort_by(|one, other| around(*other).total_cmp(&around(*one)));
    let full = places.first().map_or(0.0, |widest| around(*widest)) * FULL_HAND;
    let mut hands: Vec<Vec<usize>> = Vec::new();
    let mut held = f64::INFINITY;
    for place in places {
        if held >= full {
            hands.push(Vec::new());
            held = 0.0;
        }
        held += around(place);
        if let Some(hand) = hands.last_mut() {
            hand.push(place);
        }
    }
    hands
}

/// A level by its place among the others.
#[derive(Clone, Copy)]
struct NumberedLevel {
    number: usize,
    z: f64,
}
