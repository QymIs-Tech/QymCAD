//! Which boxes may meet, without a look at every pair: a grid that boxes are put on and taken off as they move
//! ([`BoxGrid`]), for a rebuild round a change, and the pairs of a fixed set found on it ([`meeting_boxes`]).

use rustc_hash::FxHashMap;
use std::hash::Hash;

use qymcad_math::{Box2, Length, Span2};
use qymcad_value::{CellSide, grid_cell};

use crate::weld::Cell;

/// Two boxes by their places in the list, `first < second`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BoxPair {
    /// The earlier place.
    pub first: usize,
    /// The later place.
    pub second: usize,
}

/// THE PAIRS OF BOXES THAT MEET (share at least a point), in the order of `first` then `second`. Each box is put on a
/// grid of cells of its own size, the smallest those of a typical box ([`typical_side`]), and tried only against the
/// boxes on the cells under it, so boxes laid apart cost their own number, not every pair (all pairs of 10 000 lines
/// are 5e7 tests). Swept along X, a box was tried against every box whose X-span it entered: a column of a grid of 2
/// 048 rectangles was 64 boxes long, 1 826 816 tries against 416 for 8. An empty box meets nothing; a box with a
/// coordinate that is not a number meets nothing either.
#[must_use]
pub fn meeting_boxes(boxes: &[Box2]) -> Vec<BoxPair> {
    if boxes.len() <= FEW {
        return meeting_few(boxes);
    }
    let grid = BoxGrid::of_boxes(typical_side(boxes), boxes);
    let mut pairs = Vec::new();
    let mut tried = 0;
    for (index, b) in boxes.iter().enumerate() {
        let Box2::Spanned(here) = b else { continue };
        let near = grid.near(*b);
        tried += near.len();
        for other in near.into_iter().filter(|other| *other > index) {
            if let Some(there) = boxes.get(other)
                && boxes_meet(Boxes { one: Box2::Spanned(*here), other: *there })
            {
                pairs.push(BoxPair { first: index, second: other });
            }
        }
    }
    qymcad_math::work::did(qymcad_math::work::WorkKind::PairTried, tried);
    pairs.sort_unstable();
    pairs
}

/// How many boxes are tried every one against every other: a grid of so few costs more than the pairs of them. The
/// pieces of two short curves being met are some ten, asked for every pair of curves that come near.
const FEW: usize = 24;

/// The pairs of the few `boxes` that meet, every pair of them tried, in the order of `first` then `second`.
fn meeting_few(boxes: &[Box2]) -> Vec<BoxPair> {
    qymcad_math::work::did(qymcad_math::work::WorkKind::PairTried, boxes.len() * boxes.len().saturating_sub(1) / 2);
    let mut pairs = Vec::new();
    for (first, one) in boxes.iter().enumerate() {
        let later = boxes.iter().enumerate().skip(first + 1);
        let met = later.filter(|(_, other)| boxes_meet(Boxes { one: *one, other: **other }));
        pairs.extend(met.map(|(second, _)| BoxPair { first, second }));
    }
    pairs
}

/// WHETHER TWO BOXES SHARE AT LEAST A POINT, their edges included: the one test of two boxes of reach meeting, of
/// [`meeting_boxes`] and of the groups kept from pass to pass. An empty box meets nothing; a coordinate that is not a
/// number meets nothing either.
pub(super) fn boxes_meet(boxes: Boxes) -> bool {
    let Boxes { one, other } = boxes;
    match (one, other) {
        (Box2::Spanned(a), Box2::Spanned(b)) => spans_meet(Both { one: a, other: b }),
        (Box2::Empty, _) | (_, Box2::Empty) => false,
    }
}

/// Two boxes asked whether they meet.
#[derive(Clone, Copy)]
pub(super) struct Boxes {
    pub(super) one: Box2,
    pub(super) other: Box2,
}

/// Two spans.
#[derive(Clone, Copy)]
struct Both {
    one: Span2,
    other: Span2,
}

fn spans_meet(both: Both) -> bool {
    let Both { one: a, other: b } = both;
    a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y
}

