//! A body that stands on the grid of a block: the height of its top over every cell, read off the triangles of its
//! surface. The one job owned here: the triangles raised into cells, and the body drawn in from its walls, so what a
//! cutter meets of it is told apart from the rounding of the walls to cells and to triangles.

use std::sync::Arc;

use qymcad_curve2::{Segment2, Span};
use qymcad_math::{Length, Point2, Point3, Span2, Vec3, single, tol, work};
use qymcad_mesh::Triangle3;
use qymcad_threads::{Handed, ThreadBudget, map_dealt};
use qymcad_value::{CountRange, Stride, steps_of};

use super::{BlockAsk, BlockLeft, BlockRefusal, CellAt, HeightTile, Kept, MOST_CELLS, TILE};
use crate::sweep::Reach;

/// Straight up: a line along it from the plane of zero height meets a triangle at its height.
const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

/// The fewest triangles raised at a time by one thread: laying a block for them is worth about as many.
const TRIANGLES_RAISED: usize = 20_000;

/// The box of some cells of a grid, by its two corners.
#[derive(Clone, Copy)]
struct CellsOver {
    low: CellAt,
    high: CellAt,
}

impl CellsOver {
    /// The box with the cell `at` in it.
    fn with(self, at: CellAt) -> CellsOver {
        let CellsOver { low, high } = self;
        CellsOver {
            low: CellAt { column: low.column.min(at.column), row: low.row.min(at.row) },
            high: CellAt { column: high.column.max(at.column), row: high.row.max(at.row) },
        }
    }
}

impl BlockLeft {
    /// THE BODY OF `triangles` ON THE GRID OF THIS BLOCK: over the middle of every cell the highest of them, held to
    /// the bottom of the block; at the bottom where none is. Raised on `threads`, each a share of the triangles; the
    /// highest of a cell is the same in any order.
    #[must_use]
    pub fn standing(&self, triangles: &[Triangle3], threads: Option<&ThreadBudget>) -> BlockLeft {
        let lanes = threads.map_or(1, |threads| threads.threads().get());
        let shares: Vec<&[Triangle3]> =
            triangles.chunks(triangles.len().div_ceil(lanes).max(TRIANGLES_RAISED)).collect();
        let raised = map_dealt(threads, &shares, Handed::OneByOne, |share| {
            let mut body = self.laid(|_| self.bottom);
            for triangle in *share {
                body.raise(*triangle);
            }
            body
        });
        raised.into_iter().reduce(BlockLeft::or_higher).unwrap_or_else(|| self.laid(|_| self.bottom))
    }

    /// The higher of this and `other`, a block of the same grid, over every cell.
    fn or_higher(mut self, other: BlockLeft) -> BlockLeft {
        for (own, other) in self.tiles.iter_mut().zip(other.tiles) {
            for (own, other) in Arc::make_mut(own).heights.iter_mut().zip(&other.heights) {
                *own = own.max(*other);
            }
        }
        self
    }

    /// A BLOCK OF THE BOX `ask` WITH A TOP OF ITS OWN: over the middle of every cell the height `top` gives there, held
    /// between the bottom and the top of the box; the bottom where `top` gives none. The stock of a round bar is laid
    /// so; a box is [`BlockLeft::whole`], a body [`BlockLeft::standing`], the rest of a setup before
    /// [`BlockLeft::columned`].
    ///
    /// # Errors
    ///
    /// [`BlockRefusal`] for a box or a cell that lays no grid, as [`BlockLeft::whole`].
    pub fn topped(ask: BlockAsk, top: impl Fn(Point2) -> Option<f64>) -> Result<BlockLeft, BlockRefusal> {
        BlockLeft::columned(ask, |at| super::Column { top: top(at), gaps: Vec::new() })
    }

