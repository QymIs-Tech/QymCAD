//! Ids, topological references, picks and points across the boundary.

use qymcad_doc::{AnyId, BodyRef, Id, ItemRef, NameId, TopoKind};
use qymcad_math::{Point2, Point3, Vec3};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::RowKind;
use serde::{Deserialize, Serialize};

use super::cast;
use crate::bindings::wit;

/// The id of kind `T` of the number `raw`. The kind is the caller's: a plugin's id is checked against the document by
/// the read or the request that takes it, which answers a record gone for an id of no record.
pub(crate) fn id<T>(raw: u64) -> Option<Id<T>> {
    cast(&raw)
}

/// Writes both directions of the id of any record from one list of kinds, so the two never disagree.
macro_rules! any_ids {
    ($($kind:ident => $wit:ident),+ $(,)?) => {
        /// The id of any record, as the package writes it.
        pub(crate) fn any_out(id: AnyId) -> wit::AnyId {
            match id {
                $(AnyId::$kind(id) => wit::AnyId::$kind(wit::$wit { raw: id.raw() }),)+
            }
        }

        /// The id of any record a plugin wrote.
        pub(crate) fn any_in(id: &wit::AnyId) -> Option<AnyId> {
            Some(match id {
                $(wit::AnyId::$kind(id) => AnyId::$kind(self::id(id.raw)?),)+
            })
        }

        /// The kind of a tree row a plugin wrote.
        pub(crate) fn row_kind_in(kind: wit::RecordKind) -> RowKind {
            match kind {
                $(wit::RecordKind::$kind => RowKind::$kind,)+
            }
        }
    };
}

any_ids!(
    Param => ParamId,
    Sketch => SketchId,
    SketchPoint => SketchPointId,
    Entity => EntityId,
    Constraint => ConstraintId,
    Figure => FigureId,
    Pattern => PatternId,
    Text => TextId,
    Note => NoteId,
    Projection => ProjectionId,
    Offset => OffsetId,
    Contour => ContourId,
    Node => NodeId,
    Plane => PlaneId,
    Point => PointId,
    Axis => AxisId,
    Component => ComponentId,
    Connector => ConnectorId,
    Joint => JointId,
    Mate => MateId,
    Relation => RelationId,
    CompPattern => CompPatternId,
    ExternalRef => ExternalRefId,
    Source => SourceId,
    FreeContour => FreeContourId,
);

/// The serde form of a topological name: its hash.
#[derive(Serialize, Deserialize)]
struct NameBits {
    hash: u64,
}

/// A topological name, as the package writes it.
pub(crate) fn name_out(name: NameId) -> Option<wit::NameId> {
    let bits: NameBits = cast(&name)?;
    Some(wit::NameId { hash: bits.hash })
}

/// A body, as the package writes it.
pub(crate) fn body_out(body: BodyRef) -> wit::BodyRef {
    wit::BodyRef { node: wit::NodeId { raw: body.node.raw() }, slot: body.slot.index }
}

/// A face, an edge or a vertex, as the package writes it.
pub(crate) fn sub_out(sub: SubRef) -> Option<wit::SubRef> {
    let kind = match sub.kind() {
        TopoKind::Face => wit::TopoKind::Face,
        TopoKind::Edge => wit::TopoKind::Edge,
        TopoKind::Vertex => wit::TopoKind::Vertex,
    };
    Some(wit::SubRef { body: body_out(sub.body()?), kind, name: name_out(sub.name())? })
}

/// An item, as the package writes it; `None` for what a workbench lays (the copy of a part in a machining), which the
/// package has no word for and no plugin's tool is handed.
pub(crate) fn item_out(item: ItemRef) -> Option<wit::ItemRef> {
    match item {
        ItemRef::Record(id) => Some(wit::ItemRef::Record(any_out(id))),
        ItemRef::Body(body) => Some(wit::ItemRef::Body(body_out(body))),
        ItemRef::Laid(_) => None,
    }
}

/// A pick, as the package writes it.
pub(crate) fn picked_out(picked: Picked) -> Option<wit::PickedItem> {
    let sub = match picked.sub {
        Some(sub) => Some(sub_out(sub)?),
        None => None,
    };
    Some(wit::PickedItem { item: item_out(picked.item)?, sub })
}

/// A point of space, as the package writes it.
pub(crate) fn point3_out(point: Point3) -> wit::Point3 {
    wit::Point3 { x: point.x, y: point.y, z: point.z }
}

/// A point of space a plugin wrote.
pub(crate) fn point3_in(point: wit::Point3) -> Point3 {
    Point3 { x: point.x, y: point.y, z: point.z }
}

/// A point of a sheet, as the package writes it.
pub(crate) fn point2_out(point: Point2) -> wit::Point2 {
    wit::Point2 { x: point.x, y: point.y }
}

/// A direction a plugin wrote.
pub(crate) fn vector_in(vector: wit::Vector3) -> Vec3 {
    Vec3 { x: vector.x, y: vector.y, z: vector.z }
}
