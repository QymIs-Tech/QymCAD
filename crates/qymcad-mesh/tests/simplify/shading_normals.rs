//! The normals a mesh is shaded by on the small meshes the released program held them on: a flat quad, a roof of two
//! faces at 90 deg (sharp at its corners, averaged at its vertices) and a fold of 10 deg (smoothed); a direction
//! packed into four bytes on the axes and the edges of the octants; and a ball laid as a triangle file holds it, every
//! triangle on corners of its own, lit by the surface's own normals: off the sphere's normal by no more than the
//! packing, and one normal at every point of space.
//!
//! The welded cube lit face by face (the mesh half of
//! `qymcad/src/gui/a_mesh_edge_stays_sharp.rs::the_scene_for_the_device_keeps_a_cubes_edges_sharp`) is
//! `tests/measure.rs::normals_follow_the_crease_and_the_kernel`.

use std::collections::HashMap;

use qymcad_math::{Angle, Point3, Unit3, Vec3, pack_direction, unpack_direction};
use qymcad_mesh::{Mesh, Triangle};

use crate::unshared::unshared;

/// The angle between a unit direction and another direction of unit length, deg. The angle is the same both ways,
/// so the two may stand either way round.
fn degrees_apart(one: Unit3, other: Vec3) -> f64 {
    one.get().angle_to(other).to_degrees()
}

/// The mesh of `verts` and the triangles of `corners`.
fn mesh_of(verts: Vec<Point3>, corners: &[[u32; 3]]) -> Mesh {
    Mesh::new(verts, corners.iter().copied().map(Triangle::from).collect()).expect("a mesh")
}

/// A flat face in z = 0 (vertices 0, 1, 2) and a second face over the side from vertex 1 to vertex 2 rising to
/// height `rise` at x = 2 (vertices 3, 4): a fold whose turn is `atan(rise)`.
fn fold(rise: f64) -> Mesh {
    let verts = vec![
        Point3::ORIGIN,
        Point3 { x: 1.0, y: 0.0, z: 0.0 },
        Point3 { x: 1.0, y: 1.0, z: 0.0 },
        Point3 { x: 2.0, y: 0.0, z: rise },
        Point3 { x: 2.0, y: 1.0, z: rise },
    ];
    mesh_of(verts, &[[0, 1, 2], [1, 3, 4], [1, 4, 2]])
}

/// The roof: a face in z = 0 (normal +Z) and an upright face in x = 1 (normal +X) sharing the side from vertex 1 to
/// vertex 2; vertex 0 is on the flat face only, 3 and 4 on the upright one only.
fn roof() -> Mesh {
    let verts = vec![
        Point3::ORIGIN,
        Point3 { x: 1.0, y: 0.0, z: 0.0 },
        Point3 { x: 1.0, y: 1.0, z: 0.0 },
        Point3 { x: 1.0, y: 0.0, z: 1.0 },
        Point3 { x: 1.0, y: 1.0, z: 1.0 },
    ];
    mesh_of(verts, &[[0, 1, 2], [1, 2, 4], [1, 4, 3]])
}

#[test]
fn a_corner_across_a_sharp_edge_keeps_its_face_and_a_shallow_fold_is_smoothed() {
    let crease = Angle::degrees(30.0);
    let sharp = roof().corner_normals(crease, None);
    let flat_at_edge = sharp[1].expect("a corner of the flat face");
    let upright_at_edge = sharp[3].expect("a corner of the upright face");
    assert!(degrees_apart(flat_at_edge, Unit3::Z.get()) < 1e-6, "the flat face's corner at the edge: {flat_at_edge:?}");
    assert!(degrees_apart(upright_at_edge, Unit3::X.get()) < 1e-6, "the upright face's corner: {upright_at_edge:?}");
    let shallow = fold(10.0_f64.to_radians().tan()).corner_normals(crease, None);
    let at_fold = shallow[1].expect("a corner at the fold").get();
    let far = shallow[0].expect("the far corner").get();
    assert!(at_fold.x < -1e-3 && at_fold.z > 0.99, "the flat face's corner at the fold is not smoothed: {at_fold:?}");
    assert!(far.x.abs() < 1e-9, "the far corner of the flat face is smoothed: {far:?}");
}

