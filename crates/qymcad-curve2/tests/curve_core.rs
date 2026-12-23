//! The questions every curve answers, asked of every kind of curve: the point and the tangent at a parameter, the
//! ends, the length, a piece, the curve run backwards, the curve through a rigid map, the nearest place to a point,
//! the marks a person snaps to, and the way on past an end. Failures of all rows are gathered and reported together.

use qymcad_curve2::{Arc2, Closure, Curve, EllipseArc2, End, Ends2, Map2, Segment2, Span, Sweep, Winding};
use qymcad_math::{Angle, Handedness, Point2, Vec2, tol};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{share_of, spline};

/// A row of the table: a curve and what it is called in a failure.
struct Case {
    name: &'static str,
    curve: Curve,
}

/// The shares of the range the table looks at.
const SHARES: [f64; 7] = [0.0, 0.1, 0.25, 0.5, 0.6, 0.9, 1.0];

/// The step of a central difference, as a share of the range: the chord over it is about 1e-5 mm long on these
/// curves, where its sag is below 1e-10 mm and rounding below 1e-12 mm.
const DIFFERENCE_STEP: f64 = 1e-6;

fn ellipse(sweep: Sweep) -> Curve {
    let turn = Angle::degrees(20.0);
    let major = Vec2::at_heading(turn) * 6.0;
    let minor = major.left() * (2.0 / 6.0);
    Curve::Oval(EllipseArc2 { centre: Point2 { x: 1.0, y: 1.0 }, major, minor, start: Angle::degrees(15.0), sweep })
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "line",
            curve: Curve::Line(Segment2 { from: Point2 { x: 1.0, y: 2.0 }, to: Point2 { x: 7.0, y: -3.0 } }),
        },
        Case {
            name: "arc counter-clockwise",
            curve: Curve::Round(Arc2 {
                centre: Point2 { x: 2.0, y: 1.0 },
                radius: 5.0,
                start: Angle::degrees(30.0),
                sweep: Sweep::Part(Angle::degrees(120.0)),
            }),
        },
        Case {
            name: "arc clockwise",
            curve: Curve::Round(Arc2 {
                centre: Point2 { x: -1.0, y: 0.0 },
                radius: 3.0,
                start: Angle::degrees(200.0),
                sweep: Sweep::Part(Angle::degrees(-90.0)),
            }),
        },
        Case {
            name: "circle",
            curve: Curve::Round(Arc2 {
                centre: Point2 { x: 0.0, y: 0.0 },
                radius: 4.0,
                start: Angle::degrees(10.0),
                sweep: Sweep::Whole,
            }),
        },
        Case { name: "elliptic arc", curve: ellipse(Sweep::Part(Angle::degrees(200.0))) },
        Case { name: "ellipse", curve: ellipse(Sweep::Whole) },
        Case {
            name: "open spline",
            curve: spline(
                vec![
                    Point2 { x: 0.0, y: 0.0 },
                    Point2 { x: 3.0, y: 2.0 },
                    Point2 { x: 6.0, y: -1.0 },
                    Point2 { x: 9.0, y: 1.5 },
                    Point2 { x: 12.0, y: 0.0 },
                ],
                Closure::Open,
            ),
        },
        Case {
            name: "closed spline",
            curve: spline(
                vec![
                    Point2 { x: 0.0, y: 0.0 },
                    Point2 { x: 6.0, y: -1.0 },
                    Point2 { x: 9.0, y: 4.0 },
                    Point2 { x: 4.0, y: 8.0 },
                    Point2 { x: -2.0, y: 5.0 },
                ],
                Closure::Closed,
            ),
        },
    ]
}

/// Stops the test with every gathered failure.
fn report(failures: &[String]) {
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n"));
}

/// Two values compared: the one a check read and the one it should be.
#[derive(Clone, Copy, Debug)]
struct Pair<T> {
    got: T,
    want: T,
}

/// True when two points are one point.
fn same(pair: Pair<Point2>) -> bool {
    pair.got.distance(pair.want) <= tol::SAME_POINT.mm
}

