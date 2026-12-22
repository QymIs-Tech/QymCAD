//! The walk of an adaptive clearing over one layer of material: the material as cells ([`BlockLeft`], a height of
//! one where it stands, nothing where it is taken), the engagement of the cutter read on it, and a pass - steps of the
//! cutter each turned so the arc of its leading half in the material stays at or under the angle of the load. The
//! one job owned here: the measure of the engagement and the steps it lets the cutter take.

use std::f64::consts::{FRAC_PI_2, PI};

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{OffsetSide, Segment2};
use qymcad_math::{Angle, Length, Point2, Point3, Span2, Span3, Vec2, tol};

use crate::course::Course;
use crate::cut::fed;
use crate::flats::{CoverAsk, covered_from};
use crate::left::{BlockAsk, BlockLeft, BlockRefusal};
use crate::piece::Piece;
use crate::sweep::{Bottom, CutterSwept, Sweep3};
use crate::{Leg, MoveKind, Start};

/// Points of the leading half of the cutter its engagement is read at: one every 2 deg, the angle known to 2 deg.
const ARC_SAMPLES: u32 = 90;

/// Cells across the radius of the cutter: at r / 30 the edge of the material is known to r / 60, which errs the
/// engagement at 40 deg by 1.5 deg (d theta = (h / 2) / (r sin theta)). Past 2048 cells a side - a region over 68
/// radii across - the grid takes longer cells and the engagement is read coarser, at twice that 3 deg.
const CELLS_PER_RADIUS: f64 = 30.0;

/// The most a step turns either way: a quarter turn; past it the cutter would walk back over what it cut.
const MOST_TURN: f64 = FRAC_PI_2;

/// Halvings of the turn a step is searched by: twelve leave it known to a quarter turn over 4096, 0.02 deg.
const TURN_HALVINGS: u32 = 12;

/// Points round a circle the cutter is tried free on, at each of its radii: 10 deg apart, so at the rim of a cutter
/// of 6 mm no gap wider than 0.5 mm, five cells, is passed over.
const FREE_SAMPLES: u32 = 36;

/// The height of the material standing in the layer; the floor is at zero.
const STANDING: f32 = 1.0;

/// A LAYER OF MATERIAL over the places the cutter reaches, and the cutter seen from it.
pub(crate) struct Sheet {
    left: BlockLeft,
    cutter: CutterSwept,
}

/// A place of the centre and the way the cutter goes there, radians from +X.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Heading {
    /// The place.
    pub(crate) at: Point2,
    /// The way.
    pub(crate) angle: f64,
}

/// A pass asked: where it starts, the centres the cutter may stand on, the load, the step and the side of its way the
/// material is kept on.
#[derive(Clone, Copy)]
pub(crate) struct WalkAsk<'a, T: Copy> {
    /// Where it starts and the way it first goes.
    pub(crate) from: Heading,
    /// Where the centre of the cutter may stand.
    pub(crate) centres: &'a [Region<T>],
    /// The most engagement, radians.
    pub(crate) load: f64,
    /// How far a step goes, mm.
    pub(crate) step: f64,
    /// The side of its way the material is kept on: the right for climb with a clockwise spindle.
    pub(crate) material: OffsetSide,
}

/// A step tried: its turn, where it ends and its engagement there, infinite where it leaves the centres.
#[derive(Clone, Copy)]
struct Probe {
    turn: f64,
    next: Heading,
    engaged: f64,
}

impl Sheet {
    /// THE LAYER OVER `span`: cells of a thirtieth of the radius of the cutter (longer where the grid would pass its
    /// most), material over every cell whose middle `reached` holds, none elsewhere. The cutter is seen flat: the
    /// layer is the floor of a level, and what a corner leaves of it the rings along the walls take.
    ///
    /// # Errors
    ///
    /// [`BlockRefusal`] for a box that lays no grid.
    pub(crate) fn over(span: Span2, radius: Length, reached: impl Fn(Point2) -> bool) -> Result<Sheet, BlockRefusal> {
        let span = Span3 { min: Point3::at(span.min, 0.0), max: Point3::at(span.max, f64::from(STANDING)) };
        let whole = BlockLeft::whole(BlockAsk { span, cell: Length::mm(radius.mm / CELLS_PER_RADIUS) })?;
        let grid = whole.grid();
        let left = whole.laid(|cell| if reached(grid.middle_of(cell)) { STANDING } else { 0.0 });
        Ok(Sheet { left, cutter: CutterSwept { radius, bottom: Bottom::Flat } })
    }

    /// The layer with material laid again over every cell whose middle `more` holds: the stock of a finishing pass,
    /// which the walk was not asked to take.
    pub(crate) fn with(&self, more: impl Fn(Point2) -> bool) -> Sheet {
        let grid = self.left.grid();
        let left = self
            .left
            .laid(|cell| if more(grid.middle_of(cell)) { STANDING } else { self.left.height(cell).unwrap_or(0.0) });
        Sheet { left, cutter: self.cutter }
    }

    /// The side of a cell, mm.
    pub(crate) fn cell(&self) -> f64 {
        self.left.grid().cell().size()
    }

