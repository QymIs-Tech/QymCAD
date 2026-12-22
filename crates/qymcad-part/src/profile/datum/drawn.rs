//! The datum a tool in hand would make, drawn before Enter in the colour of a datum preview: a plane as a square of
//! half side 30 about its origin along its own axes, an axis as the piece the view draws a datum axis as
//! ([`qymcad_scene::AXIS_HALF`], 45 either way of its origin), a point as a cross 5 either way along the axes of the
//! part - the sizes the released command drew them at (`draw_datum_preview`). The square and the cross are the
//! preview's own: the view draws a plane at a share of the model and a point as a dot. The one job owned here: where
//! the drawing stands, by the rules the handles and the rebuild place a datum by, so what is drawn is where Enter puts
//! the datum.

use qymcad_doc::Axis3;
use qymcad_math::{AxisLine, Point2, Point3, Vec3};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayList, OverlayRole, Space, Stroke};
use qymcad_tool::{SlotValue, ToolRead, ToolState};

use super::handles::{laid_plane, point};
use super::{Datum, Hooked, Keys};
use crate::common::{element_of, seen_ref};

/// The half side of the square a plane is previewed as, mm.
const PLANE_HALF: f64 = 30.0;

/// How far the cross of a point reaches either way along each axis of the world, mm.
const POINT_ARM: f64 = 5.0;

/// The width of the square of a plane and of the cross of a point, points.
const THIN: f64 = 1.6;

/// The width of the piece of an axis, points.
const AXIS_WIDTH: f64 = 2.4;

/// THE DATUM THE TOOL IN HAND WOULD MAKE, drawn: nothing while what it stands on is not picked, or not built.
pub(super) fn drawn(tool: &Hooked, state: &ToolState, read: &ToolRead<'_>) -> OverlayList {
    let keys = &tool.keys;
    let mut list = OverlayList::new();
    match tool.datum {
        Datum::Plane => {
            if let Some(laid) = laid_plane(keys, state, read) {
                let corner = |x: f64, y: f64| laid.frame.lift(Point2 { x: x * PLANE_HALF, y: y * PLANE_HALF });
                let square = vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                let mut closed = square.clone();
                closed.extend(square.first().copied());
                list = list.with(line(closed, THIN));
            }
        }
        Datum::Axis => {
            if let Some(axis) = axis(keys, state, read) {
                let along = axis.direction.get() * qymcad_scene::AXIS_HALF.mm;
                list = list.with(line(vec![axis.origin - along, axis.origin + along], AXIS_WIDTH));
            }
        }
        Datum::Point => {
            if let Some(at) = point_at(keys, state, read) {
                let turn = read.worked_world().rotation;
                for along in Axis3::ALL.map(|axis| turn.apply_unit(axis.unit()).get() * POINT_ARM) {
                    list = list.with(line(vec![at - along, at + along], THIN));
                }
            }
        }
    }
    list
}

/// A polyline of the preview of a datum, over everything as the released painter laid it.
fn line(points: Vec<Point3>, width: f64) -> Overlay {
    Overlay::Lines {
        space: Space::World,
        points: points.into(),
        role: OverlayRole::PreviewHelper,
        stroke: Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop },
    }
}

/// The axis the tool would make: by hand from its numbers, a direction of no length making none (released: the sum
/// of the three under 1e-9 draws nothing); through the two points where they stand; along the edge or the round face
/// picked as the rebuild reads its axis.
fn axis(keys: &Keys, state: &ToolState, read: &ToolRead<'_>) -> Option<AxisLine> {
    let chosen = state.choice(&keys.by);
    if chosen == Some(&keys.manual) {
        let direction = point(&keys.dir, state, read);
        let direction = Vec3 { x: direction.x, y: direction.y, z: direction.z }.unit()?;
        return Some(AxisLine { origin: point(&keys.at, state, read), direction }.moved(read.worked_world()));
    }
    if chosen == Some(&keys.two_points) {
        let [from, to] = state.values(&keys.points) else { return None };
        let from = place_of(from, read)?;
        let direction = (place_of(to, read)? - from).unit()?;
        return Some(AxisLine { origin: from, direction });
    }
    let element = state.values(&keys.reference).iter().find_map(element_of)?;
    let body = element.body;
    let along = seen_ref(read, element);
    match element.sub.kind() {
        qymcad_doc::TopoKind::Face => match read.facts.face_facts(body, &along)?.axis {
            qymcad_ops::FaceAxis::Round(round) => Some(round.axis),
            qymcad_ops::FaceAxis::NoAxis => None,
        },
        qymcad_doc::TopoKind::Edge | qymcad_doc::TopoKind::Vertex => {
            Some(read.facts.edge_facts(body, &along)?.edge.axis())
        }
    }
}

/// Where a point the tool would make stands: at its numbers, or at the vertex picked.
fn point_at(keys: &Keys, state: &ToolState, read: &ToolRead<'_>) -> Option<Point3> {
    if state.choice(&keys.by) == Some(&keys.at_vertex) {
        return state.values(&keys.vertex).first().and_then(|value| place_of(value, read));
    }
    // the numbers are coordinates of the part: drawn where the part stands
    Some(read.worked_world().point(point(&keys.at, state, read)))
}

/// Where a datum point or a vertex held stands now.
fn place_of(value: &SlotValue, read: &ToolRead<'_>) -> Option<Point3> {
    if let SlotValue::Item(qymcad_select::Picked {
        item: qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Point(datum)),
        sub: _,
    }) = value
    {
        return match read.facts.datum_at(qymcad_doc::AnyId::Point(*datum))? {
            qymcad_ops::DatumAt::Point(at) => Some(at),
            qymcad_ops::DatumAt::Plane(_) | qymcad_ops::DatumAt::Axis(_) => None,
        };
    }
    // a vertex is read in the frame of the component worked in (`vertex_at`), which stands where it is seen
    let element = element_of(value)?;
    super::shape::vertex_at(read, &element).map(|at| read.worked_world().point(at))
}
