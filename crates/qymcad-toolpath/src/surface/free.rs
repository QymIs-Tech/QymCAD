//! The places a tip may stand at one height: the plane cut into cells that are free whole, stopped whole, or crossed by
//! the edge between; the edge followed through those. The one job owned here: the regions of those places, none of
//! them further into the part than the tolerance, no wall missed.
//!
//! What makes it sure:
//! - A cell is free whole when the form made wider by the half diagonal of the cell stands free at its middle, stopped
//!   whole when the form made narrower by as much is stopped there: no place in it needs a try of its own.
//! - A cell neither of them settles is cut in four until it is as small as the room of the form at the tolerance
//!   ([`super::form::TouchForm::room`]). What is answered free in it is spanned by places tried and found free, so a
//!   wall however thin that reaches into it goes in by the tolerance at most.
//! - A cell stopped at all its corners, the tip going down from two of them towards each other, or free at two corners
//!   across, may hold a passage narrower than itself: it is cut on, down to the tolerance.
//! - Two cells side by side read the same corners and the same crossings of their common side, by their places on one
//!   lattice of whole numbers: every loop closes without a weld.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge, Winding};
use qymcad_math::{Length, Point2, Point3, Span2, Unit2, Vec2, tol};
use qymcad_mesh::HighestAsk;
use qymcad_threads::Handed;
use qymcad_value::{CountRange, Stride, steps_of};

use super::form::TouchForm;
use super::lowered::thinned;
use super::short::WayOver;
use super::touch::Touch;
use super::{Dropped, FreeAsk, Sought, SurfaceRefusal, sound};

/// The most cells of the first cutting along a side.
const FIRST_CELLS: CountRange = CountRange { min: 1, max: 4096 };
/// The most times a cell is cut in four past the room of the form.
const MOST_DEEPER: u32 = 10;
/// The most times the first cells are cut down to that room.
const MOST_CUTS: u32 = 14;
/// The most cells read: a relief of 150 x 150 mm with 3.6 m of edge took 105 thousand at 0.01 mm under a ball of 6 mm.
const MOST_CELLS: usize = 8_000_000;
/// How near the edge is closed on, as a share of the tolerance; the points of a straight wall then stand on one line
/// within it.
const CLOSED_SHARE: f64 = 5e-3;
/// How near it is closed on at least, as a share of how coarse it is drawn: closed on nearer, the edge of a roughing
/// drawn 0.017 mm off took two tries more of every side of a cell than its points left out ever show.
const CLOSED_OF_DRAWN: f64 = 0.04;
/// How far off a straight way a point is left out, as a share of the tolerance.
pub(super) const THINNED_SHARE: f64 = 0.02;
/// How far over the height asked a place may rest and still be free, as a share of the tolerance: a floor lying at that
/// very height, its corners rounded to single precision by the file, is stood on.
const LEVEL_SHARE: f64 = 0.01;
/// How far off the height asked the middle of a way across may rest and the way is not bent, as a share of the
/// tolerance.
const HEIGHT_SHARE: f64 = 0.5;
/// How far into the part the middle of a way across a cell may stand and the way is not bent, as a share of the
/// tolerance. Round the corner of a housing of a radius of 6 mm the ways across cells of 0.14 mm go 0.0004 mm in: bent
/// until they were as short as the tolerance they took 35 thousand drops of the cutter a level, 3 s.
const SAG_SHARE: f64 = 0.1;
/// Times a way across a cell is bent onto the edge, each time in two: a corner of the edge within a cell is reached at
/// the first, a round of the radius of the cell at the third.
const MOST_BENDS: u32 = 6;
/// Two ways down of a cosine over this go the same way: no passage lies between them, only the bend of one edge.
const SAME_WAY: f64 = 0.3;
/// How many cells are cut before each is walked by itself: enough for the threads to share the edge, wherever it runs.
/// The same on any number of threads, so the places answered are too.
const WALKS: usize = 256;

/// A place of the lattice, by its column and row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Node {
    column: u32,
    row: u32,
}

/// A cell: its lower corner and its side, in steps of the lattice.
#[derive(Clone, Copy, Debug)]
struct Cell {
    corner: Node,
    side: u32,
}

