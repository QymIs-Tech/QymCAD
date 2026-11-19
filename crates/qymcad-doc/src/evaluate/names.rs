//! The one scope of names formulas read values by. One name belongs to one value, and one value has at most one name,
//! so a formula reading `len` reads exactly one number and the person can tell which.
//!
//! A parameter is named by construction: its name is a field of its record ([`crate::ParamRec::name`]). Every other
//! value is named in [`crate::Names`]. The two together are one scope: a name is unique across both, and [`owner_of`]
//! answers "whose name is this" over both.
//!
//! Reported behaviour: two dimensions called `len` in different sketches were both accepted, and only the last one
//! stayed reachable by formulas while the first showed as an identical row in the parameter list.

use qymcad_phrase::{Phrase, key};
use qymcad_value::Ident;

use crate::{DocView, NameHolder, ValueKey, ValueRefusal, path_phrase};

/// The value `name` belongs to: a parameter of that name, or a value named so in [`crate::Names`].
pub(crate) fn owner_of(view: DocView<'_>, name: &Ident) -> Option<ValueKey> {
    if let Some(param) = view.params().iter().find(|param| param.name == *name) {
        return Some(ValueKey::Param(param.id));
    }
    view.names().key_of(name).cloned()
}

/// The refusal that `name` is taken by the value under `holder`, naming where that value lives: the path of its record,
/// or a parameter of the document.
pub(crate) fn name_taken(view: DocView<'_>, name: &Ident, holder: &ValueKey) -> ValueRefusal {
    let path = super::drivers::path_of(view, holder);
    let place = path_phrase(view, &path).unwrap_or_else(|| Phrase::new(key!("par-owner-project")));
    ValueRefusal::NameTaken { name: name.clone(), holder: NameHolder::Value(Box::new(place)) }
}

/// The name of the value under `key`, if it has one.
pub(crate) fn name_of(view: DocView<'_>, key: &ValueKey) -> Option<Ident> {
    if let ValueKey::Param(id) = key {
        return view.params().get(*id).map(|param| param.name.clone());
    }
    view.names().name_of(key).cloned()
}
