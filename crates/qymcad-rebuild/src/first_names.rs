//! THE NAME A BODY GETS WHEN IT IS FIRST BUILT. The released program named a body once, when a node made it: "Body N",
//! N one past the number of bodies the document held at that moment (consumed ones and those of other parts
//! included), and a node that took a body and gave it back changed (a fillet, a shell, a cut) gave its result the name
//! of the body it took. It kept the name through every rebuild, and a node deleted above did not move it. Measured on
//! the shipped examples: the cooler's one part shows "Body 9", the case's parts "Body 28" to "Body 63".
//!
//! The document keeps the names ([`qymcad_doc::BodyMarks`]); this names the bodies a rebuild made that it does not keep
//! yet, counting past the bodies it keeps, in the order of building. The session writes them in once the rebuild of
//! the head lands; the tree reads them for a body whose name is not written yet.

use std::collections::BTreeMap;

use qymcad_doc::{AutoName, BodyRef, DocView, Id, Name, NameKind, Node};

use crate::Derived;

/// A body a node made, standing or consumed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MadeBody {
    /// The body.
    pub body: BodyRef,
    /// The node that consumed it, when a later node took it.
    pub consumed_by: Option<Id<Node>>,
}

/// Every body `derived` holds, standing or consumed: what the names of bodies are counted over.
#[must_use]
pub fn made_bodies(derived: &Derived) -> Vec<MadeBody> {
    derived
        .bodies()
        .iter()
        .map(|(key, body)| MadeBody { body: BodyRef::from(*key), consumed_by: body.consumed_by })
        .collect()
}

/// The names of the bodies of `made` that `view` keeps no name of, as the released program named a body it made.
#[must_use]
pub fn first_names(view: &DocView<'_>, made: &[MadeBody]) -> BTreeMap<BodyRef, Name> {
    let kept = view.body_marks();
    let mut by_node: BTreeMap<Id<Node>, Vec<BodyRef>> = BTreeMap::new();
    for one in made {
        let of_node = by_node.entry(one.body.node).or_default();
        if !of_node.contains(&one.body) {
            of_node.push(one.body);
        }
    }
    let order = view.timeline().build_order();
    let held = made.iter().filter(|one| kept.name(one.body).is_some()).count();
    let mut count = qymcad_value::count32(held);
    let mut names: BTreeMap<BodyRef, Name> = BTreeMap::new();
    for node in view.timeline().in_order() {
        let Some(bodies) = by_node.get_mut(&node.id) else { continue };
        bodies.sort_by_key(|body| body.slot.index);
        for body in bodies.iter().filter(|body| kept.name(**body).is_none()) {
            count = count.saturating_add(1);
            let carried = (body.slot.index == 0)
                .then(|| carried_name(*view, Carry { made, order: &order, names: &names }, node.id))
                .flatten();
            let name = carried.unwrap_or(Name::Auto(AutoName { kind: NameKind::Body, ordinal: count }));
            let _named = names.insert(*body, name);
        }
    }
    names
}

/// What the name a node carries on is looked up in: the bodies made, the place of each node in the order of building,
/// and the names given so far.
#[derive(Clone, Copy)]
struct Carry<'a> {
    made: &'a [MadeBody],
    order: &'a qymcad_doc::BuildOrder,
    names: &'a BTreeMap<BodyRef, Name>,
}

/// The name a node's own body carries on: that of the body it consumed, the earliest built when it consumed several
/// (the body a boolean works on was there before the tool it takes).
fn carried_name(view: DocView<'_>, carry: Carry<'_>, node: Id<Node>) -> Option<Name> {
    let first = earliest_consumed(carry.made, carry.order, node)?;
    view.body_marks().name(first).or_else(|| carry.names.get(&first)).cloned()
}

/// THE BODY `node` WORKED ON: of the bodies it consumed, the earliest built ([`qymcad_doc::BuildOrder`]) - the body a
/// boolean works on was there before the tool it takes; `None` when it consumed none. What a node's own body carries
/// its name on from, and where the chain of a body is walked back through.
#[must_use]
pub fn earliest_consumed(made: &[MadeBody], order: &qymcad_doc::BuildOrder, node: Id<Node>) -> Option<BodyRef> {
    made.iter().filter(|one| one.consumed_by == Some(node)).map(|one| one.body).min_by_key(|body| order.of(*body))
}
