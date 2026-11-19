//! Where the connectors and the surfaces of tangent mates stand on the bodies just built, in the frames of their
//! components. The one job owned here is "place an anchor of the assembly": a face's centre and normal, an edge's
//! middle, end or axis, a vertex, a base plane; every face and edge by resolving its reference on the derived body, so
//! an anchor follows its face through every rebuild and a lost one is a fault with its reason, never a guess.
//!
//! The same rule answers an operation that asks where an anchor stands before a connector exists on it
//! ([`Derived::anchor_frame`]), so a joint made in one step decides its side on the frame the rebuild will place.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnchorEnd, AnyId, AttachPoint, Axis3, BodyRef, ComponentRec, ConnectorAnchor, ConnectorFacing, ConnectorField,
    ConnectorRec, ConnectorValue, DocState, DocView, Evaluation, Id, MateKind, RefFault, Refusal, RefusalPlace,
    SecondaryAxis, ValueKey,
};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::{Angle, Frame3, FrameAxes, Length, Placement, Plane, Point3, Rotation3, Vec3};
use qymcad_mesh::MeshEdge;
use qymcad_ops::AnchorAsk;
use qymcad_phrase::key;

use crate::assembly::Placed;
use crate::ctx::what;
use crate::resolve::{Live, resolve_one};
use crate::{
    AssemblyDerived, AssemblyFault, BodyDerived, BodyKey, Derived, RebuildRefusal, SurfacePlace, TangentPlaces,
};

/// The bodies an anchor is placed on and the placements its components stand at.
pub(crate) struct OnBodies<'a> {
    pub(crate) view: DocView<'a>,
    pub(crate) bodies: &'a BTreeMap<BodyKey, BodyDerived>,
    pub(crate) names: &'a qymcad_doc::NameTable,
    pub(crate) solved: &'a AssemblyDerived,
}

/// What placing anchors reads: the bodies, with the axes of their round faces, and the values of the connectors.
pub(crate) struct AnchorCtx<'a> {
    pub(crate) on: OnBodies<'a>,
    pub(crate) evaluation: &'a Evaluation,
}

/// Why an anchor gives no frame.
enum AnchorLost {
    /// Its reference does not resolve on the body, for this reason.
    Reference(RefFault),
    /// The body is not built, or the element found gives no frame (a face with no normal).
    NoFrame,
}

/// The frame an anchor gives on a body, in the frame of the body's part.
fn anchor_frame(ctx: &OnBodies<'_>, anchor: &ConnectorAnchor, point: AttachPoint) -> Result<OnPart, AnchorLost> {
    match anchor {
        ConnectorAnchor::Origin => Ok(OnPart { frame: Frame3::WORLD, part: None }),
        ConnectorAnchor::BasePlane(base) => Ok(OnPart { frame: base.frame(), part: None }),
        ConnectorAnchor::FaceCentre { body, face } => {
            let OnBody { derived, name } = resolved(ctx, *body, face)?;
            let plane = match derived.surfaces.get(&name) {
                Some(SurfaceKind::Cylinder | SurfaceKind::Cone) => on_the_axis(derived, name, point),
                // a whole sphere has no plane and no axis: it stands at its centre ([`sphere_of`]); a whole torus on
                // the axis the kernel gives it
                Some(SurfaceKind::Sphere) => derived.face_plane(name).or_else(|| {
                    Some(Plane { origin: sphere_of(derived, name)?.centre(), normal: Frame3::WORLD.normal() })
                }),
                Some(SurfaceKind::Torus) => derived.face_plane(name).or_else(|| on_the_axis(derived, name, point)),
                Some(SurfaceKind::Plane | SurfaceKind::Free) | None => derived.face_plane(name),
            };
            let frame = Frame3::from_normal(plane.ok_or(AnchorLost::NoFrame)?, Angle::ZERO);
            Ok(OnPart { frame, part: Some(derived.owner) })
        }
        ConnectorAnchor::EdgeMiddle { body, edge } => {
            let OnBody { derived, name } = resolved(ctx, *body, edge)?;
            let found = derived.built.edges().iter().find(|e| e.name == name).ok_or(AnchorLost::NoFrame)?;
            let axis = found.axis();
            let origin = match point {
                AttachPoint::Middle => axis.origin,
                AttachPoint::Start => found.start,
                AttachPoint::End => found.end,
            };
            let frame = Frame3::from_normal(Plane { origin, normal: axis.direction }, Angle::ZERO);
            Ok(OnPart { frame, part: Some(derived.owner) })
        }
        ConnectorAnchor::Vertex { body, edge, end } => {
            let OnBody { derived, name } = resolved(ctx, *body, edge)?;
            let found: &MeshEdge<qymcad_doc::NameId> =
                derived.built.edges().iter().find(|e| e.name == name).ok_or(AnchorLost::NoFrame)?;
            let origin = match end {
                AnchorEnd::Start => found.start,
                AnchorEnd::Finish => found.end,
            };
            Ok(OnPart { frame: Frame3 { origin, ..Frame3::WORLD }, part: Some(derived.owner) })
        }
    }
}

