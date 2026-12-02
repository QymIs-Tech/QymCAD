//! Ids and references: every record is stored under its own id, every id is used once, every structural reference
//! resolves (within its own sketch for the items of a sketch), and no record reads one that stands later in the
//! timeline.

use super::{AnyId, Census, DocView, FaultCode, FaultFacts, FaultPlace, Faults, Id, RecordEntry, SketchRec};

use crate::record::{RefRole, is_sketch_item, raw_of};
use crate::records::{PartBar, RollbackBar};

/// Runs the checks of ids and references.
pub(super) fn check(view: DocView<'_>, entries: &[RecordEntry<'_>], census: &Census, faults: &mut Faults) {
    // asked only by id, every record once: hashed
    let mut first_holder: rustc_hash::FxHashMap<u64, AnyId> = rustc_hash::FxHashMap::default();
    first_holder.reserve(entries.len());
    for entry in entries {
        let id = entry.id();
        if entry.stored != id {
            faults.say(FaultCode::IdMismatch, FaultPlace::Record(entry.stored), FaultFacts::Reference { to: id });
        }
        if let Some(first) = first_holder.get(&raw_of(id)) {
            faults.say(FaultCode::IdTwice, FaultPlace::Record(id), FaultFacts::Reference { to: *first });
        } else {
            first_holder.insert(raw_of(id), id);
        }
        references(entry, census, faults);
    }
    document_references(view, census, faults);
}

/// The sketch a record belongs to as a holder of sketch items: the sketch it lives in, or itself for a sketch.
fn home_of(entry: &RecordEntry<'_>) -> Option<Id<SketchRec>> {
    match entry.id() {
        AnyId::Sketch(sketch) => Some(sketch),
        AnyId::Param(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::Node(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => entry.sketch(),
    }
}

/// The references of one record: structural ones resolve, in the same sketch for sketch items; inputs stand earlier
/// in the timeline than the reader.
fn references(entry: &RecordEntry<'_>, census: &Census, faults: &mut Faults) {
    let holder = entry.id();
    let reader = census.position(holder);
    for reference in entry.refs().refs() {
        let target = reference.id;
        match reference.role {
            RefRole::Structure => match census.home(target) {
                None => {
                    faults.say(FaultCode::Dangling, FaultPlace::Record(holder), FaultFacts::Reference { to: target });
                }
                Some(home) if is_sketch_item(target) && home.sketch() != home_of(entry) => faults.say(
                    FaultCode::ElsewhereInSketch,
                    FaultPlace::Record(holder),
                    FaultFacts::Reference { to: target },
                ),
                Some(_) => {}
            },
            RefRole::Input => {
                if let Some(at) = reader
                    && let Some(read) = census.position(target)
                    && read > at
                {
                    faults.say(FaultCode::ReadsLater, FaultPlace::Record(holder), FaultFacts::Reference { to: target });
                }
            }
        }
    }
}

/// The references the document holds outside its records: the rollback bar, the parts the colours are kept for and
/// the nodes whose bodies are named.
fn document_references(view: DocView<'_>, census: &Census, faults: &mut Faults) {
    let timeline = view.timeline();
    for PartBar { part, bar } in timeline.bars() {
        let part_gone = !census.exists(AnyId::Component(part));
        let node_gone = match bar {
            // a bar after a node names a node of its own part
            RollbackBar::After(node) => (!census.exists(AnyId::Node(node))
                || timeline.node(node).is_some_and(|held| held.part != part))
            .then_some(AnyId::Node(node)),
            RollbackBar::AtStart | RollbackBar::AtEnd => None,
        };
        let gone = node_gone.or(part_gone.then_some(AnyId::Component(part)));
        if let Some(to) = gone {
            faults.say(FaultCode::Dangling, FaultPlace::Document, FaultFacts::Reference { to });
        }
    }
    let colours = view.colours();
    let parts = colours.parts.keys().chain(colours.faces.keys()).chain(colours.triangles.keys());
    for part in parts {
        let to = AnyId::Component(*part);
        if !census.exists(to) {
            faults.say(FaultCode::Dangling, FaultPlace::Document, FaultFacts::Reference { to });
        }
    }
    for body in view.body_marks().bodies() {
        let to = AnyId::Node(body.node);
        if !census.exists(to) {
            faults.say(FaultCode::Dangling, FaultPlace::Document, FaultFacts::Reference { to });
        }
    }
}
