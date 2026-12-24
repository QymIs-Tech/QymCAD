//! Preparing a mesh, read through `prepare_report`: a triangle soup welded back into the solid it was, windings turned
//! out however the file mixed them, the one hole of an open box with its four corners, triangles of no area dropped
//! without opening a hole, a flat triangle closing a T-junction mended, and a side three triangles share counted. The
//! cases `prepare_contract` already holds (a soup of the box, a third of its windings turned, a triangle missing,
//! repeated and collapsed triangles) are not repeated here.

use qymcad_kernel_port::NeverStop;
use qymcad_math::Point3;
use qymcad_meshfit::{Closure, PreparedReport, RecogniseSettings, SurfaceKind, prepare_report};

use crate::shapes::{classified, push_facing, regions};
use crate::specimens::{Soup, cuboid, cylinder, sphere};

/// The borders a prepared mesh must report.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holes {
    /// None: the solid is closed.
    None,
    /// One closed border of this many corners.
    One { corners: usize },
}

/// What preparing a row's mesh must report.
#[derive(Clone, Copy, Debug)]
struct Expected {
    dropped: u32,
    flipped: u32,
    non_manifold: u32,
    holes: Holes,
}

/// A mesh as a file brings it, and what preparing it must say.
struct Row {
    name: String,
    soup: Soup,
    expected: Expected,
}

