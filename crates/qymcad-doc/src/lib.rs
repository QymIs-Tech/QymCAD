//! The document and the one door that changes it.
//!
//! - [`Document`]: what the person authored. Every field is private; every record is reached through a [`DocView`],
//!   which gives `&` references only. Meshes, solved placements, rebuild errors and caches are derived data and live
//!   elsewhere (`qymcad-rebuild`).
//! - [`Id`]: a typed id per record kind. An id of a sketch cannot be passed where an id of a joint is asked.
//! - [`Value`], [`ValueKey`]: every number a person can type is a [`Value`] (literal or formula) stored in exactly
//!   one record field, addressed by one [`ValueKey`]. [`evaluate`] computes all of them in dependency order;
//!   [`check_value`] is what a field asks on every keystroke; [`set_value`] is the only writer.
//! - [`Record`]: every record lists its references once ([`Record::refs`], [`Record::remap`]); the dependency graph,
//!   delete cascade, clone and graft are built from that one list.
//! - [`Document::audit`]: every invariant of a document, checked by the loader, by tests after every step and by
//!   debug builds after every commit.
//! - [`Edit`], [`History`]: a mutable document exists only inside [`History::run`] or a gesture. One run is one undo
//!   step, or a refusal and no change. There is no other way to write.
//! - [`Refusal`]: the one refusal type of every operation of the program.
//! - [`Sections`]: the sections add-ons keep, bytes the document holds byte for byte and never reads.
//! - [`joint_home`], [`joint_acts_in`], [`mate_acts_in`]: where a joint or a mate lives and which assembly context
//!   shows it.
//! - [`DocumentFile`]: the file schema, one-to-one with the authored data, validated on read.

mod audit;
mod document;
mod edit;
mod evaluate;
mod file;
mod history;
mod id;
mod key;
mod name;
mod path;
mod record;
mod records;
mod refusal;
mod scope;
mod sections;
mod store;
mod value;
mod value_doors;
mod world;

pub use audit::*;
pub use document::*;
pub use edit::*;
pub use evaluate::*;
pub use file::*;
pub use history::*;
pub use id::*;
pub use key::*;
pub use name::*;
pub use path::*;
pub use record::*;
pub use records::*;
pub use refusal::*;
pub use scope::*;
pub use sections::*;
pub use store::*;
pub use value::*;
pub use value_doors::*;
pub use world::*;
