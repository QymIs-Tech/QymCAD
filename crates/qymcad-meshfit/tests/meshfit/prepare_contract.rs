//! Preparing a mesh, seen through what a recognition reports: a corrupted mesh - a corner that is not a number,
//! corners repeated per triangle, windings mixed, holes, repeated and collapsed triangles - comes out with every
//! corner finite, every surviving triangle in exactly one region, and the report saying what was found.

use qymcad_math::Point3;
use qymcad_mesh::MeshRefusal;
use qymcad_meshfit::{Closure, RecogniseRefusal, RecogniseSettings, SurfaceKind, TriangleKind, classify, recognise};

use crate::specimens::{Counting, Exact, Soup, cuboid};

/// How a sound box is corrupted, and what the report must then say.
struct Row {
    name: &'static str,
    soup: Soup,
    dropped: u32,
    flipped: u32,
    holes: usize,
    planes: u32,
}

fn rows() -> Vec<Row> {
    let sound = cuboid(3);
    let total = sound.triangles.len();
    let mut flipped = sound.clone();
    for t in flipped.triangles.iter_mut().step_by(3) {
        t.swap(1, 2);
    }
    let turned = u32::try_from(total.div_ceil(3)).unwrap_or(0);
    let mut holed = sound.clone();
    holed.triangles.remove(7);
    let mut repeated = sound.clone();
    let copies: Vec<[u32; 3]> = repeated.triangles.iter().take(4).copied().collect();
    repeated.triangles.extend(copies);
    let mut collapsed = sound.clone();
    let first = collapsed.triangles[0];
    collapsed.triangles.push([first[0], first[0], first[1]]);
    collapsed.triangles.push([first[1], first[2], first[2]]);
    vec![
        Row { name: "sound", soup: sound.clone(), dropped: 0, flipped: 0, holes: 0, planes: 6 },
        Row {
            name: "every corner repeated per triangle",
            soup: sound.unwelded(),
            dropped: 0,
            flipped: 0,
            holes: 0,
            planes: 6,
        },
        Row { name: "a third of the windings turned", soup: flipped, dropped: 0, flipped: turned, holes: 0, planes: 6 },
        Row { name: "a triangle missing", soup: holed, dropped: 0, flipped: 0, holes: 1, planes: 6 },
        Row { name: "four triangles repeated", soup: repeated, dropped: 4, flipped: 0, holes: 0, planes: 6 },
        Row { name: "two triangles collapsed", soup: collapsed, dropped: 2, flipped: 0, holes: 0, planes: 6 },
    ]
}

#[test]
fn a_corrupted_mesh_is_prepared_into_finite_regions_and_said_what_was_found() {
    let mut failures = Vec::new();
    for row in rows() {
        let mesh = row.soup.mesh().expect("the rows keep every corner finite");
        let found =
            recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &Counting::never()).expect("a recognition");
        let report = &found.prepared;
        if report.dropped != row.dropped {
            failures.push(format!("{}: dropped {} triangles, expected {}", row.name, report.dropped, row.dropped));
        }
        if report.flipped != row.flipped {
            failures.push(format!("{}: turned {} windings, expected {}", row.name, report.flipped, row.flipped));
        }
        if report.holes.len() != row.holes || report.holes.iter().any(|h| h.closure != Closure::Closed) {
            failures.push(format!("{}: holes {:?}, expected {} closed", row.name, report.holes, row.holes));
        }
        if found.vertices.iter().chain(found.edges.iter().flat_map(|e| e.points.iter())).any(|p| !p.is_finite()) {
            failures.push(format!("{}: a corner or an edge point is not finite", row.name));
        }
        let planes = found.faces.iter().filter(|f| f.kind() == Some(SurfaceKind::Plane)).count();
        if u32::try_from(planes).ok() != Some(row.planes) {
            failures.push(format!("{}: {planes} planes, expected {}", row.name, row.planes));
        }
        let classified = classify(&mesh, &RecogniseSettings::default(), &Counting::never()).expect("a classification");
        let dropped = classified.kinds.iter().filter(|k| **k == TriangleKind::Dropped).count();
        if u32::try_from(dropped).ok() != Some(row.dropped) {
            failures.push(format!("{}: {dropped} triangles shown dropped, the report says {}", row.name, row.dropped));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A corner that is not a number never reaches the recognition: the mesh refuses it at its door. An ASCII STL may
/// write `NaN`, and it parses.
#[test]
fn a_corner_that_is_not_a_number_is_refused_before_recognition() {
    let mut soup = cuboid(1);
    soup.points[3] = Point3 { x: f64::NAN, y: 0.0, z: 0.0 };
    assert_eq!(soup.mesh(), Err(MeshRefusal::VertexNotFinite { vertex: 3 }));
}

/// A mesh whose every triangle is collapsed has nothing to recognise, and says so with the count.
#[test]
fn a_mesh_of_collapsed_triangles_is_refused_with_the_count() {
    let mut soup = cuboid(1);
    soup.triangles = vec![[0, 0, 1], [2, 2, 2]];
    let mesh = soup.mesh().expect("indices in range");
    let refused = recognise(&mesh, &RecogniseSettings::default(), &Exact, None, &Counting::never());
    assert_eq!(refused.err(), Some(RecogniseRefusal::NothingLeft { dropped: 2 }));
}