#[test]
fn a_flat_quad_shares_its_face_normal_and_a_roof_averages_its_shared_vertices() {
    let quad = mesh_of(
        vec![
            Point3::ORIGIN,
            Point3 { x: 1.0, y: 0.0, z: 0.0 },
            Point3 { x: 1.0, y: 1.0, z: 0.0 },
            Point3 { x: 0.0, y: 1.0, z: 0.0 },
        ],
        &[[0, 1, 2], [0, 2, 3]],
    );
    for (k, normal) in quad.vertex_normals().into_iter().enumerate() {
        let normal = normal.expect("a vertex of a face with area");
        assert!(degrees_apart(normal, Unit3::Z.get()) < 1e-6, "vertex {k} of a flat quad: {normal:?}");
    }
    let n = roof().vertex_normals();
    let only_flat = n[0].expect("vertex 0");
    let only_upright = n[3].expect("vertex 3");
    assert!(degrees_apart(only_flat, Unit3::Z.get()) < 1e-6, "vertex 0 is on the flat face only: {only_flat:?}");
    assert!(
        degrees_apart(only_upright, Unit3::X.get()) < 1e-6,
        "vertex 3 is on the upright face only: {only_upright:?}"
    );
    let shared = n[1].expect("vertex 1").get();
    assert!(shared.x > 0.1 && shared.z > 0.1 && shared.y.abs() < 1e-9, "vertex 1 is not averaged: {shared:?}");
}

/// The released oracle: 0.01 deg over a sphere of 200 x 400 directions, the six axes and two edges of the octants;
/// no direction packs to none.
#[test]
fn a_packed_direction_comes_back_within_a_hundredth_of_a_degree() {
    let mut directions: Vec<Vec3> = Vec::new();
    for i in 0..200_u32 {
        for j in 0..400_u32 {
            let down = core::f64::consts::PI * f64::from(i) / 199.0;
            let around = core::f64::consts::TAU * f64::from(j) / 400.0;
            directions.push(Vec3 { x: down.sin() * around.cos(), y: down.sin() * around.sin(), z: down.cos() });
        }
    }
    let edges = [Vec3 { x: 1.0, y: 1.0, z: 0.0 }, Vec3 { x: -1.0, y: 0.0, z: -1.0 }];
    for axis in [Unit3::X, Unit3::Y, Unit3::Z] {
        directions.extend([axis.get(), axis.reversed().get()]);
    }
    directions.extend(edges);
    let mut worst = 0.0_f64;
    let mut none = Vec::new();
    for d in directions {
        let Some(unit) = d.unit() else { continue };
        match unpack_direction(pack_direction(Some(unit))) {
            Some(back) => worst = worst.max(degrees_apart(back, unit.get())),
            None => none.push(d),
        }
    }
    assert!(none.is_empty(), "these directions packed to none: {none:?}");
    assert!(worst <= 0.01, "a packed direction comes back {worst:.4} deg off");
    assert_eq!(unpack_direction(pack_direction(None)), None);
}

/// A cell of a grid of 1e-4 mm: the vertices in one cell are one point of space.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Cell {
    x: i64,
    y: i64,
    z: i64,
}

fn cell_of(p: Point3) -> Cell {
    // a cell of 1e-4 mm: a ball of radius 20 has coordinates under 2e5 cells
    let side = qymcad_value::CellSide::new(1e-4).expect("a cell side");
    let at = |c: f64| qymcad_value::grid_cell(c, side).expect("a coordinate inside the grid");
    Cell { x: at(p.x), y: at(p.y), z: at(p.z) }
}

/// The released oracle on a kernel sphere of radius 20: the normal of the light within 0.2 deg of the sphere's own
/// (0.07 deg measured, 6.43 deg when averaged from the triangles), and the normals at one point of space under 30 deg
/// apart differing by no more than 0.1 deg (12.75 deg across the seam before).
#[test]
fn a_ball_is_lit_by_its_own_normals_with_no_step_at_a_point() {
    let laid = crate::ball(&crate::Ball { radius: 20.0, stacks: 48, slices: 96 });
    let soup = unshared(&laid);
    let own = soup.vertices().iter().map(|p| pack_direction(p.to_vec().unit())).collect();
    let lit = soup.with_normals(own).expect("one normal a vertex");
    let normals = lit.vertex_normals();
    let centre = lit.bounds().centre().expect("a ball has a box");
    let mut off = 0.0_f64;
    let mut at: HashMap<Cell, Vec<Unit3>> = HashMap::new();
    for (p, normal) in lit.vertices().iter().zip(&normals) {
        let normal = normal.expect("every vertex of the ball has a normal");
        let radial = (*p - centre).unit().expect("no vertex at the centre");
        off = off.max(degrees_apart(normal, radial.get()));
        at.entry(cell_of(*p)).or_default().push(normal);
    }
    let mut step = 0.0_f64;
    for here in at.values() {
        for (k, a) in here.iter().enumerate() {
            for b in &here[k + 1..] {
                let apart = degrees_apart(*a, b.get());
                if apart < 30.0 {
                    step = step.max(apart);
                }
            }
        }
    }
    assert!(off <= 0.2, "the light of a ball stands {off:.2} deg off the sphere's own normal");
    assert!(step <= 0.1, "the light of a ball steps by {step:.2} deg at one point");
}
