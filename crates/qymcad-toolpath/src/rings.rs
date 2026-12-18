//! The rings a pocket is cleared by, put in the order they are cut and joined at their level: an innermost loop is
//! entered by a ramp, every loop round it is reached from it across the floor just cut, so the cutter goes down into
//! solid material once for each innermost loop rather than at every ring, and rises only to go down such a ramp. The
//! one job owned here: the order of the loops and the way onto each.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Curve, MeetReach, Segment2};
use qymcad_math::{Length, Point2, tol};

use crate::before::CutBefore;
use crate::flats::{CoverAsk, covered_from};
use crate::piece::{Piece, along_between, begun_at, length_of, nearest};

/// How the cutter gets onto a loop at its level.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reach {
    /// Down into the material: nothing beside the loop is cut yet.
    Down,
    /// Over the floor cut already by this way, then across onto the loop; an empty one: straight from where the loop
    /// before it ends.
    Floor {
        /// The way.
        by: Vec<Piece>,
    },
    /// Up, and down again at a place cut already beside the loop: the floor the cutter stands on does not lead there.
    Above {
        /// The place.
        from: Point2,
    },
}

/// A loop of the pocket in its turn: closed, begun where the cutter comes onto it.
#[derive(Debug)]
pub(crate) struct Visit {
    /// The loop.
    pub(crate) pieces: Vec<Piece>,
    /// The way onto it.
    pub(crate) reach: Reach,
    /// The place of the floor it is reached from; `None` down from above.
    floor: Option<Point2>,
}

impl Visit {
    /// Where the loop begins and ends.
    pub(crate) fn start(&self) -> Option<Point2> {
        self.pieces.first().map(|piece| piece.start())
    }
}

/// A room of the pocket: one region the centre of the cutter may stand in, so many stepovers in from the walls, and
/// the loops round it. With its loops and the rooms inside it cut, its whole floor is clear: a cutter whose centre
/// stays in it takes nothing off.
#[derive(Debug)]
pub(crate) struct Room<T: Copy> {
    /// Where the centre may stand.
    pub(crate) region: Region<T>,
    /// Its walls as loops the cutter runs: the outline first, then the islands.
    pub(crate) loops: Vec<Vec<Piece>>,
}

impl<T: Copy> Room<T> {
    /// Whether the centre may stand at `p`, a wall of the room included.
    fn holds(&self, p: Point2) -> bool {
        covered_from(std::slice::from_ref(&self.region), CoverAsk { p, reach: tol::OFFSET.mm })
    }

    /// The nearest to `from` of the places of its walls that are `wanted`: of those of each wall nearest to it, and
    /// where none of them is, of those its pieces begin at.
    fn place(&self, from: Point2, wanted: impl Fn(Point2) -> bool) -> Option<Point2> {
        let nearest_of = |mut places: Vec<Point2>| {
            places.sort_by(|a, b| from.distance(*a).total_cmp(&from.distance(*b)));
            places.into_iter().find(|place| wanted(*place))
        };
        let near = self.loops.iter().filter_map(|wall| nearest(wall, from)).map(|near| near.place.point);
        let starts = || self.loops.iter().flatten().map(|piece| piece.start()).collect();
        nearest_of(near.collect()).or_else(|| nearest_of(starts()))
    }

    /// The way over the room between `ends`, two places of it: straight, and where a wall bars it, along that wall the
    /// shorter way round to where the straight way leaves it for the last time. Each wall bars it once, so it ends.
    fn way(&self, ends: Segment2) -> Option<Vec<Piece>> {
        let mut out = Vec::new();
        let mut at = ends.from;
        for _ in 0..=self.loops.len() {
            let left = Segment2 { from: at, to: ends.to };
            let Some(bar) = self.barred(left) else {
                out.push(Piece::Line(left));
                out.retain(|piece| piece.length() > tol::SAME_POINT.mm);
                return Some(out);
            };
            let met = nearest(bar.wall, bar.between.from)?.place;
            let off = nearest(bar.wall, bar.between.to)?.place;
            out.push(Piece::Line(Segment2 { from: at, to: met.point }));
            out.extend(along_between(bar.wall, met, off.point)?);
            at = off.point;
        }
        None
    }