#[test]
fn every_curve_starts_and_ends_at_its_ends() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let range = c.range();
        match c.ends() {
            Some(ends) => {
                if !same(Pair { got: c.at(range.from), want: ends.start })
                    || !same(Pair { got: c.at(range.to), want: ends.end })
                {
                    failures.push(format!("{}: the ends are not where the curve starts and ends", case.name));
                }
                if c.is_closed() {
                    failures.push(format!("{}: an open curve says it is closed", case.name));
                }
            }
            None => {
                if !same(Pair { got: c.at(range.from), want: c.at(range.to) }) {
                    failures.push(format!("{}: a closed curve does not come back to its start", case.name));
                }
            }
        }
        if !c.is_finite() {
            failures.push(format!("{}: a sound curve is not finite", case.name));
        }
    }
    report(&failures);
}

#[test]
fn every_tangent_runs_along_the_curve() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let width = c.range().to - c.range().from;
        for share in [0.1, 0.37, 0.5, 0.83] {
            let t = share_of(c, share);
            let step = width * DIFFERENCE_STEP;
            let chord = c.at(t + step) - c.at(t - step);
            match c.tangent(t) {
                Some(way) => {
                    if way.get().cross(chord).abs() > tol::SAME_POINT.mm || way.get().dot(chord) <= 0.0 {
                        failures.push(format!("{} at {share}: the tangent does not run along the chord", case.name));
                    }
                }
                None => failures.push(format!("{} at {share}: no tangent on a smooth curve", case.name)),
            }
        }
    }
    report(&failures);
}

#[test]
fn every_length_adds_up_over_its_pieces() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let (a, b, z) = (share_of(c, 0.1), share_of(c, 0.55), share_of(c, 0.9));
        let parts = c.piece(Span { from: a, to: b }).length() + c.piece(Span { from: b, to: z }).length();
        let whole = c.piece(Span { from: a, to: z }).length();
        if (parts - whole).abs() > tol::WELD.mm {
            failures.push(format!("{}: pieces {parts} against their sum {whole}", case.name));
        }
        let laid: f64 = c.polyline(tol::SAG_MIN).windows(2).map(|w| w[0].distance(w[1])).sum();
        if laid > c.length() + tol::WELD.mm {
            failures.push(format!("{}: the laid points {laid} are longer than the curve {}", case.name, c.length()));
        }
    }
    let circle = Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 4.0, start: Angle::ZERO, sweep: Sweep::Whole });
    let round = Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 4.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 4.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    });
    let exact = core::f64::consts::TAU * 4.0;
    for (name, curve) in [("circle", circle), ("round ellipse", round)] {
        if (curve.length() - exact).abs() > tol::SAME_POINT.mm {
            failures.push(format!("{name}: length {} against 8 pi", curve.length()));
        }
    }
    report(&failures);
}

#[test]
fn every_laid_polyline_stays_on_the_curve() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let points = c.polyline(tol::SAG_MIN);
        if points.len() < 2 {
            failures.push(format!("{}: fewer than two laid points", case.name));
            continue;
        }
        let range = c.range();
        if !same(Pair { got: points[0], want: c.at(range.from) })
            || !same(Pair { got: points[points.len() - 1], want: c.at(range.to) })
        {
            failures.push(format!("{}: the laid points do not start and end at the ends", case.name));
        }
        for w in points.windows(2) {
            let middle = w[0].lerp(w[1], 0.5);
            if c.nearest(middle).point.distance(middle) > tol::SAG_MAX.mm {
                failures.push(format!("{}: a laid chord strays from the curve", case.name));
                break;
            }
        }
    }
    report(&failures);
}