/// How near the edge of the free places is drawn, mm.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    /// How near it was closed on.
    close: f64,
    /// How far off a straight way a point of it is left out.
    off: f64,
}

/// Whether the tip may stand at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stand {
    Free,
    Stopped,
}

/// A side between two places of the lattice, the lower first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Side {
    low: Node,
    high: Node,
}

/// A side run along from one place of the lattice to another.
#[derive(Clone, Copy, Debug)]
struct Run {
    from: Node,
    to: Node,
}

/// Where a piece of an edge begins or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum End {
    /// At a place of the lattice: on the edge of the box.
    Node(Node),
    /// Where the edge crosses a side.
    Crossing(Side),
}

/// A piece of the edge of the free places, those on its left.
#[derive(Clone, Debug)]
struct Piece {
    from: End,
    to: End,
    /// Its points but the last.
    points: Vec<Point2>,
}

/// A way from a place the tip may stand at to one it may not.
#[derive(Clone, Copy, Debug)]
struct Closing<P> {
    free: P,
    stopped: P,
}

/// A corner of a cell the tip is stopped at, and the way it goes down from there.
#[derive(Clone, Copy, Debug)]
struct StoppedAt {
    at: Point2,
    down: Unit2,
}

/// A way with free places on its left, across a cell.
#[derive(Clone, Copy, Debug)]
struct Across {
    from: Point2,
    to: Point2,
}

/// The lattice the cells are cut on.
#[derive(Clone, Copy, Debug)]
struct Lattice {
    corner: Point2,
    /// How far apart its places stand along X and along Y.
    step: Vec2,
    columns: u32,
    rows: u32,
    /// The side of a first cell.
    first: u32,
    /// The side of a cell as small as the room of the form.
    room: u32,
}

/// How finely the plane is cut.
#[derive(Clone, Copy, Debug)]
struct Fineness {
    /// The half diagonal of a cell whose edge is followed.
    room: f64,
    /// How small a cell is cut in search of a passage.
    tolerance: f64,
}

/// What the cells are read by: the same for every walk of one asking.
#[derive(Clone, Copy)]
struct Asked<'a> {
    dropped: &'a Dropped<'a>,
    z: f64,
    tolerance: f64,
    /// How near the edge is closed on, mm.
    close: f64,
    lattice: Lattice,
}

/// The walk over the cells.
struct Walk<'a> {
    asked: Asked<'a>,
    stands: HashMap<Node, Stand>,
    crossings: HashMap<Side, Point2>,
    /// The cells left whole, in the order they were settled.
    cells: Vec<Cell>,
    /// How many cells were read, by every walk of the same places together.
    read: &'a AtomicUsize,
}

/// A place in the order of the walk while its first cells are cut: a cell settled, or one to be cut on by a walk of
/// its own.
#[derive(Clone, Copy, Debug)]
enum Front {
    Settled(Cell),
    Open(Cell),
}

/// A cell left whole with the places read round it, counter-clockwise, and whether the tip may stand at each.
struct Rounded {
    cell: Cell,
    round: Vec<Node>,
    stands: Vec<Stand>,
}

impl Rounded {
    /// The place after `place` round the cell.
    fn next(&self, place: usize) -> usize {
        (place + 1) % self.round.len()
    }

    /// The sides of its round the edge crosses, each from its free end to its stopped one.
    fn crossed(&self) -> impl Iterator<Item = Closing<Node>> + '_ {
        (0..self.round.len()).filter_map(|place| {
            let (from, to) = (self.round[place], self.round[self.next(place)]);
            match (self.stands[place], self.stands[self.next(place)]) {
                (Stand::Free, Stand::Stopped) => Some(Closing { free: from, stopped: to }),
                (Stand::Stopped, Stand::Free) => Some(Closing { free: to, stopped: from }),
                (Stand::Free, Stand::Free) | (Stand::Stopped, Stand::Stopped) => None,
            }
        })
    }
}

