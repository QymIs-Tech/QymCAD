//! The borders between faces: where no line, circle or ellipse fits one, it runs smooth between the two surfaces it
//! parts and not in the teeth of the triangles; and a corner of the solid stands on every curve that ends in it,
//! however the surfaces meeting there touch.

use qymcad_math::{Angle, Length, Plane, Point3};
use qymcad_meshfit::{EdgeCurve, EdgeEnds, EdgeSide, RecogniseSettings, RecognisedEdge, RecognisedFace, Recognition};

use crate::shapes::{radially_noisy, recognised, rounded_bar, sheet};

/// The greatest turn between two steps of a border drawn smooth, deg: a tooth of a triangle's side turns by 90 to 135.
const SMOOTH: f64 = 60.0;

/// What the meshes are recognised within, mm: what the window offers for a mesh of 30 to 110 mm.
const WITHIN: f64 = 0.01;

/// The settings of a mesh recognised within [`WITHIN`].
fn settings() -> RecogniseSettings {
    RecogniseSettings { within: Length::mm(WITHIN), ..RecogniseSettings::default() }
}

/// The greatest turn between neighbouring steps of `edge`, deg.
fn sharpest(edge: &RecognisedEdge) -> f64 {
    let ways: Vec<_> = edge.points.windows(2).map(|side| side[1] - side[0]).collect();
    ways.windows(2).map(|pair| pair[0].angle_to(pair[1])).map(Angle::to_degrees).fold(0.0, f64::max)
}

/// Whether both sides of `edge` are faces on surfaces.
fn between_surfaces(found: &Recognition, edge: &RecognisedEdge) -> bool {
    let EdgeSide::Face(right) = edge.right else { return false };
    [edge.left, right].iter().all(|&f| matches!(found.faces.get(f), Some(RecognisedFace::Surface(_))))
}

/// A flat that runs out into a bend: the line the bend begins at leans this much to the grid of the triangles, and it
/// bends to this radius there, mm.
#[derive(Clone, Copy, Debug)]
struct Bend {
    lean: f64,
    radius: f64,
}

/// A FLAT RUNNING OUT INTO A BEND ALONG A LINE ASLANT THE GRID: the triangles of the two part in teeth of a cell, and the
/// surfaces touch along a smooth line. Reported behaviour: the walls of a recognised handle have ragged edges.
#[test]
fn a_border_aslant_the_triangles_runs_smooth_between_its_surfaces() {
    let bends = [
        Bend { lean: 0.2, radius: 5.0 },
        Bend { lean: 0.4, radius: 5.0 },
        Bend { lean: 0.7, radius: 5.0 },
        Bend { lean: -0.7, radius: 4.0 },
        Bend { lean: 0.5, radius: 6.0 },
        Bend { lean: 0.3, radius: 6.0 },
        Bend { lean: 0.4, radius: 7.5 },
    ];
    let mut failures = Vec::new();
    for bend in bends {
        let height = |p: Point3| (p.x + bend.lean * p.y).max(0.0).powi(2) / (2.0 * bend.radius);
        let found = recognised(&sheet(20.0, 60, &height), &settings()).expect("a recognition");
        let borders: Vec<&RecognisedEdge> = found.edges.iter().filter(|edge| between_surfaces(&found, edge)).collect();
        if borders.is_empty() {
            failures.push(format!("GUARD: {bend:?} is one face with its flat"));
        }
        for edge in borders {
            let turn = sharpest(edge);
            if edge.curve == EdgeCurve::Polyline || turn > SMOOTH {
                failures.push(format!("{bend:?}: a border of {} points turns by {turn} deg", edge.points.len()));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// How far `p` stands off the curve of `edge`, for the curves that are a formula.
fn off_curve(edge: &RecognisedEdge, p: Point3) -> f64 {
    match &edge.curve {
        EdgeCurve::Line(line) => line.distance(p),
        EdgeCurve::Circle(circle) => {
            let up = Plane { origin: circle.centre(), normal: circle.axis() }.depth(p);
            let reach = p.distance(circle.centre());
            let across = (reach * reach - up * up).max(0.0).sqrt();
            (across - circle.radius().mm).hypot(up)
        }
        EdgeCurve::Ellipse(_) | EdgeCurve::Polyline | EdgeCurve::Through(_) => 0.0,
    }
}

/// EVERY CORNER ON THE CURVES THAT END IN IT, on roundings tangent to the flats beside them and on corners moved off
/// their surfaces: left where the surfaces alone put it, a corner of tangent surfaces slides along them - by up to
/// 0.44 mm on these bars - and the body spans the gap by its tolerance.
#[test]
fn a_corner_stands_on_every_curve_that_ends_in_it() {
    let mut failures = Vec::new();
    let mut looked = 0;
    for deflection in [0.05, 0.02, 0.005] {
        for moved in [0.0, 0.003, 0.006, 0.009] {
            let bar = radially_noisy(rounded_bar(deflection), moved);
            let found = recognised(&bar, &settings()).expect("a recognition");
            for edge in &found.edges {
                let EdgeEnds::Between { start, end } = edge.ends else { continue };
                for corner in [start, end] {
                    looked += 1;
                    let off = off_curve(edge, found.vertices[corner]);
                    if off > 3.0 * WITHIN {
                        failures
                            .push(format!("a bar at {deflection}, moved by {moved}: a corner {off} mm off its curve"));
                    }
                }
            }
        }
    }
    assert!(looked > 0, "GUARD: a rounded bar has corners");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
