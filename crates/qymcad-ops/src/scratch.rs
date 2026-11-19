//! The check of a request whose later part reads what an earlier part writes: the writes run on a scratch history made
//! from a copy of the document, and the refusal they meet is the request's. The one job owned here; a request with
//! names (`crate::named`) and a batch (`crate::batch`) both ask it.

use std::num::NonZeroU16;

use qymcad_doc::{
    Committed, DocState, DocView, Edit, History, OpName, Refusal, RunBody, Settle, SpecSource, UndoCap, ValueKey,
};
use qymcad_value::ValueSpec;

use crate::{CheckCtx, Specs};

/// What a scratch history starts from: a document shown, or a revision checked, whose evaluation and key it takes as
/// they stand ([`History::from_state`]).
pub(crate) enum ScratchFrom<'v> {
    /// The document a view shows, worked out again.
    View(DocView<'v>),
    /// A revision, taken as it stands.
    Revision(&'v DocState),
}

impl<'v> From<DocView<'v>> for ScratchFrom<'v> {
    fn from(view: DocView<'v>) -> ScratchFrom<'v> {
        ScratchFrom::View(view)
    }
}

impl<'v> From<&CheckCtx<'v>> for ScratchFrom<'v> {
    fn from(ctx: &CheckCtx<'v>) -> ScratchFrom<'v> {
        ctx.revision().map_or(ScratchFrom::View(ctx.view), ScratchFrom::Revision)
    }
}

/// The next id a scratch of a check starts its allocator at: none of its own, so its ids start past every id of the
/// document, which is all a check of a request reads them by.
const PAST_THE_DOCUMENT: u64 = 1;

/// Runs `body` on a scratch history made from the document `from` stands for, under the step name `name`, and
/// answers its refusal, or the refusal of the scratch's own commit (a debug build audits the draft); the scratch is
/// dropped, the document is not touched. The scratch is not settled: what a check reads is the records and their
/// values. The settle lays the records a count drives (copies of a pattern, sides of a polygon), which a check of a
/// count lays itself before the commit audits them ([`crate::value_ops`]).
pub(crate) fn on_scratch<'v>(
    from: impl Into<ScratchFrom<'v>>,
    name: OpName,
    body: &mut RunBody<'_, ()>,
) -> Option<Refusal> {
    scratch_run(from, name, body).err()
}

/// What a scratch run came to: the revision it began on and the revision its commit made, with its evaluation (`None`
/// where the body changed nothing). A check that reads the numbers the write leaves reads them here, worked out once
/// by the commit.
pub(crate) struct Scratched {
    /// The revision the scratch began on.
    pub(crate) began: DocState,
    /// The revision the commit made.
    pub(crate) now: Option<DocState>,
}

/// Runs `body` on a scratch history as [`on_scratch`] does, and answers what it came to.
///
/// # Errors
///
/// The refusal of the body or of the scratch's own commit.
pub(crate) fn scratch_run<'v>(
    from: impl Into<ScratchFrom<'v>>,
    name: OpName,
    body: &mut RunBody<'_, ()>,
) -> Result<Scratched, Refusal> {
    let cap = UndoCap { steps: NonZeroU16::MIN };
    let mut scratch = match from.into() {
        ScratchFrom::View(view) => History::new(view.doc().clone(), cap, &Specs),
        ScratchFrom::Revision(state) => History::from_state(state, PAST_THE_DOCUMENT, cap),
    };
    let began = scratch.head().clone();
    let now = match scratch.run(name, &Unsettled, body)?.committed {
        Committed::Step { state, .. } => Some(state),
        Committed::Unchanged => None,
    };
    Ok(Scratched { began, now })
}

/// The settle of a scratch history: nothing to settle, the values judged by [`Specs`].
struct Unsettled;

impl SpecSource for Unsettled {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        Specs.spec(view, key)
    }
}

impl Settle for Unsettled {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}
