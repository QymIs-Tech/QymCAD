//! The walk of an adaptive clearing over one region: where it goes down, which free place each pass starts from, how
//! the cutter gets there, and the rings along the walls after it. The one job owned here: the order of the stretches
//! of the plan of a region, laid on its layer of material ([`Sheet`]).

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{OffsetSide, Segment2, Winding};
use qymcad_math::{Angle, Box2, Length, Point2, Vec2, tol};
use qymcad_value::{CountRange, Stride, steps_of};

use super::walk::{Heading, Sheet, Touched, WalkAsk, on_walls};
use super::{CIRCLE_OF_RADIUS, MOST_STEPS, STEP_OF_RADIUS, Stretch};
use crate::entry::{LEAST_HELIX, Turning};
use crate::flats::{CoverAsk, along_walls, covered_from};
use crate::lead::{Leading, LedLoop};
use crate::piece::Piece;
use crate::pocket::PocketRefusal;
use crate::rings::Room;
use crate::{Entry, Lead, LeadSize, Leads};

/// The most places along a side of the grid of places a pass may start from: 4096, 16 million places at most.
const SPOTS: CountRange = CountRange { min: 1, max: 4096 };

/// The most circles material is looked for on round a free place, half a spacing of the places apart from a radius
/// and half a spacing out to two radii: eight at a spacing of a quarter of the radius.
const REACHES: CountRange = CountRange { min: 1, max: 64 };

/// The most places a way over the floor is read at for the walls: 65536, a cell apart over 6.5 m at a 6 mm cutter.
const ALONG: CountRange = CountRange { min: 1, max: 65_536 };

/// How the walk of a region goes.
#[derive(Clone, Copy)]
pub(super) struct Walking {
    /// The most engagement, radians.
    pub(super) load: f64,
    /// How far a step goes, mm.
    pub(super) step: f64,
    /// The side of its way the material is kept on.
    pub(super) material: OffsetSide,
    /// The radius of the circle the cutter goes down round, mm.
    pub(super) circle: f64,
}

/// How the finishing rings are come onto.
#[derive(Clone, Copy)]
pub(super) struct Finishing {
    /// By what leads; `None` where none are asked: by an arc of the program's own ([`Planner::onto`]).
    pub(super) leading: Option<Leading>,
    /// How much they take, mm.
    pub(super) stock: f64,
}

/// A place the walk may start from or go down at, alive until no material is left for it.
type Spot = Option<Point2>;

/// A spot chosen: which it is, and the way the cutter starts from it.
#[derive(Clone, Copy)]
struct Chosen {
    index: usize,
    from: Heading,
}

/// The circle down a pass begins from, and the way the cutter goes on from its start.
struct Entered {
    pieces: Vec<Piece>,
    going: Heading,
}

/// WHAT THE WALK OF A REGION HOLDS while it is planned: its layer, where the centre may stand, how it walks, where the
/// cutter stands on the floor and the steps taken.
pub(super) struct Planner<'a, T: Copy> {
    sheet: Sheet,
    centres: &'a [Region<T>],
    walking: Walking,
    at: Option<Point2>,
    steps: usize,
}

