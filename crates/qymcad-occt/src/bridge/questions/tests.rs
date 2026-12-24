//! THE VOLUME READ IS EXACT AND THE VOLUME CHECKED IS TO A PERCENT: of a ball of R10 and a torus of 20 by 5 the exact
//! measure is the volume of the solid to a millionth, the rough one within the share `tol::ROUGH_VOLUME` of it, and the
//! rough one of a shape whose exact volume was read first is the number of a fresh shape read rough alone - two bodies
//! compared by a check are read to one precision. Of a solid of flat faces and straight edges the rough volume is the
//! exact one: a block, one with a hole through it, with a void, far from the origin, mirrored, and one of a mesh.

use std::f64::consts::PI;

use qymcad_kernel_port::{BlockSize, ImageNames, Joining, MirrorKeeps, PrimitiveShape};
use qymcad_math::{Length, Placement, Plane, Point3, Unit3, Vec3, tol};
use qymcad_mesh::{Mesh, Triangle};

use super::{Precision, volume};
use crate::bridge::{Combined, Context, Lanes, Mirrored, Shape, boolean, from_mesh, mirror, primitive};

/// A solid of the kernel and the volume it holds.
struct Solid {
    name: &'static str,
    shape: PrimitiveShape,
    volume: f64,
}

#[test]
fn the_volume_read_is_exact_and_the_volume_checked_is_to_a_percent() {
    let cx = Context::new(Lanes::OneThread);
    let solids = [
        Solid {
            name: "a ball of R10",
            shape: PrimitiveShape::Sphere { radius: Length::mm(10.0) },
            volume: 4.0 / 3.0 * PI * 1000.0,
        },
        Solid {
            name: "a torus of 20 by 5",
            shape: PrimitiveShape::Torus { ring: Length::mm(20.0), tube: Length::mm(5.0) },
            volume: 2.0 * PI * PI * 20.0 * 25.0,
        },
    ];
    let mut faults = Vec::new();
    for solid in solids {
        let fresh = || primitive(&cx, solid.shape, Placement::IDENTITY).expect("a primitive");
        let read = |shape, precision| volume(&cx, shape, precision).expect("a volume").mm3;
        let known = fresh();
        let exact = read(&known, Precision::Exact);
        let after_exact = read(&known, Precision::Rough);
        let rough = read(&fresh(), Precision::Rough);
        let want = solid.volume;
        if (rough - want).abs() > tol::ROUGH_VOLUME.share * want {
            faults.push(format!("{}: the volume checked is {rough}, further than a percent off {want}", solid.name));
        }
        if (exact - want).abs() > 1e-6 * want {
            faults.push(format!("{}: the volume read is {exact}, not the exact {want}", solid.name));
        }
        if (after_exact - rough).abs() > 1e-12 * want {
            faults.push(format!(
                "{}: the volume checked is {after_exact} once the exact one is known, {rough} on a fresh shape",
                solid.name
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A block of `size` with a corner at `at`.
fn block(cx: &Context, size: Vec3, at: Point3) -> Shape {
    let size = BlockSize { x: Length::mm(size.x), y: Length::mm(size.y), z: Length::mm(size.z) };
    let placed = Placement::shift(at - Point3::ORIGIN);
    primitive(cx, PrimitiveShape::Block { size }, placed).expect("a block")
}

/// A block taken out of a cube: its size and where it stands from the corner of the cube.
#[derive(Clone, Copy)]
struct Taken {
    size: Vec3,
    inside: Vec3,
}

/// A cube of 30 at `at` with a block taken out.
fn hollowed(cx: &Context, at: Point3, taken: Taken) -> Shape {
    let base = block(cx, Vec3 { x: 30.0, y: 30.0, z: 30.0 }, at);
    let tool = block(cx, taken.size, at + taken.inside);
    boolean(cx, Combined { base: &base, tool: &tool, joining: Joining::Cut }).expect("the cut")
}

/// A pyramid of 10 x 10 and 12 high as a mesh.
fn pyramid() -> Mesh {
    let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let corners =
        vec![at(0.0, 0.0, 0.0), at(10.0, 0.0, 0.0), at(10.0, 10.0, 0.0), at(0.0, 10.0, 0.0), at(5.0, 5.0, 12.0)];
    let sides = [[0, 2, 1], [0, 3, 2], [0, 1, 4], [1, 2, 4], [2, 3, 4], [3, 0, 4]];
    Mesh::new(corners, sides.map(Triangle::from).to_vec()).expect("a pyramid")
}

/// A solid of flat faces and straight edges and the volume it holds.
struct Flat {
    name: &'static str,
    shape: Shape,
    volume: f64,
}

#[test]
fn the_rough_volume_of_a_solid_of_flat_faces_is_its_exact_one() {
    let cx = Context::new(Lanes::OneThread);
    let far = Point3 { x: 1e5, y: -1e5, z: 1e5 };
    let through = Taken { size: Vec3 { x: 10.0, y: 10.0, z: 50.0 }, inside: Vec3 { x: 5.0, y: 5.0, z: -10.0 } };
    let small = Vec3 { x: 10.0, y: 10.0, z: 10.0 };
    let void = Taken { size: small, inside: Vec3 { x: 8.0, y: 9.0, z: 7.0 } };
    let holed = hollowed(&cx, Point3::ORIGIN, through);
    let image = Mirrored {
        plane: Plane { origin: Point3::ORIGIN, normal: Unit3::Z },
        keeps: MirrorKeeps::Image,
        image: ImageNames::Source,
    };
    let mirrored = mirror(&cx, &holed, image).expect("the image");
    let solids = [
        Flat { name: "a cube", shape: block(&cx, small, Point3::ORIGIN), volume: 1000.0 },
        Flat { name: "a cube with a hole through it", shape: holed, volume: 24_000.0 },
        Flat { name: "its image", shape: mirrored, volume: 24_000.0 },
        Flat { name: "a cube with a void", shape: hollowed(&cx, Point3::ORIGIN, void), volume: 26_000.0 },
        Flat { name: "one far from the origin", shape: hollowed(&cx, far, void), volume: 26_000.0 },
        Flat { name: "a pyramid of a mesh", shape: from_mesh(&cx, &pyramid()).expect("a solid"), volume: 400.0 },
    ];
    let mut faults = Vec::new();
    for Flat { name, shape, volume: want } in solids {
        for precision in [Precision::Rough, Precision::Exact] {
            let read = volume(&cx, &shape, precision).expect("a volume").mm3;
            // the corners a hundred metres off hold a coordinate to 1.5e-11 mm
            if (read - want).abs() > 1e-9 * want {
                faults.push(format!("{name}: {precision:?} is {read}, not {want}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