/// THE PLACE ON THE AXIS OF A ROUND FACE, the side of a cylinder or a cone, whole or a part of one: square to its
/// axis, at the middle of the stretch of the axis the face spans, or at its start or its end as `point` asks, as the
/// released program placed a connector on the wall of a shaft or a hole. `None` for a face with no axis.
fn on_the_axis(derived: &BodyDerived, name: qymcad_doc::NameId, point: AttachPoint) -> Option<Plane> {
    let axis = *derived.axes.get(&name)?;
    let face = derived.built.faces().iter().find(|f| f.name == name)?;
    let mesh = derived.built.mesh();
    let span = axis.span_of(face.face.triangles().iter().filter_map(|t| mesh.placed(*t)).flat_map(|t| t.corners))?;
    let origin = match point {
        AttachPoint::Middle => span.from + (span.to - span.from) * 0.5,
        AttachPoint::Start => span.from,
        AttachPoint::End => span.to,
    };
    Some(Plane { origin, normal: axis.direction })
}

/// A frame on the body of a part, and the part.
struct OnPart {
    frame: Frame3,
    part: Option<Id<ComponentRec>>,
}

/// A derived body and the one element of it a reference resolved to.
struct OnBody<'b> {
    derived: &'b BodyDerived,
    name: qymcad_doc::NameId,
}

/// The derived body of a reference and the one element it resolves to.
fn resolved<'b>(
    ctx: &'b OnBodies<'_>,
    body: BodyRef,
    reference: &qymcad_doc::TopoRef,
) -> Result<OnBody<'b>, AnchorLost> {
    let derived = ctx.bodies.get(&BodyKey::from(body)).ok_or(AnchorLost::NoFrame)?;
    let live = Live { built: &derived.built, lines: &derived.lines, names: ctx.names, witnessing: None, pools: None };
    let one = resolve_one(reference, &live, what(key!("rebuild-what-anchor"))).map_err(AnchorLost::Reference)?;
    Ok(OnBody { derived, name: one.name })
}

/// A frame on a part carried into the frame of another component.
fn into_owner(ctx: &OnBodies<'_>, frame: Frame3, part: Option<Id<ComponentRec>>, owner: Id<ComponentRec>) -> Frame3 {
    let Some(part) = part.filter(|p| *p != owner) else { return frame };
    match (
        qymcad_doc::component_world(&ctx.view, part, ctx.solved).ok(),
        qymcad_doc::component_world(&ctx.view, owner, ctx.solved).ok(),
    ) {
        (Some(from), Some(to)) => frame.moved(from.then(to.inverse())),
        (Some(_) | None, _) => frame,
    }
}

/// A frame turned so its secondary axis lies along the main axis of `guide`: the normal of a flat face, the axis of a
/// round one, as the released program took the axis of a cylindrical face for its direction. A guide that gives no
/// frame (a lost face) or that runs along the main axis leaves the frame as it is: the guide only turns the frame about
/// its normal, and the anchor is placed without it.
fn laid_along(frame: Frame3, guide: Option<Frame3>) -> Frame3 {
    guide
        .and_then(|guide| Frame3::from_axes(frame.origin, FrameAxes { normal: frame.normal(), x_hint: guide.normal() }))
        .unwrap_or(frame)
}

