//! The rings of the rooms of a roughing shrunk before the rooms are planned. The one job owned here: which rings of
//! which rooms are shrunk at once, so the widest room of a level is not waited for by all the threads.
//!
//! A ring is the room shrunk by a whole number of steps, of nothing but the room: the rings of one room depend on none
//! of each other. Shrunk by its own plan alone the wide room of a relief of 500 x 500 mm took 3.6 s of the 6.4 s its
//! plans did.

use qymcad_curve2::arrange::Region;
use qymcad_threads::Handed;
use qymcad_value::{CountRange, Stride, steps_of};

use super::ahead::Found;
use super::{RoughJob, RoughRefusal};
use crate::ClearBy;
use crate::pocket::MOST_RINGS;
use crate::stock_rooms::{Begun, Looked, StockRooms};

/// The most rings of a room shrunk in the first round: what the area of a room and its walls tell is a guess, and the
/// rings past the last one are thrown away.
const FIRST_ROUND: CountRange = CountRange { min: 1, max: 64 };

/// A room whose rings are being shrunk.
struct Shrinking<'a> {
    found: &'a Found,
    begun: Begun,
    /// How many of its rings the next round takes; none (0) once all of them are shrunk.
    next: usize,
}

/// A ring to be shrunk.
struct RingAsked<'a> {
    of: &'a Shrinking<'a>,
    /// Its place from the wall in.
    place: usize,
}

impl RoughJob<'_> {
    /// THE ROOMS `found` BEGUN, each with all its rings shrunk, on the threads of the part: round after round, twice as
    /// many rings of a room each time, until one of them is empty. `None` for a room its own plan begins: one of no
    /// place or with nothing to clear, one refused, and every room where there are no threads or the rooms are not
    /// cleared by rings.
    pub(super) fn rings_ahead(
        &self,
        found: &[Found],
        rooms: StockRooms,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Option<Begun>>, RoughRefusal> {
        if self.part.threads().is_none() || rooms.clearing != ClearBy::Rings {
            return Ok(found.iter().map(|_| None).collect());
        }
        let open = |one: &Found| match &one.looked {
            Looked::Open(open) => rooms.begin(one.at()?.ask, open).ok(),
            Looked::Clear | Looked::Shut => None,
        };
        let weight = Found::around;
        let begun = self.part.abreast(found, Handed::Heaviest(&weight), stopped, open);
        let first = |found, begun: Option<Begun>| {
            let begun = begun?;
            let next = first_round(begun.room(Found::at(found)?.ask), rooms);
            Some(Shrinking { found, begun, next })
        };
        let begun = begun.ok_or(RoughRefusal::Stopped)?;
        let mut begun: Vec<_> = found.iter().zip(begun).map(|(found, begun)| first(found, begun)).collect();
        while shrink_round(self, &mut begun, rooms, stopped)? > 0 {}
        Ok(begun.into_iter().map(|one| one.map(|one| one.begun)).collect())
    }
}

/// The next rings of every room of `begun` shrunk and put by; how many they were.
fn shrink_round(
    job: &RoughJob<'_>,
    begun: &mut [Option<Shrinking<'_>>],
    rooms: StockRooms,
    stopped: &dyn Fn() -> bool,
) -> Result<usize, RoughRefusal> {
    let mut asked = Vec::new();
    for of in begun.iter().flatten() {
        let done = of.begun.shrunk();
        asked.extend((done..done + of.next).map(|place| RingAsked { of, place }));
    }
    let weight = |ring: &RingAsked<'_>| ring.of.found.around();
    let ring_of = |ring: &RingAsked<'_>| {
        let ask = ring.of.found.at()?.ask;
        rooms.ring(ask, &ring.of.begun, ring.place).ok()
    };
    let shrunk = job.part.abreast(&asked, Handed::Heaviest(&weight), stopped, ring_of);
    let mut shrunk = shrunk.ok_or(RoughRefusal::Stopped)?.into_iter();
    let count = asked.len();
    for room in begun.iter_mut().flatten() {
        let rings: Vec<Option<Vec<Region<()>>>> = shrunk.by_ref().take(room.next).collect();
        let mut last = room.next == 0;
        for ring in rings {
            // past the empty one, and from one refused on, the plan of the room asks no more or asks itself
            if last {
                break;
            }
            last = ring.as_ref().is_none_or(Vec::is_empty);
            room.begun.put(ring);
        }
        let done = room.begun.shrunk();
        room.next = if last { 0 } else { done.min((MOST_RINGS + 1).saturating_sub(done)) };
    }
    Ok(count)
}

/// How many rings `room` most likely holds, for the first round: what its walls lose by a step, of its area.
fn first_round(room: &Region<()>, rooms: StockRooms) -> usize {
    let walls = || std::iter::once(&room.outer).chain(&room.holes);
    let holes: f64 = room.holes.iter().map(|hole| hole.signed_area().abs()).sum();
    let area = room.outer.signed_area().abs() - holes;
    let around: f64 = walls().map(qymcad_curve2::Contour::length).sum();
    let stride = Stride { span: area / around, step: rooms.stepover.length().mm };
    let rings = steps_of(stride, FIRST_ROUND).unwrap_or(FIRST_ROUND.max);
    usize::try_from(rings).unwrap_or(1)
}
