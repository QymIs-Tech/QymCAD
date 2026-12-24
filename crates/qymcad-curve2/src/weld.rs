//! The weld of points and of curve ends: THE one door that decides which points of the plane are one point.
//!
//! - [`Grid`] welds points that stand closer than its cell into one [`PointSlot`]. The cells are found by
//!   `qymcad_value::grid_cell`, which refuses a coordinate that is not finite or lies past `tol::MAX_COORD`, and the
//!   neighbouring cells are walked with saturating steps, so no input can overflow an index or panic. Reported
//!   behaviour: a grid that took `floor() as i64` and then walked `cell - 1 ..= cell + 1` overflowed for coordinates
//!   past about 1e15 (panic in a debug build, no weld at all in a release build).
//! - [`chains`] joins loose edges into contours by their welded ends (the section of a body, imported drawings). The
//!   ends are found through the grid, so a thousand edges cost a thousand lookups, not a million comparisons.
//! - [`stitched`] walks the lines and arcs of a sketch into runs as the sketch stitches them: each edge in its order
//!   starts a run that goes on from its tip only, a branch taken by its first turn clockwise.

use rustc_hash::FxHashMap;

use qymcad_math::{Length, Point2, tol};
use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_value::{CellSide, grid_cell};

use crate::{Contour, ContourRefusal, TaggedEdge};

/// The place of a welded point in its [`Grid`]: the first point that came to that place keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PointSlot {
    index: usize,
}

impl PointSlot {
    /// The order in which the slot was made: 0 for the first point welded into the grid.
    #[must_use]
    pub fn index(self) -> usize {
        self.index
    }
}

/// Why a point was not welded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WeldRefusal {
    /// The grid was made with a cell that is not a finite size above zero.
    BadCell {
        /// The cell the grid was made with.
        cell: Length,
    },
    /// A coordinate of the point is not a number or is infinite.
    NotFinite {
        /// The point.
        at: Point2,
    },
    /// The point lies past the greatest coordinate the program keeps, or its cell has no exact index.
    OutOfRange {
        /// The point.
        at: Point2,
        /// The greatest coordinate.
        limit: Length,
    },
}

/// A cell of a grid by its column and row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Cell {
    /// The column, along X.
    pub(crate) column: i64,
    /// The row, along Y.
    pub(crate) row: i64,
}

/// How near a point must stand to the first point of a slot to be welded into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Closer than the cell.
    Round,
    /// Closer than the cell along X and along Y both: the square of the cell round the first point. The points of a
    /// drawing read in are welded so (`samples` of DXF: the ends of a segment within 1e-4 mm along each axis are one).
    Square,
}

/// Points welded on a grid: a point is one with the first point, by the order they came, that stands within the reach
/// of the cell of it. The lookup reads the blocks of cells round the point, so it costs the same for ten points and for
/// forty thousand.
#[derive(Clone, Debug)]
pub struct Grid {
    cell: Length,
    reach: Reach,
    points: Vec<Point2>,
    /// The slots by the block of [`BLOCK`] by [`BLOCK`] cells their first point stands in.
    blocks: FxHashMap<Cell, Vec<PointSlot>>,
}

/// How many cells a block is wide and high: a point a cell away stands in the block of the point or, from the cells
/// along its border, in the next one, so most points read one block and not the nine cells round them.
const BLOCK: i64 = 8;

/// The blocks along one axis a point nearer than a cell may stand in.
#[derive(Clone, Copy)]
struct Blocks {
    low: i64,
    high: i64,
}

impl Blocks {
    /// The blocks the cells beside `cell` are of.
    fn beside(cell: i64) -> Blocks {
        Blocks { low: cell.saturating_sub(1).div_euclid(BLOCK), high: cell.saturating_add(1).div_euclid(BLOCK) }
    }
}

impl Grid {
    /// An empty grid welding points closer than `cell`. A cell that is not a finite size above zero makes every
    /// [`Grid::weld`] a [`WeldRefusal::BadCell`].
    #[must_use]
    pub fn new(cell: Length) -> Grid {
        Grid { cell, reach: Reach::Round, points: Vec::new(), blocks: FxHashMap::default() }
    }

    /// An empty grid welding points closer than `cell` along X and along Y both ([`Reach::Square`]).
    #[must_use]
    pub fn square(cell: Length) -> Grid {
        Grid { reach: Reach::Square, ..Grid::new(cell) }
    }

