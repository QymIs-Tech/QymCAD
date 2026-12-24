//! What is left of a block of material as a cutter passes over it: one height for every square cell of a grid on the
//! plane of the setup, and the gaps of air a few columns keep under it ([`Gap`]). The one job owned here: the material
//! a cutter swept along moves takes off - heights only fall - for a block cut from above, where nothing is reached from
//! under. The cells are kept in square tiles shared by every copy of the block, so a copy costs a list of pointers and
//! a cut copies only the tiles it lowers.

use std::sync::Arc;

use qymcad_math::{Box2, Length, Point2, Span2, Span3, single, work};
use qymcad_value::{CellSide, CountRange, Stride, count32, grid_cell, real, steps_of};

use crate::sweep::{Reach, Reaching, Sweep3};

mod above;
mod hollows;
mod raised;
mod turns;

use hollows::{CellCut, CellOn, Hollows, SweptOver, TileHollows};
pub use hollows::{Column, Gap, TileLayer, TileMaterial};
pub use turns::{SweepTurn, TurnsTaken};

/// Cells along a side of a tile: 4096 heights, 16 KiB. A cut of a 6 mm cutter at cells of 0.1 mm touches one to four
/// tiles for every 6.4 mm of its way, and only those and the ones beside them are drawn again.
pub const TILE: usize = 64;

/// The most cells along a side of a grid: the heights of a block take at most 16 MiB.
const MOST_CELLS: u32 = 2048;

/// What a block is laid from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockAsk {
    /// The box of the material, in the frame of the setup.
    pub span: Span3,
    /// The side of a cell asked; a longer one is taken where the grid would pass 2048 cells a side.
    pub cell: Length,
}

/// A cell by its tile and its place in it, both counted row by row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TilePlace {
    /// The tile.
    pub number: usize,
    /// The place in it, [`TILE`] a row.
    pub place: usize,
}

/// A cell by its column and row from the lower corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellAt {
    /// The column, along X.
    pub column: usize,
    /// The row, along Y.
    pub row: usize,
}

/// The grid of a block: its two corners, the side of a cell, the cells along X and along Y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlockGrid {
    corner: Point2,
    far: Point2,
    cell: CellSide,
    columns: usize,
    rows: usize,
}

/// One tile of heights, row by row; those past the edge of the block are kept and never read.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightTile {
    heights: Vec<f32>,
}

/// THE BLOCK AS IT IS LEFT: its grid, its bottom, its tiles and the hollows under their tops.
#[derive(Clone, Debug)]
pub struct BlockLeft {
    grid: BlockGrid,
    bottom: f32,
    tiles: Vec<Arc<HeightTile>>,
    hollows: Hollows,
}

/// What a cut took off: what the events of a simulation read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CutDone {
    /// The cells it tried: the work it was.
    pub tried: u32,
    /// The cells it lowered.
    pub lowered: u32,
    /// The most it lowered a cell by, mm.
    pub deepest: f64,
}

/// Why a block is not laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockRefusal {
    /// Its box is empty along an axis or not finite.
    NoBox,
    /// The cell asked is no length above zero.
    NoCell,
}

/// Where a cell is kept: its tile and its place in it.
#[derive(Clone, Copy, Debug)]
struct Kept {
    tile: usize,
    place: usize,
}

/// A run of cells along a side of a grid, the last not among them.
#[derive(Clone, Copy, Debug)]
struct CellRun {
    from: usize,
    past: usize,
}

/// A run of cells of one row.
#[derive(Clone, Copy, Debug)]
struct RowRun {
    row: usize,
    columns: CellRun,
}

impl BlockGrid {
    /// The cells along X.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// The cells along Y.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Every cell of the grid, row by row.
    pub fn cells(&self) -> impl Iterator<Item = CellAt> + use<> {
        let columns = self.columns;
        (0..self.rows).flat_map(move |row| (0..columns).map(move |column| CellAt { column, row }))
    }

    /// The side of a cell.
    #[must_use]
    pub fn cell(&self) -> CellSide {
        self.cell
    }

    /// The far corner of the block: the last column and row end there, short of a whole cell.
    #[must_use]
    pub fn far(&self) -> Point2 {
        self.far
    }

    /// The lower corner of the cell `at`.
    #[must_use]
    pub fn corner_of(&self, at: CellAt) -> Point2 {
        let side = self.cell.size();
        Point2 { x: self.corner.x + real(at.column) * side, y: self.corner.y + real(at.row) * side }
    }

    /// The middle of what the cell `at` holds of the block: where its height is read.
    #[must_use]
    pub fn middle_of(&self, at: CellAt) -> Point2 {
        let side = self.cell.size();
        let corner = self.corner_of(at);
        corner.lerp(Point2 { x: (corner.x + side).min(self.far.x), y: (corner.y + side).min(self.far.y) }, 0.5)
    }

