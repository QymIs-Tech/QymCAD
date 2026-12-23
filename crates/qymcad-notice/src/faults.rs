//! The list of the faults of a document with their notices: what the faults window shows and the fault badge counts.
//!
//! Three sources make the list, each read where it is worked out and nowhere else: the check of the document
//! ([`qymcad_doc::Document::audit`]), the values that have no number ([`qymcad_doc::Evaluation::faults`], a formula
//! that does not evaluate, a number past its limits), and the rebuild ([`Derived`]: a node refused, a node built not
//! wholly as asked, a connector or mate the assembly could not place). The list is remembered by the document's
//! authored content ([`DocKey`]) and the revision of the derived data, so a frame that redraws an unchanged document
//! reads the same list without checking again, and every reader holds the same `Arc`.

use qymcad_doc::Nest;
use std::cmp::Reverse;
use std::sync::Arc;

use qymcad_doc::{
    AnyId, ComponentRec, DocKey, DocState, DocView, Fault, FaultCode, FaultPlace, Grounding, Id, KeptReferrers, Node,
    ValueKey, joint_home, joint_parts,
};
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_rebuild::{Derived, DerivedRev, NodeOutcome};

use crate::Notice;

/// Where a fault of the list comes from, and where a click on its row leads.
#[derive(Clone, Debug, PartialEq)]
pub enum FaultSource {
    /// The check of the document found it.
    Audit {
        /// What is wrong, for a reader that sorts or counts by kind.
        code: FaultCode,
        /// Where it is.
        place: FaultPlace,
    },
    /// A value has no number.
    Value {
        /// The value.
        key: ValueKey,
    },
    /// The rebuild of a node refused it, or built it not wholly as asked.
    Node {
        /// The node.
        node: Id<Node>,
    },
    /// The assembly could not place or solve a record: a connector whose anchor is lost, a mate it cannot solve; or a
    /// component grounded inside a sub-assembly its joints move, which travels with it however grounded.
    Assembly {
        /// The record.
        at: AnyId,
    },
    /// The file the document was opened from held what the current schema has no place for, and it was left out (a
    /// parameter named as a constant of formulas among it). Listed while the document opened from it is open.
    Opened,
}

/// One row of the faults window: what is wrong in words-to-be with its tone, and where it comes from.
#[derive(Clone, Debug, PartialEq)]
pub struct FaultRow {
    /// What the row says.
    pub notice: Notice,
    /// Where it comes from, so a click leads there.
    pub source: FaultSource,
}

impl FaultRow {
    fn of_audit(fault: &Fault) -> FaultRow {
        FaultRow { notice: Notice::of(fault), source: FaultSource::Audit { code: fault.code, place: fault.at } }
    }
}

/// What a remembered list was worked out for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asked {
    key: DocKey,
    derived: DerivedRev,
}

/// The fault list of the document last asked, by the key of its authored content and the revision of its derived data.
#[derive(Clone, Debug, Default)]
pub struct FaultCache {
    /// What the rows were worked out for; `None` before the first ask.
    asked: Option<Asked>,
    /// Its rows.
    rows: Arc<Vec<FaultRow>>,
    /// The rows of the check of the document last asked, by the key of its authored content: the check walks every
    /// record (the bytes of a file an import embeds among them), and derived data solved anew on every frame of a
    /// drag asks the list again for a document whose content is the same.
    audited: Option<Audited>,
    /// Who names whom in the sketches, for the check of the next revision ([`qymcad_doc::Document::audit_since`]).
    referrers: KeptReferrers,
}

impl FaultCache {
    /// The rows of the check of the document `state` holds: those kept for its content; else what the step wrote,
    /// checked since the revision kept where that one has no fault, and the whole document otherwise.
    fn audit(&mut self, state: &DocState) -> &[FaultRow] {
        let audited = match self.audited.take() {
            Some(kept) if kept.state.key == state.key => kept,
            before => {
                let found = match before.filter(|before| before.rows.is_empty()) {
                    Some(sound) => state.doc.audit_since(&sound.state.doc, &self.referrers),
                    None => state.doc.audit(),
                };
                Audited { state: state.clone(), rows: found.iter().map(FaultRow::of_audit).collect() }
            }
        };
        &self.audited.insert(audited).rows
    }
}

/// The rows of the check of one revision, and the revision: the next is checked by what was written since where this
/// one has no fault.
#[derive(Clone, Debug)]
struct Audited {
    state: DocState,
    rows: Vec<FaultRow>,
}

