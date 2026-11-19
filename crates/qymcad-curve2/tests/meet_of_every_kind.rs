//! Every pair of curve kinds meets where the geometry says, asked of the kinds a sketch lays: the line `y = 1`, the
//! circle of radius 5, its upper half, the ellipse 8 by 4, its upper half, an open spline and a closed spline. Where
//! a formula gives the points they are worked out by hand; a spline crosses an analytic kind as often as the sign of
//! that kind's own equation changes along 200 000 points of the spline. Every meeting stands on both curves within
//! `tol::SAME_POINT` (1e-7 mm). A touch is one point; a tangency left 2e-7 mm or 5e-5 mm apart by a solve still
//! closes its region, a clearance of 0.2 mm does not; a line through a point of a curve cuts it there whichever was
//! drawn first; every pair that meets is among the pairs whose grown boxes meet.

use core::f64::consts::{FRAC_1_SQRT_2, PI};

use qymcad_curve2::arrange::{BoxPair, meeting_boxes, reach_boxes, regions};
use qymcad_curve2::{Arc2, Closure, Curve, EllipseArc2, MeetReach, Segment2, Sweep};
use qymcad_math::{Angle, Point2, Vec2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{spline, tagged};
#[expect(dead_code, reason = "this probe walks the table of the kinds and does not name them in words")]
#[path = "common/kinds.rs"]
mod kinds;
use kinds::kinds;

/// A circle or an arc about `centre`, from `start` through `sweep`.
#[derive(Clone, Copy)]
struct Round {
    centre: Point2,
    radius: f64,
    start: Angle,
    sweep: Sweep,
}

fn round(r: Round) -> Curve {
    Curve::Round(Arc2 { centre: r.centre, radius: r.radius, start: r.start, sweep: r.sweep })
}

/// An ellipse or an arc of one, axis-aligned, its first semi-axis along +X.
#[derive(Clone, Copy)]
struct Oval {
    centre: Point2,
    along_x: f64,
    along_y: f64,
    sweep: Sweep,
}

fn oval(o: Oval) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: o.centre,
        major: Vec2 { x: o.along_x, y: 0.0 },
        minor: Vec2 { x: 0.0, y: o.along_y },
        start: Angle::ZERO,
        sweep: o.sweep,
    })
}

/// The equation of an analytic kind: its sign tells the sides of it, and the stretch of it the curve takes.
struct Equation {
    side: fn(Point2) -> f64,
    takes: fn(Point2) -> bool,
}

/// The equation of a kind by its name; `None` for a spline, which has none.
fn equation(name: &str) -> Option<Equation> {
    let circle = |p: Point2| p.x * p.x + p.y * p.y - 25.0;
    let ellipse = |p: Point2| (p.x / 8.0).powi(2) + (p.y / 4.0).powi(2) - 1.0;
    match name {
        "line" => Some(Equation { side: |p| p.y - 1.0, takes: |p| p.x.abs() <= 12.0 }),
        "circle" => Some(Equation { side: circle, takes: |_| true }),
        "arc" => Some(Equation { side: circle, takes: |p| p.y >= 0.0 }),
        "ellipse" => Some(Equation { side: ellipse, takes: |_| true }),
        "arc of an ellipse" => Some(Equation { side: ellipse, takes: |p| p.y >= 0.0 }),
        _ => None,
    }
}

/// How many times `curve` crosses the kind of `eq`: the changes of sign of its equation along 200 000 points of the
/// curve, where the stretch of it is taken.
fn crossings(curve: &Curve, eq: &Equation) -> usize {
    let n = 200_000_u32;
    let points = kit::even_points(curve, n);
    points.windows(2).filter(|w| (eq.side)(w[0]) * (eq.side)(w[1]) < 0.0 && (eq.takes)(w[0])).count()
}

/// A case of the table: two kinds and the points they share, worked out by hand; none given for a spline and an
/// analytic kind, whose crossings are counted.
struct Case {
    first: &'static str,
    second: &'static str,
    points: Vec<Point2>,
}

