//! WHAT A CHANGE ON THE CARD OF A DATUM ASKS OF THE DOCUMENT: the switches of the released cards of a work plane and of
//! a datum axis (given outright, from a base plane; by hand, through two datum points), the base plane picked, the
//! point and normal of a plane given outright, the points an axis runs through, the direction of an axis set along a
//! world axis, each turned into the one request that replaces how the datum is placed ([`qymcad_ops::ChangeDatum`]).
//! A number the document keeps as a value (an offset, the turn of a plane, a coordinate of an axis or a point) is set
//! through that value, not here.
//!
//! The released card started a switched datum where it stood: a plane or an axis switched to "given outright" keeps
//! the place and the direction the rebuild gave it, a plane switched to "from a plane" starts 20 mm off XY, a face
//! picked keeps the offset of a plane already offset from a face and starts any other at 10 mm, an axis switched to
//! "through two points" takes the first two datum points. The same starts are made here.

use qymcad_doc::{
    AnyId, Axis3, AxisDef, AxisRec, BasePlane, DocView, FeatureKind, Id, OffsetBase, PlaneDef, PlaneOffset, PlaneRec,
    PlaneTilt, PointRec, TopoRef, Value, XyzValues,
};
use qymcad_math::{Point3, Vec3};
use qymcad_ops::{ChangeDatum, DatumShape, FeatureOp, OpRequest, PlaneShape};
use qymcad_phrase::DisplayName;
use qymcad_rebuild::{DatumPlace, Derived};

use crate::look::record_words;

/// The offset a plane switched to "from a plane" starts at, mm, as the released card started it.
const BASE_OFFSET_START: f64 = 20.0;

/// The offset a plane put on a face starts at when it was not offset from a face before, mm, as the released pick
/// made it.
const FACE_OFFSET_START: f64 = 10.0;

/// A change of how a work plane is placed.
#[derive(Clone, Debug, PartialEq)]
pub enum PlaneChange {
    /// Given outright where it stands now: its origin and normal as the rebuild placed it, its turn kept.
    Outright,
    /// Offset from this base plane of the world: the offset, the shift and the tilt kept when it was offset from a base
    /// plane already, else 20 mm, no shift and no tilt.
    Base(BasePlane),
    /// Offset from this face of a body: the offset, the shift and the tilt kept when it was offset from a face
    /// already, else 10 mm, no shift and no tilt.
    Face(TopoRef),
    /// Given outright at `origin` with the normal `normal`, its turn kept; a normal of no length changes nothing.
    At(PlaneAt),
}

/// A point of a plane and its normal, as typed on the card; the normal need not be of length one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaneAt {
    /// A point of the plane.
    pub origin: Point3,
    /// Its normal.
    pub normal: Vec3,
}

/// A change of how a datum axis is placed.
#[derive(Clone, Debug, PartialEq)]
pub enum AxisChange {
    /// Given by hand where it stands now: its point and direction as the rebuild placed it.
    ByHand,
    /// Through the first two datum points the axis may take ([`axis_points`]); nothing when there are fewer.
    TwoPoints,
    /// Through these two datum points, from the first towards the second.
    Through(Through),
    /// Given by hand along this world axis, its origin kept as typed; an axis placed otherwise is given by hand where
    /// it stands, along the world axis.
    Along(Axis3),
}

/// The two datum points an axis runs through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Through {
    /// The point it starts at.
    pub from: Id<PointRec>,
    /// The point it runs towards.
    pub to: Id<PointRec>,
}

/// A change of a datum asked on its card.
#[derive(Clone, Debug, PartialEq)]
pub enum DatumChange {
    /// Of a work plane.
    Plane {
        /// The plane.
        plane: Id<PlaneRec>,
        /// How it is placed now.
        to: PlaneChange,
    },
    /// Of a datum axis.
    Axis {
        /// The axis.
        axis: Id<AxisRec>,
        /// How it is placed now.
        to: AxisChange,
    },
}

/// A datum point an axis may run through: its id and its name as its row says it.
#[derive(Clone, Debug, PartialEq)]
pub struct PointChoice {
    /// The point.
    pub point: Id<PointRec>,
    /// Its name.
    pub name: DisplayName,
}

/// THE REQUEST A CHANGE ON THE CARD OF A DATUM MAKES; `None` when the datum is gone, when the change leaves it as it
/// is, or when it cannot be made (a normal or a direction of no length, fewer than two points to run through).
#[must_use]
pub fn datum_change(doc: DocView<'_>, derived: &Derived, change: &DatumChange) -> Option<OpRequest> {
    let changed = match change {
        DatumChange::Plane { plane, to } => {
            let record = doc.plane(*plane)?;
            let shape = plane_shape(doc, derived, *plane, to)?;
            if shape.def == record.def && shape.turn == record.turn {
                return None;
            }
            let node = qymcad_doc::node_holding(doc, AnyId::Plane(*plane))?;
            ChangeDatum { node: node.id, shape: DatumShape::Plane(shape) }
        }
        DatumChange::Axis { axis, to } => {
            let def = axis_def(doc, derived, *axis, to)?;
            if doc.axis(*axis)?.def == def {
                return None;
            }
            let node = qymcad_doc::node_holding(doc, AnyId::Axis(*axis))?;
            ChangeDatum { node: node.id, shape: DatumShape::Axis(def) }
        }
    };
    Some(OpRequest::Feature(FeatureOp::ChangeDatum(Box::new(changed))))
}

