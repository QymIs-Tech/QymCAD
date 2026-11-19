//! A MESH TAKEN AS IT IS INTO A BODY: the triangles of a closed box, two to a side, merge into the six faces of the
//! box and close into its solid; a box open at its top lays a sheet of the five faces it has; a triangle of no area
//! among them makes no face and changes nothing. A body of a mesh is shown by its own triangles at any deflection, as a
//! flat block is; it is sound as it is made, wound outwards or inwards; a cube of 1 000 whose top of four triangles
//! lifts its middle corner 5e-7 off its plane - the precision of a file, more than the tolerance of an edge - is one
//! flat top and sound. The mesh of a plate with a hole, of a
//! cylinder and of a fine ball comes back the body it was drawn from; a mesh of nothing is no body.

use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BodyKey, Combine, Intent, MeshAsk, PrimitiveAsk, PrimitiveShape, Question, Validity, Work,
};
use qymcad_math::{Length, Placement, Point3, Vec3};
use qymcad_mesh::{Mesh, Triangle, Triangle3, VertexIndex};

use super::bodies::{Bands, ball_mesh, box_mesh};
use super::fixture::{Ask, Kernel, Lands, block_at};
use super::kit::export_mesh;

/// The box the meshes are of: 30 x 20 x 10 from the origin, 6000 mm^3.
const SIZE: Vec3 = Vec3 { x: 30.0, y: 20.0, z: 10.0 };

/// How near a volume must stand to the one meant, mm^3: a millionth of the box's 6000.
const NEAR: f64 = 6e-3;

/// The body of `mesh` taken as it is, as body 1 of a fresh kernel.
fn taken(mesh: Mesh) -> Kernel {
    let mut k = Kernel::new();
    let work = Work::FromMesh(MeshAsk { mesh: Arc::new(mesh) });
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(1, work) }).expect("a body of the mesh");
    k
}

/// The box mesh with its triangles changed by `change`.
fn box_with(change: impl FnOnce(&mut Vec<Triangle>)) -> Mesh {
    let whole = box_mesh(SIZE);
    let mut triangles = whole.triangles().to_vec();
    change(&mut triangles);
    Mesh::new(whole.vertices().to_vec(), triangles).expect("a mesh")
}

#[test]
fn the_triangles_of_a_closed_box_merge_into_its_six_faces_and_close_into_its_solid() {
    let k = taken(box_mesh(SIZE));
    let faces = k.faces(1).len();
    let volume = k.volume(1);
    assert_eq!(faces, 6, "twelve triangles of a box made {faces} faces, not its six");
    assert!((volume - 6000.0).abs() < NEAR, "the solid of the box holds {volume} mm^3, not 6000");
}

#[test]
fn a_box_open_at_its_top_lays_a_sheet_of_its_five_faces() {
    // the two triangles of the top, the second side of the box mesh, taken away
    let k = taken(box_with(|triangles| drop(triangles.drain(2..4))));
    let faces = k.faces(1).len();
    let volume = k.volume(1);
    assert_eq!(faces, 5, "a box open at its top made {faces} faces, not five");
    assert!(volume.abs() < NEAR, "an open box was closed into a solid of {volume} mm^3");
}

#[test]
fn a_triangle_of_no_area_makes_no_face() {
    let corner = VertexIndex::new;
    let k = taken(box_with(|triangles| triangles.push(Triangle { corners: [corner(0), corner(0), corner(1)] })));
    let faces = k.faces(1).len();
    let volume = k.volume(1);
    assert_eq!(faces, 6, "a triangle of no area changed the box to {faces} faces");
    assert!((volume - 6000.0).abs() < NEAR, "a triangle of no area changed the volume to {volume}");
    // a mesh of one triangle whose three corners stand at one place is no body
    let dot = vec![Point3::ORIGIN; 3];
    let nothing =
        Mesh::new(dot, vec![Triangle { corners: [corner(0), corner(1), corner(2)] }]).expect("a mesh of one triangle");
    let mut k = Kernel::new();
    let work = Work::FromMesh(MeshAsk { mesh: Arc::new(nothing) });
    let made = k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(1, work) });
    assert!(made.is_err(), "a mesh of nothing became a body: {made:?}");
}