/// THE PLACEMENT OF A CONNECTOR in its owner: its anchor's frame, turned over when it faces the other way, its
/// secondary axis laid along another anchor ([`laid_along`]), shifted by its offset and turned about its normal. A
/// reference of the anchor that is lost, or an offset or turn that does not read, refuses the connector with that
/// reason: a connector placed without it would hold its joints at a place nobody chose.
fn connector_place(ctx: &AnchorCtx<'_>, connector: &ConnectorRec) -> Result<Placement, Refusal> {
    let at = AnyId::Connector(connector.id);
    let lost = |lost: AnchorLost| match lost {
        AnchorLost::Reference(fault) => refused(&RebuildRefusal::Reference(fault), at),
        AnchorLost::NoFrame => refused(&RebuildRefusal::AnchorNotPlaced { connector: connector.id }, at),
    };
    let on = anchor_frame(&ctx.on, &connector.anchor, connector.point).map_err(lost)?;
    let mut frame = into_owner(&ctx.on, on.frame, on.part, connector.owner);
    if let SecondaryAxis::Along(along) = &connector.secondary {
        let guide = anchor_frame(&ctx.on, along, AttachPoint::Middle).ok();
        frame = laid_along(frame, guide.map(|guide| into_owner(&ctx.on, guide.frame, guide.part, connector.owner)));
    }
    if connector.facing == ConnectorFacing::Reversed {
        frame = Frame3 { origin: frame.origin, x: frame.x, y: frame.y.reversed() };
    }
    let number = |field: ConnectorField| {
        let key = ValueKey::Connector(ConnectorValue { connector: connector.id, field });
        ctx.evaluation.number(&key).map_err(|fault| fault.refusal().at(key))
    };
    let shift = Vec3 {
        x: number(ConnectorField::Offset(Axis3::X))?,
        y: number(ConnectorField::Offset(Axis3::Y))?,
        z: number(ConnectorField::Offset(Axis3::Z))?,
    };
    let origin = frame.origin + frame.x.get() * shift.x + frame.y.get() * shift.y + frame.normal().get() * shift.z;
    let spin = Rotation3::about(frame.normal(), Angle::degrees(number(ConnectorField::Turn)?));
    let frame = Frame3 { origin, x: spin.apply_unit(frame.x), y: spin.apply_unit(frame.y) };
    Ok(frame.placement())
}

/// The surface of a tangent mate: a plane at a face's centre, a cylinder or a sphere by its axis or centre and radius.
fn surface_place(ctx: &AnchorCtx<'_>, owner: Id<ComponentRec>, anchor: &ConnectorAnchor) -> Option<SurfacePlace> {
    let ConnectorAnchor::FaceCentre { body, face } = anchor else { return None };
    let OnBody { derived, name } = resolved(&ctx.on, *body, face).ok()?;
    let kind = derived.surfaces.get(&name).copied()?;
    let named = derived.built.faces().iter().find(|f| f.name == name)?;
    let corner = named.face.triangles().first().and_then(|t| derived.built.mesh().placed(*t)).map(|t| t.corners[0]);
    let frame = match kind {
        SurfaceKind::Plane => Frame3::from_normal(derived.face_plane(name)?, Angle::ZERO),
        SurfaceKind::Cylinder => {
            let axis = derived.axes.get(&name)?;
            Frame3::from_normal(Plane { origin: axis.origin, normal: axis.direction }, Angle::ZERO)
        }
        SurfaceKind::Sphere => Frame3 { origin: sphere_of(derived, name)?.centre(), ..Frame3::WORLD },
        SurfaceKind::Cone | SurfaceKind::Torus | SurfaceKind::Free => return None,
    };
    let radius = match kind {
        SurfaceKind::Plane => Length::mm(0.0),
        SurfaceKind::Cylinder => {
            let at: Point3 = corner?;
            let from = at - frame.origin;
            let along = frame.normal().get() * from.dot(frame.normal().get());
            Length::mm((from - along).length())
        }
        SurfaceKind::Sphere => sphere_of(derived, name)?.radius(),
        SurfaceKind::Cone | SurfaceKind::Torus | SurfaceKind::Free => Length::mm(corner?.distance(frame.origin)),
    };
    let frame = into_owner(&ctx.on, frame, Some(derived.owner), owner);
    Some(SurfacePlace { local: frame.placement(), kind, radius })
}

