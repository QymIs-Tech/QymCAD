//! Where the datums of a part stand: planes, points and axes placed from their definitions at every rebuild, so a
//! datum defined from a face follows the face. The one job owned here is "place a datum or say why not": a datum whose
//! face, edge or point is gone stays with its definition and its node is red with the named cause; it never falls
//! back to a default place.

use qymcad_doc::{
    AnyId, Axis3, AxisDef, AxisRec, BodyRef, DatumNumber, DatumRec, DatumValue, ExternalSource, Id, Node, OffsetBase,
    PlaneDef, PlaneRec, PointDef, PointRec, Refusal, ValueKey,
};
use qymcad_math::{Angle, AxisLine, Frame3, Placement, Plane, Point3, Vec2, Vec3};
use qymcad_ops::{OffsetBy, OffsetFrom, PlacedPlane, face_base, offset_plane};
use qymcad_phrase::key;

use crate::axis::{edge_axis, face_axis};
use crate::ctx::{Ctx, carried, what};
use crate::sketch::{ForeignSeat, SeatMiss, seat_carry, seat_refusal};
use crate::{BodyKey, DatumPlace, Found, RebuildRefusal};

/// Where a datum is placed: the node holding it, and the seat of its assembly on another part it reads, when it reads
/// one ([`crate::sketch::foreign_seat`]).
#[derive(Clone, Copy)]
pub(crate) struct DatumAt<'s> {
    /// The node holding the datum.
    pub(crate) node: Id<Node>,
    /// The seat of the part read in the datum's component.
    pub(crate) seat: Option<&'s ForeignSeat>,
}

/// The body a datum's face, edge or vertex is read on, and the carry of what is read there into the datum's own
/// component.
struct ReadOn {
    body: BodyKey,
    carry: Placement,
}

/// THE BODY A DATUM READS ITS FACE, EDGE OR VERTEX ON: the body of its own part at its place, read as it stands, for a
/// datum that reads no other part (`read` is `None`); or the body of a part placed in its assembly
/// ([`DatumBody::Of`]), read through the external reference the assembly holds to that very geometry and carried into
/// the assembly by the seat ([`seat_carry`]), as a sketch on a face of another part is.
fn read_on(ctx: &Ctx<'_>, at: DatumAt<'_>, read: Option<ExternalSource>) -> Result<ReadOn, Refusal> {
    let node = at.node;
    let Some(source) = read else {
        return Ok(ReadOn { body: ctx.target(node)?, carry: Placement::IDENTITY });
    };
    let seat = at.seat.ok_or_else(|| seat_refusal(&source, SeatMiss::Unheld, node))?;
    let carry = seat_carry(ctx.view, seat, &source).map_err(|miss| seat_refusal(&source, miss, node))?;
    // a datum reads a face, an edge or a vertex, each on a body ([`qymcad_doc::DatumRec::read_on`])
    let body = source.body().ok_or_else(|| seat_refusal(&source, SeatMiss::Unheld, node))?;
    Ok(ReadOn { body: BodyKey::from(body), carry })
}

/// Whether a plane is defined from a face of the body of its part.
pub(crate) fn plane_on_face(def: &PlaneDef) -> bool {
    match def {
        PlaneDef::Offset(offset) => matches!(offset.from, OffsetBase::Face(_)),
        PlaneDef::Manual { .. } => false,
    }
}

/// Whether a point is defined at a vertex of the body of its part.
pub(crate) fn point_on_vertex(def: &PointDef) -> bool {
    matches!(def, PointDef::AtVertex { .. })
}

/// Whether an axis is defined from an edge or a face of the body of its part.
pub(crate) fn axis_on_body(def: &AxisDef) -> bool {
    matches!(def, AxisDef::FromEdge { .. } | AxisDef::FromFace { .. })
}

/// A datum placed, with the names carried onto others on the way.
pub(crate) struct DatumPlaced {
    pub(crate) place: DatumPlace,
    pub(crate) found: Vec<Found>,
}

/// The number of a datum value.
fn datum_number(ctx: &Ctx<'_>, value: DatumValue) -> Result<f64, Refusal> {
    ctx.value(&ValueKey::Datum(value))
}

/// The three numbers of an XYZ datum value.
fn xyz(ctx: &Ctx<'_>, make: impl Fn(Axis3) -> DatumValue) -> Result<Vec3, Refusal> {
    Ok(Vec3 {
        x: datum_number(ctx, make(Axis3::X))?,
        y: datum_number(ctx, make(Axis3::Y))?,
        z: datum_number(ctx, make(Axis3::Z))?,
    })
}