#[test]
fn every_piece_runs_where_the_curve_runs() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let span = Span { from: share_of(c, 0.2), to: share_of(c, 0.7) };
        let piece = c.piece(span);
        let Some(ends) = piece.ends() else {
            failures.push(format!("{}: a piece has no ends", case.name));
            continue;
        };
        if !same(Pair { got: ends.start, want: c.at(span.from) }) || !same(Pair { got: ends.end, want: c.at(span.to) })
        {
            failures.push(format!("{}: the piece does not run from {} to {}", case.name, span.from, span.to));
        }
        for share in [0.25, 0.5, 0.75] {
            let p = piece.at(share_of(&piece, share));
            if !same(Pair { got: c.nearest(p).point, want: p }) {
                failures.push(format!("{}: a point of the piece is off the curve", case.name));
            }
        }
        let back = c.piece(Span { from: span.to, to: span.from });
        if c.is_closed() {
            // backwards on a closed curve is the rest of it, through the seam
            let seam = c.at(c.range().from);
            if !same(Pair { got: back.nearest(seam).point, want: seam }) {
                failures.push(format!("{}: the piece through the seam misses the seam", case.name));
            }
            let total = piece.length() + back.length();
            if (total - c.length()).abs() > tol::WELD.mm {
                failures.push(format!("{}: a piece and the rest {total} against the whole {}", case.name, c.length()));
            }
        } else if let Some(back_ends) = back.ends()
            && (!same(Pair { got: back_ends.start, want: ends.end })
                || !same(Pair { got: back_ends.end, want: ends.start }))
        {
            failures.push(format!("{}: the piece run backwards does not run back", case.name));
        }
        let empty = c.piece(Span { from: span.from, to: span.from });
        if empty.is_finite() {
            failures.push(format!("{}: a piece of no length is a sound curve", case.name));
        }
    }
    report(&failures);
}

#[test]
fn every_reversed_curve_runs_back_over_the_same_points() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let back = c.reversed();
        let whole = matches!(
            c,
            Curve::Round(Arc2 { sweep: Sweep::Whole, .. }) | Curve::Oval(EllipseArc2 { sweep: Sweep::Whole, .. })
        );
        if whole {
            if back != *c {
                failures.push(format!("{}: a whole circle or ellipse changed when reversed", case.name));
            }
            continue;
        }
        let range = c.range();
        for share in SHARES {
            let t = share_of(c, share);
            if !same(Pair { got: back.at(range.from + range.to - t), want: c.at(t) }) {
                failures.push(format!("{} at {share}: reversed does not run back over the curve", case.name));
            }
        }
        if (back.length() - c.length()).abs() > tol::SAME_POINT.mm {
            failures.push(format!("{}: reversed changed the length", case.name));
        }
    }
    report(&failures);
}

#[test]
fn every_mapped_curve_carries_its_points_through_the_map() {
    let pivot = Point2 { x: 2.0, y: -1.0 };
    let turn = Map2::turn(pivot, Angle::degrees(35.0));
    let mirror =
        Map2::mirror(Segment2 { from: Point2 { x: -1.0, y: 3.0 }, to: Point2 { x: 4.0, y: 5.0 } }).expect("a line");
    let maps = [
        ("shift", Map2::shift(Vec2 { x: 3.0, y: -7.0 })),
        ("turn", turn),
        ("mirror", mirror),
        ("turn then mirror", turn.then(mirror)),
    ];
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        // a whole circle or ellipse always runs counter-clockwise, so through a mirror its parameter runs the
        // other way round: there only the points, not their parameters, follow
        let not_whole = !c.is_closed() || matches!(c, Curve::Spline(_));
        for (map_name, map) in maps {
            let moved = c.mapped(map);
            let keeps_parameter = not_whole || map.handedness() == Handedness::Kept;
            for share in SHARES {
                let image = map.point(c.at(share_of(c, share)));
                let follows = if keeps_parameter {
                    same(Pair { got: moved.at(share_of(&moved, share)), want: image })
                } else {
                    same(Pair { got: moved.nearest(image).point, want: image })
                };
                if !follows {
                    failures.push(format!("{} through {map_name} at {share}: a point did not follow", case.name));
                }
            }
            if (moved.length() - c.length()).abs() > tol::WELD.mm {
                failures.push(format!("{} through {map_name}: the length changed", case.name));
            }
        }
    }
    report(&failures);
}

#[test]
fn every_nearest_finds_the_place_a_point_was_set_off_from() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        for share in [0.3, 0.5, 0.7] {
            let t = share_of(c, share);
            let on = c.at(t);
            let normal = c.tangent(t).expect("a tangent").left().get();
            for side in [0.1, -0.1] {
                let p = on + normal * side;
                let found = c.nearest(p);
                if !same(Pair { got: found.point, want: on }) {
                    failures.push(format!(
                        "{} at {share}, {side} off: nearest is {} off the place",
                        case.name,
                        found.point.distance(on)
                    ));
                }
                if !same(Pair { got: found.point, want: c.at(found.t) }) {
                    failures.push(format!("{}: the nearest point is not the point at its parameter", case.name));
                }
            }
        }
    }
    report(&failures);
}

