//! The draft of a tool laid in the document itself while the tool is in hand: a gesture of the session
//! ([`crate::PreviewKind::Gesture`]). The drawing follows every change of the draft; a drag of the geometry of a
//! sketch has the solver carry what is tied to the points dragged, frame by frame, as it will land. The one job owned
//! here: the steps of that gesture the host asks the frame for ([`GestureJob`]) and whether the tool in hand holds one
//! open, so a gesture is begun once, moved on every change of the draft, finished by the Apply (one undo step from
//! where it began) and given back by a put-down.

use super::{ApplyJob, PreviewJob};
use crate::Gesture;

/// A step of the gesture of the tool in hand, for the frame to hand to the session's gesture door.
#[derive(Clone, Debug, PartialEq)]
pub enum GestureJob {
    /// The draft laid in the document: the answer comes back as [`crate::ToolEvent::Previewed`], the document shown
    /// being the answer ([`qymcad_ops::Preview::Shown`]), or the refusal.
    Show(GestureShow),
    /// The draft laid once more and the gesture finished: one undo step from where it began. The answer comes back as
    /// [`crate::ToolEvent::Applied`].
    Finish(ApplyJob),
    /// The gesture dropped: the document is as it was when it began.
    Cancel,
}

/// The draft shown in the document, and whether the gesture begins with it.
#[derive(Clone, Debug, PartialEq)]
pub struct GestureShow {
    /// The draft, and the ticket its answer comes back under.
    pub job: PreviewJob,
    /// Whether this is the first draft of the gesture or the gesture moving on.
    pub step: GestureStage,
}

/// Whether a draft shown in the document begins the gesture or moves it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GestureStage {
    /// The first draft: the gesture begins with it.
    Begins,
    /// A later draft: the whole request again, laid over where the gesture began.
    Moves,
}

/// Whether the tool in hand holds a gesture of the session open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum Gesturing {
    /// None: the next draft shown begins one.
    #[default]
    Closed,
    /// One is open: the next draft moves it on, a put-down drops it.
    Open,
}

/// Whether the tool in hand is in a drag of the view it took the press of: from the press that began it to its
/// release. A tool whose preview is [`crate::PreviewKind::InputsOrTrail`] lays its draft through a gesture only then,
/// and an action does not apply at once until the release.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum InDrag {
    /// No drag of the tool runs.
    #[default]
    No,
    /// A drag runs: the button is still held.
    Yes,
}

impl InDrag {
    /// Whether a drag of the tool runs after a pick with `gesture`: from the press that begins it to its release; a
    /// click is no drag, a step of the pointer leaves it as it was.
    pub(super) fn after(self, gesture: Gesture) -> InDrag {
        match gesture {
            Gesture::DragBegin => InDrag::Yes,
            Gesture::DragEnd | Gesture::Click => InDrag::No,
            Gesture::DragStep | Gesture::Rest | Gesture::Frame { .. } => self,
        }
    }
}
