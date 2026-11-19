//! The parts library and the document templates, as resources of the one resource engine.
//!
//! - [`LibraryPart`]: a standard part (`.qpart`), shelved by its place in the category tree; built-in ones are
//!   embedded from `library/parts` beside this crate ([`built_in_parts`]).
//! - [`Category`]: a category folder and its optional `category.ron`; a built-in category is titled by a catalogue
//!   key, a person's by the title they typed.
//! - [`Library`]: the two shelves, the trees of both tiers ([`LibraryTree`]), the person's categories for a save, and
//!   the save of a part.
//! - [`Template`]: a document a new one starts from; [`save_template`] saves one under a title made safe.

mod category;
mod part;
mod template;
mod tree;

pub use category::Category;
pub use part::{CategoryPath, LibraryPart};
pub use template::{Template, save_template};
pub use tree::{CategoryNode, Library, LibraryTree, PartEntry, PartPlace, Tier, built_in_categories, built_in_parts};