/// THE DATUM POINTS AXIS `axis` MAY RUN THROUGH: every point of its part but those built on the axis itself (a point
/// on it would run the axis through itself), each by its name. A datum is out of the history, so a point made after
/// the axis is offered as one made before it. Reported behaviour: an axis through two points offered only the points
/// standing above it.
#[must_use]
pub fn axis_points(doc: DocView<'_>, axis: Id<AxisRec>) -> Vec<PointChoice> {
    let Some(node) = qymcad_doc::node_holding(doc, AnyId::Axis(axis)) else { return Vec::new() };
    let built = qymcad_ops::built_on(doc, &[AnyId::Axis(axis)]);
    doc.timeline()
        .in_order()
        .filter(|n| n.id != node.id && n.part == node.part)
        .filter(|n| {
            !built.contains(&AnyId::Node(n.id)) && !qymcad_doc::held_by(&n.kind).is_some_and(|id| built.contains(&id))
        })
        .filter_map(|n| {
            let FeatureKind::Point(point) = n.kind else { return None };
            doc.point(point).map(|_| PointChoice { point, name: record_words(doc, n) })
        })
        .collect()
}

/// How plane `plane` is placed after `to`.
fn plane_shape(doc: DocView<'_>, derived: &Derived, plane: Id<PlaneRec>, to: &PlaneChange) -> Option<PlaneShape> {
    let record = doc.plane(plane)?;
    let turn = record.turn.clone();
    let offset = if let PlaneDef::Offset(offset) = &record.def { Some(offset.as_ref()) } else { None };
    let offset_from = |kept: bool, start: f64, from: OffsetBase| {
        let placed = match offset {
            Some(was) if kept => PlaneOffset { from, ..was.clone() },
            Some(_) | None => PlaneOffset {
                from,
                offset: Value::literal(start),
                shift: qymcad_doc::PlaneShift::default(),
                tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
                body: qymcad_doc::DatumBody::OfPart,
            },
        };
        PlaneDef::Offset(Box::new(placed))
    };
    let def = match to {
        PlaneChange::Outright => {
            // by numbers where it stands, its X axis kept: the one door of a datum by numbers
            let Some(DatumPlace::Plane(placed)) = derived.datums().get(&AnyId::Plane(plane)) else { return None };
            let DatumShape::Plane(shape) = qymcad_ops::manual_shape(qymcad_ops::DatumAt::Plane(*placed)) else {
                return None;
            };
            return Some(shape);
        }
        PlaneChange::Base(base) => {
            let was_base = offset.is_some_and(|o| matches!(o.from, OffsetBase::World(_)));
            offset_from(was_base, BASE_OFFSET_START, OffsetBase::World(*base))
        }
        PlaneChange::Face(face) => {
            let was_face = offset.is_some_and(|o| matches!(o.from, OffsetBase::Face(_)));
            offset_from(was_face, FACE_OFFSET_START, OffsetBase::Face(face.clone()))
        }
        PlaneChange::At(at) => {
            let carried = match record.def {
                PlaneDef::Manual { carried, .. } => carried,
                PlaneDef::Offset(_) => Vec3::ZERO,
            };
            PlaneDef::Manual { origin: at.origin, normal: at.normal.unit()?, carried }
        }
    };
    Some(PlaneShape { def, turn })
}

/// How axis `axis` is placed after `to`.
fn axis_def(doc: DocView<'_>, derived: &Derived, axis: Id<AxisRec>, to: &AxisChange) -> Option<AxisDef> {
    let record = doc.axis(axis)?;
    let xyz = |v: Vec3| XyzValues { x: Value::literal(v.x), y: Value::literal(v.y), z: Value::literal(v.z) };
    let stands = || match derived.datums().get(&AnyId::Axis(axis)) {
        Some(DatumPlace::Axis(line)) => Some(*line),
        Some(DatumPlace::Plane(_) | DatumPlace::Point(_)) | None => None,
    };
    match to {
        AxisChange::ByHand => match qymcad_ops::manual_shape(qymcad_ops::DatumAt::Axis(stands()?)) {
            DatumShape::Axis(def) => Some(def),
            DatumShape::Plane(_) | DatumShape::Point(_) => None,
        },
        AxisChange::Along(along) => {
            let origin = match &record.def {
                AxisDef::Manual { origin, .. } => origin.clone(),
                AxisDef::TwoPoints { .. }
                | AxisDef::FromEdge { .. }
                | AxisDef::FromFace { .. }
                | AxisDef::GoneBody { .. } => Box::new(xyz(stands()?.origin - Point3::ORIGIN)),
            };
            Some(AxisDef::Manual { origin, direction: Box::new(xyz(along.unit().get())) })
        }
        AxisChange::TwoPoints => {
            let points = axis_points(doc, axis);
            let [first, second, ..] = points.as_slice() else { return None };
            Some(AxisDef::TwoPoints { from: first.point, to: second.point })
        }
        AxisChange::Through(through) => Some(AxisDef::TwoPoints { from: through.from, to: through.to }),
    }
}