    /// The slot of `p`: the first welded point closer than the cell to it, or a new slot holding `p`.
    ///
    /// # Errors
    ///
    /// [`WeldRefusal::BadCell`] for a grid made with a cell that is not a finite size above zero,
    /// [`WeldRefusal::NotFinite`] for a point with a coordinate that is not a number or infinite, and
    /// [`WeldRefusal::OutOfRange`] for a point past `tol::MAX_COORD`. A refused point changes nothing in the grid.
    pub fn weld(&mut self, p: Point2) -> Result<PointSlot, WeldRefusal> {
        let home = self.cell_of(p)?;
        let cell = self.cell.mm;
        let (columns, rows) = (Blocks::beside(home.column), Blocks::beside(home.row));
        let found = (columns.low..=columns.high)
            .flat_map(|column| (rows.low..=rows.high).map(move |row| Cell { column, row }))
            .filter_map(|near| self.blocks.get(&near))
            .flatten()
            .copied()
            .filter(|slot| {
                self.points
                    .get(slot.index)
                    .is_some_and(|q| Near { reach: self.reach, cell }.holds(Welding { kept: *q, asked: p }))
            })
            .min();
        if let Some(slot) = found {
            return Ok(slot);
        }
        let slot = PointSlot { index: self.points.len() };
        self.points.push(p);
        let block = Cell { column: home.column.div_euclid(BLOCK), row: home.row.div_euclid(BLOCK) };
        self.blocks.entry(block).or_default().push(slot);
        Ok(slot)
    }

    /// The point a slot holds: the first point welded into it. `None` for a slot of another grid past this one's end.
    #[must_use]
    pub fn point(&self, slot: PointSlot) -> Option<Point2> {
        self.points.get(slot.index).copied()
    }

    /// The welded points, by slot.
    #[must_use]
    pub fn points(&self) -> &[Point2] {
        &self.points
    }

    /// The number of slots.
    #[must_use]
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// True when no point was welded yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The cell of `p`, or why it has none.
    fn cell_of(&self, p: Point2) -> Result<Cell, WeldRefusal> {
        let Some(cell) = CellSide::new(self.cell.mm) else {
            return Err(WeldRefusal::BadCell { cell: self.cell });
        };
        if !p.is_finite() {
            return Err(WeldRefusal::NotFinite { at: p });
        }
        let out = WeldRefusal::OutOfRange { at: p, limit: tol::MAX_COORD };
        let column = grid_cell(p.x, cell).ok_or(out)?;
        let row = grid_cell(p.y, cell).ok_or(out)?;
        Ok(Cell { column, row })
    }
}

/// A reach and the size of the cell it is read with.
#[derive(Clone, Copy)]
struct Near {
    reach: Reach,
    cell: f64,
}

/// A point asked to weld and a point kept before it.
#[derive(Clone, Copy)]
struct Welding {
    kept: Point2,
    asked: Point2,
}

impl Near {
    /// Whether the point asked is within the reach of the point kept.
    fn holds(self, pair: Welding) -> bool {
        let Welding { kept: q, asked: p } = pair;
        match self.reach {
            Reach::Round => q.distance(p) < self.cell,
            Reach::Square => (q.x - p.x).abs() < self.cell && (q.y - p.y).abs() < self.cell,
        }
    }
}

/// Edges joined into contours by their welded ends, and the edges that could not be placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Chains<T: Copy> {
    /// The contours, each a run of edges end to start; closed where the run comes back to where it began.
    pub contours: Vec<Contour<T>>,
    /// The edges left out, each with the reason.
    pub left: Vec<LeftEdge<T>>,
}

/// An edge [`chains`] could not place in a contour.
#[derive(Clone, Debug, PartialEq)]
pub struct LeftEdge<T> {
    /// The edge as it was given.
    pub edge: TaggedEdge<T>,
    /// Why it was left out.
    pub reason: LeftWhy,
}

/// Why an edge was left out of the contours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LeftWhy {
    /// An end of the edge could not be welded.
    Weld(WeldRefusal),
    /// The run the edge belonged to did not make a contour.
    Contour(ContourRefusal),
}

/// Which end of an edge stands at a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Start,
    End,
}

/// An end of an edge at a slot.
#[derive(Clone, Copy, Debug)]
struct EndAt {
    edge: usize,
    side: Side,
}

/// An edge with its welded ends.
struct Placed<T> {
    edge: TaggedEdge<T>,
    start: PointSlot,
    end: PointSlot,
}

/// Whether an edge is in a run already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Free,
    Taken,
}

/// The ends of every placed edge by slot, and which edges are taken.
struct Ends {
    at: FxHashMap<PointSlot, Vec<EndAt>>,
    taken: Vec<Use>,
}

