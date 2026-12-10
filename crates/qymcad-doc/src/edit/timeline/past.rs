//! The operations built on a sketch or a datum moved past what it reads ([`super::TimelineEdit::past_its_reads`]): the
//! one job owned here is the move that keeps a sketch and a datum out of the history - put on, projecting or placed on
//! what is made further down, the sketch stands where it stands and what is built on it takes its place past that
//! maker; no order refuses it.
//!
//! What a datum stands on by a topological name (a face, an edge or a vertex of the body of its part) the document
//! holds as a name, not as the node that made it: the caller hands those reads in ([`NamedRead`]), found in the
//! derived data, and the move counts them as it counts reads by id; no judgement of an order reads them.

use std::collections::BTreeSet;

use super::{
    Document, Id, Node, NodePlace, Refusal, Timeline, built, judged, keep_bar, moved_to, order_breaks, past_the_bar,
};
use crate::records::{ComponentRec, DatumRec, RollbackBar};
use crate::{AnyId, DocView, NodeReads};

/// A node that reads by a topological name what other nodes made: a datum standing on a face, an edge or a vertex of
/// the body of its part, and the nodes the derived data finds that geometry made by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedRead {
    /// The node that reads.
    pub reader: Id<Node>,
    /// The nodes that made what it reads.
    pub makers: Vec<Id<Node>>,
}

/// What moves past what a sketch or a datum reads: its node, the node making what it reads, and the nodes moved - a
/// datum's own first, then the operations built on it in their order; a sketch's own never.
pub(super) struct PastReads {
    node: Id<Node>,
    maker: Id<Node>,
    moving: Vec<Id<Node>>,
}

/// What a sketch or a datum reads: the record, and every read by name of the document.
#[derive(Clone, Copy)]
pub(super) struct Reads<'n> {
    pub(super) held: AnyId,
    pub(super) named: &'n [NamedRead],
    /// What each node reads, built once for the whole edit ([`NodeReads`]).
    pub(super) graph: &'n NodeReads,
}

/// WHAT MOVES SO THE SKETCH OR DATUM OF `reads` STANDS PAST WHAT IT READS; `None` when it stands past it already.
pub(super) fn past_reads_asked(view: DocView<'_>, reads: Reads<'_>) -> Result<Option<PastReads>, Refusal> {
    let timeline = view.timeline();
    let held = reads.held;
    let node = crate::node_holding(view, held).map(|node| node.id).ok_or_else(|| Refusal::gone(held))?;
    let from = timeline.position(node).ok_or_else(|| Refusal::gone(AnyId::Node(node)))?;
    let Some(maker) = lowest_operation(view, reads) else { return Ok(None) };
    let past = timeline.position(maker).map_or(0, |at| at + 1);
    let built_on = built_on_between(view, Between { node, until: past, named: reads.named, graph: reads.graph });
    if built_on.contains(&maker) {
        return Err(order_breaks(node));
    }
    // the operations built on the record standing before the maker move past it, wherever the record itself stands: a
    // sketch and the sketches and datums built on the record stand where they stand, out of the history. A datum
    // standing before the maker goes along: one on a face of its own part reads the body of the part as it stands at
    // the datum's place ([`crate::DatumBody::OfPart`])
    let datum = DatumRec::of(reads.held).is_some() && past > from;
    let mut moving: Vec<Id<Node>> = if datum { vec![node] } else { Vec::new() };
    let operations: Vec<Id<Node>> = built_on.into_iter().filter(|id| !timeline.out_of_history(*id)).collect();
    if !datum && operations.is_empty() {
        return Ok(None);
    }
    // an operation built on the record would go past a maker the bar puts aside: it would read what is not built, or
    // carry the bar past that maker and build it unasked
    if !built(view, maker) && operations.iter().any(|id| built(view, *id)) {
        return Err(past_the_bar(node));
    }
    moving.extend(operations);
    Ok(Some(PastReads { node, maker, moving }))
}

/// THE TIMELINE OF `doc` WITH THE MOVE `asked` MADE: each node moved right past the maker from the last up, so they
/// keep their order; a bar standing right past the maker set past the last of them; the order of the operations judged
/// once, by the one judge ([`super::order_verdict`]) - the places of sketches and datums judged by nothing; refused
/// when a node that was built would stand past the bar of its part.
pub(super) fn moved_past(doc: &Document, asked: &PastReads) -> Result<Timeline, Refusal> {
    let PastReads { node, maker, moving } = asked;
    let mut trial = Document::clone(doc);
    for moved in moving.iter().rev() {
        if let Some(timeline) = moved_to(&trial, *moved, NodePlace::After(*maker))? {
            *trial.fields_mut().timeline = timeline;
        }
    }
    let followed: Vec<Id<ComponentRec>> =
        doc.view().timeline().bars().filter(|bar| bar.bar == RollbackBar::After(*maker)).map(|bar| bar.part).collect();
    if let Some(last) = moving.last() {
        for part in followed {
            keep_bar(trial.fields_mut().timeline, part, RollbackBar::After(*last));
        }
    }
    let lost = moving.iter().any(|id| built(doc.view(), *id) && !built(trial.view(), *id));
    if lost {
        return Err(past_the_bar(*node));
    }
    judged(doc, trial.view().timeline().clone(), *node)
}