/// Every fault of the document `state` holds and of the rebuild `derived` made of it, with its notice, heaviest first
/// and otherwise in the order: what opening the file left out (`opened`, the notices of the session's opening), the
/// check of the document, the values, the nodes in the order of their ids, the assembly. The count of rows is the count of the faults: the badge and the window read the same list.
///
/// A rebuild row is listed only for a node or record the document still holds: derived data of an older revision may
/// still be installed while the rebuild of the head runs. A document whose authored content and derived data are the
/// ones last asked gets the remembered list back.
pub fn faults(state: &DocState, derived: &Derived, opened: &[Notice], cache: &mut FaultCache) -> Arc<Vec<FaultRow>> {
    let asked = Asked { key: state.key, derived: derived.rev() };
    if cache.asked == Some(asked) {
        return Arc::clone(&cache.rows);
    }
    let view = state.view();
    let mut rows: Vec<FaultRow> =
        opened.iter().map(|notice| FaultRow { notice: notice.clone(), source: FaultSource::Opened }).collect();
    rows.extend(cache.audit(state).iter().cloned());
    for (key, fault) in state.evaluation.faults() {
        rows.push(FaultRow { notice: Notice::of(fault), source: FaultSource::Value { key: key.clone() } });
    }
    for (node, made) in derived.nodes() {
        if view.node(*node).is_none() {
            continue;
        }
        let source = FaultSource::Node { node: *node };
        match &made.outcome {
            NodeOutcome::Failed { refusal, kept: _ } => {
                rows.push(FaultRow { notice: Notice::of(refusal), source: source.clone() });
            }
            NodeOutcome::Built | NodeOutcome::Unbuilt { .. } | NodeOutcome::Suppressed | NodeOutcome::PastBar => {}
        }
        for note in &made.notes {
            rows.push(FaultRow { notice: Notice::of(note), source: source.clone() });
        }
    }
    for fault in &derived.assembly().faults {
        if view.holds(fault.at) {
            rows.push(FaultRow { notice: Notice::of(&fault.refusal), source: FaultSource::Assembly { at: fault.at } });
        }
    }
    for component in grounded_inside_moving(view) {
        let name = qymcad_doc::display_name_arg(&view, AnyId::Component(component));
        let phrase = Phrase::new(key!("asm-grounded-inside-moving")).with("part", name);
        rows.push(FaultRow {
            notice: Notice { tone: Tone::Warning, phrase },
            source: FaultSource::Assembly { at: AnyId::Component(component) },
        });
    }
    rows.sort_by_key(|row| Reverse(row.notice.tone));
    cache.rows = Arc::new(rows);
    cache.asked = Some(asked);
    Arc::clone(&cache.rows)
}

/// THE COMPONENTS GROUNDED INSIDE A MOVING SUB-ASSEMBLY: a grounded component with a free ancestor (below the root)
/// that a joint moves in its parent - one living in that parent and joining a component inside the ancestor.
/// Grounding holds a component in its own assembly only, so it travels with the sub-assembly. Measured: a frame part
/// grounded inside the beam of a gantry travelled 100 mm with it. Not forbidden - a unit is assembled on its own so -
/// but said, so a person knows the word "grounded" does not hold it in the world: in the list of faults and under the
/// grounding list of the panel of mates.
#[must_use]
pub fn grounded_inside_moving(view: DocView<'_>) -> Vec<Id<ComponentRec>> {
    let root = view.root();
    let tree = view.components();
    let mut movers: Vec<Movers> = Vec::new();
    for joint in view.joints().iter() {
        if let Some(home) = joint_home(view, joint) {
            movers.push(Movers { home, parts: joint_parts(view, joint) });
        }
    }
    let moved = |above: &ComponentRec| {
        above.grounding == Grounding::Free
            && movers.iter().any(|m| {
                Some(m.home) == above.parent
                    && m.parts.iter().any(|part| tree.within(Nest { inner: *part, outer: above.id }))
            })
    };
    tree.store()
        .iter()
        .filter(|c| c.id != root && c.grounding == Grounding::Grounded)
        .filter(|c| tree.ancestry(c.id).iter().skip(1).filter(|a| **a != root).filter_map(|a| tree.get(*a)).any(&moved))
        .map(|c| c.id)
        .collect()
}

/// The components a joint joins and the assembly it lives in.
struct Movers {
    home: Id<ComponentRec>,
    parts: Vec<Id<ComponentRec>>,
}
