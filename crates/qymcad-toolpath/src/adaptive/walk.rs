//! The walk of an adaptive clearing over one layer of material: the material as cells ([`BlockLeft`], a height of
//! one where it stands, nothing where it is taken), the engagement of the cutter read on it, and a pass - steps of the
//! cutter each turned so the arc of its leading half in the material stays at or under the angle of the load. The
//! one job owned here: the measure of the engagement and the steps it lets the cutter take.

use std::f64::consts::{FRAC_PI_2, PI};

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{OffsetSide, Segment2};
use qymcad_math::{Angle, Box2, Length, Point2, Point3, Span2, Span3, Vec2, tol};

use crate::course::Course;
use crate::cut::fed;
use crate::flats::{CoverAsk, covered_from};
use crate::left::{BlockAsk, BlockLeft, BlockRefusal};
use crate::piece::Piece;
use crate::rings::Room;
use crate::sweep::{Bottom, CutterSwept, Sweep3};
use crate::{Leg, MoveKind, Start};
use qymcad_value::{CountRange, Stride, steps_of};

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

/// The height of what the rim of a cutter of a round corner passed and its flat did not: no material in the way of the
/// cutter, a ridge still to clear.
const RIMMED: f64 = 0.25;

/// A LAYER OF MATERIAL over the places the cutter reaches, and the cutter seen from it.
#[derive(Clone)]
pub(crate) struct Sheet {
    left: BlockLeft,
    cutter: CutterSwept,
    /// The middle of the cutter that leaves the floor clear, of one with a round corner; `None` where all of it does.
    clearing: Option<CutterSwept>,
}

/// What the layer of a room is read by ([`Sheet::standing`]).
#[derive(Clone, Copy)]
pub(crate) struct Reached {
    /// The box of the plane its material stands in.
    pub(crate) over: Span2,
    /// The radius of the cutter that clears it.
    pub(crate) radius: Length,
    /// The radius its reach is painted with: the cutter's, or less by the layer on the walls that is let stand.
    pub(crate) paint: Length,
}

/// Where along a loop the cutter takes something.
#[derive(Debug)]
pub(crate) enum Touched {
    /// Nowhere: the loop runs through air.
    Nowhere,
    /// All the way round.
    Everywhere,
    /// On these stretches of it.
    In(Vec<Vec<Piece>>),
}

/// How far a cutter asked where it stands is taken to go, mm: far under a cell.
const ON_THE_SPOT: f64 = 1e-3;

