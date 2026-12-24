//! The curve an edge runs along, from the two surfaces it parts.
//!
//! Two planes meet in a straight line. Two surfaces turning about one axis - a cylinder, a cone, a sphere, a torus, or
//! a plane square to the axis - meet in circles, found in the cut through the axis: a rounding meets a corner's sphere
//! in a circle of its own radius, a cap meets a wall in the wall's circle. A plane along a cylinder's axis meets it in
//! straight lines, and a plane across it at a slant in an ellipse. Every curve found is checked against the edge's own
//! points; where none fits - two surfaces meeting in a curve that is no line and no circle, or meeting at a graze - the
//! edge keeps its points.

use core::f64::consts::FRAC_PI_2;

use qymcad_math::measure::Circle3;
use qymcad_math::{AxisLine, Length, Plane, Point3, Unit3, Vec3};

use crate::boundary::{Beyond, Boundaries, Edge};
use crate::geometry::{AxisPair, SAME_AXIS, radial, same_axis};
use crate::partition::Partition;
use crate::refine::{Meeting, settle};
use crate::surface::{Near, Surface};
use crate::{EdgeEllipse, EdgeEnds, Stop, Stopped, Tolerance, heard};
use qymcad_math::fit::mean;
use qymcad_value::real;

/// Two surfaces' axes may stand apart by ten distance tolerances and this share of the larger radius and still be
/// one axis for a circle between them: the axis of a curved face is fitted on that face alone.
const AXIS_NEAR_SHARE: f64 = 0.02;

/// How many distance tolerances an edge's point may lie off its curve, beside the room two tangent surfaces leave.
const CURVE_WITHIN: f64 = 10.0;

/// A plane cutting a cylinder at a cosine under this is along it: lines, not an ellipse.
const ALONG_CYLINDER: f64 = 1e-3;

/// A circle smaller than this is no circle.
const LEAST_RADIUS: f64 = 1e-9;

/// The curve found for an edge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Traced {
    Line(AxisLine),
    Circle(Circle3),
    Ellipse(EdgeEllipse),
    /// No line, circle or ellipse fits: the edge keeps its points.
    Unfitted,
    /// A smooth curve through the points of the edge, drawn on both its surfaces ([`crate::fair`]).
    Drawn,
}

/// The curve of every edge of `bounds`.
pub(crate) fn curves(
    bounds: &Boundaries,
    part: &Partition,
    tol: &Tolerance,
    stop: &dyn Stop,
) -> Result<Vec<Traced>, Stopped> {
    let mut out = Vec::with_capacity(bounds.edges.len());
    for edge in &bounds.edges {
        heard(stop)?;
        out.push(trace(edge, part, tol));
    }
    Ok(out)
}

/// The curve of one edge.
fn trace(edge: &Edge, part: &Partition, tol: &Tolerance) -> Traced {
    let right = match edge.right {
        Beyond::Region(r) => part.surface(r),
        Beyond::Open => None,
    };
    let Some(first) = part.surface(edge.left) else { return Traced::Unfitted };
    let Some(second) = right else { return Traced::Unfitted };
    // two sides on one and the same surface (the halves of a crest a thread is cut into) meet where the plane through
    // their axis cut them, on no circle about that axis: a circle at the mean height of a diagonal side 0.153 mm high
    // fits its ends 0.076 off, inside the room left for tangent surfaces, and the loop of each half does not close
    if first == second {
        return Traced::Unfitted;
    }
    let pair = Pair { first, second };
    let near = CURVE_WITHIN * tol.distance + AXIS_NEAR_SHARE * size(first).max(size(second));
    let circle = common_axis(&pair, near).and_then(|axis| circle_about(&pair, axis, &edge.points));
    [circle, line(&pair, &edge.points), ellipse(&pair)]
        .into_iter()
        .flatten()
        .find(|curve| fits(curve, &edge.points, edge.ends, tol, &pair))
        // THE POINTS AS THE MESH HAS THEM: each is a corner of triangles of both faces, so it lies within the
        // tolerance of both already; putting it on them moved it by at most four tolerances at the cost of 5.3 s on
        // 225 154 triangles - as long as splitting them into regions takes
        .unwrap_or(Traced::Unfitted)
}

