//! Points that coincide within a distance, made one: THE one weld of points in space, used by the section cap, the
//! face outline, the simplification and the preparation of a mesh for recognition. A grid of cells as wide as the weld distance finds the neighbours of a point in
//! the 27 cells around it, so welding `n` points costs `n` lookups, not `n^2` comparisons.

use rustc_hash::FxHashMap;

use qymcad_math::{Box3, Point3, Relative, tol};
use qymcad_value::{CellSide, grid_cell};

/// The weld distance of a mesh as a share of its size. A mesh read from a triangle file carries every corner once
/// per triangle, and an exporter's corners on the two sides of a seam differ in their last digits: welded bit for
/// bit, a smooth handle kept 200 sides with no second triangle. A millionth of the size joins them and stays far
/// under any gap a model means.
const WELD_SHARE: Relative = Relative::of(1e-6);

/// The weld distance of a mesh of box `bounds`: a millionth of its diagonal, never under [`tol::SAME_POINT`].
/// The floor keeps the grid index of any coordinate within [`tol::MAX_COORD`] under 2^53 (1e7 / 1e-7 = 1e14), so
/// [`grid_cell`] always answers for the points of a mesh.
#[must_use]
pub fn weld_distance(bounds: Box3) -> f64 {
    (bounds.diagonal() * WELD_SHARE.share).max(tol::SAME_POINT.mm)
}

/// A cell of the weld grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Cell {
    x: i64,
    y: i64,
    z: i64,
}

/// Points welded as they come: each new point is one of the points already taken when it lies within the distance of
/// it, or a new one.
pub struct Weld {
    distance: f64,
    grid: FxHashMap<Cell, Vec<usize>>,
    points: Vec<Point3>,
}

impl Weld {
    /// An empty weld joining points closer than `distance`.
    #[must_use]
    pub fn new(distance: f64) -> Weld {
        Weld { distance, grid: FxHashMap::default(), points: Vec::new() }
    }

    /// The node of `p`: the place of the first point taken within the distance of it, or of `p` itself, taken now.
    ///
    /// A point the grid has no cell for (not finite, or farther than [`tol::MAX_COORD`]) is taken as a node of its
    /// own, joined to nothing; the points of a mesh always have a cell (see [`weld_distance`]).
    pub fn node(&mut self, p: Point3) -> usize {
        let Some(cell) = self.cell_of(p) else {
            self.points.push(p);
            return self.points.len() - 1;
        };
        if let Some(found) = self.near(cell, p) {
            return found;
        }
        self.points.push(p);
        let node = self.points.len() - 1;
        self.grid.entry(cell).or_default().push(node);
        node
    }

    /// The positions of the nodes, by node.
    #[must_use]
    pub fn points(&self) -> &[Point3] {
        &self.points
    }

    /// The positions of the nodes, taken.
    #[must_use]
    pub fn into_points(self) -> Vec<Point3> {
        self.points
    }

    fn cell_of(&self, p: Point3) -> Option<Cell> {
        let side = CellSide::new(self.distance)?;
        Some(Cell { x: grid_cell(p.x, side)?, y: grid_cell(p.y, side)?, z: grid_cell(p.z, side)? })
    }

    fn near(&self, cell: Cell, p: Point3) -> Option<usize> {
        const STEPS: [i64; 3] = [-1, 0, 1];
        for dx in STEPS {
            for dy in STEPS {
                for dz in STEPS {
                    let key = Cell {
                        x: cell.x.saturating_add(dx),
                        y: cell.y.saturating_add(dy),
                        z: cell.z.saturating_add(dz),
                    };
                    let found = self
                        .grid
                        .get(&key)
                        .and_then(|nodes| nodes.iter().copied().find(|&n| self.points[n].distance(p) <= self.distance));
                    if found.is_some() {
                        return found;
                    }
                }
            }
        }
        None
    }
}
