//! A mesh of a known body comes back as that body's faces: few smooth faces, not mosaics, every edge between two of
//! them, its curves the ones the surfaces meet in. What the kernel makes of them - the volume, the sewing, a sheet or
//! a solid - is the kernel's to check; here every face is built as its region says (`Exact`), and the recognition is
//! read: the faces of a cube, a washer, a rounded bar, the ellipse of a slanted cut, a narrow conical band, a noisy
//! wall at a tolerance above its noise, a triangle too small for its normal, a dent, and a spring.
//!
//! `a_torus_mesh_becomes_the_torus` is held by `specimen_matrix`.

use qymcad_kernel_port::KindCounts;
use qymcad_math::{Point3, Relative};
use qymcad_meshfit::{EdgeCurve, EdgeSide, RecogniseSettings, RecognisedFace, RecognisedSurface};

use crate::shapes::{
    GridCube, SLANT_DEG, chamfered_washer, classified, gridded_cube, radially_noisy, recognised, regions, rounded_bar,
    slanted_post, spring, washer,
};
use crate::specimen_matrix::counted;
use crate::specimens::{Soup, cylinder};

/// A tolerance a hundred times the one a mesh gives: the number a person gives the recognition for a scan.
fn wide() -> RecogniseSettings {
    RecogniseSettings { tolerance_factor: Relative::of(100.0), ..RecogniseSettings::default() }
}

/// A body's mesh and the faces it must come back as.
struct Row {
    name: String,
    soup: Soup,
    expected: KindCounts,
}

fn rows() -> Vec<Row> {
    let mut rows = vec![
        Row {
            name: "cube".into(),
            soup: gridded_cube(GridCube { cells: 10, push: 0.0, dent: 0.0 }),
            expected: KindCounts { plane: 6, ..KindCounts::default() },
        },
        Row {
            name: "washer".into(),
            soup: washer(0.01),
            expected: KindCounts { plane: 2, cylinder: 2, ..KindCounts::default() },
        },
        Row {
            name: "slanted post".into(),
            soup: slanted_post(0.01),
            expected: KindCounts { plane: 2, cylinder: 1, ..KindCounts::default() },
        },
        // a chamfer 0.71 wide round a radius of 9.75: the flanges of a screw are such bands, and they came in as
        // spheres
        Row {
            name: "chamfered washer".into(),
            soup: chamfered_washer(0.01),
            expected: KindCounts { plane: 2, cylinder: 2, cone: 1, ..KindCounts::default() },
        },
    ];
    for deflection in [0.1, 0.02] {
        rows.push(Row {
            name: format!("rounded bar at {deflection}"),
            soup: rounded_bar(deflection),
            expected: KindCounts { plane: 6, cylinder: 12, sphere: 8, ..KindCounts::default() },
        });
    }
    rows
}

