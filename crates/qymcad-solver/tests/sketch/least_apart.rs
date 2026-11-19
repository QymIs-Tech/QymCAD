//! The least distance to a curve drawn apart from a problem ([`least_apart`]) against the same curve held as variables
//! of the problem ([`distance_ends`]): every drawn kind against every kind of other side, in both orders, under every
//! placement. A curve a body edge lays and a curve of the sketch at the same place must measure the same, or the value
//! a field offers before a dimension is laid and the distance the solve holds part.

use qymcad_curve2::{Arc2, Curve, EllipseArc2, Segment2, Sweep, Winding};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_solver::sketch::{
    ArcKeys, CurveVar, CurvesApart, DistanceSide, EllipseKeys, EllipseSpan, LineKeys, SidesApart, distance_ends,
    least_apart,
};

use crate::fixtures::{PLACES, Place, Sketch};

/// A curve of the table: what it is drawn as, and how it is laid as variables of a problem.
struct Kind {
    name: &'static str,
    drawn: fn(Place) -> Curve,
    var: fn(&mut Sketch) -> CurveVar,
}

fn line_drawn(at: Place) -> Curve {
    Curve::Line(Segment2 { from: at.at(Point2 { x: 0.0, y: 0.0 }), to: at.at(Point2 { x: 10.0, y: 0.0 }) })
}

fn line_var(s: &mut Sketch) -> CurveVar {
    CurveVar::Line(LineKeys { from: s.fixed(Point2 { x: 0.0, y: 0.0 }), to: s.fixed(Point2 { x: 10.0, y: 0.0 }) })
}

fn circle_drawn(at: Place) -> Curve {
    Curve::Round(Arc2 {
        centre: at.at(Point2 { x: 20.0, y: 5.0 }),
        radius: 3.0 * at.scale,
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    })
}

fn circle_var(s: &mut Sketch) -> CurveVar {
    let centre = s.fixed(Point2 { x: 20.0, y: 5.0 });
    s.radius(centre, 3.0);
    CurveVar::Circle { centre }
}

fn arc_drawn(at: Place) -> Curve {
    Curve::Round(Arc2 {
        centre: at.at(Point2 { x: 5.0, y: 15.0 }),
        radius: 4.0 * at.scale,
        start: Angle::ZERO,
        sweep: Sweep::Part(Angle::degrees(90.0)),
    })
}

fn arc_var(s: &mut Sketch) -> CurveVar {
    let centre = s.fixed(Point2 { x: 5.0, y: 15.0 });
    s.radius(centre, 4.0);
    let start = s.fixed(Point2 { x: 9.0, y: 15.0 });
    let end = s.fixed(Point2 { x: 5.0, y: 19.0 });
    CurveVar::Arc(ArcKeys { centre, start, end, winding: Winding::CounterClockwise })
}

fn ellipse_whole(at: Place) -> EllipseArc2 {
    EllipseArc2 {
        centre: at.at(Point2 { x: -10.0, y: 5.0 }),
        major: Vec2 { x: 4.0 * at.scale, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 2.0 * at.scale },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    }
}

fn ellipse_drawn(at: Place) -> Curve {
    Curve::Oval(ellipse_whole(at))
}

fn ellipse_keys(s: &mut Sketch) -> EllipseKeys {
    EllipseKeys {
        centre: s.fixed(Point2 { x: -10.0, y: 5.0 }),
        major: s.fixed(Point2 { x: -6.0, y: 5.0 }),
        minor: s.fixed(Point2 { x: -10.0, y: 7.0 }),
    }
}

fn ellipse_var(s: &mut Sketch) -> CurveVar {
    CurveVar::Ellipse { ellipse: ellipse_keys(s), span: None }
}

fn ellipse_arc_drawn(at: Place) -> Curve {
    Curve::Oval(EllipseArc2 { sweep: Sweep::Part(Angle::degrees(-90.0)), ..ellipse_whole(at) })
}

