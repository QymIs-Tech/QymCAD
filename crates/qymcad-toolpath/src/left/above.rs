//! A block passed over by many sweeps at once: the thousands of short pieces of one loop, each covering nearly the
//! cells of the piece before. The one job owned here: every cell read as often as it matters, not once a piece - a loop
//! of 10 000 chords under a cutter of 60 cells reads 3.6 * 10^7 cells piece by piece and stands on 10^5.

use std::sync::Arc;

use qymcad_math::{Box2, single, work};
use qymcad_threads::{Handed, ThreadBudget, map_dealt};

use super::{BlockLeft, CellAt, CellRun, RowRun, TilePlace};
use crate::sweep::{Reach, Sweep3};

/// Cells of a row laid at once: a run of a cutter lies in one or two of them. A row laid whole read 4 * 10^6 cells for
/// one ring about a relief of 500 mm, whose cutter passes over some 10^5.
const CHUNK: usize = 64;

/// How many sweeps of a loop are looked under together: short chords of one lie over nearly the same cells, and as many
/// of them reach far past the width of a cutter.
const SWEEPS_TOGETHER: usize = 256;

/// The cells of a block standing over a floor under some sweeps, by chunks of its rows: for every column the next one
/// of its chunk that stands. A chunk is laid when it is first asked.
struct StandingOver {
    floor: f32,
    /// The columns the sweeps reach over.
    columns: CellRun,
    /// The rows they reach over.
    rows: CellRun,
    /// The chunks of a row.
    across: usize,
    /// For every column of a chunk, counted from its first, itself where it stands, else one after it at or before the
    /// next that stands; the last entry is past them all. Empty for a chunk not laid.
    chunks: Vec<Vec<usize>>,
}

/// The cells asked for one that stands: from a cell to the end of its run.
#[derive(Clone, Copy)]
struct Asked {
    from: CellAt,
    past: usize,
}

impl StandingOver {
    /// The cells of `block` under `sweeps` higher than `floor`.
    fn of<'a>(block: &BlockLeft, floor: f32, sweeps: impl Iterator<Item = &'a Sweep3>) -> StandingOver {
        let grid = block.grid;
        let none = CellRun { from: 0, past: 0 };
        let (columns, rows) = match sweeps.fold(Box2::Empty, |all, swept| all.union(swept.bounds())) {
            Box2::Spanned(over) => {
                let along = Reach { from: over.min.x - grid.corner.x, to: over.max.x - grid.corner.x };
                let up = Reach { from: over.min.y - grid.corner.y, to: over.max.y - grid.corner.y };
                (grid.run(along, grid.columns), grid.run(up, grid.rows))
            }
            Box2::Empty => (none, none),
        };
        let across = columns.past.saturating_sub(columns.from).div_ceil(CHUNK);
        let chunks = vec![Vec::new(); across * rows.past.saturating_sub(rows.from)];
        StandingOver { floor, columns, rows, across, chunks }
    }

    /// The first cell asked that stands; `None` where none does. The entries passed are led on, so cells gone are
    /// passed over in one step the next time.
    fn next(&mut self, block: &BlockLeft, asked: Asked) -> Option<CellAt> {
        let Asked { from: at, past } = asked;
        // a run may begin a hair before the box of its sweep: no middle stands there
        let row = at.row.checked_sub(self.rows.from).filter(|_| at.row < self.rows.past)?;
        let limit = past.min(self.columns.past).saturating_sub(self.columns.from);
        let mut place = at.column.saturating_sub(self.columns.from);
        while place < limit {
            let begins = place - place % CHUNK;
            let first = CellAt { column: self.columns.from + begins, row: at.row };
            let chunk = self.chunks.get_mut(row * self.across + begins / CHUNK)?;
            if chunk.is_empty() {
                *chunk = laid(block, self.floor, first);
            }
            let on = led_on(chunk, place - begins)?;
            if on < CHUNK {
                return (begins + on < limit).then_some(CellAt { column: first.column + on, ..at });
            }
            place = begins + CHUNK;
        }
        None
    }

    /// The cell `at` stands no more, or is asked no more.
    fn gone(&mut self, at: CellAt) {
        let place = at.column.checked_sub(self.columns.from).filter(|_| at.column < self.columns.past);
        let (Some(place), Some(row)) = (place, at.row.checked_sub(self.rows.from)) else { return };
        let chunk = self.chunks.get_mut(row * self.across + place / CHUNK);
        if let Some(slot) = chunk.and_then(|chunk| chunk.get_mut(place % CHUNK)) {
            *slot = place % CHUNK + 1;
        }
    }
}

/// The chunk of the row of `first` from it on: which of its cells stand over `floor`, each led to the next.
fn laid(block: &BlockLeft, floor: f32, first: CellAt) -> Vec<usize> {
    let mut chunk = vec![CHUNK; CHUNK + 1];
    let mut stands = CHUNK;
    for (place, slot) in chunk.iter_mut().enumerate().take(CHUNK).rev() {
        let height = block.height(CellAt { column: first.column + place, ..first });
        if height.is_some_and(|height| height > floor) {
            stands = place;
        }
        *slot = stands;
    }
    chunk
}

/// The first place of `chunk` at or after `place` that stands, or its end; the entries passed are led on.
fn led_on(chunk: &mut [usize], mut place: usize) -> Option<usize> {
    loop {
        let on = chunk.get(place).copied()?;
        if on == place {
            return Some(on);
        }
        let farther = chunk.get(on).copied()?;
        if let Some(slot) = chunk.get_mut(place) {
            *slot = farther;
        }
        place = farther;
    }
}

