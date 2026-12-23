//! What the check of a revision found, kept with it for the check of the next.

use std::sync::Arc;

use crate::record::Between;
use crate::{Document, Fault, KeptReferrers};

/// The faults of a revision, and who names whom in its sketches.
#[derive(Clone)]
pub(super) struct Audited {
    /// The faults.
    pub(super) faults: Arc<[Fault]>,
    referrers: KeptReferrers,
}

impl Audited {
    /// The check of the whole of `doc`.
    pub(super) fn whole(doc: &Document) -> Audited {
        Audited { faults: doc.audit().into(), referrers: KeptReferrers::default() }
    }

    /// The check of a document after a step on the one this check is of: by what the step wrote where that one has no
    /// fault, else whole.
    pub(super) fn after(&self, between: Between<'_, Document>) -> Audited {
        let Between { was, now } = between;
        let faults = if self.faults.is_empty() { now.audit_since(was, &self.referrers) } else { now.audit() };
        Audited { faults: faults.into(), referrers: self.referrers.clone() }
    }
}
