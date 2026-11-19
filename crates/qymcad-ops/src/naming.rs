//! The automatic names of what the operations make: the one numbering rule of the program.
//!
//! An automatic name is a kind and an ordinal ([`Name::Auto`]); the words are chosen at display time. A new record
//! takes the first ordinal no record of its kind of name holds, not the count plus one or the largest plus one: after a
//! delete, the count plus one names a second record like one that is left, and the two are told apart in the tree by
//! nothing; the largest plus one leaves a hole open forever.

use std::collections::BTreeSet;

use qymcad_doc::{AutoName, DocView, FeatureCode, Name, NameKind};

/// An automatic name of `kind` with the first ordinal no named record of the document holds under that kind.
pub(crate) fn auto_name(view: DocView<'_>, kind: NameKind) -> Name {
    let mut taken = BTreeSet::new();
    let mut note = |name: &Name| {
        if let Name::Auto(made) = name
            && made.kind == kind
        {
            taken.insert(made.ordinal);
        }
    };
    view.components().store().iter().for_each(|r| note(&r.name));
    view.connectors().iter().for_each(|r| note(&r.name));
    view.joints().iter().for_each(|r| note(&r.name));
    view.mates().iter().for_each(|r| note(&r.name));
    view.relations().iter().for_each(|r| note(&r.name));
    view.comp_patterns().iter().for_each(|r| note(&r.name));
    view.planes().iter().for_each(|r| note(&r.name));
    view.points().iter().for_each(|r| note(&r.name));
    view.axes().iter().for_each(|r| note(&r.name));
    view.sketches().iter().for_each(|r| note(&r.name));
    view.timeline().nodes().iter().for_each(|r| note(&r.name));
    let ordinal = (1..=u32::MAX).find(|n| !taken.contains(n)).unwrap_or(u32::MAX);
    Name::Auto(AutoName { kind, ordinal })
}

/// An automatic name of an operation node of `code`: the first ordinal no node of the same kind of feature holds.
/// Operations are counted per kind of feature, so the tree reads "Prism 1, Prism 2, Fillet 1"; the words of the kind
/// are read from the node at display time.
pub(crate) fn operation_name(view: DocView<'_>, code: FeatureCode) -> Name {
    let taken: BTreeSet<u32> = view
        .timeline()
        .nodes()
        .iter()
        .filter(|n| n.kind.code() == code)
        .filter_map(|n| match &n.name {
            Name::Auto(made) if made.kind == NameKind::Operation => Some(made.ordinal),
            Name::Auto(_) | Name::Given(_) => None,
        })
        .collect();
    let ordinal = (1..=u32::MAX).find(|n| !taken.contains(n)).unwrap_or(u32::MAX);
    Name::Auto(AutoName { kind: NameKind::Operation, ordinal })
}
