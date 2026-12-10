//! A sketch or a datum moved past what it reads, its reads by name found in the derived data ([`past_its_reads`]):
//! the one job owned here is finding which nodes made the face, edge or vertex of a body a datum stands on - the
//! document holds the topological name, not the node that made it, and the order of building must know the node.

use std::collections::BTreeMap;

use qymcad_doc::{
    AnyId, BodyRef, BodySlot, ComponentRec, DatumRec, DocView, Edit, Id, NamedRead, Node, Refusal, RefusalCode,
    StructureRefusal,
};

use crate::DerivedFacts;

/// A record moved past what it reads: the sketch or datum, the derived data its reads by name are found in, and the
/// refusal said when what it reads is built on it.
pub(crate) struct PastReads<'f> {
    /// The sketch or datum.
    pub(crate) held: AnyId,
    /// The derived data.
    pub(crate) facts: &'f dyn DerivedFacts,
    /// The refusal of a cycle, in the words of the record's kind.
    pub(crate) cycle: Refusal,
}

/// THE SKETCH OR DATUM OF `asked` MOVED PAST WHAT IT READS NOW, with what is built on it
/// ([`qymcad_doc::TimelineEdit::past_its_reads`]), every read by name of the document handed in: a sketch or a datum
/// on something made after it is no refusal, being no step of the history. Refused only when what it reads is built
/// on it, in the words of `asked.cycle`.
///
/// # Errors
///
/// `asked.cycle` when what the record reads is built on it; [`StructureRefusal::Gone`] for a record that holds no
/// node; [`StructureRefusal::PastTheBar`] when an operation built on it would go past the rollback bar.
pub(crate) fn past_its_reads(edit: &mut Edit<'_>, asked: PastReads<'_>) -> Result<(), Refusal> {
    let PastReads { held, facts, cycle } = asked;
    let named = named_reads(edit.view().as_view(), facts);
    edit.timeline().past_its_reads(held, &named).map_err(|refusal| {
        if refusal.cause == RefusalCode::Structure(StructureRefusal::OrderBreaksInputs) { cycle } else { refusal }
    })
}

/// THE READS BY NAME OF EVERY DATUM OF THE DOCUMENT: for each name a datum's record holds (the face, edge or vertex it
/// stands on), the first node of its part in the order that makes a body holding an element of exactly that name -
/// a membership, not a search by place, so a face of a later body is never taken for one of an earlier body.
pub(crate) fn named_reads(view: DocView<'_>, facts: &dyn DerivedFacts) -> Vec<NamedRead> {
    let timeline = view.timeline();
    let makers_of = |part: Id<ComponentRec>| -> Vec<Id<Node>> {
        timeline.in_order().filter(|node| node.part == part && node.kind.code().makes_body()).map(|n| n.id).collect()
    };
    let mut reads = Vec::new();
    let mut parts: BTreeMap<Id<ComponentRec>, Vec<Id<Node>>> = BTreeMap::new();
    for node in timeline.in_order() {
        let Some(datum) = DatumRec::held_by(&node.kind) else { continue };
        let refs = qymcad_doc::held_refs(view, datum.id());
        if refs.names().is_empty() {
            continue;
        }
        let body_makers = parts.entry(node.part).or_insert_with(|| makers_of(node.part));
        let makers: Vec<Id<Node>> = refs
            .names()
            .iter()
            .filter_map(|name| {
                body_makers
                    .iter()
                    .copied()
                    .find(|maker| facts.seen_place(BodyRef { node: *maker, slot: BodySlot::OWN }, *name).is_some())
            })
            .collect();
        if !makers.is_empty() {
            reads.push(NamedRead { reader: node.id, makers });
        }
    }
    reads
}