impl Ends {
    /// An end at `slot` of an edge not taken yet.
    fn free_at(&self, slot: PointSlot) -> Option<EndAt> {
        self.at.get(&slot)?.iter().copied().find(|e| self.taken.get(e.edge) == Some(&Use::Free))
    }

    /// How many ends stand at `slot`.
    fn degree(&self, slot: PointSlot) -> usize {
        self.at.get(&slot).map_or(0, Vec::len)
    }
}

/// THE EDGES JOINED INTO CONTOURS by their ends welded within `gap`: a run starts at an end no other edge meets where
/// there is one, so an open chain comes out whole, and goes on while another edge meets its tip; an edge is turned
/// round where it meets the run by its end. A whole closed curve is a contour of its own.
#[must_use]
pub fn chains<T: Copy>(edges: Vec<TaggedEdge<T>>, gap: Length) -> Chains<T> {
    let mut grid = Grid::new(gap);
    let mut out = Chains { contours: Vec::new(), left: Vec::new() };
    let mut placed: Vec<Placed<T>> = Vec::new();
    // two ends welded into one slot each stand closer than `gap` to its first point, so up to twice that apart
    let reach = Length::mm(gap.mm * 2.0);
    for edge in edges {
        let Some(ends) = edge.curve.ends() else {
            match Contour::joined(vec![edge.clone()], reach) {
                Ok(contour) => out.contours.push(contour),
                Err(refusal) => out.left.push(LeftEdge { edge, reason: LeftWhy::Contour(refusal) }),
            }
            continue;
        };
        match grid.weld(ends.start).and_then(|start| grid.weld(ends.end).map(|end| Slots { start, end })) {
            Ok(slots) => placed.push(Placed { edge, start: slots.start, end: slots.end }),
            Err(refusal) => out.left.push(LeftEdge { edge, reason: LeftWhy::Weld(refusal) }),
        }
    }
    let mut ends = Ends { at: FxHashMap::default(), taken: vec![Use::Free; placed.len()] };
    for (k, p) in placed.iter().enumerate() {
        ends.at.entry(p.start).or_default().push(EndAt { edge: k, side: Side::Start });
        ends.at.entry(p.end).or_default().push(EndAt { edge: k, side: Side::End });
    }
    // the seeds: edges with an end no other edge meets first, so open chains are read from one end to the other
    let mut seeds: Vec<usize> = (0..placed.len()).collect();
    let inner = |p: &Placed<T>| usize::from(ends.degree(p.start) != 1 && ends.degree(p.end) != 1);
    seeds.sort_by_key(|&k| placed.get(k).map_or(0, inner));
    for seed in seeds {
        if ends.taken.get(seed) != Some(&Use::Free) {
            continue;
        }
        let run = grow(&placed, &mut ends, seed);
        let edges: Vec<TaggedEdge<T>> = run.iter().filter_map(|step| oriented(&placed, *step)).collect();
        match Contour::joined(edges.clone(), reach) {
            Ok(contour) => out.contours.push(contour),
            Err(refusal) => {
                out.left.extend(edges.into_iter().map(|edge| LeftEdge { edge, reason: LeftWhy::Contour(refusal) }));
            }
        }
    }
    out
}

/// The two welded ends of an edge.
#[derive(Clone, Copy)]
struct Slots {
    start: PointSlot,
    end: PointSlot,
}

/// An edge of a run and the way it is taken.
#[derive(Clone, Copy, Debug)]
struct Step {
    edge: usize,
    way: Side,
}

/// The edge of a step, turned round when the step takes it from its end.
fn oriented<T: Copy>(placed: &[Placed<T>], step: Step) -> Option<TaggedEdge<T>> {
    let p = placed.get(step.edge)?;
    Some(match step.way {
        Side::Start => p.edge.clone(),
        Side::End => TaggedEdge { curve: p.edge.curve.reversed(), tag: p.edge.tag },
    })
}