    /// The radius of the cutter, mm.
    pub(crate) fn radius(&self) -> f64 {
        self.cutter.radius.mm
    }

    /// Whether material stands at `at`.
    pub(crate) fn stands(&self, at: Point2) -> bool {
        self.left.height_over(at).is_some_and(|height| height > STANDING / 2.0)
    }

    /// THE ENGAGEMENT of the cutter standing at `at`: the arc of the leading half of its rim that lies in the
    /// material, radians, from 0 to pi, read a cell inside the rim. What the cutter takes stands nearer its centre than
    /// its radius; at a corner of the walls the rim lies along the edge of what any place of the centre reaches, and
    /// a band a cell thin there, read on the rim itself, counted 73 deg against a load of 64 deg, so the walk kept off
    /// the corner and left the band to the rings.
    pub(crate) fn engaged(&self, at: Heading) -> f64 {
        let start = at.angle - FRAC_PI_2;
        let inside = self.radius() - self.cell();
        let rim = |k: u32| at.at + way_at(start + PI * (f64::from(k) + 0.5) / f64::from(ARC_SAMPLES)) * inside;
        let buried = (0..ARC_SAMPLES).filter(|k| self.stands(rim(*k))).count();
        PI * f64::from(qymcad_value::count32(buried)) / f64::from(ARC_SAMPLES)
    }

    /// Whether no material stands under the cutter at `at`: at its middle, and round its rim, two thirds and a third
    /// of it.
    pub(crate) fn free(&self, at: Point2) -> bool {
        let round =
            |share: f64| (0..FREE_SAMPLES).all(|k| !self.stands(at + way_at(turned(k)) * (self.radius() * share)));
        !self.stands(at) && round(1.0) && round(2.0 / 3.0) && round(1.0 / 3.0)
    }

    /// A place of material on the circle `reach` round `at`, the first from +X counter-clockwise; `None` where none
    /// stands on it.
    pub(crate) fn material_round(&self, at: Point2, reach: f64) -> Option<Point2> {
        (0..FREE_SAMPLES).map(|k| at + way_at(turned(k)) * reach).find(|place| self.stands(*place))
    }

    /// Whether the cutter going along `way` meets no material: a way over the floor cut already.
    pub(crate) fn clear_along(&self, way: &[Piece]) -> bool {
        way.iter().filter_map(|piece| self.swept(*piece)).all(|sweep| self.left.met(&sweep).lowered == 0)
    }

    /// The material the cutter takes going straight along `way`: whether it took any.
    pub(crate) fn cut(&mut self, way: Segment2) -> bool {
        let sweep = self.straight(way);
        self.left.cut(&sweep).lowered > 0
    }

