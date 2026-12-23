//! THE STOCK LEFT COMPARED WITH THE PARTS: where material still stands over them, where it is taken off to the
//! tolerance and where it is cut into them, and how far the worst place of each is off. The one job owned here: that
//! comparison, a cell of the stock at a time.
//!
//! A cell is a height, so a wall is told by the cells about it: a place stands off a part by the way to the nearest
//! place of the part, along the level or down, not by the height over the part right under it - beside the foot of a
//! wall 20 mm high a corner of 1 mm left would read as 20. A distance along the level is told to a cell of the grid.

mod nearest;

use qymcad_math::{Length, Point3};
use qymcad_toolpath::{BlockGrid, BlockLeft, CellAt};

use crate::CamRefusal;
use crate::simulate::GOUGED;
use nearest::{Nearest, PlaceAsk, Side};

/// How a place of the stock stands against the parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Compared {
    /// Material stands over them past the tolerance.
    Left,
    /// It is off them by no more than the tolerance.
    Within,
    /// They are cut into past the tolerance.
    Gouged,
}

/// THE PARTS READY TO BE COMPARED WITH THE STOCK at one tolerance, whatever time of the run it is of.
#[derive(Clone, Debug)]
pub struct PartsCompared {
    /// The lowest the parts stand within the tolerance of a cell.
    lowest: BlockLeft,
    /// The highest they stand there.
    highest: BlockLeft,
    within: Length,
}

impl PartsCompared {
    /// The parts `asked` as the work is to leave them ([`crate::Simulation::asked`]), `within` the tolerance; given up
    /// once `stopped` says so.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Stopped`] for one wanted no more.
    pub fn of(asked: &BlockLeft, within: Length, stopped: &dyn Fn() -> bool) -> Result<PartsCompared, CamRefusal> {
        let wanted = || if stopped() { Err(CamRefusal::Stopped) } else { Ok(()) };
        wanted()?;
        let lowest = asked.drawn_in(within);
        wanted()?;
        Ok(PartsCompared { lowest, highest: asked.drawn_out(within), within })
    }

    /// The tolerance.
    #[must_use]
    pub fn within(&self) -> Length {
        self.within
    }

    /// HOW THE CELL `at` OF THE STOCK `left` STANDS AGAINST THE PARTS; `None` off the grid. The scrap round the parts
    /// is material left as well, as the machine sees it.
    #[must_use]
    pub fn at(&self, left: &BlockLeft, at: CellAt) -> Option<Compared> {
        let height = f64::from(left.height(at)?);
        // a floor is cut at the very height of its face: what is under the least depth told is rounding
        let within = self.within.mm.max(GOUGED);
        Some(if height > f64::from(self.highest.height(at)?) + within {
            Compared::Left
        } else if height < f64::from(self.lowest.height(at)?) - within {
            Compared::Gouged
        } else {
            Compared::Within
        })
    }
}

/// A place of the stock off the parts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OffPart {
    /// The place on the stock, in the axes of the setup.
    pub at: Point3,
    /// How far it is from the parts.
    pub by: Length,
}

/// How high a tab stands at most beside the pieces it holds together, as a share of them: a tab is a part of the
/// thickness, and a step of a roughing is less than half of what stands under it but for the last.
const TAB: f64 = 0.5;

/// THE WORST PLACES of a stock over the parts; `None` where there is none past the rounding of a height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OffParts {
    /// Where the most stands over them: over the parts themselves or hanging on their walls, not in the scrap round
    /// them.
    pub left: Option<OffPart>,
    /// Where they are cut into the deepest.
    pub gouged: Option<OffPart>,
}

/// A stock to be measured against the parts, both on one grid.
#[derive(Clone, Copy)]
pub struct OffAsk<'a> {
    /// The stock.
    pub left: &'a BlockLeft,
    /// The parts as the work is to leave them ([`crate::Simulation::asked`]).
    pub asked: &'a BlockLeft,
    /// Whether whoever asked wants it no more; asked at every row of cells measured.
    pub stopped: &'a dyn Fn() -> bool,
}

/// THE WORST PLACES OF THE STOCK of `ask` against the parts. A cell is measured only while it may be worse than the
/// worst found.
///
/// # Errors
///
/// [`CamRefusal::Stopped`] for one wanted no more.
pub fn off_parts(ask: OffAsk<'_>) -> Result<OffParts, CamRefusal> {
    let OffAsk { left, asked, stopped } = ask;
    let hanging = ask.hanging();
    let mut worst = OffParts::default();
    let (mut over, mut under) = (Nearest::of(asked, Side::Over), Nearest::of(asked, Side::Under));
    for at in left.grid().cells() {
        if at.column == 0 && stopped() {
            return Err(CamRefusal::Stopped);
        }
        let Some(height) = left.height(at).map(f64::from) else { continue };
        let Some(part) = asked.height(at).map(f64::from) else { continue };
        if (height - part).abs() <= GOUGED || !(ask.part_stands(at) || hanging.holds(at)) {
            continue;
        }
        let kept = if height > part { &mut worst.left } else { &mut worst.gouged };
        let surface = if height > part { &mut over } else { &mut under };
        let least = kept.map_or(GOUGED, |kept| kept.by.mm);
        // the part right under it is as near at least
        if (height - part).abs() <= least {
            continue;
        }
        let by = surface.from(PlaceAsk { at, height, least });
        if by > least {
            *kept = Some(OffPart { at: Point3::at(left.grid().middle_of(at), height), by: Length::mm(by) });
        }
    }
    Ok(worst)
}

