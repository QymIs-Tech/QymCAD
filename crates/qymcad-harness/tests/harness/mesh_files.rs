//! The files of meshes the checks bring in: a cube, whole or without some of its walls, squares in colours, and any
//! triangles as a binary STL file.

use std::fmt::Write as _;

/// A cube of `side` from the origin as an ASCII STL file: twelve triangles, each wound counter-clockwise seen from
/// outside; every corner shared by three faces once the reader welds it.
pub(crate) fn cube_stl(side: f64) -> String {
    walls_stl(side, 6)
}

/// The first `walls` of the six squares of a cube of `side` as an ASCII STL file: the bottom, the top, then the four
/// upright ones; fewer than six leave the cube open.
pub(crate) fn walls_stl(side: f64, walls: usize) -> String {
    let corner = |x: f64, y: f64, z: f64| [x * side, y * side, z * side];
    let quads = [
        [corner(0.0, 0.0, 0.0), corner(0.0, 1.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 0.0, 0.0)],
        [corner(0.0, 0.0, 1.0), corner(1.0, 0.0, 1.0), corner(1.0, 1.0, 1.0), corner(0.0, 1.0, 1.0)],
        [corner(0.0, 0.0, 0.0), corner(1.0, 0.0, 0.0), corner(1.0, 0.0, 1.0), corner(0.0, 0.0, 1.0)],
        [corner(0.0, 1.0, 0.0), corner(0.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), corner(1.0, 1.0, 0.0)],
        [corner(0.0, 0.0, 0.0), corner(0.0, 0.0, 1.0), corner(0.0, 1.0, 1.0), corner(0.0, 1.0, 0.0)],
        [corner(1.0, 0.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 1.0, 1.0), corner(1.0, 0.0, 1.0)],
    ];
    let mut lines = vec!["solid cube".to_owned()];
    for [a, b, c, d] in quads.into_iter().take(walls) {
        for triangle in [[a, b, c], [a, c, d]] {
            lines.push("facet normal 0 0 0\nouter loop".to_owned());
            lines.extend(triangle.iter().map(|[x, y, z]| format!("vertex {x} {y} {z}")));
            lines.push("endloop\nendfacet".to_owned());
        }
    }
    lines.push("endsolid cube".to_owned());
    lines.join("\n") + "\n"
}

/// Three squares of 10 facing up in a row as an ASCII PLY whose faces carry colours: the first green, the other two
/// red, the colour before the corners as a print head's file writes it.
pub(crate) fn squares_ply() -> String {
    let mut text = String::from(
        "ply\nformat ascii 1.0\nelement vertex 8\nproperty float x\nproperty float y\nproperty float z\nelement face \
         3\nproperty uchar red\nproperty uchar green\nproperty uchar blue\nproperty uchar alpha\nproperty list uchar \
         int vertex_indices\nend_header\n",
    );
    for j in 0..2 {
        for i in 0..4 {
            let _written = writeln!(text, "{} {} 0", 10 * i, 10 * j);
        }
    }
    text.push_str("26 204 26 255 4 0 1 5 4\n204 26 26 255 4 1 2 6 5\n204 26 26 255 4 2 3 7 6\n");
    text
}

/// A triangle by its corners, as the numbers of a mesh file.
pub(crate) type Corners = [[f32; 3]; 3];

/// The triangles `triangles` as a binary STL file.
pub(crate) fn binary_stl(triangles: &[Corners]) -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes.extend(u32::try_from(triangles.len()).expect("a count of triangles").to_le_bytes());
    for corners in triangles {
        bytes.extend([0u8; 12]);
        bytes.extend(corners.iter().flatten().flat_map(|value| value.to_le_bytes()));
        bytes.extend([0u8, 0]);
    }
    bytes
}
