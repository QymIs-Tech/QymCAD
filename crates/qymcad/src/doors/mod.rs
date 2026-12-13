//! THE DOORS THE LOWER CRATES ASK THE PROGRAM TO IMPLEMENT: a plugin's document, words and journal ([`plugin`]), the
//! fonts a tool writes with ([`fonts`]), the person's shelf of resources ([`shelves`]), the system's file chooser and
//! messages ([`os`]). Each is an adapter over an owner the program already holds; none holds a job of its own.

pub(crate) mod fonts;
pub(crate) mod os;
pub(crate) mod plugin;
pub(crate) mod shelves;
