//! THE HOLLOWS OF A BLOCK: the gaps of air a column keeps under its top - a pocket a setup before cut, seen by a setup
//! that turned the parts over or onto a side. The one job owned here: the gaps of each cell, kept only for the few
//! cells that have any, and what a cut from above does to them - a cut that breaks into a gap opens it whole, as the
//! cutter finds air there.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_math::{Point2, Point3, single};

use super::{BlockAsk, BlockGrid, BlockLeft, BlockRefusal, CellAt, TILE, TilePlace};
use crate::sweep::{Passing, Reach, Sweep3};

/// A GAP OF AIR in a column, between two heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    low: f32,
    high: f32,
}

impl Gap {
    /// The gap over `heights`, mm, from its lower end up; `None` where it is no gap: not finite, or its upper end not
    /// above its lower.
    #[must_use]
    pub fn new(heights: Reach) -> Option<Gap> {
        let low = single(heights.from);
        let high = single(heights.to);
        (low.is_finite() && high.is_finite() && high > low).then_some(Gap { low, high })
    }

    /// Its bottom, mm.
    #[must_use]
    pub fn low(self) -> f32 {
        self.low
    }

    /// Its top, mm.
    #[must_use]
    pub fn high(self) -> f32 {
        self.high
    }

    /// Whether the height `z` stands in it, its ends not.
    fn holds(self, z: f32) -> bool {
        self.low < z && z < self.high
    }
}

/// THE MATERIAL OF ONE COLUMN, read from the top down: where it starts, and the gaps of air under that.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Column {
    /// The top of its material, mm; `None` for a column of none.
    pub top: Option<f64>,
    /// The gaps under the top, low to high.
    pub gaps: Vec<Gap>,
}

/// The hollows of the cells that have any, by the place of the cell in its grid (`row * columns + column`); each list
/// low to high, apart, under the top of its cell. Shared by every copy of the block, as its tiles are.
#[derive(Clone, Debug, Default)]
pub(crate) struct Hollows {
    cells: Arc<BTreeMap<usize, Vec<Gap>>>,
}

impl Hollows {
    /// The gaps of the cell at `place`, low to high.
    fn of(&self, place: usize) -> &[Gap] {
        self.cells.get(&place).map_or(&[], Vec::as_slice)
    }

    /// The hollows of the tile `number` of `grid` alone.
    pub(super) fn within(&self, grid: BlockGrid, number: usize) -> Hollows {
        if self.cells.is_empty() {
            return Hollows::default();
        }
        let of = |place: usize| self.cells.get(&place).map(|gaps| (place, gaps.clone()));
        Hollows { cells: Arc::new(tile_places(grid, number).filter_map(of).collect()) }
    }

    /// The hollows of a tile, `change.before` till now, those of `change.after`: gone where it has none, and nothing
    /// written where no cut reached one.
    pub(super) fn put(&mut self, change: TileHollows<'_>) {
        let TileHollows { before, after } = change;
        if Arc::ptr_eq(&before.cells, &after.cells) {
            return;
        }
        let cells = Arc::make_mut(&mut self.cells);
        for place in before.cells.keys() {
            cells.remove(place);
        }
        cells.extend(after.cells.iter().map(|(place, gaps)| (*place, gaps.clone())));
    }

    /// THE CELL AT `place` WHEN A CUT FROM ABOVE LOWERS ITS TOP `cut.was` TO `cut.level`: a level inside a gap finds
    /// no material under it down to the bottom of that gap, so the top falls there; every gap at or over the new top
    /// is gone, those under it kept; the air the cut passed through between the two heights is told apart from the
    /// material.
    fn lowered(&mut self, place: usize, cut: CellCut) -> Lowered {
        let CellCut { was, level } = cut;
        let Some(gaps) = self.cells.get(&place) else { return Lowered { top: level, air: 0.0 } };
        let air = gaps.iter().map(|gap| (gap.high.min(was) - gap.low.max(level)).max(0.0)).sum();
        let mut top = level;
        // from the highest down: a gap the level stands in, or the top of which it just fell to, drops it again
        for gap in gaps.iter().rev() {
            if gap.low < top && top <= gap.high {
                top = gap.low;
            }
        }
        let kept: Vec<Gap> = gaps.iter().copied().filter(|gap| gap.high < top).collect();
        let cells = Arc::make_mut(&mut self.cells);
        if kept.is_empty() {
            cells.remove(&place);
        } else {
            cells.insert(place, kept);
        }
        Lowered { top, air }
    }
}

/// The hollows of a tile before a run of cuts and after it.
#[derive(Clone, Copy)]
pub(super) struct TileHollows<'a> {
    pub(super) before: &'a Hollows,
    pub(super) after: &'a Hollows,
}