    /// THE CELL UNDER `at`: the one whose square holds it; `None` off the grid.
    #[must_use]
    pub fn cell_under(&self, at: Point2) -> Option<CellAt> {
        let index = |offset: f64, count: usize| {
            let cell = usize::try_from(grid_cell(offset, self.cell)?).ok()?;
            (cell < count).then_some(cell)
        };
        Some(CellAt {
            column: index(at.x - self.corner.x, self.columns)?,
            row: index(at.y - self.corner.y, self.rows)?,
        })
    }

    /// How many tiles stand along X.
    #[must_use]
    pub fn tiles_across(&self) -> usize {
        self.columns.div_ceil(TILE)
    }

    /// The cell at a place of a tile, both counted row by row: the place 0 is the first cell of the tile.
    #[must_use]
    pub fn tile_cell(&self, at: TilePlace) -> CellAt {
        let TilePlace { number, place } = at;
        let across = self.tiles_across();
        CellAt { column: number % across * TILE + place % TILE, row: number / across * TILE + place / TILE }
    }

    /// The place of the cell `at` in the grid, row by row: where its hollows are kept.
    fn place(&self, at: CellAt) -> usize {
        at.row * self.columns + at.column
    }

    fn kept(&self, at: CellAt) -> Option<Kept> {
        (at.column < self.columns && at.row < self.rows).then(|| Kept {
            tile: (at.row / TILE) * self.tiles_across() + at.column / TILE,
            place: (at.row % TILE) * TILE + at.column % TILE,
        })
    }

    /// Every cell whose middle the band of the cutter `swept` may cover given to `each` with that middle; how many were
    /// tried.
    fn covered(&self, swept: &Sweep3, mut each: impl FnMut(CellAt, Point2)) -> u32 {
        let mut count = 0_u32;
        for RowRun { row, columns } in self.runs(swept) {
            let tried = columns.past.saturating_sub(columns.from);
            work::did(work::WorkKind::CellSwept, tried);
            count = count.saturating_add(count32(tried));
            for column in columns.from..columns.past {
                let at = CellAt { column, row };
                each(at, self.middle_of(at));
            }
        }
        count
    }

    /// The runs of cells whose middles the band of the cutter `swept` may cover, row by row, no cell in two of them.
    fn runs(&self, swept: &Sweep3) -> Vec<RowRun> {
        let Box2::Spanned(Span2 { min, max }) = swept.bounds() else { return Vec::new() };
        let rows = self.run(Reach { from: min.y - self.corner.y, to: max.y - self.corner.y }, self.rows);
        let mut runs = Vec::with_capacity(rows.past.saturating_sub(rows.from));
        let reaching = swept.reaching();
        for row in rows.from..rows.past {
            runs.extend(self.row_runs(&reaching, row));
        }
        runs
    }

    /// The runs of cells of the row `row` whose middles the sweep of `reaching` may cover, no cell in two of them.
    fn row_runs(&self, reaching: &Reaching, row: usize) -> impl Iterator<Item = RowRun> + use<> {
        let grid = *self;
        let y = self.middle_of(CellAt { column: 0, row }).y;
        // the two sides of a narrow ring may reach into one cell: it is tried once
        let mut free = 0;
        reaching.at(y).map(move |reach| {
            let reach = Reach { from: reach.from - grid.corner.x, to: reach.to - grid.corner.x };
            let columns = grid.run(reach, grid.columns);
            let columns = CellRun { from: columns.from.max(free), past: columns.past };
            free = free.max(columns.past);
            RowRun { row, columns }
        })
    }

    /// The cells of a side of `count` cells that the run from `from` to `to`, mm from the corner, stands on.
    fn run(&self, reach: Reach, count: usize) -> CellRun {
        let last = i64::try_from(count).unwrap_or(i64::MAX);
        let held = |offset: f64| {
            let cell = grid_cell(offset, self.cell).unwrap_or(0).clamp(0, last);
            usize::try_from(cell).unwrap_or(0)
        };
        CellRun { from: held(reach.from), past: held(reach.to).saturating_add(1).min(count) }
    }
}

impl HeightTile {
    /// The heights, row by row, [`TILE`] a row.
    #[must_use]
    pub fn heights(&self) -> &[f32] {
        &self.heights
    }
}