/// The side of the smallest cells the boxes `laid` are put on: the middle of their larger sides; a larger box lies on
/// larger cells ([`BoxGrid`]).
pub(crate) fn typical_side(laid: &[Box2]) -> Length {
    let mut sides: Vec<f64> = laid
        .iter()
        .filter_map(|b| match b {
            Box2::Spanned(span) => Some((span.max.x - span.min.x).max(span.max.y - span.min.y)),
            Box2::Empty => None,
        })
        .collect();
    sides.sort_by(f64::total_cmp);
    Length::mm(sides.get(sides.len() / 2).copied().unwrap_or(1.0).max(qymcad_math::tol::WELD.mm))
}

/// How many times larger the cells of a level are than those of the level under it: a box lies on at most nine cells of
/// its level, and a drawing of letters inside plates is on three or four levels.
const LEVEL_STEP: f64 = 4.0;

/// The most levels of a grid: the cells of the last are 4^20 times the first, past any drawing.
const MOST_LEVELS: usize = 20;

/// The cells a box covers: its first and last column and row.
#[derive(Clone, Copy, Debug)]
struct CellRect {
    low: Cell,
    high: Cell,
}

impl CellRect {
    /// Every cell of the rectangle.
    fn cells(self) -> impl Iterator<Item = Cell> {
        (self.low.column..=self.high.column)
            .flat_map(move |column| (self.low.row..=self.high.row).map(move |row| Cell { column, row }))
    }

    /// Whether `cell` is of the rectangle.
    fn holds(self, cell: Cell) -> bool {
        (self.low.column..=self.high.column).contains(&cell.column)
            && (self.low.row..=self.high.row).contains(&cell.row)
    }

    /// How many cells it is of.
    fn count(self) -> i64 {
        let across = self.high.column.saturating_sub(self.low.column).saturating_add(1);
        let up = self.high.row.saturating_sub(self.low.row).saturating_add(1);
        across.saturating_mul(up)
    }
}

/// Where a box lies on a grid.
#[derive(Clone, Copy, Debug)]
enum Cover {
    /// An empty box: on no cell, meeting nothing.
    Nothing,
    /// On these cells of a level.
    Cells(Lain),
    /// With a corner that has no cell (not finite, past `tol::MAX_COORD`), or inverted: offered for every query.
    Wide,
}

/// The cells a box lies on and the level they are of.
#[derive(Clone, Copy, Debug)]
struct Lain {
    level: usize,
    cells: CellRect,
}

/// The cells of one size, those with a box on them.
type Cells<K> = FxHashMap<Cell, Vec<K>>;

/// Boxes on a grid by a key of the caller, to find the boxes that may meet a box without a look at every one. THE GRID
/// IS OF LEVELS, each of cells [`LEVEL_STEP`] times larger than the one under it, and a box lies on the level of its
/// own size, on nine cells at most: a query asks every level for the cells under it. On cells of one size a box over
/// many of them was offered for every query and asked every box: a drawing of 3 236 curves, letters inside plates,
/// joined its groups in 140 ms. Cells are found by `qymcad_value::grid_cell` and counted with saturating steps: a box
/// with an infinite or inverted corner is wide, never an overflow. Reported behaviour: a grid over the box of an empty
/// contour, laid out inverted at `f64::MAX`, overflowed its count of cells.
#[derive(Clone, Debug)]
pub struct BoxGrid<K> {
    cell: Length,
    levels: Vec<Cells<K>>,
    wide: Vec<K>,
}

impl BoxGrid<usize> {
    /// The grid of the smallest cells of side `cell` with every one of `boxes` put on it by its place in the list.
    #[must_use]
    pub fn of_boxes(cell: Length, boxes: &[Box2]) -> BoxGrid<usize> {
        let mut grid = BoxGrid::new(cell);
        for (index, held) in boxes.iter().enumerate() {
            grid.put(index, *held);
        }
        grid
    }
}

