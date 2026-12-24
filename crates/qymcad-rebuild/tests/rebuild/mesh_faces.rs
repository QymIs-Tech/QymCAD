//! A MESH GIVEN ITS FACES IS DRAWN WITH THEM: each under a name with its kind and its axis, the edges between flat
//! faces lines however many corners stand on them, the rims of a hole circles of its radius; the same mesh cut by angle
//! says no kind and draws no circle.

use qymcad_kernel_port::{NodeKey, SurfaceKind};
use qymcad_mesh::{EdgeShape, Mesh, Triangle, TriangleIndex, VertexIndex, Weld, weld_distance};
use qymcad_rebuild::{GivenFace, drawn_faces, drawn_mesh};

use crate::pocketed::{HEIGHT, Laid, RADIUS, Wall, block, laid};

/// The faces the block was cut from, in the numbers of the triangles of `laid`.
fn given(laid: &Laid) -> Vec<GivenFace> {
    let numbered = |face: usize| -> Vec<TriangleIndex> {
        let held = laid.face_of.iter().enumerate().filter(|(_, of)| **of == face);
        held.map(|(place, _)| TriangleIndex::new(u32::try_from(place).expect("a small number"))).collect()
    };
    let faces = block().into_iter().enumerate();
    faces
        .map(|(face, cut)| match cut.wall {
            Wall::Flat => GivenFace { triangles: numbered(face), kind: Some(SurfaceKind::Plane), axis: None },
            Wall::Round(axis) => {
                GivenFace { triangles: numbered(face), kind: Some(SurfaceKind::Cylinder), axis: Some(axis) }
            }
        })
        .collect()
}

#[test]
fn a_block_given_its_faces_is_drawn_with_their_kinds_its_edges_lines_and_circles() {
    for step in [1, 101] {
        let laid = laid(step);
        let faces = given(&laid);
        let drawn = drawn_faces(laid.mesh, NodeKey::from_bits(7), faces.clone()).expect("the faces lie in the mesh");
        assert_eq!(drawn.built.faces().len(), faces.len(), "step {step}");
        for (named, face) in drawn.built.faces().iter().zip(&faces) {
            assert_eq!(named.face.triangles(), face.triangles, "step {step}: a face holds other triangles");
            assert_eq!(drawn.faces.surface(named.name), face.kind, "step {step}: the kind of a face");
            assert_eq!(drawn.faces.axis(named.name), face.axis, "step {step}: the axis of a face");
        }
        let mut straight = 0;
        let mut levels = Vec::new();
        for edge in drawn.built.edges() {
            match edge.shape {
                EdgeShape::Straight => straight += 1,
                EdgeShape::Circular(circle) => {
                    assert!((circle.radius.mm - RADIUS).abs() < 1e-9, "step {step}: {circle:?}");
                    assert!(edge.start.distance(edge.end) < 1e-9, "step {step}: the rim of the hole does not close");
                    levels.push(circle.centre.z);
                }
                EdgeShape::Other => panic!("step {step}: an edge neither a line nor a circle: {edge:?}"),
            }
        }
        levels.sort_by(f64::total_cmp);
        assert_eq!(straight, 24, "step {step}: the edges of the block and of the pocket");
        assert_eq!(levels.len(), 2, "step {step}: the rims of the hole");
        assert!(levels[0].abs() < 1e-9 && (levels[1] - HEIGHT).abs() < 1e-9, "step {step}: {levels:?}");
        assert_eq!(drawn.lines.len(), 26, "step {step}: a line to every edge");
    }
}

/// The mesh with the corners standing at one place made one, as the reader of a file hands it over.
fn joined(mesh: &Mesh) -> Mesh {
    let mut weld = Weld::new(weld_distance(mesh.bounds()));
    let node: Vec<VertexIndex> = mesh
        .vertices()
        .iter()
        .map(|point| VertexIndex::new(u32::try_from(weld.node(*point)).expect("a small number")))
        .collect();
    let of = |corner: VertexIndex| node[usize::try_from(corner.get()).expect("a small number")];
    let triangles = mesh.triangles().iter().map(|t| Triangle { corners: t.corners.map(of) }).collect();
    Mesh::new(weld.into_points(), triangles).expect("the corners joined")
}

#[test]
fn the_same_block_cut_by_angle_falls_into_strips_of_no_kind_and_draws_no_circle() {
    let drawn = drawn_mesh(joined(&laid(1).mesh), NodeKey::from_bits(7)).expect("a mesh");
    let faces = drawn.built.faces().len();
    assert!(faces > block().len(), "GUARD: the wall of the hole is one face: {faces} faces");
    assert!(drawn.faces.surfaces().is_empty() && drawn.faces.axes().is_empty(), "{:?}", drawn.faces);
    assert!(!drawn.built.edges().iter().any(|edge| matches!(edge.shape, EdgeShape::Circular(_))));
}
