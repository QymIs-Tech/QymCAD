//! THE QUESTION BEFORE A TIED COMPONENT IS MOVED BY HAND: a part whose sketch stands on a face of another part, or
//! whose axis lies along an edge of another part, designed in context, cannot be moved alone without leaving that
//! geometry - so a move of it by the gizmo or a drag is held, the tool is told the move waits for the answer, and the
//! person is told what each part moved is tied to and asked "Unlink?". Yes breaks every such reference of every part
//! the move takes ([`qymcad_ops::ties_of`]): what read the face or the edge is frozen on a datum plane or axis where
//! the geometry was, and the move runs, one undo step with the breaks. No leaves the parts where they were. The one
//! job owned here: which moves are held, and what the answer does.

use qymcad_doc::{ComponentRec, ExternalRefRec, Id, Refusal, RefusalPlace};
use qymcad_ops::{AssemblyOp, Batch, BatchStep, OpRequest, StepDoes};
use qymcad_phrase::{Phrase, key};
use qymcad_shell::{DialogId, ShellRequest};
use qymcad_tool::{ApplyOutcome, ApplyRequest};

use super::Program;
use crate::ask::YesNo;
use crate::panels::dialogs::UNLINK;

/// A move held for the answer: the request and the references that tie the parts it moves.
#[derive(Clone, Debug)]
pub(crate) struct Unlinking {
    /// The move as the tool asked it.
    pub(crate) request: OpRequest,
    /// The references that tie the parts it moves, each held by one of them ([`ExternalRefRec::consumer`]).
    pub(crate) ties: Vec<Id<ExternalRefRec>>,
}

/// THE MOVE HELD for the question, or `None` for a request that moves no tied component: the question is opened and
/// the tool is answered with the words that the move waits for it, the parts staying where they were until the person
/// says yes.
pub(crate) fn held(program: &mut Program, request: &ApplyRequest) -> Option<ApplyOutcome> {
    let ApplyRequest::Operation(request) = request else { return None };
    let doc = program.world.session.read().doc();
    let mut ties: Vec<Id<ExternalRefRec>> = Vec::new();
    for tie in moved(request).into_iter().flat_map(|component| qymcad_ops::ties_of(doc, component)) {
        if !ties.contains(&tie) {
            ties.push(tie);
        }
    }
    if ties.is_empty() {
        return None;
    }
    program.hand.unlinking = Some(Unlinking { request: request.clone(), ties });
    program.hand.shell_asks.push(ShellRequest::Open(DialogId::new(UNLINK)));
    Some(ApplyOutcome::Refused(Refusal::said(Phrase::new(key!("unlink-asked")), RefusalPlace::Whole)))
}

/// The components a request moves by hand: the one placed, or every one a pull of a mechanism puts.
fn moved(request: &OpRequest) -> Vec<Id<ComponentRec>> {
    match request {
        OpRequest::Assembly(op) => {
            // only a placement and a pull move a component by hand
            if let AssemblyOp::Place(place) = op {
                vec![place.component]
            } else if let AssemblyOp::Pull(pull) = op {
                pull.poses.iter().map(|pose| pose.component).collect()
            } else {
                Vec::new()
            }
        }
        OpRequest::Named(named) => moved(&named.request),
        OpRequest::Batch(batch) => batch
            .steps
            .iter()
            .filter_map(|step| match &step.does {
                StepDoes::Request(request) => Some(moved(request)),
                StepDoes::MadeValue(_) | StepDoes::OnMade(_) | StepDoes::OnMadeBody(_) => None,
            })
            .flatten()
            .collect(),
        OpRequest::Doc(_)
        | OpRequest::Value(_)
        | OpRequest::Sketch(_)
        | OpRequest::Feature(_)
        | OpRequest::Timeline(_)
        | OpRequest::Land(_)
        | OpRequest::Paste(_) => Vec::new(),
    }
}

/// The answer: yes breaks every tie and runs the move held, one step; no lets it go. The question closes either way.
pub(crate) fn answered(program: &mut Program, ask: YesNo) {
    program.hand.shell_asks.push(ShellRequest::Close(DialogId::new(UNLINK)));
    let Some(held) = program.hand.unlinking.take() else { return };
    if ask == YesNo::No {
        return;
    }
    let breaks = held.ties.iter().map(|tie| BatchStep {
        at: None,
        does: StepDoes::Request(OpRequest::Assembly(AssemblyOp::BreakExternalRef(*tie))),
    });
    let steps = breaks.chain([BatchStep { at: None, does: StepDoes::Request(held.request) }]).collect();
    program.operation(&OpRequest::Batch(Batch { steps }));
}
