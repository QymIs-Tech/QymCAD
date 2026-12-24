//! THE TRIANGLES A PIECE IS DRAWN BY WHERE IT IS SMALL ON THE SCREEN. The one job owned here: of the vertices a piece
//! has on the card, one stands for all those of one cell of a grid over its box, and a triangle whose corners fall into
//! less than three cells is left out. No vertex is added or moved, so a corner keeps its row of looks and its normal,
//! and the coarse triangles cost the card their indices alone.
//!
//! [`qymcad_mesh::Mesh::simplified`] makes another job: a lighter mesh, its error held in millimetres, its corners
//! moved and its normals dropped, by a queue of collapses a hundred times dearer.

use std::collections::HashMap;

use qymcad_math::Length;
use qymcad_value::{CellSide, grid_cell};

use crate::{GpuPoint, GpuVertex};

/// How many cells the longest side of the box of a piece is cut into.
const CELLS: u16 = 32;

/// A piece of fewer indices is drawn whole at any size: a thousand triangles are a draw of the least size.
const LEAST_INDICES: usize = 3_000;

/// A cell of the grid.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Cell {
    x: i64,
    y: i64,
    z: i64,
}

/// The grid over the box of a piece.
struct Cells {
    least: GpuPoint,
    side: CellSide,
}

impl Cells {
    /// The grid over `vertices`; none where they are none, or all in one point.
    fn over(vertices: &[GpuVertex]) -> Option<Cells> {
        let first = vertices.first()?.at;
        let mut least = first;
        let mut most = first;
        for GpuVertex { at, .. } in vertices {
            least = GpuPoint { x: least.x.min(at.x), y: least.y.min(at.y), z: least.z.min(at.z) };
            most = GpuPoint { x: most.x.max(at.x), y: most.y.max(at.y), z: most.z.max(at.z) };
        }
        let longest = (most.x - least.x).max(most.y - least.y).max(most.z - least.z);
        Some(Cells { least, side: CellSide::new(f64::from(longest / f32::from(CELLS)))? })
    }

    /// The cell `at` falls into.
    fn of(&self, at: GpuPoint) -> Option<Cell> {
        let along = |value: f32, least: f32| grid_cell(f64::from(value - least), self.side);
        Some(Cell { x: along(at.x, self.least.x)?, y: along(at.y, self.least.y)?, z: along(at.z, self.least.z)? })
    }
}

/// THE COARSE TRIANGLES of the piece of `vertices` and `indices`, as indices into the same vertices; none where the
/// piece is light, or where they would not be half as few.
pub(crate) fn coarse_of(vertices: &[GpuVertex], indices: &[u32]) -> Vec<u32> {
    if indices.len() < LEAST_INDICES {
        return Vec::new();
    }
    let Some(cells) = Cells::over(vertices) else { return Vec::new() };
    let mut stands: HashMap<Cell, u32> = HashMap::new();
    let mut stand_of: Vec<u32> = Vec::with_capacity(vertices.len());
    for (own, vertex) in (0_u32..).zip(vertices) {
        // a vertex no cell is told of stands for itself
        stand_of.push(cells.of(vertex.at).map_or(own, |cell| *stands.entry(cell).or_insert(own)));
    }
    let stand = |index: &u32| usize::try_from(*index).ok().and_then(|at| stand_of.get(at)).copied();
    let mut coarse = Vec::new();
    for [a, b, c] in indices.as_chunks::<3>().0 {
        let (Some(a), Some(b), Some(c)) = (stand(a), stand(b), stand(c)) else { continue };
        if a != b && b != c && c != a {
            coarse.extend([a, b, c]);
        }
        if coarse.len() * 2 > indices.len() {
            return Vec::new();
        }
    }
    coarse
}

/// HOW FAR A CORNER OF A COARSE TRIANGLE MAY STAND FROM WHERE IT STOOD in a piece whose box is `longest` along its
/// longest side: across a cell from corner to corner.
#[must_use]
pub fn coarse_within(longest: Length) -> Length {
    Length::mm(longest.mm / f64::from(CELLS) * 3.0_f64.sqrt())
}
