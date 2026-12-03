//! The names of the components that come in: the one job of telling a component brought in from a file, or a copy
//! pasted beside its original, apart from every component already here that reads the same.
//!
//! A typed name already taken is numbered, `"Bolt (2)"`, `"Bolt (3)"`, the first number free. A clone of a part (a part
//! holding an [`InstanceFeature`] node) keeps the name of what it repeats, because being a clone is what tells it
//! apart; it is neither renamed nor counted against. A copy of a pattern of components has a name of its own, its
//! source's numbered, `"Fender 2"`, counted against as any other. Reported behaviour:
//! bringing a part in from a file gave a second "Part 1" in the tree, two rows with nothing to tell them apart.

use std::collections::BTreeSet;

use crate::{AnyId, ComponentRec, DocView, FeatureKind, Id, InstanceFeature, Name, node_holding};

/// The first number a name taken already is numbered from: the one already here is the first.
const FIRST_REPEAT: u32 = 2;

/// The typed names of the components of the document a new component is told apart from: every one but the repeats.
#[must_use]
pub fn taken(view: DocView<'_>) -> BTreeSet<String> {
    let repeats = component_repeats(view);
    view.components()
        .store()
        .iter()
        .filter(|c| !repeats.contains(&c.id))
        .filter_map(|c| match &c.name {
            Name::Given(text) => Some(text.clone()),
            Name::Auto(_) => None,
        })
        .collect()
}

/// THE ONE RULE OF A NAME TOLD APART: `wanted` when `taken` holds no name that reads the same, else `wanted` numbered
/// by `numbered` with the first number from 2 no name reads. The words of the number are the caller's: a document
/// files `"Bolt (2)"`, a field offers the catalogue's `name-numbered`, which reads the same in every language.
pub fn apart_by(wanted: &str, taken: &dyn Fn(&str) -> bool, numbered: &dyn Fn(u32) -> String) -> String {
    if !taken(wanted) {
        return wanted.to_owned();
    }
    (FIRST_REPEAT..=u32::MAX).map(numbered).find(|name| !taken(name)).unwrap_or_else(|| wanted.to_owned())
}

/// [`apart_by`] for a name a document files, numbered `"Bolt (2)"`; the name given is filed in `taken`, so the next
/// component of the same landing is told apart from it too.
pub fn apart(wanted: &str, taken: &mut BTreeSet<String>) -> String {
    let name = apart_by(wanted, &|name| taken.contains(name), &|k| format!("{wanted} ({k})"));
    taken.insert(name.clone());
    name
}

/// The components that repeat another under its name: the parts holding an instance node. A clone keeps the name of
/// what it repeats, so it is left out wherever a name is told apart from the names already here: the names a landing
/// gives and the name a tool offers (`qymcad_tool::usual::name_apart`). A copy of a pattern of components, named on
/// its own, is no such repeat.
#[must_use]
pub fn component_repeats(view: DocView<'_>) -> BTreeSet<Id<ComponentRec>> {
    let instances = view
        .timeline()
        .nodes()
        .iter()
        .filter(|n| matches!(n.kind, FeatureKind::Instance(InstanceFeature { .. })))
        .map(|n| n.part);
    instances.collect()
}

/// THE RECORDS STANDING BESIDE `of` IN ITS SCOPE, whose names it may not share: for a component the other components of
/// its assembly, for a sketch the other sketches of its part. Two parts of one assembly, or two sketches of one part,
/// going by one name leave two rows nothing tells apart. Empty for any other record.
#[must_use]
pub fn beside(view: DocView<'_>, of: AnyId) -> Vec<AnyId> {
    match of {
        AnyId::Component(id) => {
            let Some(parent) = view.component(id).and_then(|c| c.parent) else { return Vec::new() };
            view.components().children(parent).filter(|c| c.id != id).map(|c| AnyId::Component(c.id)).collect()
        }
        AnyId::Sketch(id) => {
            let part = |sketch: AnyId| node_holding(view, sketch).map(|node| node.part);
            let Some(own) = part(of) else { return Vec::new() };
            view.sketches()
                .iter()
                .map(|s| AnyId::Sketch(s.id))
                .filter(|s| *s != AnyId::Sketch(id) && part(*s) == Some(own))
                .collect()
        }
        AnyId::Param(_)
        | AnyId::Source(_)
        | AnyId::Node(_)
        | AnyId::Joint(_)
        | AnyId::Plane(_)
        | AnyId::Point(_)
        | AnyId::Axis(_)
        | AnyId::Connector(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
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
        | AnyId::FreeContour(_) => Vec::new(),
    }
}
