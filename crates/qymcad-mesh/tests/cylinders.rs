//! The reading of a cylindrical face or a rim on a generated tube: radius, hole or shaft, the way along the axis,
//! the span and the side of the body, and the refusals where there is no cylinder to read.

use qymcad_math::{AxisLine, Length, Point3, Unit3};
use qymcad_mesh::cylinders::{Around, CylinderReading, CylinderRefusal, CylinderSide, analyse};
use qymcad_mesh::{Mesh, TriangleIndex};
use qymcad_phrase::{MessageKey, Said};

#[path = "common/tube.rs"]
mod common_tube;
#[path = "common/joined.rs"]
mod joined;
#[path = "common/walls.rs"]
mod walls;

#[path = "cylinders/cylinder_readings.rs"]
mod cylinder_readings;

const SEGMENTS: u32 = 48;
const OUTER: f64 = 10.0;
const INNER: f64 = 5.0;
const HEIGHT: f64 = 20.0;

/// The tube about Z from z = 0 to [`HEIGHT`], wound outward: the outer wall's triangles are places `0 .. 2 SEGMENTS`,
/// the inner wall's the next `2 SEGMENTS`, then the two ends'.
fn tube() -> Mesh {
    common_tube::tube(&common_tube::Tube { outer: OUTER, inner: INNER, height: HEIGHT, segments: SEGMENTS })
}

fn outer_wall() -> Vec<TriangleIndex> {
    (0..2 * SEGMENTS).map(TriangleIndex::new).collect()
}

fn inner_wall() -> Vec<TriangleIndex> {
    (2 * SEGMENTS..4 * SEGMENTS).map(TriangleIndex::new).collect()
}

/// The Z axis through the rim at height `z`.
fn axis_at(z: f64) -> AxisLine {
    AxisLine { origin: Point3 { x: 0.0, y: 0.0, z }, direction: Unit3::Z }
}

/// What a reading must say.
struct Expected {
    radius: f64,
    side: CylinderSide,
    along: Unit3,
    span: f64,
    into_material: Unit3,
}

/// A face or rim and its reading.
struct Reads<'a> {
    name: &'static str,
    around: Around<'a>,
    want: Expected,
}

/// A face or rim with no reading, and why.
struct Fails<'a> {
    name: &'static str,
    around: Around<'a>,
    why: CylinderRefusal,
}

fn agrees(got: &CylinderReading, want: &Expected) -> bool {
    (got.radius.mm - want.radius).abs() < 1e-9
        && got.spread.share < 1e-9
        && got.side == want.side
        && got.along.get().dot(want.along.get()) > 1.0 - 1e-12
        && (got.span.mm - want.span).abs() < 1e-9
        && got.into_material.get().dot(want.into_material.get()) > 1.0 - 1e-12
}

#[test]
fn every_face_and_rim_of_the_tube_reads_as_its_cylinder() {
    let mesh = tube();
    let outer = outer_wall();
    let inner = inner_wall();
    let up = Unit3::Z;
    let down = up.reversed();
    let rows = [
        Reads {
            name: "outer wall from its bottom rim",
            around: Around::Face { triangles: &outer, axis: axis_at(0.0) },
            want: Expected { radius: OUTER, side: CylinderSide::Shaft, along: up, span: HEIGHT, into_material: up },
        },
        Reads {
            name: "outer wall from its top rim",
            around: Around::Face { triangles: &outer, axis: axis_at(HEIGHT) },
            want: Expected { radius: OUTER, side: CylinderSide::Shaft, along: down, span: HEIGHT, into_material: down },
        },
        Reads {
            name: "inner wall from its bottom rim",
            around: Around::Face { triangles: &inner, axis: axis_at(0.0) },
            want: Expected { radius: INNER, side: CylinderSide::Hole, along: up, span: HEIGHT, into_material: up },
        },
        Reads {
            name: "inner rim at the top, no face",
            around: Around::Rim { axis: axis_at(HEIGHT), radius: Length::mm(INNER) },
            want: Expected { radius: INNER, side: CylinderSide::Hole, along: down, span: HEIGHT, into_material: down },
        },
        Reads {
            name: "outer rim at the bottom, no face",
            around: Around::Rim { axis: axis_at(0.0), radius: Length::mm(OUTER) },
            want: Expected { radius: OUTER, side: CylinderSide::Shaft, along: up, span: HEIGHT, into_material: up },
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        match analyse(&mesh, row.around) {
            Ok(got) if agrees(&got, &row.want) => {}
            other => failures.push(format!("{}: {other:?}", row.name)),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn where_there_is_no_cylinder_to_read_the_reason_is_given() {
    let mesh = tube();
    let outer = outer_wall();
    let stray = [TriangleIndex::new(10_000)];
    let triangles = mesh.triangles().len();
    let rows = [
        Fails {
            name: "a rim of a radius the tube does not have",
            around: Around::Rim { axis: axis_at(0.0), radius: Length::mm(7.5) },
            why: CylinderRefusal::TooFewTriangles { found: 0 },
        },
        Fails {
            name: "a rim of no radius",
            around: Around::Rim { axis: axis_at(0.0), radius: Length::mm(0.0) },
            why: CylinderRefusal::OnTheAxis,
        },
        Fails {
            name: "a face naming a triangle the mesh lacks",
            around: Around::Face { triangles: &stray, axis: axis_at(0.0) },
            why: CylinderRefusal::TriangleOutOfRange { triangle: 10_000, triangles },
        },
        Fails {
            name: "a rim halfway along the face",
            around: Around::Face { triangles: &outer, axis: axis_at(HEIGHT / 2.0) },
            why: CylinderRefusal::NoLength,
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let why = row.why;
        let got = analyse(&mesh, row.around);
        if got.as_ref().err() != Some(&why) {
            failures.push(format!("{}: expected {why:?}, got {got:?}", row.name));
        }
        let MessageKey::Builtin(key) = why.phrase().key else { panic!("{why:?} speaks with a plugin's key") };
        assert!(key.as_str().starts_with("mesh-cylinder-"), "{why:?}: {}", key.as_str());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