/// THE LOWEST OPERATION THE SKETCH OR DATUM OF `reads` READS: the operations it reads by the one graph of reads
/// ([`crate::NodeReads`]) or by name - the body of a sketch's seat, a body it projects, the face, edge or vertex a
/// datum is placed on - reached through the sketches and datums it reads ([`operations_reached`]), and a datum on a
/// body by name it reads counted at its own place: such a datum reads the body of its part as it stands there
/// ([`crate::DatumBody::OfPart`]). `None` for a record of another kind and one that reads no operation - a sketch on a
/// datum plane offset from a base plane. Reported behaviour: a sketch on a face of a part mirrored into another, the
/// face made after the mirror, was refused as standing before what it reads; a sketch made after the post it was put
/// on was refused for its own place in the list.
pub(super) fn lowest_operation(view: DocView<'_>, reads: Reads<'_>) -> Option<Id<Node>> {
    let Reads { held, named, graph } = reads;
    let own = crate::node_holding(view, held).filter(|node| node.kind.code().out_of_history())?.id;
    let by_name = |node: Id<Node>| -> Vec<Id<Node>> {
        named.iter().filter(|read| read.reader == node).flat_map(|read| read.makers.iter().copied()).collect()
    };
    let timeline = view.timeline();
    let reached = operations_reached(timeline, Reached { reads: graph, by_name: &by_name, from: own });
    let on_a_body = reached.through.into_iter().filter(|node| {
        timeline
            .node(*node)
            .and_then(|held| DatumRec::held_by(&held.kind))
            .is_some_and(|datum| !crate::held_refs(view, datum.id()).names().is_empty())
    });
    reached.operations.into_iter().chain(on_a_body).max_by_key(|node| timeline.position(*node))
}

/// What a node reads and where the walk to the operations it reads starts.
#[derive(Clone, Copy)]
pub(super) struct Reached<'r> {
    pub(super) reads: &'r NodeReads,
    /// The nodes a node reads by a topological name, besides its reads by id.
    pub(super) by_name: &'r dyn Fn(Id<Node>) -> Vec<Id<Node>>,
    pub(super) from: Id<Node>,
}

/// What the walk of [`operations_reached`] met: the operations, and the sketches and datums it went through.
pub(super) struct Reach {
    pub(super) operations: Vec<Id<Node>>,
    through: Vec<Id<Node>>,
}

/// THE OPERATIONS THE NODE `reached.from` READS, through the sketches and datums it reads to the operations behind
/// them, each once, and those sketches and datums: the one walk the order is judged by and the lowest operation a
/// record reads is found by ([`lowest_operation`]). The node itself is not among them.
pub(super) fn operations_reached(timeline: &Timeline, reached: Reached<'_>) -> Reach {
    let Reached { reads, by_name, from } = reached;
    let mut seen: BTreeSet<Id<Node>> = BTreeSet::new();
    let mut found = Reach { operations: Vec::new(), through: Vec::new() };
    let mut walk: Vec<Id<Node>> = reads.of_node(from).chain(by_name(from)).collect();
    while let Some(id) = walk.pop() {
        if id == from || !seen.insert(id) {
            continue;
        }
        if timeline.out_of_history(id) {
            walk.extend(reads.of_node(id).chain(by_name(id)));
            found.through.push(id);
        } else {
            found.operations.push(id);
        }
    }
    found
}

/// The nodes built on `node` asked for: above place `until`, its reads by name counted.
#[derive(Clone, Copy)]
struct Between<'n> {
    node: Id<Node>,
    until: usize,
    named: &'n [NamedRead],
    graph: &'n NodeReads,
}

/// THE NODES BUILT ON THE NODE OF `between`, in their order above place `until`, wherever the node itself stands: every
/// node that reads it or one of them, by id or by name, the next link of a chain on the body of one of them too (it
/// works on that body), and every node of another part reading the part of the node whole (a mirror, a clone), which
/// takes the part as all its nodes leave it. Reported behaviour: a sketch made after the post and extruded by an
/// operation made before it was refused as built on the post when put on its top.
fn built_on_between(view: DocView<'_>, between: Between<'_>) -> Vec<Id<Node>> {
    let Between { node, until, named, graph } = between;
    let timeline = view.timeline();
    // the readers of each node by the one graph of the timeline ([`crate::NodeReads`]), by name besides
    let part = timeline.node(node).map(|held| held.part);
    let mut readers: BTreeSet<Id<Node>> = BTreeSet::new();
    let reach = |of: Id<Node>, readers: &mut BTreeSet<Id<Node>>| {
        readers.extend(graph.readers_of(of));
        readers.extend(named.iter().filter(|read| read.makers.contains(&of)).map(|read| read.reader));
    };
    reach(node, &mut readers);
    let whole = |id: Id<Node>| {
        timeline.node(id).is_some_and(|held| part.is_some_and(|part| super::reads_part_whole(view, held, part)))
    };
    // every reader first, wherever it stands - through a sketch or a datum standing further down too - then those
    // standing above `until`, in their order
    let mut walk: Vec<Id<Node>> = readers.iter().copied().collect();
    while let Some(id) = walk.pop() {
        let mut more = BTreeSet::new();
        reach(id, &mut more);
        walk.extend(more.iter().copied().filter(|reader| !readers.contains(reader)));
        readers.extend(more);
    }
    let mut built = Vec::new();
    // a node reading the part whole takes the part as all its nodes leave it: built on the node only below it
    let below = timeline.position(node).map_or(until, |at| at.saturating_add(1));
    let order = timeline.order().get(..until).unwrap_or_default();
    for at in 0..order.len() {
        let Some(id) = order.get(at) else { continue };
        if *id != node && (readers.contains(id) || (at >= below && whole(*id))) {
            built.push(*id);
            reach(*id, &mut readers);
        }
    }
    built
}
