//! A MESH RECOGNISED GIVES THE VOLUME OF THE BODY IT WAS CUT FROM, not of its facets: a cylinder of radius 10 and height 10
//! meshed at 0.05 comes back as its exact cylinder (3141.59 mm^3, where the facets hold less); a block comes back its six faces
//! and its volume; a mesh taken as it is holds the volume its triangles close.

use std::sync::Arc;

use qymcad_kernel_port::{Combine, MeshAsk, PrimitiveAsk, PrimitiveShape, Work};
use qymcad_math::{Length, Placement, Vec3};

use crate::contract::bodies::{box_mesh, recognised};
use crate::contract::fixture::{Ask, Kernel};
use crate::contract::kit::export_mesh;

/// The cylinder, its mesh's body and the bodies made of meshes.
const CYLINDER: u64 = 1;
const FROM_MESH: u64 = 2;
const BLOCK: u64 = 3;
const AS_IT_IS: u64 = 4;

/// The deflection the cylinder is meshed at, mm.
const DEFLECTION: f64 = 0.05;

/// How near the exact volume a recognised body comes, as a share of it.
const NEAR: f64 = 1e-4;

#[test]
fn a_recognised_mesh_has_the_volume_of_the_body_it_was_cut_from() {
    let mut k = Kernel::new();
    let mut faults = Vec::new();
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(10.0), height: Length::mm(10.0) };
    let cylinder = Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
    k.apply(Ask::new_body(CYLINDER, cylinder)).expect("the cylinder");
    let mesh = export_mesh(&k, CYLINDER, DEFLECTION).mesh().clone();
    let facets = mesh.volume();
    if let Err(refusal) = k.apply(Ask::new_body(FROM_MESH, recognised(mesh))) {
        faults.push(format!("the cylinder's mesh was refused: {:?}", refusal.reason));
    } else {
        let exact = core::f64::consts::PI * 1000.0;
        let got = k.volume(FROM_MESH);
        if (got - exact).abs() > NEAR * exact {
            faults.push(format!("the cylinder came back {got:.4} mm^3, not {exact:.4} (its facets {facets:.4})"));
        }
    }
    if let Err(refusal) = k.apply(Ask::new_body(BLOCK, recognised(box_mesh(Vec3 { x: 10.0, y: 10.0, z: 10.0 })))) {
        faults.push(format!("the block's mesh was refused: {:?}", refusal.reason));
    } else {
        let sides = k.faces(BLOCK).len();
        let got = k.volume(BLOCK);
        if sides != 6 || (got - 1000.0).abs() > NEAR * 1000.0 {
            faults.push(format!("the block came back {sides} faces, {got:.4} mm^3, not 6 and 1000"));
        }
    }
    let as_it_is = Work::FromMesh(MeshAsk { mesh: Arc::new(box_mesh(Vec3 { x: 10.0, y: 10.0, z: 10.0 })) });
    if let Err(refusal) = k.apply(Ask::new_body(AS_IT_IS, as_it_is)) {
        faults.push(format!("the mesh taken as it is was refused: {:?}", refusal.reason));
    } else {
        let got = k.volume(AS_IT_IS);
        if (got - 1000.0).abs() > NEAR * 1000.0 {
            faults.push(format!("the mesh taken as it is holds {got:.4} mm^3, not 1000"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
