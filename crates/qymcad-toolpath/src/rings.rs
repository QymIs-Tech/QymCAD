//! The rings a pocket is cleared by, put in the order they are cut and joined at their level: an innermost loop is
//! entered by a ramp, every loop round it is reached from it across the floor just cut, so the cutter goes down into
//! solid material once for each innermost loop rather than at every ring, and rises only to go down such a ramp. The
//! one job owned here: the order of the loops and the way onto each.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Curve, MeetReach, Segment2};
use qymcad_math::{Length, Point2, tol};

use crate::before::CutBefore;
use crate::flats::{CoverAsk, covered_from};
use crate::laid::WayNear;
use crate::lead::{Leading, LedLoop};
use crate::piece::{Piece, along_between, begun_at, length_of, nearest, reversed};

/// The places of a piece of the walls inside a wall is tried to be led onto from, as parameters of the piece: its start
/// and the quarters of it.
const ALONG_WALL: [f64; 4] = [0.0, 0.25, 0.5, 0.75];

/// The most of those places tried, the nearest first: those of sixteen pieces round where the cutter stands.
const MOST_PLACES: usize = 64;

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

/// A loop of the pocket in its turn: closed, begun where the cutter comes onto it, with its leads.
#[derive(Debug)]
pub(crate) struct Visit {
    /// The loop.
    pub(crate) lap: LedLoop,
    /// The way onto it.
    pub(crate) reach: Reach,
    /// The place of the floor it is reached from; `None` down from above.
    pub(crate) floor: Option<Point2>,
}

/// Why the loops of a pocket were not put in their turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotTurned {
    /// A loop or a way was not laid as pieces: a fault of the strategy, never of lines and arcs.
    NotLaid,
    /// The leads of a loop along the walls fit nowhere along it.
    NoLead,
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
    pub(crate) fn holds(&self, p: Point2) -> bool {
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
    pub(crate) fn way(&self, ends: Segment2) -> Option<Vec<Piece>> {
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

    /// Whether the centre stays in the room all along `pieces`.
    pub(crate) fn clears(&self, pieces: &[Piece]) -> bool {
        let long = |piece: &&Piece| piece.length() > tol::OFFSET.mm;
        pieces.iter().filter(long).all(|piece| self.leaves_at(&piece.curve()).is_none())
    }

    /// Whether the leads of `lap` stay in the room.
    pub(crate) fn takes(&self, lap: &LedLoop) -> bool {
        self.clears(&lap.leads.lead_in) && self.clears(&lap.leads.lead_out)
    }

    /// Where along `way` the centre leaves the room first: read in the middle of every span between two places the way
    /// meets a wall, as each such span stands wholly in the room or wholly out of it. `None` for a way that stays in.
    fn leaves_at(&self, way: &Curve) -> Option<f64> {
        let mets = self.loops.iter().flat_map(|wall| mets_on(way, wall));
        let mut mets: Vec<f64> = mets.chain([0.0, 1.0]).collect();
        mets.sort_by(f64::total_cmp);
        mets.windows(2).find_map(|pair| match pair {
            [from, to] if !self.holds(way.at(f64::midpoint(*from, *to))) => Some(*from),
            _ => None,
        })
    }

    /// The first wall the straight way between `ends` goes through, with where it meets the wall there and where it
    /// meets the same wall last; `None` for a way that stays in the room.
    fn barred(&self, ends: Segment2) -> Option<Bar<'_>> {
        if ends.from.distance(ends.to) <= tol::OFFSET.mm {
            return None;
        }
        let way = Curve::Line(ends);
        let out = self.leaves_at(&way)?;
        let from = way.at(out);
        let off = |wall: &[Piece]| nearest(wall, from).map_or(f64::INFINITY, |near| near.distance);
        let wall = self.loops.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        let ends_on_it = nearest(wall, ends.to).is_some_and(|near| near.distance <= tol::OFFSET.mm);
        let last = if ends_on_it { 1.0 } else { mets_on(&way, wall).into_iter().fold(out, f64::max) };
        Some(Bar { wall, between: Segment2 { from, to: way.at(last) } })
    }
}

