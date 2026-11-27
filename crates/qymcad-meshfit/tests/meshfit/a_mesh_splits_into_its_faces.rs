//! A mesh split into regions, each one face of the solid it was made from: a bar with every edge rounded (26 faces
//! tangent to their neighbours, so no angle between triangles tells them apart), a thread drawn as rings of narrow
//! bands, a wall under a knob set off its axis, a vaulted top, a cube, a flat disk with a round rim and a spherical
//! cap. The box, the cylinder, the cone, the sphere and the torus of `specimen_matrix` are not repeated here.

use qymcad_kernel_port::KindCounts;
use qymcad_meshfit::{EdgeEnds, RecogniseSettings, RecognisedFace, RecognisedSurface, SurfaceKind, TriangleKind};

use crate::shapes::{
    CAP_CENTRE, CAP_RADIUS, GridCube, KNOB_WALL, bar_part_at, classified, flat_disk, gridded_cube, knob_on_a_post,
    middle, recognised, regions, rounded_bar, spherical_cap, thread_as_rings, vaulted_box,
};
use crate::specimens::Soup;

/// A mesh and the regions of each kind it must split into.
struct Row {
    name: String,
    soup: Soup,
    expected: KindCounts,
}

fn rows() -> Vec<Row> {
    let mut rows = Vec::new();
    for deflection in [0.1, 0.01] {
        rows.push(Row {
            name: format!("rounded bar at {deflection}"),
            soup: rounded_bar(deflection),
            expected: KindCounts { plane: 6, cylinder: 12, sphere: 8, ..KindCounts::default() },
        });
    }
    // every band of the thread is narrow - a cone a few triangles wide, which a sphere through the same corners fits as
    // closely: a flank is a cone, not a sphere
    for deflection in [0.005, 0.001] {
        rows.push(Row {
            name: format!("thread as rings at {deflection}"),
            soup: thread_as_rings(deflection),
            expected: KindCounts { plane: 2, cylinder: 21, cone: 20, ..KindCounts::default() },
        });
    }
    for cells in [1, 10] {
        rows.push(Row {
            name: format!("cube of {cells} x {cells}"),
            soup: gridded_cube(GridCube { cells, push: 0.0, dent: 0.0 }),
            expected: KindCounts { plane: 6, ..KindCounts::default() },
        });
    }
    // every circle lies on endless spheres: a flat disk of 256 rim corners fitted a sphere of radius about 368
    rows.push(Row {
        name: "flat disk".into(),
        soup: flat_disk(),
        expected: KindCounts { plane: 1, ..KindCounts::default() },
    });
    rows.push(Row {
        name: "spherical cap".into(),
        soup: spherical_cap(),
        expected: KindCounts { sphere: 1, ..KindCounts::default() },
    });
    rows
}

