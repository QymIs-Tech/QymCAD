//! `Curve::meet` by the sketch's stitch (`MeetReach::Stitch`) against what the sketch finds: two lines on one straight
//! never meet, nor two arcs of one circle, a line touches a circle only within the stitch of 1e-7 mm, a place holds within
//! ten stitches of each curve; the same pairs by
//! the touch distance (`MeetReach::Touch`) keep what the regions find; and `Curve::nearest` at the places a sketch reads
//! it most finely (a line of no length, the bottom of the distance along an ellipse).

use qymcad_curve2::{Arc2, Curve, EllipseArc2, MeetReach, Segment2, Sweep};
use qymcad_math::{Angle, Point2, Vec2};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::circle;

/// A line between two points.
fn line(ends: [Point2; 2]) -> Curve {
    Curve::Line(Segment2 { from: ends[0], to: ends[1] })
}

/// A point of the plane.
macro_rules! at {
    ($x:expr, $y:expr) => {
        Point2 { x: $x, y: $y }
    };
}

/// Where an arc starts and how far it turns, in degrees.
#[derive(Clone, Copy)]
struct Turn {
    start: f64,
    sweep: f64,
}

/// An arc about `centre` turning as `turn` says.
fn arc(centre: Point2, radius: f64, turn: Turn) -> Curve {
    let Turn { start, sweep } = turn;
    Curve::Round(Arc2 { centre, radius, start: Angle::degrees(start), sweep: Sweep::Part(Angle::degrees(sweep)) })
}

/// A case of meeting: what is asked, the two curves, how many places the sketch finds and how many the touch distance
/// finds.
struct MeetRow {
    what: &'static str,
    first: Curve,
    second: Curve,
    places: usize,
    touching: usize,
}

/// The failures, said together.
fn report(failures: &[String]) {
    assert!(failures.is_empty(), "{} of the cases fail:\n{}", failures.len(), failures.join("\n"));
}

/// The pairs a sketch meets, by its stitch and by the touch distance.
fn meet_rows() -> [MeetRow; 11] {
    [
        MeetRow {
            what: "two lines on one straight sharing an end",
            first: line([at!(0.0, 0.0), at!(10.0, 0.0)]),
            second: line([at!(10.0, 0.0), at!(20.0, 0.0)]),
            places: 0,
            touching: 1,
        },
        MeetRow {
            what: "two lines crossing at an end of one",
            first: line([at!(0.0, 0.0), at!(10.0, 0.0)]),
            second: line([at!(10.0, -5.0), at!(10.0, 5.0)]),
            places: 1,
            touching: 1,
        },
        MeetRow {
            what: "a line 5e-8 mm off a circle of 10 mm",
            first: line([at!(-20.0, 10.0 + 5e-8), at!(20.0, 10.0 + 5e-8)]),
            second: circle(at!(0.0, 0.0), 10.0),
            places: 1,
            touching: 1,
        },
        MeetRow {
            what: "a line 5e-7 mm off a circle of 10 mm",
            first: line([at!(-20.0, 10.0 + 5e-7), at!(20.0, 10.0 + 5e-7)]),
            second: circle(at!(0.0, 0.0), 10.0),
            places: 0,
            touching: 1,
        },
        MeetRow {
            what: "a circle and a line across it, the circle asked",
            first: circle(at!(0.0, 0.0), 10.0),
            second: line([at!(-20.0, 0.0), at!(20.0, 0.0)]),
            places: 2,
            touching: 2,
        },
        MeetRow {
            what: "a line across an ellipse",
            first: line([at!(-30.0, 1.0), at!(30.0, 1.0)]),
            second: Curve::Oval(EllipseArc2 {
                centre: at!(0.0, 0.0),
                major: Vec2 { x: 20.0, y: 0.0 },
                minor: Vec2 { x: 0.0, y: 10.0 },
                start: Angle::ZERO,
                sweep: Sweep::Whole,
            }),
            places: 2,
            touching: 2,
        },
        MeetRow {
            what: "a line 0.09 mm off a circle of 100 mm",
            first: line([at!(-150.0, 100.09), at!(150.0, 100.09)]),
            second: circle(at!(0.0, 0.0), 100.0),
            places: 0,
            touching: 1,
        },
        MeetRow {
            what: "a line of 20 mm lying on a line of 100 mm",
            first: line([at!(0.0, 0.0), at!(100.0, 0.0)]),
            second: line([at!(40.0, 0.0), at!(60.0, 0.0)]),
            places: 0,
            touching: 2,
        },
        MeetRow {
            what: "two arcs of one circle sharing an end",
            first: arc(at!(0.0, 0.0), 10.0, Turn { start: 0.0, sweep: 90.0 }),
            second: arc(at!(0.0, 0.0), 10.0, Turn { start: 90.0, sweep: 90.0 }),
            places: 0,
            touching: 1,
        },
        MeetRow {
            what: "a line crossing an arc half a micrometre past the arc's end",
            first: line([at!(-5e-7, 5.0), at!(-5e-7, 15.0)]),
            second: arc(at!(0.0, 0.0), 10.0, Turn { start: 0.0, sweep: 90.0 }),
            places: 1,
            touching: 1,
        },
        MeetRow {
            what: "a line stopping on a circle",
            first: line([at!(-20.0, 0.0), at!(-10.0, 0.0)]),
            second: circle(at!(0.0, 0.0), 10.0),
            places: 1,
            touching: 1,
        },
    ]
}