/// Where along `way` it meets the wall `wall`.
fn mets_on(way: &Curve, wall: &[Piece]) -> Vec<f64> {
    let mets = wall.iter().flat_map(|piece| way.meet(&piece.curve(), MeetReach::Touch));
    mets.map(|met| met.on_first).collect()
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

    /// THE OUTLINES OF THE ROOMS FROM THE OUTERMOST IN, for a pocket with no wall that is come into from beside its
    /// material: each run against the way of a wall, as what it cuts stands inside it, and reached from the outline
    /// round it. `None` never for lines and arcs.
    pub(crate) fn inward(&self) -> Option<Vec<Visit>> {
        let mut visits: Vec<Visit> = Vec::new();
        for held in &self.list {
            let outline = reversed(held.room.loops.first()?)?;
            let round = self.list.iter().find(|other| {
                other.inside.iter().any(|place| self.list.get(*place).is_some_and(|inner| std::ptr::eq(inner, held)))
            });
            let floor = round
                .and_then(|other| nearest(other.room.loops.first()?, outline.first()?.start()))
                .map(|near| near.place.point);
            visits.push(Visit { lap: LedLoop::bare(outline), reach: Reach::Down, floor });
        }
        Some(visits)
    }

    /// THE LOOPS OF THE ROOMS IN THEIR TURN, of the walls of the pocket itself those of `walls`: everything inside a
    /// room before the walls of the room, one room to its end before the next one beside it, and within a room the
    /// loop next to the one just cut before the others. The walls of the pocket are come onto and left by `leading`;
    /// every other loop, and with `None` those too, straight across.
    ///
    /// # Errors
    ///
    /// [`NotTurned::NoLead`] where the leads fit nowhere along a wall; [`NotTurned::NotLaid`] never for lines and arcs.
    pub(crate) fn turns(&self, walls: PocketWalls<'_>, leading: Option<Leading>) -> Result<Vec<Visit>, NotTurned> {
        let mut order = Order { rooms: self, beside: Length::mm(0.0), visits: Vec::new() };
        for place in &self.outermost {
            order.clear(self.list.get(*place).ok_or(NotTurned::NotLaid)?, WallsRun { walls, leading })?;
        }
        Ok(order.visits)
    }
}

/// The walls of a room about to be cut: which of them, and by what leads.
#[derive(Clone, Copy)]
struct WallsRun<'a> {
    walls: PocketWalls<'a>,
    leading: Option<Leading>,
}

/// Where a loop is led onto: by what leads, in the room it is a wall of, over the floor of the rooms inside that.
#[derive(Clone, Copy)]
struct LedIn<'a, T: Copy> {
    leading: Leading,
    room: &'a Room<T>,
    inside: &'a [&'a Room<T>],
}

/// The order being laid.
struct Order<'a, T: Copy> {
    rooms: &'a Rooms<T>,
    /// How near a loop passes a place it is beside: as far as the walls of the room being cut stand from those of the
    /// rooms inside it, to within what an offset is laid by.
    beside: Length,
    visits: Vec<Visit>,
}

