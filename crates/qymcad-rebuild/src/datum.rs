//! Where the datums of a part stand: planes, points and axes placed from their definitions at every rebuild, so a
//! datum defined from a face follows the face. The one job owned here is "place a datum or say why not": a datum whose
//! face, edge or point is gone stays with its definition and its node is red with the named cause; it never falls
//! back to a default place.

use qymcad_doc::{
    AnyId, Axis3, AxisDef, AxisRec, BodyRef, DatumNumber, DatumRec, DatumValue, Id, Node, OffsetBase, PlaneDef,
    PlaneRec, PointDef, PointRec, Refusal, ValueKey,
};
use qymcad_math::{Angle, AxisLine, Frame3, Plane, Point3, Vec3};
use qymcad_ops::{OffsetBy, OffsetFrom, offset_plane};
use qymcad_phrase::key;

use crate::axis::{edge_axis, face_axis};
use crate::ctx::{Ctx, carried, what};
use crate::{DatumPlace, Found, RebuildRefusal};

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
pub(crate) fn place_plane(ctx: &Ctx<'_>, node: Id<Node>, plane: &PlaneRec) -> Result<DatumPlaced, Refusal> {
    let number = |field: DatumNumber| datum_number(ctx, DatumRec::Plane(plane.id).value(field));
    let turn = Angle::degrees(number(DatumNumber::Turn)?);
    let mut found = Vec::new();
    let frame = match &plane.def {
        PlaneDef::Manual { origin, normal } => Frame3::from_normal(Plane { origin: *origin, normal: *normal }, turn),
        PlaneDef::Offset(offset) => {
            let from = match &offset.from {
                OffsetBase::World(base) => OffsetFrom::World(*base),
                OffsetBase::Plane(other) => OffsetFrom::Frame(ctx.plane(*other)?),
                OffsetBase::GoneBody(body) => return Err(body_gone(node, *body)),
                OffsetBase::Face(face) => {
                    let body = ctx.target(node)?;
                    let one = ctx.resolve_one(face, body, what(key!("rebuild-what-plane-face")))?;
                    found.extend(carried(&one.resolved));
                    let flat = ctx.face_plane(body, one.name)?;
                    OffsetFrom::Frame(Frame3::from_normal(
                        Plane { origin: flat.project(Point3::ORIGIN), normal: flat.normal },
                        Angle::ZERO,
                    ))
                }
            };
            let by = OffsetBy {
                offset: number(DatumNumber::Offset)?,
                tilt_x: Angle::degrees(number(DatumNumber::TiltX)?),
                tilt_y: Angle::degrees(number(DatumNumber::TiltY)?),
                turn,
            };
            offset_plane(from, by).frame
        }
    };
    Ok(DatumPlaced { place: DatumPlace::Plane(frame), found })
}

/// Places a datum point held by `node`.
pub(crate) fn place_point(ctx: &Ctx<'_>, node: Id<Node>, point: &PointRec) -> Result<DatumPlaced, Refusal> {
    match &point.def {
        PointDef::Manual { at: _ } => {
            let v = xyz(ctx, |axis| DatumRec::Point(point.id).value(DatumNumber::At(axis)))?;
            Ok(DatumPlaced { place: DatumPlace::Point(Point3::from_vec(v)), found: Vec::new() })
        }
        PointDef::AtVertex { vertex } => {
            let body = ctx.target(node)?;
            let one = ctx.resolve_one(vertex, body, what(key!("rebuild-what-point-vertex")))?;
            let at = ctx.vertex_point(body, one.name)?;
            Ok(DatumPlaced { place: DatumPlace::Point(at), found: carried(&one.resolved) })
        }
    }
}

/// Places a datum axis held by `node`; an axis from an edge or a round face is read by the one door of a body axis
/// (`crate::axis`), as a revolve and a circular pattern read theirs.
pub(crate) fn place_axis(ctx: &Ctx<'_>, node: Id<Node>, axis: &AxisRec) -> Result<DatumPlaced, Refusal> {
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
        AxisDef::FromEdge { edge } => {
            let read = edge_axis(ctx, ctx.target(node)?, edge)?;
            Ok(DatumPlaced { place: DatumPlace::Axis(read.line), found: read.found })
        }
        AxisDef::FromFace { face } => {
            let read = face_axis(ctx, ctx.target(node)?, face, node)?;
            Ok(DatumPlaced { place: DatumPlace::Axis(read.line), found: read.found })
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
