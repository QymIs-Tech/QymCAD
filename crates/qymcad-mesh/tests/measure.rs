//! What is read off a mesh of a known solid: its volume and bounds, its faces and their outlines, its normals; and
//! that a move by a mirror keeps every triangle and every normal facing out of the body.

use qymcad_math::{
    Affine3, Angle, Box3, Frame3, Matrix3, PackedDirection, Plane, Point2, Point3, Rotation3, Span3, Unit3, Vec3,
    pack_direction, unpack_direction,
};
use qymcad_mesh::{Mesh, Triangle, Triangle3};

/// One side of a box: a corner and the two edges from it whose cross product points out of the box.
struct Side {
    origin: Vec3,
    u: Vec3,
    v: Vec3,
}

/// A box from the origin to `size`, each side a grid of `cells` x `cells` squares with its own vertices (as the
/// kernel lays a body face by face), every vertex carrying its side's outward normal.
fn boxed(size: Vec3, cells: u32) -> Mesh {
    let x = Vec3 { x: size.x, y: 0.0, z: 0.0 };
    let y = Vec3 { x: 0.0, y: size.y, z: 0.0 };
    let z = Vec3 { x: 0.0, y: 0.0, z: size.z };
    let sides = [
        Side { origin: Vec3::ZERO, u: y, v: x },
        Side { origin: z, u: x, v: y },
        Side { origin: Vec3::ZERO, u: x, v: z },
        Side { origin: y, u: z, v: x },
        Side { origin: Vec3::ZERO, u: z, v: y },
        Side { origin: x, u: y, v: z },
    ];
    let mut verts = Vec::new();
    let mut tris = Vec::new();
    let mut normals = Vec::new();
    let share = |k: u32| f64::from(k) / f64::from(cells);
    for side in sides {
        let base = u32::try_from(verts.len()).unwrap();
        let out = pack_direction(side.u.cross(side.v).unit());
        for j in 0..=cells {
            for i in 0..=cells {
                verts.push(Point3::from_vec(side.origin + side.u * share(i) + side.v * share(j)));
                normals.push(out);
            }
        }
        let row = |j: u32| base + j * (cells + 1);
        for j in 0..cells {
            for i in 0..cells {
                tris.push(Triangle::from([row(j) + i, row(j) + i + 1, row(j + 1) + i + 1]));
                tris.push(Triangle::from([row(j) + i, row(j + 1) + i + 1, row(j + 1) + i]));
            }
        }
    }
    Mesh::new(verts, tris).unwrap().with_normals(normals).unwrap()
}

/// The unit tetrahedron, wound outward.
fn tetrahedron() -> Mesh {
    let verts = vec![
        Point3::ORIGIN,
        Point3 { x: 1.0, y: 0.0, z: 0.0 },
        Point3 { x: 0.0, y: 1.0, z: 0.0 },
        Point3 { x: 0.0, y: 0.0, z: 1.0 },
    ];
    let tris = [[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]].map(Triangle::from).to_vec();
    Mesh::new(verts, tris).unwrap()
}

/// The unit cube of eight shared corners (corner `x + 2 y + 4 z`), wound outward.
fn shared_cube() -> Mesh {
    let verts = (0..8_u32)
        .map(|k| Point3 { x: f64::from(k & 1), y: f64::from((k >> 1) & 1), z: f64::from((k >> 2) & 1) })
        .collect();
    let tris = [
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ]
    .map(Triangle::from)
    .to_vec();
    Mesh::new(verts, tris).unwrap()
}

/// A known solid and what it measures.
struct Solid {
    name: &'static str,
    mesh: Mesh,
    volume: f64,
    min: Point3,
    max: Point3,
}

fn shift(by: Vec3) -> Affine3 {
    Affine3 { linear: Matrix3::IDENTITY, shift: by }
}

