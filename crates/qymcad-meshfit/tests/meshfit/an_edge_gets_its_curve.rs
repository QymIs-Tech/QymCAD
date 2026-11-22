//! The curve each edge runs along: a straight line or a circle where the two surfaces meet in one, and no circle
//! invented where they do not. A cube's edges are lines along its axes, a washer's are circles of 5 and 10 about Z, a
//! rounded bar's are tangent lines where a rounding leaves a flat side and circles of 2 about the corner spheres'
//! centres where it meets them, and the edge where a cylinder meets a sphere set 0.1 off its axis - a curve whose
//! height swings by 0.63 round the axis - is no circle. The halves a band wound round its axis is cut into, each on the
//! same cylinder, meet on no circle about it.

use qymcad_math::Point3;
use qymcad_meshfit::{
    EdgeCurve, EdgeEnds, EdgeSide, RecogniseSettings, RecognisedEdge, RecognisedFace, Recognition, SurfaceKind,
};

use crate::shapes::{
    BAR_ROUND, GridCube, bar_corner_centres, gridded_cube, knob_on_a_post, recognised, rounded_bar, washer, wound_band,
};

/// The corners an edge ends in.
fn ends(r: &Recognition, edge: &RecognisedEdge) -> Vec<Point3> {
    match edge.ends {
        EdgeEnds::Between { start, end } => [start, end].iter().filter_map(|v| r.vertices.get(*v).copied()).collect(),
        EdgeEnds::Closed => Vec::new(),
    }
}

