//! UNDO AND REDO of the session: the step taken back or brought back, and what the selection, the context and the
//! rebuild do after it.

use qymcad_doc::{DocState, OpName, UndoOutcome};
use qymcad_notice::{Notice, Source};
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};

use crate::session::Session;

impl Session {
    /// Takes back the last step the scope reaches; with a gesture open, drops the gesture.
    pub fn undo(&mut self) -> UndoOutcome {
        let taken = self.document_step();
        let was = self.host.history.shown().clone();
        let outcome = self.host.history.undo();
        if let Some(step) = taken
            && matches!(outcome, UndoOutcome::Undone { .. })
        {
            self.stood_undone(step);
        }
        self.moved(&outcome, &was);
        self.say_moved(&outcome);
        outcome
    }

    /// Brings back the last step taken back; with a gesture open, drops the gesture.
    pub fn redo(&mut self) -> UndoOutcome {
        let held = self.host.context.clone();
        let was = self.host.history.shown().clone();
        let outcome = self.host.history.redo();
        if let UndoOutcome::Redone { .. } = outcome {
            self.stood_redone(held);
        }
        self.moved(&outcome, &was);
        self.say_moved(&outcome);
        outcome
    }

    /// What an undo or a redo the person asked says, as the released window said it: the step taken back or brought
    /// back by its name, and a refusal at the first step of an open sketch, whose steps under it are not the sketch's.
    fn say_moved(&mut self, outcome: &UndoOutcome) {
        let named = |key: Key, name: &OpName| Notice {
            tone: Tone::Info,
            phrase: Phrase::new(key).with("what", Arg::Phrase(Box::new(name.phrase.clone()))),
        };
        let notice = match outcome {
            UndoOutcome::Undone { name } => named(key!("session-undone"), name),
            UndoOutcome::Redone { name } => named(key!("session-redone"), name),
            UndoOutcome::AtSketchFloor => {
                Notice { tone: Tone::Refusal, phrase: Phrase::new(key!("session-sketch-undo-floor")) }
            }
            UndoOutcome::Nothing | UndoOutcome::GestureDropped { .. } => return,
        };
        self.board.say(notice, Source::Document);
    }

    /// After undo or redo: records may have come or gone, so the selection and the context are revalidated, and the
    /// rebuild derives the revision brought back (memoised bodies are reused; the assembly is solved again).
    ///
    /// A revision taken back or brought back may be laid too ([`crate::lay`]): the step it is of was left before its
    /// rebuild landed. A gesture dropped moves no step: the head is the one the gesture was begun on, and a lay due
    /// for it stays due.
    pub(crate) fn moved(&mut self, outcome: &UndoOutcome, was: &DocState) {
        match outcome {
            UndoOutcome::Undone { .. } | UndoOutcome::Redone { .. } => {
                self.host.lay_for = Some(self.host.history.head().rev);
                // every trial and every count running is of the step left, those of a request applied among them: none
                // of them holds the kernel before the rebuild of the step shown
                self.host.trials.applied_no_more();
                let counts = self.counts_let_go();
                self.stop_trials(counts);
                self.let_trials_go();
                self.follow_moved(was);
            }
            UndoOutcome::GestureDropped { .. } => self.follow_moved(was),
            UndoOutcome::Nothing | UndoOutcome::AtSketchFloor => {}
        }
    }

    /// The gesture is gone, the selection and the context revalidated, and the rebuild follows what is shown now.
    fn follow_moved(&mut self, was: &DocState) {
        self.host.gesture = None;
        self.revalidate(was);
        self.host.rebuilder.follow(self.host.history.shown());
    }
}
