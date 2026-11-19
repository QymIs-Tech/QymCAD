//! THE LIGHT OF A ROUND BODY FOLLOWS ITS SURFACE: every vertex normal of the mesh the kernel lays for a sphere of R10
//! points along its radius within 0.07 deg, as the released scene held the kernel's sphere.

use qymcad_kernel_port::PrimitiveShape;
use qymcad_math::Length;

use super::bodies::primitive;
use super::fixture::{Ask, Kernel};

/// How far a normal may turn from the radius, degrees: the released scene's bound on the kernel's sphere.
const TURN: f64 = 0.07;

#[test]
fn every_normal_of_the_mesh_of_a_sphere_points_along_its_radius() {
    let mut k = Kernel::new();
    let landed =
        k.apply(Ask::new_body(1, primitive(PrimitiveShape::Sphere { radius: Length::mm(10.0) }))).expect("a sphere");
    let mesh = landed.built.mesh();
    let normals = mesh.vertex_normals();
    assert!(!normals.is_empty(), "GUARD: the sphere has a mesh");
    let mut worst = 0.0_f64;
    for (at, normal) in mesh.vertices().iter().zip(&normals) {
        let Some(normal) = normal else { continue };
        let radial = at.to_vec();
        let length = radial.length();
        if length < 1e-9 {
            continue;
        }
        let cos = (normal.get().dot(radial) / length).clamp(-1.0, 1.0);
        worst = worst.max(cos.acos().to_degrees());
    }
    assert!(worst < TURN, "a normal of the sphere turns {worst} deg from its radius, over {TURN}");
}