/// The run grown from `seed`: forward from its tip while an untaken edge meets it, then backward from its start.
/// The seed is taken from the end no other edge meets, where it has one.
fn grow<T: Copy>(placed: &[Placed<T>], ends: &mut Ends, seed: usize) -> Vec<Step> {
    let Some(first) = placed.get(seed) else { return Vec::new() };
    let way = if ends.degree(first.end) == 1 && ends.degree(first.start) != 1 { Side::End } else { Side::Start };
    let slots = match way {
        Side::Start => Slots { start: first.start, end: first.end },
        Side::End => Slots { start: first.end, end: first.start },
    };
    let mut start = slots.start;
    let mut tip = slots.end;
    take(ends, seed);
    let mut run = vec![Step { edge: seed, way }];
    while let Some(next) = ends.free_at(tip) {
        take(ends, next.edge);
        let Some(p) = placed.get(next.edge) else { break };
        // met by its start the edge runs on as it is; met by its end it runs back
        tip = match next.side {
            Side::Start => p.end,
            Side::End => p.start,
        };
        run.push(Step { edge: next.edge, way: next.side });
    }
    while let Some(before) = ends.free_at(start) {
        take(ends, before.edge);
        let Some(p) = placed.get(before.edge) else { break };
        // met by its end the edge comes before the run as it is; met by its start it is turned round
        let way = match before.side {
            Side::End => Side::Start,
            Side::Start => Side::End,
        };
        start = match before.side {
            Side::End => p.start,
            Side::Start => p.end,
        };
        run.insert(0, Step { edge: before.edge, way });
    }
    run
}

/// Marks an edge taken.
fn take(ends: &mut Ends, edge: usize) {
    if let Some(t) = ends.taken.get_mut(edge) {
        *t = Use::Taken;
    }
}

/// An edge as a run of [`stitched`] takes it: its two ends, as the edge runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeEnds {
    /// Where the edge starts.
    pub start: Point2,
    /// Where it ends.
    pub end: Point2,
}

/// The way a run takes an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From its start to its end.
    Along,
    /// From its end to its start.
    Back,
}

/// An edge of a run, by its place among the edges given, and the way it is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunStep {
    /// The place of the edge.
    pub edge: usize,
    /// The way it is taken.
    pub way: Way,
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunEnd {
    /// Its tip came back to the node it started at.
    Closed,
    /// No edge not taken met its tip.
    Open,
}

/// A run of edges end to start.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    /// The edges in the order walked; the first taken along.
    pub steps: Vec<RunStep>,
    /// How it ended.
    pub end: RunEnd,
}

/// An edge [`stitched`] left out, and why.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeftOut {
    /// The place of the edge.
    pub edge: usize,
    /// Why an end of it was not welded.
    pub why: WeldRefusal,
}

/// The runs of [`stitched`] and the edges left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Stitched {
    /// The runs, in the order their first edges were given.
    pub runs: Vec<Run>,
    /// The edges an end of which was not welded.
    pub left: Vec<LeftOut>,
}

/// THE EDGES WALKED INTO RUNS AS A SKETCH STITCHES ITS LINES AND ARCS, their ends one node within `gap` ([`Grid`]):
/// every edge not taken yet, in the order given, starts a run at its start and takes it along; the run goes on from its
/// tip only, and closes when the tip comes back to the node it started at. Where more than one edge not taken meets the
/// tip, the run takes the first clockwise from the way back - the chord from the tip to where the run stood before the
/// last edge, against the chord to the far end of each - so it traces the smallest face at a shared corner or a T; the
/// way it came is last. An open path whose middle edge is given first comes out as more than one run, as the sketch
/// always stitched it: a run never grows backward.
#[must_use]
pub fn stitched(edges: &[EdgeEnds], gap: Length) -> Stitched {
    let mut grid = Grid::new(gap);
    let mut slots: Vec<Option<Slots>> = Vec::with_capacity(edges.len());
    let mut left = Vec::new();
    for (edge, ends) in edges.iter().enumerate() {
        match grid.weld(ends.start).and_then(|start| grid.weld(ends.end).map(|end| Slots { start, end })) {
            Ok(welded) => slots.push(Some(welded)),
            Err(why) => {
                slots.push(None);
                left.push(LeftOut { edge, why });
            }
        }
    }
    let mut meeting: FxHashMap<PointSlot, Vec<usize>> = FxHashMap::default();
    for (edge, welded) in slots.iter().enumerate() {
        if let Some(welded) = welded {
            meeting.entry(welded.start).or_default().push(edge);
            meeting.entry(welded.end).or_default().push(edge);
        }
    }
    let mut taken = vec![Use::Free; edges.len()];
    let mut runs = Vec::new();
    for first in 0..edges.len() {
        let (Some(first_slots), Some(first_ends)) = (slots.get(first).copied().flatten(), edges.get(first)) else {
            continue;
        };
        if taken.get(first) != Some(&Use::Free) {
            continue;
        }
        let walk = Walk { edges, slots: &slots, meeting: &meeting };
        runs.push(walk.run(Stand { slot: first_slots.start, at: first_ends.start, edge: first }, &mut taken));
    }
    Stitched { runs, left }
}