    /// The first wall the straight way between `ends` goes through, with where it meets the wall there and where it
    /// meets the same wall last; `None` for a way that stays in the room.
    fn barred(&self, ends: Segment2) -> Option<Bar<'_>> {
        if ends.from.distance(ends.to) <= tol::OFFSET.mm {
            return None;
        }
        let way = Curve::Line(ends);
        let met_by = |wall: &[Piece]| -> Vec<f64> {
            let mets = wall.iter().flat_map(|piece| way.meet(&piece.curve(), MeetReach::Touch));
            mets.map(|met| met.on_first).collect()
        };
        let mut mets: Vec<f64> = self.loops.iter().flat_map(|wall| met_by(wall)).chain([0.0, 1.0]).collect();
        mets.sort_by(f64::total_cmp);
        let out = mets.windows(2).find_map(|pair| match pair {
            [from, to] if !self.holds(way.at(f64::midpoint(*from, *to))) => Some(*from),
            _ => None,
        })?;
        let from = way.at(out);
        let off = |wall: &[Piece]| nearest(wall, from).map_or(f64::INFINITY, |near| near.distance);
        let wall = self.loops.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let ends_on_it = nearest(wall, ends.to).is_some_and(|near| near.distance <= tol::OFFSET.mm);
        let last = if ends_on_it { 1.0 } else { met_by(wall).into_iter().fold(out, f64::max) };
        Some(Bar { wall, between: Segment2 { from, to: way.at(last) } })
    }
}

/// A wall a straight way goes through, and where it meets it first and last.
struct Bar<'a> {
    wall: &'a [Piece],
    between: Segment2,
}

/// A circle the centre of the cutter goes round.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Round {
    /// Its centre.
    pub(crate) centre: Point2,
    /// Its radius, mm.
    pub(crate) radius: f64,
}

/// The rooms of a pocket from the outermost in, each knowing those inside it.
#[derive(Debug)]
pub(crate) struct Rooms<T: Copy> {
    /// Every room, ring after ring.
    list: Vec<Held<T>>,
    /// Where the last ring put in begins in the list.
    last: usize,
    /// The places of the rooms inside no other.
    outermost: Vec<usize>,
}

/// A room with the places of the rooms of the next ring inside it, and how far from its walls theirs stand.
#[derive(Debug)]
struct Held<T: Copy> {
    room: Room<T>,
    inside: Vec<usize>,
    apart: Length,
}

/// Which walls of the rooms inside no other - the walls of the pocket itself - are cut.
#[derive(Clone, Copy)]
pub(crate) enum PocketWalls<'a> {
    /// Every one.
    All,
    /// Those the cutter would meet solid material along at their full depth, after these courses.
    Solid(&'a CutBefore),
}

impl PocketWalls<'_> {
    /// Whether the wall `pieces` is cut.
    fn cut(self, pieces: &[Piece]) -> bool {
        match self {
            PocketWalls::All => true,
            PocketWalls::Solid(before) => !before.leaves_light(pieces.iter().copied()),
        }
    }
}

impl<T: Copy> Rooms<T> {
    /// No room yet.
    pub(crate) fn new() -> Rooms<T> {
        Rooms { list: Vec::new(), last: 0, outermost: Vec::new() }
    }

    /// Whether no room is in.
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// Whether a cutter whose centre goes round `circle` stays in the rooms inside no other: cuts into no wall.
    pub(crate) fn hold(&self, circle: Round) -> bool {
        let Round { centre, radius } = circle;
        let rooms = self.outermost.iter().filter_map(|place| self.list.get(*place)).map(|held| &held.room.region);
        rooms
            .filter(|region| region.contains(centre))
            .any(|region| region.distance_to(centre).is_some_and(|wall| wall >= radius - tol::OFFSET.mm))
    }

    /// The walls of the rooms next inside those inside no other.
    pub(crate) fn next_in(&self) -> Vec<Piece> {
        let rooms = |places: &[usize]| places.iter().filter_map(|place| self.list.get(*place)).collect::<Vec<_>>();
        let inside = rooms(&self.outermost).into_iter().flat_map(|held| rooms(&held.inside));
        inside.flat_map(|held| held.room.loops.iter().flatten().copied()).collect()
    }