fn solids() -> Vec<Solid> {
    let far = Vec3 { x: 100.0, y: -50.0, z: 7.0 };
    vec![
        Solid {
            name: "box 1 x 2 x 3",
            mesh: boxed(Vec3 { x: 1.0, y: 2.0, z: 3.0 }, 1),
            volume: 6.0,
            min: Point3::ORIGIN,
            max: Point3 { x: 1.0, y: 2.0, z: 3.0 },
        },
        Solid {
            name: "box of 10 in 4 x 4 cells",
            mesh: boxed(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, 4),
            volume: 1000.0,
            min: Point3::ORIGIN,
            max: Point3 { x: 10.0, y: 10.0, z: 10.0 },
        },
        Solid {
            name: "box shifted away from the origin",
            mesh: boxed(Vec3 { x: 1.0, y: 2.0, z: 3.0 }, 2).transformed(shift(far)).unwrap(),
            volume: 6.0,
            min: Point3::from_vec(far),
            max: Point3 { x: 101.0, y: -48.0, z: 10.0 },
        },
        Solid {
            name: "unit tetrahedron",
            mesh: tetrahedron(),
            volume: 1.0 / 6.0,
            min: Point3::ORIGIN,
            max: Point3 { x: 1.0, y: 1.0, z: 1.0 },
        },
        Solid {
            name: "cube of shared corners",
            mesh: shared_cube(),
            volume: 1.0,
            min: Point3::ORIGIN,
            max: Point3 { x: 1.0, y: 1.0, z: 1.0 },
        },
    ]
}

