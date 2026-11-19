//! What a tool asks of the operations without holding the session: whether a request may run, and what it would make.
//!
//! The session implements [`OpDoor`] over its head revision, its kernel and its solvers; a tool, a field and the bar
//! that shows Apply hold only `&dyn OpDoor`. [`OpDoor::check`] is [`crate::Operation::refusal`] of the request against
//! the head, so a field turns red for exactly what Apply would refuse. [`OpDoor::preview`] runs the same work on
//! copies (a kernel trial, a gesture of the history) and lands nothing.
//!
//! The session implements [`ClipDoor`] over its clipboard: a tool that pastes reads what the clipboard holds and has
//! the clipboard build the paste, so a paste from a tool and a paste from the menu are one request. A tool that copies
//! or cuts makes a [`crate::ClipRequest`], judged by [`crate::clip_refusal`] as the session's clipboard door judges it.

use qymcad_doc::{ComponentRec, FeatureCode, FeatureField, Id, Refusal, SketchRec};
use qymcad_kernel_port::TrialOutcome;
use qymcad_math::Point2;

use crate::{GeomClip, OpRequest};

/// The door a tool asks: the check and the preview of a request, never the write.
pub trait OpDoor {
    /// Why `request` may not run against the document as it stands, or `None` when it may.
    fn check(&self, request: &OpRequest) -> Option<Refusal>;

    /// What `request` would make, worked out on copies.
    fn preview(&self, request: &OpRequest) -> Preview;

    /// Whether a node of the kind `code` holds the number `field` under some choice of its own: the schema of the
    /// kinds, asked by whoever declares a field of a kind without the crate at hand (a plugin across its boundary).
    /// The answer is the operations' own table ([`crate::kind_holds`]) for every door, so it has one body.
    fn kind_holds(&self, code: FeatureCode, field: FeatureField) -> bool {
        crate::kind_holds(code, field)
    }
}

/// THE BODY A TRIAL WOULD LAND, as a preview shows it: the trial's body with its notes, and the triangles of the faces
/// of it the node adds - those the body it works on does not have, by name - which the preview fills (the released
/// preview filled the triangles of a command's new faces, `new_faces`). A node that makes a body from nothing adds
/// every face of it. The triangles are laid once, when the trial lands, and shared with every frame that draws them.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewBody {
    /// The trial's body and notes.
    pub trial: TrialOutcome,
    /// The triangles of the faces it adds, where the body stands in its part.
    pub fresh: std::sync::Arc<[qymcad_mesh::Triangle3]>,
    /// Where the part the body lands in stands in the world: the trial's body and triangles are laid in the frame of
    /// the part, and drawn placed by this. Reported behaviour: in a part moved in an assembly, the preview of a feature
    /// was drawn where the part would stand unmoved.
    pub world: qymcad_math::Placement,
}

/// What a preview of a request shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Preview {
    /// The request may not run: nothing to show, and why.
    Refused(Refusal),
    /// The trial is running, or what it reads is not built yet; a later frame asks again.
    Pending,
    /// The body the kernel trial would land, with its notes and the faces the node adds.
    Body(PreviewBody),
    /// The change is shown as the pending revision of a gesture (a sketch edit, a value tried, a placement): the view
    /// draws the document the history shows.
    Shown,
    /// The request changes nothing that can be seen before it runs (a rename, a delete): its inputs are drawn only.
    Nothing,
}

/// What a tool reads of the clipboard without holding the session.
pub trait ClipDoor {
    /// The sketch geometry the clipboard holds, when it holds sketch geometry: what a paste tool draws under the
    /// pointer before the click that lays it.
    fn geometry(&self) -> Option<&GeomClip>;

    /// The paste of the sketch geometry the clipboard holds into the sketch `into`, its base point landing at `at`,
    /// copied or cut as it was taken. `None` when the clipboard holds no sketch geometry.
    fn paste_geometry(&self, into: Id<SketchRec>, at: Point2) -> Option<OpRequest>;

    /// The paste of the components the clipboard holds into the assembly `into`, all of them in one request. `None`
    /// when the clipboard holds no components.
    fn paste_components(&self, into: Id<ComponentRec>) -> Option<OpRequest>;
}

/// A clipboard that holds nothing: every paste is `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NothingHeld;

impl ClipDoor for NothingHeld {
    fn geometry(&self) -> Option<&GeomClip> {
        None
    }

    fn paste_geometry(&self, _into: Id<SketchRec>, _at: Point2) -> Option<OpRequest> {
        None
    }

    fn paste_components(&self, _into: Id<ComponentRec>) -> Option<OpRequest> {
        None
    }
}
