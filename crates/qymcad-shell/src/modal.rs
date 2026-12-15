//! THE ONE MODAL STACK. Every reason that holds the person's input is one entry; the top one alone answers. The stack
//! is drawn once a frame as the toolkit's modal layers, bottom to top, so a click anywhere outside the top one lands on
//! its barrier and reaches nothing under it - not a panel, not the view, not a dialog lower in the stack.

/// A REASON THAT HOLDS INPUT and is not a dialog.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub enum ModalWait {
    /// The system's file chooser is open: the program waits for its answer.
    FileChooser,
    /// The next key chord is being captured for a hotkey.
    KeyCapture {
        /// The modeless window that waits for it and alone reads the keys of the frame.
        window: crate::dialog::DialogId,
    },
    /// Work the person waits for is running (a document read, a file brought in or written): the whole window is
    /// held and the program says the work over it. Quiet work in the background holds nothing and is not here.
    Work,
}

/// WHY THE PERSON'S INPUT IS HELD.
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub enum ModalReason {
    /// A modal dialog is open.
    Dialog(crate::dialog::DialogId),
    /// A wait that is not a dialog.
    Wait(ModalWait),
}

/// Hold or release the person's input for a wait. Holding twice holds once; releasing what is not held changes
/// nothing - the state asked for is the state reached either way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ModalChange {
    /// Put the wait on top of the stack.
    Begin(ModalWait),
    /// Take the wait off the stack, wherever it stands.
    End(ModalWait),
}

/// THE STACK, bottom first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModalStack {
    reasons: Vec<ModalReason>,
}

impl ModalStack {
    /// The reasons, bottom first.
    #[must_use]
    pub fn reasons(&self) -> &[ModalReason] {
        &self.reasons
    }

    /// The reason on top: the only one that answers.
    #[must_use]
    pub fn top(&self) -> Option<&ModalReason> {
        self.reasons.last()
    }

    /// Is nothing holding the input?
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.reasons.is_empty()
    }

    pub(crate) fn push(&mut self, reason: ModalReason) {
        if !self.reasons.contains(&reason) {
            self.reasons.push(reason);
        }
    }

    pub(crate) fn remove(&mut self, reason: &ModalReason) {
        self.reasons.retain(|held| held != reason);
    }

    pub(crate) fn change(&mut self, change: ModalChange) {
        match change {
            ModalChange::Begin(wait) => self.push(ModalReason::Wait(wait)),
            ModalChange::End(wait) => self.remove(&ModalReason::Wait(wait)),
        }
    }
}