#[test]
fn the_quadrants_are_the_axis_points_that_lie_on_the_curve() {
    let mut failures = Vec::new();
    let expected = [
        ("line", 0),
        ("arc counter-clockwise", 1),
        ("arc clockwise", 1),
        ("circle", 4),
        ("elliptic arc", 2),
        ("ellipse", 4),
        ("open spline", 0),
        ("closed spline", 0),
    ];
    for (case, (name, count)) in cases().into_iter().zip(expected) {
        let found = case.curve.quadrants();
        if found.len() != count {
            failures.push(format!("{name}: {} quadrants, {count} expected", found.len()));
        }
        for at in found {
            if !same(Pair { got: at.point, want: case.curve.at(at.t) }) {
                failures.push(format!("{name}: a quadrant is not the point at its parameter"));
            }
        }
    }
    report(&failures);
}

#[test]
fn half_way_halves_the_length() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let half = c.half_way();
        let range = c.range();
        let first = c.piece(Span { from: range.from, to: half.t }).length();
        if (first - 0.5 * c.length()).abs() > tol::SAG_MAX.mm {
            failures.push(format!("{}: half way stands {first} along of {}", case.name, c.length()));
        }
    }
    report(&failures);
}

#[test]
fn every_open_curve_goes_on_past_its_ends_and_a_closed_one_does_not() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        match c.ends() {
            Some(ends) => {
                for (end, point) in [(End::Finish, ends.end), (End::Start, ends.start)] {
                    match c.way_on(end) {
                        Some(way) => {
                            if !same(Pair { got: way.at(way.range().from), want: point }) {
                                failures.push(format!("{} {end:?}: the way on does not start at the end", case.name));
                            }
                            if way.nearest(c.at(share_of(c, 0.5))).point.distance(c.at(share_of(c, 0.5)))
                                <= tol::SAME_POINT.mm
                                && !matches!(c, Curve::Line(_))
                            {
                                failures.push(format!("{} {end:?}: the way on runs back over the curve", case.name));
                            }
                        }
                        None => failures.push(format!("{} {end:?}: no way on past an open end", case.name)),
                    }
                }
            }
            None => {
                if c.way_on(End::Finish).is_some() {
                    failures.push(format!("{}: a closed curve goes on past an end", case.name));
                }
            }
        }
    }
    report(&failures);
}

#[test]
fn a_stretched_curve_reaches_the_curve_it_is_stretched_to() {
    let wall = Curve::Line(Segment2 { from: Point2 { x: 20.0, y: -50.0 }, to: Point2 { x: 20.0, y: 50.0 } });
    let line = Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 2.0, y: 0.0 } });
    let longer = line.stretched(End::Finish, &wall).expect("the line reaches the wall");
    let ends = longer.ends().expect("ends");
    assert!(
        same(Pair { got: ends.start, want: Point2 { x: 0.0, y: 0.0 } })
            && same(Pair { got: ends.end, want: Point2 { x: 20.0, y: 0.0 } })
    );
    let back = line.stretched(End::Start, &wall);
    assert!(back.is_none(), "the line run backwards never meets the wall");

    let arc = Curve::Round(Arc2 {
        centre: Point2 { x: 15.0, y: 0.0 },
        radius: 10.0,
        start: Angle::degrees(180.0),
        sweep: Sweep::Part(Angle::degrees(-30.0)),
    });
    let longer = arc.stretched(End::Finish, &wall).expect("the arc reaches the wall");
    let end = longer.ends().expect("ends").end;
    assert!((end.x - 20.0).abs() <= tol::SAME_POINT.mm, "the stretched arc ends at x = {}", end.x);
    assert!(
        same(Pair { got: arc.nearest(end).point, want: end })
            || same(Pair { got: longer.nearest(end).point, want: end })
    );

    let open =
        spline(vec![Point2 { x: 0.0, y: 0.0 }, Point2 { x: 4.0, y: 1.0 }, Point2 { x: 8.0, y: 0.0 }], Closure::Open);
    let longer = open.stretched(End::Finish, &wall).expect("the spline reaches the wall");
    let end = longer.ends().expect("ends").end;
    assert!((end.x - 20.0).abs() <= tol::SAME_POINT.mm, "the stretched spline ends at x = {}", end.x);
    let joint = open.range().to;
    let before = open.tangent(joint).expect("a tangent").get();
    let after = longer.tangent(joint).expect("a tangent").get();
    assert!(before.cross(after).abs() <= tol::SAME_POINT.mm, "the stretched spline turns at its old end");
}

