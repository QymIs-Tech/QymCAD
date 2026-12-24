//! The edges of a contour on a grid of boxes, for how far a place stands from it. The one job owned here: the nearest
//! edge found without going through all of them - a wall read off a mesh has 10 000 edges and is asked of thousands of
//! places.

use qymcad_math::{Box2, Length, Point2, tol, work};

use crate::TaggedEdge;
use crate::arrange::{BoxGrid, typical_side};

/// The fewest edges a grid is built for: under it going through them all costs no more than the grid.
const FEW: usize = 64;

/// The edges of a contour ready to be asked how far a place stands from them.
pub(crate) struct EdgesNear {
    /// `None` for so few edges that all are gone through.
    grid: Option<BoxGrid<usize>>,
    /// The box of them all.
    around: Box2,
    /// How far is looked first: the side of a typical edge.
    step: Length,
}

impl EdgesNear {
    /// The edges of one contour.
    pub(crate) fn of<T: Copy>(edges: &[TaggedEdge<T>]) -> EdgesNear {
        // boxes no curve leaves by a hair: of the box of a spline or an ellipse read off its own points one does
        let boxes: Vec<Box2> = edges.iter().map(|tagged| tagged.curve.held_in()).collect();
        let around = boxes.iter().fold(Box2::Empty, |all, one| all.union(*one));
        let step = typical_side(&boxes);
        let grid = (edges.len() >= FEW).then(|| BoxGrid::of_boxes(step, &boxes));
        EdgesNear { grid, around, step }
    }

    /// How far `p` stands from the nearest of `edges`, those this was built of: the edges about it are measured, then
    /// those within the distance found, among which the nearest is. `None` for no edge.
    pub(crate) fn distance<T: Copy>(&self, edges: &[TaggedEdge<T>], p: Point2) -> Option<f64> {
        let Some(grid) = &self.grid else { return least(edges.iter(), p) };
        let mut reach = self.around.distance(p) + self.step.mm;
        while reach.is_finite() {
            let about = Box2::of_points([p]).grown(Length::mm(reach + tol::WELD.mm));
            match least(grid.near(about).into_iter().filter_map(|at| edges.get(at)), p) {
                Some(found) if found <= reach => return Some(found),
                Some(found) => reach = found,
                None => reach *= 2.0,
            }
        }
        least(edges.iter(), p)
    }
}

/// The least distance of `p` from `edges`, those measured counted as [`work::WorkKind::EdgeMeasured`].
fn least<'a, T: Copy + 'a>(edges: impl Iterator<Item = &'a TaggedEdge<T>>, p: Point2) -> Option<f64> {
    let mut measured = 0;
    let off = edges.inspect(|_| measured += 1).map(|tagged| tagged.curve.nearest(p).point.distance(p));
    let least = off.reduce(f64::min);
    work::did(work::WorkKind::EdgeMeasured, measured);
    least
}
