//! A PART OF ANY TOP as a closed mesh: what the probes of a cut over a surface are run over.

use qymcad_math::Point3;
use qymcad_mesh::{Mesh, Triangle, VertexIndex};
use qymcad_value::real;

/// How many heights stand along a side of a part.
pub(crate) const HEIGHTS: usize = 6;
/// A side of a part, mm.
pub(crate) const SIDE: f64 = 20.0;
/// A part 20 x 20 mm: `heights` over a grid, its walls and its foot.
pub(crate) fn heights_solid(heights: &[f64]) -> Mesh {
    let at = |k: usize| SIDE * real(k) / real(HEIGHTS - 1);
    let mut verts = Vec::new();
    for foot in [false, true] {
        for (place, height) in heights.iter().enumerate() {
            let z = if foot { 0.0 } else { *height };
            verts.push(Point3 { x: at(place % HEIGHTS), y: at(place / HEIGHTS), z });
        }
    }
    let count = HEIGHTS * HEIGHTS;
    let mut faces = Vec::new();
    let mut quad = |corners: [usize; 4]| {
        let [a, b, c, d] = corners.map(|corner| VertexIndex::new(qymcad_value::count32(corner)));
        faces.extend([Triangle { corners: [a, b, c] }, Triangle { corners: [a, c, d] }]);
    };
    for y in 0..HEIGHTS - 1 {
        for x in 0..HEIGHTS - 1 {
            let k = y * HEIGHTS + x;
            quad([k, k + 1, k + HEIGHTS + 1, k + HEIGHTS]);
            quad([count + k, count + k + HEIGHTS, count + k + HEIGHTS + 1, count + k + 1]);
        }
    }
    let last = HEIGHTS * (HEIGHTS - 1);
    for k in 0..HEIGHTS - 1 {
        for [from, to] in [[k, k + 1], [last + k + 1, last + k]] {
            quad([count + from, count + to, to, from]);
        }
        for [from, to] in [[(k + 1) * HEIGHTS, k * HEIGHTS], [k * HEIGHTS + HEIGHTS - 1, (k + 2) * HEIGHTS - 1]] {
            quad([count + from, count + to, to, from]);
        }
    }
    Mesh::new(verts, faces).expect("a mesh")
}