/// A point and the eccentric angle the ellipse must name for it, in degrees.
struct AngleRow {
    what: &'static str,
    at: Point2,
    degrees: f64,
}

#[test]
fn the_eccentric_angle_of_a_point_is_the_angle_of_the_ellipse_point_on_its_ray_from_the_centre() {
    // A turned ellipse of semi-axes 20 and 10 about (5, 5): t names the point centre + cos t major + sin t minor.
    let oval = EllipseArc2 {
        centre: Point2 { x: 5.0, y: 5.0 },
        major: Vec2 { x: 0.0, y: 20.0 },
        minor: Vec2 { x: -10.0, y: 0.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    };
    let on = |degrees: f64| {
        let t = degrees.to_radians();
        oval.centre + oval.major * t.cos() + oval.minor * t.sin()
    };
    let rows = [
        AngleRow { what: "the major end", at: on(0.0), degrees: 0.0 },
        AngleRow { what: "the minor end", at: on(90.0), degrees: 90.0 },
        AngleRow { what: "a point at 30 deg", at: on(30.0), degrees: 30.0 },
        AngleRow { what: "a point at -120 deg", at: on(-120.0), degrees: -120.0 },
        AngleRow {
            what: "twice as far out on the ray of 30 deg",
            at: oval.centre + (on(30.0) - oval.centre) * 2.0,
            degrees: 30.0,
        },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let got = oval.eccentric_of(row.at).to_radians().to_degrees();
        if (got - row.degrees).abs() > 1e-9 {
            failures.push(format!("{}: {got} deg, want {} deg", row.what, row.degrees));
        }
    }
    report(&failures);
}

/// A line stretched to an upright line ends ON it, to the last bit, as the sketch stretched it: the meeting is read off
/// the way the line goes on, and a way 1e7 mm long put the end of a line from (0, 0) to (10, 0) stretched to the line
/// x = 30 at x = 29.999999999999996.
#[test]
fn a_line_stretched_to_an_upright_line_ends_on_it_exactly() {
    let line = Curve::Line(Segment2 { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } });
    let mut failures = Vec::new();
    for x in [20.0, 30.0] {
        let wall = Curve::Line(Segment2 { from: Point2 { x, y: -20.0 }, to: Point2 { x, y: 20.0 } });
        let end = line.stretched(End::Finish, &wall).and_then(|c| c.ends()).map(|e| e.end);
        if end != Some(Point2 { x, y: 0.0 }) {
            failures.push(format!("stretched to x = {x}: the end at {end:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// An arc asked by its ends and its way, and the sweep it runs.
struct ArcRow {
    ends: Ends2,
    winding: Winding,
    sweep: f64,
}

/// AN ARC FROM ITS ENDS (`Arc2::from_ends`, `EllipseArc2::between_ends`, `Sweep::between`), the one rule the document,
/// the solver and the tools read an arc by: a quarter each way, the whole circle where the ends stand at one place, no
/// arc about a centre its start stands on.
#[test]
fn an_arc_from_its_ends_turns_its_way_and_closed_on_itself_is_the_whole_circle() {
    let centre = Point2 { x: 1.0, y: 2.0 };
    let east = Point2 { x: 11.0, y: 2.0 };
    let north = Point2 { x: 1.0, y: 12.0 };
    let quarter = core::f64::consts::FRAC_PI_2;
    let sweep_of = |ends: Ends2, winding: Winding| Arc2::from_ends(centre, ends, winding).map(|arc| arc.sweep);
    let mut faults = Vec::new();
    let rows = [
        ArcRow { ends: Ends2 { start: east, end: north }, winding: Winding::CounterClockwise, sweep: quarter },
        ArcRow { ends: Ends2 { start: east, end: north }, winding: Winding::Clockwise, sweep: -3.0 * quarter },
        ArcRow { ends: Ends2 { start: north, end: east }, winding: Winding::Clockwise, sweep: -quarter },
    ];
    for row in rows {
        let got = sweep_of(row.ends, row.winding).map(Sweep::radians);
        if got.is_none_or(|g| (g - row.sweep).abs() > 1e-12) {
            faults.push(format!("{:?} {:?}: {got:?}, want {}", row.ends, row.winding, row.sweep));
        }
    }
    for winding in [Winding::CounterClockwise, Winding::Clockwise] {
        if sweep_of(Ends2 { start: east, end: east }, winding) != Some(Sweep::Whole) {
            faults.push(format!("ends at one place {winding:?}: not the whole circle"));
        }
    }
    if Arc2::from_ends(centre, Ends2 { start: centre, end: east }, Winding::CounterClockwise).is_some() {
        faults.push("an arc of no radius was made".to_owned());
    }
    let ellipse = EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 20.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 10.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    };
    let half = ellipse.between_ends(
        Ends2 { start: Point2 { x: 20.0, y: 0.0 }, end: Point2 { x: -20.0, y: 0.0 } },
        Winding::CounterClockwise,
    );
    if half.is_none_or(|arc| (arc.sweep.radians() - 2.0 * quarter).abs() > 1e-12) {
        faults.push(format!("the upper half of the ellipse: {half:?}"));
    }
    let flat = EllipseArc2 { minor: Vec2 { x: 0.0, y: 1e-9 }, ..ellipse };
    if flat.between_ends(Ends2 { start: east, end: north }, Winding::CounterClockwise).is_some() {
        faults.push("an arc of an ellipse of no width was made".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_place_at_a_length_is_that_far_along_every_curve() {
    let mut failures = Vec::new();
    for case in cases() {
        let c = &case.curve;
        let total = c.length();
        let range = c.range();
        for share in [0.0, 0.1, 0.37, 0.5, 0.9, 1.0] {
            let along = share * total;
            let Some(at) = c.at_length(along) else {
                failures.push(format!("{}: no place {along} along of {total}", case.name));
                continue;
            };
            let measured = if at.t <= range.from { 0.0 } else { c.piece(Span { from: range.from, to: at.t }).length() };
            let on = c.at(at.t).distance(at.point);
            // measured by the exact length of the piece, not by the laid points the place is found on
            if (measured - along).abs() > tol::SAG_MAX.mm || on > tol::SAME_POINT.mm {
                failures.push(format!("{}: {along} asked, {measured} found", case.name));
            }
        }
        if c.at_length(total * 1.01 + 1.0).is_some() || c.at_length(-1.0).is_some() {
            failures.push(format!("{}: a place off the curve answered", case.name));
        }
    }
    report(&failures);
}

/// A ROUND IS ROUND ON THE SCREEN TO THE END OF ANY ZOOM: circles from half a millimetre to a metre, laid with the sag
/// of every scale from far off to 200 times the scale that shows the whole circle over 1000 points - no piece stands
/// farther than a quarter of a point off the round, and none takes more than 2048 pieces.
#[test]
fn a_circle_laid_for_the_screen_stands_on_it_at_every_scale() {
    let mut faults = Vec::new();
    for radius in [0.5, 1.0, 7.0, 50.0, 1000.0] {
        let circle = Curve::Round(Arc2 { centre: Point2::ORIGIN, radius, start: Angle::ZERO, sweep: Sweep::Whole });
        let framed = 500.0 / radius;
        for times in [0.01, 0.3, 1.0, 3.0, 10.0, 40.0, 100.0, 200.0] {
            let scale: f64 = framed * times;
            let points = circle.polyline(tol::sag_on_screen(scale));
            let off = points
                .windows(2)
                .map(|w| (radius - w[0].lerp(w[1], 0.5).distance(Point2::ORIGIN)) * scale)
                .fold(0.0, f64::max);
            // farther off than SAG_MAX is a quarter of a point the sag is SAG_MAX, less than that on the screen
            let most = if scale > 81_920.0 { tol::SAG_DRAWN_MIN.mm * scale } else { tol::SAG_ON_SCREEN_PX };
            if off > most * (1.0 + 1e-6) || points.len() > 2049 {
                faults.push(format!("R{radius} at {scale} px/mm: {off:.3} px off, {} points", points.len()));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
