//! THE QUESTION BEFORE A DELETE: what goes, in the words the released question named each thing with, and the
//! operations built on it, which stay red with their reason or go too as the person ticks.

use std::collections::BTreeSet;

use qymcad_doc::{AnyId, BodyRef, BodySlot, DocView, FeatureKind, Id, ItemRef, Node, display_name};
use qymcad_phrase::{Arg, DisplayName, Phrase, key};

use crate::rows::TreeInput;

/// What the question before a delete says.
#[derive(Clone, Debug, PartialEq)]
pub struct DeleteQuestion {
    /// What goes, one phrase for each record asked about, in their order.
    pub what: Vec<Phrase>,
    /// The operations built on what goes, directly or through others, in the order of the document's ids: the ones a
    /// delete with its dependents takes along.
    pub built_on: Vec<DisplayName>,
}

/// The operations built on `ids`, directly or through others, in the order of the document's ids: every node of the
/// timeline the delete takes only when what is built on them goes too ([`qymcad_ops::built_on`]), a list the person
/// reads before losing it, exactly what the tick takes.
fn built_names(doc: DocView<'_>, ids: &[AnyId]) -> Vec<DisplayName> {
    let built: BTreeSet<AnyId> =
        qymcad_ops::built_on(doc, ids).into_iter().filter(|id| matches!(id, AnyId::Node(_))).collect();
    built.into_iter().map(|id| display_name(&doc, id)).collect()
}

/// What a delete of a selection takes, and the question put before it.
#[derive(Clone, Debug, PartialEq)]
pub struct Deletion {
    /// What goes, in the order asked: a record as itself; a body as the released delete took it ([`deletion`]).
    pub doomed: Vec<ItemRef>,
    /// What the question says.
    pub question: DeleteQuestion,
}

/// THE DELETE OF `items` (the records and bodies selected, a record of a card) and the question put before it.
///
/// Each record is named as the released question named it: an operation as "the feature" with no name, a sketch, a
/// plane, a point and an axis by kind and name, a component as a part with everything in it, a mate as a mate.
///
/// A body goes as the released program deleted it: the own body of a node goes by the earliest node of the chain that
/// made it, walked from its maker to the maker of the body it worked on (a boolean its base, a stitch its first sheet,
/// a replaced surface its body, any other node the body it consumed) while that body is the own body of its maker. So a
/// body a fillet and a shell changed goes with the extrude that first made it, and the fillet and the shell are what is
/// built on it. A further piece of a cut goes as itself, its node writing it among the bodies it leaves out; the walk
/// stops at one, so a body made of it goes with the nodes after the cut, never with the whole part. A copy of a pattern
/// of components goes with its pattern.
///
/// Five released outcomes are mended: every piece of a split goes alone, the split keeping the others (the released
/// delete took the first piece with the whole chain and the others alone); the walk stops at a split, so a body made
/// of a piece goes with the nodes after the split (the released walk went on through the first piece into the source
/// of the split); the walk stops at the edge of a part, so the body of a part made of another part's body goes with
/// the nodes of its own part (the released walk went on and took the part it was made from); a plate thickened beside
/// its body goes alone (the released walk went on through the body it stands on and took it); and a replaced surface
/// is walked through to its body (the released walk stopped there, and the body came back as it stood before the
/// replace). The question names a body as the released question did ("the body ...") and lists what is built on the
/// nodes that go.
#[must_use]
pub fn deletion(input: &TreeInput<'_>, items: &[ItemRef]) -> Deletion {
    let mut doomed: Vec<ItemRef> = Vec::new();
    let mut what: Vec<Phrase> = Vec::new();
    for item in items {
        match *item {
            ItemRef::Record(id) => {
                if !doomed.contains(item) {
                    doomed.push(*item);
                    what.push(what_goes(input.doc, id));
                }
            }
            // what a workbench lays is taken out by its own section, never by a delete of the tree
            ItemRef::Laid(_) => {}
            ItemRef::Body(body) => {
                // every body asked about is named, two bodies of one chain too
                let words = crate::bodies::body_words(input, body);
                what.push(Phrase::new(key!("del-body-named")).with("name", Arg::from(words)));
                let goes = body_goes(input, body);
                if !doomed.contains(&goes) {
                    doomed.push(goes);
                }
            }
        }
    }
    let records: Vec<AnyId> =
        doomed.iter().filter_map(|item| if let ItemRef::Record(id) = item { Some(*id) } else { None }).collect();
    Deletion { doomed, question: DeleteQuestion { what, built_on: built_names(input.doc, &records) } }
}
///  What deleting `body` takes, by the node that makes it: every piece of a split goes as itself, the split keeping the
/// others; a copy of a pattern of components takes the whole pattern; a further piece of a cut (or of an intersection)
/// goes as itself, its node leaving it out ([`qymcad_doc::Node::dropped`]), never taking the whole part; the own body
/// of
/// a node goes by the earliest node of its chain.
fn body_goes(input: &TreeInput<'_>, body: BodyRef) -> ItemRef {
    let chain = || ItemRef::Record(AnyId::Node(chain_start(input, body)));
    match input.doc.node(body.node).map(|node| &node.kind) {
        Some(FeatureKind::SplitBody(_)) => ItemRef::Body(body),
        Some(FeatureKind::CompPattern(_)) => chain(),
        Some(_) | None if body.slot != BodySlot::OWN => ItemRef::Body(body),
        Some(_) | None => chain(),
    }
}

