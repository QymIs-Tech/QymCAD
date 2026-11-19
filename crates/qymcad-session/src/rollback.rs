//! STEPS TAKEN BACK WITHOUT A REDO, AND THE EDIT A REBUILD COULD NOT FINISH.
//!
//! [`Session::take_back`] takes back the last step and forgets it: a tool that laid a step on its way and is put
//! down without finishing (the curves a corner cut at a crossing, the corner never cut) leaves the document as it
//! found it, and no redo brings back what the person never finished.
//!
//! THE SESSION RULE OF A REBUILD THAT DID NOT FINISH: a rebuild the person stopped, or one that unwound, takes back the
//! edit it was deriving, as a cancelled command in a professional CAD leaves nothing behind - a recognition cancelled
//! leaves no recognised body in the tree. Only the one edit on top, only when the rebuild ran for it, and only when the
//! revision under it had been derived to its end: a cancelled "rebuild everything" takes back nothing, nor does a stop
//! of a rebuild that was deriving two edits at once. The edit goes to redo, so Redo brings it back, and what was taken
//! back is said on the board in the edit's own words. Otherwise the document stays as it is, and a stopped rebuild does
//! not start again by itself until the document changes (the derived data installed is of the head).

use qymcad_doc::{AnyId, DocRev, UndoOutcome};
use qymcad_notice::{Notice, Source};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_rebuild::RebuildEnd;

use crate::host::StopAsked;
use crate::session::Session;

impl Session {
    /// TAKES BACK THE LAST STEP AND FORGETS IT: the document as it was before the step, and no step to redo. Inside a
    /// sketch it never takes a step from under the sketch ([`UndoOutcome::AtSketchFloor`]); with a gesture open it
    /// drops the gesture, as undo does. Never refused while a document opens: there is nothing to take back then.
    pub fn take_back(&mut self) -> UndoOutcome {
        let taken = self.document_step();
        let was = self.host.history.shown().clone();
        let outcome = self.host.history.take_back();
        if let Some(step) = taken
            && matches!(outcome, UndoOutcome::Undone { .. })
        {
            self.stood_forgotten(step);
        }
        self.moved(&outcome, &was);
        outcome
    }

    /// TAKES BACK THE STEP THAT MADE `made` AND FORGETS IT, only when that step is the last one undo reaches: a step
    /// undone since, or laid on top of it, is not the step the take made, and nothing is taken back. `None` then.
    pub fn take_back_made(&mut self, made: &[AnyId]) -> Option<UndoOutcome> {
        let step = self.host.history.last_step()?;
        let made_by_it =
            !made.is_empty() && made.iter().all(|id| !step.before.view().holds(*id) && step.after.view().holds(*id));
        made_by_it.then(|| self.take_back())
    }

    /// After derived data of a run for `ran_for` was installed: a run derived to its end marks the revision derived; a
    /// run the person stopped, or one that unwound, takes back the edit it was deriving. See the module documentation.
    pub(crate) fn after_rebuild(&mut self, ended: &RebuildEnd, ran_for: DocRev) {
        let asked = std::mem::replace(&mut self.host.stop, StopAsked::No);
        match ended {
            RebuildEnd::Done => {
                // a run with nodes held for a sketch open is no run to its end: the revision is derived once closed
                if self.host.derived.for_doc() == Some(self.host.history.head().rev) && self.host.derived.whole() {
                    self.host.computed = Some(self.host.history.head().key);
                }
            }
            RebuildEnd::Stopped => {
                if asked == StopAsked::ByPerson {
                    self.take_back_unbuilt(ran_for, Unbuilt::Stopped);
                }
            }
            RebuildEnd::Panicked => self.take_back_unbuilt(ran_for, Unbuilt::Unwound),
            RebuildEnd::Failed { .. } => {}
        }
    }

    /// Takes back the edit on top when the rebuild of `ran_for` derived it and the revision under it was derived.
    fn take_back_unbuilt(&mut self, ran_for: DocRev, why: Unbuilt) {
        let history = &self.host.history;
        let head = history.head();
        if history.gesture().is_some() || ran_for != head.rev {
            return;
        }
        let Some(step) = history.last_step() else { return };
        if step.after.key != head.key || Some(step.before.key) != self.host.computed {
            return;
        }
        let outcome = self.undo();
        let UndoOutcome::Undone { name } = outcome else { return };
        let what = Arg::Phrase(Box::new(name.phrase));
        let notice = match why {
            Unbuilt::Stopped => Notice {
                tone: Tone::Warning,
                phrase: Phrase::new(key!("io-rebuild-cancelled-undone")).with("what", what),
            },
            Unbuilt::Unwound => Notice {
                tone: Tone::Error,
                phrase: Phrase::new(key!("session-rebuild-failed-undone")).with("what", what),
            },
        };
        self.board.say(notice, Source::Rebuild);
    }
}

/// Why a rebuild did not derive the edit it ran for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unbuilt {
    /// The person stopped it.
    Stopped,
    /// The job unwound.
    Unwound,
}
