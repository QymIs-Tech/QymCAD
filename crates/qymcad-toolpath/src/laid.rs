//! The pieces of a way on a grid of boxes. The one job owned here: the place of a way nearest a point, asked only of
//! the pieces about it - an outline laid in thousands of chords is asked from every place of the loops beside it.

use qymcad_curve2::arrange::BoxGrid;
use qymcad_math::{Box2, Length, Point2, tol};

use crate::piece::{Piece, nearest};

/// A way with its pieces on a grid, asked for its places no farther than one distance.
pub(crate) struct WayNear {
    pieces: Vec<Piece>,
    grid: BoxGrid<usize>,
    within: Length,
}

impl WayNear {
    /// The way `pieces`, to be asked `within`.
    pub(crate) fn of(pieces: Vec<Piece>, within: Length) -> WayNear {
        let boxes: Vec<Box2> = pieces.iter().map(|piece| piece.curve().bounds()).collect();
        let grid = BoxGrid::of_boxes(Length::mm(2.0 * within.mm), &boxes);
        WayNear { pieces, grid, within }
    }

    /// Its pieces.
    pub(crate) fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// The place of it nearest `p`, no farther from it than asked.
    pub(crate) fn beside(&self, p: Point2) -> Option<Point2> {
        let about = Box2::of_points([p]).grown(Length::mm(self.within.mm + tol::SAME_POINT.mm));
        let near: Vec<Piece> =
            self.grid.near(about).into_iter().filter_map(|index| self.pieces.get(index)).copied().collect();
        nearest(&near, p).filter(|one| one.distance <= self.within.mm).map(|one| one.place.point)
    }
}
