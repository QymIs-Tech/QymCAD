//! The records of a document: authored data only, public fields (they are reached through `&` outside an edit, so the
//! borrow checker makes them read-only), named fields, enums for every choice, [`crate::Value`] for every typed
//! number, typed ids for every reference.

mod assembly;
mod datum;
mod external;
mod feature;
mod free;
mod param;
mod sketch;
mod source;
mod topo;

pub use assembly::*;
pub use datum::*;
pub use external::*;
pub use feature::*;
pub use free::*;
pub use param::*;
pub use sketch::*;
pub use source::*;
pub use topo::*;