/// THE PLACES THE TIP OF `dropped` MAY STAND as `ask` says ([`Dropped::free_at`]).
pub(super) fn free_at(
    dropped: &Dropped<'_>,
    ask: FreeAsk,
    off: Length,
    stopped: &dyn Fn() -> bool,
) -> Result<Vec<Region<()>>, SurfaceRefusal> {
    let FreeAsk { z, over, tolerance } = ask;
    let tolerance = sound(tolerance)?;
    if !z.is_finite() {
        return Err(SurfaceRefusal::NoBox);
    }
    let lattice = Lattice::over(over, Fineness { room: dropped.form.room(tolerance), tolerance })?;
    let z = z + (tolerance * LEVEL_SHARE).max(tol::EXTREME_SAME.mm);
    let read = AtomicUsize::new(0);
    let close = (tolerance * CLOSED_SHARE).max(off.mm * CLOSED_OF_DRAWN);
    let mut walk = Walk::new(Asked { dropped, z, tolerance, close, lattice }, &read);
    walk.settle(stopped)?;
    let pieces = walk.pieces(stopped)?;
    regions_of(&joined(&pieces)?, Drawn { close, off: off.mm })
}

impl Lattice {
    /// The lattice over the box `over` for cells of the half diagonal `room`, cut on down to `tolerance`.
    fn over(over: Span2, fine: Fineness) -> Result<Lattice, SurfaceRefusal> {
        let Fineness { room, tolerance } = fine;
        let size = over.max - over.min;
        if !(size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0) {
            return Err(SurfaceRefusal::NoBox);
        }
        let across = room * std::f64::consts::SQRT_2;
        let mut cuts = 0;
        let mut first = across;
        while first * 2.0 <= size.x.max(size.y) && cuts < MOST_CUTS {
            first *= 2.0;
            cuts += 1;
        }
        let mut deeper = 0;
        let mut least = across;
        while least > tolerance && deeper < MOST_DEEPER {
            least *= 0.5;
            deeper += 1;
        }
        let refused = SurfaceRefusal::TooFine { tolerance: Length::mm(tolerance) };
        let along = |span: f64| steps_of(Stride { span, step: first }, FIRST_CELLS).ok_or(refused);
        let first = 1_u32 << (cuts + deeper);
        let count = |span: f64| along(span)?.checked_mul(first).ok_or(refused);
        let columns = count(size.x)?;
        let rows = count(size.y)?;
        Ok(Lattice {
            corner: over.min,
            step: Vec2 { x: size.x / f64::from(columns), y: size.y / f64::from(rows) },
            columns,
            rows,
            first,
            room: 1 << deeper,
        })
    }

    fn at(&self, node: Node) -> Point2 {
        let Node { column, row } = node;
        self.corner + Vec2 { x: f64::from(column) * self.step.x, y: f64::from(row) * self.step.y }
    }

    /// Whether the side lies on the edge of the box.
    fn on_edge(&self, side: Side) -> bool {
        let Side { low, high } = side;
        let upright = low.column == high.column && (low.column == 0 || low.column == self.columns);
        let level = low.row == high.row && (low.row == 0 || low.row == self.rows);
        upright || level
    }

    /// The box of a cell.
    fn span(&self, cell: Cell) -> Span2 {
        let [min, _, max, _] = cell.corners();
        Span2 { min: self.at(min), max: self.at(max) }
    }
}

impl Cell {
    /// Its corners, counter-clockwise from the lower one.
    fn corners(self) -> [Node; 4] {
        let Cell { corner: Node { column, row }, side } = self;
        let (right, top) = (column + side, row + side);
        [Node { column, row }, Node { column: right, row }, Node { column: right, row: top }, Node { column, row: top }]
    }

    /// The four it is cut into.
    fn quarters(self) -> [Cell; 4] {
        let half = self.side / 2;
        let Node { column, row } = self.corner;
        [
            Node { column, row },
            Node { column: column + half, row },
            Node { column, row: row + half },
            Node { column: column + half, row: row + half },
        ]
        .map(|corner| Cell { corner, side: half })
    }
}

impl Side {
    fn of(run: Run) -> Side {
        let Run { from: one, to: other } = run;
        Side { low: one.min(other), high: one.max(other) }
    }

