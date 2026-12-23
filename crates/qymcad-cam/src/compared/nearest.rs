//! HOW FAR A PLACE STANDS FROM THE SURFACE OF A BLOCK, along the level and down: the nearest cell of it found among
//! millions. The one job owned here: the heights of a block gathered in squares, each twice as wide as the one under
//! it, and the walk down them that opens the square nearest by its bound first - a few tens of squares a place, where
//! rings of cells round a place in a deep hollow opened thousands.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use qymcad_math::work::{WorkKind, did};
use qymcad_toolpath::{BlockLeft, CellAt};
use qymcad_value::real;

/// The side of the surface a place stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    /// Over it: the way to it goes down.
    Over,
    /// Under it: the way to it goes up.
    Under,
}

/// A place asked how far it stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct PlaceAsk {
    /// Its cell.
    pub(super) at: CellAt,
    /// Its height, mm.
    pub(super) height: f64,
    /// A distance no more than this is of no interest, mm: the first one met is given back.
    pub(super) least: f64,
}

/// THE SURFACE OF A BLOCK ASKED FROM ONE SIDE.
pub(super) struct Nearest {
    side: Side,
    /// The side of a cell, mm.
    cell: f64,
    /// The cells, then the squares of 2 x 2 of the level before, up to one.
    levels: Vec<Level>,
    /// The squares met and not opened: kept between places, so none lays it out again.
    open: BinaryHeap<Bound>,
}

/// The heights of the squares of one width, those nearest to the side asked from.
struct Level {
    columns: usize,
    rows: usize,
    /// Row by row; a height under the surface is turned over, so the nearest is always the greatest.
    greatest: Vec<f64>,
}

/// The four squares one of the level over them is made of, counted from the first of them.
const PARTS: [CellAt; 4] = [
    CellAt { column: 0, row: 0 },
    CellAt { column: 1, row: 0 },
    CellAt { column: 0, row: 1 },
    CellAt { column: 1, row: 1 },
];

/// A square and the least distance a cell of it may stand at.
#[derive(Clone, Copy)]
struct Bound {
    distance: f64,
    level: usize,
    square: CellAt,
}

impl PartialEq for Bound {
    fn eq(&self, other: &Bound) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Bound {}

impl PartialOrd for Bound {
    fn partial_cmp(&self, other: &Bound) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Bound {
    /// The nearest is the greatest, of two as near the smaller square: a heap gives its greatest first.
    fn cmp(&self, other: &Bound) -> Ordering {
        other.distance.total_cmp(&self.distance).then(other.level.cmp(&self.level))
    }
}

impl Level {
    /// The squares of 2 x 2 of this level.
    fn over(&self) -> Level {
        let (columns, rows) = (self.columns.div_ceil(2), self.rows.div_ceil(2));
        let mut greatest = vec![f64::NEG_INFINITY; columns * rows];
        for (place, height) in self.greatest.iter().enumerate() {
            let square = (place / self.columns / 2) * columns + place % self.columns / 2;
            if let Some(held) = greatest.get_mut(square) {
                *held = held.max(*height);
            }
        }
        Level { columns, rows, greatest }
    }

    /// The height of the square `at`; `None` past the edge.
    fn height(&self, at: CellAt) -> Option<f64> {
        let on = at.column < self.columns && at.row < self.rows;
        on.then(|| self.greatest.get(at.row * self.columns + at.column).copied()).flatten()
    }
}

impl Nearest {
    /// The surface of `block` asked from `side`.
    pub(super) fn of(block: &BlockLeft, side: Side) -> Nearest {
        let grid = block.grid();
        let height = |at| block.height(at).map_or(f64::NEG_INFINITY, |height| side.turned(f64::from(height)));
        let cells = Level { columns: grid.columns(), rows: grid.rows(), greatest: grid.cells().map(height).collect() };
        let mut levels = vec![cells];
        while let Some(wider) = levels.last().filter(|level| level.columns * level.rows > 1).map(Level::over) {
            levels.push(wider);
        }
        Nearest { side, cell: grid.cell().size(), levels, open: BinaryHeap::new() }
    }

    /// HOW FAR THE PLACE `ask` STANDS FROM THE SURFACE, mm: to the nearest cell of it, the gap between the two cells
    /// along the level and the height between them; the first distance met that is no more than `ask.least`. The
    /// squares opened are counted as [`WorkKind::SquareOpened`].
    pub(super) fn from(&mut self, ask: PlaceAsk) -> f64 {
        self.open.clear();
        let top = self.levels.len().saturating_sub(1);
        self.open.extend(self.bound(ask, top, CellAt { column: 0, row: 0 }));
        let mut opened: usize = 0;
        let mut found = self.outside(ask);
        if found <= ask.least {
            return found;
        }
        'opened: while let Some(Bound { distance, level, square }) = self.open.pop() {
            opened += 1;
            if distance >= found {
                break;
            }
            let Some(under) = level.checked_sub(1) else {
                found = distance;
                break;
            };
            for part in PARTS {
                let part = CellAt { column: 2 * square.column + part.column, row: 2 * square.row + part.row };
                let Some(bound) = self.bound(ask, under, part) else { continue };
                if under == 0 && bound.distance <= ask.least {
                    found = bound.distance;
                    break 'opened;
                }
                self.open.push(bound);
            }
        }
        did(WorkKind::SquareOpened, opened);
        found
    }

    /// How far a place under the surface stands from the air round the block, mm; no part stands there to be stood over.
    fn outside(&self, ask: PlaceAsk) -> f64 {
        let Some(cells) = self.levels.first().filter(|_| self.side == Side::Under) else { return f64::INFINITY };
        let CellAt { column, row } = ask.at;
        let past = (cells.columns.saturating_sub(column + 1)).min(cells.rows.saturating_sub(row + 1));
        real(column.min(row).min(past)) * self.cell
    }

    /// The square `square` of the level `level` and the least a cell of it may stand from `ask`; `None` past the edge.
    fn bound(&self, ask: PlaceAsk, level: usize, square: CellAt) -> Option<Bound> {
        let height = self.levels.get(level)?.height(square)?;
        let wide = 1_usize << level;
        let run = |place: usize| Run { first: place * wide, last: place * wide + wide - 1 };
        let across = self.gap(run(square.column), ask.at.column);
        let along = self.gap(run(square.row), ask.at.row);
        let down = (self.side.turned(ask.height) - height).max(0.0);
        Some(Bound { distance: across.hypot(along).hypot(down), level, square })
    }

    /// The gap along one side of the grid between the cell `at` and the nearest cell of `run`, mm: none for cells side
    /// by side.
    fn gap(&self, run: Run, at: usize) -> f64 {
        let cells = run.first.saturating_sub(at).max(at.saturating_sub(run.last));
        real(cells.saturating_sub(1)) * self.cell
    }
}

/// The cells a square stands on along one side of the grid.
#[derive(Clone, Copy)]
struct Run {
    first: usize,
    last: usize,
}

impl Side {
    /// `height` turned so that the nearest from this side is the greatest.
    fn turned(self, height: f64) -> f64 {
        match self {
            Side::Over => height,
            Side::Under => -height,
        }
    }
}