fn cases() -> Vec<Case> {
    let r24 = 24_f64.sqrt();
    let x1 = 8.0 * (1.0_f64 - 1.0 / 16.0).sqrt();
    let across = 12_f64.sqrt();
    let up = 13_f64.sqrt();
    let mut out = vec![
        Case { first: "line", second: "circle", points: vec![p!(-r24, 1.0), p!(r24, 1.0)] },
        Case { first: "line", second: "arc", points: vec![p!(-r24, 1.0), p!(r24, 1.0)] },
        Case { first: "line", second: "ellipse", points: vec![p!(-x1, 1.0), p!(x1, 1.0)] },
        Case { first: "line", second: "arc of an ellipse", points: vec![p!(-x1, 1.0), p!(x1, 1.0)] },
        // the circle of radius 5 and the ellipse 8 by 4: x^2 = 12, y^2 = 13
        Case {
            first: "circle",
            second: "ellipse",
            points: vec![p!(-across, -up), p!(-across, up), p!(across, -up), p!(across, up)],
        },
        Case { first: "arc", second: "arc of an ellipse", points: vec![p!(-across, up), p!(across, up)] },
        Case { first: "circle", second: "arc of an ellipse", points: vec![p!(-across, up), p!(across, up)] },
        Case { first: "arc", second: "ellipse", points: vec![p!(-across, up), p!(across, up)] },
    ];
    for first in ["open spline", "closed spline"] {
        for second in ["line", "circle", "arc", "ellipse", "arc of an ellipse"] {
            out.push(Case { first, second, points: Vec::new() });
        }
    }
    out
}

