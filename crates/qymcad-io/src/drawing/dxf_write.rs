//! DXF write: an R2000 drawing with an ENTITIES section of LINE, CIRCLE, ARC, ELLIPSE and SPLINE, each curve the
//! entity it is, in millimetres as its header names - R2000 is the first version whose readers take an ELLIPSE and a
//! SPLINE as plainly as a LINE.
//!
//! DXF runs Y upwards as the sketch does. Arcs and ellipses in DXF run counter-clockwise from start to end, so a
//! clockwise curve has its ends swapped.

use dxf::entities::{Arc, Circle, Ellipse, Entity, EntityType, Line, Spline};
use dxf::enums::{AcadVersion, Units};
use dxf::{Drawing, Point, Vector};
use qymcad_curve2::{Arc2, BSpline, Curve, EllipseArc2, Sweep};
use qymcad_math::{Angle, Point2, Vec2};

use crate::format::FormatId;
use crate::refusal::{FileRefusal, FileSpot};

/// How close to a whole turn a sweep is one.
const WHOLE: f64 = 1e-12;

/// The DXF of the curves.
pub(crate) fn write(curves: &[Curve]) -> Result<Vec<u8>, FileRefusal> {
    let mut drawing = Drawing::new();
    drawing.header.version = AcadVersion::R2000;
    drawing.header.default_drawing_units = Units::Millimeters;
    for curve in curves {
        let specific = match curve {
            Curve::Line(s) => EntityType::Line(Line::new(at(s.from), at(s.to))),
            Curve::Round(a) => round(a),
            Curve::Oval(e) => EntityType::Ellipse(ellipse(e)),
            Curve::Spline(b) => EntityType::Spline(spline(b)),
        };
        drawing.add_entity(Entity::new(specific));
    }
    let mut out = Vec::new();
    drawing.save(&mut out).map_err(|_| FileRefusal::Broken { format: FormatId::Dxf, at: FileSpot::Whole })?;
    Ok(out)
}

fn at(p: Point2) -> Point {
    Point::new(p.x, p.y, 0.0)
}

/// A circle, or an arc running counter-clockwise from start to end.
fn round(a: &Arc2) -> EntityType {
    match a.sweep {
        Sweep::Whole => EntityType::Circle(Circle::new(at(a.centre), a.radius)),
        Sweep::Part(s) => {
            let (from, sweep) = if s.to_radians() < 0.0 {
                (a.start.to_degrees() + s.to_degrees(), -s.to_degrees())
            } else {
                (a.start.to_degrees(), s.to_degrees())
            };
            // both angles within a turn, as the released program wrote them: an arc from 270 deg through a half turn
            // ends at 90, not at 450
            let start = from.rem_euclid(360.0);
            EntityType::Arc(Arc::new(at(a.centre), a.radius, start, (start + sweep).rem_euclid(360.0)))
        }
    }
}

/// The ELLIPSE of an ellipse. DXF holds the greater semi-axis as a vector, the lesser as its ratio turned a quarter
/// counter-clockwise, and the angles from start to end counter-clockwise: an ellipse whose lesser axis is the
/// greater, or runs a quarter clockwise, or which runs clockwise is turned round to that.
fn ellipse(e: &EllipseArc2) -> Ellipse {
    let mut major = e.major;
    let mut minor = e.minor;
    let mut from = e.start.to_radians();
    let mut sweep = match e.sweep {
        Sweep::Whole => Angle::TURN.to_radians(),
        Sweep::Part(s) => s.to_radians(),
    };
    // the lesser the greater: c + M cos t + N sin t = c + N cos u + (-M) sin u, u = t - pi/2
    if minor.length() > major.length() {
        let old_major = major;
        major = minor;
        minor = -old_major;
        from -= Angle::HALF_TURN.to_radians() / 2.0;
    }
    // the lesser a quarter clockwise of the greater: c + M cos t + N sin t = c + M cos(-t) + (-N) sin(-t)
    if major.cross(minor) < 0.0 {
        minor = -minor;
        from = -from;
        sweep = -sweep;
    }
    if sweep < 0.0 {
        from += sweep;
        sweep = -sweep;
    }
    let turn = Angle::TURN.to_radians();
    let start = from.rem_euclid(turn);
    let whole = sweep >= turn - WHOLE;
    let length = |v: Vec2| v.length();
    Ellipse {
        center: Point::new(e.centre.x, e.centre.y, 0.0),
        major_axis: Vector::new(major.x, major.y, 0.0),
        minor_axis_ratio: length(minor) / length(major),
        start_parameter: if whole { 0.0 } else { start },
        end_parameter: if whole { turn } else { start + sweep },
        ..Default::default()
    }
}

/// The SPLINE of a spline: its cubic B-spline as it is, its poles and its knots.
fn spline(b: &BSpline) -> Spline {
    let control_points = b.poles().iter().map(|p| at(*p)).collect();
    let mut out = Spline { degree_of_curve: 3, control_points, knot_values: b.knots().to_vec(), ..Default::default() };
    out.set_is_planar(true);
    out
}
