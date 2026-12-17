//! The empty places of bodies a pick takes: the inside of a window that goes through. The one job owned here: which
//! rim the pointer stands inside where no face is under it. Looked at straight from above, the walls of a window show
//! as its thin rim alone, and what a click in the middle of it means is that rim.

use qymcad_curve2::Segment2;
use qymcad_doc::{NameId, TopoKind};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::{Angle, AxisLine, Best, Box2, Frame3, Point2, ring_area, ring_holds, tol};
use qymcad_mesh::NamedFace;
use qymcad_scene::{PlaneMet, SceneItem, plane_met};
use qymcad_select::SubRef;

use crate::space::probe::Probe;
use crate::{Hit, WantKind};

/// A hole of a flat face the pointer stands in: the body it is of, the plane of the face in the frame of the body, the
/// rim in that plane and the place under the pointer.
struct Opening<'a> {
    item: &'a SceneItem,
    frame: Frame3,
    rim: Vec<Point2>,
    at: Point2,
    /// How far along the sight the plane is met.
    t: f64,
}

/// THE WINDOW THE POINTER STANDS IN, for a tool that takes one ([`WantKind::Opening`]), as the edge of its rim nearest
/// the pointer: of the nearest body whose flat faces seen from their front have a hole there, the tightest of those
/// holes - in a recess with a window in its floor, the window. Asked where no face is under the pointer, so the hole is
/// empty all the way down; a rim something solid stands before, the table under parts looked at from below, is not
/// taken.
pub(crate) fn opening(probe: &Probe<'_>) -> Option<Hit> {
    if !probe.wants.takes(WantKind::Opening) {
        return None;
    }
    let sight = probe.ray(probe.at).line;
    let mut nearest = Best::least();
    for item in probe.scene.items().iter().filter(|item| probe.takes_item(item)) {
        let holes = holes_of(probe, item, sight.moved(item.world().inverse()));
        let depth = holes.iter().map(|hole| hole.t).fold(f64::INFINITY, f64::min);
        let edges = holes.iter().filter(|hole| probe.seen(item.world().point(hole.frame.lift(hole.at))));
        let tightest = edges.min_by(|a, b| ring_area(&a.rim).abs().total_cmp(&ring_area(&b.rim).abs()));
        if let Some(hit) = tightest.and_then(nearest_edge) {
            nearest.offer(depth, hit);
        }
    }
    nearest.found()
}

/// The holes of the flat faces of `item` the sight `sight`, in the frame of the body, passes through.
fn holes_of<'a>(probe: &Probe<'_>, item: &'a SceneItem, sight: AxisLine) -> Vec<Opening<'a>> {
    let flat = |face: &&NamedFace<NameId>| item.surface(face.name) == Some(SurfaceKind::Plane);
    let mut holes = Vec::new();
    for face in item.built().faces().iter().filter(flat) {
        let Some(plane) = item.built().face_plane(&face.name) else { continue };
        let frame = Frame3::from_normal(plane, Angle::ZERO);
        let Some(PlaneMet { t, at }) = plane_met(frame, sight) else { continue };
        if sight.direction.get().dot(plane.normal.get()) > 0.0 || !probe.ahead(t) {
            continue;
        }
        let at = frame.project(at);
        // the outline of a face is stitched only where the sight passes within its box
        let corners = item.built().face_corners(&face.name).map(|corner| frame.project(corner));
        if Box2::of_points(corners).meets(Box2::of_points([at]))
            && let Some(rim) = hole_round(item, face, frame, at)
        {
            holes.push(Opening { item, frame, rim, at, t });
        }
    }
    holes
}

/// The rim of the hole of `face` the place `at` of its plane `frame` lies in: it stands inside an even number of the
/// loops of the face, and the rim is the tightest of them. `None` on the face itself and outside it.
fn hole_round(item: &SceneItem, face: &NamedFace<NameId>, frame: Frame3, at: Point2) -> Option<Vec<Point2>> {
    let outline = item.built().mesh().face_outline(&face.face, frame).ok()?;
    let round: Vec<Vec<Point2>> = outline.loops.into_iter().filter(|ring| ring_holds(ring, at)).collect();
    if !round.len().is_multiple_of(2) {
        return None;
    }
    round.into_iter().min_by(|a, b| ring_area(a).abs().total_cmp(&ring_area(b).abs()))
}

/// A place on an edge of the rim, in its plane.
struct OnRim {
    name: NameId,
    at: Point2,
}

/// The edge of the rim of `opening` nearest its place: an edge lies on the rim when every point it is drawn by stands
/// within the sag of the drawing from it.
fn nearest_edge(opening: &Opening<'_>) -> Option<Hit> {
    let Opening { item, frame, rim, at, .. } = opening;
    let home = item.world().inverse();
    let of = item.element_of()?;
    let sides: Vec<Segment2> =
        rim.iter().zip(rim.iter().cycle().skip(1)).map(|(from, to)| Segment2 { from: *from, to: *to }).collect();
    let on_rim = |p: Point2| sides.iter().any(|side| side.distance(p) <= tol::SAG_MAX.mm);
    let mut nearest = Best::least();
    for edge in item.edges() {
        let drawn = edge.points().iter().map(|p| home.point(*p));
        let in_plane = |p: &qymcad_math::Point3| p.distance(frame.lift(frame.project(*p))) <= tol::HELD.mm;
        let laid: Option<Vec<Point2>> =
            drawn.map(|p| in_plane(&p).then(|| frame.project(p)).filter(|flat| on_rim(*flat))).collect();
        for piece in laid.unwrap_or_default().windows(2) {
            let run = Segment2 { from: piece[0], to: piece[1] };
            let on = run.from.lerp(run.to, run.nearest_share(*at));
            nearest.offer(on.distance(*at), OnRim { name: edge.key().name, at: on });
        }
    }
    let OnRim { name, at } = nearest.found()?;
    let at = item.world().point(frame.lift(at));
    Some(Hit::Edge { item: item.item(), edge: SubRef::on(of, TopoKind::Edge, name), at })
}
