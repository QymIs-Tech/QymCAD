//! Which boxes may meet, without a look at every pair: a grid that boxes are put on and taken off as they move
//! ([`BoxGrid`]), for a rebuild round a change, and the pairs of a fixed set found on it ([`meeting_boxes`]).

use std::collections::BTreeSet;

use rustc_hash::FxHashMap;
use std::hash::Hash;

use core::f64::consts::{FRAC_PI_2, TAU};

use qymcad_math::{Box2, Length, Point2, Span2};
use qymcad_value::{CellSide, grid_cell};

use crate::contour::default_sag;
use crate::weld::Cell;
use crate::{Curve, Sweep};

/// Two boxes by their places in the list, `first < second`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BoxPair {
    /// The earlier place.
    pub first: usize,
    /// The later place.
    pub second: usize,
}

/// THE PAIRS OF BOXES THAT MEET (share at least a point), in the order of `first` then `second`. Each box is put on a
/// grid of cells the size of a typical box ([`typical_side`]) and tried only against the boxes on its cells and the
/// wide ones, so boxes laid apart cost their own number, not every pair (all pairs of 10 000 lines are 5e7 tests).
/// Swept along X, a box was tried against every box whose X-span it entered: a column of a grid of 2 048 rectangles
/// was 64 boxes long, 1 826 816 tries against 416 for 8. An empty box meets nothing; a box with a coordinate that is
/// not a number meets nothing either.
#[must_use]
pub fn meeting_boxes(boxes: &[Box2]) -> Vec<BoxPair> {
    let mut grid = BoxGrid::new(typical_side(boxes));
    for (index, b) in boxes.iter().enumerate() {
        grid.put(index, *b);
    }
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

/// The side of the cells the boxes `laid` are put on: the middle of their larger sides, so a box covers a few cells;
/// a box past the grid's most cells is offered for every query ([`BoxGrid`]).
pub(super) fn typical_side(laid: &[Box2]) -> Length {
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

/// The most cells a box is put on. A box over more cells is kept apart and offered for every query: a long line across
/// the sketch on a fine grid was millions of cells.
const MOST_CELLS: i64 = 64;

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
}

/// Where a box lies on a grid.
#[derive(Clone, Copy, Debug)]
enum Cover {
    /// An empty box: on no cell, meeting nothing.
    Nothing,
    /// On these cells.
    Cells(CellRect),
    /// Over more than [`MOST_CELLS`] cells, or with a corner that has no cell (not finite, past `tol::MAX_COORD`):
    /// offered for every query.
    Wide,
}

/// Boxes on a grid by a key of the caller, to find the boxes that may meet a box without a look at every one. Cells
/// are found by `qymcad_value::grid_cell` and counted with saturating steps: a box with an infinite or inverted corner
/// is wide, never an overflow. Reported behaviour: a grid over the box of an empty contour, laid out inverted at
/// `f64::MAX`, overflowed its count of cells.
#[derive(Clone, Debug)]
pub struct BoxGrid<K> {
    cell: Length,
    cells: FxHashMap<Cell, Vec<K>>,
    wide: Vec<K>,
}

impl<K: Copy + Eq + Hash + Ord> BoxGrid<K> {
    /// An empty grid of square cells of side `cell`. A cell that is not a finite size above zero makes every box
    /// wide: the grid then offers every key for every query, slow but never wrong.
    #[must_use]
    pub fn new(cell: Length) -> BoxGrid<K> {
        BoxGrid { cell, cells: FxHashMap::default(), wide: Vec::new() }
    }

    /// Puts `key` on the cells of `b`. An empty box is put nowhere.
    pub fn put(&mut self, key: K, b: Box2) {
        match self.cover(b) {
            Cover::Nothing => {}
            Cover::Cells(rect) => {
                for cell in rect.cells() {
                    self.cells.entry(cell).or_default().push(key);
                }
            }
            Cover::Wide => self.wide.push(key),
        }
    }

    /// Takes `key` off the cells of `b`, the box it was put with.
    pub fn take(&mut self, key: K, b: Box2) {
        match self.cover(b) {
            Cover::Nothing => {}
            Cover::Cells(rect) => {
                for cell in rect.cells() {
                    if let Some(list) = self.cells.get_mut(&cell) {
                        list.retain(|k| *k != key);
                    }
                }
            }
            Cover::Wide => self.wide.retain(|k| *k != key),
        }
    }

    /// The keys whose boxes may meet `b`, each once, in order: those on its cells and the wide ones; every key for a
    /// wide `b`; none for an empty one.
    #[must_use]
    pub fn near(&self, b: Box2) -> Vec<K> {
        let found: BTreeSet<K> = match self.cover(b) {
            Cover::Nothing => BTreeSet::new(),
            Cover::Cells(rect) => {
                rect.cells().filter_map(|cell| self.cells.get(&cell)).flatten().chain(&self.wide).copied().collect()
            }
            Cover::Wide => self.cells.values().flatten().chain(&self.wide).copied().collect(),
        };
        found.into_iter().collect()
    }

    /// Where `b` lies on the grid.
    fn cover(&self, b: Box2) -> Cover {
        match b {
            Box2::Empty => Cover::Nothing,
            Box2::Spanned(span) => cells_of(span, self.cell).map_or(Cover::Wide, Cover::Cells),
        }
    }
}

/// The cells of side `cell` the span covers; `None` when a corner has no cell, the span is inverted, or it covers
/// more than [`MOST_CELLS`].
fn cells_of(span: Span2, cell: Length) -> Option<CellRect> {
    let side = CellSide::new(cell.mm)?;
    let low = Cell { column: grid_cell(span.min.x, side)?, row: grid_cell(span.min.y, side)? };
    let high = Cell { column: grid_cell(span.max.x, side)?, row: grid_cell(span.max.y, side)? };
    if low.column > high.column || low.row > high.row {
        return None;
    }
    let across = high.column.saturating_sub(low.column).saturating_add(1);
    let up = high.row.saturating_sub(low.row).saturating_add(1);
    (across.saturating_mul(up) <= MOST_CELLS).then_some(CellRect { low, high })
}

/// THE BOX OF A CURVE: exact for a segment and an arc of a circle (its ends and the points of the circle on the axes
/// that it runs through), the box of its laid points for an ellipse and a spline (within the sag of the exact box). Laid
/// for every curve and every piece of a walk, the points were 60 % of the regions of a sketch of eleven lines and
/// circles (65 of 119 us of the cut, 220 of 306 us of the walk in a release build).
pub(crate) fn curve_box(curve: &Curve) -> Box2 {
    match curve {
        Curve::Line(s) => Box2::of_points([s.from, s.to]),
        Curve::Round(arc) => {
            let at = |angle: f64| Point2 {
                x: arc.centre.x + arc.radius * angle.cos(),
                y: arc.centre.y + arc.radius * angle.sin(),
            };
            let (from, span) = match arc.sweep {
                Sweep::Whole => (0.0, TAU),
                Sweep::Part(sweep) => {
                    let (start, sweep) = (arc.start.to_radians(), sweep.to_radians());
                    if sweep >= 0.0 { (start, sweep) } else { (start + sweep, -sweep) }
                }
            };
            let axes = (0..4).map(|k| f64::from(k) * FRAC_PI_2).filter(|q| (q - from).rem_euclid(TAU) <= span);
            Box2::of_points([at(from), at(from + span)].into_iter().chain(axes.map(at)))
        }
        Curve::Oval(_) | Curve::Spline(_) => Box2::of_points(curve.polyline(default_sag(curve))),
    }
}
