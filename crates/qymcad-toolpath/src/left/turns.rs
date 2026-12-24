//! Many sweeps taken off a block one after another, each told what it took: a run of a setup, three million moves over
//! a relief. The one job owned here: the block cut tile by tile, every tile by the sweeps over it in their turn, so
//! many tiles are cut at once and the answer is that of [`BlockLeft::cut`] called for each.

use std::sync::Arc;

use qymcad_math::{Box2, work};
use qymcad_threads::{ThreadBudget, map_counted};
use qymcad_value::count32;

use super::{
    BlockLeft, CellAt, CellOn, CellRun, CutDone, HeightTile, Hollows, RowRun, SweptOver, TILE, TileHollows, TilePlace,
};
use crate::sweep::{Reach, Sweep3};

/// A sweep in its turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SweepTurn {
    /// It takes the material off ([`BlockLeft::cut`]).
    Cuts(Sweep3),
    /// It is weighed against the block as it stands by then, nothing taken ([`BlockLeft::met`]).
    Weighed(Sweep3),
}

/// What sweeps taken one after another leave.
#[derive(Clone, Debug)]
pub struct TurnsTaken {
    /// What each of them took off or met, in their order.
    pub done: Vec<CutDone>,
    /// The block after each of the turns asked, in the order asked.
    pub kept: Vec<BlockLeft>,
}

/// A tile being cut: its heights and the gaps of its cells, apart from every other.
struct TileCut<'a> {
    block: &'a BlockLeft,
    /// Its columns and rows of the grid.
    columns: CellRun,
    rows: CellRun,
    tile: Arc<HeightTile>,
    hollows: Hollows,
    /// The runs of the turn in hand: one list for them all.
    runs: Vec<RowRun>,
}

/// What a tile goes through.
struct TilePlaces<'a> {
    /// The places of the turns that reach it, the lowest first.
    own: &'a [usize],
    /// The places after which the tile is kept.
    kept: &'a [usize],
}

/// What one tile leaves.
struct TileDone {
    /// Its hollows before the first of them.
    before: Hollows,
    /// What the turns over it took off of its cells, by their places among the turns.
    done: Vec<TurnDone>,
    /// The tile after each of the turns asked, and at the end.
    after: Vec<TileAfter>,
}

/// What a turn took off a tile.
#[derive(Clone, Copy)]
struct TurnDone {
    turn: usize,
    done: CutDone,
}

/// A tile after a turn.
struct TileAfter {
    tile: Arc<HeightTile>,
    hollows: Hollows,
}

impl SweepTurn {
    /// The sweep.
    fn sweep(&self) -> &Sweep3 {
        match self {
            SweepTurn::Cuts(sweep) | SweepTurn::Weighed(sweep) => sweep,
        }
    }
}

impl TileCut<'_> {
    /// The runs of cells of the tile whose middles `swept` may cover laid into [`TileCut::runs`]; how many cells they
    /// are.
    fn lay_runs(&mut self, swept: &Sweep3) -> usize {
        let grid = self.block.grid;
        self.runs.clear();
        let Box2::Spanned(over) = swept.bounds() else { return 0 };
        let rows = grid.run(Reach { from: over.min.y - grid.corner.y, to: over.max.y - grid.corner.y }, grid.rows);
        let mut cells = 0;
        for row in rows.from.max(self.rows.from)..rows.past.min(self.rows.past) {
            for RowRun { row, columns } in grid.row_runs(swept, row) {
                let from = columns.from.max(self.columns.from);
                let past = columns.past.min(self.columns.past);
                if from < past {
                    cells += past - from;
                    self.runs.push(RowRun { row, columns: CellRun { from, past } });
                }
            }
        }
        cells
    }

    /// The place of the cell `at` in the tile.
    fn place(&self, at: CellAt) -> usize {
        (at.row - self.rows.from) * TILE + at.column - self.columns.from
    }

    /// What `turn` takes off the tile, or meets in it.
    fn taken(&mut self, turn: &SweepTurn) -> CutDone {
        let swept = turn.sweep();
        let grid = self.block.grid;
        let bottom = self.block.bottom;
        let over = SweptOver::new(swept, bottom);
        let tried = self.lay_runs(swept);
        let mut done = CutDone { tried: count32(tried), ..CutDone::default() };
        let runs = std::mem::take(&mut self.runs);
        for RowRun { row, columns } in runs.iter().copied() {
            let first = self.place(CellAt { column: columns.from, row });
            for at in (columns.from..columns.past).map(|column| CellAt { column, row }) {
                let place = first + at.column - columns.from;
                let was = self.tile.heights.get(place).copied();
                let Some(cut) = was.and_then(|was| over.meets(was, || grid.middle_of(at))) else { continue };
                match turn {
                    SweepTurn::Weighed(_) => done.lower(cut.depth()),
                    SweepTurn::Cuts(_) => {
                        let fallen = cut.made(&mut self.hollows, CellOn { place: grid.place(at), bottom });
                        if let Some(height) = Arc::make_mut(&mut self.tile).heights.get_mut(place) {
                            *height = fallen.top;
                        }
                        done.lower(fallen.deep);
                    }
                }
            }
        }
        self.runs = runs;
        work::did(work::WorkKind::CellSwept, tried);
        done
    }

    /// THE TILE THROUGH those of `turns` that `places` names for it.
    fn through(mut self, turns: &[SweepTurn], places: &TilePlaces<'_>) -> TileDone {
        let TilePlaces { own, kept } = *places;
        let before = self.hollows.clone();
        let mut done = Vec::with_capacity(own.len());
        let mut after = Vec::with_capacity(kept.len() + 1);
        for turn in own.iter().copied() {
            while kept.get(after.len()).is_some_and(|place| *place < turn) {
                after.push(self.after());
            }
            let Some(one) = turns.get(turn) else { continue };
            let took = self.taken(one);
            if took.tried > 0 {
                done.push(TurnDone { turn, done: took });
            }
        }
        while after.len() <= kept.len() {
            after.push(self.after());
        }
        TileDone { before, done, after }
    }

    /// The tile as it stands.
    fn after(&self) -> TileAfter {
        TileAfter { tile: Arc::clone(&self.tile), hollows: self.hollows.clone() }
    }
}

