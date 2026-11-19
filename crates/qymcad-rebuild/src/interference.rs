//! THE INTERFERENCE CHECK of an assembly: which bodies of different parts go into each other. The one job owned here
//! is "say what clashes in an assembly at a revision": the bodies are the export set of the assembly (shown,
//! unconsumed, each where the solved assembly puts it), the kernel measures them by its one clash question
//! ([`Question::Clashes`]), and the answer is remembered by the revision of the document and of the derived data it
//! was asked at, so it is asked once per revision and only when the person asks for it.
//!
//! It is asked on demand and never by the pass: a pairwise boolean of every body is expensive, and most revisions
//! are never looked at for clashes. A body whose exact shape is only in the bundle is not measured as nothing: the
//! answer says which bodies are still coming, and the caller wants them ([`crate::Rebuilder::want`]).

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_doc::{ComponentRec, DocRev, DocState, Id};
use qymcad_kernel_port::{
    Answer, BodyKey as KernelKey, KernelRefusal, OpKind, Overlap, PartKey, PlacedBody, Question, RefusalReason,
};

use crate::{AskAnswer, BodyKey, Derived, DerivedRev, ExportShape, ExportTarget, KernelHost, ShapeHeld, export_set};

/// Two bodies of different parts that go into each other, or that the kernel could not measure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interference {
    /// One body.
    pub first: BodyKey,
    /// The other.
    pub second: BodyKey,
    /// How much they share.
    pub overlap: Overlap,
}

/// The clashes of one assembly at one revision.
#[derive(Clone, Debug, PartialEq)]
pub struct Interferences {
    /// The assembly.
    pub assembly: Id<ComponentRec>,
    /// The revision of the document it was asked at.
    pub doc: DocRev,
    /// The revision of the derived data it was asked at.
    pub derived: DerivedRev,
    /// Every pair that goes into each other, in the order the kernel gave them.
    pub pairs: Vec<Interference>,
}

/// What asking for the clashes of an assembly gave.
#[derive(Clone, Debug, PartialEq)]
pub enum InterferenceAnswer {
    /// The clashes, measured at this revision or remembered from an earlier ask at it.
    Found(Arc<Interferences>),
    /// A job holds the kernel; ask again on a later frame.
    Busy,
    /// Some bodies of the assembly have their exact shape only in the bundle; want them and ask again.
    NotReady {
        /// The bodies still coming.
        waiting: Vec<BodyKey>,
    },
    /// The kernel refused the question.
    Refused(KernelRefusal),
}

/// What an interference check reads: the revision, the derived data of it, the kernel and the assembly asked about.
#[derive(Clone, Copy)]
pub struct InterferenceAsk<'a> {
    /// The revision of the document.
    pub state: &'a DocState,
    /// Its derived data.
    pub derived: &'a Derived,
    /// The document's kernel, asked without waiting.
    pub kernel: &'a KernelHost,
    /// The assembly whose parts are checked against each other.
    pub assembly: Id<ComponentRec>,
}

/// The clashes remembered, one answer per assembly, each for the revision it was asked at.
#[derive(Clone, Debug, Default)]
pub struct InterferenceMemo {
    held: BTreeMap<Id<ComponentRec>, Arc<Interferences>>,
}

impl InterferenceMemo {
    /// A memo holding nothing.
    #[must_use]
    pub fn new() -> InterferenceMemo {
        InterferenceMemo::default()
    }

    /// The clashes of `assembly` last measured, whatever revision they were measured at: what is shown while the
    /// kernel is busy.
    #[must_use]
    pub fn last(&self, assembly: Id<ComponentRec>) -> Option<Arc<Interferences>> {
        self.held.get(&assembly).cloned()
    }
}

/// THE CLASHES of the parts of `ask.assembly` at the revision `ask.state` and its derived data, measured by the kernel
/// once per revision and remembered in `memo`.
pub fn interference(ask: &InterferenceAsk<'_>, memo: &mut InterferenceMemo) -> InterferenceAnswer {
    let at_doc = ask.state.rev;
    let at_derived = ask.derived.rev();
    if let Some(held) = memo.held.get(&ask.assembly).filter(|h| h.doc == at_doc && h.derived == at_derived) {
        return InterferenceAnswer::Found(Arc::clone(held));
    }
    let view = ask.state.view();
    let set = export_set(&view, ask.derived, ExportTarget::Component(ask.assembly));
    let mut waiting = Vec::new();
    let mut placed: Vec<PlacedBody> = Vec::new();
    let mut back: BTreeMap<KernelKey, BodyKey> = BTreeMap::new();
    for item in set.items.iter().filter(|i| i.shape == ExportShape::Exact) {
        if ask.derived.body(item.body).is_some_and(|b| b.shape == ShapeHeld::BlobOnly) {
            waiting.push(item.body);
            continue;
        }
        let Ok(key) = item.body.kernel() else { continue };
        back.insert(key, item.body);
        placed.push(PlacedBody { body: key, part: PartKey::from_bits(item.owner.raw()), place: item.world });
    }
    if !waiting.is_empty() {
        return InterferenceAnswer::NotReady { waiting };
    }
    let pairs = if placed.len() < 2 {
        Vec::new()
    } else {
        match ask.kernel.ask_if_free(&Question::Clashes { bodies: placed }) {
            AskAnswer::Answer(Answer::Clashes(clashes)) => clashes
                .into_iter()
                .filter_map(|c| {
                    Some(Interference {
                        first: *back.get(&c.first)?,
                        second: *back.get(&c.second)?,
                        overlap: c.overlap,
                    })
                })
                .collect(),
            AskAnswer::Answer(_) => {
                return InterferenceAnswer::Refused(KernelRefusal {
                    op: OpKind::Ask,
                    reason: RefusalReason::KernelFault,
                });
            }
            AskAnswer::Busy => return InterferenceAnswer::Busy,
            AskAnswer::NotReady => return InterferenceAnswer::NotReady { waiting: Vec::new() },
            AskAnswer::Refused(refusal) => return InterferenceAnswer::Refused(refusal),
        }
    };
    let found = Arc::new(Interferences { assembly: ask.assembly, doc: at_doc, derived: at_derived, pairs });
    memo.held.insert(ask.assembly, Arc::clone(&found));
    InterferenceAnswer::Found(found)
}