    /// The rooms of the next ring in, their walls `apart` from those of the ring before, each put inside the room of
    /// it that holds it.
    pub(crate) fn push_ring(&mut self, ring: Vec<Room<T>>, apart: Length) {
        let before = self.last..self.list.len();
        self.last = self.list.len();
        for room in ring {
            let place = self.list.len();
            let start = room.loops.first().and_then(|outline| outline.first()).map(|piece| piece.start());
            let mut round = self.list.get_mut(before.clone()).into_iter().flatten();
            match round.find(|held| start.is_some_and(|start| held.room.region.contains(start))) {
                Some(held) => {
                    held.inside.push(place);
                    held.apart = apart;
                }
                None => self.outermost.push(place),
            }
            self.list.push(Held { room, inside: Vec::new(), apart });
        }
    }

    /// THE LOOPS OF THE ROOMS IN THEIR TURN, of the walls of the pocket itself those of `walls`: everything inside a
    /// room before the walls of the room, one room to its end before the next one beside it, and within a room the
    /// loop next to the one just cut before the others. `None` never for lines and arcs.
    pub(crate) fn turns(&self, walls: PocketWalls<'_>) -> Option<Vec<Visit>> {
        let mut order = Order { rooms: self, apart: Length::mm(0.0), visits: Vec::new() };
        for place in &self.outermost {
            order.clear(self.list.get(*place)?, walls)?;
        }
        Some(order.visits)
    }
}

/// The order being laid.
struct Order<'a, T: Copy> {
    rooms: &'a Rooms<T>,
    /// How far the walls of the room being cut stand from those of the rooms inside it.
    apart: Length,
    visits: Vec<Visit>,
}

