//! THE MESH FILES ARE WRITTEN BYTE FOR BYTE AS THE RELEASED PROGRAM WROTE THEM. `data/released` holds what the released
//! writers made of these meshes: flat - four bodies, the third empty, each where it stands, as every format of one
//! level takes them; the released glTF and 3MF exports always wrote the tree - and as a tree - an assembly under a name the XML must escape, a part in a colour with two faces
//! in another, a part of no colour with one face coloured, a placed subassembly holding a part and a second placement
//! of the first part. Each format of the table writes the same bytes.

use std::f64::consts::TAU;

use qymcad_io::{FileUnit, FileUnitSeen, FormatId, MeshNode, MeshPiece, MeshTree, NodeContent, TreeIndex, write_mesh};
use qymcad_math::{Placement, PlacementRows, Point3, Rgb};
use qymcad_mesh::{Mesh, Triangle, VertexIndex};
use qymcad_phrase::{Key, MessageKey};

/// A mesh of these points and triangles.
fn mesh(points: &[[f64; 3]], triangles: &[[u32; 3]]) -> Mesh {
    let verts = points.iter().map(|&[x, y, z]| Point3 { x, y, z }).collect();
    let tris = triangles.iter().map(|t| Triangle { corners: t.map(VertexIndex::new) }).collect();
    Mesh::new(verts, tris).expect("a mesh")
}

/// A band of eight sides round the Z axis, R12.345 and 3.3 high: points on the X axis stand at y = 0.
fn band() -> Mesh {
    let mut points = Vec::new();
    for z in [0.0, 3.3] {
        for k in 0..8u32 {
            let a = f64::from(k) * TAU / 8.0;
            points.push([12.345 * a.cos(), 12.345 * a.sin(), z]);
        }
    }
    let mut triangles = Vec::new();
    for k in 0..8u32 {
        let next = (k + 1) % 8;
        triangles.push([k, next, next + 8]);
        triangles.push([k, next + 8, k + 8]);
    }
    mesh(&points, &triangles)
}

/// A plate of 5.5 x 7.25 x 0.1 from the origin: its least y is 0.
fn plate() -> Mesh {
    let (x, y, z) = (5.5, 7.25, 0.1);
    mesh(
        &[
            [0.0, 0.0, 0.0],
            [x, 0.0, 0.0],
            [x, y, 0.0],
            [0.0, y, 0.0],
            [0.0, 0.0, z],
            [x, 0.0, z],
            [x, y, z],
            [0.0, y, z],
        ],
        &[
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [1, 2, 6],
            [1, 6, 5],
            [2, 3, 7],
            [2, 7, 6],
            [3, 0, 4],
            [3, 4, 7],
        ],
    )
}

/// A tetrahedron of numbers with no short decimal form.
fn pin() -> Mesh {
    mesh(
        &[[1.0 / 3.0, 1e-7, -2500.0], [0.1, 0.2, 0.3], [-0.0, 4.0, 1.0], [2.0, -0.5, 1e-3 / 3.0]],
        &[[0, 1, 2], [0, 3, 1], [1, 3, 2], [0, 2, 3]],
    )
}

/// The released bytes of `name`.
fn released(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/data/released/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The bytes a writer gave and those the released program wrote.
#[derive(Clone, Copy)]
struct Both<'a> {
    /// Ours.
    ours: &'a [u8],
    /// The released program's.
    released: &'a [u8],
}

/// Where the first byte of the two differs, and the text around it.
fn first_difference(both: Both<'_>) -> Option<String> {
    let Both { ours, released } = both;
    if ours == released {
        return None;
    }
    let at = ours.iter().zip(released).position(|(a, b)| a != b).unwrap_or(ours.len().min(released.len()));
    let around = |b: &[u8]| {
        String::from_utf8_lossy(b.get(at.saturating_sub(40)..(at + 40).min(b.len())).unwrap_or(&[])).into_owned()
    };
    Some(format!(
        "{} bytes against {}, first apart at {at}: ours {:?}, released {:?}",
        ours.len(),
        released.len(),
        around(ours),
        around(released)
    ))
}

/// A format and the name of its released file.
struct Written {
    /// The format.
    format: FormatId,
    /// The file.
    file: &'static str,
}

/// A piece at the top of a tree under `name`, in no colour.
fn top(name: &str, mesh: Mesh) -> MeshNode {
    MeshNode {
        name: Some(name.to_owned()),
        parent: None,
        place: Placement::IDENTITY,
        content: NodeContent::Piece(MeshPiece { mesh, colour: None, triangle_colours: Vec::new() }),
    }
}

