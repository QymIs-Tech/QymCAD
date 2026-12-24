//! The datum planes, points and axes: each by its definition, every number it was typed with a value of its own.
//!
//! A plane offset from a base plane: the side an offset goes to was changed by the program once while the schema stayed
//! 2, so a file of schema 2 holds planes on both sides of the change. Which one a plane of the file meant is read off
//! where the file holds it - the origin it was last resolved at - not off the number: a plane the file holds on the
//! side opposite to the one its offset now gives is turned over, its offset negated (a formula wrapped as `-(...)`).

use std::collections::BTreeMap;

use qymcad_doc::{
    AxisDef, AxisRec, BasePlane, BodyRef, BodySlot, Id, Name, NameKind, OffsetBase, PlaneDef, PlaneOffset, PlaneRec,
    PlaneTilt, PointDef, PointRec, Value, XyzValues,
};
use qymcad_math::{Unit3, Vec3};

use super::super::old::feature::{AxisDef as OldAxis, PlaneDef as OldPlane, PointDef as OldPoint, WorkPlane};
use super::super::old::shape::Xyz;
use super::sketch::base_plane;
use super::topo::{Picks, Print, RefOf, point3, seen, unit3};
use super::{Ctx, Ordinals, id, name_of};
use crate::note::LeftWhat;
use crate::refusal::UpgradeRefusal;

/// The name of an old plane: the two frozen planes the released program made kept their own made words ("Plane from
/// a face (frozen)"), every other made name is a plane's, a typed one is kept as typed.
fn plane_name(text: &str, ordinal: u32) -> Name {
    match text {
        "name-plane-from-face-frozen" => name_of(text, NameKind::FrozenFacePlane, ordinal),
        "name-plane-deleted-frozen" => name_of(text, NameKind::FrozenDeletedPlane, ordinal),
        _ => name_of(text, NameKind::Plane, ordinal),
    }
}