/// The earliest node of the chain that made `body`: from its maker back through the body each node worked on, while
/// that body is the own body of its maker in the same part. The walk crosses neither a further piece of a cut, nor a
/// split, nor the edge of a part: a body made of a piece goes with the nodes after the cut or the split, the pieces
/// standing, and a part made of another part's body with its own nodes.
fn chain_start(input: &TreeInput<'_>, body: BodyRef) -> Id<Node> {
    let order = input.doc.timeline().build_order();
    let part_of = |node: Id<Node>| input.doc.node(node).map(|node| node.part);
    let mut node = body.node;
    for _ in 0..input.facts.made.len() {
        match worked_on(input, &order, node) {
            Some(source)
                if source.node != node
                    && source.slot == BodySlot::OWN
                    && order.holds(source.node)
                    && part_of(source.node) == part_of(node)
                    && !splits(input, source.node) =>
            {
                node = source.node;
            }
            _ => break,
        }
    }
    node
}

/// The body `node` worked on: a boolean its base and a stitch its first sheet, as the released walk took them; a
/// replaced surface its body; any other node the body it consumed, the earliest built of several
/// ([`qymcad_rebuild::earliest_consumed`]) - a plate thickened beside its body consumed none, so it goes alone.
fn worked_on(input: &TreeInput<'_>, order: &qymcad_doc::BuildOrder, node: Id<Node>) -> Option<BodyRef> {
    match input.doc.node(node).map(|node| &node.kind) {
        Some(FeatureKind::BodyBoolean(boolean)) => Some(boolean.base),
        Some(FeatureKind::Stitch(stitch)) => stitch.sheets.first().copied(),
        Some(FeatureKind::SurfaceReplace(replace)) => Some(replace.source),
        Some(_) | None => qymcad_rebuild::earliest_consumed(&input.facts.made, order, node),
    }
}

/// Whether `node` is a split of a body into pieces.
fn splits(input: &TreeInput<'_>, node: Id<Node>) -> bool {
    input.doc.node(node).is_some_and(|node| matches!(node.kind, FeatureKind::SplitBody(_)))
}

/// How the released question named the record `id`.
fn what_goes(doc: DocView<'_>, id: AnyId) -> Phrase {
    let named = |key, of: AnyId| Phrase::new(key).with("name", qymcad_doc::display_name_arg(&doc, of));
    // a node is named by the record it holds a place for: its sketch or its datum
    let node = if let AnyId::Node(node) = id { doc.node(node) } else { None };
    let held = node.and_then(|node| qymcad_doc::held_by(&node.kind)).unwrap_or(id);
    match held {
        AnyId::Component(_) => named(key!("del-part-named"), held),
        AnyId::Sketch(_) => named(key!("del-sketch-named"), held),
        AnyId::Plane(_) => named(key!("del-plane-named"), held),
        AnyId::Point(_) => named(key!("del-point-named"), held),
        AnyId::Axis(_) => named(key!("del-axis-named"), held),
        AnyId::Joint(_) | AnyId::Mate(_) | AnyId::Relation(_) => Phrase::new(key!("del-joint")),
        // a pattern of components is an operation of the timeline, named as one
        AnyId::Node(_) | AnyId::CompPattern(_) => Phrase::new(key!("del-feature")),
        AnyId::Param(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::Connector(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => Phrase::new(key!("del-item")),
    }
}