/// FOUR BODIES AT THE TOP OF A TREE, under the names the released flat export gave them (`body_1` to `body_4`, the
/// third empty), are written by every format of one level as the bytes the released program wrote.
#[test]
fn bodies_at_the_top_are_written_as_the_bytes_the_released_program_wrote() {
    let mut wrong = Vec::new();
    for Written { format, file } in [
        Written { format: FormatId::Stl, file: "flat.stl" },
        Written { format: FormatId::Obj, file: "flat.obj" },
        Written { format: FormatId::Ply, file: "flat.ply" },
        Written { format: FormatId::Amf, file: "flat.amf" },
    ] {
        let bodies = [band(), plate(), mesh(&[], &[]), pin()];
        let nodes =
            bodies.into_iter().enumerate().map(|(place, mesh)| top(&format!("body_{}", place + 1), mesh)).collect();
        let written =
            MeshTree::new(nodes, FileUnitSeen::Stated(FileUnit::Millimetre)).and_then(|t| write_mesh(&t, format));
        match written {
            Ok(bytes) => wrong.extend(
                first_difference(Both { ours: &bytes, released: &released(file) }).map(|d| format!("{file}: {d}")),
            ),
            Err(refusal) => wrong.push(format!("{file}: refused {refusal:?}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A placement of the twelve numbers, row-major.
fn placed(values: [f64; 12]) -> Placement {
    Placement::from_rows(PlacementRows { values })
}

/// The tree: an assembly, a red plate with two green faces, a band of no colour with one green face, a subassembly
/// turned 30 deg about X holding a green pin and the plate again.
fn tree() -> MeshTree {
    let red = Rgb { r: 200, g: 30, b: 40 };
    let green = Rgb { r: 26, g: 204, b: 26 };
    let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let mut plate_colours = vec![Some(red); 12];
    plate_colours[2] = Some(green);
    plate_colours[3] = Some(green);
    let mut band_colours = vec![None; 16];
    band_colours[0] = Some(green);
    let node = |name: &str, parent: Option<usize>, place: Placement, content: NodeContent| MeshNode {
        name: Some(name.to_owned()),
        parent: parent.map(|place| TreeIndex { place }),
        place,
        content,
    };
    let nodes = vec![
        node("Asm & <co>", None, Placement::IDENTITY, NodeContent::Group),
        node(
            "Plate",
            Some(0),
            placed([0.0, -1.0, 0.0, 10.0, 1.0, 0.0, 0.0, -5.0, 0.0, 0.0, 1.0, 2.5]),
            NodeContent::Piece(MeshPiece { mesh: plate(), colour: Some(red), triangle_colours: plate_colours }),
        ),
        node(
            "Ring",
            Some(0),
            placed([1.0, 0.0, 0.0, 0.1, 0.0, 1.0, 0.0, 0.2, 0.0, 0.0, 1.0, -0.3]),
            NodeContent::Piece(MeshPiece { mesh: band(), colour: None, triangle_colours: band_colours }),
        ),
        node("Sub", Some(0), placed([1.0, 0.0, 0.0, 0.0, 0.0, c, -s, 1.0, 0.0, s, c, 2.0]), NodeContent::Group),
        node(
            "Pin",
            Some(3),
            Placement::IDENTITY,
            NodeContent::Piece(MeshPiece {
                mesh: pin(),
                colour: Some(Rgb { r: 10, g: 200, b: 30 }),
                triangle_colours: Vec::new(),
            }),
        ),
        node(
            "Plate",
            Some(3),
            placed([1.0, 0.0, 0.0, 7.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0]),
            NodeContent::Repeat { of: TreeIndex { place: 1 } },
        ),
    ];
    MeshTree::new(nodes, FileUnitSeen::NotStated).expect("a tree")
}

#[test]
fn a_tree_is_written_as_the_bytes_the_released_program_wrote() {
    let mut wrong = Vec::new();
    for Written { format, file } in
        [Written { format: FormatId::Glb, file: "tree.glb" }, Written { format: FormatId::ThreeMf, file: "tree.3mf" }]
    {
        match write_mesh(&tree(), format) {
            Ok(bytes) => wrong.extend(
                first_difference(Both { ours: &bytes, released: &released(file) }).map(|d| format!("{file}: {d}")),
            ),
            Err(refusal) => wrong.push(format!("{file}: refused {refusal:?}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A format and the key of the released catalogue it was refused in.
struct Words {
    /// The format.
    format: FormatId,
    /// The key.
    said: &'static str,
}

#[test]
fn nothing_to_write_is_said_in_the_released_words_of_each_format() {
    let mut wrong = Vec::new();
    for Words { format, said } in [
        Words { format: FormatId::Stl, said: "io-stl-no-triangles" },
        Words { format: FormatId::Obj, said: "io-obj-no-triangles" },
        Words { format: FormatId::Ply, said: "io-ply-no-triangles" },
        Words { format: FormatId::Glb, said: "io-gltf-no-triangles" },
        Words { format: FormatId::ThreeMf, said: "io-3mf-no-triangles" },
        Words { format: FormatId::Amf, said: "io-amf-no-triangles" },
    ] {
        let empty = vec![top("a", mesh(&[], &[])), top("b", mesh(&[], &[]))];
        let written =
            MeshTree::new(empty, FileUnitSeen::Stated(FileUnit::Millimetre)).and_then(|t| write_mesh(&t, format));
        match written {
            Ok(bytes) => wrong.push(format!("{format:?}: wrote {} bytes of nothing", bytes.len())),
            Err(refusal) => {
                let words = refusal.released_write_words(format);
                if words.key != MessageKey::Builtin(Key::new(said)) {
                    wrong.push(format!("{format:?}: said {:?}, released {said}", words.key));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