impl<K: Copy + Eq + Hash + Ord> BoxGrid<K> {
    /// An empty grid whose smallest cells are squares of side `cell`. A cell that is not a finite size above zero makes
    /// every box wide: the grid then offers every key for every query, slow but never wrong.
    #[must_use]
    pub fn new(cell: Length) -> BoxGrid<K> {
        BoxGrid { cell, levels: Vec::new(), wide: Vec::new() }
    }

    /// Puts `key` on the cells of `b`. An empty box is put nowhere.
    pub fn put(&mut self, key: K, b: Box2) {
        match self.cover(b) {
            Cover::Nothing => {}
            Cover::Cells(Lain { level, cells }) => {
                if self.levels.len() <= level {
                    self.levels.resize_with(level + 1, FxHashMap::default);
                }
                let Some(held) = self.levels.get_mut(level) else { return };
                for cell in cells.cells() {
                    held.entry(cell).or_default().push(key);
                }
            }
            Cover::Wide => self.wide.push(key),
        }
    }

    /// Takes `key` off the cells of `b`, the box it was put with.
    pub fn take(&mut self, key: K, b: Box2) {
        match self.cover(b) {
            Cover::Nothing => {}
            Cover::Cells(Lain { level, cells }) => {
                let Some(held) = self.levels.get_mut(level) else { return };
                for cell in cells.cells() {
                    if let Some(list) = held.get_mut(&cell) {
                        list.retain(|k| *k != key);
                    }
                }
            }
            Cover::Wide => self.wide.retain(|k| *k != key),
        }
    }

    /// The keys whose boxes may meet `b`, each once, in order: those on the cells of every level under it and the wide
    /// ones; every key for a wide `b`; none for an empty one.
    #[must_use]
    pub fn near(&self, b: Box2) -> Vec<K> {
        let mut found: Vec<K> = match b {
            Box2::Empty => return Vec::new(),
            Box2::Spanned(span) => self.wide.iter().copied().chain(self.on_cells(span)).collect(),
        };
        found.sort_unstable();
        found.dedup();
        found
    }

    /// The keys on the cells of every level under `span`, a key as many times as it is on them.
    fn on_cells(&self, span: Span2) -> Vec<K> {
        let mut found = Vec::new();
        for (level, held) in self.levels.iter().enumerate() {
            match cells_of(span, side_of(self.cell, level)) {
                // more cells under the box than cells with a box on them: those are gone through instead
                Some(under) if usize::try_from(under.count()).map_or(true, |count| count > held.len()) => {
                    found.extend(held.iter().filter(|(cell, _)| under.holds(**cell)).flat_map(|(_, keys)| keys));
                }
                Some(under) => found.extend(under.cells().filter_map(|cell| held.get(&cell)).flatten()),
                None => found.extend(held.values().flatten()),
            }
        }
        found
    }

    /// Where `b` lies on the grid: the cells of the lowest level whose cells are at least half as large as it.
    fn cover(&self, b: Box2) -> Cover {
        let Box2::Spanned(span) = b else { return Cover::Nothing };
        let half = 0.5 * (span.max.x - span.min.x).max(span.max.y - span.min.y);
        let level = (0..MOST_LEVELS).find(|level| side_of(self.cell, *level).mm >= half);
        let Some(level) = level else { return Cover::Wide };
        cells_of(span, side_of(self.cell, level)).map_or(Cover::Wide, |cells| Cover::Cells(Lain { level, cells }))
    }
}

/// The side of the cells of the level `level` of a grid whose smallest cells are of side `cell`.
fn side_of(cell: Length, level: usize) -> Length {
    Length::mm((0..level).fold(cell.mm, |side, _| side * LEVEL_STEP))
}

/// The cells of side `cell` the span covers; `None` when a corner has no cell or the span is inverted.
fn cells_of(span: Span2, cell: Length) -> Option<CellRect> {
    let side = CellSide::new(cell.mm)?;
    let low = Cell { column: grid_cell(span.min.x, side)?, row: grid_cell(span.min.y, side)? };
    let high = Cell { column: grid_cell(span.max.x, side)?, row: grid_cell(span.max.y, side)? };
    (low.column <= high.column && low.row <= high.row).then_some(CellRect { low, high })
}