impl BlockLeft {
    /// A BLOCK UNTOUCHED: every cell at the top of its box. The cells are the size asked, or as long as the grid of
    /// 2048 a side needs them; those of the last column and row hold what is left of the box.
    ///
    /// # Errors
    ///
    /// [`BlockRefusal`] for a box or a cell that lays no grid.
    pub fn whole(ask: BlockAsk) -> Result<BlockLeft, BlockRefusal> {
        let BlockAsk { span, cell } = ask;
        let extent = span.max - span.min;
        if !(span.is_whole() && extent.x > 0.0 && extent.y > 0.0 && extent.z > 0.0) {
            return Err(BlockRefusal::NoBox);
        }
        if !(cell.mm.is_finite() && cell.mm > 0.0) {
            return Err(BlockRefusal::NoCell);
        }
        let side = cell.mm.max(extent.x.max(extent.y) / f64::from(MOST_CELLS));
        let count = |length: f64| {
            steps_of(Stride { span: length, step: side }, CountRange { min: 1, max: MOST_CELLS })
                .and_then(|count| usize::try_from(count).ok())
                .ok_or(BlockRefusal::NoCell)
        };
        let grid = BlockGrid {
            corner: span.min.flat(),
            far: span.max.flat(),
            cell: CellSide::new(side).ok_or(BlockRefusal::NoCell)?,
            columns: count(extent.x)?,
            rows: count(extent.y)?,
        };
        // one tile stands for them all until a cut lowers a cell of one
        let tile = Arc::new(HeightTile { heights: vec![single(span.max.z); TILE * TILE] });
        let tiles = vec![tile; grid.tiles_across() * grid.rows.div_ceil(TILE)];
        Ok(BlockLeft { grid, bottom: single(span.min.z), tiles, hollows: Hollows::default() })
    }

    /// The grid.
    #[must_use]
    pub fn grid(&self) -> BlockGrid {
        self.grid
    }

    /// The bottom of the block.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.bottom
    }

    /// The tiles, row by row: a tile no cut touched is the very one of the block it was copied from.
    #[must_use]
    pub fn tiles(&self) -> &[Arc<HeightTile>] {
        &self.tiles
    }

    /// The height of what is left over the cell `at`; `None` off the grid.
    #[must_use]
    pub fn height(&self, at: CellAt) -> Option<f32> {
        let Kept { tile, place } = self.grid.kept(at)?;
        self.tiles.get(tile)?.heights.get(place).copied()
    }

    /// The height of what is left over the place `at`, read in the cell under it ([`BlockGrid::cell_under`]); `None`
    /// off the grid.
    #[must_use]
    pub fn height_over(&self, at: Point2) -> Option<f32> {
        self.height(self.grid.cell_under(at)?)
    }

    /// THE MATERIAL A CUTTER SWEPT TAKES OFF: every cell whose middle it covers lowered to the lowest its bottom passes
    /// there, never under the bottom of the block. The tries are counted as [`work::WorkKind::CellSwept`].
    pub fn cut(&mut self, swept: &Sweep3) -> CutDone {
        let mut done = CutDone::default();
        let grid = self.grid;
        let over = SweptOver::new(swept, self.bottom);
        let mut read = 0;
        done.tried = grid.covered(swept, |at, middle| {
            if let Some(cut) = self.height(at).and_then(|was| over.meets(was, || middle).cut(&mut read)) {
                done.lower(self.take(at, cut));
            }
        });
        work::did(work::WorkKind::CellRead, read);
        done
    }

    /// WHAT [`BlockLeft::cut`] WOULD TAKE OFF, nothing taken: how deep a cutter swept goes into a body that stays.
    #[must_use]
    pub fn met(&self, swept: &Sweep3) -> CutDone {
        let mut done = CutDone::default();
        let over = SweptOver::new(swept, self.bottom);
        let mut read = 0;
        done.tried = self.grid.covered(swept, |at, middle| {
            if let Some(cut) = self.height(at).and_then(|was| over.meets(was, || middle).cut(&mut read)) {
                done.lower(cut.depth());
            }
        });
        work::did(work::WorkKind::CellRead, read);
        done
    }

    /// The cell `at` lowered to `level`, never under the bottom of the block, as a cut lowers it ([`BlockLeft::take`]);
    /// nothing for a cell no higher.
    fn lower(&mut self, at: CellAt, level: f32) -> f64 {
        let level = level.max(self.bottom);
        let cut = self.height(at).and_then(|was| CellCut { was, level }.down());
        cut.map_or(0.0, |cut| self.take(at, cut))
    }

    /// THE CUT `cut` OF THE CELL `at` made, its hollows with it: how far the cutter went through its material, mm.
    fn take(&mut self, at: CellAt, cut: CellCut) -> f64 {
        let Some(Kept { tile, place }) = self.grid.kept(at) else { return 0.0 };
        let Some(tile) = self.tiles.get_mut(tile) else { return 0.0 };
        let on = CellOn { place: self.grid.place(at), bottom: self.bottom };
        let fallen = cut.made(&mut self.hollows, on);
        if let Some(height) = Arc::make_mut(tile).heights.get_mut(place) {
            *height = fallen.top;
        }
        fallen.deep
    }
}

impl CutDone {
    /// What this and `other`, taken of other cells, are together.
    fn and(self, other: CutDone) -> CutDone {
        CutDone {
            tried: self.tried.saturating_add(other.tried),
            lowered: self.lowered.saturating_add(other.lowered),
            deepest: self.deepest.max(other.deepest),
        }
    }

    /// A cell lowered by `by`.
    fn lower(&mut self, by: f64) {
        if by > 0.0 {
            self.lowered = self.lowered.saturating_add(1);
            self.deepest = self.deepest.max(by);
        }
    }
}