    /// The place half way; `None` on a side of one step.
    fn middle(self) -> Option<Node> {
        let Side { low, high } = self;
        let half = |from: u32, to: u32| from + (to - from) / 2;
        let long = (high.column - low.column).max(high.row - low.row);
        (long > 1).then(|| Node { column: half(low.column, high.column), row: half(low.row, high.row) })
    }
}

impl<'a> Walk<'a> {
    /// A walk at its beginning, the cells it reads counted with those of `read`.
    fn new(asked: Asked<'a>, read: &'a AtomicUsize) -> Walk<'a> {
        Walk { asked, stands: HashMap::new(), crossings: HashMap::new(), cells: Vec::new(), read }
    }

    /// What stops the tip at `at`; `None` where it may stand.
    fn stopped(&self, at: Point2) -> Option<Touch> {
        self.asked.dropped.stopped_by(&self.asked.dropped.form, at, self.asked.z)
    }

    /// What stops the tip at a place of the lattice, whether it may stand there kept; `None` where it may.
    fn stand(&mut self, node: Node) -> Option<Touch> {
        if self.stands.get(&node) == Some(&Stand::Free) {
            return None;
        }
        let by = self.stopped(self.asked.lattice.at(node));
        self.stands.entry(node).or_insert(if by.is_some() { Stand::Stopped } else { Stand::Free });
        by
    }

    /// EVERY CELL SETTLED: free whole, stopped whole, or as small as the edge through it asks. The first cells are cut
    /// until there are [`WALKS`] of them, each walked by itself on the threads of the surface and put in in the order
    /// of the walk.
    fn settle(&mut self, stopped: &dyn Fn() -> bool) -> Result<(), SurfaceRefusal> {
        let front = self.first_cut()?;
        let Walk { asked, read, .. } = *self;
        let under = |place: &Front| {
            let mut walk = Walk::new(asked, read);
            match place {
                Front::Settled(cell) => walk.cells.push(*cell),
                Front::Open(cell) => walk.settle_under(*cell)?,
            }
            Ok(walk)
        };
        let walked =
            asked.dropped.surface.abreast(&front, Handed::OneByOne, stopped, under).ok_or(SurfaceRefusal::Stopped)?;
        for walk in walked {
            let Walk { stands, cells, .. } = walk?;
            self.cells.extend(cells);
            for (node, stand) in stands {
                self.stands.entry(node).or_insert(stand);
            }
        }
        Ok(())
    }

    /// The cells of the lattice cut level by level until [`WALKS`] of them wait to be cut on, in the order of the walk.
    fn first_cut(&mut self) -> Result<Vec<Front>, SurfaceRefusal> {
        let Lattice { columns, rows, first, .. } = self.asked.lattice;
        let starts = |count: u32| (0..count / first).map(move |place| place * first);
        let mut front: Vec<Front> = starts(rows)
            .flat_map(|row| starts(columns).map(move |column| Cell { corner: Node { column, row }, side: first }))
            .map(Front::Open)
            .collect();
        let open = |front: &[Front]| front.iter().filter(|place| matches!(place, Front::Open(_))).count();
        while (1..WALKS).contains(&open(&front)) {
            let mut next = Vec::with_capacity(front.len().saturating_mul(4));
            for place in front {
                match place {
                    Front::Settled(cell) => next.push(Front::Settled(cell)),
                    Front::Open(cell) => {
                        self.counted()?;
                        if self.settled(cell) {
                            next.push(Front::Settled(cell));
                        } else {
                            // the last quarter is walked first, as a cell waiting last is taken first
                            next.extend(cell.quarters().into_iter().rev().map(Front::Open));
                        }
                    }
                }
            }
            front = next;
        }
        Ok(front)
    }

    /// Every cell under `cell` settled.
    fn settle_under(&mut self, cell: Cell) -> Result<(), SurfaceRefusal> {
        let mut waiting = vec![cell];
        while let Some(cell) = waiting.pop() {
            self.counted()?;
            if self.settled(cell) {
                self.cells.push(cell);
            } else {
                waiting.extend(cell.quarters());
            }
        }
        Ok(())
    }

    /// One more cell read; refused past [`MOST_CELLS`] of all the walks, so no tolerance fills the memory.
    fn counted(&self) -> Result<(), SurfaceRefusal> {
        let tolerance = Length::mm(self.asked.tolerance);
        let read = self.read.fetch_add(1, Ordering::Relaxed);
        if read >= MOST_CELLS { Err(SurfaceRefusal::TooFine { tolerance }) } else { Ok(()) }
    }

    /// Whether `cell` needs no further cut, its corners read.
    fn settled(&mut self, cell: Cell) -> bool {
        let span = self.asked.lattice.span(cell);
        let middle = span.centre();
        let half = middle.distance(span.max);
        let whole = |walk: &mut Self, stand: Stand| {
            for corner in cell.corners() {
                walk.stands.entry(corner).or_insert(stand);
            }
            true
        };
        let form = self.asked.dropped.form;
        let stopped = |form: &TouchForm| self.asked.dropped.stopped_by(form, middle, self.asked.z).is_some();
        if !stopped(&form.wider(half)) {
            return whole(self, Stand::Free);
        }
        let narrower = form.wider(-half);
        if narrower.reach() > 0.0 && stopped(&narrower) {
            return whole(self, Stand::Stopped);
        }
        cell.side <= self.asked.lattice.room && self.passes_nothing(cell)
    }

    /// Whether no passage narrower than `cell`, one as small as the room of the form, is hidden in it: read off what
    /// stops the tip at its corners.
    fn passes_nothing(&mut self, cell: Cell) -> bool {
        let by = cell.corners().map(|corner| self.stand(corner));
        if cell.side == 1 {
            return true;
        }
        match by.iter().flatten().count() {
            4 => {
                let at = cell.corners().map(|corner| self.asked.lattice.at(corner));
                let stopped = at
                    .into_iter()
                    .zip(by)
                    .filter_map(|(at, by)| Some(StoppedAt { at, down: self.asked.dropped.way_down(at, by?)? }));
                !passage_between(&stopped.collect::<Vec<_>>())
            }
            // free at two corners across, stopped at the two others
            2 => by[0].is_some() != by[2].is_some(),
            _ => true,
        }
    }

    /// The places of the lattice round `cell` that some cell reads, counter-clockwise.
    fn round(&self, cell: Cell) -> Vec<Node> {
        let corners = cell.corners();
        let mut round = Vec::with_capacity(4);
        for (from, to) in corners.into_iter().zip(corners.into_iter().cycle().skip(1)) {
            round.push(from);
            self.along(Run { from, to }, &mut round);
        }
        round
    }

    /// The places read between the two ends of `run`, in order.
    fn along(&self, run: Run, into: &mut Vec<Node>) {
        let Run { from, to } = run;
        let read = |node: &Node| self.stands.contains_key(node);
        if let Some(middle) = Side::of(run).middle().filter(read) {
            self.along(Run { from, to: middle }, into);
            into.push(middle);
            self.along(Run { from: middle, to }, into);
        }
    }

    /// Where the edge crosses the side `way` runs along: its last free place, found once for both cells beside it.
    fn crossing(&self, way: Closing<Node>) -> Point2 {
        let Closing { free, stopped } = way;
        let found = self.crossings.get(&Side::of(Run { from: free, to: stopped }));
        found.copied().unwrap_or_else(|| self.crossed_at(way))
    }

    /// The last free place of the side `way` runs along.
    fn crossed_at(&self, way: Closing<Node>) -> Point2 {
        let at = |node| self.asked.lattice.at(node);
        self.last_free(Closing { free: at(way.free), stopped: at(way.stopped) })
    }

    /// THE LAST FREE PLACE on `way`, gone to from its stopped end. What stops the tip at a place stops it up to where
    /// the form is as wide as it is off the axis: the way is gone over to there at once, and tried right past it. Where
    /// that goes no further - a touch at the rim, on a wall or under the flat of a cutter on a slope - the way is
    /// halved. Closed to [`Asked::close`]. What stopped the tip at the try before is tried first: it most often stops
    /// it still, and a place answered free is free of all the part.
    ///
    /// Asked by the heights at the ends of the way each try looked for the highest touch, 200 triangles of the wall of
    /// a housing of 52 thousand; asked whether anything stops the tip, 10 to 20.
    fn last_free(&self, way: Closing<Point2>) -> Point2 {
        let Asked { dropped: Dropped { surface, form, .. }, z, close, .. } = self.asked;
        let Closing { mut free, mut stopped } = way;
        let bottom = z - form.lift();
        let ask = HighestAsk { over: bottom, enough: bottom };
        let mut at = stopped;
        let mut near = None;
        let short = surface.short(form, WayOver { way: Segment2 { from: free, to: stopped }, over: bottom });
        loop {
            let found = surface.highest(Sought { form, at, ask, near, short: Some(&short) });
            near = found.map_or(near, |found| Some(found.by));
            let went = match found.map(|found| found.touch) {
                None => {
                    free = at;
                    0.0
                }
                Some(touch) => {
                    let Some(out) = (free - at).unit() else { return free };
                    let off = at - touch.at.flat();
                    let clear = form.wide_at(touch.at.z - bottom);
                    let along = off.dot(out.get());
                    let on = ((along * along - off.dot(off) + clear * clear).max(0.0).sqrt() - along).max(0.0);
                    stopped = at + out.get() * on.min(free.distance(at));
                    on
                }
            };
            let left = free.distance(stopped);
            if left <= close {
                return free;
            }
            at = stopped.lerp(free, if went > close { 0.5 * close / left } else { 0.5 });
        }
    }

    /// THE PIECES OF THE EDGE, cell by cell. Where the edge crosses the sides is found first, each side once: two cells
    /// side by side read one crossing.
    fn pieces(&mut self, stopped: &dyn Fn() -> bool) -> Result<Vec<Piece>, SurfaceRefusal> {
        let surface = self.asked.dropped.surface;
        let cells = std::mem::take(&mut self.cells);
        let round = |cell: &Cell| {
            let round = self.round(*cell);
            let stand = |node: &Node| self.stands.get(node).copied().unwrap_or(Stand::Stopped);
            let stands = round.iter().map(stand).collect();
            Rounded { cell: *cell, round, stands }
        };
        let crossed_by_edge = |of: &Rounded| of.stands.contains(&Stand::Free);
        let rounded: Vec<Rounded> = cells.iter().map(round).filter(crossed_by_edge).collect();
        let mut sides: Vec<Closing<Node>> = rounded.iter().flat_map(Rounded::crossed).collect();
        let side = |way: &Closing<Node>| Side::of(Run { from: way.free, to: way.stopped });
        sides.sort_unstable_by_key(side);
        sides.dedup_by_key(|way| side(way));
        let found = surface.abreast(&sides, Handed::InRuns, stopped, |way| self.crossed_at(*way));
        let found = found.ok_or(SurfaceRefusal::Stopped)?;
        self.crossings = sides.iter().map(side).zip(found).collect();
        let pieces = surface.abreast(&rounded, Handed::InRuns, stopped, |of| self.pieces_of(of));
        let pieces = pieces.ok_or(SurfaceRefusal::Stopped)?;
        Ok(pieces.into_iter().flatten().collect())
    }

    /// The pieces of the edge in the cell `of`: across it from where the edge leaves a run of free places of its round
    /// to where the run began, and along the edge of the box where it is free. Two runs of one cell are kept apart: a
    /// passage of no width joins nothing.
    fn pieces_of(&self, of: &Rounded) -> Vec<Piece> {
        let Rounded { cell, round, stands } = of;
        let mut pieces = Vec::new();
        let begins: Vec<usize> = (0..round.len())
            .filter(|place| stands[*place] == Stand::Stopped && stands[of.next(*place)] == Stand::Free)
            .collect();
        for begin in begins {
            let mut last = of.next(begin);
            while stands[of.next(last)] == Stand::Free {
                last = of.next(last);
            }
            let left = Side::of(Run { from: round[last], to: round[of.next(last)] });
            let come = Side::of(Run { from: round[begin], to: round[of.next(begin)] });
            let from = self.crossing(Closing { free: round[last], stopped: round[of.next(last)] });
            let to = self.crossing(Closing { free: round[of.next(begin)], stopped: round[begin] });
            let points = self.bent(Across { from, to }, self.asked.lattice.span(*cell));
            pieces.push(Piece { from: End::Crossing(left), to: End::Crossing(come), points });
        }
        for place in 0..round.len() {
            let (from, to) = (round[place], round[of.next(place)]);
            let side = Side::of(Run { from, to });
            if !self.asked.lattice.on_edge(side) {
                continue;
            }
            let crossing = End::Crossing(side);
            let piece = match (stands[place], stands[of.next(place)]) {
                (Stand::Free, Stand::Free) => {
                    Piece { from: End::Node(from), to: End::Node(to), points: vec![self.asked.lattice.at(from)] }
                }
                (Stand::Free, Stand::Stopped) => {
                    Piece { from: End::Node(from), to: crossing, points: vec![self.asked.lattice.at(from)] }
                }
                (Stand::Stopped, Stand::Free) => Piece {
                    from: crossing,
                    to: End::Node(to),
                    points: vec![self.crossing(Closing { free: to, stopped: from })],
                },
                (Stand::Stopped, Stand::Stopped) => continue,
            };
            pieces.push(piece);
        }
        pieces
    }

    /// THE WAY `across` BENT ONTO THE EDGE within `cell`: its points but the last. The middle of a way is moved square
    /// to it, out to the last free place, and each half bent again, until the edge stands within the tolerance.
    fn bent(&self, across: Across, cell: Span2) -> Vec<Point2> {
        /// A way to bend, and how many times it may be.
        struct Bend {
            across: Across,
            left: u32,
        }
        let mut points = Vec::new();
        let mut waiting = vec![Bend { across, left: MOST_BENDS }];
        while let Some(Bend { across: Across { from, to }, left }) = waiting.pop() {
            let onto = if left > 0 { self.moved_out(Across { from, to }, cell) } else { None };
            match onto {
                Some(onto) => waiting.extend([
                    Bend { across: Across { from: onto, to }, left: left - 1 },
                    Bend { across: Across { from, to: onto }, left: left - 1 },
                ]),
                None => points.push(from),
            }
        }
        points
    }

    /// The place of the edge square off the middle of `across`; `None` where it stands within the tolerance, or none is
    /// found in the cell.
    fn moved_out(&self, across: Across, cell: Span2) -> Option<Point2> {
        let Across { from, to } = across;
        let way = to - from;
        let long = way.length();
        if long <= self.asked.tolerance {
            return None;
        }
        let middle = from.lerp(to, 0.5);
        // the free places lie on the left: the edge is sought on the right, or on the left of a middle that is stopped
        let right = way.left() * (-1.0 / long);
        let within = self.asked.tolerance;
        // most ways follow a wall: a try each says so, where the height at the middle asks for the highest touch
        let barred = self.stopped(middle).is_some();
        let near = if barred { right * (-SAG_SHARE * within) } else { right * within };
        if self.stopped(middle + near).is_some() != barred {
            return None;
        }
        // on a gentle slope the edge may stand further aside and the tip still rest within the tolerance of the height
        let off = HEIGHT_SHARE * if barred { within } else { -within };
        if self.asked.dropped.stopped_by(&self.asked.dropped.form, middle, self.asked.z + off).is_some() != barred {
            return None;
        }
        if barred {
            let free = steps(middle, right * -within, cell).find(|at| self.stopped(*at).is_none())?;
            return Some(self.last_free(Closing { free, stopped: middle }));
        }
        let mut free = middle;
        for at in steps(middle, right * within, cell) {
            if self.stopped(at).is_some() {
                return (free != middle).then(|| self.last_free(Closing { free, stopped: at }));
            }
            free = at;
        }
        (free != middle).then_some(free)
    }
}

