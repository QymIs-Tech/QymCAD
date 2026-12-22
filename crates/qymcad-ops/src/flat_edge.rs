//! An edge of a body as a curve of a plane: the one laying of the edges the kernel built - with the points it drew
//! them through - into a plane, exact where the edge is a line or a circle, however the circle stands to the plane, a
//! spline within the sag of the mesh otherwise. Read by the projection of edges into a sketch and by the outline of a
//! face of a copy.

use core::f64::consts::{PI, TAU};

use qymcad_curve2::{
    Arc2, ArcRun, BSpline, Closure, Curve, EllipseArc2, Ends2, Segment2, SplineThrough, Sweep, Winding,
};
use qymcad_doc::NameId;
use qymcad_kernel_port::EdgeLine;
use qymcad_math::{Angle, Frame3, Placement, Point2, Point3, Vec3, tol};
use qymcad_mesh::{EdgeCircle, EdgeShape, MeshEdge};

/// AN EDGE OF A BODY LAID INTO THE PLANE `frame`, its points first carried by `carry`: a circle or an arc whose axis
/// stands along the normal of the plane lands as a circle or an arc, one seen at an angle as an ellipse or an arc of
/// one, one seen edge on as the line it covers, a straight edge as a line, any other as the spline through the points
/// the kernel laid it as, within the sag of the mesh. The one job for the projection of an edge into a sketch and the
/// outline of a face of a copy a machining lays. `None` for an edge that lands as no curve (one standing along the
/// normal of the plane).
#[must_use]
pub fn flat_edge(edge: &MeshEdge<NameId>, line: Option<&EdgeLine>, frame: Frame3, carry: Placement) -> Option<Curve> {
    let on = |p: Point3| frame.project(carry.point(p));
    if let EdgeShape::Circular(circle) = edge.shape {
        let axis = carry.rotation.apply_unit(circle.axis);
        if (axis.get().dot(frame.normal().get()).abs() - 1.0).abs() <= tol::SAME_WAY {
            let centre = on(circle.centre);
            let radius = circle.radius.mm;
            if edge.start.distance(edge.end) <= tol::WELD.mm {
                return Some(Curve::Round(Arc2 { centre, radius, start: Angle::ZERO, sweep: Sweep::Whole }));
            }
            let run = ArcRun { from: (on(edge.start) - centre).heading(), to: (on(edge.end) - centre).heading() };
            let winding = passing(run, (on(edge.middle) - centre).heading());
            // the one arc from its ends, at the radius of its circle; an edge it cannot make one of is drawn as its
            // line
            let ends = Ends2 { start: on(edge.start), end: on(edge.end) };
            if let Some(arc) = Arc2::from_ends(centre, ends, winding) {
                return Some(Curve::Round(Arc2 { radius, ..arc }));
            }
        } else if let Some(curve) = tilted(edge, circle, frame, carry) {
            return Some(curve);
        }
    }
    let mut points: Vec<Point2> = match line {
        Some(line) if line.points.len() >= 2 => line.points.iter().map(|p| on(*p)).collect(),
        Some(_) | None => vec![on(edge.start), on(edge.middle), on(edge.end)],
    };
    points.dedup_by(|a, b| a.distance(*b) <= tol::WELD.mm);
    let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) else { return None };
    let chord = last - first;
    let straight = chord.length() > tol::WELD.mm
        && points.iter().all(|p| {
            let off = *p - first;
            (off.x * chord.y - off.y * chord.x).abs() / chord.length() <= tol::WELD.mm
        });
    if straight {
        return Some(Curve::Line(Segment2 { from: first, to: last }));
    }
    let closure = if points.len() > 2 && first.distance(last) <= tol::WELD.mm {
        points.pop();
        Closure::Closed
    } else {
        Closure::Open
    };
    if points.len() < 2 {
        return None;
    }
    thinned(&points, closure).map(Curve::Spline)
}

/// The way an arc of the angles `run` turns to pass its `middle`.
fn passing(run: ArcRun, middle: Angle) -> Winding {
    let from = |angle: Angle| (angle.to_radians() - run.from.to_radians()).rem_euclid(TAU);
    if from(middle) <= from(run.to) { Winding::CounterClockwise } else { Winding::Clockwise }
}