/// The cell after `at` in its row.
fn after(at: CellAt) -> CellAt {
    CellAt { column: at.column + 1, ..at }
}

impl BlockLeft {
    /// THE MATERIAL `sweeps` TAKE OFF ONE AFTER ANOTHER, as [`BlockLeft::cut`] of each in turn: a cell cut down to the
    /// lowest any of them goes is not read again. The tries are counted as [`work::WorkKind::CellSwept`].
    pub fn cut_by_all(&mut self, sweeps: &[Sweep3]) {
        let floor_of = |swept: &Sweep3| single(swept.lowest());
        let lowest = sweeps.iter().map(floor_of).fold(f32::INFINITY, f32::min).max(self.bottom);
        let mut over = StandingOver::of(self, lowest, sweeps.iter());
        let mut tried = 0_usize;
        for swept in sweeps {
            let floor = floor_of(swept).max(self.bottom);
            for RowRun { row, columns } in self.grid.runs(swept) {
                let mut ask = CellAt { column: columns.from, row };
                while let Some(at) = over.next(self, Asked { from: ask, past: columns.past }) {
                    ask = after(at);
                    tried += 1;
                    if self.height(at).is_some_and(|height| height > floor)
                        && let Some(lowest) = swept.lowest_over(self.grid.middle_of(at))
                    {
                        self.lower(at, single(lowest));
                    }
                    if self.height(at).is_none_or(|height| height <= over.floor) {
                        over.gone(at);
                    }
                }
            }
        }
        work::did(work::WorkKind::CellSwept, tried);
    }

    /// THE CELLS CUT SINCE THIS BLOCK WAS COPIED FROM `whole`: those lower than they were there. A tile the two still
    /// share is passed by unread.
    pub(crate) fn lowered_from(&self, whole: &BlockLeft) -> impl Iterator<Item = TilePlace> {
        let tiles = self.tiles.iter().zip(&whole.tiles).enumerate().filter(|(_, (now, was))| !Arc::ptr_eq(now, was));
        tiles.flat_map(|(number, (now, was))| {
            let cells = now.heights.iter().zip(&was.heights).enumerate();
            cells.filter(|(_, (now, was))| now < was).map(move |(place, _)| TilePlace { number, place })
        })
    }

    /// How many tiles this block does not share with `other`, of the same grid: what it takes to hold them both.
    pub(crate) fn tiles_apart(&self, other: &BlockLeft) -> usize {
        self.tiles.iter().zip(&other.tiles).filter(|(one, other)| !Arc::ptr_eq(one, other)).count()
    }

    /// WHICH OF `sweeps` WOULD TAKE SOMETHING OFF, nothing taken: each asked by itself of the block as it stands, as
    /// [`BlockLeft::met`] asks one, and no further than the first cell it lowers. A `None` takes nothing. The tries are
    /// counted as [`work::WorkKind::CellSwept`].
    #[must_use]
    pub fn taken_by(&self, sweeps: &[Option<Sweep3>]) -> Vec<bool> {
        let floor_of = |swept: &Sweep3| single(swept.lowest()).max(self.bottom);
        let lowest = sweeps.iter().flatten().map(floor_of).fold(f32::INFINITY, f32::min);
        let mut over = StandingOver::of(self, lowest, sweeps.iter().flatten());
        let mut tried = 0_usize;
        let mut lowers = |swept: &Sweep3| {
            let floor = floor_of(swept);
            self.grid.runs(swept).into_iter().any(|RowRun { row, columns }| {
                let mut ask = CellAt { column: columns.from, row };
                while let Some(at) = over.next(self, Asked { from: ask, past: columns.past }) {
                    ask = after(at);
                    tried += 1;
                    let Some(height) = self.height(at).filter(|height| *height > floor) else { continue };
                    let lowest = swept.lowest_over(self.grid.middle_of(at));
                    if lowest.is_some_and(|lowest| single(lowest).max(self.bottom) < height) {
                        return true;
                    }
                }
                false
            })
        };
        let taken = sweeps.iter().map(|swept| swept.as_ref().is_some_and(&mut lowers)).collect();
        work::did(work::WorkKind::CellSwept, tried);
        taken
    }

    /// The highest cell any of `sweeps` passes over, whatever they take off it, looked for on `threads`; `None` where
    /// they pass over none. The tries are counted as [`work::WorkKind::CellSwept`].
    #[must_use]
    pub fn highest_under(&self, sweeps: &[Sweep3], threads: Option<&ThreadBudget>) -> Option<f64> {
        let runs: Vec<&[Sweep3]> = sweeps.chunks(SWEEPS_TOGETHER).collect();
        let tops = map_dealt(threads, &runs, Handed::OneByOne, |run| self.highest_of(run));
        tops.into_iter().flatten().reduce(f64::max)
    }

    /// The highest cell any of `sweeps` passes over: a cell is read once, by the first that covers it.
    fn highest_of(&self, sweeps: &[Sweep3]) -> Option<f64> {
        let mut over = StandingOver::of(self, f32::NEG_INFINITY, sweeps.iter());
        let mut top: Option<f32> = None;
        let mut tried = 0_usize;
        for swept in sweeps {
            for RowRun { row, columns } in self.grid.runs(swept) {
                let mut ask = CellAt { column: columns.from, row };
                while let Some(at) = over.next(self, Asked { from: ask, past: columns.past }) {
                    ask = after(at);
                    tried += 1;
                    if swept.lowest_over(self.grid.middle_of(at)).is_some() {
                        top = self.height(at).map(|height| top.map_or(height, |top| top.max(height))).or(top);
                        over.gone(at);
                    }
                }
            }
        }
        work::did(work::WorkKind::CellSwept, tried);
        top.map(f64::from)
    }
}
