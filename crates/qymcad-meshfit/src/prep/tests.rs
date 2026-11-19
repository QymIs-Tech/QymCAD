//! A mesh read as its file gives it - every triangle with corners of its own - is prepared into one closed solid: what
//! the report of the preparation does not show, the corners welded into eight and every side met by a neighbour; the
//! windings turned out are held through the report by `tests/meshfit/a_mesh_is_prepared.rs`. A cube, a cylinder and a
//! sphere given as soups moved by nanometres weld into the corners each has - 8, 50 and 266 - and every side has a
//! neighbour that points back; triangles of no area are dropped leaving the twelve of the cube, each pointing back at
//! its place in the file, and its eight corners; a flat triangle closing a T-junction is mended into fourteen, none of
//! no area, all facing out; a side three triangles share has no neighbour across it.

use qymcad_math::Point3;
use qymcad_mesh::{Mesh, Triangle};

use super::prepare;
use qymcad_kernel_port::NeverStop;

/// A cube of side 10 from the origin, as a file gives it: every triangle its own three corners, the quads split along
/// one diagonal, and every second triangle wound the wrong way.
fn loose_cube() -> Mesh {
    let at = |x: f64, y: f64, z: f64| Point3 { x: 10.0 * x, y: 10.0 * y, z: 10.0 * z };
    let quads = [
        [at(0.0, 0.0, 0.0), at(0.0, 1.0, 0.0), at(1.0, 1.0, 0.0), at(1.0, 0.0, 0.0)],
        [at(0.0, 0.0, 1.0), at(1.0, 0.0, 1.0), at(1.0, 1.0, 1.0), at(0.0, 1.0, 1.0)],
        [at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(1.0, 0.0, 1.0), at(0.0, 0.0, 1.0)],
        [at(0.0, 1.0, 0.0), at(0.0, 1.0, 1.0), at(1.0, 1.0, 1.0), at(1.0, 1.0, 0.0)],
        [at(0.0, 0.0, 0.0), at(0.0, 0.0, 1.0), at(0.0, 1.0, 1.0), at(0.0, 1.0, 0.0)],
        [at(1.0, 0.0, 0.0), at(1.0, 1.0, 0.0), at(1.0, 1.0, 1.0), at(1.0, 0.0, 1.0)],
    ];
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    for (k, q) in quads.iter().enumerate() {
        for (n, tri) in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]].into_iter().enumerate() {
            let first = u32::try_from(points.len()).expect("few corners");
            points.extend(tri);
            let turned = (k + n) % 2 == 1;
            triangles.push(Triangle::from(if turned {
                [first, first + 2, first + 1]
            } else {
                [first, first + 1, first + 2]
            }));
        }
    }
    Mesh::new(points, triangles).expect("a mesh")
}

#[test]
fn a_loose_cube_is_welded_into_eight_corners_every_side_met_and_every_triangle_out() {
    let prepared = prepare(&loose_cube(), &NeverStop).expect("prepared");
    assert_eq!(prepared.points.len(), 8, "the corners after the weld");
    assert_eq!(prepared.triangles.len(), 12, "the triangles kept");
    let lone = prepared.neighbours.iter().flatten().filter(|across| across.is_none()).count();
    assert_eq!(lone, 0, "every side of a closed cube has a triangle across it");
    let middle = Point3 { x: 5.0, y: 5.0, z: 5.0 };
    let inward: Vec<usize> = (0..prepared.triangles.len())
        .filter(|&t| prepared.normals[t].get().dot(prepared.centroid(t) - middle) <= 0.0)
        .collect();
    assert!(inward.is_empty(), "triangles wound into the cube: {inward:?}");
    assert!(prepared.report.flipped > 0, "the triangles given the wrong way were turned");
}

/// `corners` wound so its normal points away from the origin, the centre of the solids here.
fn outward(corners: [Point3; 3]) -> [Point3; 3] {
    let [a, b, c] = corners;
    let normal = (b - a).cross(c - a);
    let centre = (a.to_vec() + b.to_vec() + c.to_vec()) * (1.0 / 3.0);
    if normal.dot(centre) < 0.0 { [a, c, b] } else { corners }
}

/// The two triangles of the quad `q`, wound out.
fn quad(q: [Point3; 4]) -> [[Point3; 3]; 2] {
    [outward([q[0], q[1], q[2]]), outward([q[0], q[2], q[3]])]
}