#[test]
fn every_mesh_splits_into_the_faces_it_was_cut_from() {
    let mut failures = Vec::new();
    for row in rows() {
        match classified(&row.soup, &RecogniseSettings::default()) {
            Ok(shown) if shown.counts == row.expected => {}
            Ok(shown) => failures.push(format!("{}: {:?}, expected {:?}", row.name, shown.counts, row.expected)),
            Err(why) => failures.push(format!("{}: {why}", row.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every triangle of the rounded bar lies in a region of the kind of the face it was cut from: the planes, the
/// roundings and the corner spheres are known from where the triangle stands.
#[test]
fn every_triangle_of_the_rounded_bar_is_on_its_own_face() {
    let mut failures = Vec::new();
    for deflection in [0.1, 0.01] {
        let soup = rounded_bar(deflection);
        let shown = classified(&soup, &RecogniseSettings::default()).expect("a classification");
        for (t, got) in soup.triangles.iter().zip(&shown.kinds) {
            let expected = match bar_part_at(middle(&soup, *t)) {
                1 => SurfaceKind::Plane,
                2 => SurfaceKind::Cylinder,
                _ => SurfaceKind::Sphere,
            };
            if *got != TriangleKind::On(expected) {
                failures.push(format!("bar at {deflection}: a triangle about {:?} is {got:?}", middle(&soup, *t)));
            }
        }
    }
    assert!(failures.is_empty(), "{} triangles off their face:\n{}", failures.len(), failures.join("\n"));
}

/// A WALL UNDER A BOOLEAN IS ONE REGION, NOT STRIPS: the cylinder of 10 under the knob, meshed as long thin strips
/// up to the curve it meets the knob along, is one cylinder of 10.
#[test]
fn a_wall_under_a_knob_is_one_region() {
    let found = recognised(&knob_on_a_post(0.02), &RecogniseSettings::default()).expect("a recognition");
    let walls: Vec<f64> = found
        .faces
        .iter()
        .filter_map(|face| match face {
            RecognisedFace::Surface(face) => {
                if let RecognisedSurface::Cylinder(wall) = &face.surface {
                    Some(wall.radius().mm)
                } else {
                    None
                }
            }
            RecognisedFace::Mesh(_) => None,
        })
        .collect();
    assert!(
        walls.len() == 1 && walls.iter().all(|r| (r - KNOB_WALL).abs() < 0.01),
        "the wall came in {} cylinders of radii {walls:?} among {} faces",
        walls.len(),
        found.faces.len()
    );
}

/// A VAULT IS ONE REGION ON ONE SURFACE: the triangles of the box's top all go to one fitted wall, not to strips of
/// the cylinders that lie along it a little way each.
#[test]
fn a_vault_is_one_region_on_one_fitted_wall() {
    let cells = 60;
    let shown = classified(&vaulted_box(cells), &RecogniseSettings::default()).expect("a classification");
    let top = 2 * cells * cells;
    let off = shown.kinds.iter().take(top).filter(|k| **k != TriangleKind::On(SurfaceKind::Free)).count();
    assert!(
        off == 0 && shown.counts.free == 1,
        "the vault: {off} of {top} triangles off a free form; {:?}",
        shown.counts
    );
    assert_eq!(regions(&shown.counts), 6, "the vaulted box: {:?}", shown.counts);
}

/// A CUBE HAS SIX FLAT FACES OF ITS AREA, TWO SQUARE TO EACH AXIS: a cube of side 100 drawn as two triangles a face
/// is recognised as six planes, each of 10 000 mm^2, two square to X, two to Y and two to Z.
/// The normal of a plane fitted to corners takes no side; the side a face looks to
/// is the winding of its triangles, kept when the kernel sews it.
#[test]
fn a_cube_has_six_flat_faces_of_its_area_two_square_to_each_axis() {
    let found = recognised(&gridded_cube(GridCube { cells: 1, push: 0.0, dent: 0.0 }), &RecogniseSettings::default())
        .expect("a recognition");
    let mut normals = Vec::new();
    let mut failures = Vec::new();
    for face in &found.faces {
        match face {
            RecognisedFace::Surface(face) => match &face.surface {
                RecognisedSurface::Plane(plane) => {
                    if (face.region_area - 10_000.0).abs() > 1e-6 {
                        failures.push(format!("a face of {} mm^2, not 10 000", face.region_area));
                    }
                    normals.push(plane.normal.get());
                }
                other @ (RecognisedSurface::Cylinder(_)
                | RecognisedSurface::Cone(_)
                | RecognisedSurface::Sphere(_)
                | RecognisedSurface::Torus(_)
                | RecognisedSurface::Helix(_)
                | RecognisedSurface::RoundHelix(_)
                | RecognisedSurface::Coil(_)
                | RecognisedSurface::Spline(_)
                | RecognisedSurface::Free(_)) => failures.push(format!("a face of the cube on {other:?}")),
            },
            RecognisedFace::Mesh(patch) => failures.push(format!("{} triangles left as mesh", patch.triangles.len())),
        }
    }
    let ways = [
        qymcad_math::Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        qymcad_math::Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 1.0 },
    ];
    for way in ways {
        let faced = normals.iter().filter(|n| n.dot(way).abs() > 0.99).count();
        if faced != 2 {
            failures.push(format!("{faced} faces lie square to {way:?}, not 2"));
        }
    }
    if normals.len() != 6 {
        failures.push(format!("{} flat faces, not 6", normals.len()));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The top of the cube is bounded by one loop of four edges between four corners: its outline is a square.
#[test]
fn the_top_of_a_cube_is_bounded_by_a_square() {
    let found = recognised(&gridded_cube(GridCube { cells: 1, push: 0.0, dent: 0.0 }), &RecogniseSettings::default())
        .expect("a recognition");
    let top = found.faces.iter().find_map(|face| match face {
        RecognisedFace::Surface(face) => {
            let flat_on_top =
                matches!(&face.surface, RecognisedSurface::Plane(plane) if plane.normal.get().z.abs() > 0.99);
            (flat_on_top && face.inside.z > 50.0).then_some(face)
        }
        RecognisedFace::Mesh(_) => None,
    });
    let top = top.expect("the top of the cube");
    assert_eq!(top.loops.len(), 1, "the top bounded by {} loops", top.loops.len());
    let mut corners = Vec::new();
    for used in top.loops.iter().flat_map(|l| l.uses.iter()) {
        if let Some(EdgeEnds::Between { start, end }) = found.edges.get(used.edge).map(|e| e.ends) {
            corners.extend([start, end]);
        }
    }
    corners.sort_unstable();
    corners.dedup();
    assert_eq!(top.loops[0].uses.len(), 4, "the top has {} edges", top.loops[0].uses.len());
    let square = corners.iter().filter_map(|&v| found.vertices.get(v)).all(|p| {
        let at = |c: f64| c.abs() < 1e-6 || (c - 100.0).abs() < 1e-6;
        at(p.x) && at(p.y) && (p.z - 100.0).abs() < 1e-6
    });
    assert!(corners.len() == 4 && square, "the top's corners {corners:?} are no square of the cube");
}

/// A SPHERICAL CAP IS A SPHERE: the cap of 60 deg of a sphere of 50 about (3, -4, 5) comes back that sphere.
#[test]
fn a_spherical_cap_is_its_sphere() {
    let found = recognised(&spherical_cap(), &RecogniseSettings::default()).expect("a recognition");
    let spheres: Vec<String> = found
        .faces
        .iter()
        .filter_map(|face| match face {
            RecognisedFace::Surface(face) => match &face.surface {
                RecognisedSurface::Sphere(ball)
                    if ball.centre.distance(CAP_CENTRE) < 1e-6 && (ball.radius.mm - CAP_RADIUS).abs() < 1e-6 =>
                {
                    None
                }
                other @ (RecognisedSurface::Plane(_)
                | RecognisedSurface::Cylinder(_)
                | RecognisedSurface::Cone(_)
                | RecognisedSurface::Sphere(_)
                | RecognisedSurface::Torus(_)
                | RecognisedSurface::Helix(_)
                | RecognisedSurface::RoundHelix(_)
                | RecognisedSurface::Coil(_)
                | RecognisedSurface::Spline(_)
                | RecognisedSurface::Free(_)) => Some(format!("{other:?}")),
            },
            RecognisedFace::Mesh(patch) => Some(format!("{} triangles as mesh", patch.triangles.len())),
        })
        .collect();
    assert!(found.faces.len() == 1 && spheres.is_empty(), "the cap came back {} faces: {spheres:?}", found.faces.len());
}
