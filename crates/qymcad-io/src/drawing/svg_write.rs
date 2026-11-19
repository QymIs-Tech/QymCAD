//! SVG write: every curve as the SVG element it is - a line, a circle, an arc, an elliptic arc, a path of cubic
//! Beziers for a spline - in millimetres, Y turned downwards as SVG runs it, the view box the extents of the curves
//! with a margin as the released program took it. Numbers go to six decimals where the released program wrote four:
//! a whole ellipse is two half arcs, whose centre a reader finds from their ends, and ends rounded to four decimals
//! read back 0.05 mm off (an ellipse of 44 x 32 mm).

use std::fmt::Write as _;

use qymcad_curve2::{Curve, Sweep};
use qymcad_math::{Angle, Box2, Point2};

/// The margin around the curves, as a share of their larger extent.
const MARGIN: f64 = 0.05;

/// The least margin, mm.
const LEAST_MARGIN: f64 = 1.0;

/// The width of a stroke as a share of the larger side of the sheet.
const STROKE: f64 = 0.003;

/// The least width of a stroke, mm.
const LEAST_STROKE: f64 = 0.1;

/// The points whose box the sheet spans, as the released program took them: the ends of a line, the square round the
/// whole circle of an arc or a circle (and the end of the arc), 49 points along an ellipse or a spline.
fn extent_points(curve: &Curve) -> Vec<Point2> {
    match curve {
        Curve::Line(segment) => vec![segment.from, segment.to],
        Curve::Round(arc) => {
            let r = arc.radius;
            let c = arc.centre;
            let mut out = vec![Point2 { x: c.x - r, y: c.y - r }, Point2 { x: c.x + r, y: c.y + r }];
            if arc.sweep != Sweep::Whole {
                out.push(curve.at(curve.range().to));
            }
            out
        }
        Curve::Oval(_) | Curve::Spline(_) => {
            let range = curve.range();
            (0..=EXTENT_SAMPLES)
                .map(|k| curve.at(range.from + (range.to - range.from) * f64::from(k) / f64::from(EXTENT_SAMPLES)))
                .collect()
        }
    }
}

/// The steps along an ellipse or a spline its extent is taken at.
const EXTENT_SAMPLES: u32 = 48;

/// The SVG of the curves.
pub(crate) fn write(curves: &[Curve]) -> Vec<u8> {
    let bounds = Box2::of_points(curves.iter().flat_map(extent_points));
    let (min, max) = match bounds {
        Box2::Spanned(s) => (s.min, s.max),
        Box2::Empty => (Point2::ORIGIN, Point2::ORIGIN),
    };
    let size = bounds.size();
    let pad = (size.x.max(size.y) * MARGIN).max(LEAST_MARGIN);
    let width = size.x + 2.0 * pad;
    let height = size.y + 2.0 * pad;
    // from the sketch to the sheet: x - xmin + pad, ymax - y + pad
    let sheet = |p: Point2| Point2 { x: p.x - min.x + pad, y: max.y - p.y + pad };
    let stroke = (width.max(height) * STROKE).max(LEAST_STROKE);
    let mut text = String::new();
    let _ = writeln!(
        text,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.3}mm\" height=\"{height:.3}mm\" \
         viewBox=\"0 0 {width:.3} {height:.3}\">"
    );
    let _ = writeln!(text, "  <g fill=\"none\" stroke=\"black\" stroke-width=\"{stroke:.3}\">");
    for curve in curves {
        match curve {
            Curve::Line(segment) => {
                let from = sheet(segment.from);
                let to = sheet(segment.to);
                let _ = writeln!(
                    text,
                    "    <line x1=\"{:.6}\" y1=\"{:.6}\" x2=\"{:.6}\" y2=\"{:.6}\"/>",
                    from.x, from.y, to.x, to.y
                );
            }
            Curve::Round(arc) if arc.sweep == Sweep::Whole => {
                let centre = sheet(arc.centre);
                let _ = writeln!(
                    text,
                    "    <circle cx=\"{:.6}\" cy=\"{:.6}\" r=\"{:.6}\"/>",
                    centre.x, centre.y, arc.radius
                );
            }
            Curve::Round(_) | Curve::Oval(_) => {
                let _ = writeln!(text, "    <path d=\"{}\"/>", elliptic(curve, &sheet));
            }
            // a spline is a path of the cubic Beziers of SVG itself, one a span
            Curve::Spline(spline) => {
                let pieces = spline.beziers();
                let Some(first) = pieces.first() else { continue };
                let begin = sheet(first.start);
                let mut path = format!("M {:.6} {:.6}", begin.x, begin.y);
                for piece in &pieces {
                    let (pull, pull_back, end) = (sheet(piece.start_pull), sheet(piece.end_pull), sheet(piece.end));
                    let _ = write!(
                        path,
                        " C {:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                        pull.x, pull.y, pull_back.x, pull_back.y, end.x, end.y
                    );
                }
                let _ = writeln!(text, "    <path d=\"{path}\"/>");
            }
        }
    }
    text.push_str("  </g>\n</svg>\n");
    text.into_bytes()
}