#[test]
fn a_cube_edge_runs_along_a_straight_line() {
    let r = recognised(&gridded_cube(GridCube { cells: 10, push: 0.0, dent: 0.0 }), &RecogniseSettings::default())
        .expect("a recognition");
    let mut failures = Vec::new();
    if r.edges.len() != 12 {
        failures.push(format!("{} edges of the cube", r.edges.len()));
    }
    for (e, edge) in r.edges.iter().enumerate() {
        let EdgeCurve::Line(line) = &edge.curve else {
            failures.push(format!("edge {e} of the cube runs along {:?}", edge.curve));
            continue;
        };
        let d = line.direction.get();
        if ![d.x, d.y, d.z].iter().any(|c| (c.abs() - 1.0).abs() < 1e-9) {
            failures.push(format!("edge {e} runs along {d:?}, off every axis"));
        }
        let corners = ends(&r, edge);
        if corners.len() != 2 || corners.iter().any(|p| line.distance(*p) > 1e-6) {
            failures.push(format!("edge {e}: its corners {corners:?} lie off its line"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_washer_edge_is_a_circle() {
    let r = recognised(&washer(0.01), &RecogniseSettings::default()).expect("a recognition");
    let mut failures = Vec::new();
    let mut radii = Vec::new();
    for edge in &r.edges {
        let EdgeCurve::Circle(circle) = &edge.curve else {
            failures.push(format!("a washer's edge runs along {:?}", edge.curve));
            continue;
        };
        let centre = circle.centre();
        let about_z = (circle.axis().get().z.abs() - 1.0).abs() < 1e-6;
        let on_a_side = centre.z.abs() < 1e-6 || (centre.z - 4.0).abs() < 1e-6;
        if !about_z || !on_a_side || centre.x.hypot(centre.y) > 0.01 {
            failures.push(format!("a circle {circle:?}, not about Z on a flat side"));
        }
        radii.push(circle.radius().mm);
    }
    radii.sort_by(f64::total_cmp);
    let expected = [5.0, 5.0, 10.0, 10.0];
    if radii.len() != expected.len() || radii.iter().zip(expected).any(|(r, want)| (r - want).abs() > 0.01) {
        failures.push(format!("radii {radii:?}, not {expected:?}"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Where a rounding leaves a flat side the two meet tangent along a straight line; where it meets a corner's sphere,
/// along the sphere's great circle, of the rounding's radius about the sphere's centre.
#[test]
fn a_rounded_bar_edge_is_a_tangent_line_or_a_circle() {
    let centres = bar_corner_centres();
    let mut failures = Vec::new();
    for deflection in [0.1, 0.02] {
        let r = recognised(&rounded_bar(deflection), &RecogniseSettings::default()).expect("a recognition");
        let mut lines = 0;
        let mut circles = 0;
        for edge in &r.edges {
            match &edge.curve {
                EdgeCurve::Line(line) => {
                    lines += 1;
                    if ends(&r, edge).iter().any(|p| line.distance(*p) > 0.01) {
                        failures.push(format!("bar at {deflection}: the corners of a line lie off it"));
                    }
                }
                EdgeCurve::Circle(circle) => {
                    circles += 1;
                    let nearest = centres.iter().map(|c| c.distance(circle.centre())).fold(f64::MAX, f64::min);
                    if (circle.radius().mm - BAR_ROUND).abs() > 0.01 || nearest > 0.01 {
                        failures.push(format!("bar at {deflection}: {circle:?}, {nearest} off every corner centre"));
                    }
                }
                other @ (EdgeCurve::Ellipse(_) | EdgeCurve::Polyline | EdgeCurve::Through(_)) => {
                    failures.push(format!("bar at {deflection}: an edge along {other:?}"));
                }
            }
        }
        if lines != 24 || circles != 24 {
            failures.push(format!("bar at {deflection}: {lines} lines and {circles} circles, expected 24 and 24"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A SPHERE SET OFF A CYLINDER'S AXIS MEETS IT IN NO CIRCLE: the knob of 10.5 on the post of 10, its centre 0.1 off
/// the axis, near enough to be offered a circle. No circle fits the curve, and one taken unchecked would bend the edge:
/// the seam runs through its own points.
#[test]
fn a_sphere_off_the_axis_meets_a_cylinder_in_no_circle() {
    let r = recognised(&knob_on_a_post(0.02), &RecogniseSettings::default()).expect("a recognition");
    let kind = |f: usize| r.faces.get(f).and_then(RecognisedFace::kind);
    let between = |edge: &&RecognisedEdge| {
        let EdgeSide::Face(right) = edge.right else { return false };
        let pair = [kind(edge.left), kind(right)];
        pair.contains(&Some(SurfaceKind::Cylinder)) && pair.contains(&Some(SurfaceKind::Sphere))
    };
    let seams: Vec<&RecognisedEdge> = r.edges.iter().filter(between).collect();
    assert!(!seams.is_empty(), "no edge between the wall and the knob among {} faces", r.faces.len());
    for seam in seams {
        assert!(
            matches!(seam.curve, EdgeCurve::Through(_) | EdgeCurve::Polyline),
            "the wall meets the knob along {:?}, not through its points",
            seam.curve
        );
    }
}

#[test]
fn the_halves_of_a_band_wound_round_its_axis_meet_on_no_circle_about_it() {
    let r = recognised(&wound_band(), &RecogniseSettings::default()).expect("a recognition");
    let surface = |f: usize| match r.faces.get(f) {
        Some(RecognisedFace::Surface(face)) => Some(&face.surface),
        _ => None,
    };
    let mut halves = 0;
    let mut circles = Vec::new();
    for (e, edge) in r.edges.iter().enumerate() {
        let EdgeSide::Face(right) = edge.right else { continue };
        if let Some(left) = surface(edge.left)
            && surface(right) == Some(left)
        {
            halves += 1;
            if matches!(edge.curve, EdgeCurve::Circle(_)) {
                circles.push(format!("edge {e} between two faces of one surface runs along {:?}", edge.curve));
            }
        }
    }
    assert!(halves > 0, "the band was not cut into halves on one surface: {} faces", r.faces.len());
    assert!(circles.is_empty(), "{}", circles.join("\n"));
}