impl<'a, T: Copy> Planner<'a, T> {
    /// The walk over `sheet`, the centre kept in `centres`, nothing taken yet.
    pub(super) fn new(sheet: Sheet, centres: &'a [Region<T>], walking: Walking) -> Planner<'a, T> {
        Planner { sheet, centres, walking, at: None, steps: 0 }
    }

    /// THE WALK of the region: down at the place of most room, then pass after pass from the free place nearest
    /// where the cutter stands, down again where none is left but material is, until no material is left a free place
    /// leads to.
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::HelixTooWide`] for a helix `entry` with no room for its circle,
    /// [`PocketRefusal::NoRoomToEnter`] for another; [`PocketRefusal::TooManySteps`] past [`MOST_STEPS`];
    /// [`PocketRefusal::PieceNotLaid`] for a circle not laid.
    pub(super) fn walk(&mut self, entry: Entry) -> Result<Vec<Stretch>, PocketRefusal> {
        let mut spots = self.spots();
        let mut stretches = Vec::new();
        loop {
            if self.steps >= MOST_STEPS {
                return Err(PocketRefusal::TooManySteps { most: qymcad_value::count32(MOST_STEPS) });
            }
            if let Some(chosen) = self.next_start(&mut spots) {
                let link = self.link(chosen.from.at);
                let way = self.pass(chosen.from);
                if way.is_empty() {
                    kill(&mut spots, chosen.index);
                    continue;
                }
                stretches.push(link);
                stretches.push(Stretch::Cut(way));
            } else if let Some(chosen) = self.next_entry(&spots) {
                kill(&mut spots, chosen.index);
                let Entered { pieces, going } = self.down(chosen.from.at)?;
                stretches.push(Stretch::Down(pieces));
                let way = self.pass(going);
                if !way.is_empty() {
                    stretches.push(Stretch::Cut(way));
                }
            } else if stretches.is_empty() {
                let radius = Length::mm(self.walking.circle);
                return Err(match entry {
                    Entry::Helix(_) => PocketRefusal::HelixTooWide { radius },
                    Entry::Plunge | Entry::Ramp(_) => PocketRefusal::NoRoomToEnter { radius },
                });
            } else {
                return Ok(stretches);
            }
        }
    }

    /// The places the walk may start from: a grid a quarter of the radius apart, or a step where that is longer,
    /// inside the centres, and the walls of the centres as far apart.
    fn spots(&self) -> Vec<Spot> {
        let apart = (self.sheet.radius() * STEP_OF_RADIUS).max(self.walking.step);
        let mut spots = Vec::new();
        for room in self.centres {
            let Box2::Spanned(span) = room.outer.bounds() else { continue };
            let size = span.max - span.min;
            let count = |span: f64| steps_of(Stride { span, step: apart }, SPOTS).unwrap_or(SPOTS.max);
            let across = count(size.x);
            let up = count(size.y);
            for row in 0..=up {
                for column in 0..=across {
                    let share = Vec2 { x: f64::from(column) / f64::from(across), y: f64::from(row) / f64::from(up) };
                    let place = span.min + Vec2 { x: size.x * share.x, y: size.y * share.y };
                    if room.contains(place) {
                        spots.push(Some(place));
                    }
                }
            }
            spots.extend(along_walls(room, apart).into_iter().map(Some));
        }
        spots
    }

    /// THE FREE PLACE NEAREST where the cutter stands with material up to two radii away, heading for it; a free place
    /// with no material that near is let go for good, since material is only taken.
    fn next_start(&self, spots: &mut [Spot]) -> Option<Chosen> {
        let place_of = |index: usize| spots.get(index).copied().flatten();
        let mut open: Vec<usize> =
            (0..spots.len()).filter(|index| place_of(*index).is_some_and(|place| !self.sheet.stands(place))).collect();
        // a cutter that stands nowhere yet comes from above, to the first place free: of a layer whole in the region
        // there is none
        if let Some(from) = self.at {
            let off = |index: &usize| place_of(*index).map_or(f64::INFINITY, |place| place.distance(from));
            open.sort_by(|one, other| off(one).total_cmp(&off(other)));
        }
        let mut dead = Vec::new();
        let mut found = None;
        for index in open {
            let Some(place) = place_of(index) else { continue };
            if !self.sheet.free(place) {
                continue;
            }
            match self.material_near(place) {
                Some(material) => {
                    found = Some(Chosen {
                        index,
                        from: Heading { at: place, angle: (material - place).heading().to_radians() },
                    });
                    break;
                }
                None => dead.push(index),
            }
        }
        for index in dead {
            kill(spots, index);
        }
        found
    }

    /// The first place of material on the circles round `place` from a radius out to two, half a spacing of the
    /// places apart.
    fn material_near(&self, place: Point2) -> Option<Point2> {
        let radius = self.sheet.radius();
        let apart = (radius * STEP_OF_RADIUS).max(self.walking.step) / 2.0;
        let count = steps_of(Stride { span: radius, step: apart }, REACHES).unwrap_or(REACHES.max);
        (1..=count)
            .map(|ring| radius + radius * f64::from(ring) / f64::from(count))
            .find_map(|reach| self.sheet.material_round(place, reach))
    }

    /// THE PLACE OF MOST ROOM where material still stands, more room than the circle down needs: the first of those of
    /// most room.
    fn next_entry(&self, spots: &[Spot]) -> Option<Chosen> {
        let mut best: Option<Chosen> = None;
        let mut most = self.walking.circle;
        for index in 0..spots.len() {
            let Some(place) = spots.get(index).copied().flatten() else { continue };
            if !self.sheet.stands(place) {
                continue;
            }
            let rooms = self.centres.iter().filter(|centre| centre.contains(place));
            let room = rooms.filter_map(|centre| centre.distance_to(place)).fold(0.0, f64::max);
            if room > most {
                most = room;
                best = Some(Chosen { index, from: Heading { at: place, angle: 0.0 } });
            }
        }
        best
    }

    /// The circle down round `centre`, taken off the layer: begun a radius of it along +X, turned so the material
    /// outside it stays the side of the way the walk keeps it on; the cutter then stands where it began, going on
    /// round it.
    fn down(&mut self, centre: Point2) -> Result<Entered, PocketRefusal> {
        let turn = match self.walking.material {
            OffsetSide::Right => Winding::CounterClockwise,
            OffsetSide::Left => Winding::Clockwise,
        };
        let angle = match turn {
            Winding::CounterClockwise => std::f64::consts::FRAC_PI_2,
            Winding::Clockwise => -std::f64::consts::FRAC_PI_2,
        };
        let from = centre + Vec2::at_heading(Angle::radians(0.0)) * self.walking.circle;
        let pieces = Turning { from, centre, turn }.pieces().ok_or(PocketRefusal::PieceNotLaid)?;
        self.sheet.cut_along(&pieces);
        self.at = Some(from);
        Ok(Entered { pieces, going: Heading { at: from, angle } })
    }

    /// A pass from `from`; where it ends the cutter stands.
    fn pass(&mut self, from: Heading) -> Vec<Point2> {
        let Walking { load, step, material, circle: _ } = self.walking;
        let ask = WalkAsk { from, centres: self.centres, load, step, material };
        let way = self.sheet.pass(ask, MOST_STEPS.saturating_sub(self.steps));
        self.steps += way.len();
        if let Some(end) = way.last() {
            self.at = Some(*end);
        }
        way
    }

    /// The way from where the cutter stands to `to`, a place free of material: over the floor where it meets none,
    /// else over the top.
    fn link(&self, to: Point2) -> Stretch {
        if self.over_the_floor(to) { Stretch::Over(to) } else { Stretch::Above(to) }
    }

    /// Whether the cutter may go straight from where it stands to `to` over the floor: it meets no material, and its
    /// centre stays where it may stand, at every cell of the way within the centres or on their walls. Between two
    /// places of the walls round an island the way cuts across that ring, the cutter into the island: 0.013 mm at a
    /// ring of 5.5 mm. Read a cell apart, not crossed exactly as the rings of a pocket are: the centres are regions,
    /// the walls of a pocket's rings loops of pieces, and the way strays past a wall by under 0.001 mm between two
    /// reads.
    pub(super) fn over_the_floor(&self, to: Point2) -> bool {
        let Some(from) = self.at else { return false };
        let span = from.distance(to);
        let count = steps_of(Stride { span, step: self.sheet.cell() }, ALONG).unwrap_or(ALONG.max);
        let stands = |p: Point2| covered_from(self.centres, CoverAsk { p, reach: tol::OFFSET.mm });
        let inside = (0..=count).all(|k| stands(from + (to - from) * (f64::from(k) / f64::from(count))));
        inside && self.sheet.clear_along(&[Piece::Line(Segment2 { from, to })])
    }

    /// THE WAY BACK over the floor from where the cutter stands to `to`, the centre kept in one of `rooms`, those of
    /// the centres: straight, and round an island that stands between along its wall; `None` where it meets material.
    pub(super) fn back_to(&self, to: Point2, rooms: &[Room<T>]) -> Option<Vec<Piece>> {
        let ends = Segment2 { from: self.at?, to };
        if self.over_the_floor(to) {
            return Some(vec![Piece::Line(ends)]);
        }
        let room = rooms.iter().find(|room| room.holds(ends.from) && room.holds(to))?;
        room.way(ends).filter(|way| self.sheet.clear_along(way))
    }

    /// A RING ROUND EVERY WALL of `rooms` into `stretches`, each taken off the layer: reached over the floor or over
    /// the top where it is come to stands free, else gone down into by the entry asked along the ring itself. By
    /// `leading` each begins at the first place along it whose leads stay in the room and stand on the floor.
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::LeadHitsWall`] where no place of a wall lets its leads.
    pub(super) fn rings(
        &mut self,
        rooms: &[Room<T>],
        leading: Option<Leading>,
        stretches: &mut Vec<Stretch>,
    ) -> Result<(), PocketRefusal> {
        for room in rooms {
            for pieces in &room.loops {
                let stands =
                    |lap: &LedLoop| lap.begins().is_some_and(|at| self.over_the_floor(at) || self.sheet.free(at));
                let lap = match leading {
                    Some(leading) => leading
                        .fitted(pieces, |lap| room.takes(lap) && stands(lap))
                        .ok_or(PocketRefusal::LeadHitsWall)?,
                    None => LedLoop::bare(pieces.clone()),
                };
                let Some(start) = lap.begins() else { continue };
                if stands(&lap) {
                    stretches.push(self.link(start));
                    self.ran(&lap);
                    stretches.push(Stretch::Ring(lap));
                } else {
                    self.ran(&lap);
                    stretches.push(Stretch::Down(lap.pieces));
                }
            }
        }
        Ok(())
    }