impl<T: Copy> Order<'_, T> {
    /// Those of the loops of `held` that are of `walls`, after those of every room inside it.
    fn clear(&mut self, held: &Held<T>, walls: PocketWalls<'_>) -> Option<()> {
        for place in &held.inside {
            self.clear(self.rooms.list.get(*place)?, PocketWalls::All)?;
        }
        self.apart = held.apart;
        let inside: Vec<&Room<T>> =
            held.inside.iter().filter_map(|place| self.rooms.list.get(*place)).map(|one| &one.room).collect();
        let mut loops: Vec<Vec<Piece>> = held.room.loops.iter().filter(|pieces| walls.cut(pieces)).cloned().collect();
        let own = self.visits.len();
        while !loops.is_empty() {
            let visit = match self.next(&loops, &inside, own) {
                Some(Reached { index, by, to }) => begun_beside(&loops.swap_remove(index), to, Reach::Floor { by })?,
                None => self.off_above(loops.swap_remove(0), &inside)?,
            };
            self.visits.push(visit);
        }
        Some(())
    }

    /// Whether the loop `pieces` passes as near `p` as the rooms inside stand, to within what an offset is laid by.
    fn beside(&self, pieces: &[Piece], p: Point2) -> bool {
        nearest(pieces, p).is_some_and(|place| place.distance <= self.apart.mm + tol::OFFSET.mm)
    }

    /// The loop `pieces` where the floor the cutter stands on does not lead to it: from above at a place of the rooms
    /// `inside` beside it, down a ramp where none of them is.
    fn off_above(&self, pieces: Vec<Piece>, inside: &[&Room<T>]) -> Option<Visit> {
        let mut places = inside.iter().flat_map(|room| &room.loops).flatten().map(|piece| piece.start());
        match places.find(|place| self.beside(&pieces, *place)) {
            Some(from) => begun_beside(&pieces, from, Reach::Above { from }),
            None => Some(Visit { pieces, reach: Reach::Down, floor: None }),
        }
    }

    /// WHICH OF `loops` IS CUT NEXT AND THE WAY ONTO IT over the floor of the rooms `inside`, all cut: every place of
    /// their walls stands exactly as far from a wall of the room round them as the rings are apart, as both are
    /// offsets of the same walls, and the way across from there, no longer than that, stays inside that room. From
    /// where the cutter stands, or from the place it came onto the last loop from; where that room lies beside none
    /// of them, by way of another, along a loop of this room cut already - those visited from `own` on. `None` where
    /// no floor leads on.
    fn next(&self, loops: &[Vec<Piece>], inside: &[&Room<T>], own: usize) -> Option<Reached> {
        let mut stood = self.stood_in(inside);
        loop {
            if let Some(found) = self.led_on(loops, inside, &stood) {
                return Some(found);
            }
            stood.push(self.another_room(inside, &stood, own)?);
        }
    }

    /// The rooms `inside` the cutter stands in, or came onto the last loop from.
    fn stood_in(&self, inside: &[&Room<T>]) -> Vec<Stood> {
        let Some(last) = self.visits.last() else { return Vec::new() };
        let Some(stands) = last.start() else { return Vec::new() };
        let back = last.floor.map(|to| OverFloor { by: vec![Piece::Line(Segment2 { from: stands, to })], to });
        let places = std::iter::once(OverFloor { by: Vec::new(), to: stands }).chain(back);
        let held = places.filter_map(|way| {
            let room = inside.iter().position(|room| room.holds(way.to))?;
            Some(Stood { room, way })
        });
        held.collect()
    }

    /// The nearest place of the rooms stood in beside one of `loops`, that loop and the way to it.
    fn led_on(&self, loops: &[Vec<Piece>], inside: &[&Room<T>], stood: &[Stood]) -> Option<Reached> {
        let found = stood.iter().filter_map(|at| {
            let room = inside.get(at.room)?;
            let beside = |to: Point2| loops.iter().position(|pieces| self.beside(pieces, to));
            let to = room.place(at.way.to, |to| beside(to).is_some())?;
            Some(Onward { at, room, index: beside(to)?, to })
        });
        let Onward { at, room, index, to } = found.min_by(|a, b| a.far().total_cmp(&b.far()))?;
        let mut by = at.way.by.clone();
        by.extend(room.way(Segment2 { from: at.way.to, to })?);
        by.retain(|piece| piece.length() > tol::SAME_POINT.mm);
        Some(Reached { index, by, to })
    }

    /// Into a room of `inside` not `stood` in yet, along a loop of this room cut already that passes beside it: off the
    /// loop where the cutter stands on it, or across onto it from a room stood in.
    fn another_room(&self, inside: &[&Room<T>], stood: &[Stood], own: usize) -> Option<Stood> {
        let cut = self.visits.get(own..)?;
        cut.iter().rev().enumerate().find_map(|(back, visit)| {
            let pieces = &visit.pieces;
            let beside = |to: Point2| self.beside(pieces, to);
            // the last of them: the cutter stands on it
            let on = if back == 0 {
                OverFloor { by: Vec::new(), to: visit.start()? }
            } else {
                stood.iter().find_map(|at| {
                    let room = inside.get(at.room)?;
                    let off = room.place(at.way.to, beside)?;
                    let mut by = at.way.by.clone();
                    by.extend(room.way(Segment2 { from: at.way.to, to: off })?);
                    let to = nearest(pieces, off)?.place.point;
                    by.push(Piece::Line(Segment2 { from: off, to }));
                    Some(OverFloor { by, to })
                })?
            };
            inside.iter().enumerate().filter(|(room, _)| stood.iter().all(|at| at.room != *room)).find_map(
                |(index, room)| {
                    let to = room.place(on.to, beside)?;
                    let off = nearest(pieces, to)?.place;
                    let mut by = on.by.clone();
                    by.extend(along_between(pieces, nearest(pieces, on.to)?.place, off.point)?);
                    by.push(Piece::Line(Segment2 { from: off.point, to }));
                    Some(Stood { room: index, way: OverFloor { by, to } })
                },
            )
        })
    }
}

/// A way over the floor cut already, and the place it ends at.
struct OverFloor {
    by: Vec<Piece>,
    to: Point2,
}

/// A room the cutter can get into over the floor, by its place among the rooms inside one, and the way.
struct Stood {
    room: usize,
    way: OverFloor,
}

/// A place beside a loop yet to be cut, in a room the cutter can get into.
struct Onward<'a, T: Copy> {
    at: &'a Stood,
    room: &'a Room<T>,
    index: usize,
    to: Point2,
}

impl<T: Copy> Onward<'_, T> {
    /// How far it is, the last of the way seen straight.
    fn far(&self) -> f64 {
        length_of(&self.at.way.by) + self.at.way.to.distance(self.to)
    }
}

/// A loop yet to be cut, by its place among them, and the way onto it: over the floor, and where that ends.
struct Reached {
    index: usize,
    by: Vec<Piece>,
    to: Point2,
}

/// The loop `pieces` begun beside `floor`, the place it is reached from by `reach`.
fn begun_beside(pieces: &[Piece], floor: Point2, reach: Reach) -> Option<Visit> {
    Some(Visit { pieces: begun_at(pieces, nearest(pieces, floor)?.place)?, reach, floor: Some(floor) })
}
