//! What the person has selected, and the one door that changes it.
//!
//! - [`Picked`]: one selected thing, an item of the document ([`ItemRef`], by its id) and, for a face, an edge or a
//!   vertex, a [`SubRef`] holding the body and the topological name ([`NameId`]). Never a place in a list: a list is
//!   renumbered by the next rebuild and the selection would point at a neighbour.
//! - [`Selection`]: the picked things in the order they were picked, and the anchor a range runs from. The fields are
//!   private; [`Selection::apply`] with a [`SelectionChange`] is the only writer.
//! - [`selection_op`]: the one table ([`SELECTION_KEYS`]) from the held modifier keys to a [`SelectionOp`], one row
//!   per [`PlaceKind`] and pair of keys.
//! - [`Selection::revalidate`]: after every change of topology, drops what no longer exists and gives a [`Dropped`]
//!   with its [`DropReason`] for each, so the person is told.
//! - [`Selection::for_tool`]: the hand-over to the tool taken next: what its wish ([`Accepts`]) takes, and what is
//!   left.
//!
//! [`ItemRef`]: qymcad_doc::ItemRef
//! [`NameId`]: qymcad_doc::NameId

mod keys;
mod picked;
mod selection;
mod tool;

pub use keys::{Command, KeyRow, Modifiers, PlaceKind, SELECTION_KEYS, Shift, selection_op};
pub use picked::{Picked, PickedAt, PlacedPick, SubRef};
pub use selection::{DropReason, Dropped, NoRows, RowOrder, Selection, SelectionChange, SelectionOp};
pub use tool::{Accepts, ToolStart};