/// The places in `grid` of the cells of its tile `number`.
fn tile_places(grid: BlockGrid, number: usize) -> impl Iterator<Item = usize> {
    let cells = (0..TILE * TILE).map(move |place| grid.tile_cell(TilePlace { number, place }));
    cells.filter(move |at| grid.kept(*at).is_some()).map(move |at| grid.place(at))
}

/// A cut of one cell: its top before, and the level the cutter went down to.
#[derive(Clone, Copy, Debug)]
pub(super) struct CellCut {
    /// The top before, mm.
    pub(super) was: f32,
    /// The level the cutter went down to, mm.
    pub(super) level: f32,
}

impl CellCut {
    /// It, where it goes down from the top; `None` where it takes nothing.
    pub(super) fn down(self) -> Option<CellCut> {
        (self.level < self.was).then_some(self)
    }

    /// THE CUT of the cell at `place` MADE in a block standing on `bottom`, its gaps those of `hollows`: its new top,
    /// down to the bottom of a hollow the level breaks into, and how far the cutter went through its material - the
    /// fall through the air of a hollow is no cut.
    pub(super) fn made(self, hollows: &mut Hollows, cell: CellOn) -> CellFallen {
        let Lowered { top, air } = hollows.lowered(cell.place, self);
        CellFallen { top: top.max(cell.bottom), deep: self.depth() - f64::from(air) }
    }

    /// How far down the cutter goes from the top, air or not, mm.
    pub(super) fn depth(self) -> f64 {
        f64::from(self.was) - f64::from(self.level)
    }
}

/// What a sweep does with a cell.
#[derive(Clone, Copy, Debug)]
pub(super) enum CellMet {
    /// It leaves it alone, told without looking for the lowest it passes there.
    Passed,
    /// It was read against it and stands as low already.
    Read,
    /// It is cut.
    Cut(CellCut),
}

impl CellMet {
    /// The cut, where there is one; a cell read counted into `read`.
    pub(super) fn cut(self, read: &mut usize) -> Option<CellCut> {
        *read += usize::from(!matches!(self, CellMet::Passed));
        match self {
            CellMet::Passed | CellMet::Read => None,
            CellMet::Cut(cut) => Some(cut),
        }
    }
}

/// Where a cell stands: its place in its grid, and the bottom of its block.
#[derive(Clone, Copy)]
pub(super) struct CellOn {
    pub(super) place: usize,
    pub(super) bottom: f32,
}

/// A cell once cut: its new top, and the material the cutter went through, mm.
#[derive(Clone, Copy)]
pub(super) struct CellFallen {
    pub(super) top: f32,
    pub(super) deep: f64,
}

/// A sweep over a block, for the cells of the block one by one: how low it may take any of them.
#[derive(Clone, Copy)]
pub(super) struct SweptOver<'a> {
    swept: &'a Sweep3,
    bottom: f32,
    /// The lowest it goes anywhere, not under the bottom of the block.
    floor: f32,
}

impl<'a> SweptOver<'a> {
    /// `swept` over a block standing on `bottom`.
    pub(super) fn new(swept: &'a Sweep3, bottom: f32) -> SweptOver<'a> {
        SweptOver { swept, bottom, floor: single(swept.lowest()).max(bottom) }
    }

    /// WHAT IT DOES WITH A CELL standing at `was` whose middle is `middle`. A cell no higher than the lowest it goes
    /// anywhere is not read against it: of a step of an adaptive pass 0.3 mm long, all but the crescent ahead - 3.0 s
    /// of 3.5 s of the walk of a pocket 56 x 36 read them. Nor is one it passes over ([`Sweep3::passing`]).
    pub(super) fn meets(self, was: f32, middle: impl FnOnce() -> Point2) -> CellMet {
        if was <= self.floor {
            return CellMet::Passed;
        }
        match self.swept.passing(middle(), f64::from(was)) {
            Passing::Over => CellMet::Passed,
            Passing::Lowest(lowest) => {
                let level = single(lowest).max(self.bottom);
                CellCut { was, level }.down().map_or(CellMet::Read, CellMet::Cut)
            }
        }
    }
}

/// A cell after a cut: its new top, and how much of what the cutter went through was the air of its gaps.
#[derive(Clone, Copy, Debug)]
struct Lowered {
    /// The new top, mm.
    top: f32,
    /// The air passed through, mm.
    air: f32,
}

/// ONE LAYER OF THE MATERIAL OF A TILE: over every cell of the tile, row by row as its heights, the floor it stands on
/// and the top it reaches - none where the top is no higher.
#[derive(Clone, Debug, PartialEq)]
pub struct TileLayer {
    floors: Vec<f32>,
    tops: Vec<f32>,
}

impl TileLayer {
    /// The floors, row by row, [`crate::TILE`] a row.
    #[must_use]
    pub fn floors(&self) -> &[f32] {
        &self.floors
    }