/// Places a datum plane held by `node`.
pub(crate) fn place_plane(ctx: &Ctx<'_>, at: DatumAt<'_>, plane: &PlaneRec) -> Result<DatumPlaced, Refusal> {
    let node = at.node;
    let number = |field: DatumNumber| datum_number(ctx, DatumRec::Plane(plane.id).value(field));
    let turn = Angle::degrees(number(DatumNumber::Turn)?);
    let mut found = Vec::new();
    let placed = match &plane.def {
        PlaneDef::Manual { origin, normal, carried } => PlacedPlane {
            frame: Frame3::from_normal(Plane { origin: *origin, normal: *normal }, turn),
            carried: *carried,
        },
        PlaneDef::Offset(offset) => {
            let mut under_shift = Vec3::ZERO;
            let from = match &offset.from {
                OffsetBase::World(base) => OffsetFrom::World(*base),
                OffsetBase::Plane(other) => {
                    let under = ctx.plane(*other)?;
                    under_shift = under.carried;
                    OffsetFrom::Frame(under.frame)
                }
                OffsetBase::GoneBody(body) => return Err(body_gone(node, *body)),
                OffsetBase::Face(face) => {
                    let on = read_on(ctx, at, plane.def.read_on())?;
                    let one = ctx.resolve_one(face, on.body, what(key!("rebuild-what-plane-face")))?;
                    found.extend(carried(&one.resolved));
                    let flat = ctx.face_plane(on.body, one.name)?.moved(on.carry);
                    OffsetFrom::Frame(face_base(flat))
                }
            };
            let by = OffsetBy {
                offset: number(DatumNumber::Offset)?,
                shift: Vec2 { x: number(DatumNumber::ShiftX)?, y: number(DatumNumber::ShiftY)? },
                tilt_x: Angle::degrees(number(DatumNumber::TiltX)?),
                tilt_y: Angle::degrees(number(DatumNumber::TiltY)?),
                turn,
            };
            let laid = offset_plane(from, by);
            PlacedPlane { frame: laid.frame, carried: under_shift + laid.shifted }
        }
    };
    Ok(DatumPlaced { place: DatumPlace::Plane(placed), found })
}

/// Places a datum point held by `node`.
pub(crate) fn place_point(ctx: &Ctx<'_>, at: DatumAt<'_>, point: &PointRec) -> Result<DatumPlaced, Refusal> {
    match &point.def {
        PointDef::Manual { at: _ } => {
            let v = xyz(ctx, |axis| DatumRec::Point(point.id).value(DatumNumber::At(axis)))?;
            Ok(DatumPlaced { place: DatumPlace::Point(Point3::from_vec(v)), found: Vec::new() })
        }
        PointDef::AtVertex { vertex, .. } => {
            let on = read_on(ctx, at, point.def.read_on())?;
            let one = ctx.resolve_one(vertex, on.body, what(key!("rebuild-what-point-vertex")))?;
            let place = on.carry.point(ctx.vertex_point(on.body, one.name)?);
            Ok(DatumPlaced { place: DatumPlace::Point(place), found: carried(&one.resolved) })
        }
    }
}

/// Places a datum axis held by `node`; an axis from an edge or a round face is read by the one door of a body axis
/// (`crate::axis`), as a revolve and a circular pattern read theirs.
pub(crate) fn place_axis(ctx: &Ctx<'_>, at: DatumAt<'_>, axis: &AxisRec) -> Result<DatumPlaced, Refusal> {
    let node = at.node;
    let not_placed = || RebuildRefusal::DatumNotPlaced { datum: AnyId::Axis(axis.id) }.of_node(node);
    match &axis.def {
        AxisDef::Manual { origin: _, direction: _ } => {
            let at = xyz(ctx, |a| DatumRec::Axis(axis.id).value(DatumNumber::At(a)))?;
            let way = xyz(ctx, |a| DatumRec::Axis(axis.id).value(DatumNumber::Direction(a)))?;
            let direction = way.unit().ok_or_else(not_placed)?;
            Ok(DatumPlaced {
                place: DatumPlace::Axis(AxisLine { origin: Point3::from_vec(at), direction }),
                found: Vec::new(),
            })
        }
        AxisDef::TwoPoints { from, to } => {
            let from = ctx.point(*from)?;
            let to = ctx.point(*to)?;
            let direction = (to - from).unit().ok_or_else(not_placed)?;
            Ok(DatumPlaced { place: DatumPlace::Axis(AxisLine { origin: from, direction }), found: Vec::new() })
        }
        AxisDef::FromEdge { edge, .. } => {
            let on = read_on(ctx, at, axis.def.read_on())?;
            let read = edge_axis(ctx, on.body, edge)?;
            Ok(DatumPlaced { place: DatumPlace::Axis(read.line.moved(on.carry)), found: read.found })
        }
        AxisDef::FromFace { face, .. } => {
            let on = read_on(ctx, at, axis.def.read_on())?;
            let read = face_axis(ctx, on.body, face, node)?;
            Ok(DatumPlaced { place: DatumPlace::Axis(read.line.moved(on.carry)), found: read.found })
        }
        AxisDef::GoneBody { body } => Err(body_gone(node, *body)),
    }
}

/// The refusal of a datum held by `node` that stood on `body`, a body whose node is no longer in the document: what
/// it was built on is gone, as the released program said of a datum on a deleted body (`SourceBodyDeleted`). Placed
/// at the datum's node, which is what the person mends.
fn body_gone(node: Id<Node>, body: BodyRef) -> Refusal {
    RebuildRefusal::InputGone { input: AnyId::Node(body.node) }.of_node(node)
}