/// What a sound closed solid reports, `flipped` windings turned.
fn sound(flipped: u32) -> Expected {
    Expected { dropped: 0, flipped, non_manifold: 0, holes: Holes::None }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// A solid of the rows, by name.
struct Solid {
    name: &'static str,
    soup: Soup,
}

fn solids() -> [Solid; 3] {
    [
        Solid { name: "box", soup: cuboid(1) },
        Solid { name: "cylinder", soup: cylinder(0.1) },
        Solid { name: "sphere", soup: sphere(0.1) },
    ]
}

/// Each solid as a soup of corners repeated per triangle, its windings mixed, and inside out.
fn windings() -> Vec<Row> {
    let mut rows = Vec::new();
    for Solid { name, soup } in solids() {
        rows.push(Row { name: format!("{name} as a soup"), soup: soup.unwelded(), expected: sound(0) });
        let mut mixed = soup.clone();
        let mut turned = 0;
        for (index, t) in mixed.triangles.iter_mut().enumerate() {
            if index % 3 == 1 {
                t.swap(1, 2);
                turned += 1;
            }
        }
        rows.push(Row { name: format!("{name} mixed"), soup: mixed.unwelded(), expected: sound(turned) });
        let mut inside_out = soup.clone();
        for t in &mut inside_out.triangles {
            t.swap(1, 2);
        }
        let all = count(inside_out.triangles.len());
        rows.push(Row { name: format!("{name} inside out"), soup: inside_out.unwelded(), expected: sound(all) });
    }
    rows
}

/// The box with its top (triangles 2 and 3 of `cuboid(1)`) taken away.
fn open_box() -> Soup {
    let mut soup = cuboid(1);
    soup.triangles.drain(2..4);
    soup
}

/// The box with three triangles of no area added: three corners on one line, two corners in one place, and a triangle
/// given twice.
fn with_degenerates() -> Soup {
    let mut soup = cuboid(1);
    let first = soup.triangles[0];
    let a = soup.corner(first[0]);
    let b = soup.corner(first[1]);
    let mid = soup.point(Point3::from_vec((a.to_vec() + b.to_vec()) * 0.5));
    soup.triangles.push([first[0], mid, first[1]]);
    soup.triangles.push([first[0], first[0], first[1]]);
    let fifth = soup.triangles[5];
    soup.triangles.push(fifth);
    soup
}

/// The box whose bottom has a corner in the middle of its edge from the origin along X while the side across that
/// edge uses the edge whole: the flat triangle of the edge and its middle closes the T-junction. Measured on a 3MF of printed gears: the file closes every T-junction
/// so, and each one dropped opened a hole in a sound gear - 38 dropped, 37 holes.
fn t_junction() -> Soup {
    let mut soup = cuboid(1);
    soup.triangles.drain(0..2);
    let down = qymcad_math::Vec3 { x: 0.0, y: 0.0, z: -1.0 };
    let origin = soup.point(Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let along = soup.point(Point3 { x: 40.0, y: 0.0, z: 0.0 });
    let across = soup.point(Point3 { x: 40.0, y: 20.0, z: 0.0 });
    let side = soup.point(Point3 { x: 0.0, y: 20.0, z: 0.0 });
    let middle = soup.point(Point3 { x: 20.0, y: 0.0, z: 0.0 });
    for corners in [[origin, middle, side], [middle, across, side], [middle, along, across]] {
        push_facing(&mut soup, corners, down);
    }
    soup.triangles.push([origin, along, middle]);
    soup
}

/// Three triangles on one side: which two belong together the mesh does not say.
fn three_on_a_side() -> Soup {
    let mut soup = Soup::default();
    let a = soup.point(Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let b = soup.point(Point3 { x: 10.0, y: 0.0, z: 0.0 });
    let up = soup.point(Point3 { x: 5.0, y: 5.0, z: 0.0 });
    let down = soup.point(Point3 { x: 5.0, y: -5.0, z: 0.0 });
    let off = soup.point(Point3 { x: 5.0, y: 0.0, z: 5.0 });
    soup.triangles = vec![[a, b, up], [b, a, down], [a, b, off]];
    soup
}

fn rows() -> Vec<Row> {
    let mut rows = windings();
    rows.push(Row {
        name: "open box".into(),
        soup: open_box(),
        expected: Expected { holes: Holes::One { corners: 4 }, ..sound(0) },
    });
    rows.push(Row {
        name: "degenerates".into(),
        soup: with_degenerates(),
        expected: Expected { dropped: 3, ..sound(0) },
    });
    rows.push(Row { name: "T-junction".into(), soup: t_junction(), expected: sound(0) });
    rows
}

/// What is wrong with a report, against what was expected.
fn wrong(report: &PreparedReport, expected: Expected) -> Vec<String> {
    let mut out = Vec::new();
    if report.dropped != expected.dropped {
        out.push(format!("dropped {}, expected {}", report.dropped, expected.dropped));
    }
    if report.flipped != expected.flipped {
        out.push(format!("turned {}, expected {}", report.flipped, expected.flipped));
    }
    if report.non_manifold != expected.non_manifold {
        out.push(format!("{} sides shared by three, expected {}", report.non_manifold, expected.non_manifold));
    }
    let holes_fine = match expected.holes {
        Holes::None => report.holes.is_empty(),
        Holes::One { corners } => {
            report.holes.len() == 1
                && report.holes.iter().all(|h| h.closure == Closure::Closed && h.points.len() == corners)
        }
    };
    if !holes_fine {
        out.push(format!("holes {:?}, expected {:?}", report.holes, expected.holes));
    }
    out
}

#[test]
fn a_mesh_is_prepared_into_the_solid_it_was() {
    let mut failures = Vec::new();
    for row in rows() {
        match row.soup.mesh() {
            Ok(mesh) => {
                let report = prepare_report(&mesh, &NeverStop).expect("not stopped");
                failures.extend(wrong(&report, row.expected).into_iter().map(|w| format!("{}: {w}", row.name)));
            }
            Err(refusal) => failures.push(format!("{}: no mesh: {refusal:?}", row.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The mended T-junction leaves the box its six planes and nothing else: kept as a sliver, it made no face in the
/// kernel, and two gears of the same file came back shells.
#[test]
fn a_mended_t_junction_leaves_the_box_whole() {
    let shown = classified(&t_junction(), &RecogniseSettings::default()).expect("a classification");
    assert_eq!(qymcad_meshfit::regions_of(&shown.counts, SurfaceKind::Plane), 6, "{:?}", shown.counts);
    assert_eq!(regions(&shown.counts), 6, "{:?}", shown.counts);
}

/// A side three triangles share is counted, and no triangle across it is dropped or given a neighbour by a guess.
#[test]
fn a_side_three_triangles_share_is_counted_not_guessed() {
    let mesh = three_on_a_side().mesh().expect("a mesh");
    let report = prepare_report(&mesh, &NeverStop).expect("not stopped");
    assert_eq!(report.non_manifold, 1, "{report:?}");
    assert_eq!(report.dropped, 0, "{report:?}");
}