    /// The material the cutter takes going along `pieces`, each read as the move a pass makes of it.
    pub(crate) fn cut_along<'a>(&mut self, pieces: impl IntoIterator<Item = &'a Piece>) {
        for piece in pieces {
            if let Some(sweep) = self.swept(*piece) {
                self.left.cut(&sweep);
            }
        }
    }

    /// The cutter going along `piece` on the floor, read as the move a pass makes of it; `None` for one of no move.
    fn swept(&self, piece: Piece) -> Option<Sweep3> {
        let step = fed(MoveKind::Cut, piece, 0.0).ok()?;
        let leg = Leg { start: Start::At(Point3::at(piece.start(), 0.0)), step: &step };
        Some(Sweep3::new(leg.course()?, self.cutter))
    }

    /// The cutter going straight along `way` on the floor.
    fn straight(&self, way: Segment2) -> Sweep3 {
        Sweep3::new(Course::Straight { from: Point3::at(way.from, 0.0), to: Point3::at(way.to, 0.0) }, self.cutter)
    }

    /// THE PASS from `ask.from`, its steps cut off the layer as they are taken: each step turned towards the material
    /// as far as the engagement at its end stays at or under the load ([`Sheet::step`]), its end kept in the
    /// centres. It goes straight on over the floor while it meets nothing, as far as the cutter must go to reach
    /// material up to two radii away; it ends there, where no turn is at or under the load, or after `most`
    /// steps. The steps at its end that took nothing are left out.
    pub(crate) fn pass<T: Copy>(&mut self, ask: WalkAsk<'_, T>, most: usize) -> Vec<Point2> {
        let mut way = Vec::new();
        let mut taken = 0;
        let mut idle = 0.0;
        let mut at = ask.from;
        while way.len() < most && idle <= self.radius() + 2.0 * ask.step {
            let Some(next) = self.step(ask, at) else { break };
            if self.cut(Segment2 { from: at.at, to: next.at }) {
                idle = 0.0;
                taken = way.len() + 1;
            } else {
                idle += ask.step;
            }
            way.push(next.at);
            at = next;
        }
        way.truncate(taken);
        way
    }

    /// THE NEXT STEP from `at`. A quarter turn towards the material whose engagement is above nothing and at most the
    /// load hugs the material; with no material that way the cutter goes straight on, turned towards it only as far
    /// as the load lets where straight on is past it; with the quarter turn past the load the turn is searched by
    /// halves between it and straight on, or between straight on and the quarter turn away. `None` where every turn
    /// is past the load or leaves the centres.
    fn step<T: Copy>(&self, ask: WalkAsk<'_, T>, at: Heading) -> Option<Heading> {
        let side = match ask.material {
            OffsetSide::Left => 1.0,
            OffsetSide::Right => -1.0,
        };
        let towards = self.probe(ask, at, side * MOST_TURN);
        if towards.engaged > 0.0 && towards.engaged <= ask.load {
            return Some(towards.next);
        }
        let ahead = self.probe(ask, at, 0.0);
        if towards.engaged <= 0.0 {
            return Some(if ahead.engaged <= ask.load {
                ahead.next
            } else {
                self.halved(ask, at, ahead.turn, towards)
            });
        }
        if ahead.engaged <= ask.load {
            return Some(self.halved(ask, at, towards.turn, ahead));
        }
        let away = self.probe(ask, at, -side * MOST_TURN);
        (away.engaged <= ask.load).then(|| self.halved(ask, at, ahead.turn, away))
    }

    /// The step of the turn between `over`, past the load, and `under`, at or under it: the one nearest `over` found
    /// with its engagement at or under the load.
    fn halved<T: Copy>(&self, ask: WalkAsk<'_, T>, at: Heading, over: f64, under: Probe) -> Heading {
        let mut over = over;
        let mut under = under;
        for _ in 0..TURN_HALVINGS {
            let middle = self.probe(ask, at, f64::midpoint(over, under.turn));
            if middle.engaged <= ask.load {
                under = middle;
            } else {
                over = middle.turn;
            }
        }
        under.next
    }

    /// The step from `at` turned by `turn`; one that ends past the walls of the centres ends at the place of the walls
    /// nearest that end, so a walk along a wall gets into its corner; one whose middle leaves them at the place nearest
    /// its middle; and none where that place is less than a quarter of a step on.
    fn probe<T: Copy>(&self, ask: WalkAsk<'_, T>, at: Heading, turn: f64) -> Probe {
        let angle = at.angle + turn;
        let end = at.at + way_at(angle) * ask.step;
        let past = Probe { turn, next: Heading { at: end, angle }, engaged: f64::INFINITY };
        let landed = if ask.centres.iter().any(|region| region.contains(end)) {
            Landing::AsAsked
        } else {
            let Some(on) = on_walls(ask.centres, end) else { return past };
            Landing::Moved(on)
        };
        // a chord whose middle leaves the centres passes a wall that bulges in (the ring round an island): it ends at
        // the wall nearest its middle. Its sag is step^2 / 8R - a step of 0.75 mm between two places on the ring of an
        // island 5.26 mm round dipped 0.0134 mm into it, past what a cut keeps off a wall (0.013 mm); half of it dips a
        // quarter of that. The middle is read as the way over the floor reads its places, on the walls within
        // tol::OFFSET, so a step along a straight wall keeps its length
        let reached = match landed {
            Landing::AsAsked => end,
            Landing::Moved(on) => on,
        };
        let middle = at.at + (reached - at.at) * 0.5;
        let landing = if covered_from(ask.centres, CoverAsk { p: middle, reach: tol::OFFSET.mm }) {
            landed
        } else {
            on_walls(ask.centres, middle).map_or(landed, Landing::Moved)
        };
        let to = match landing {
            Landing::AsAsked => return Probe { engaged: self.engaged(past.next), ..past },
            Landing::Moved(to) => to,
        };
        if to.distance(at.at) < ask.step / 4.0 {
            return past;
        }
        let next = Heading { at: to, angle: (to - at.at).heading().to_radians() };
        Probe { turn, next, engaged: self.engaged(next) }
    }
}

/// Where a step of the walk lands: where it was asked, or moved onto the walls of the centres.
#[derive(Clone, Copy)]
enum Landing {
    AsAsked,
    Moved(Point2),
}

/// The place of the walls of `centres` nearest `p`; `None` where they have no edge.
pub(super) fn on_walls<T: Copy>(centres: &[Region<T>], p: Point2) -> Option<Point2> {
    let walls = centres.iter().flat_map(|region| std::iter::once(&region.outer).chain(&region.holes));
    let on = walls.filter_map(|wall| wall.nearest_station(p)).map(|station| station.at.point);
    on.min_by(|one, other| one.distance(p).total_cmp(&other.distance(p)))
}

/// The least load a walk takes, radians: the arc of two of the points its engagement is read at; under it every step
/// that meets material reads past the load and the walk takes nothing.
pub(crate) fn least_load() -> f64 {
    2.0 * PI / f64::from(ARC_SAMPLES)
}

/// The angle of the `k`th of [`FREE_SAMPLES`] points round a circle.
fn turned(k: u32) -> f64 {
    2.0 * PI * f64::from(k) / f64::from(FREE_SAMPLES)
}

/// The way of length one at `angle` radians from +X ([`Vec2::at_heading`]).
fn way_at(angle: f64) -> Vec2 {
    Vec2::at_heading(Angle::radians(angle))
}