/// The two surfaces an edge parts.
struct Pair<'a> {
    first: &'a Surface,
    second: &'a Surface,
}

/// The radius a surface curves by, or zero for a plane and a cone, whose curving varies.
fn size(s: &Surface) -> f64 {
    match s {
        Surface::Cylinder { radius, .. } | Surface::Sphere { radius, .. } => *radius,
        Surface::Torus { major, .. } => *major,
        Surface::Plane(_)
        | Surface::Cone { .. }
        | Surface::Helix(_)
        | Surface::RoundHelix(_)
        | Surface::Coil(_)
        | Surface::Spline(_)
        | Surface::Free { .. } => 0.0,
    }
}

/// `s` seen about `axis`: the axis itself where `s` turns about it - a plane's normal along it (the plane's normal is
/// taken: it is fitted on a whole face, the axis on a curved one), a sphere's centre on it, a surface of revolution's
/// own axis on it.
fn about(s: &Surface, axis: AxisLine, near: f64) -> Option<AxisLine> {
    match s {
        Surface::Plane(plane) => {
            let along = plane.normal.get().dot(axis.direction.get());
            let parallel = along.abs() > SAME_AXIS.cos();
            let normal = if along < 0.0 { plane.normal.reversed() } else { plane.normal };
            parallel.then_some(AxisLine { origin: axis.origin, direction: normal })
        }
        Surface::Sphere { centre, .. } => (axis.distance(*centre) < near).then_some(axis),
        Surface::Cylinder { .. }
        | Surface::Cone { .. }
        | Surface::Torus { .. }
        | Surface::Helix(_)
        | Surface::RoundHelix(_)
        | Surface::Coil(_)
        | Surface::Spline(_)
        | Surface::Free { .. } => {
            s.axis().filter(|own| same_axis(AxisPair { first: axis, other: *own }, near)).map(|_| axis)
        }
    }
}

/// The axis both surfaces turn about. A helix and a coil meet what turns about their axis in a curve that winds, not
/// in a circle, and give none.
fn common_axis(pair: &Pair<'_>, near: f64) -> Option<AxisLine> {
    if let Some(axis) = pair.first.axis() {
        return about(pair.second, axis, near);
    }
    if let Some(axis) = pair.second.axis() {
        return about(pair.first, axis, near);
    }
    match (pair.first, pair.second) {
        (Surface::Plane(plane), Surface::Sphere { centre, .. })
        | (Surface::Sphere { centre, .. }, Surface::Plane(plane)) => {
            Some(AxisLine { origin: *centre, direction: plane.normal })
        }
        (Surface::Sphere { centre: one, .. }, Surface::Sphere { centre: other, .. }) => {
            (*other - *one).unit().map(|direction| AxisLine { origin: *one, direction })
        }
        _ => None,
    }
}

/// The two surfaces' signed distances at a point of the cut through an axis, in the half-plane of a given way out.
struct InTheCut<'a> {
    pair: &'a Pair<'a>,
    axis: AxisLine,
    out: Unit3,
}

/// A place in the cut through an axis: how far along the axis and how far out from it.
#[derive(Clone, Copy, Debug)]
struct CutPlace {
    height: f64,
    reach: f64,
}

impl InTheCut<'_> {
    fn point(&self, place: CutPlace) -> Point3 {
        self.axis.origin + self.axis.direction.get() * place.height + self.out.get() * place.reach
    }
}

impl Meeting for InTheCut<'_> {
    fn unknowns(&self) -> usize {
        2
    }

    fn rows(&self) -> usize {
        2
    }

    fn residuals(&self, at: &[f64], out: &mut [f64]) {
        let point = self.point(CutPlace { height: at[0], reach: at[1] });
        out[0] = self.pair.first.signed(point).unwrap_or(0.0);
        out[1] = self.pair.second.signed(point).unwrap_or(0.0);
    }
}

