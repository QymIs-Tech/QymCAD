//! The nodes that hold the sketches and datums no kept node of schema 2 held: one each, put right before the first
//! node that reads it.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{AnyId, ComponentRec, FeatureKind, Id, NameKind, Node, NodeState};

use super::sketch::Sketches;
use super::{Ctx, id, name_of};
use crate::refusal::UpgradeRefusal;

/// A node holding every sketch and datum no kept node holds: put right before the first node that reads it, at the
/// end of the timeline when none does. Schema 3 keeps the order of building of a sketch and a datum by its node.
pub(super) fn holders(
    cx: &mut Ctx<'_>,
    sketches: &Sketches,
    order: &mut Vec<Id<Node>>,
    nodes: &mut BTreeMap<Id<Node>, Node>,
) -> Result<(), UpgradeRefusal> {
    let held: BTreeSet<AnyId> = nodes.values().filter_map(|n| qymcad_doc::held_by(&n.kind)).collect();
    let wanted = unheld(cx, sketches, &held)?;
    let root = id::<ComponentRec>(cx.root)?;
    let mut timeline = Timeline { order, nodes };
    for kind in wanted {
        put_holder(cx, kind, root, &mut timeline)?;
    }
    Ok(())
}

/// The nodes of the timeline and their order, as the holders are put into it.
struct Timeline<'t> {
    order: &'t mut Vec<Id<Node>>,
    nodes: &'t mut BTreeMap<Id<Node>, Node>,
}

/// The holder of `kind` wanted where no node holds `record`.
fn push_unheld(wanted: &mut Vec<FeatureKind>, held: &BTreeSet<AnyId>, record: AnyId, kind: FeatureKind) {
    if !held.contains(&record) {
        wanted.push(kind);
    }
}

/// The holders wanted: of the sketches, the planes, the points and the axes no node holds, in that order.
fn unheld(cx: &Ctx<'_>, sketches: &Sketches, held: &BTreeSet<AnyId>) -> Result<Vec<FeatureKind>, UpgradeRefusal> {
    let mut wanted: Vec<FeatureKind> = Vec::new();
    for sketch in sketches.records.keys() {
        push_unheld(&mut wanted, held, AnyId::Sketch(*sketch), FeatureKind::Sketch(*sketch));
    }
    for plane in &cx.old.planes {
        let plane = id(plane.id)?;
        push_unheld(&mut wanted, held, AnyId::Plane(plane), FeatureKind::Plane(plane));
    }
    for point in &cx.old.datum_points {
        let point = id(point.id)?;
        push_unheld(&mut wanted, held, AnyId::Point(point), FeatureKind::Point(point));
    }
    for axis in &cx.old.datum_axes {
        let axis = id(axis.id)?;
        push_unheld(&mut wanted, held, AnyId::Axis(axis), FeatureKind::Axis(axis));
    }
    Ok(wanted)
}

/// The kind of name a holding node of `kind` takes.
fn name_kind_of(kind: &FeatureKind) -> NameKind {
    if matches!(kind, FeatureKind::Plane(_)) {
        NameKind::Plane
    } else if matches!(kind, FeatureKind::Point(_)) {
        NameKind::Point
    } else if matches!(kind, FeatureKind::Axis(_)) {
        NameKind::Axis
    } else {
        NameKind::Sketch
    }
}

/// One holding node of `kind` put before the first node that reads what it holds, in that node's part, or at the end
/// in the root.
fn put_holder(
    cx: &mut Ctx<'_>,
    kind: FeatureKind,
    root: Id<ComponentRec>,
    timeline: &mut Timeline<'_>,
) -> Result<(), UpgradeRefusal> {
    let Some(holds) = qymcad_doc::held_by(&kind) else { return Ok(()) };
    let Timeline { order, nodes } = timeline;
    let reader = order.iter().position(|n| nodes.get(n).is_some_and(|node| reads_record(node, holds)));
    let part = reader.and_then(|at| order.get(at)).and_then(|n| nodes.get(n)).map_or(root, |n| n.part);
    let node_id: Id<Node> = cx.fresh()?;
    let made = Node {
        id: node_id,
        name: name_of("", name_kind_of(&kind), 1),
        kind,
        part,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    nodes.insert(node_id, made);
    match reader {
        Some(at) => order.insert(at, node_id),
        None => order.push(node_id),
    }
    Ok(())
}

/// Whether `node` reads the record `record`.
fn reads_record(node: &Node, record: AnyId) -> bool {
    use qymcad_doc::Record;
    let mut refs = qymcad_doc::RefSet::new();
    node.refs(&mut refs);
    refs.ids().any(|held| held == record)
}