#[test]
fn a_sketch_meets_its_curves_by_its_own_stitch() {
    let rows = meet_rows();
    let mut failures = Vec::new();
    for row in rows {
        for (reach, want) in [(MeetReach::Stitch, row.places), (MeetReach::Touch, row.touching)] {
            let found = row.first.meet(&row.second, reach);
            if found.len() != want {
                failures.push(format!("{} by {reach:?}: {} places, want {want}", row.what, found.len()));
            }
            let back = row.second.meet(&row.first, reach);
            if back.len() != found.len() {
                failures.push(format!("{} by {reach:?}: {} places asked the other way", row.what, back.len()));
            }
            // a place holds within ten stitches of each curve by the stitch, as the released sketch confirmed it
            let near = if reach == MeetReach::Stitch { 1e-6 } else { 0.1 };
            for m in &found {
                let (a, b) = (row.first.at(m.on_first), row.second.at(m.on_second));
                if a.distance(m.at) > near || b.distance(m.at) > near {
                    failures.push(format!("{} by {reach:?}: the place {:?} is not on both curves", row.what, m.at));
                }
            }
        }
    }
    report(&failures);
}

#[test]
fn a_line_of_no_length_answers_a_point_past_it_with_its_end() {
    // a solve leaves a line drawn to no length 1e-14 mm long; a point past its end is answered at its end
    let short = line([at!(52.0, 46.6), at!(52.0, 46.6 + 1e-14)]);
    let found = short.nearest(at!(77.0, 56.6));
    assert!((found.t - 1.0).abs() < 1e-12, "the place {} on a line of 1e-14 mm, want its end", found.t);
}

#[test]
fn the_nearest_place_of_an_ellipse_is_where_the_distance_stops_falling() {
    let oval = Curve::Oval(EllipseArc2 {
        centre: at!(3.0, -2.0),
        major: Vec2 { x: 60.0, y: 25.0 },
        minor: Vec2 { x: -12.0, y: 28.8 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    });
    let mut failures = Vec::new();
    for k in 0..40 {
        let angle = f64::from(k) * 0.157;
        let p = at!(3.0 + 90.0 * angle.cos(), -2.0 + 70.0 * angle.sin());
        let found = oval.nearest(p);
        let Some(way) = oval.tangent(found.t) else { continue };
        let gap = found.point - p;
        let lean = gap.dot(way.get()) / gap.length();
        // steps that had to come strictly nearer stopped with a lean of 5e-9 from (-82.6, 19.7), 1.5e-7 mm along the
        // curve; going on while a step stands no farther leaves at most 4.3e-11 over these forty points
        if lean.abs() > 1e-9 {
            failures.push(format!("from {p:?}: the way to the point leans {lean:.3e} along the curve at {}", found.t));
        }
    }
    report(&failures);
}
