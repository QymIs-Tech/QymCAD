//! Datum planes moved up to the sketches that lie on them. The released program let a sketch be put onto a plane made
//! after it (a plane frozen from a face, laid at the end of the timeline when the sketch was moved onto it); schema 3
//! builds in order, and a sketch reads only what stands before it. A plane whose own definition reads nothing standing
//! after the sketch is moved to stand right before the sketch, so the sketch keeps its plane and the plane its
//! definition.
//!
//! Reported behaviour: a file whose sketch lay on a plane frozen from a face was refused on opening as a document whose
//! sketch reads a record standing later in the timeline.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, FeatureKind, Id, Node, PlaneRec, Record, RefSet, SketchPlane, SketchRec, TimelineFile, held_by,
};

/// The records the move reads: the sketches and the datum planes.
pub(super) struct Datums<'d> {
    /// The sketches.
    pub(super) sketches: &'d BTreeMap<Id<SketchRec>, SketchRec>,
    /// The datum planes.
    pub(super) planes: &'d BTreeMap<Id<PlaneRec>, PlaneRec>,
}

/// MOVES EVERY DATUM PLANE A SKETCH LIES ON BEFORE THAT SKETCH, where the plane stands after it and reads nothing that
/// stands after the sketch.
pub(super) fn planes_before_sketches(timeline: &mut TimelineFile, datums: &Datums<'_>) {
    let holder_of = |timeline: &TimelineFile, plane: Id<PlaneRec>| -> Option<Id<Node>> {
        timeline.nodes.values().find(|n| n.kind == FeatureKind::Plane(plane)).map(|n| n.id)
    };
    let sketch_nodes: Vec<Id<Node>> = timeline
        .order
        .iter()
        .copied()
        .filter(|id| matches!(timeline.nodes.get(id).map(|n| &n.kind), Some(FeatureKind::Sketch(_))))
        .collect();
    for sketch_node in sketch_nodes {
        let Some(FeatureKind::Sketch(sketch)) = timeline.nodes.get(&sketch_node).map(|n| n.kind.clone()) else {
            continue;
        };
        let Some(SketchPlane::Datum(plane)) = datums.sketches.get(&sketch).map(|s| s.plane.clone()) else { continue };
        let Some(holder) = holder_of(timeline, plane) else { continue };
        let position = |id: Id<Node>| timeline.order.iter().position(|n| *n == id);
        let (Some(sketch_at), Some(plane_at)) = (position(sketch_node), position(holder)) else { continue };
        if plane_at < sketch_at {
            continue;
        }
        let mut refs = RefSet::new();
        if let Some(record) = datums.planes.get(&plane) {
            record.refs(&mut refs);
        }
        let reads_later = refs.ids().any(|id| {
            let maker = if let AnyId::Node(node) = id {
                Some(node)
            } else {
                timeline.nodes.values().find(|n| held_by(&n.kind) == Some(id)).map(|n| n.id)
            };
            maker.and_then(position).is_some_and(|at| at >= sketch_at)
        });
        if reads_later {
            continue;
        }
        timeline.order.remove(plane_at);
        timeline.order.insert(sketch_at, holder);
    }
}