    /// THE BLOCK SUNK TO `level` where the runs `inside` gives of a line of the plane hold, by the height of the line,
    /// of the cells whose middle stands in `over`: what a cutter clears of a room, the ring along its walls aside; the
    /// highest of those cells before it, `None` where it lowers none. A run holds a place where `from <= x < to`
    /// ([`qymcad_curve2::arrange::Region::runs_at`]). A gap the level breaks into falls to its bottom, as a cut does.
    /// The cells of the runs are counted as [`work::WorkKind::CellSwept`].
    pub fn sink(&mut self, over: Span2, level: f64, inside: impl Fn(f64) -> Vec<Span>) -> Option<f64> {
        let grid = self.grid;
        let level = single(level);
        let mut top: Option<f32> = None;
        let rows = grid.run(Reach { from: over.min.y - grid.corner.y, to: over.max.y - grid.corner.y }, grid.rows);
        let columns =
            grid.run(Reach { from: over.min.x - grid.corner.x, to: over.max.x - grid.corner.x }, grid.columns);
        for row in rows.from..rows.past {
            for run in inside(grid.middle_of(CellAt { column: columns.from, row }).y) {
                let under =
                    grid.run(Reach { from: run.from - grid.corner.x, to: run.to - grid.corner.x }, grid.columns);
                let (from, past) = (under.from.max(columns.from), under.past.min(columns.past));
                work::did(work::WorkKind::CellSwept, past.saturating_sub(from));
                for at in (from..past).map(|column| CellAt { column, row }) {
                    let Some(height) = self.height(at).filter(|height| *height > level) else { continue };
                    let x = grid.middle_of(at).x;
                    if run.from <= x && x < run.to {
                        top = Some(top.map_or(height, |top| top.max(height)));
                        self.lower(at, level);
                    }
                }
            }
        }
        top.map(f64::from)
    }

    /// WHERE THE BLOCK STANDS OVER `level`: the box of the middles of those cells; `None` where none does.
    pub(crate) fn over_level(&self, level: f64) -> Option<Span2> {
        // the cells are told by their places first: a middle is worked out for the two corners of the box alone
        let mut over: Option<CellsOver> = None;
        for (number, tile) in self.tiles.iter().enumerate() {
            for (place, height) in tile.heights.iter().copied().enumerate() {
                if f64::from(height) <= level {
                    continue;
                }
                let at = self.grid.tile_cell(super::TilePlace { number, place });
                if self.grid.kept(at).is_some() {
                    over = Some(over.map_or(CellsOver { low: at, high: at }, |all| all.with(at)));
                }
            }
        }
        over.map(|CellsOver { low, high }| Span2 { min: self.grid.middle_of(low), max: self.grid.middle_of(high) })
    }

    /// THE BODY DRAWN IN FROM ITS WALLS by `by` and one cell more: every cell at the lowest of those about it that far
    /// along X and Y, the bottom where the grid ends. A wall then stands inside the true one wherever its triangles
    /// stray from it by no more than `by`, and a slope lies under it.
    #[must_use]
    pub fn drawn_in(&self, by: Length) -> BlockLeft {
        let Some(reach) = self.cells_past(by) else { return self.laid(|_| self.bottom) };
        let along_x = self.laid(|at| self.lowest(at.column, |column| CellAt { column, row: at.row }, reach));
        along_x.laid(|at| along_x.lowest(at.row, |row| CellAt { column: at.column, row }, reach))
    }

    /// THE BODY DRAWN OUT FROM ITS WALLS by `by` and one cell more: every cell at the highest of those about it that
    /// far along X and Y. A stock over it stands over the body by more than `by` whichever way it is measured.
    #[must_use]
    pub fn drawn_out(&self, by: Length) -> BlockLeft {
        let Some(reach) = self.cells_past(by) else {
            let top = self.tiles.iter().flat_map(|tile| tile.heights.iter().copied()).fold(self.bottom, f32::max);
            return self.laid(|_| top);
        };
        let along_x = self.laid(|at| self.highest(at.column, |column| CellAt { column, row: at.row }, reach));
        along_x.laid(|at| along_x.highest(at.row, |row| CellAt { column: at.column, row }, reach))
    }

    /// How many cells `by` and one cell more reach over; `None` past the whole of a grid.
    fn cells_past(&self, by: Length) -> Option<usize> {
        let side = self.grid.cell.size();
        let reach = steps_of(Stride { span: by.mm + side, step: side }, CountRange { min: 1, max: MOST_CELLS });
        reach.and_then(|reach| usize::try_from(reach).ok())
    }

    /// This block with the cells `takes` names as `other` of its grid has them.
    #[must_use]
    pub fn with_cells_of(&self, other: &BlockLeft, takes: impl Fn(CellAt) -> bool) -> BlockLeft {
        self.laid(|at| {
            let from = if takes(at) { other } else { self };
            from.height(at).unwrap_or(self.bottom)
        })
    }