#[test]
fn every_pair_of_kinds_meets_where_the_geometry_says() {
    let all = kinds();
    let of = |name: &str| &all.iter().find(|k| k.name == name).expect("the kind").curve;
    let mut failures = Vec::new();
    for case in cases() {
        let count = match equation(case.second) {
            Some(eq) if case.points.is_empty() => crossings(of(case.first), &eq),
            Some(_) | None => case.points.len(),
        };
        if count == 0 {
            failures.push(format!("{} and {}: the case meets nowhere - it checks nothing", case.first, case.second));
        }
        for [first, second] in [[case.first, case.second], [case.second, case.first]] {
            let a = of(first);
            let b = of(second);
            let found = a.meet(b, MeetReach::Touch);
            if found.len() != count {
                failures.push(format!("{first} and {second}: {} meetings, not {count}: {found:?}", found.len()));
                continue;
            }
            for m in &found {
                let gap = a.at(m.on_first).distance(b.at(m.on_second));
                if gap > tol::SAME_POINT.mm || a.at(m.on_first).distance(m.at) > tol::SAME_POINT.mm {
                    failures.push(format!("{first} and {second}: the meeting {m:?} is {gap:e} apart on the curves"));
                }
            }
            for want in &case.points {
                let near = found.iter().map(|m| m.at.distance(*want)).fold(f64::MAX, f64::min);
                if near > 1e-6 {
                    failures.push(format!("{first} and {second}: no meeting at {want:?}, the nearest {near:e} off"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} faults:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_line_touching_a_circle_meets_it_once() {
    let circle = round(Round { centre: Point2::ORIGIN, radius: 5.0, start: Angle::ZERO, sweep: Sweep::Whole });
    let found = line!(p!(-8.0, 5.0) => p!(8.0, 5.0)).meet(&circle, MeetReach::Touch);
    assert!(found.len() == 1 && found[0].at.distance(p!(0.0, 5.0)) < 1e-9, "{found:?}");
}

#[test]
fn a_turned_ellipse_meets_its_axis_at_its_ends_and_misses_what_passes_by() {
    // the major axis along (1, 1), its end at (3, 3); the minor semi-axis 1
    let ellipse = Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 3.0, y: 3.0 },
        minor: Vec2 { x: -FRAC_1_SQRT_2, y: FRAC_1_SQRT_2 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    });
    let found = line!(p!(-4.0, -4.0) => p!(4.0, 4.0)).meet(&ellipse, MeetReach::Touch);
    let hit = |at: Point2| found.iter().any(|m| m.at.distance(at) < 1e-9);
    assert!(found.len() == 2 && hit(p!(3.0, 3.0)) && hit(p!(-3.0, -3.0)), "{found:?}");
    let past = line!(p!(-5.0, 5.0) => p!(5.0, 15.0));
    let inside = round(Round { centre: Point2::ORIGIN, radius: 0.5, start: Angle::ZERO, sweep: Sweep::Whole });
    assert!(past.meet(&ellipse, MeetReach::Touch).is_empty(), "a line past the ellipse meets it");
    assert!(inside.meet(&ellipse, MeetReach::Touch).is_empty(), "a circle inside the ellipse meets it");
}

#[test]
fn an_upright_line_through_the_centre_of_an_ellipse_meets_it_at_its_minor_vertices() {
    let ellipse = oval(Oval { centre: Point2::ORIGIN, along_x: 4.0, along_y: 2.0, sweep: Sweep::Whole });
    let mut ys: Vec<f64> =
        line!(p!(0.0, -5.0) => p!(0.0, 5.0)).meet(&ellipse, MeetReach::Touch).iter().map(|m| m.at.y).collect();
    ys.sort_by(f64::total_cmp);
    assert!(ys.len() == 2 && (ys[0] + 2.0).abs() < 1e-6 && (ys[1] - 2.0).abs() < 1e-6, "{ys:?}");
}

/// The outer areas of the regions of `curves`, smallest first.
fn areas(curves: Vec<Curve>) -> Vec<f64> {
    let mut out: Vec<f64> = regions(&tagged(curves), tol::WELD).list.iter().map(|r| r.outer.signed_area()).collect();
    out.sort_by(f64::total_cmp);
    out
}

/// A circle of radius 9 with a concentric hole of 7, and three lines boxing its right half, standing `gap` off the
/// rim where they touch it.
fn boxed_circle(gap: f64) -> Vec<Curve> {
    let whole = |radius: f64| round(Round { centre: Point2::ORIGIN, radius, start: Angle::ZERO, sweep: Sweep::Whole });
    vec![
        whole(9.0),
        whole(7.0),
        line!(p!(0.0, 9.0 + gap) => p!(16.0, 9.0 + gap)),
        line!(p!(16.0, 9.0 + gap) => p!(16.0, -9.0 - gap)),
        line!(p!(16.0, -9.0 - gap) => p!(0.0, -9.0 - gap)),
    ]
}

#[test]
fn tangent_lines_close_a_region_even_with_solver_slack() {
    // the box region: 16 x 18 less half the circle of 9, about 161 mm^2; the hole pi 7^2 = 153.9 mm^2
    let mut failures = Vec::new();
    for gap in [0.0, 1.6e-10, 2.1e-7, 5.0e-5] {
        let found = areas(boxed_circle(gap));
        let boxed = found.iter().any(|a| (a - 161.0).abs() < 3.0);
        let hole = found.iter().any(|a| (a - 153.9).abs() < 2.0);
        if found.len() < 3 || !boxed || !hole {
            failures.push(format!("gap {gap:e}: regions {found:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_line_that_clearly_misses_the_circle_closes_nothing() {
    let found = areas(boxed_circle(0.2));
    assert!(!found.iter().any(|a| (a - 161.0).abs() < 3.0), "a clearance of 0.2 mm closed a region: {found:?}");
}

/// Whether the curve of a case comes before the line that cuts it.
#[derive(Clone, Copy, Debug)]
enum Order {
    CurveFirst,
    LineFirst,
}

fn in_order(order: Order, curve: Vec<Curve>, cut: Curve) -> Vec<Curve> {
    match order {
        Order::CurveFirst => [curve, vec![cut]].concat(),
        Order::LineFirst => [vec![cut], curve].concat(),
    }
}

#[test]
fn a_line_through_a_point_of_a_curve_cuts_it() {
    let half = || {
        vec![
            oval(Oval { centre: p!(50.0, 10.0), along_x: 40.0, along_y: 8.0, sweep: Sweep::Part(Angle::HALF_TURN) }),
            line!(p!(90.0, 10.0) => p!(10.0, 10.0)),
        ]
    };
    let rectangle = || {
        let c = [p!(0.0, 0.0), p!(100.0, 0.0), p!(100.0, 20.0), p!(0.0, 20.0)];
        (0..4).map(|k| line!(c[k] => c[(k + 1) % 4])).collect::<Vec<_>>()
    };
    let quarter = PI * 40.0 * 8.0 / 4.0;
    let mut failures = Vec::new();
    for order in [Order::CurveFirst, Order::LineFirst] {
        let found = areas(in_order(order, half(), line!(p!(50.0, 5.0) => p!(50.0, 25.0))));
        if found.len() != 2 || found.iter().any(|a| (a - quarter).abs() > 1.0) {
            failures.push(format!("{order:?}: half an ellipse cut through its top - {found:?}, two of {quarter}"));
        }
        let found = areas(in_order(order, rectangle(), line!(p!(50.0, 0.0) => p!(50.0, 20.0))));
        if found.len() != 2 || found.iter().any(|a| (a - 1000.0).abs() > 1e-6) {
            failures.push(format!("{order:?}: a rectangle cut from side to side - {found:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_line_ending_on_a_node_of_a_spline_cuts_it_there() {
    let arch = spline(vec![p!(0.0, 0.0), p!(50.0, 20.0), p!(100.0, 0.0)], Closure::Open);
    let up = line!(p!(50.0, 0.0) => p!(50.0, 20.0));
    let met = up.meet(&arch, MeetReach::Touch);
    assert!(met.len() == 1 && met[0].at.distance(p!(50.0, 20.0)) <= tol::WELD.mm, "{met:?}");
    let curves = tagged(vec![arch, line!(p!(0.0, 0.0) => p!(100.0, 0.0)), up]);
    let found = regions(&curves, tol::WELD);
    // the two halves either side of the upright: each has a piece of the spline, the base and the upright
    assert_eq!(found.list.len(), 2, "{:#?}", found.list);
    for region in &found.list {
        let mut tags: Vec<usize> = region.outer.edges().iter().map(|e| e.tag).collect();
        tags.sort_unstable();
        tags.dedup();
        assert_eq!(tags, vec![0, 1, 2], "a half is bounded by the spline, the base and the upright: {tags:?}");
    }
}

/// A fixed pseudo-random sequence in 0..1.
struct Seq(u64);

impl Seq {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        // the top 53 bits as a share of 2^53
        let top = u32::try_from(self.0 >> 32).expect("32 bits");
        let low = u32::try_from((self.0 >> 11) & 0x1F_FFFF).expect("21 bits");
        (f64::from(top) * 2_097_152.0 + f64::from(low)) / 9_007_199_254_740_992.0
    }
}

/// Curves crowded into a 100 mm square: lines, circles and arcs, lines laid over the line before them, and lines
/// tangent to a circle of radius 4, standing off it by up to 9e-4 mm.
fn crowd(count: usize) -> Vec<Curve> {
    let mut seq = Seq(7);
    let mut out: Vec<Curve> = Vec::new();
    for place in 0..count {
        let (x, y) = (seq.next() * 100.0, seq.next() * 100.0);
        let curve = match place % 5 {
            0 => line!(p!(x, y) => p!(x + seq.next() * 30.0 - 15.0, y + seq.next() * 30.0 - 15.0)),
            1 => {
                let radius = 1.0 + seq.next() * 10.0;
                round(Round { centre: p!(x, y), radius, start: Angle::ZERO, sweep: Sweep::Whole })
            }
            2 => {
                let radius = 1.0 + seq.next() * 10.0;
                let start = seq.next() * 6.0;
                let sweep = 0.5 + seq.next() * 4.0;
                round(Round {
                    centre: p!(x, y),
                    radius,
                    start: Angle::radians(start),
                    sweep: Sweep::Part(Angle::radians(sweep)),
                })
            }
            3 => match out.last() {
                Some(Curve::Line(Segment2 { from: a, to: b })) => {
                    line!(a.lerp(*b, 0.5) => p!(b.x + (b.x - a.x), b.y + (b.y - a.y)))
                }
                Some(Curve::Round(_) | Curve::Oval(_) | Curve::Spline(_)) | None => {
                    line!(p!(x, y) => p!(x + 5.0, y))
                }
            },
            _ => {
                out.push(round(Round { centre: p!(x, y), radius: 4.0, start: Angle::ZERO, sweep: Sweep::Whole }));
                let off = 4.0 + (seq.next() - 0.5) * 1.8e-3;
                line!(p!(x - 6.0, y + off) => p!(x + 6.0, y + off))
            }
        };
        out.push(curve);
    }
    out
}

#[test]
fn every_pair_of_curves_that_meet_is_among_the_pairs_whose_boxes_meet() {
    let curves = crowd(600);
    // the boxes of reach the arrangement itself reads, at the weld it cuts with
    let refs: Vec<&Curve> = curves.iter().collect();
    let boxes = reach_boxes(&refs, tol::WELD);
    let pairs = meeting_boxes(&boxes);
    assert!(
        pairs.windows(2).all(|w| (w[0].first, w[0].second) < (w[1].first, w[1].second)),
        "the pairs come in the order of a pass of every curve with every other"
    );
    let mut missed = Vec::new();
    let mut meeting = 0_usize;
    for first in 0..curves.len() {
        for second in first + 1..curves.len() {
            if !curves[first].meet(&curves[second], MeetReach::Touch).is_empty() {
                meeting += 1;
                if !pairs.contains(&BoxPair { first, second }) {
                    missed.push(format!("{first} x {second}"));
                }
            }
        }
    }
    assert!(meeting > 500, "the crowd meets too little to say anything: {meeting} pairs");
    assert!(missed.is_empty(), "pairs that meet but were not looked at: {missed:?}");
}
