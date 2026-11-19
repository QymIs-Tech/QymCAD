//! What the doors of the session answer: the outcome of a run or a gesture, the steps of a gesture, the changes of the
//! sketch scope and of the active context, and what a tick of the session did.
//!
//! Every answer is typed: a refusal comes back as the [`Refusal`] the operation's own check gave, so a tool shows the
//! words the edit door would have said, and nothing is a `bool`.

use qymcad_doc::{AnyId, ComponentRec, Id, OpName, Refusal, SketchRec};
use qymcad_jobs::RunningView;
use qymcad_ops::{ContextPath, OpRequest};
use qymcad_phrase::{Phrase, Said, Tone, key};

/// What a run of the edit door, or a step of a gesture, did.
#[derive(Clone, Debug, PartialEq)]
pub enum OpOutcome {
    /// One undo step was made.
    Done {
        /// Its name.
        name: OpName,
        /// The records it made, for the selection and the tree that follow.
        made: Vec<AnyId>,
    },
    /// The document did not change: no step.
    Unchanged,
    /// A gesture shows its pending revision; the step is made when it finishes.
    Pending,
    /// It was refused; nothing changed.
    Refused(Refusal),
    /// A document is being opened: nothing runs on the one about to be replaced.
    Busy,
}

/// One step of a gesture: a drag, a value tried while typed, a joint being edited.
#[derive(Clone, Debug, PartialEq)]
pub enum GestureStep {
    /// The gesture begins with this request, applied at once to the head.
    Begin(OpRequest),
    /// The whole request again, applied to the revision the gesture began on.
    Update(OpRequest),
    /// One step from where the gesture began to its last update.
    Finish,
    /// The gesture is dropped: the head is as it was when it began.
    Cancel,
}

/// A change of the sketch scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchScopeChange {
    /// Undo now walks the steps of this sketch only.
    Enter(Id<SketchRec>),
    /// The steps of the sketch fold into one.
    Leave,
}

/// A change of the active context: the assembly or part the person works in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextChange {
    /// Into a component standing directly in the active one (at the root: in the root).
    Enter(Id<ComponentRec>),
    /// Out to the parent of the active component.
    Leave,
    /// To this path, every component of it standing in the one before.
    To(ContextPath),
}

/// What a change of the active context did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Navigated {
    /// The context moved; the document and its history did not.
    Moved,
    /// The context stayed where it was, and why.
    Stayed(NavRefused),
}

/// Why the active context did not move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavRefused {
    /// The component is not in the document.
    Gone {
        /// The component asked.
        component: Id<ComponentRec>,
    },
    /// The component does not stand directly in the active one.
    NotHere {
        /// The component asked.
        component: Id<ComponentRec>,
    },
    /// The context is the root already; there is nothing to leave.
    AtRoot,
}

impl Said for NavRefused {
    fn phrase(&self) -> Phrase {
        match self {
            NavRefused::Gone { .. } => Phrase::new(key!("session-context-gone")),
            NavRefused::NotHere { .. } => Phrase::new(key!("session-context-not-here")),
            NavRefused::AtRoot => Phrase::new(key!("session-context-at-root")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            NavRefused::Gone { .. } | NavRefused::NotHere { .. } | NavRefused::AtRoot => Tone::Refusal,
        }
    }
}

/// What a tick of the session did: how many jobs landed, and what still runs. The window repaints while something runs
/// or something landed, and holds its input while a job of [`qymcad_jobs::Presence::Barrier`] runs.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    /// The jobs that landed in this tick.
    pub landed: usize,
    /// The jobs still running.
    pub running: Vec<RunningView>,
    /// What the turn of the view asks of the window: a frame more while it turns, the scene framed when it arrives at
    /// a standard view (as the released turn framed it on arrival), nothing at rest.
    pub view: qymcad_view::Repaint,
}
