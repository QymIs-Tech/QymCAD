//! THE ROWS OF THE TREE OF A DOCUMENT, read from a revision of it: which rows the tree of a context holds and what
//! each row says, for any window that draws a tree.
//!
//! - [`rows`]: the rows of a context, group by group ([`Group`]) in the order they are drawn: in a part the bodies it
//!   shows, then the sketches, the datums and the operations of the context in the order of building, then its
//!   components with a pattern of components or the mirror of a part where its source stands, the source and what it
//!   made under it.
//! - [`look`]: what a row says ([`RowLook`]): its [`Glyph`], its words (a name typed, else the made words of the
//!   operation with its main numbers), what follows them, red or yellow with the rebuild's words ([`Mark`]), whether
//!   its node builds ([`Building`]), and the part a clone repeats.
//! - [`origin_rows`], [`source_rows`]: the rows under the Origin (the base planes, each asking a sketch on it through
//!   [`sketch_on_base_plane`], and the origin point) and the kept files of the imports under the tree.
//! - [`body_names`], [`body_words`]: what a body is called, as the released program named it.
//! - [`built_above_bar`]: how many rows of the operations the rollback bar leaves built above it.
//! - [`deletion`]: what a delete of a selection takes (a body as the earliest node of the chain that made it, as the
//!   released program took it) and what the question before it says: what goes and what is built on it.
//! - [`node_menu_request`]: what an entry of the menu of an operation's row asks of the document ([`NodeMenu`]).
//! - [`Facts::of`]: what the tree reads of the derived data, the one door from the rebuild's output.
//! - [`component_card`], [`body_card`]: what the properties of a picked component or body say.
//! - [`node_card`]: what the properties of a picked operation say: its kind, name, lineage, state and numbers.
//! - [`plane_card`], [`axis_card`], [`point_card`]: what the properties of a picked datum say.
//! - [`datum_change`], [`axis_points`]: what a switch, a pick or a number on the card of a datum asks of the document.
//! - [`sketch_found`]: what the rebuild says of a picked sketch's node under the Sketch workbench's card.
//!
//! Nothing here is words or pixels: the words are phrases of the catalogue and the glyphs are kinds; the window says
//! the one and draws the other.

mod bodies;
mod card;
mod datum_card;
mod datum_change;
mod delete;
mod extras;
mod look;
mod menu;
mod node_card;
mod rows;
mod sketch_card;
mod words;

pub use bodies::{body_names, body_words};
pub use card::{BodyCard, CardRef, ComponentCard, Naming, Placed, RefKind, Standing, body_card, component_card};
pub use datum_card::{AxisCard, AxisFrom, DatumAt, PlaneCard, PlaneFrom, PointCard, axis_card, plane_card, point_card};
pub use datum_change::{
    AxisChange, DatumChange, PlaneAt, PlaneChange, PointChoice, Through, axis_points, datum_change,
};
pub use delete::{DeleteQuestion, Deletion, deletion};
pub use extras::{OriginRow, SourceRow, SourceRows, origin_rows, sketch_on_base_plane, source_rows};
pub use look::{Building, CloneMark, Glyph, RowLook, Tail, look};
pub use menu::{NodeMenu, node_menu_request};
pub use node_card::{CardNumber, Editing, NodeCard, node_card, node_words};
pub use qymcad_rebuild::MadeBody;
pub use rows::{Facts, Group, Mark, PartBody, Repeated, RowsInOrder, Shows, TreeInput, TreeRow, built_above_bar, rows};
pub use sketch_card::{SketchFound, accept_found, sketch_found};
