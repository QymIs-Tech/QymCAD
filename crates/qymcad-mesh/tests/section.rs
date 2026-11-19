//! The cap of a plane section, from the mesh alone: a cube and a tube cut at planes along their faces, through rows
//! of their vertices, across and along them, and past them.

use qymcad_math::{Plane, Point3, Unit3, Vec3};
use qymcad_mesh::{Mesh, SectionCap, Triangle, Triangle3};

#[path = "common/blocks.rs"]
mod blocks;
#[path = "common/cube.rs"]
mod cube;
#[path = "common/joined.rs"]
mod joined;
#[path = "common/regular.rs"]
mod regular;
#[path = "common/tube.rs"]
mod tube;
#[path = "common/walls.rs"]
mod walls;

use cube::cube;
use regular::polygon_area;
use tube::{Tube, tube};

#[path = "section/section_caps.rs"]
mod section_caps;

/// A section and what its cap must be.
struct Cut {
    name: &'static str,
    mesh: Mesh,
    plane: Plane,
    area: f64,
    regions: usize,
    holes: usize,
}

fn plane(origin: Point3, normal: Vec3) -> Plane {
    Plane { origin, normal: normal.unit().unwrap() }
}

fn cuts() -> Vec<Cut> {
    let z = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let pipe = Tube { outer: 10.0, inner: 5.0, height: 20.0, segments: 32 };
    let annulus = polygon_area(10.0, 32) - polygon_area(5.0, 32);
    let at_z = |height: f64| Point3 { x: 0.0, y: 0.0, z: height };
    vec![
        Cut {
            name: "cube across the middle",
            mesh: cube(1),
            plane: plane(at_z(5.0), z),
            area: 100.0,
            regions: 1,
            holes: 0,
        },
        Cut {
            name: "cube through a row of its vertices",
            mesh: cube(2),
            plane: plane(at_z(5.0), z),
            area: 100.0,
            regions: 1,
            holes: 0,
        },
        Cut {
            name: "cube along its bottom",
            mesh: cube(1),
            plane: plane(at_z(0.0), z),
            area: 100.0,
            regions: 1,
            holes: 0,
        },
        Cut {
            name: "cube along its top",
            mesh: cube(3),
            plane: plane(at_z(10.0), z),
            area: 100.0,
            regions: 1,
            holes: 0,
        },
        Cut { name: "cube missed", mesh: cube(1), plane: plane(at_z(12.0), z), area: 0.0, regions: 0, holes: 0 },
        // the plane touches the cube along one edge and cuts nothing: the edge alone is no slice
        Cut {
            name: "cube touched along an edge",
            mesh: cube(1),
            plane: plane(Point3::ORIGIN, Vec3 { x: -1.0, y: -1.0, z: 0.0 }),
            area: 0.0,
            regions: 0,
            holes: 0,
        },
        Cut {
            name: "cube across x",
            mesh: cube(2),
            plane: plane(Point3 { x: 2.5, y: 0.0, z: 0.0 }, Vec3 { x: -1.0, y: 0.0, z: 0.0 }),
            area: 100.0,
            regions: 1,
            holes: 0,
        },
        Cut {
            name: "cube along its diagonal",
            mesh: cube(1),
            plane: plane(Point3 { x: 5.0, y: 5.0, z: 5.0 }, Vec3 { x: 1.0, y: 1.0, z: 0.0 }),
            area: 100.0 * 2.0_f64.sqrt(),
            regions: 1,
            holes: 0,
        },
        Cut {
            name: "tube across its axis",
            mesh: tube(&pipe),
            plane: plane(at_z(7.0), z),
            area: annulus,
            regions: 1,
            holes: 1,
        },
        Cut {
            name: "tube along its axis",
            mesh: tube(&pipe),
            plane: plane(Point3::ORIGIN, Vec3 { x: 1.0, y: 0.0, z: 0.0 }),
            area: 2.0 * 5.0 * 20.0,
            regions: 2,
            holes: 0,
        },
    ]
}

/// What is wrong with a cap, if anything.
fn faults(cut: &Cut, cap: &SectionCap) -> Vec<String> {
    let mut found = Vec::new();
    let area: f64 = cap.triangles.iter().map(|t| t.facet().area).sum();
    if (area - cut.area).abs() > 1e-6 * cut.area.max(1.0) {
        found.push(format!("{}: cap area {area}, expected {}", cut.name, cut.area));
    }
    let holes: usize = cap.regions.iter().map(|r| r.holes.len()).sum();
    if cap.regions.len() != cut.regions || holes != cut.holes {
        found.push(format!("{}: {} regions with {holes} holes", cut.name, cap.regions.len()));
    }
    if cap.open_chains != 0 || !cap.refused.is_empty() {
        found.push(format!("{}: {} open chains, refused {:?}", cut.name, cap.open_chains, cap.refused));
    }
    let off_plane = |t: &Triangle3| t.corners.iter().any(|p| cut.plane.depth(*p).abs() > 1e-9);
    let facing_back = |t: &Triangle3| t.area_vector().dot(cut.plane.normal.get()) <= 0.0;
    let wrong = cap.triangles.iter().filter(|t| off_plane(t) || facing_back(t)).count();
    if wrong > 0 {
        found.push(format!("{}: {wrong} cap triangles off the plane or facing against its normal", cut.name));
    }
    found
}