#[test]
fn the_volume_and_bounds_of_known_solids_are_exact() {
    let mut failures = Vec::new();
    for solid in solids() {
        let volume = solid.mesh.volume();
        if (volume - solid.volume).abs() > 1e-9 {
            failures.push(format!("{}: volume {volume}, expected {}", solid.name, solid.volume));
        }
        match solid.mesh.bounds() {
            Box3::Spanned(Span3 { min, max }) => {
                if min.distance(solid.min) > 1e-12 || max.distance(solid.max) > 1e-12 {
                    failures.push(format!("{}: bounds {min:?} .. {max:?}", solid.name));
                }
            }
            Box3::Empty => failures.push(format!("{}: no bounds", solid.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(matches!(Mesh::default().bounds(), Box3::Empty), "an empty mesh has an empty box");
}

/// A map applied to the box and how it scales volume.
struct Move {
    name: &'static str,
    by: Affine3,
    volume_factor: f64,
}

fn moves() -> Vec<Move> {
    let diagonal = |d: Vec3| Matrix3 {
        x: Vec3 { x: d.x, y: 0.0, z: 0.0 },
        y: Vec3 { x: 0.0, y: d.y, z: 0.0 },
        z: Vec3 { x: 0.0, y: 0.0, z: d.z },
    };
    let turn = Rotation3::about(Unit3::Z, Angle::degrees(30.0)).matrix();
    let away = Vec3 { x: 3.0, y: -4.0, z: 5.0 };
    vec![
        Move { name: "turn (control)", by: Affine3 { linear: turn, shift: away }, volume_factor: 1.0 },
        Move {
            name: "scale by 2 (control)",
            by: Affine3 { linear: diagonal(Vec3 { x: 2.0, y: 2.0, z: 2.0 }), shift: away },
            volume_factor: 8.0,
        },
        Move {
            name: "mirror in x",
            by: Affine3 { linear: diagonal(Vec3 { x: -1.0, y: 1.0, z: 1.0 }), shift: away },
            volume_factor: 1.0,
        },
        Move {
            name: "mirror in y, turned",
            by: Affine3 { linear: turn.after(diagonal(Vec3 { x: 1.0, y: -1.0, z: 1.0 })), shift: away },
            volume_factor: 1.0,
        },
        Move {
            name: "point inversion",
            by: Affine3 { linear: diagonal(Vec3 { x: -1.0, y: -1.0, z: -1.0 }), shift: away },
            volume_factor: 1.0,
        },
        Move {
            name: "negative scale along z",
            by: Affine3 { linear: diagonal(Vec3 { x: 1.0, y: 1.0, z: -2.0 }), shift: away },
            volume_factor: 2.0,
        },
    ]
}

#[test]
fn a_mirror_keeps_every_triangle_and_normal_facing_out() {
    let solid = boxed(Vec3 { x: 2.0, y: 3.0, z: 4.0 }, 2);
    let mut failures = Vec::new();
    for m in moves() {
        let moved = solid.transformed(m.by).unwrap();
        let expected = solid.volume() * m.volume_factor;
        if (moved.volume() - expected).abs() > 1e-9 {
            failures.push(format!("{}: volume {} instead of {expected}", m.name, moved.volume()));
        }
        let centre = moved.bounds().centre().unwrap();
        let inward = moved
            .placed_triangles()
            .map(Triangle3::facet)
            .filter(|f| f.normal.is_none_or(|n| n.get().dot(f.centroid - centre) <= 0.0))
            .count();
        if inward > 0 {
            failures.push(format!("{}: {inward} triangles face into the body", m.name));
        }
        let wrong_normals = moved
            .vertices()
            .iter()
            .zip(moved.normals())
            .filter(|(p, n)| unpack_direction(**n).is_none_or(|d| d.get().dot(**p - centre) <= 0.0))
            .count();
        if wrong_normals > 0 {
            failures.push(format!("{}: {wrong_normals} vertex normals point into the body", m.name));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn faces_by_angle_find_the_six_sides_of_a_box_and_their_outlines() {
    let solid = boxed(Vec3 { x: 2.0, y: 3.0, z: 4.0 }, 3);
    let faces = solid.faces_by_angle(Angle::degrees(1.0));
    assert_eq!(faces.len(), 6, "a box has six sides");
    let mut areas: Vec<f64> = faces.iter().map(qymcad_mesh::MeshFace::area).collect();
    areas.sort_by(f64::total_cmp);
    for (got, expected) in areas.iter().zip([6.0, 6.0, 8.0, 8.0, 12.0, 12.0]) {
        assert!((got - expected).abs() < 1e-9, "side areas {areas:?}");
    }
    let top = faces.iter().find(|f| f.normal().is_some_and(|n| n.get().z > 0.5)).unwrap();
    assert_eq!(top.triangles().len(), 18, "the top is its 3 x 3 cells of two triangles");
    assert!(top.centroid().distance(Point3 { x: 1.0, y: 1.5, z: 4.0 }) < 1e-9, "top centroid {:?}", top.centroid());
    let frame = Frame3::from_normal(Plane { origin: top.centroid(), normal: Unit3::Z }, Angle::ZERO);
    let outline = solid.face_outline(top, frame).unwrap();
    assert_eq!(outline.open_chains, 0);
    assert_eq!(outline.loops.len(), 1, "one border loop, the inner sides of the grid left out");
    let ring: &[Point2] = &outline.loops[0];
    assert_eq!(ring.len(), 12, "three grid points along each of four sides");
    let doubled: f64 = ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| a.to_vec().cross(b.to_vec())).sum();
    assert!((doubled.abs() / 2.0 - 6.0).abs() < 1e-9, "the outline encloses the top's 2 x 3: {}", doubled / 2.0);
}

#[test]
fn normals_follow_the_crease_and_the_kernel() {
    let cube = shared_cube();
    let corner = cube.vertex_normals()[7].unwrap();
    let diagonal = Vec3 { x: 1.0, y: 1.0, z: 1.0 }.unit().unwrap();
    assert!(corner.get().dot(diagonal.get()) > 1.0 - 1e-12, "a shared corner averages its three sides: {corner:?}");
    let corners = cube.corner_normals(Angle::degrees(30.0), None);
    assert_eq!(corners.len(), cube.triangles().len() * 3);
    for (k, triangle) in cube.placed_triangles().enumerate() {
        let own = triangle.facet().normal.unwrap();
        for normal in &corners[3 * k..3 * k + 3] {
            let normal = normal.unwrap();
            assert!(normal.get().dot(own.get()) > 1.0 - 1e-12, "a corner across a 90 deg edge stays its side's");
        }
    }
    let smooth = cube.corner_normals(Angle::degrees(100.0), None);
    let rounded = smooth[0].unwrap();
    assert!(rounded.get().dot(Unit3::Z.get()) > -0.99, "past 90 deg the crease smooths the corner: {rounded:?}");
    let given: Vec<PackedDirection> = vec![pack_direction(Some(Unit3::Z)); 8];
    let kernel = cube.with_normals(given).unwrap();
    for normal in kernel.vertex_normals() {
        assert!(normal.unwrap().get().dot(Unit3::Z.get()) > 1.0 - 1e-6, "the kernel's own normal wins");
    }
}

/// Whether a point lies on the triangle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Held,
    Off,
}

/// A point and whether the triangle (0,0,0) (10,0,0) (0,10,0) holds it within 1e-6.
struct Case {
    what: &'static str,
    p: Point3,
    on: On,
}

#[test]
fn a_triangle_holds_the_points_on_it_and_no_other() {
    let triangle = Triangle3 {
        corners: [
            Point3 { x: 0.0, y: 0.0, z: 0.0 },
            Point3 { x: 10.0, y: 0.0, z: 0.0 },
            Point3 { x: 0.0, y: 10.0, z: 0.0 },
        ],
    };
    let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let cases = [
        Case { what: "inside", p: at(2.0, 3.0, 0.0), on: On::Held },
        Case { what: "a corner", p: at(10.0, 0.0, 0.0), on: On::Held },
        Case { what: "on the long side", p: at(5.0, 5.0, 0.0), on: On::Held },
        Case { what: "a hair above", p: at(2.0, 3.0, 1e-7), on: On::Held },
        Case { what: "above", p: at(2.0, 3.0, 0.01), on: On::Off },
        Case { what: "past the long side", p: at(6.0, 6.0, 0.0), on: On::Off },
        Case { what: "beside the first side", p: at(5.0, -0.5, 0.0), on: On::Off },
        Case { what: "a hair beside the first side", p: at(5.0, -5e-7, 0.0), on: On::Held },
        Case { what: "just past the hair beside it", p: at(5.0, -2e-6, 0.0), on: On::Off },
        Case { what: "on its line past the corner", p: at(12.0, 0.0, 0.0), on: On::Off },
    ];
    for case in cases {
        let on = if triangle.holds(case.p, 1e-6) { On::Held } else { On::Off };
        assert_eq!(on, case.on, "{}", case.what);
    }
    let flat = Triangle3 { corners: [at(0.0, 0.0, 0.0), at(1.0, 0.0, 0.0), at(2.0, 0.0, 0.0)] };
    assert!(!flat.holds(at(1.0, 0.0, 0.0), 1e-6), "a triangle of no area holds nothing");
}

/// A LINE MEETS A TRIANGLE where it crosses it, from either side and behind its start, in lengths of its direction; the
/// square of two triangles has no crack along the side they share.
#[test]
fn a_line_meets_a_triangle_where_it_crosses_it_and_no_crack_between_two() {
    let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let dir = |x: f64, y: f64, z: f64| Vec3 { x, y, z };
    let slope = Triangle3 { corners: [at(0.0, 0.0, 1.0), at(10.0, 0.0, 6.0), at(0.0, 10.0, 1.0)] };
    let rows = [
        ("up from under", at(2.0, 3.0, 0.0), dir(0.0, 0.0, 1.0), Some(2.0)),
        ("up in longer steps", at(2.0, 3.0, 0.0), dir(0.0, 0.0, 2.0), Some(1.0)),
        ("up from over it", at(2.0, 3.0, 5.0), dir(0.0, 0.0, 1.0), Some(-3.0)),
        ("beside it", at(6.0, 6.0, 0.0), dir(0.0, 0.0, 1.0), None),
        ("along it", at(0.0, 3.0, 1.0), dir(2.0, 0.0, 1.0), None),
    ];
    for (what, origin, along, wanted) in rows {
        let met = slope.meets(origin, along);
        let off = met.zip(wanted).map_or(0.0, |(met, wanted)| (met - wanted).abs());
        assert!(met.is_some() == wanted.is_some() && off < 1e-12, "{what}: {met:?} of {wanted:?}");
    }
    for size in 1..200_u32 {
        let (wide, deep) = (0.37 * f64::from(size), 0.11 + 0.23 * f64::from(size));
        let (a, b, c, d) = (at(0.1, 0.1, 3.3), at(wide, 0.1, 3.3), at(wide, deep, 3.3), at(0.1, deep, 3.3));
        let halves = [Triangle3 { corners: [a, b, c] }, Triangle3 { corners: [c, d, a] }];
        for step in 1..100_u32 {
            let on = a.lerp(c, f64::from(step) / 100.0);
            let met = halves.iter().filter_map(|half| half.meets(at(on.x, on.y, 0.0), dir(0.0, 0.0, 1.0))).count();
            assert!(met > 0, "a crack at {on:?}");
        }
    }
}