    /// THE FINISHING RINGS round the walls of `rooms` into `stretches`, the stock they take laid into the layer: each
    /// by the leads asked, and with none led onto by an arc from the floor cleared, so the cutter meets the wall moving
    /// along it and leaves no mark there ([`Planner::onto`]). It is gone to over the floor every level cleared - where
    /// it is come to there, else at the place of the walls of the centres nearest that - and led in from there across
    /// the stock. Gone down into at its start, a ring would go through the stock standing the whole depth by the walls;
    /// it is so only with no leads and where the nearest place of the centres stands farther off than the stock, round
    /// a neck the stock closed.
    ///
    /// # Errors
    ///
    /// [`PocketRefusal::LeadHitsWall`] where no place of a wall lets its leads.
    pub(super) fn finishing(
        &mut self,
        rooms: &[Room<T>],
        onto: Finishing,
        stretches: &mut Vec<Stretch>,
    ) -> Result<(), PocketRefusal> {
        for room in rooms {
            for pieces in &room.loops {
                let cleared = |lap: &LedLoop| self.cleared_beside(lap.begins()?, onto.stock);
                let led = match onto.leading {
                    Some(leading) => {
                        let lap = leading.fitted(pieces, |lap| room.takes(lap) && cleared(lap).is_some());
                        Some(lap.ok_or(PocketRefusal::LeadHitsWall)?)
                    }
                    None => self.onto(pieces, room, onto.stock),
                };
                let lap = led.unwrap_or_else(|| LedLoop::bare(pieces.clone()));
                let (Some(start), Some(cleared)) = (lap.begins(), cleared(&lap)) else {
                    self.ran(&lap);
                    stretches.push(Stretch::Down(lap.pieces));
                    continue;
                };
                stretches.push(self.link(cleared));
                if cleared.distance(start) > tol::SAME_POINT.mm {
                    stretches.push(Stretch::Over(start));
                    self.sheet.cut(Segment2 { from: cleared, to: start });
                }
                self.ran(&lap);
                stretches.push(Stretch::Ring(lap));
            }
        }
        Ok(())
    }