fn ellipse_arc_var(s: &mut Sketch) -> CurveVar {
    let ellipse = ellipse_keys(s);
    let from = s.fixed(Point2 { x: -6.0, y: 5.0 });
    let to = s.fixed(Point2 { x: -10.0, y: 3.0 });
    CurveVar::Ellipse { ellipse, span: Some(EllipseSpan { from, to, winding: Winding::Clockwise }) }
}

const KINDS: [Kind; 5] = [
    Kind { name: "line", drawn: line_drawn, var: line_var },
    Kind { name: "circle", drawn: circle_drawn, var: circle_var },
    Kind { name: "arc", drawn: arc_drawn, var: arc_var },
    Kind { name: "ellipse", drawn: ellipse_drawn, var: ellipse_var },
    Kind { name: "ellipse arc", drawn: ellipse_arc_drawn, var: ellipse_arc_var },
];

/// The other side of a distance: a point, or another curve of the table.
struct Other {
    name: &'static str,
    var: CurveVar,
}

fn others(s: &mut Sketch, skip: &str) -> Vec<Other> {
    let mut sides = vec![Other { name: "point", var: CurveVar::Point { point: s.fixed(Point2 { x: 3.0, y: 8.0 }) } }];
    for kind in KINDS.iter().filter(|k| k.name != skip) {
        sides.push(Other { name: kind.name, var: (kind.var)(s) });
    }
    sides
}

/// One pair measured both ways: as two variables, and with the curve of the table drawn.
struct Measured<'c> {
    sketch: &'c Sketch,
    held: CurvesApart,
    drawn: SidesApart,
    name: String,
}

/// The pair, when the two ways part or the held one finds nothing.
fn parted(m: &Measured<'_>) -> Option<String> {
    let want = distance_ends(&m.sketch.problem, &m.held).map(|e| e.from.distance(e.to));
    let got = least_apart(&m.sketch.problem, &m.drawn).map(|e| e.from.distance(e.to));
    let tolerance = 1e-6 * m.sketch.place.scale.max(1.0);
    match (want, got) {
        (Some(w), Some(g)) if (w - g).abs() <= tolerance => None,
        _ => Some(format!("{}: held {want:?}, drawn {got:?}", m.name)),
    }
}

#[test]
fn a_drawn_curve_measures_as_the_same_curve_held_by_the_problem() {
    let mut failures = Vec::new();
    for place in PLACES {
        for kind in &KINDS {
            let mut s = Sketch::new(place);
            let held = (kind.var)(&mut s);
            for other in others(&mut s, kind.name) {
                let drawn = DistanceSide::Drawn((kind.drawn)(place));
                let from = Measured {
                    sketch: &s,
                    held: CurvesApart { from: held.clone(), to: other.var.clone() },
                    drawn: SidesApart { from: drawn.clone(), to: DistanceSide::Var(other.var.clone()) },
                    name: format!("{}: drawn {} -> {}", place.name, kind.name, other.name),
                };
                let to = Measured {
                    sketch: &s,
                    held: CurvesApart { from: other.var.clone(), to: held.clone() },
                    drawn: SidesApart { from: DistanceSide::Var(other.var.clone()), to: drawn },
                    name: format!("{}: {} -> drawn {}", place.name, other.name, kind.name),
                };
                failures.extend(parted(&from));
                failures.extend(parted(&to));
            }
        }
    }
    assert!(failures.is_empty(), "{} of the pairs part:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_drawn_spline_is_measured_by_nothing() {
    let mut s = Sketch::new(PLACES[0]);
    let point = CurveVar::Point { point: s.fixed(Point2 { x: 0.0, y: 0.0 }) };
    let spline = qymcad_curve2::BSpline::through(&qymcad_curve2::SplineThrough {
        nodes: vec![Point2 { x: 1.0, y: 1.0 }, Point2 { x: 5.0, y: 3.0 }, Point2 { x: 9.0, y: 1.0 }],
        handles: Vec::new(),
        closure: qymcad_curve2::Closure::Open,
    })
    .expect("a spline through three nodes");
    let sides = SidesApart { from: DistanceSide::Var(point), to: DistanceSide::Drawn(Curve::Spline(spline)) };
    assert_eq!(least_apart(&s.problem, &sides), None);
}
