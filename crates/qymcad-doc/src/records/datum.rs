//! The datum records: planes, points and axes a person places to build on. Each holds its definition only - how it
//! is placed, with every typed number a [`Value`] - never its resolved place. Where a datum stands now is derived by
//! the rebuild from the definition, so a datum defined from a face can never hold a stale copy of where the face was.
//!
//! A datum is also a node of the timeline ([`crate::FeatureKind::Plane`], [`crate::FeatureKind::Point`],
//! [`crate::FeatureKind::Axis`]): the node gives it a place in the order of building, the record holds its shape.
//!
//! Delete policy (one for every referenced record): when the face, plane or point a datum is defined from goes, the
//! datum stays with its definition, and the rebuild reports it red with the named cause until it is defined anew. A
//! datum never falls back silently to a default place.

use serde::{Deserialize, Serialize};

use qymcad_math::{Point3, Unit3, Vec3};

use crate::records::{BasePlane, BodyRef, ExternalSource, TopoRef};
use crate::{AnyId, DatumNumber, DatumValue, FeatureKind, Id, Name, Value, ValueKey};

/// Three typed numbers along the world axes X, Y and Z: a coordinate, a direction before normalisation, a shift or a
/// set of turns. Each is addressed by its own key ([`crate::DatumNumber::At`], [`crate::FeatureField::Move`], ...).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct XyzValues {
    /// Along (or about) X.
    pub x: Value,
    /// Along (or about) Y.
    pub y: Value,
    /// Along (or about) Z.
    pub z: Value,
}

impl XyzValues {
    /// The value along (or about) `axis`.
    #[must_use]
    pub fn along(&self, axis: crate::Axis3) -> &Value {
        match axis {
            crate::Axis3::X => &self.x,
            crate::Axis3::Y => &self.y,
            crate::Axis3::Z => &self.z,
        }
    }
}

/// A datum plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneRec {
    /// The id; the timeline node of the plane refers to it.
    pub id: Id<PlaneRec>,
    /// The name shown in the tree.
    pub name: Name,
    /// How the plane is placed.
    pub def: PlaneDef,
    /// The turn of the plane's X axis about its normal (key [`crate::DatumNumber::Turn`]).
    pub turn: Value,
}

/// How a datum plane is placed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PlaneDef {
    /// Given outright: a point on the plane and its normal. A plane taken from a face as a fixed snapshot is this
    /// too; it does not follow the face.
    Manual {
        /// A point on the plane.
        origin: Point3,
        /// The normal.
        normal: Unit3,
        /// How far what is drawn on the plane stands from the foot of the zero of the part: the shifts the plane
        /// stood at when it was given by numbers. None in a file that does not say it.
        #[serde(default)]
        carried: Vec3,
    },
    /// Offset along the normal of something else and shifted along its axes, then tilted. Boxed: the offset holds a
    /// reference to a face and five values, many times the size of a manual plane.
    Offset(Box<PlaneOffset>),
}

/// A datum plane offset from a base plane, a face or another datum plane.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneOffset {
    /// What it is offset from.
    pub from: OffsetBase,
    /// How far along that plane's normal (key [`crate::DatumNumber::Offset`]).
    pub offset: Value,
    /// How far along that plane's own two axes: where the plane stands beside its base, before it is tilted. A file
    /// written before a plane could be shifted reads none.
    #[serde(default)]
    pub shift: PlaneShift,
    /// The tilt applied to the normal the base gives.
    pub tilt: PlaneTilt,
    /// The body a face it is offset from lies on ([`OffsetBase::Face`]); a file written before an assembly could hold
    /// such a plane reads the body of its own part.
    #[serde(default)]
    pub body: DatumBody,
}

/// THE BODY A DATUM'S FACE, EDGE OR VERTEX LIES ON: the body of the part the datum stands in, or a body of a part
/// placed in the assembly the datum stands in, read in that part's place and carried into the assembly through an
/// external reference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DatumBody {
    /// The body of the part the datum stands in, as it stands at the datum's place in the timeline.
    #[default]
    OfPart,
    /// A body of a part placed in the assembly the datum stands in.
    Of(BodyRef),
}

/// What a datum plane is offset from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum OffsetBase {
    /// A base plane of the world.
    World(BasePlane),
    /// A planar face of a body, held by its topological name so the plane follows the face when the body is rebuilt.
    Face(TopoRef),
    /// Another datum plane.
    Plane(Id<PlaneRec>),
    /// A face of a body whose node is no longer in the document: a file of the released program holds planes on faces
    /// of deleted bodies. The plane is placed nowhere, and its node says that what it was built on is gone until
    /// another face is picked, as the released program said.
    GoneBody(BodyRef),
}

