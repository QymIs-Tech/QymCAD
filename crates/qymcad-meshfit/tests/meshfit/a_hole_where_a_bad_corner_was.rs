//! What is left once a corner that is not a number goes with its triangles: a hole inside a face, which the split
//! covers - every triangle in a region, the face still found on its surface. In the release a `NaN` corner reached the
//! preparation and its triangles were dropped there; here the mesh refuses such a corner at its own door
//! (`prepare_contract::a_corner_that_is_not_a_number_is_refused_before_recognition`), so this table hands the split
//! the mesh with those triangles already gone - the part of the release's answer that is the recognition's. Reported
//! behaviour: kept as slivers, the triangles round the corner had the regions read past their end ("index out of
//! bounds: the len is 6 but the index is 4294967295").

use qymcad_kernel_port::NeverStop;
use qymcad_math::Point3;
use qymcad_meshfit::{RecogniseSettings, SurfaceKind, TriangleKind, prepare_report};

use crate::shapes::{GridCube, classified, gridded_cube};
use crate::specimens::{Soup, cylinder, sphere};

/// A mesh with the triangles round one corner taken away, and what the split must still find.
struct Row {
    name: &'static str,
    soup: Soup,
    kind: SurfaceKind,
    regions_of_kind: u32,
    /// The corners of the hole the triangles leave.
    hole_corners: usize,
}

/// `soup` without the triangles round the first corner `pick` chooses.
fn holed(mut soup: Soup, pick: &dyn Fn(Point3) -> bool) -> Soup {
    let chosen: Vec<u32> = (0..soup.points.len())
        .filter_map(|slot| u32::try_from(slot).ok())
        .filter(|&index| pick(soup.corner(index)))
        .collect();
    soup.triangles.retain(|t| !t.iter().any(|index| chosen.contains(index)));
    soup
}

fn rows() -> [Row; 3] {
    // inside the top of a cube of 100 drawn 8 x 8: the corner at (37.5, 37.5, 100), six triangles round it
    let cube = gridded_cube(GridCube { cells: 8, push: 0.0, dent: 0.0 });
    let in_top = |p: Point3| (p.x - 37.5).abs() < 1e-9 && (p.y - 37.5).abs() < 1e-9 && (p.z - 100.0).abs() < 1e-9;
    // on the wall of the cylinder of 10 x 30: the corner at (10, 0, 15)
    let on_wall = |p: Point3| (p.x - 10.0).abs() < 1e-9 && p.y.abs() < 1e-9 && (p.z - 15.0).abs() < 1e-9;
    // on the ball of 15, off its poles: the first corner of its band, which no other corner repeats
    let ball = sphere(0.1);
    let first_in_band = (0..ball.points.len())
        .filter_map(|slot| u32::try_from(slot).ok())
        .map(|index| ball.corner(index))
        .find(|p| p.z.abs() < 5.0 && p.x.hypot(p.y) > 1.0)
        .unwrap_or(Point3::ORIGIN);
    let in_band = move |p: Point3| p.distance(first_in_band) < 1e-12;
    [
        Row { name: "cube", soup: holed(cube, &in_top), kind: SurfaceKind::Plane, regions_of_kind: 6, hole_corners: 6 },
        Row {
            name: "cylinder",
            soup: holed(cylinder(0.1), &on_wall),
            kind: SurfaceKind::Cylinder,
            regions_of_kind: 1,
            hole_corners: 6,
        },
        Row {
            name: "sphere",
            soup: holed(ball, &in_band),
            kind: SurfaceKind::Sphere,
            regions_of_kind: 1,
            hole_corners: 6,
        },
    ]
}

#[test]
fn a_hole_where_a_bad_corner_was_is_covered_by_the_regions_round_it() {
    let mut failures = Vec::new();
    for row in rows() {
        let shown = match classified(&row.soup, &RecogniseSettings::default()) {
            Ok(shown) => shown,
            Err(why) => {
                failures.push(format!("{}: {why}", row.name));
                continue;
            }
        };
        if shown.kinds.len() != row.soup.triangles.len() {
            failures.push(format!(
                "{}: {} kinds for {} triangles",
                row.name,
                shown.kinds.len(),
                row.soup.triangles.len()
            ));
        }
        let unplaced = shown.kinds.iter().filter(|k| matches!(k, TriangleKind::Dropped | TriangleKind::Mesh)).count();
        if unplaced != 0 {
            failures.push(format!("{}: {unplaced} triangles in no region on a surface", row.name));
        }
        if qymcad_meshfit::regions_of(&shown.counts, row.kind) != row.regions_of_kind {
            failures
                .push(format!("{}: {:?}, expected {} of {:?}", row.name, shown.counts, row.regions_of_kind, row.kind));
        }
        let report = row.soup.mesh().ok().and_then(|mesh| prepare_report(&mesh, &NeverStop).ok()).unwrap_or_default();
        let corners: Vec<usize> = report.holes.iter().map(|h| h.points.len()).collect();
        if corners != [row.hole_corners] {
            failures.push(format!("{}: holes of {corners:?} corners, expected one of {}", row.name, row.hole_corners));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