impl BlockLeft {
    /// THE BLOCK TAKEN THROUGH `turns` ONE AFTER ANOTHER on `threads`: what each of them took off or met by then, and
    /// the block after each of the places `kept` names, the lowest first - as [`BlockLeft::cut`] and [`BlockLeft::met`]
    /// called in turn, whatever the threads. The tries are counted as [`work::WorkKind::CellSwept`].
    pub fn cut_in_turn(&mut self, turns: &[SweepTurn], kept: &[usize], threads: Option<&ThreadBudget>) -> TurnsTaken {
        let over = self.turns_over(turns);
        let tiles: Vec<usize> = (0..over.len()).filter(|number| !over[*number].is_empty()).collect();
        let worked = map_counted(threads, &tiles, 1, |number| {
            let own = over.get(*number).map_or(&[][..], Vec::as_slice);
            self.tile_cut(*number).map(|cut| cut.through(turns, &TilePlaces { own, kept }))
        });
        let mut done = vec![CutDone::default(); turns.len()];
        for one in worked.iter().flatten().flat_map(|tile| &tile.done) {
            if let Some(all) = done.get_mut(one.turn) {
                *all = all.and(one.done);
            }
        }
        // each block is made of the one before it, so what no turn between them reached is shared by both
        let mut blocks = Vec::with_capacity(kept.len());
        for stage in 0..=kept.len() {
            for (number, tile) in tiles.iter().zip(&worked) {
                if let Some(tile) = tile {
                    self.put(*number, tile, stage);
                }
            }
            if stage < kept.len() {
                blocks.push(self.clone());
            }
        }
        TurnsTaken { done, kept: blocks }
    }

    /// The turns over every tile, in their order.
    fn turns_over(&self, turns: &[SweepTurn]) -> Vec<Vec<usize>> {
        let grid = self.grid;
        let mut over = vec![Vec::new(); self.tiles.len()];
        for (turn, one) in turns.iter().enumerate() {
            let Box2::Spanned(span) = one.sweep().bounds() else { continue };
            let columns =
                grid.run(Reach { from: span.min.x - grid.corner.x, to: span.max.x - grid.corner.x }, grid.columns);
            let rows = grid.run(Reach { from: span.min.y - grid.corner.y, to: span.max.y - grid.corner.y }, grid.rows);
            for row in rows.from / TILE..rows.past.div_ceil(TILE) {
                for column in columns.from / TILE..columns.past.div_ceil(TILE) {
                    if let Some(over) = over.get_mut(row * grid.tiles_across() + column) {
                        over.push(turn);
                    }
                }
            }
        }
        over
    }

    /// The tile `number` to be cut by itself.
    fn tile_cut(&self, number: usize) -> Option<TileCut<'_>> {
        let first = self.grid.tile_cell(TilePlace { number, place: 0 });
        let columns = CellRun { from: first.column, past: (first.column + TILE).min(self.grid.columns) };
        let rows = CellRun { from: first.row, past: (first.row + TILE).min(self.grid.rows) };
        let tile = Arc::clone(self.tiles.get(number)?);
        let hollows = self.hollows.within(self.grid, number);
        Some(TileCut { block: self, columns, rows, tile, hollows, runs: Vec::new() })
    }

    /// The tile `number` put as `tile` was after the turn asked at `stage`, in place of what it was at the stage
    /// before.
    fn put(&mut self, number: usize, tile: &TileDone, stage: usize) {
        let Some(after) = tile.after.get(stage) else { return };
        if let Some(held) = self.tiles.get_mut(number) {
            held.clone_from(&after.tile);
        }
        let was = stage.checked_sub(1).and_then(|before| tile.after.get(before));
        self.hollows.put(TileHollows { before: was.map_or(&tile.before, |was| &was.hollows), after: &after.hollows });
    }
}