/// The shift of an offset plane along the X and Y axes of what it is offset from, both read before the tilt: with the
/// offset it says the point the plane stands at, the point it is tilted and turned about. What is drawn on the plane
/// goes with it by as much. Zero and zero leave the plane straight over its base.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneShift {
    /// The shift along X (key [`crate::DatumNumber::ShiftX`]).
    pub x: Value,
    /// The shift along Y (key [`crate::DatumNumber::ShiftY`]).
    pub y: Value,
}

impl Default for PlaneShift {
    /// No shift.
    fn default() -> PlaneShift {
        PlaneShift { x: Value::literal(0.0), y: Value::literal(0.0) }
    }
}

/// The tilt of an offset plane: about the plane's own X axis first, then about its own Y axis, both axes of the plane
/// before the tilt. Zero and zero leave the normal as the base gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaneTilt {
    /// The tilt about X (key [`crate::DatumNumber::TiltX`]).
    pub about_x: Value,
    /// The tilt about Y (key [`crate::DatumNumber::TiltY`]).
    pub about_y: Value,
}

/// A datum point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointRec {
    /// The id.
    pub id: Id<PointRec>,
    /// The name shown in the tree.
    pub name: Name,
    /// How the point is placed.
    pub def: PointDef,
}

/// How a datum point is placed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PointDef {
    /// Coordinates typed by hand (keys [`crate::DatumNumber::At`]).
    Manual {
        /// The coordinates.
        at: XyzValues,
    },
    /// At a vertex of a body, held by its topological name: the point travels with the vertex when the body is
    /// rebuilt.
    AtVertex {
        /// The vertex.
        vertex: TopoRef,
        /// The body it lies on.
        #[serde(default)]
        body: DatumBody,
    },
}

/// A datum axis.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AxisRec {
    /// The id.
    pub id: Id<AxisRec>,
    /// The name shown in the tree.
    pub name: Name,
    /// How the axis is placed.
    pub def: AxisDef,
}

/// How a datum axis is placed. Its resolved point and direction are derived; only a manual axis holds numbers, and
/// there they are the definition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AxisDef {
    /// Given by hand: a point on the axis (keys [`crate::DatumNumber::At`]) and a direction (keys
    /// [`crate::DatumNumber::Direction`]), normalised where it is used. A zero direction is refused by the field
    /// check of the operation that sets it.
    Manual {
        /// A point on the axis. Boxed, as the direction: six values are many times the size of the other ways of
        /// placing an axis.
        origin: Box<XyzValues>,
        /// The direction.
        direction: Box<XyzValues>,
    },
    /// Through two datum points, from the first towards the second; it follows both.
    TwoPoints {
        /// The point the axis starts at.
        from: Id<PointRec>,
        /// The point it runs towards.
        to: Id<PointRec>,
    },
    /// Along a straight edge of a body, held by its topological name.
    FromEdge {
        /// The edge.
        edge: TopoRef,
        /// The body it lies on.
        #[serde(default)]
        body: DatumBody,
    },
    /// Along the axis of a cylindrical or conical face of a body, held by its topological name.
    FromFace {
        /// The face.
        face: TopoRef,
        /// The body it lies on.
        #[serde(default)]
        body: DatumBody,
    },
    /// Along an edge or a face of a body whose node is no longer in the document: a file of the released program
    /// holds axes on bodies deleted. The axis is placed nowhere, and its node says that what it was built on is gone
    /// until another edge or face is picked, as the released program said.
    GoneBody {
        /// The body that is gone.
        body: BodyRef,
    },
}

impl DatumBody {
    /// THE GEOMETRY OF ANOTHER PART a datum reads, made by `source` from the body: `None` for the body of its own part.
    fn read_on(self, source: impl FnOnce(BodyRef) -> ExternalSource) -> Option<ExternalSource> {
        match self {
            DatumBody::OfPart => None,
            DatumBody::Of(body) => Some(source(body)),
        }
    }
}

impl PlaneDef {
    /// THE FACE OF ANOTHER PART a datum plane is offset from, as the external reference it reads it through names it;
    /// `None` for a plane on its own part, a base plane, a datum plane or by hand.
    #[must_use]
    pub fn read_on(&self) -> Option<ExternalSource> {
        match self {
            PlaneDef::Offset(offset) => match &offset.from {
                OffsetBase::Face(face) => offset.body.read_on(|body| ExternalSource::Face { body, face: face.clone() }),
                OffsetBase::World(_) | OffsetBase::Plane(_) | OffsetBase::GoneBody(_) => None,
            },
            PlaneDef::Manual { .. } => None,
        }
    }
}

