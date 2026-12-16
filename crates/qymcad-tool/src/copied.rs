//! A copy a person makes of a resource - a colour scheme, a machine, a controller - told apart from what is there
//! already. The one job owned here: the name and the id of the copy, by the one rule of a name told apart
//! ([`qymcad_doc::apart::apart_by`]).

use qymcad_home::ResourceId;
use qymcad_phrase::{Arg, Phrase, ShownWords, key};

/// THE NAME OF A COPY of what reads `name`: "`name` (copy)" in the language of `words`, "(copy 2)", "(copy 3)"... past
/// the names `taken` holds.
#[must_use]
pub fn copied_name(name: &str, taken: &[String], words: &dyn ShownWords) -> String {
    let of = |key| Phrase::new(key).with("name", Arg::Text(name.to_owned()));
    let first = words.say(&of(key!("copy-of")));
    let numbered = |n: u32| words.say(&of(key!("copy-of-n")).with("n", Arg::Text(n.to_string())));
    qymcad_doc::apart::apart_by(&first, &|one| taken.iter().any(|held| held == one), &numbered)
}

/// THE ID OF A COPY of the resource `id`: "`id`-copy", "`id`-copy-2", "`id`-copy-3"... past the ids `taken` says are
/// held; `None` for an id that makes none.
#[must_use]
pub fn copied_id(id: &str, taken: &dyn Fn(&str) -> bool) -> Option<ResourceId> {
    ResourceId::new(&qymcad_doc::apart::apart_by(&format!("{id}-copy"), taken, &|n| format!("{id}-copy-{n}")))
}