/// The places off `middle` by `out`, by twice as far, by four times and on, while they stand inside `cell`.
fn steps(middle: Point2, out: Vec2, cell: Span2) -> impl Iterator<Item = Point2> {
    let holds = move |at: &Point2| at.x > cell.min.x && at.x < cell.max.x && at.y > cell.min.y && at.y < cell.max.y;
    std::iter::successors(Some(out), |out| Some(*out * 2.0)).map(move |out| middle + out).take_while(holds)
}

/// Whether a passage may lie between two of the places `stopped`: from each the tip goes down towards the other. Down
/// from a ridge the ways part, and off one edge they run side by side.
fn passage_between(stopped: &[StoppedAt]) -> bool {
    stopped.iter().enumerate().any(|(place, one)| {
        stopped.iter().skip(place + 1).any(|other| {
            let ways = one.down.get() - other.down.get();
            one.down.get().dot(other.down.get()) < SAME_WAY && ways.dot(one.at - other.at) < 0.0
        })
    })
}

/// The pieces joined end to end into loops, the free places on the left of each.
fn joined(pieces: &[Piece]) -> Result<Vec<Vec<Point2>>, SurfaceRefusal> {
    let from: HashMap<End, usize> = pieces.iter().enumerate().map(|(place, piece)| (piece.from, place)).collect();
    let mut taken = vec![false; pieces.len()];
    let mut loops = Vec::new();
    for start in 0..pieces.len() {
        let mut points: Vec<Point2> = Vec::new();
        let mut at = start;
        while !std::mem::replace(taken.get_mut(at).ok_or(SurfaceRefusal::LoopOpen)?, true) {
            let piece = pieces.get(at).ok_or(SurfaceRefusal::LoopOpen)?;
            points.extend(&piece.points);
            at = *from.get(&piece.to).ok_or(SurfaceRefusal::LoopOpen)?;
        }
        if points.is_empty() {
            continue;
        }
        if at != start {
            return Err(SurfaceRefusal::LoopOpen);
        }
        loops.push(points);
    }
    Ok(loops)
}