    /// The lowest cell of those `cell` names from `middle - reach` to `middle + reach`; the bottom where one is off the
    /// grid.
    fn lowest(&self, middle: usize, cell: impl Fn(usize) -> CellAt, reach: usize) -> f32 {
        let Some(first) = middle.checked_sub(reach) else { return self.bottom };
        (first..=middle + reach)
            .map(|place| self.height(cell(place)).unwrap_or(self.bottom))
            .fold(f32::INFINITY, f32::min)
    }

    /// The highest cell of those `cell` names from `middle - reach` to `middle + reach`, those off the grid left out.
    fn highest(&self, middle: usize, cell: impl Fn(usize) -> CellAt, reach: usize) -> f32 {
        let about = middle.saturating_sub(reach)..=middle + reach;
        about.filter_map(|place| self.height(cell(place))).fold(self.bottom, f32::max)
    }

    /// A block of this grid and bottom, `height` over every cell, tile by tile: it keeps no hollow, as the bodies of
    /// the parts and the blocks made of them by [`BlockLeft::drawn_in`] and [`BlockLeft::with_cells_of`] have none.
    pub(crate) fn laid(&self, mut height: impl FnMut(CellAt) -> f32) -> BlockLeft {
        let tile = |number: usize| {
            let places = (0..TILE * TILE).map(|place| {
                let at = self.grid.tile_cell(super::TilePlace { number, place });
                if self.grid.kept(at).is_some() { height(at) } else { self.bottom }
            });
            Arc::new(HeightTile { heights: places.collect() })
        };
        let tiles = (0..self.tiles.len()).map(tile).collect();
        BlockLeft { grid: self.grid, bottom: self.bottom, tiles, hollows: super::Hollows::default() }
    }

    /// The cells under `triangle` raised to it, only those of every row it is over tried: the top of a plate with many
    /// holes is cut into long slivers whose boxes hold the whole plate. The tries are counted as
    /// [`work::WorkKind::CellSwept`].
    fn raise(&mut self, triangle: Triangle3) {
        // a wall is over no cell
        if triangle.area_vector().unit().is_none_or(|normal| normal.get().z.abs() <= tol::DIRECTION) {
            return;
        }
        let grid = self.grid;
        let reach = |of: fn(Point3) -> f64, corner: f64| {
            let [a, b, c] = triangle.corners.map(of);
            Reach { from: a.min(b).min(c) - corner, to: a.max(b).max(c) - corner }
        };
        let rows = grid.run(reach(|p| p.y, grid.corner.y), grid.rows);
        for row in rows.from..rows.past {
            let Some(across) = across(triangle, grid.middle_of(CellAt { column: 0, row }).y) else { continue };
            let columns =
                grid.run(Reach { from: across.from - grid.corner.x, to: across.to - grid.corner.x }, grid.columns);
            work::did(work::WorkKind::CellSwept, columns.past.saturating_sub(columns.from));
            for column in columns.from..columns.past {
                let at = CellAt { column, row };
                let middle = grid.middle_of(at);
                let under = Point3 { x: middle.x, y: middle.y, z: 0.0 };
                let Some(height) = triangle.meets(under, UP).map(single) else { continue };
                let Some(Kept { tile, place }) = grid.kept(at) else { continue };
                let Some(held) = self.tiles.get_mut(tile) else { continue };
                if let Some(was) = Arc::make_mut(held).heights.get_mut(place) {
                    *was = was.max(height);
                }
            }
        }
    }
}

/// Where `triangle`, seen from above, crosses the line along X at `y`.
fn across(triangle: Triangle3, y: f64) -> Option<Reach> {
    let [a, b, c] = triangle.corners.map(Point3::flat);
    let mut crossed: Option<Reach> = None;
    for side in [Segment2 { from: a, to: b }, Segment2 { from: b, to: c }, Segment2 { from: c, to: a }] {
        let Segment2 { from, to } = side;
        if from.y.min(to.y) > y || from.y.max(to.y) < y {
            continue;
        }
        // a side along the line lies on it whole
        let share = (y - from.y) / (to.y - from.y);
        let shares = if share.is_finite() { [share; 2] } else { [0.0, 1.0] };
        for x in shares.map(|share| from.x + share * (to.x - from.x)) {
            let held = crossed.get_or_insert(Reach { from: x, to: x });
            *held = Reach { from: held.from.min(x), to: held.to.max(x) };
        }
    }
    crossed
}
