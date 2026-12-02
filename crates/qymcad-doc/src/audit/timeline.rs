//! The timeline: its order lists every node once, every sketch, datum and pattern of components is held by one node,
//! and a node that makes a body stands in a part.

use super::{AnyId, BTreeMap, DocView, FaultCode, FaultFacts, FaultPlace, Faults, held_by};

use std::collections::BTreeSet;

use crate::records::{ComponentKind, Node};

/// Runs the checks of the timeline.
pub(super) fn check(view: DocView<'_>, faults: &mut Faults) {
    order(view, faults);
    holders(view, faults);
    for node in view.timeline().nodes().iter() {
        body_in_assembly(view, node, faults);
    }
}

/// The order lists every node of the store exactly once and nothing else.
fn order(view: DocView<'_>, faults: &mut Faults) {
    let mut listed = BTreeSet::new();
    let timeline = view.timeline();
    for node in timeline.order() {
        if !listed.insert(*node) || !timeline.nodes().contains(*node) {
            faults.plain(FaultCode::TimelineOrder, AnyId::Node(*node));
        }
    }
    for node in timeline.nodes().ids() {
        if !listed.contains(&node) {
            faults.plain(FaultCode::TimelineOrder, AnyId::Node(node));
        }
    }
}

/// Every sketch, datum and pattern of components is held by exactly one node.
fn holders(view: DocView<'_>, faults: &mut Faults) {
    let mut count: BTreeMap<AnyId, usize> = BTreeMap::new();
    for node in view.timeline().nodes().iter() {
        if let Some(held) = held_by(&node.kind) {
            *count.entry(held).or_default() += 1;
        }
    }
    let held = view
        .sketches()
        .ids()
        .map(AnyId::Sketch)
        .chain(view.planes().ids().map(AnyId::Plane))
        .chain(view.points().ids().map(AnyId::Point))
        .chain(view.axes().ids().map(AnyId::Axis))
        .chain(view.comp_patterns().ids().map(AnyId::CompPattern));
    for record in held {
        let found = count.get(&record).copied().unwrap_or(0);
        if found != 1 {
            faults.say(FaultCode::HolderNodes, FaultPlace::Record(record), FaultFacts::Count { found });
        }
    }
}

/// A node that makes or changes a body stands in a part: an assembly holds sketches, datums and patterns of
/// components only.
fn body_in_assembly(view: DocView<'_>, node: &Node, faults: &mut Faults) {
    let in_assembly = view.components().get(node.part).is_some_and(|c| c.kind == ComponentKind::Assembly);
    if in_assembly && held_by(&node.kind).is_none() {
        faults.plain(FaultCode::BodyInAssembly, AnyId::Node(node.id));
    }
}
