//! What the end of a rebuild says. The one job owned here is "say how a run ended": every end (done, stopped,
//! failed, unwound) gives one [`RebuildReport`], and [`rebuild_said`] turns it into the one notice of the run, with
//! the nodes that failed and the references found by place.

use qymcad_phrase::{Arg, Phrase, Said, Tone, key};
use qymcad_rebuild::{RebuildEnd, RebuildReport};

use crate::Notice;

/// THE NOTICE OF A FINISHED REBUILD: the one rule every end of a rebuild - in the foreground, in the background,
/// cancelled, crashed - goes through before it reaches [`crate::NoticeBoard::say`] with [`crate::Source::Rebuild`],
/// rebound references included, so no end reports less than another. One notice per run: an unwound job, a run that
/// could not start, failed nodes, references found by place, or a stop; `None` for a run that built what it was asked
/// and found nothing to say.
#[must_use]
pub fn rebuild_said(report: &RebuildReport) -> Option<Notice> {
    let said = |tone: Tone, phrase: Phrase| Some(Notice { tone, phrase });
    match &report.ended {
        RebuildEnd::Panicked => return said(Tone::Error, Phrase::new(key!("rebuild-panicked"))),
        RebuildEnd::Failed { refusal } => {
            return said(
                Tone::Error,
                Phrase::new(key!("rebuild-not-run")).with("why", Arg::Phrase(Box::new(refusal.phrase()))),
            );
        }
        RebuildEnd::Done | RebuildEnd::Stopped => {}
    }
    if let [only] = report.failed.as_slice() {
        return said(
            Tone::Warning,
            Phrase::new(key!("rebuild-node-failed")).with("why", Arg::Phrase(Box::new(only.refusal.phrase()))),
        );
    }
    if !report.failed.is_empty() {
        return said(
            Tone::Warning,
            Phrase::new(key!("rebuild-nodes-failed")).with("count", Arg::count(report.failed.len())),
        );
    }
    if report.found_by_place > 0 {
        return said(
            Tone::Warning,
            Phrase::new(key!("rebuild-found-by-place-count")).with("count", Arg::count(report.found_by_place)),
        );
    }
    // a rebuild that built what it was asked says nothing: the released program told no count of the operations
    // built, and the word of the step made ("Done: Dimension") or the tool's own stands alone
    match report.ended {
        // as the released program said a rebuild cancelled: the model shown as it was, how to rebuild it
        RebuildEnd::Stopped => said(Tone::Warning, Phrase::new(key!("io-rebuild-cancelled"))),
        RebuildEnd::Done | RebuildEnd::Failed { .. } | RebuildEnd::Panicked => None,
    }
}