    /// The place of the floor every level cleared a cutter comes to `start` from: `start` itself where the centres hold
    /// it, else the nearest place of their walls; `None` where that stands farther off than `stock`.
    fn cleared_beside(&self, start: Point2, stock: f64) -> Option<Point2> {
        if self.centres.iter().any(|centre| centre.contains(start)) {
            return Some(start);
        }
        on_walls(self.centres, start).filter(|on| on.distance(start) <= stock + tol::OFFSET.mm)
    }

    /// THE LOOP `ring` LED ONTO BY AN ARC nobody asked for: a quarter circle on the side away from the wall of `room`,
    /// along the ring where they meet, of the widest radius that has room - half the radius of the cutter, then half as
    /// wide each time, no less than the `stock`, for it begins as far off the ring as it is wide, on the floor the
    /// rings before cleared. Its start stands free of material in the centres, and all of it in the room; `None` where
    /// no radius does.
    fn onto(&self, ring: &[Piece], room: &Room<T>, stock: f64) -> Option<LedLoop> {
        let least = stock.max(LEAST_HELIX.mm);
        let widest = (self.sheet.radius() * CIRCLE_OF_RADIUS).max(least);
        let radii = std::iter::successors(Some(widest), |radius| Some(radius / 2.0));
        let led = |radius: f64| {
            let arc = Lead::Arc(LeadSize::new(Length::mm(radius)).ok()?);
            let leads = Leads { lead_in: arc, lead_out: Lead::Direct };
            Leading { leads, run: None, air: self.walking.material.other() }.of_loop(ring.to_vec())
        };
        let stands =
            |at: Point2| self.sheet.free(at) && covered_from(self.centres, CoverAsk { p: at, reach: tol::OFFSET.mm });
        let fits = |lap: &LedLoop| lap.begins().is_some_and(stands) && room.takes(lap);
        radii.take_while(|radius| *radius >= least).filter_map(led).find(fits)
    }

