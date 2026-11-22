//! A CORNER OF THREE ROUNDINGS IS A BALL: the three edges meeting at a corner of a block of 20 rounded R3 in one ask
//! meet in one face of a sphere of 3 about (3, 3, 3), not in a sharp point.

use qymcad_kernel_port::{EdgeChoice, Intent, SurfaceKind};
use qymcad_math::{Point3, Vec3};

use crate::contract::cross_shapes::fillet;
use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The rounding.
const OUT: u64 = 2;

/// The middles of the three edges meeting at the corner of the block at the origin.
const AT_THE_CORNER: [Point3; 3] =
    [Point3 { x: 10.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 10.0, z: 0.0 }, Point3 { x: 0.0, y: 0.0, z: 10.0 }];

#[test]
fn the_three_edges_of_a_corner_rounded_together_meet_in_one_face_of_a_sphere() {
    let mut k = Kernel::new();
    let block = block_at(Vec3 { x: 20.0, y: 20.0, z: 20.0 }, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let edges = EdgeChoice::Named { edges: AT_THE_CORNER.iter().map(|at| k.edge(BLOCK, *at)).collect() };
    k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, fillet(edges, 3.0), Intent::ChangesFaces)).expect("the rounding");
    let spheres: Vec<Point3> =
        k.faces(OUT).into_iter().filter(|f| f.kind == SurfaceKind::Sphere).map(|f| f.at).collect();
    assert!(
        spheres.len() == 1
            && spheres.iter().all(|at| (at.distance(Point3 { x: 3.0, y: 3.0, z: 3.0 }) - 3.0).abs() < 1e-6),
        "the corner of three roundings R3 met in faces of spheres at {spheres:?}, not in one ball of 3 about (3, 3, 3)"
    );
}
