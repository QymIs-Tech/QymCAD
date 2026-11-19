//! What a body is called in the tree: the name the document keeps for it, else the name the released program gave a
//! body when it was first built (`qymcad_rebuild::first_names`) - the name the session writes in once the rebuild of
//! the head lands.

use std::collections::BTreeMap;

use qymcad_doc::{AutoName, BodyRef, Name, NameKind, shown_name};
use qymcad_phrase::DisplayName;
use qymcad_rebuild::first_names;

use crate::rows::TreeInput;

/// The name of every body the nodes of the document make: the one kept, else the one it gets when first built.
#[must_use]
pub fn body_names(input: &TreeInput<'_>) -> BTreeMap<BodyRef, Name> {
    let mut names = first_names(&input.doc, &input.facts.made);
    let kept = input.doc.body_marks();
    for one in &input.facts.made {
        if let Some(name) = kept.name(one.body) {
            let _kept = names.insert(one.body, name.clone());
        }
    }
    names
}

/// The words of the body `body`.
#[must_use]
pub fn body_words(input: &TreeInput<'_>, body: BodyRef) -> DisplayName {
    let names = body_names(input);
    let name = names.get(&body).cloned().unwrap_or(Name::Auto(AutoName { kind: NameKind::Body, ordinal: 1 }));
    shown_name(&name)
}