#[test]
fn every_section_of_the_table_gives_its_cap() {
    let mut failures = Vec::new();
    for cut in cuts() {
        let cap = cut.mesh.section(cut.plane);
        failures.extend(faults(&cut, &cap));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The cube with the triangles of one side (bottom 0, top 1, front 2, back 3, left 4, right 5) taken away.
fn cube_without(side: usize) -> Mesh {
    let whole = cube(1);
    let kept = whole.triangles().iter().enumerate().filter(|(k, _)| k / 2 != side).map(|(_, t)| *t).collect();
    Mesh::new(whole.vertices().to_vec(), kept).unwrap()
}

#[test]
fn an_open_mesh_reports_the_chains_it_could_not_close() {
    let across = Plane { origin: Point3 { x: 0.0, y: 0.0, z: 5.0 }, normal: Unit3::Z };
    let without_bottom = cube_without(0).section(across);
    let area: f64 = without_bottom.triangles.iter().map(|t| t.facet().area).sum();
    assert_eq!(without_bottom.open_chains, 0, "the cut through the four sides closes without the bottom");
    assert!((area - 100.0).abs() < 1e-9, "and caps the whole square: {area}");
    let without_front = cube_without(2).section(across);
    assert!(without_front.open_chains > 0, "a cube without its front leaves the slice open");
    assert!(without_front.triangles.is_empty(), "an open slice has no cap: {without_front:?}");
}

/// A prism 10 long along X whose end is an L in the plane of Y and Z: the foot 10 wide for Y in -10 .. 0 and Z in
/// 0 .. 10, the top 20 wide for Y in -10 .. 10 and Z in 10 .. 20. Its inner wall, Y = 0 for Z in 0 .. 10, has the
/// foot below it and the overhang of the top above it.
fn ell() -> Mesh {
    // the outline of the L, counterclockwise seen from +X, a corner at every place a quadrilateral of it ends
    let outline =
        [(-10.0, 0.0), (0.0, 0.0), (0.0, 10.0), (10.0, 10.0), (10.0, 20.0), (0.0, 20.0), (-10.0, 20.0), (-10.0, 10.0)];
    let mut verts = Vec::new();
    for x in [0.0, 10.0] {
        verts.extend(outline.iter().map(|&(y, z)| Point3 { x, y, z }));
    }
    let n = u32::try_from(outline.len()).expect("a count");
    let mut corners: Vec<[u32; 3]> = Vec::new();
    for k in 0..n {
        let next = (k + 1) % n;
        corners.push([k, next, next + n]);
        corners.push([k, next + n, k + n]);
    }
    // the three quadrilaterals of each end: foot, top left, top right
    for quad in [[0, 1, 2, 7], [7, 2, 5, 6], [2, 3, 4, 5]] {
        corners.push([quad[0], quad[2], quad[1]]);
        corners.push([quad[0], quad[3], quad[2]]);
        corners.push([quad[0] + n, quad[1] + n, quad[2] + n]);
        corners.push([quad[0] + n, quad[2] + n, quad[3] + n]);
    }
    Mesh::new(verts, corners.into_iter().map(Triangle::from).collect()).expect("the prism")
}

/// A PLANE THROUGH A FACE WITH THE BODY ON BOTH SIDES OF IT: the plane Y = 0 holds the inner wall of the L, the foot
/// stands below it and the overhang above it. Cut exactly, the slice is ambiguous; a hair aside it closes, the top
/// alone (100 mm^2) on the side of the overhang or the top and the foot (200 mm^2) on the side of the foot.
#[test]
fn a_plane_through_a_face_with_the_body_on_both_sides_still_closes_its_cap() {
    let cap = ell().section(plane(Point3::ORIGIN, Vec3 { x: 0.0, y: 1.0, z: 0.0 }));
    let area: f64 = cap.triangles.iter().map(|t| t.facet().area).sum();
    assert_eq!(cap.open_chains, 0, "the slice is left open: {cap:?}");
    let near = |want: f64| (area - want).abs() < 1e-3;
    assert!(near(100.0) || near(200.0), "the cap covers {area} mm^2");
}
