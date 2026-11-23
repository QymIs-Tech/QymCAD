//! The lookup of one value of the document by its key, and every value it holds, over the walks of `walk`: what a
//! key holds (a value, an empty slot, or nothing), and the doors to the slots that may hold none.

use super::by_ref;
use crate::records::{EntityKind, EntityRec, FigureRec, FigureShape, SketchRec, SlotRec};
use crate::{
    CompPatternValue, ConnectorValue, DatumValue, DocView, FeatureValue, JointValue, KeyedValue, SketchItem, SlotRole,
    Value, ValueKey,
};

/// What the document holds under a key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Slot<'v> {
    /// A stored value.
    Held(&'v Value),
    /// A place that may hold a value and holds none: a free joint slot, an ellipse size or a polygon turn left to the
    /// geometry. A write fills it.
    Empty,
    /// Nothing: the record is gone, or the field does not exist in its present kind.
    Absent,
}

/// Every place of `sketch` that reads the geometry where it stands empty, held or not: the turn of each polygon, the
/// width, the height and the turn of each ellipse ([`crate::reads_geometry`]).
pub(crate) fn geometry_places(sketch: &SketchRec) -> Vec<SketchItem> {
    let mut places = Vec::new();
    for figure in sketch.figures.iter() {
        if let FigureShape::Polygon(_) = figure.shape {
            places.push(SketchItem::PolygonTurn(figure.id));
        }
    }
    for entity in sketch.entities.iter() {
        if let EntityKind::Ellipse { .. } = entity.kind {
            places.extend([
                SketchItem::EllipseWidth(entity.id),
                SketchItem::EllipseHeight(entity.id),
                SketchItem::EllipseTurn(entity.id),
            ]);
        }
    }
    places
}

/// Every value stored in the document, with its key.
pub(crate) fn every<'v>(view: &'v DocView<'_>) -> Vec<KeyedValue<'v>> {
    let mut out = Vec::new();
    for param in view.params().iter() {
        out.push(KeyedValue { key: ValueKey::Param(param.id), value: &param.value });
    }
    for sketch in view.sketches().iter() {
        let id = sketch.id;
        by_ref::sketch_values(sketch, &mut |slot, value| out.push(KeyedValue { key: slot.key(id), value }));
    }
    for node in view.timeline().nodes().iter() {
        let id = node.id;
        by_ref::feature_values(&node.kind, &mut |field, value| {
            out.push(KeyedValue { key: ValueKey::Feature(FeatureValue { node: id, field }), value });
        });
    }
    for plane in view.planes().iter() {
        let datum = plane.id;
        by_ref::plane_values(plane, &mut |field, value| {
            out.push(KeyedValue { key: crate::DatumRec::Plane(datum).key(field), value });
        });
    }
    for point in view.points().iter() {
        let datum = point.id;
        by_ref::point_values(point, &mut |field, value| {
            out.push(KeyedValue { key: crate::DatumRec::Point(datum).key(field), value });
        });
    }
    for axis in view.axes().iter() {
        let datum = axis.id;
        by_ref::axis_values(axis, &mut |field, value| {
            out.push(KeyedValue { key: crate::DatumRec::Axis(datum).key(field), value });
        });
    }
    for joint in view.joints().iter() {
        let id = joint.id;
        by_ref::joint_values(joint, &mut |slot, role, value| {
            out.push(KeyedValue { key: ValueKey::Joint(JointValue { joint: id, slot, role }), value });
        });
    }
    for connector in view.connectors().iter() {
        let id = connector.id;
        by_ref::connector_values(connector, &mut |field, value| {
            out.push(KeyedValue { key: ValueKey::Connector(ConnectorValue { connector: id, field }), value });
        });
    }
    for relation in view.relations().iter() {
        out.push(KeyedValue { key: ValueKey::Relation(relation.id), value: &relation.ratio });
    }
    for pattern in view.comp_patterns().iter() {
        let id = pattern.id;
        by_ref::comp_pattern_values(pattern, &mut |field, value| {
            out.push(KeyedValue { key: ValueKey::CompPattern(CompPatternValue { pattern: id, field }), value });
        });
    }
    out
}

/// What the document holds under `key`.
pub(crate) fn slot<'v>(view: &'v DocView<'_>, key: &ValueKey) -> Slot<'v> {
    match key {
        ValueKey::Param(id) => held(view.params().get(*id).map(|param| &param.value)),
        ValueKey::Dimension(at) => held(
            view.sketches()
                .get(at.sketch)
                .and_then(|sketch| sketch.constraints.get(at.constraint))
                .and_then(|constraint| constraint.dimension.as_ref())
                .map(|dimension| &dimension.value),
        ),
        ValueKey::Feature(at) => {
            view.node(at.node).map_or(Slot::Absent, |node| pick(at.field, |f| by_ref::feature_values(&node.kind, f)))
        }
        ValueKey::Datum(DatumValue::Plane { datum, field }) => {
            view.planes().get(*datum).map_or(Slot::Absent, |plane| pick(*field, |f| by_ref::plane_values(plane, f)))
        }
        ValueKey::Datum(DatumValue::Point { datum, field }) => {
            view.points().get(*datum).map_or(Slot::Absent, |point| pick(*field, |f| by_ref::point_values(point, f)))
        }
        ValueKey::Datum(DatumValue::Axis { datum, field }) => {
            view.axes().get(*datum).map_or(Slot::Absent, |axis| pick(*field, |f| by_ref::axis_values(axis, f)))
        }
        ValueKey::Joint(at) => view
            .joints()
            .get(at.joint)
            .map_or(Slot::Absent, |joint| optional(role_ref(joint.slots.get(at.slot), at.role))),
        ValueKey::Connector(at) => view
            .connectors()
            .get(at.connector)
            .map_or(Slot::Absent, |connector| pick(at.field, |f| by_ref::connector_values(connector, f))),
        ValueKey::Relation(id) => held(view.relations().get(*id).map(|relation| &relation.ratio)),
        ValueKey::SketchItem(at) => {
            view.sketches().get(at.sketch).map_or(Slot::Absent, |sketch| sketch_item(sketch, at.item))
        }
        ValueKey::CompPattern(at) => view
            .comp_patterns()
            .get(at.pattern)
            .map_or(Slot::Absent, |pattern| pick(at.field, |f| by_ref::comp_pattern_values(pattern, f))),
    }
}