/// A CIRCLE SEEN AT AN ANGLE, exact: the diameter of it that lies along the plane keeps its length and is the major
/// axis, the one square to it is foreshortened and is the minor, and the angles round the circle are the eccentric
/// angles of the ellipse. Seen edge on, its minor axis within [`tol::WELD`], it is the line it covers. `None` when its
/// axis stands along the normal, where no diameter is singled out.
fn tilted(edge: &MeshEdge<NameId>, circle: EdgeCircle, frame: Frame3, carry: Placement) -> Option<Curve> {
    let axis = carry.rotation.apply_unit(circle.axis).get();
    let centre = carry.point(circle.centre);
    let along = axis.cross(frame.normal().get()).unit()?.get();
    let seen = |way: Vec3| frame.project(centre + way * circle.radius.mm) - frame.project(centre);
    let square = axis.cross(along);
    // the minor axis a quarter turn counter-clockwise of the major, whichever side the circle is seen from
    let across = if seen(along).cross(seen(square)) < 0.0 { -square } else { square };
    let turn = |p: Point3| {
        let spoke = carry.point(p) - centre;
        Angle::radians(spoke.dot(across).atan2(spoke.dot(along)))
    };
    let whole = edge.start.distance(edge.end) <= tol::WELD.mm;
    let run = ArcRun { from: turn(edge.start), to: turn(edge.end) };
    let sweep = if whole { Sweep::Whole } else { Sweep::between(run, passing(run, turn(edge.middle))) };
    let start = if whole { Angle::ZERO } else { run.from };
    let oval = EllipseArc2 { centre: frame.project(centre), major: seen(along), minor: seen(across), start, sweep };
    Some(if oval.minor.length() > tol::WELD.mm { Curve::Oval(oval) } else { Curve::Line(edge_on(&oval)) })
}

/// The segment an ellipse with no width covers: from the least share of its major axis it reaches to the greatest, run
/// the way its ends stand.
fn edge_on(oval: &EllipseArc2) -> Segment2 {
    let start = oval.start.to_radians();
    let swept = oval.sweep.radians();
    let reaches = |angle: f64| ((angle - start) * swept.signum()).rem_euclid(TAU) <= swept.abs();
    let first = start.cos();
    let last = (start + swept).cos();
    let lowest = if reaches(PI) { -1.0 } else { first.min(last) };
    let most = if reaches(0.0) { 1.0 } else { first.max(last) };
    let at = |share: f64| oval.centre + oval.major * share;
    if last < first { Segment2 { from: at(most), to: at(lowest) } } else { Segment2 { from: at(lowest), to: at(most) } }
}

/// How many nodes the spline of a curved edge is first laid through, doubled until it runs within the sag of the
/// mesh: few enough that a gentle curve stays light, enough that the first try is a spline of a few spans.
const NODES_FIRST: usize = 8;
/// The most nodes the spline of a curved edge is laid through: each node is a point of the sketch the solver holds.
/// Measured on a circle 20 across seen at 30 deg: laid through every point of its mesh it put more than 70 points into
/// the sketch, and through at most 64 nodes it ran within the sag of the mesh.
const NODES_MOST: usize = 64;

/// THE SPLINE OF A CURVED EDGE THROUGH A FEW OF ITS POINTS: through `NODES_FIRST` points picked evenly along it, then
/// twice as many, until every point of the edge stands within the sag of the mesh (`tol::SAG_MAX`) of the spline, or
/// `NODES_MOST` are taken, or every point is. The ends of an open edge are always nodes. Reported behaviour: faces and
/// edges projected from a 3D pick hung the program, a curve projected as a heap of points.
fn thinned(points: &[Point2], closure: Closure) -> Option<BSpline> {
    let mut count = NODES_FIRST.min(points.len());
    loop {
        let nodes = evenly(points, count, closure);
        let spline = BSpline::through(&SplineThrough { handles: vec![None; nodes.len()], nodes, closure }).ok()?;
        let laid = Curve::Spline(spline.clone());
        let within = points.iter().all(|p| laid.nearest(*p).point.distance(*p) <= tol::SAG_MAX.mm);
        if within || count >= points.len() || count >= NODES_MOST {
            return Some(spline);
        }
        count = (count * 2).min(points.len()).min(NODES_MOST);
    }
}

/// `count` of `points` picked evenly by their order: an open run keeps its first and its last.
fn evenly(points: &[Point2], count: usize, closure: Closure) -> Vec<Point2> {
    let n = points.len();
    if count >= n {
        return points.to_vec();
    }
    let gaps = match closure {
        Closure::Open => count.saturating_sub(1).max(1),
        Closure::Closed => count,
    };
    (0..count).filter_map(|k| points.get((k * (n - 1) / gaps).min(n - 1)).copied()).collect()
}