/// The regions the loops bound: those running counter-clockwise are outlines, each of the others an island of the
/// smallest outline round it.
fn regions_of(loops: &[Vec<Point2>], drawn: Drawn) -> Result<Vec<Region<()>>, SurfaceRefusal> {
    let mut outlines: Vec<Contour<()>> = Vec::new();
    let mut islands: Vec<Contour<()>> = Vec::new();
    for points in loops {
        let Some(contour) = contour_of(points, drawn)? else { continue };
        if contour.signed_area() > 0.0 { &mut outlines } else { &mut islands }.push(contour);
    }
    let mut holes: Vec<Vec<Contour<()>>> = vec![Vec::new(); outlines.len()];
    for island in islands {
        // an island left out would be cut through: it is a wall of the part
        let held = island.smallest_holder(&outlines).and_then(|place| holes.get_mut(place));
        held.ok_or(SurfaceRefusal::LoopOpen)?.push(island.canonical(Winding::CounterClockwise));
    }
    Ok(outlines.into_iter().zip(holes).map(|(outer, holes)| Region { outer, holes }).collect())
}

/// The loop of `points` as a contour, its points on one straight line left out; `None` for a loop round nothing: no
/// wider, all round, than the edge is closed on.
fn contour_of(points: &[Point2], drawn: Drawn) -> Result<Option<Contour<()>>, SurfaceRefusal> {
    let Drawn { close, off } = drawn;
    // begun at its lowest place of the leftmost: a corner, or a place no straight side is lost by
    let start = points
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.x.total_cmp(&b.1.x).then(a.1.y.total_cmp(&b.1.y)))
        .map_or(0, |(place, _)| place);
    let turned = points.iter().cycle().skip(start).take(points.len() + 1);
    let level: Vec<Point3> = turned.map(|at| Point3::at(*at, 0.0)).collect();
    let mut kept: Vec<Point2> = thinned(&level, off).into_iter().map(Point3::flat).collect();
    kept.dedup_by(|next, last| next.distance(*last) <= tol::WELD.mm);
    kept.pop();
    let ends = || kept.iter().zip(kept.iter().cycle().skip(1));
    let round: f64 = ends().map(|(from, to)| from.distance(*to)).sum();
    let area: f64 = 0.5 * ends().map(|(from, to)| from.to_vec().cross(to.to_vec())).sum::<f64>();
    if kept.len() < 3 || area.abs() <= round * close {
        return Ok(None);
    }
    let edges = ends()
        .map(|(from, to)| TaggedEdge { curve: Curve::Line(Segment2 { from: *from, to: *to }), tag: () })
        .collect();
    let contour = Contour::new(edges).map_err(|refusal| SurfaceRefusal::LoopNotLaid { refusal })?;
    Ok(Some(contour))
}