/// An arc or an ellipse as the elliptic arcs of SVG, a whole one as two halves: an arc of SVG from a point to the
/// same point draws nothing.
fn elliptic(curve: &Curve, sheet: &dyn Fn(Point2) -> Point2) -> String {
    let range = curve.range();
    let whole = curve.is_closed();
    let (rx, ry, tilt, turn_sign) = match curve {
        Curve::Round(a) => (a.radius, a.radius, 0.0, sweep_sign(a.sweep)),
        Curve::Oval(e) => {
            // the angle runs counter-clockwise when the minor axis is a quarter counter-clockwise of the major and
            // the sweep positive, or both the other way
            let frame = if e.major.cross(e.minor) > 0.0 { 1.0 } else { -1.0 };
            (
                e.major.length(),
                e.minor.length(),
                -e.major.heading().to_radians().to_degrees(),
                frame * sweep_sign(e.sweep),
            )
        }
        Curve::Line(_) | Curve::Spline(_) => (0.0, 0.0, 0.0, 1.0),
    };
    // The sweep flag 1 runs the angle of the SVG formula (x = cx + rx cos t, y = cy + ry sin t, in the sheet's own
    // coordinates) upwards. The sheet's Y runs down, so a turn counter-clockwise in the sketch runs that angle
    // downwards: flag 0. Reported behaviour: a quarter arc written with flag 1 read back bulging the other way,
    // 2.93 mm off at its middle for a radius of 5 mm.
    let flag = u8::from(turn_sign < 0.0);
    // a circle's arc has no tilt, written as the released program wrote it: `0`
    let tilt_text = if matches!(curve, Curve::Round(_)) { String::from("0") } else { format!("{tilt:.6}") };
    let halves: u32 = if whole { 2 } else { 1 };
    let begin = sheet(curve.at(range.from));
    let mut d = format!("M {:.6} {:.6}", begin.x, begin.y);
    let sweep = match curve {
        Curve::Round(a) => sweep_of(a.sweep),
        Curve::Oval(e) => sweep_of(e.sweep),
        Curve::Line(_) | Curve::Spline(_) => Angle::ZERO,
    };
    for k in 1..=halves {
        let t = range.from + (range.to - range.from) * f64::from(k) / f64::from(halves);
        let p = sheet(curve.at(t));
        let large = u8::from(sweep.to_radians().abs() / f64::from(halves) > Angle::HALF_TURN.to_radians());
        let _ = write!(d, " A {rx:.6} {ry:.6} {tilt_text} {large} {flag} {:.6} {:.6}", p.x, p.y);
    }
    d
}

/// The sign of a sweep: positive counter-clockwise.
fn sweep_sign(sweep: Sweep) -> f64 {
    match sweep {
        Sweep::Whole => 1.0,
        Sweep::Part(a) => a.to_radians().signum(),
    }
}

/// The angle a sweep runs.
fn sweep_of(sweep: Sweep) -> Angle {
    match sweep {
        Sweep::Whole => Angle::TURN,
        Sweep::Part(a) => a,
    }
}