/// Whether `body` of `k` is sound by the kernel's check.
fn sound(k: &Kernel, body: u64) -> bool {
    !matches!(k.ask(&Question::Validity { body: BodyKey::from_bits(body) }), Answer::Validity(Validity::Broken))
}

#[test]
fn a_body_of_a_mesh_is_shown_by_its_own_triangles() {
    // a ball of 0.2 in 40 x 20 bands is drawn by the 1 520 triangles it came as, at 0.1 and at 0.001; so is a flat
    // block of 10 x 5 x 3 by its 12. Reported behaviour: 10 s of every operation over a body of a 178 032-triangle mesh
    // went on meshing its 144 381 flat faces anew
    let ball = ball_mesh(0.2, Bands { around: 40, up: 20 });
    let came = ball.triangles().len();
    let mut k = taken(ball);
    let block = block_at(Vec3 { x: 10.0, y: 5.0, z: 3.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(2, block)).expect("a block");
    let mut faults = Vec::new();
    for deflection in [0.1, 0.001] {
        let drawn = export_mesh(&k, 1, deflection).mesh().triangles().len();
        if drawn != came {
            faults.push(format!("the ball of a mesh of {came} triangles is drawn by {drawn} at {deflection}"));
        }
        let flat = export_mesh(&k, 2, deflection).mesh().triangles().len();
        if flat != 12 {
            faults.push(format!("a flat block is drawn by {flat} triangles at {deflection}, not 12"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A mesh and which way its triangles are wound.
struct Wound {
    way: &'static str,
    mesh: Mesh,
}

#[test]
fn a_body_of_a_mesh_is_sound_as_it_is_made_wound_either_way() {
    let outwards = ball_mesh(0.2, Bands { around: 40, up: 20 });
    let turned: Vec<Triangle> =
        outwards.triangles().iter().map(|t| Triangle { corners: [t.corners[0], t.corners[2], t.corners[1]] }).collect();
    let inwards = Mesh::new(outwards.vertices().to_vec(), turned).expect("the ball wound inwards");
    let mut faults = Vec::new();
    for wound in [Wound { way: "outwards", mesh: outwards }, Wound { way: "inwards", mesh: inwards }] {
        let k = taken(wound.mesh);
        let volume = k.volume(1);
        if volume <= 0.0 {
            faults.push(format!("wound {}: the body holds {volume}, inside out", wound.way));
        }
        if !sound(&k, 1) {
            faults.push(format!("wound {}: the kernel's check refuses a body of a closed clean mesh", wound.way));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_large_body_of_a_mesh_with_a_face_flat_to_its_precision_is_sound() {
    // a cube of 1 000, its top four triangles round a middle corner lifted 5e-7 off their plane: more than the 1e-7 an
    // edge is built with, and the check refused 798 edges of a 178 032-triangle mesh standing off their face's plane
    // by 1.1e-7
    let side = 1000.0;
    let at = |x: f64, y: f64, z: f64| Point3 { x: x * side, y: y * side, z: z * side };
    let mut vertices = vec![
        at(0.0, 0.0, 0.0),
        at(1.0, 0.0, 0.0),
        at(1.0, 1.0, 0.0),
        at(0.0, 1.0, 0.0),
        at(0.0, 0.0, 1.0),
        at(1.0, 0.0, 1.0),
        at(1.0, 1.0, 1.0),
        at(0.0, 1.0, 1.0),
    ];
    vertices.push(Point3 { x: 0.5 * side, y: 0.5 * side, z: side + 5e-7 });
    let three = |corners: [u32; 3]| Triangle { corners: corners.map(VertexIndex::new) };
    let triangles = vec![
        three([0, 2, 1]),
        three([0, 3, 2]),
        three([0, 1, 5]),
        three([0, 5, 4]),
        three([1, 2, 6]),
        three([1, 6, 5]),
        three([2, 3, 7]),
        three([2, 7, 6]),
        three([3, 0, 4]),
        three([3, 4, 7]),
        three([4, 5, 8]),
        three([5, 6, 8]),
        three([6, 7, 8]),
        three([7, 4, 8]),
    ];
    let k = taken(Mesh::new(vertices, triangles).expect("the cube with its lifted top"));
    let faces = k.faces(1).len();
    let volume = k.volume(1);
    assert!(faces == 6 && volume > 0.0, "the cube came as {faces} faces of {volume} mm^3, not six of a cube");
    assert!(sound(&k, 1), "the kernel's check refuses a body whose flat face holds its corners to a file's precision");
}

/// The mesh `k` draws `body` as at `deflection`.
fn mesh_of(k: &Kernel, body: u64, deflection: f64) -> Mesh {
    export_mesh(k, body, deflection).mesh().clone()
}

#[test]
fn a_plate_with_a_hole_comes_back_the_same_plate() {
    // a plate 40 x 40 x 5 with a square hole of 20 through it: its top and its bottom one face each with the hole in
    // it, four sides out and four in, one sound solid of its own volume
    let mut k = Kernel::new();
    k.apply(Ask::new_body(1, block_at(Vec3 { x: 40.0, y: 40.0, z: 5.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the plate");
    let hole = block_at(Vec3 { x: 20.0, y: 20.0, z: 5.0 }, Point3 { x: 10.0, y: 10.0, z: 0.0 }, Combine::Cut);
    k.apply(Ask::on(Lands { body: 2, from: 1 }, hole, Intent::RemovesVolumeInside)).expect("the hole");
    let want = k.volume(2);
    let back = taken(mesh_of(&k, 2, 0.1));
    let faces = back.faces(1).len();
    let volume = back.volume(1);
    let solids = back.ask(&Question::SolidCount { body: BodyKey::from_bits(1) });
    assert!(sound(&back, 1), "the plate of its mesh is broken");
    assert!(matches!(solids, Answer::SolidCount(1)), "the plate of its mesh is {solids:?}");
    assert!((volume - want).abs() < 1e-6, "the plate of its mesh holds {volume}, not {want}");
    assert_eq!(faces, 10, "top and bottom with their hole, four sides out and four in: {faces} faces");
}

#[test]
fn a_cylinder_of_its_mesh_keeps_its_caps_whole() {
    // a cylinder of R10 x 20 drawn at 0.05: each cap a fan of triangles on one plane is one face, two triangles of a
    // strip of the wall are one face, and the solid is sound and holds the mesh's volume
    let mut k = Kernel::new();
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(10.0), height: Length::mm(20.0) };
    let work = Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
    k.apply(Ask::new_body(1, work)).expect("the cylinder");
    let mesh = mesh_of(&k, 1, 0.05);
    let held = mesh.volume();
    let on_cap = |t: &Triangle3| {
        t.corners.iter().all(|c| c.z.abs() < 1e-9) || t.corners.iter().all(|c| (c.z - 20.0).abs() < 1e-9)
    };
    let walls = mesh.placed_triangles().filter(|t| !on_cap(t)).count();
    let back = taken(mesh.clone());
    let faces = back.faces(1).len();
    let volume = back.volume(1);
    assert!(sound(&back, 1), "the cylinder of its mesh is broken");
    assert!((volume - held).abs() < 1e-6 * held, "the cylinder of its mesh holds {volume}, the mesh {held}");
    assert_eq!(faces, walls / 2 + 2, "the caps are not one face each, or the strips not merged: {faces} faces");
}

#[test]
fn a_fine_mesh_of_a_ball_becomes_a_sound_body_of_its_volume() {
    // a ball of R20 drawn at 0.05 and at 0.005, each mesh taken as it is: one sound solid holding the mesh's volume
    let mut k = Kernel::new();
    let work = Work::Primitive(PrimitiveAsk {
        shape: PrimitiveShape::Sphere { radius: Length::mm(20.0) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    k.apply(Ask::new_body(1, work)).expect("the ball");
    let mut faults = Vec::new();
    for deflection in [0.05, 0.005] {
        let mesh = mesh_of(&k, 1, deflection);
        let held = mesh.volume();
        let count = mesh.triangles().len();
        let back = taken(mesh);
        let volume = back.volume(1);
        if !sound(&back, 1) || (volume - held).abs() > 1e-6 * held {
            faults.push(format!("{count} triangles at {deflection}: {volume} mm^3 against the mesh's {held}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