impl AxisDef {
    /// THE EDGE OR THE ROUND FACE OF ANOTHER PART a datum axis lies along, as the external reference it reads it
    /// through names it; `None` for an axis on its own part, through points or by hand.
    #[must_use]
    pub fn read_on(&self) -> Option<ExternalSource> {
        match self {
            AxisDef::FromEdge { edge, body } => body.read_on(|body| ExternalSource::Edge { body, edge: edge.clone() }),
            AxisDef::FromFace { face, body } => body.read_on(|body| ExternalSource::Face { body, face: face.clone() }),
            AxisDef::Manual { .. } | AxisDef::TwoPoints { .. } | AxisDef::GoneBody { .. } => None,
        }
    }
}

impl PointDef {
    /// THE VERTEX OF ANOTHER PART a datum point stands at, as the external reference it reads it through names it;
    /// `None` for a point on its own part or by hand.
    #[must_use]
    pub fn read_on(&self) -> Option<ExternalSource> {
        match self {
            PointDef::AtVertex { vertex, body } => {
                body.read_on(|body| ExternalSource::Vertex { body, vertex: vertex.clone() })
            }
            PointDef::Manual { .. } => None,
        }
    }
}

/// The record of a datum: a work plane, a datum axis or a datum point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DatumRec {
    /// A datum plane.
    Plane(Id<PlaneRec>),
    /// A datum axis.
    Axis(Id<AxisRec>),
    /// A datum point.
    Point(Id<PointRec>),
}

impl DatumRec {
    /// The record a datum node holds; `None` for a node that holds no datum.
    #[must_use]
    pub fn held_by(kind: &FeatureKind) -> Option<DatumRec> {
        crate::held_by(kind).and_then(DatumRec::of)
    }

    /// The datum `id` names; `None` for a record of another kind.
    #[must_use]
    pub fn of(id: AnyId) -> Option<DatumRec> {
        if let AnyId::Plane(plane) = id {
            return Some(DatumRec::Plane(plane));
        }
        if let AnyId::Axis(axis) = id {
            return Some(DatumRec::Axis(axis));
        }
        if let AnyId::Point(point) = id {
            return Some(DatumRec::Point(point));
        }
        None
    }

    /// THE GEOMETRY OF ANOTHER PART the datum reads through an external reference of its assembly, as `view` holds
    /// it ([`PlaneDef::read_on`]); `None` for one that reads none or is gone.
    #[must_use]
    pub fn read_on(self, view: crate::DocView<'_>) -> Option<ExternalSource> {
        match self {
            DatumRec::Plane(id) => view.plane(id)?.def.read_on(),
            DatumRec::Axis(id) => view.axis(id)?.def.read_on(),
            DatumRec::Point(id) => view.point(id)?.def.read_on(),
        }
    }

    /// The record as an id of any kind.
    #[must_use]
    pub fn id(self) -> AnyId {
        match self {
            DatumRec::Plane(id) => AnyId::Plane(id),
            DatumRec::Axis(id) => AnyId::Axis(id),
            DatumRec::Point(id) => AnyId::Point(id),
        }
    }

    /// Number `field` of the datum.
    #[must_use]
    pub fn value(self, field: DatumNumber) -> DatumValue {
        match self {
            DatumRec::Plane(datum) => DatumValue::Plane { datum, field },
            DatumRec::Axis(datum) => DatumValue::Axis { datum, field },
            DatumRec::Point(datum) => DatumValue::Point { datum, field },
        }
    }

    /// The key of number `field` of the datum.
    #[must_use]
    pub fn key(self, field: DatumNumber) -> ValueKey {
        ValueKey::Datum(self.value(field))
    }

    /// The number of this datum a key names, when it names one of it.
    #[must_use]
    pub fn field_of(self, key: &ValueKey) -> Option<DatumNumber> {
        let ValueKey::Datum(value) = key else { return None };
        match (self, *value) {
            (DatumRec::Plane(id), DatumValue::Plane { datum, field }) if id == datum => Some(field),
            (DatumRec::Axis(id), DatumValue::Axis { datum, field }) if id == datum => Some(field),
            (DatumRec::Point(id), DatumValue::Point { datum, field }) if id == datum => Some(field),
            (DatumRec::Plane(_) | DatumRec::Axis(_) | DatumRec::Point(_), _) => None,
        }
    }
}
