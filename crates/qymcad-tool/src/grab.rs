//! What a press on a thing of the view takes when no tool is in hand: a body clicked takes the gizmo at the point it
//! was clicked, a body or a component dragged takes the drag. The one job owned here: a workbench declares which tool
//! a click or a drag of which kinds takes ([`BodyGrab`]), and the registry answers the take of the workbench worked
//! in ([`crate::Registry::grab`]), so the viewport names no tool and the gizmo is a tool like any other, with its
//! stage, its Enter and its one undo step.

use qymcad_pick::{Hit, WantKind, Wants};

use crate::{Pick, ToolRun};

/// A tool a press on a thing of the view takes with nothing in hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyGrab {
    /// The press.
    pub by: GrabBy,
    /// What of the view it is a press on: a face, an edge or a vertex of a body is a press on the body when the kinds
    /// hold bodies.
    pub wants: Wants,
    /// The tool taken, with its preset; it starts on the press, given to it as its first pick.
    pub tool: ToolRun,
    /// What of the selection the tool is taken with.
    pub hands: GrabHands,
}

/// What of the selection a tool taken by a press of the view starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GrabHands {
    /// Nothing: the press alone is the tool's pick (the gizmo on the body clicked, the drag of a body).
    Nothing,
    /// What was selected, sorted into the slots that take the selection, before the press is given: a press on a thing
    /// selected drags the whole selection (the geometry of a sketch selected and dragged by one of its curves).
    Selection,
}

/// A press on a thing of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum GrabBy {
    /// A click.
    Click,
    /// The start of a drag.
    Drag,
}

impl BodyGrab {
    /// Whether a press on `pick`, on a thing standing as `stands` in the scene ([`qymcad_scene::Standing`]), is a press
    /// on what the grab takes: a grab of the context takes nothing of a neighbour drawn as a ghost around it, as the
    /// picker of its scope does not. Reported behaviour: a click on a part seen in context from inside another stood
    /// the gizmo of a move up on it, and the move refused.
    #[must_use]
    pub fn takes(&self, pick: &Pick, stands: qymcad_scene::Standing) -> bool {
        let in_scope = self.wants.scope.takes(stands);
        let on_body = matches!(pick.on, Hit::Face { .. } | Hit::Edge { .. } | Hit::Corner { .. });
        in_scope && (self.wants.takes(pick.on.kind()) || (on_body && self.wants.takes(WantKind::Body)))
    }
}