    /// The ring `lap` with its leads taken off the layer, the cutter standing where it ends.
    fn ran(&mut self, lap: &LedLoop) {
        self.sheet.cut_along(lap.whole());
        self.at = lap.ends().or(self.at);
    }

    /// Whether a round corner leaves ridges on the floor of this layer.
    pub(super) fn leaves_ridges(&self) -> bool {
        self.sheet.leaves_ridges()
    }

    /// Where the closed loop `pieces` takes something ([`Sheet::touched`]).
    pub(super) fn touched(&self, pieces: &[Piece], bridged: f64) -> Touched {
        self.sheet.touched(pieces, bridged)
    }

    /// ONE LOOP RUN WHERE IT IS `touched`, into `stretches`. A stretch of it is come to where it begins, which stands
    /// free. A whole loop is come to at its start where that stands free, else from `floor`, the place of the loop
    /// beside it that is cut already or stands in air, the cutter fed across; else it is gone down into along itself.
    pub(super) fn lap(
        &mut self,
        pieces: Vec<Piece>,
        floor: Option<Point2>,
        touched: Touched,
        stretches: &mut Vec<Stretch>,
    ) {
        let whole = match touched {
            Touched::Nowhere => return,
            Touched::Everywhere => pieces,
            Touched::In(runs) => {
                for run in runs {
                    let Some(start) = run.first().map(|piece| piece.start()) else { continue };
                    let link = self.link(start);
                    self.course(run, link, stretches);
                }
                return;
            }
        };
        let Some(start) = whole.first().map(|piece| piece.start()) else { return };
        if self.over_the_floor(start) || self.sheet.holds_none(start) {
            let link = self.link(start);
            self.course(whole, link, stretches);
        } else if let Some(floor) = floor.filter(|floor| self.sheet.holds_none(*floor)) {
            stretches.push(self.link(floor));
            self.sheet.cut(Segment2 { from: floor, to: start });
            self.course(whole, Stretch::Over(start), stretches);
        } else {
            self.sheet.cut_along(&whole);
            self.at = Some(start);
            stretches.push(Stretch::Down(whole));
        }
    }

    /// The stretch `run` cut, come to by `link`.
    fn course(&mut self, run: Vec<Piece>, link: Stretch, stretches: &mut Vec<Stretch>) {
        self.sheet.cut_along(&run);
        self.at = run.last().map(|piece| piece.end());
        stretches.push(link);
        stretches.push(Stretch::Course(run));
    }

    /// Material laid again into the layer where `more` holds: the stock a finishing pass takes.
    pub(super) fn lay_more(&mut self, more: impl Fn(Point2) -> bool) {
        self.sheet = self.sheet.with(more);
    }
}

/// The spot `index` let go.
fn kill(spots: &mut [Spot], index: usize) {
    if let Some(spot) = spots.get_mut(index) {
        *spot = None;
    }
}