/// `triangles` as a file gives them: every triangle three corners of its own, each moved by up to 6e-9 mm, so no two
/// copies of a point are equal bit for bit.
fn soup(triangles: &[[Point3; 3]]) -> Mesh {
    let mut points = Vec::new();
    let mut made = Vec::new();
    for corners in triangles {
        let first = u32::try_from(points.len()).expect("few corners");
        for c in corners {
            let k = f64::from(u32::try_from(points.len() * 7_919 % 13).expect("a small number")) - 6.0;
            points.push(Point3 { x: c.x + k * 1e-9, y: c.y - k * 1e-9, z: c.z + k * 0.5e-9 });
        }
        made.push(Triangle::from([first, first + 1, first + 2]));
    }
    Mesh::new(points, made).expect("a soup")
}

/// A cube of side 100 about the origin.
fn cube() -> Vec<[Point3; 3]> {
    let c = |x: f64, y: f64, z: f64| Point3 { x: 50.0 * x, y: 50.0 * y, z: 50.0 * z };
    let faces = [
        [c(-1.0, -1.0, -1.0), c(-1.0, 1.0, -1.0), c(1.0, 1.0, -1.0), c(1.0, -1.0, -1.0)],
        [c(-1.0, -1.0, 1.0), c(1.0, -1.0, 1.0), c(1.0, 1.0, 1.0), c(-1.0, 1.0, 1.0)],
        [c(-1.0, -1.0, -1.0), c(1.0, -1.0, -1.0), c(1.0, -1.0, 1.0), c(-1.0, -1.0, 1.0)],
        [c(-1.0, 1.0, -1.0), c(-1.0, 1.0, 1.0), c(1.0, 1.0, 1.0), c(1.0, 1.0, -1.0)],
        [c(-1.0, -1.0, -1.0), c(-1.0, -1.0, 1.0), c(-1.0, 1.0, 1.0), c(-1.0, 1.0, -1.0)],
        [c(1.0, -1.0, -1.0), c(1.0, 1.0, -1.0), c(1.0, 1.0, 1.0), c(1.0, -1.0, 1.0)],
    ];
    faces.into_iter().flat_map(quad).collect()
}

/// A circle about the Z axis: its radius and the height it stands at.
#[derive(Clone, Copy)]
struct Ring {
    radius: f64,
    z: f64,
}

/// The point at `turn` round `ring`.
fn on_ring(ring: Ring, turn: Turn) -> Point3 {
    let a = core::f64::consts::TAU * f64::from(turn.k % turn.n) / f64::from(turn.n);
    Point3 { x: ring.radius * a.cos(), y: ring.radius * a.sin(), z: ring.z }
}

/// A step `k` of `n` round a circle.
#[derive(Clone, Copy)]
struct Turn {
    k: u32,
    n: u32,
}

/// A cylinder of radius 20 and height 50 about the origin, 24 sides, each cap a fan about its centre: two rings of 24
/// corners and two centres, 50.
fn cylinder() -> Vec<[Point3; 3]> {
    let ring = |z: f64, k: u32| on_ring(Ring { radius: 20.0, z }, Turn { k, n: 24 });
    let low = Point3 { x: 0.0, y: 0.0, z: -25.0 };
    let high = Point3 { x: 0.0, y: 0.0, z: 25.0 };
    let mut out = Vec::new();
    for k in 0..24 {
        out.extend(quad([ring(-25.0, k), ring(-25.0, k + 1), ring(25.0, k + 1), ring(25.0, k)]));
        out.push(outward([low, ring(-25.0, k), ring(-25.0, k + 1)]));
        out.push(outward([high, ring(25.0, k), ring(25.0, k + 1)]));
    }
    out
}

/// A sphere of radius 30 about the origin, 24 slices and 12 stacks, a pole at each end: eleven rings of 24 corners and
/// the two poles, 266.
fn sphere() -> Vec<[Point3; 3]> {
    let at = |stack: u32, k: u32| {
        let t = core::f64::consts::PI * f64::from(stack) / 12.0;
        match stack {
            0 => Point3 { x: 0.0, y: 0.0, z: 30.0 },
            12 => Point3 { x: 0.0, y: 0.0, z: -30.0 },
            _ => on_ring(Ring { radius: 30.0 * t.sin(), z: 30.0 * t.cos() }, Turn { k, n: 24 }),
        }
    };
    let mut out = Vec::new();
    for stack in 0..12 {
        for k in 0..24 {
            let corners = [at(stack, k), at(stack + 1, k), at(stack + 1, k + 1), at(stack, k + 1)];
            match stack {
                0 => out.push(outward([corners[0], corners[1], corners[2]])),
                11 => out.push(outward([corners[0], corners[1], corners[3]])),
                _ => out.extend(quad(corners)),
            }
        }
    }
    out
}

/// A solid of the probes and the corners it has.
struct Solid {
    name: &'static str,
    triangles: Vec<[Point3; 3]>,
    corners: usize,
}