/// What a sketch holds under one of its item keys.
fn sketch_item(sketch: &SketchRec, item: SketchItem) -> Slot<'_> {
    match item {
        SketchItem::Pattern(number) => sketch
            .patterns
            .get(number.pattern)
            .map_or(Slot::Absent, |pattern| pick(item, |f| by_ref::pattern_values(pattern, f))),
        SketchItem::TextHeight(text) => held(sketch.texts.get(text).map(|rec| &rec.height)),
        SketchItem::PolygonSides(figure) => {
            sketch.figures.get(figure).map_or(Slot::Absent, |rec| pick(item, |f| by_ref::figure_values(rec, f)))
        }
        SketchItem::PolygonTurn(figure) => sketch.figures.get(figure).map_or(Slot::Absent, polygon_turn),
        SketchItem::EllipseWidth(entity) | SketchItem::EllipseHeight(entity) | SketchItem::EllipseTurn(entity) => {
            sketch.entities.get(entity).map_or(Slot::Absent, |rec| ellipse_slot(rec, item))
        }
    }
}

/// The turn of a polygon: held, left to the geometry, or absent when the figure is not a polygon.
fn polygon_turn(figure: &FigureRec) -> Slot<'_> {
    match &figure.shape {
        FigureShape::Polygon(frame) => optional(frame.turn.as_ref()),
        FigureShape::Rectangle(_) | FigureShape::Slot => Slot::Absent,
    }
}

/// A typed size or turn of an ellipse: held, left to the geometry, or absent when the entity is not an ellipse.
fn ellipse_slot(entity: &EntityRec, item: SketchItem) -> Slot<'_> {
    match &entity.kind {
        EntityKind::Ellipse { values, .. } => match item {
            SketchItem::EllipseWidth(_) => optional(values.width.as_ref()),
            SketchItem::EllipseHeight(_) => optional(values.height.as_ref()),
            SketchItem::EllipseTurn(_) => optional(values.turn.as_ref()),
            SketchItem::Pattern(_)
            | SketchItem::TextHeight(_)
            | SketchItem::PolygonSides(_)
            | SketchItem::PolygonTurn(_) => Slot::Absent,
        },
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => {
            Slot::Absent
        }
    }
}

/// The drive or a limit of a joint slot, to read.
fn role_ref(slot: &SlotRec, role: SlotRole) -> Option<&Value> {
    match role {
        SlotRole::Drive => slot.drive.as_ref(),
        SlotRole::LimitMin => slot.limits.min.as_ref(),
        SlotRole::LimitMax => slot.limits.max.as_ref(),
    }
}

/// The drive or a limit of a joint slot, to fill or change.
pub(crate) fn role_mut(slot: &mut SlotRec, role: SlotRole) -> &mut Option<Value> {
    match role {
        SlotRole::Drive => &mut slot.drive,
        SlotRole::LimitMin => &mut slot.limits.min,
        SlotRole::LimitMax => &mut slot.limits.max,
    }
}

/// The turn of a polygon, to fill or change; none when the figure is not a polygon.
pub(crate) fn polygon_turn_mut(figure: &mut FigureRec) -> Option<&mut Option<Value>> {
    match &mut figure.shape {
        FigureShape::Polygon(frame) => Some(&mut frame.turn),
        FigureShape::Rectangle(_) | FigureShape::Slot => None,
    }
}

/// A typed size or turn of an ellipse, to fill or change; none when the entity is not an ellipse or the item is not
/// an ellipse number.
pub(crate) fn ellipse_mut(entity: &mut EntityRec, item: SketchItem) -> Option<&mut Option<Value>> {
    match &mut entity.kind {
        EntityKind::Ellipse { values, .. } => match item {
            SketchItem::EllipseWidth(_) => Some(&mut values.width),
            SketchItem::EllipseHeight(_) => Some(&mut values.height),
            SketchItem::EllipseTurn(_) => Some(&mut values.turn),
            SketchItem::Pattern(_)
            | SketchItem::TextHeight(_)
            | SketchItem::PolygonSides(_)
            | SketchItem::PolygonTurn(_) => None,
        },
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => None,
    }
}

/// A value that must be there.
fn held(value: Option<&Value>) -> Slot<'_> {
    value.map_or(Slot::Absent, Slot::Held)
}

/// A value of a place that exists and may be left empty.
fn optional(value: Option<&Value>) -> Slot<'_> {
    value.map_or(Slot::Empty, Slot::Held)
}

/// The value a walk hands out under `wanted`, if it hands one out.
fn pick<'v, F: PartialEq + Copy>(wanted: F, walk: impl FnOnce(&mut dyn FnMut(F, &'v Value))) -> Slot<'v> {
    let mut found = Slot::Absent;
    walk(&mut |field, value| {
        if field == wanted {
            found = Slot::Held(value);
        }
    });
    found
}