/// THE SPHERE A SPHERICAL FACE LIES ON, through the corners of its triangles, which lie on it: the centre a connector
/// on a ball stands at and the centre and the radius a tangent mate on it reads. The middle of the triangles stood 1e-4
/// off the centre of a ball.
fn sphere_of(derived: &BodyDerived, name: qymcad_doc::NameId) -> Option<qymcad_math::fit::SphereFit> {
    let mesh = derived.built.mesh();
    let corners: Vec<Point3> = derived
        .built
        .faces()
        .iter()
        .filter(|f| f.name == name)
        .flat_map(|f| f.face.triangles().iter())
        .filter_map(|t| mesh.placed(*t))
        .flat_map(|t| t.corners)
        .collect();
    qymcad_math::fit::sphere(&corners)
}

/// Places every connector and every tangent mate's surfaces, each failure a fault with its reason.
pub(crate) fn place_anchors(ctx: &AnchorCtx<'_>) -> Placed {
    let mut anchors = BTreeMap::new();
    let mut faults = Vec::new();
    for connector in ctx.on.view.connectors().iter() {
        match connector_place(ctx, connector) {
            Ok(place) => {
                anchors.insert(connector.id, place);
            }
            Err(refusal) => faults.push(AssemblyFault { at: AnyId::Connector(connector.id), refusal }),
        }
    }
    let mut tangents = BTreeMap::new();
    for mate in ctx.on.view.mates().iter() {
        let MateKind::Tangent(t) = &mate.kind else { continue };
        let first = surface_place(ctx, t.first.owner, &t.first.surface);
        let second = surface_place(ctx, t.second.owner, &t.second.surface);
        match first.zip(second) {
            Some((first, second)) => {
                tangents.insert(mate.id, TangentPlaces { first, second });
            }
            None => faults.push(AssemblyFault {
                at: AnyId::Mate(mate.id),
                refusal: refused(&RebuildRefusal::MateNotSolvable { mate: mate.id }, AnyId::Mate(mate.id)),
            }),
        }
    }
    Placed { anchors, tangents, faults }
}

/// The frame an anchor gives in the world: in the frame of the body's part, or of the owner for its own origin and
/// base planes, carried by that component's world placement.
fn in_world(
    on: &OnBodies<'_>,
    owner: Id<ComponentRec>,
    anchor: &ConnectorAnchor,
    point: AttachPoint,
) -> Option<Frame3> {
    let placed = anchor_frame(on, anchor, point).ok()?;
    let world = qymcad_doc::component_world(&on.view, placed.part.unwrap_or(owner), on.solved).ok()?;
    Some(placed.frame.moved(world))
}

impl Derived {
    /// THE FRAME OF AN ANCHOR in the world before a connector stands on it, as these bodies and this solve place it:
    /// the face's centre and normal, the edge's middle, start or end with its axis, the vertex, the base plane, each
    /// reference resolved on the body as built (so a described reference and a renamed face are found as the rebuild
    /// finds them); its secondary axis laid along the second pick when one is asked, kept when the pick runs along the
    /// main axis or gives no frame. Without the facing, offsets and turn of a connector, which its record holds. `None`
    /// when the body is not built or the anchor does not resolve on it.
    #[must_use]
    pub fn anchor_frame(&self, state: &DocState, ask: AnchorAsk<'_>) -> Option<Frame3> {
        let on = OnBodies { view: state.view(), bodies: self.bodies(), names: self.names(), solved: self.assembly() };
        let frame = in_world(&on, ask.owner, ask.anchor, ask.point)?;
        let SecondaryAxis::Along(along) = ask.secondary else { return Some(frame) };
        Some(laid_along(frame, in_world(&on, ask.owner, along, AttachPoint::Middle)))
    }
}

/// A rebuild refusal placed at a record.
fn refused(reason: &RebuildRefusal, at: AnyId) -> Refusal {
    reason.at(RefusalPlace::Record(at))
}