#[test]
fn a_soup_of_each_solid_welds_into_its_corners_and_every_side_meets_one_that_points_back() {
    let solids = [
        Solid { name: "cube", triangles: cube(), corners: 8 },
        Solid { name: "cylinder", triangles: cylinder(), corners: 50 },
        Solid { name: "sphere", triangles: sphere(), corners: 266 },
    ];
    let mut failures = Vec::new();
    for solid in solids {
        let prepared = prepare(&soup(&solid.triangles), &NeverStop).expect("prepared");
        if prepared.points.len() != solid.corners || prepared.triangles.len() != solid.triangles.len() {
            failures.push(format!(
                "{}: {} corners and {} triangles, not {} and {}",
                solid.name,
                prepared.points.len(),
                prepared.triangles.len(),
                solid.corners,
                solid.triangles.len()
            ));
        }
        for (t, sides) in prepared.neighbours.iter().enumerate() {
            for across in sides {
                match across {
                    None => failures.push(format!("{}: triangle {t} has an open side", solid.name)),
                    Some(u) if !prepared.neighbours[*u].contains(&Some(t)) => {
                        failures.push(format!("{}: {t} -> {u} is one way", solid.name));
                    }
                    Some(_) => {}
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn triangles_of_no_area_are_dropped_leaving_the_cube_its_twelve_and_its_eight_corners() {
    let mut triangles = cube();
    let [a, b, _] = triangles[0];
    let middle = Point3::from_vec((a.to_vec() + b.to_vec()) * 0.5);
    triangles.push([a, middle, b]);
    triangles.push([a, a, b]);
    // the sixth triangle of the cube again: a second copy of a triangle the cube holds
    triangles.push(triangles[5]);
    let prepared = prepare(&soup(&triangles), &NeverStop).expect("prepared");
    assert_eq!(prepared.report.dropped, 3, "a sliver, a triangle of two corners at one place and the copy dropped");
    assert_eq!(prepared.triangles.len(), 12, "the twelve of the cube are kept");
    assert_eq!(prepared.origin, (0..12).collect::<Vec<usize>>(), "each kept triangle points at its own in the file");
    assert_eq!(
        prepared.points.len(),
        8,
        "the middle corner of the dropped sliver is left out, the cube keeps its eight"
    );
    assert!(prepared.report.holes.is_empty(), "a hole opened: {:?}", prepared.report.holes);
}

#[test]
fn a_flat_triangle_closing_a_seam_is_mended_into_fourteen_with_an_area_facing_out() {
    let mut triangles = cube();
    let bottom: Vec<[Point3; 3]> = triangles.drain(0..2).collect();
    let [start, end, across] = bottom[0];
    let beside = bottom[1][2];
    let middle = Point3::from_vec((start.to_vec() + end.to_vec()) * 0.5);
    triangles.extend([
        outward([start, middle, beside]),
        outward([middle, across, beside]),
        outward([middle, end, across]),
    ]);
    triangles.push([start, end, middle]);
    let prepared = prepare(&soup(&triangles), &NeverStop).expect("prepared");
    assert_eq!(prepared.report.dropped, 0, "the flat triangle is part of a sound surface");
    assert!(prepared.report.holes.is_empty(), "a hole opened: {:?}", prepared.report.holes);
    assert_eq!(prepared.triangles.len(), 14, "the side across the seam split at its middle");
    let flat = (0..prepared.triangles.len())
        .filter(|&t| {
            let [first, second, third] = prepared.corners(t);
            (second - first).cross(third - first).length() < 1e-9
        })
        .count();
    assert_eq!(flat, 0, "a triangle of no area is left");
    let facing_in = (0..prepared.triangles.len())
        .filter(|&t| prepared.normals[t].get().dot(prepared.centroid(t).to_vec()) <= 0.0)
        .count();
    assert_eq!(facing_in, 0, "a triangle faces into the cube");
}

#[test]
fn a_side_three_triangles_share_has_no_neighbour_across_it() {
    let a = Point3 { x: 0.0, y: 0.0, z: 0.0 };
    let b = Point3 { x: 10.0, y: 0.0, z: 0.0 };
    let triangles = [
        [a, b, Point3 { x: 5.0, y: 5.0, z: 0.0 }],
        [b, a, Point3 { x: 5.0, y: -5.0, z: 0.0 }],
        [a, b, Point3 { x: 5.0, y: 0.0, z: 5.0 }],
    ];
    let prepared = prepare(&soup(&triangles), &NeverStop).expect("prepared");
    assert_eq!(prepared.report.non_manifold, 1, "the one side three triangles share");
    for (t, sides) in prepared.neighbours.iter().enumerate() {
        assert!(sides.iter().all(Option::is_none), "triangle {t} was given a neighbour: {sides:?}");
    }
}