impl OffAsk<'_> {
    /// Whether a part stands in the cell `at`.
    fn part_stands(&self, at: CellAt) -> bool {
        self.asked.height(at).is_some_and(|height| f64::from(height) > f64::from(self.asked.bottom()) + GOUGED)
    }

    /// Whether the stock stands in the cell `at` beside the parts, in no part.
    fn scrap(&self, at: CellAt) -> bool {
        let stands = self.left.height(at).is_some_and(|h| f64::from(h) > f64::from(self.left.bottom()) + GOUGED);
        stands && !self.part_stands(at)
    }

    /// THE SCRAP THAT HANGS ON THE PARTS: what a cutter left in the corners of a window cut through and on the walls
    /// round a part. A piece of stock beside the parts hangs on them where it touches one and does not reach the edge
    /// of the block: the frame round the parts reaches it, and what is cut loose in a window touches none.
    fn hanging(&self) -> Marked {
        let grid = self.left.grid();
        let mut met = Marked::none(grid);
        let mut hanging = Marked::none(grid);
        for from in grid.cells().filter(|at| self.scrap(*at)) {
            if met.holds(from) {
                continue;
            }
            let piece = self.piece(from, &mut met);
            if piece.held == HeldBy::Part {
                for at in piece.cells {
                    hanging.mark(at);
                }
            }
        }
        hanging
    }

    /// The piece of scrap the cell `from` stands in, its cells marked in `met`.
    fn piece(&self, from: CellAt, met: &mut Marked) -> Piece {
        met.mark(from);
        let mut piece = Piece { cells: vec![from], held: HeldBy::Nothing };
        let mut next = 0;
        while let Some(at) = piece.cells.get(next).copied() {
            next += 1;
            for other in beside(at) {
                let Some(other) = other.filter(|other| self.left.height(*other).is_some()) else {
                    piece.held = HeldBy::Edge;
                    continue;
                };
                if self.part_stands(other) {
                    piece.held = piece.held.max(HeldBy::Part);
                } else if self.scrap(other) && !met.holds(other) && self.one_piece(Touching { at, other }) {
                    met.mark(other);
                    piece.cells.push(other);
                }
            }
        }
        piece
    }

    /// Whether the scrap of two cells side by side is one piece: the lower stands at least half as high as the other. A
    /// tab or a skin left at the bottom holds two pieces together and makes them none.
    fn one_piece(&self, two: Touching) -> bool {
        let bottom = f64::from(self.left.bottom());
        let high = |at: CellAt| self.left.height(at).map_or(0.0, |height| f64::from(height) - bottom);
        let (one, other) = (high(two.at), high(two.other));
        one.min(other) >= TAB * one.max(other)
    }
}

/// Two cells side by side.
#[derive(Clone, Copy)]
struct Touching {
    at: CellAt,
    other: CellAt,
}

/// A piece of scrap.
struct Piece {
    cells: Vec<CellAt>,
    held: HeldBy,
}

/// What a piece of scrap touches, the edge of the block over a part.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum HeldBy {
    /// Neither a part nor the edge.
    Nothing,
    /// A part.
    Part,
    /// The edge of the block.
    Edge,
}

/// The cells that share a side with `at`; none past the first row or column.
fn beside(at: CellAt) -> [Option<CellAt>; 4] {
    let CellAt { column, row } = at;
    [
        column.checked_sub(1).map(|column| CellAt { column, row }),
        row.checked_sub(1).map(|row| CellAt { column, row }),
        Some(CellAt { column: column + 1, row }),
        Some(CellAt { column, row: row + 1 }),
    ]
}

/// Cells of a grid marked.
struct Marked {
    columns: usize,
    cells: Vec<bool>,
}

impl Marked {
    /// No cell of `grid`.
    fn none(grid: BlockGrid) -> Marked {
        Marked { columns: grid.columns(), cells: vec![false; grid.columns() * grid.rows()] }
    }

    /// The cell `at` marked.
    fn mark(&mut self, at: CellAt) {
        if let Some(cell) = self.cells.get_mut(at.row * self.columns + at.column) {
            *cell = true;
        }
    }

    /// Whether the cell `at` is marked.
    fn holds(&self, at: CellAt) -> bool {
        self.cells.get(at.row * self.columns + at.column).copied().unwrap_or(false)
    }
}