/// The circle the two surfaces meet in about `axis`, nearest the edge's points: found in the cut through the axis
/// that holds the points' mean, as the (height, distance) both surfaces pass through.
fn circle_about(pair: &Pair<'_>, axis: AxisLine, points: &[Point3]) -> Option<Traced> {
    let middle = mean(points.iter().copied())?;
    let from_axis = middle - axis.origin;
    let out = radial(from_axis, axis.direction).unit().unwrap_or_else(|| axis.direction.any_perpendicular());
    let count = points.len();
    let height = points.iter().map(|p| (*p - axis.origin).dot(axis.direction.get())).sum::<f64>() / real(count);
    let reach = points.iter().map(|p| radial(*p - axis.origin, axis.direction).length()).sum::<f64>() / real(count);
    let cut = InTheCut { pair, axis, out };
    let found = settle(&[height, reach], &cut);
    let up = *found.first()?;
    let across = *found.get(1)?;
    if across <= LEAST_RADIUS {
        return None;
    }
    let centre = axis.origin + axis.direction.get() * up;
    Circle3::new(centre, axis.direction, Length::mm(across)).map(Traced::Circle)
}

/// The straight line two planes meet in, or a plane along a cylinder's axis, nearest the edge's points; it runs the
/// way the points do.
fn line(pair: &Pair<'_>, points: &[Point3]) -> Option<Traced> {
    let first = *points.first()?;
    let last = *points.last()?;
    let middle = mean(points.iter().copied())?;
    let run = last - first;
    let along = |d: Unit3| if d.get().dot(run) < 0.0 { d.reversed() } else { d };
    match (pair.first, pair.second) {
        (Surface::Plane(one), Surface::Plane(other)) => {
            let direction = one.normal.get().cross(other.normal.get()).unit()?;
            let origin =
                middle - off_both([one, other].map(|plane| Near { off: plane.depth(middle), normal: plane.normal }));
            Some(Traced::Line(AxisLine { origin, direction: along(direction) }))
        }
        (Surface::Plane(plane), Surface::Cylinder { axis, radius })
        | (Surface::Cylinder { axis, radius }, Surface::Plane(plane)) => {
            let normal = plane.normal.get();
            if normal.dot(axis.direction.get()).abs() > SAME_AXIS.sin() {
                return None;
            }
            let depth = plane.depth(axis.origin);
            let foot = axis.origin - normal * depth;
            let origin = if depth.abs() >= *radius {
                foot
            } else {
                let aside = axis.direction.get().cross(normal).unit()?.get() * (radius * radius - depth * depth).sqrt();
                let one = foot + aside;
                let other = foot - aside;
                if one.distance(middle) < other.distance(middle) { one } else { other }
            };
            Some(Traced::Line(AxisLine { origin, direction: along(axis.direction) }))
        }
        _ => None,
    }
}

/// The shortest step whose taking back leaves a point on both of two surfaces that cross, told by how far it stands
/// off each and the normal there.
pub(crate) fn off_both(both: [Near; 2]) -> Vec3 {
    let [one, other] = both;
    let cosine = one.normal.get().dot(other.normal.get());
    let determinant = 1.0 - cosine * cosine;
    let by_one = (one.off - cosine * other.off) / determinant;
    let by_other = (other.off - cosine * one.off) / determinant;
    one.normal.get() * by_one + other.normal.get() * by_other
}