    /// The tops, row by row, [`crate::TILE`] a row.
    #[must_use]
    pub fn tops(&self) -> &[f32] {
        &self.tops
    }
}

/// THE MATERIAL OF A TILE as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum TileMaterial {
    /// No cell of it keeps a gap: its heights over the bottom are the whole of it.
    Whole,
    /// In layers one over another, each a slab closed by itself.
    Layered(Vec<TileLayer>),
}

impl BlockLeft {
    /// THE MATERIAL OF THE TILE `number`, its heights `heights` - those of the tile, or of a part of its cells with the
    /// others at the bottom - in layers where a cell of it keeps a gap: under the lowest gap of each cell, between a
    /// gap and the next, over the highest up to its top. A cell at the bottom holds no layer. What a hollow is drawn
    /// by.
    #[must_use]
    pub fn tile_material(&self, number: usize, heights: &[f32]) -> TileMaterial {
        let gaps: Vec<&[Gap]> =
            heights
                .iter()
                .enumerate()
                .map(|(place, height)| {
                    if *height > self.bottom {
                        self.gaps(self.grid.tile_cell(TilePlace { number, place }))
                    } else {
                        &[]
                    }
                })
                .collect();
        let deepest = gaps.iter().map(|gaps| gaps.len()).max().unwrap_or(0);
        if deepest == 0 {
            return TileMaterial::Whole;
        }
        let layers = (0..=deepest)
            .map(|layer| {
                let mut floors = Vec::with_capacity(heights.len());
                let mut tops = Vec::with_capacity(heights.len());
                for (height, gaps) in heights.iter().zip(&gaps) {
                    // it stands on the gap under it, the bottom for the first; up to the gap over it, the top for the
                    // last; a cell of fewer gaps holds none of it
                    let floor =
                        layer.checked_sub(1).map_or(Some(self.bottom), |under| gaps.get(under).map(|gap| gap.high));
                    floors.push(floor.unwrap_or(self.bottom));
                    tops.push(floor.map_or(self.bottom, |_| gaps.get(layer).map_or(*height, |gap| gap.low)));
                }
                TileLayer { floors, tops }
            })
            .collect();
        TileMaterial::Layered(layers)
    }

    /// A BLOCK OF THE BOX `ask` WHOSE COLUMNS `column` READS: over the middle of every cell the top of its material,
    /// held between the bottom and the top of the box, the bottom where it has none; and the gaps of air under that
    /// top, those of the box alone. The rest of a setup before seen from a side or from under is laid so.
    ///
    /// # Errors
    ///
    /// [`BlockRefusal`] for a box or a cell that lays no grid, as [`BlockLeft::whole`].
    pub fn columned(ask: BlockAsk, column: impl Fn(Point2) -> Column) -> Result<BlockLeft, BlockRefusal> {
        let whole = BlockLeft::whole(ask)?;
        let roof = single(ask.span.max.z);
        let floor = whole.bottom;
        let grid = whole.grid;
        let mut gaps = BTreeMap::new();
        let mut block = whole.laid(|at| {
            let read = column(grid.middle_of(at));
            let top = read.top.map_or(floor, |height| single(height).clamp(floor, roof));
            let under: Vec<Gap> = read
                .gaps
                .into_iter()
                .filter_map(|gap| {
                    Gap::new(Reach { from: f64::from(gap.low.max(floor)), to: f64::from(gap.high.min(top)) })
                })
                .collect();
            if !under.is_empty() {
                gaps.insert(grid.place(at), under);
            }
            top
        });
        block.hollows = Hollows { cells: Arc::new(gaps) };
        Ok(block)
    }

    /// The gaps of air under the top of the cell `at`, low to high: none for a cell no hollow reaches, or off the grid.
    #[must_use]
    pub fn gaps(&self, at: CellAt) -> &[Gap] {
        if self.grid.kept(at).is_none() {
            return &[];
        }
        self.hollows.of(self.grid.place(at))
    }

    /// WHETHER `at`, a point in the axes of the block, STANDS IN A HOLLOW of the cell under it.
    #[must_use]
    pub fn in_hollow(&self, at: Point3) -> bool {
        let Some(cell) = self.grid.cell_under(at.flat()) else { return false };
        let z = single(at.z);
        self.gaps(cell).iter().any(|gap| gap.holds(z))
    }
}
