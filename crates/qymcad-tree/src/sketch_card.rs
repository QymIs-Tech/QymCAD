//! WHAT THE REBUILD SAYS OF THE NODE OF A SKETCH ON ITS CARD, as the released card of a sketch said it under the plane,
//! the contours and the file (`node_warning_props`): the yellow words of its last rebuild, and the one request that
//! accepts the references the rebuild found by place. The rest of the card (the name, what it is built on, the plane,
//! the contours, the line of its freedom) is the Sketch workbench's own.

use qymcad_doc::{AnyId, DocView, Id, Node, SketchRec};
use qymcad_ops::{AcceptNodeFound, AcceptSketchFound, FeatureOp, OpRequest, Rebind, SketchOp};
use qymcad_phrase::Phrase;
use qymcad_rebuild::{Derived, NodeNote};

use crate::rows::Mark;

/// WHAT THE REBUILD SAYS OF A SKETCH'S NODE: its yellow words and the request that accepts what it found by place.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchFound {
    /// The rebuild's yellow words of its node.
    pub warned: Option<Phrase>,
    /// The request that accepts the references its rebuild found by place; `None` when none was.
    pub accept: Option<OpRequest>,
}

/// What the rebuild says of the node of `sketch`, read for that node alone (a frame with the sketch picked walks no
/// other node); `None` when the document holds no such sketch or no node of it.
#[must_use]
pub fn sketch_found(doc: DocView<'_>, derived: &Derived, sketch: Id<SketchRec>) -> Option<SketchFound> {
    let node = qymcad_doc::node_holding(doc, AnyId::Sketch(sketch))?;
    let warned = match derived.node(node.id).and_then(crate::rows::mark_of) {
        Some(Mark::Warned(phrase)) => Some(phrase),
        Some(Mark::Failed(_)) | None => None,
    };
    let rebinds = found_by_place(derived, node);
    let accept = (!rebinds.is_empty())
        .then(|| OpRequest::Sketch(SketchOp::AcceptFoundByPlace(AcceptSketchFound { sketch, rebinds })));
    Some(SketchFound { warned, accept })
}

/// The request that accepts the references the rebuild of the operation `node` found by place; `None` when none was.
#[must_use]
pub fn accept_found(derived: &Derived, node: &Node) -> Option<OpRequest> {
    let rebinds = found_by_place(derived, node);
    (!rebinds.is_empty())
        .then(|| OpRequest::Feature(FeatureOp::AcceptFoundByPlace(AcceptNodeFound { node: node.id, rebinds })))
}

/// The names the last rebuild of `node` found by place: the one each reference held and the one found where it was.
fn found_by_place(derived: &Derived, node: &Node) -> Vec<Rebind> {
    derived
        .nodes()
        .get(&node.id)
        .map(|state| {
            state
                .notes
                .iter()
                .filter_map(|note| match note {
                    NodeNote::FoundByPlace { was, now } => Some(Rebind { was: *was, now: *now }),
                    NodeNote::Landing(_)
                    | NodeNote::Kept(_)
                    | NodeNote::ContoursLost { .. }
                    | NodeNote::SeatLost
                    | NodeNote::SeatAside
                    | NodeNote::RebuiltOtherwise { .. } => None,
                })
                .collect()
        })
        .unwrap_or_default()
}