/// THE ELLIPSE A PLANE CUTS A CYLINDER IN AT A SLANT: its centre where the axis meets the plane, the minor half-axis
/// the radius, square to both the axis and the normal, the major one the radius over the cosine between them. A plane
/// square to the axis gives a circle and one along it lines; both are found elsewhere.
fn ellipse(pair: &Pair<'_>) -> Option<Traced> {
    let cut = match (pair.first, pair.second) {
        (Surface::Plane(plane), Surface::Cylinder { axis, radius })
        | (Surface::Cylinder { axis, radius }, Surface::Plane(plane)) => {
            Slant { plane: *plane, axis: *axis, radius: *radius }
        }
        _ => return None,
    };
    let Slant { plane, axis, radius } = cut;
    let normal = plane.normal;
    let cosine = normal.get().dot(axis.direction.get());
    if cosine.abs() < ALONG_CYLINDER || cosine.abs() > SAME_AXIS.cos() {
        return None;
    }
    let centre = axis.origin + axis.direction.get() * ((plane.origin - axis.origin).dot(normal.get()) / cosine);
    let small = axis.direction.get().cross(normal.get()).unit()?;
    let major_direction = normal.get().cross(small.get()).unit()?;
    Some(Traced::Ellipse(EdgeEllipse {
        centre,
        normal,
        major_direction,
        major: Length::mm(radius / cosine.abs()),
        minor: Length::mm(radius),
    }))
}

/// A plane and a cylinder it cuts.
struct Slant {
    plane: Plane,
    axis: AxisLine,
    radius: f64,
}

/// The way from the nearest place of a curve to `q`; none from an edge that keeps its points.
pub(crate) fn curve_miss(curve: &Traced, q: Point3) -> Vec3 {
    match curve {
        Traced::Line(line) => q - line.nearest(q),
        Traced::Circle(circle) => {
            let d = q - circle.centre();
            let out = radial(d, circle.axis());
            // on the axis every way out is as near
            let way = out.unit().unwrap_or_else(|| circle.axis().any_perpendicular());
            d - way.get() * circle.radius().mm
        }
        Traced::Ellipse(ellipse) => {
            let d = q - ellipse.centre;
            let big = ellipse.major_direction.get();
            let small = ellipse.normal.get().cross(big);
            let on_big = d.dot(big);
            let on_small = d.dot(small);
            let major = ellipse.major.mm;
            let minor = ellipse.minor.mm;
            let param = (on_small / minor).atan2(on_big / major);
            d - big * (major * param.cos()) - small * (minor * param.sin())
        }
        Traced::Unfitted | Traced::Drawn => Vec3::ZERO,
    }
}

/// Whether every point of the edge lies on `curve`: within ten tolerances, and wider by the room two tangent surfaces
/// leave - a point within the tolerance of both stands up to sqrt(2 x tolerance x radius) off the line they touch
/// along - and the points show the curve.
fn fits(curve: &Traced, points: &[Point3], ends: EdgeEnds, tol: &Tolerance, pair: &Pair<'_>) -> bool {
    let reach =
        CURVE_WITHIN * tol.distance + 2.0 * (2.0 * tol.distance * size(pair.first).max(size(pair.second))).sqrt();
    points.iter().all(|q| curve_miss(curve, *q).length() <= reach) && shown(curve, points, ends)
}

/// Whether the edge's points show the arc: no step between two neighbours turns more than a right angle about its
/// centre. Any circle passes through two points - the straight side of a triangle, 160 deg round a circle of 2.56
/// where a plane met a sphere on a printed gear, was taken for the arc and made its face 3 400 times its triangle. A
/// mesh drawn from a real arc steps far shorter: 16 deg on a cylinder from a print file.
fn shown(curve: &Traced, points: &[Point3], closed: EdgeEnds) -> bool {
    let about = match curve {
        Traced::Circle(circle) => AxisLine { origin: circle.centre(), direction: circle.axis() },
        Traced::Ellipse(ellipse) => AxisLine { origin: ellipse.centre, direction: ellipse.normal },
        Traced::Line(_) | Traced::Unfitted | Traced::Drawn => return true,
    };
    if points.len() < 2 {
        return false;
    }
    let out = |q: Point3| -> Vec3 { radial(q - about.origin, about.direction) };
    let steps = points.windows(2).map(|w| out(w[0]).angle_to(out(w[1])).to_radians());
    let closing = match closed {
        EdgeEnds::Closed => Some(out(points[points.len() - 1]).angle_to(out(points[0])).to_radians()),
        EdgeEnds::Between { .. } => None,
    };
    steps.chain(closing).all(|turn| turn <= FRAC_PI_2)
}

#[cfg(test)]
mod tests;