/// What a run of [`stitched`] reads: the edges, their welded ends, and the edges meeting at each node.
struct Walk<'w> {
    edges: &'w [EdgeEnds],
    slots: &'w [Option<Slots>],
    meeting: &'w FxHashMap<PointSlot, Vec<usize>>,
}

/// Where a run stands: the node, the end of the edge it came to (as the edge has it), and the edge to take next.
#[derive(Clone, Copy)]
struct Stand {
    slot: PointSlot,
    at: Point2,
    edge: usize,
}

impl Walk<'_> {
    /// The run from `stand`, its edges marked taken.
    fn run(&self, stand: Stand, taken: &mut [Use]) -> Run {
        let start = stand.slot;
        let mut stand = stand;
        let mut steps = Vec::new();
        loop {
            if let Some(t) = taken.get_mut(stand.edge) {
                *t = Use::Taken;
            }
            let (Some(welded), Some(ends)) =
                (self.slots.get(stand.edge).copied().flatten(), self.edges.get(stand.edge))
            else {
                return Run { steps, end: RunEnd::Open };
            };
            let (way, slot, at) = if stand.slot == welded.start {
                (Way::Along, welded.end, ends.end)
            } else {
                (Way::Back, welded.start, ends.start)
            };
            steps.push(RunStep { edge: stand.edge, way });
            let back = stand.at;
            if slot == start {
                return Run { steps, end: RunEnd::Closed };
            }
            let free: Vec<usize> = self
                .meeting
                .get(&slot)
                .map(|edges| edges.iter().copied().filter(|e| taken.get(*e) == Some(&Use::Free)).collect())
                .unwrap_or_default();
            let next = if free.len() <= 1 {
                free.first().copied()
            } else {
                self.first_clockwise(&free, Turn { slot, at, back })
            };
            match next {
                Some(edge) => stand = Stand { slot, at, edge },
                None => return Run { steps, end: RunEnd::Open },
            }
        }
    }

    /// The edge of `free` first clockwise from the way back at `turn`, the way back itself last; the first given of
    /// equals.
    fn first_clockwise(&self, free: &[usize], turn: Turn) -> Option<usize> {
        let Turn { slot, at, back } = turn;
        let way_back = (back - at).heading().to_radians();
        let clockwise = |edge: usize| -> f64 {
            let far = match (self.slots.get(edge).copied().flatten(), self.edges.get(edge)) {
                (Some(welded), Some(ends)) => {
                    if welded.start == slot {
                        ends.end
                    } else {
                        ends.start
                    }
                }
                _ => at,
            };
            let mut angle = (way_back - (far - at).heading().to_radians()).rem_euclid(core::f64::consts::TAU);
            if angle < CAME_ALONG {
                angle += core::f64::consts::TAU;
            }
            angle
        };
        free.iter()
            .copied()
            .min_by(|a, b| clockwise(*a).partial_cmp(&clockwise(*b)).unwrap_or(core::cmp::Ordering::Equal))
    }
}

/// A turn of a run at a node: the node, where the run stands on it, and where it stood before the last edge.
#[derive(Clone, Copy)]
struct Turn {
    slot: PointSlot,
    at: Point2,
    back: Point2,
}

/// A turn clockwise from the way back smaller than this, rad, is the way back: the edge the run came along.
const CAME_ALONG: f64 = 1e-6;

impl Said for WeldRefusal {
    fn phrase(&self) -> Phrase {
        let mm = Arg::length;
        match *self {
            WeldRefusal::BadCell { cell } => Phrase::new(key!("curve-weld-bad-cell")).with("cell", mm(cell.mm)),
            WeldRefusal::NotFinite { .. } => Phrase::new(key!("curve-weld-not-finite")),
            WeldRefusal::OutOfRange { limit, .. } => {
                Phrase::new(key!("curve-weld-out-of-range")).with("limit", mm(limit.mm))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            WeldRefusal::BadCell { .. } => Tone::Error,
            WeldRefusal::NotFinite { .. } | WeldRefusal::OutOfRange { .. } => Tone::Refusal,
        }
    }
}

impl Said for LeftWhy {
    fn phrase(&self) -> Phrase {
        match self {
            LeftWhy::Weld(refusal) => refusal.phrase(),
            LeftWhy::Contour(refusal) => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LeftWhy::Weld(refusal) => refusal.tone(),
            LeftWhy::Contour(refusal) => refusal.tone(),
        }
    }
}