impl<T: Copy> Order<'_, T> {
    /// Those of the loops of `held` that are of `run`, after those of every room inside it.
    fn clear(&mut self, held: &Held<T>, run: WallsRun<'_>) -> Result<(), NotTurned> {
        let WallsRun { walls, leading } = run;
        for place in &held.inside {
            let inner = self.rooms.list.get(*place).ok_or(NotTurned::NotLaid)?;
            self.clear(inner, WallsRun { walls: PocketWalls::All, leading: None })?;
        }
        self.beside = Length::mm(held.apart.mm + tol::OFFSET.mm);
        let inside: Vec<&Room<T>> =
            held.inside.iter().filter_map(|place| self.rooms.list.get(*place)).map(|one| &one.room).collect();
        let cut = held.room.loops.iter().filter(|pieces| walls.cut(pieces)).cloned();
        let mut loops: Vec<WayNear> = cut.map(|pieces| WayNear::of(pieces, self.beside)).collect();
        let own = self.visits.len();
        while !loops.is_empty() {
            let visit = match self.next(&loops, &inside, own) {
                Some(Reached { index, by, to }) => {
                    begun_beside(loops.swap_remove(index).pieces(), to, Reach::Floor { by })
                }
                None => off_above(&loops.swap_remove(0), &inside),
            };
            let visit = visit.ok_or(NotTurned::NotLaid)?;
            let visit = match leading {
                Some(leading) => self.led(visit, LedIn { leading, room: &held.room, inside: &inside })?,
                None => visit,
            };
            self.visits.push(visit);
        }
        Ok(())
    }

    /// THE LOOP OF `visit` WITH ITS LEADS, begun where they stay in the room it is a wall of - no part of the cutter in
    /// a wall - and so does the way across onto the lead in: beside the place of the floor it is reached from, else
    /// beside the nearest other place of the walls of the rooms inside that lets them; one gone down into, at the
    /// first place along it that does ([`Leading::fitted`]).
    ///
    /// # Errors
    ///
    /// [`NotTurned::NoLead`] where none of the places tried ([`MOST_PLACES`]) lets them.
    fn led(&self, visit: Visit, ask: LedIn<'_, T>) -> Result<Visit, NotTurned> {
        let LedIn { leading, room, inside } = ask;
        let Visit { lap: LedLoop { pieces, .. }, reach, floor } = visit;
        let Some(floor) = floor else {
            let lap = leading.fitted(&pieces, |lap| room.takes(lap)).ok_or(NotTurned::NoLead)?;
            return Ok(Visit { lap, reach, floor: None });
        };
        let from_floor = |from: Point2| -> Option<LedLoop> {
            let lap = leading.of_loop(begun_at(&pieces, nearest(&pieces, from)?.place)?)?;
            let across = Piece::Line(Segment2 { from, to: lap.begins()? });
            (room.takes(&lap) && room.clears(&[across])).then_some(lap)
        };
        if let Some(lap) = from_floor(floor) {
            return Ok(Visit { lap, reach, floor: Some(floor) });
        }
        let walls = inside.iter().flat_map(|room| room.loops.iter().flatten());
        let places = walls.flat_map(|piece| ALONG_WALL.map(|t| piece.curve().at(t)));
        let own = WayNear::of(pieces.clone(), self.beside);
        let mut places: Vec<Point2> = places.filter(|place| own.beside(*place).is_some()).collect();
        places.sort_by(|a, b| floor.distance(*a).total_cmp(&floor.distance(*b)));
        let found = places.into_iter().take(MOST_PLACES).find_map(|from| {
            let lap = from_floor(from)?;
            let reach = match &reach {
                Reach::Down => Reach::Down,
                Reach::Above { .. } => Reach::Above { from },
                Reach::Floor { by } => {
                    let room = inside.iter().find(|room| room.holds(floor) && room.holds(from))?;
                    let mut by = by.clone();
                    by.extend(room.way(Segment2 { from: floor, to: from })?);
                    Reach::Floor { by }
                }
            };
            Some(Visit { lap, reach, floor: Some(from) })
        });
        found.ok_or(NotTurned::NoLead)
    }

    /// WHICH OF `loops` IS CUT NEXT AND THE WAY ONTO IT over the floor of the rooms `inside`, all cut: every place of
    /// their walls stands exactly as far from a wall of the room round them as the rings are apart, as both are
    /// offsets of the same walls, and the way across from there, no longer than that, stays inside that room. From
    /// where the cutter stands, or from the place it came onto the last loop from; where that room lies beside none
    /// of them, by way of another, along a loop of this room cut already - those visited from `own` on. `None` where
    /// no floor leads on.
    fn next(&self, loops: &[WayNear], inside: &[&Room<T>], own: usize) -> Option<Reached> {
        let mut stood = self.stood_in(inside);
        loop {
            if let Some(found) = led_on(loops, inside, &stood) {
                return Some(found);
            }
            stood.push(self.another_room(inside, &stood, own)?);
        }
    }

    /// The rooms `inside` the cutter stands in, or came onto the last loop from.
    fn stood_in(&self, inside: &[&Room<T>]) -> Vec<Stood> {
        let Some(last) = self.visits.last() else { return Vec::new() };
        let Some(stands) = last.lap.ends() else { return Vec::new() };
        // back along its own leads: the cutter takes nothing off on a way it has cut
        let back = last.floor.and_then(|to| {
            let mut by = last.lap.back_out()?;
            by.push(Piece::Line(Segment2 { from: last.lap.begins()?, to }));
            Some(OverFloor { by, to })
        });
        let places = std::iter::once(OverFloor { by: Vec::new(), to: stands }).chain(back);
        let held = places.filter_map(|way| {
            let room = inside.iter().position(|room| room.holds(way.to))?;
            Some(Stood { room, way })
        });
        held.collect()
    }

    /// Into a room of `inside` not `stood` in yet, along a loop of this room cut already that passes beside it: off the
    /// loop where the cutter stands on it, or across onto it from a room stood in.
    fn another_room(&self, inside: &[&Room<T>], stood: &[Stood], own: usize) -> Option<Stood> {
        let cut = self.visits.get(own..)?;
        cut.iter().rev().enumerate().find_map(|(back, visit)| {
            let pieces = &visit.lap.pieces;
            let way = WayNear::of(pieces.clone(), self.beside);
            let beside = |to: Point2| way.beside(to).is_some();
            // the last of them: the cutter stands on it
            let on = if back == 0 {
                OverFloor { by: visit.lap.back_on()?, to: visit.lap.start()? }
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

/// The nearest place of the rooms stood in beside one of `loops`, that loop and the way to it.
fn led_on<T: Copy>(loops: &[WayNear], inside: &[&Room<T>], stood: &[Stood]) -> Option<Reached> {
    let found = stood.iter().filter_map(|at| {
        let room = inside.get(at.room)?;
        let beside = |to: Point2| loops.iter().position(|way| way.beside(to).is_some());
        let to = room.place(at.way.to, |to| beside(to).is_some())?;
        Some(Onward { at, room, index: beside(to)?, to })
    });
    let Onward { at, room, index, to } = found.min_by(|a, b| a.far().total_cmp(&b.far()))?;
    let mut by = at.way.by.clone();
    by.extend(room.way(Segment2 { from: at.way.to, to })?);
    by.retain(|piece| piece.length() > tol::SAME_POINT.mm);
    Some(Reached { index, by, to })
}

/// The loop `way` where the floor the cutter stands on does not lead to it: from above at a place of the rooms `inside`
/// beside it, down a ramp where none of them is.
fn off_above<T: Copy>(way: &WayNear, inside: &[&Room<T>]) -> Option<Visit> {
    let mut places = inside.iter().flat_map(|room| &room.loops).flatten().map(|piece| piece.start());
    match places.find(|place| way.beside(*place).is_some()) {
        Some(from) => begun_beside(way.pieces(), from, Reach::Above { from }),
        None => Some(Visit { lap: LedLoop::bare(way.pieces().to_vec()), reach: Reach::Down, floor: None }),
    }
}

/// The loop `pieces` begun beside `floor`, the place it is reached from by `reach`.
fn begun_beside(pieces: &[Piece], floor: Point2, reach: Reach) -> Option<Visit> {
    let lap = LedLoop::bare(begun_at(pieces, nearest(pieces, floor)?.place)?);
    Some(Visit { lap, reach, floor: Some(floor) })
}