#[test]
fn a_mesh_of_a_known_body_comes_back_as_its_faces() {
    let mut failures = Vec::new();
    for row in rows() {
        match recognised(&row.soup, &RecogniseSettings::default()) {
            Ok(found) => {
                let got = counted(&found.faces);
                if got != row.expected {
                    failures.push(format!("{}: {got:?}, expected {:?}", row.name, row.expected));
                }
                if found.edges.iter().any(|e| e.right == EdgeSide::Open) || found.broken_walks != 0 {
                    failures.push(format!("{}: open edges or {} walks cut short", row.name, found.broken_walks));
                }
            }
            Err(why) => failures.push(format!("{}: {why}", row.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A PLANE ACROSS A CYLINDER AT A SLANT MEETS IT IN AN ELLIPSE, and the edge is that ellipse, not a curve through the
/// mesh's points: half axes 10 / cos 30 = 11.547 and 10.
#[test]
fn a_slanted_cut_of_a_cylinder_is_an_ellipse() {
    let found = recognised(&slanted_post(0.01), &RecogniseSettings::default()).expect("a recognition");
    let major = 10.0 / SLANT_DEG.to_radians().cos();
    let ellipses: Vec<String> = found
        .edges
        .iter()
        .filter_map(|e| if let EdgeCurve::Ellipse(ellipse) = &e.curve { Some(ellipse) } else { None })
        .filter(|ellipse| (ellipse.major.mm - major).abs() > 0.01 || (ellipse.minor.mm - 10.0).abs() > 0.01)
        .map(|ellipse| format!("{ellipse:?}"))
        .collect();
    let any = found.edges.iter().any(|e| matches!(e.curve, EdgeCurve::Ellipse(_)));
    let curves: Vec<String> = found.edges.iter().map(|e| format!("{:?}", e.curve)).collect();
    assert!(any && ellipses.is_empty(), "the slanted top is no ellipse of {major} and 10: {ellipses:?}; {curves:?}");
}

/// A NOISY MESH AT A TOLERANCE ABOVE ITS NOISE FALLS INTO ITS OWN FACES: the cylinder of 10 x 30 with its corners moved
/// along the radius by up to 0.02 is, at a hundred times the tolerance, two caps and one wall of 10.
#[test]
fn a_noisy_mesh_at_a_wider_tolerance_falls_into_its_faces() {
    let found = recognised(&radially_noisy(cylinder(0.05), 0.02), &wide()).expect("a recognition");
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
    let fine = found.faces.len() == 3 && walls.len() == 1 && walls.iter().all(|r| (r - 10.0).abs() < 0.02);
    assert!(fine, "the noisy cylinder is {:?}, walls {walls:?}", counted(&found.faces));
}

/// A NARROW CONICAL BAND IS A CONE: the chamfer of the washer is one cone of half angle 45 deg.
#[test]
fn a_narrow_conical_band_is_a_cone() {
    let found = recognised(&chamfered_washer(0.01), &RecogniseSettings::default()).expect("a recognition");
    let cones: Vec<f64> = found
        .faces
        .iter()
        .filter_map(|face| match face {
            RecognisedFace::Surface(face) => {
                if let RecognisedSurface::Cone(cone) = &face.surface {
                    Some(cone.half_angle.to_degrees())
                } else {
                    None
                }
            }
            RecognisedFace::Mesh(_) => None,
        })
        .collect();
    let fine = found.faces.len() == 5 && cones.len() == 1 && cones.iter().all(|a| (a - 45.0).abs() < 0.1);
    assert!(fine, "the chamfered washer is {:?}, cones {cones:?}", counted(&found.faces));
}

/// The cube of 10 whose top is a fan round a triangle of sides 0.017 in its middle, one corner of it raised 0.008 -
/// under a hundred times the tolerance, yet enough to turn that triangle's normal 28 deg.
fn cube_with_a_tiny_triangle() -> Soup {
    let side = 0.0173 / 3.0_f64.sqrt();
    let points = vec![
        Point3 { x: 0.0, y: 0.0, z: 0.0 },
        Point3 { x: 10.0, y: 0.0, z: 0.0 },
        Point3 { x: 10.0, y: 10.0, z: 0.0 },
        Point3 { x: 0.0, y: 10.0, z: 0.0 },
        Point3 { x: 0.0, y: 0.0, z: 10.0 },
        Point3 { x: 10.0, y: 0.0, z: 10.0 },
        Point3 { x: 10.0, y: 10.0, z: 10.0 },
        Point3 { x: 0.0, y: 10.0, z: 10.0 },
        Point3 { x: 5.0, y: 5.0 - side, z: 10.008 },
        Point3 { x: 5.0 + side * 0.866, y: 5.0 + side * 0.5, z: 10.0 },
        Point3 { x: 5.0 - side * 0.866, y: 5.0 + side * 0.5, z: 10.0 },
    ];
    let mut triangles = vec![[0, 2, 1], [0, 3, 2], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5]];
    triangles.extend([[2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]]);
    triangles.extend([[4, 5, 8], [5, 9, 8], [5, 6, 9], [6, 10, 9], [6, 7, 10], [7, 8, 10], [7, 4, 8], [8, 9, 10]]);
    Soup { points, triangles }
}

/// A TRIANGLE TOO SMALL TO CARRY A NORMAL JOINS THE SURFACE ITS CORNERS LIE ON: it stood alone, a region of one
/// triangle, as 1 677 of them stood on a screw at that tolerance. The cube is its six faces.
#[test]
fn a_triangle_too_small_for_its_normal_joins_its_surface() {
    let shown = classified(&cube_with_a_tiny_triangle(), &wide()).expect("a classification");
    assert_eq!(regions(&shown.counts), 6, "the cube is not its six faces: {:?}", shown.counts);
}

/// A DENT IN A FLAT FACE LEAVES THE BODY WHOLE: the cube of 100 drawn 10 x 10, the middle corner of its top pushed
/// 0.02 in - past the tolerance, the way noise leaves a mesh. Whatever surface the triangles round it fit, every edge
/// between the faces is met from both sides, for the kernel to sew a solid.
#[test]
fn a_dent_in_a_flat_face_leaves_the_recognition_closed() {
    let found = recognised(&gridded_cube(GridCube { cells: 10, push: 0.0, dent: 0.02 }), &RecogniseSettings::default())
        .expect("a recognition");
    let open = found.edges.iter().filter(|e| e.right == EdgeSide::Open).count();
    assert!(
        open == 0 && found.broken_walks == 0,
        "{open} open edges, {} walks cut short: {:?}",
        found.broken_walks,
        counted(&found.faces)
    );
    assert!(counted(&found.faces).plane >= 6, "the dented cube lost a side: {:?}", counted(&found.faces));
}

/// A SPRING OF ROUND WIRE COMES BACK A TUBE, not a mosaic: a few faces, the wire one coil.
#[test]
fn a_spring_of_round_wire_comes_back_a_tube() {
    let found = recognised(&spring(), &RecogniseSettings::default()).expect("a recognition");
    let got = counted(&found.faces);
    assert!(found.faces.len() < 10 && got.coil >= 1 && got.mesh == 0, "the spring came back {got:?}");
}