/// How many parts a piece of a loop is read in at most.
const PARTS: CountRange = CountRange { min: 1, max: 65_536 };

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
        let whole = Sheet::whole(span, radius)?;
        let grid = whole.grid();
        let left = whole.laid(|cell| if reached(grid.middle_of(cell)) { STANDING } else { 0.0 });
        Ok(Sheet { left, cutter: CutterSwept { radius, bottom: Bottom::Flat }, clearing: None })
    }

    /// The layer with material laid again over every cell whose middle `more` holds: the stock of a finishing pass,
    /// which the walk was not asked to take.
    pub(crate) fn with(&self, more: impl Fn(Point2) -> bool) -> Sheet {
        let grid = self.left.grid();
        let left = self
            .left
            .laid(|cell| if more(grid.middle_of(cell)) { STANDING } else { self.left.height(cell).unwrap_or(0.0) });
        Sheet { left, ..self.clone() }
    }

    /// THE LAYER OF A ROOM WHERE MATERIAL STANDS IN PLACES, over what the box of `reached` holds of the box the cutter
    /// reaches from `room`: every cell whose middle a cutter with its centre in `room` reaches and `stands` holds. The
    /// reach is painted - the room itself and a cutter run round its walls - not measured a cell at a time: a room read
    /// off a mesh has thousands of edges. `None` where the two boxes share no place.
    ///
    /// # Errors
    ///
    /// [`BlockRefusal`] for a box that lays no grid.
    pub(crate) fn standing<T: Copy>(
        room: &Room<T>,
        reached: Reached,
        stands: impl Fn(Point2) -> bool,
    ) -> Result<Option<Sheet>, BlockRefusal> {
        let Reached { over, radius, paint } = reached;
        let Box2::Spanned(over) = room.region.outer.bounds().grown(radius).common(Box2::Spanned(over)) else {
            return Ok(None);
        };
        let size = over.max - over.min;
        if size.x <= 0.0 || size.y <= 0.0 {
            return Ok(None);
        }
        let left = Sheet::whole(over, radius)?;
        let painted = CutterSwept { radius: paint, bottom: Bottom::Flat };
        let mut unreached = Sheet { left, cutter: painted, clearing: None };
        let _top = unreached.left.sink(over, 0.0, |y| room.region.runs_at(y));
        unreached.cut_along(room.loops.iter().flatten());
        let grid = unreached.left.grid();
        let holds = |cell| {
            let missed = unreached.left.height(cell).is_some_and(|height| height < STANDING);
            if missed && stands(grid.middle_of(cell)) { STANDING } else { 0.0 }
        };
        let left = unreached.left.laid(holds);
        Ok(Some(Sheet { left, cutter: CutterSwept { radius, bottom: Bottom::Flat }, clearing: None }))
    }

    /// The layer over `span` with material everywhere, in the cells a cutter of `radius` is read by.
    fn whole(span: Span2, radius: Length) -> Result<BlockLeft, BlockRefusal> {
        let span = Span3 { min: Point3::at(span.min, 0.0), max: Point3::at(span.max, f64::from(STANDING)) };
        BlockLeft::whole(BlockAsk { span, cell: Length::mm(radius.mm / CELLS_PER_RADIUS) })
    }

    /// The layer cut by a cutter whose floor stands clear within `radius` of its axis alone: past it the round of its
    /// corner leaves a ridge.
    pub(crate) fn cleared_within(self, radius: Length) -> Sheet {
        let bottom = Bottom::Flat;
        let clearing = (radius.mm < self.cutter.radius.mm).then_some(CutterSwept { radius, bottom });
        Sheet { clearing, ..self }
    }

    /// Whether the round of the corner of the cutter leaves ridges ([`Sheet::cleared_within`]).
    pub(crate) fn leaves_ridges(&self) -> bool {
        self.clearing.is_some()
    }

    /// The area of the material standing in the layer, mm^2: none where it is zero.
    pub(crate) fn area(&self) -> f64 {
        let stands = |heights: &[f32]| heights.iter().filter(|height| **height > STANDING / 2.0).count();
        let cells: usize = self.left.tiles().iter().map(|tile| stands(tile.heights())).sum();
        qymcad_value::real(cells) * self.cell() * self.cell()
    }

    /// THE STRETCHES OF THE CLOSED LOOP `pieces` ON WHICH THE CUTTER TAKES SOMETHING, in the way it runs, each begun
    /// and ended where the cutter stands free; a stretch of air no longer than `bridged` between two of them is run
    /// through.
    pub(crate) fn touched(&self, pieces: &[Piece], bridged: f64) -> Touched {
        let step = self.radius() / 2.0;
        let cut: Vec<Piece> = pieces
            .iter()
            .flat_map(|piece| {
                let parts = steps_of(Stride { span: piece.length(), step }, PARTS).unwrap_or(PARTS.max);
                piece.divided(parts)
            })
            .collect();
        let takes = self.takes(&cut);
        let Some(first) = takes.iter().position(|takes| *takes) else { return Touched::Nowhere };
        let Some(air) = (0..takes.len()).find(|at| !takes.get(*at).copied().unwrap_or(true)) else {
            return Touched::Everywhere;
        };
        // begun where the air gives way to the material, so no stretch runs over the start of the loop
        let turned = |at: usize| (first.max(air) + at) % cut.len();
        let begun = (0..cut.len()).find(|at| {
            let before = turned(*at + cut.len() - 1);
            takes.get(turned(*at)).copied().unwrap_or(false) && !takes.get(before).copied().unwrap_or(false)
        });
        let Some(begun) = begun else { return Touched::Everywhere };
        let mut runs: Vec<Vec<Piece>> = Vec::new();
        let mut gap: Vec<Piece> = Vec::new();
        for at in 0..cut.len() {
            let place = turned(begun + at);
            let (Some(piece), Some(takes)) = (cut.get(place), takes.get(place)) else { continue };
            if !*takes {
                gap.push(*piece);
                continue;
            }
            match runs.last_mut().filter(|_| crate::piece::length_of(&gap) <= bridged) {
                Some(run) => run.append(&mut gap),
                None => runs.push(Vec::new()),
            }
            gap.clear();
            if let Some(run) = runs.last_mut() {
                run.push(*piece);
            }
        }
        Touched::In(runs)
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
    /// of it; there, by its cells ([`Sheet::holds_none`]): a crest narrower than the points are apart, left between two
    /// passes, stands between them - 0.5 mm wide under a cutter of 6 mm, a step of 2.5 mm high.
    pub(crate) fn free(&self, at: Point2) -> bool {
        let round =
            |share: f64| (0..FREE_SAMPLES).all(|k| !self.stands(at + way_at(turned(k)) * (self.radius() * share)));
        !self.stands(at) && round(1.0) && round(2.0 / 3.0) && round(1.0 / 3.0) && self.holds_none(at)
    }

    /// Whether the cutter going along each of `pieces` takes material or clears a ridge.
    fn takes(&self, pieces: &[Piece]) -> Vec<bool> {
        let along = |cutter: CutterSwept, z: f64| -> Vec<Option<Sweep3>> {
            pieces.iter().map(|piece| swept_at(*piece, z, cutter)).collect()
        };
        let mut takes = self.left.taken_by(&along(self.cutter, self.passed()));
        if let Some(clearing) = self.clearing {
            for (takes, clears) in takes.iter_mut().zip(self.left.taken_by(&along(clearing, 0.0))) {
                *takes |= clears;
            }
        }
        takes
    }

    /// The height the whole of the cutter leaves of the layer.
    fn passed(&self) -> f64 {
        if self.clearing.is_some() { RIMMED } else { 0.0 }
    }

    /// Whether the cutter standing at `at` takes nothing, read the way a pass takes it - by the cells whose middle it
    /// covers - but for those half a cell from its rim, which the rim rounds onto beside a place just cut. A cell
    /// farther in is material however few they are: the core the rings of a room close on is 0.14 x 0.39 mm, four cells
    /// under a cutter of 6 mm, and as high as the layer. [`Sheet::free`] asks the rim itself.
    pub(crate) fn holds_none(&self, at: Point2) -> bool {
        let spot = Segment2 { from: at, to: Point2 { x: at.x + ON_THE_SPOT, y: at.y } };
        let rim = (self.cell() / 2.0).min(self.radius() / 2.0);
        let within = CutterSwept { radius: Length::mm(self.radius() - rim), ..self.cutter };
        swept_at(Piece::Line(spot), self.passed(), within).is_none_or(|sweep| self.left.met(&sweep).lowered == 0)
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
        let taken = self.left.cut(&straight(way, self.passed(), self.cutter)).lowered > 0;
        if let Some(clearing) = self.clearing {
            self.left.cut(&straight(way, 0.0, clearing));
        }
        taken
    }

    /// The material the cutter takes going along `pieces`, each read as the move a pass makes of it.
    pub(crate) fn cut_along<'a>(&mut self, pieces: impl IntoIterator<Item = &'a Piece>) {
        let pieces: Vec<Piece> = pieces.into_iter().copied().collect();
        let along = |cutter: CutterSwept, z: f64| -> Vec<Sweep3> {
            pieces.iter().filter_map(|piece| swept_at(*piece, z, cutter)).collect()
        };
        // the cutter all the way first, then its middle: heights only fall, so the order leaves the same layer
        self.left.cut_by_all(&along(self.cutter, self.passed()));
        if let Some(clearing) = self.clearing {
            self.left.cut_by_all(&along(clearing, 0.0));
        }
    }

    /// The cutter going along `piece`, read as the move a pass makes of it; `None` for one of no move.
    fn swept(&self, piece: Piece) -> Option<Sweep3> {
        swept_at(piece, self.passed(), self.cutter)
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

/// The cutter `cutter` going straight along `way` at the level `z`.
fn straight(way: Segment2, z: f64, cutter: CutterSwept) -> Sweep3 {
    Sweep3::new(Course::Straight { from: Point3::at(way.from, z), to: Point3::at(way.to, z) }, cutter)
}

/// The cutter `cutter` going along `piece` at the level `z`, read as the move a pass makes of it; `None` for one of no
/// move.
pub(crate) fn swept_at(piece: Piece, z: f64, cutter: CutterSwept) -> Option<Sweep3> {
    let step = fed(MoveKind::Cut, piece, z).ok()?;
    let leg = Leg { start: Start::At(Point3::at(piece.start(), z)), step: &step };
    Some(Sweep3::new(leg.course()?, cutter))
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