/// THE DATUM PLANES of the old document.
pub(crate) fn planes(cx: &mut Ctx<'_>) -> Result<BTreeMap<Id<PlaneRec>, PlaneRec>, UpgradeRefusal> {
    let mut out = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    for plane in &cx.old.planes {
        let ordinal = ordinals.next(NameKind::Plane);
        let def = plane_def(cx, plane)?;
        let made = PlaneRec {
            id: id(plane.id)?,
            name: plane_name(&plane.name, ordinal),
            def,
            turn: cx.value(plane.id, "turn", plane.rot_deg),
        };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// A plane given by its point and normal.
fn manual(plane: &WorkPlane) -> PlaneDef {
    PlaneDef::Manual {
        origin: point3(&plane.origin),
        normal: unit3(&plane.normal).unwrap_or(Unit3::Z),
        carried: Vec3::ZERO,
    }
}

/// How a plane is placed.
fn plane_def(cx: &mut Ctx<'_>, plane: &WorkPlane) -> Result<PlaneDef, UpgradeRefusal> {
    let n = plane.id;
    let from = match &plane.def {
        OldPlane::Manual | OldPlane::FaceGone | OldPlane::PlaneGone => return Ok(manual(plane)),
        OldPlane::OffsetBase { base, dist } => {
            let base = base_plane(*base);
            let offset = side_kept(cx, n, &Kept { base, dist: *dist, origin: &plane.origin });
            return Ok(offset_def(cx, plane, OffsetBase::World(base), offset));
        }
        OldPlane::OffsetFace { body, face, .. } => {
            if cx.bodies.contains_key(body) {
                let old = cx.old;
                let hint = seen(Print { at: &face.centroid, way: &face.normal });
                OffsetBase::Face(RefOf { node: n, hint, names: &mut cx.names, picks: Picks::Any }.one(old, face.id))
            } else {
                OffsetBase::GoneBody(gone_body(*body)?)
            }
        }
        OldPlane::OffsetPlane { plane: base, .. } => {
            if !cx.old.planes.iter().any(|p| p.id == *base) {
                return Ok(manual(plane));
            }
            OffsetBase::Plane(id(*base)?)
        }
    };
    let dist = match plane.def {
        OldPlane::OffsetFace { dist, .. } | OldPlane::OffsetPlane { dist, .. } | OldPlane::OffsetBase { dist, .. } => {
            dist
        }
        OldPlane::Manual | OldPlane::FaceGone | OldPlane::PlaneGone => 0.0,
    };
    let offset = cx.value(n, "dist", dist);
    Ok(offset_def(cx, plane, from, offset))
}

/// A plane offset from `from` by `offset`, tilted as the file kept it; a plane of that schema has no shift.
fn offset_def(cx: &mut Ctx<'_>, plane: &WorkPlane, from: OffsetBase, offset: Value) -> PlaneDef {
    let n = plane.id;
    let tilt = PlaneTilt {
        about_x: cx.value(n, "tilt_x", plane.tilt.about_x),
        about_y: cx.value(n, "tilt_y", plane.tilt.about_y),
    };
    let shift = qymcad_doc::PlaneShift::default();
    PlaneDef::Offset(Box::new(PlaneOffset { from, offset, shift, tilt, body: qymcad_doc::DatumBody::OfPart }))
}

/// What the side of an offset from a base plane is read from.
struct Kept<'k> {
    base: BasePlane,
    dist: f64,
    origin: &'k Xyz,
}

/// The offset of a plane from a base plane, on the side the file holds the plane: negated when the file holds it on
/// the side opposite to the positive axis across the base (the side the offset goes to in schema 3).
fn side_kept(cx: &mut Ctx<'_>, n: u64, kept: &Kept<'_>) -> Value {
    let across = kept.base.across().get();
    let held = kept.origin.x * across.x + kept.origin.y * across.y + kept.origin.z * across.z;
    let opposite = kept.dist.abs() > 0.0 && held.abs() > 0.0 && held.signum() != kept.dist.signum();
    match (opposite, cx.formula_text(n, "dist")) {
        (false, Some(_)) => cx.value(n, "dist", kept.dist),
        (false, None) => Value::literal(kept.dist),
        (true, Some(text)) => {
            if let Some(turned) = super::turned(&text) {
                cx.typed(&turned, -kept.dist)
            } else {
                cx.left(LeftWhat::Formula);
                Value::literal(-kept.dist)
            }
        }
        (true, None) => Value::literal(-kept.dist),
    }
}

/// THE DATUM POINTS of the old document. A point that stood at a vertex stays where it last stood, counted.
pub(crate) fn points(cx: &mut Ctx<'_>) -> Result<BTreeMap<Id<PointRec>, PointRec>, UpgradeRefusal> {
    let mut out = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    for point in &cx.old.datum_points {
        let ordinal = ordinals.next(NameKind::Point);
        if matches!(point.def, OldPoint::AtVertex { .. }) {
            cx.left(LeftWhat::PointAtVertex);
        }
        let n = point.id;
        let at = XyzValues {
            x: cx.value(n, "x", point.at.x),
            y: cx.value(n, "y", point.at.y),
            z: cx.value(n, "z", point.at.z),
        };
        let made = PointRec {
            id: id(point.id)?,
            name: name_of(&point.name, NameKind::Point, ordinal),
            def: PointDef::Manual { at },
        };
        out.insert(made.id, made);
    }
    Ok(out)
}

/// The body `raw` of the old document, whose node is no longer in it: a datum on a face or an edge of it stays on it,
/// and its node says that what it was built on is gone, as the released program said (`SourceBodyDeleted`). Placed
/// on XY or fixed where it stood, the datum was green on nothing: the axis of issue 239 on a face of a deleted body
/// came up as an axis along Z.
fn gone_body(raw: u64) -> Result<BodyRef, UpgradeRefusal> {
    Ok(BodyRef { node: id(raw)?, slot: BodySlot { index: 0 } })
}

/// THE DATUM AXES of the old document.
pub(crate) fn axes(cx: &mut Ctx<'_>) -> Result<BTreeMap<Id<AxisRec>, AxisRec>, UpgradeRefusal> {
    let mut out = BTreeMap::new();
    let mut ordinals = Ordinals::default();
    for axis in &cx.old.datum_axes {
        let ordinal = ordinals.next(NameKind::Axis);
        let n = axis.id;
        let manual = |cx: &mut Ctx<'_>, origin: &Xyz, dir: &Xyz| AxisDef::Manual {
            origin: Box::new(XyzValues {
                x: cx.value(n, "ox", origin.x),
                y: cx.value(n, "oy", origin.y),
                z: cx.value(n, "oz", origin.z),
            }),
            direction: Box::new(XyzValues {
                x: cx.value(n, "dx", dir.x),
                y: cx.value(n, "dy", dir.y),
                z: cx.value(n, "dz", dir.z),
            }),
        };
        let z = Xyz { x: 0.0, y: 0.0, z: 1.0 };
        let def = match &axis.def {
            OldAxis::Manual { origin, dir } => manual(cx, origin, dir),
            OldAxis::TwoPoints { a, b } => {
                let has = |p: &u64| cx.old.datum_points.iter().any(|d| d.id == *p);
                if has(a) && has(b) {
                    AxisDef::TwoPoints { from: id(*a)?, to: id(*b)? }
                } else {
                    manual(cx, &Xyz::default(), &z)
                }
            }
            OldAxis::FromEdge { body, edge } if cx.bodies.contains_key(body) => {
                AxisDef::FromEdge { edge: cx.one(n, *edge), body: qymcad_doc::DatumBody::OfPart }
            }
            OldAxis::FromFace { body, face } if cx.bodies.contains_key(body) => {
                AxisDef::FromFace { face: cx.one(n, *face), body: qymcad_doc::DatumBody::OfPart }
            }
            OldAxis::FromEdge { body, .. } | OldAxis::FromFace { body, .. } => {
                AxisDef::GoneBody { body: gone_body(*body)? }
            }
        };
        let made = AxisRec { id: id(axis.id)?, name: name_of(&axis.name, NameKind::Axis, ordinal), def };
        out.insert(made.id, made);
    }
    Ok(out)
}
