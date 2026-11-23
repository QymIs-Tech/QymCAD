//! Stored references to topology (faces, edges, vertices of a body) and the table of topological names. The one job
//! owned here is "keep the names a document's references stand on, and say what a reference asks for".
//!
//! The name of a piece of geometry is a structure, not a number. A reference to a face or an edge has to survive an
//! edit of a node earlier in the timeline. As long as a name is derived from the traversal order of a result, that is
//! impossible in principle: add one edge to a contour and everything after it is called something else. A name is
//! therefore derived from the recipe: which node made the face, in what role, from which source, as which piece.
//!
//! The names themselves are values of the kernel port ([`TopoName`], [`EdgeName`], [`VertexName`], [`CutOff`],
//! [`TopoRole`], [`FaceSide`]), and the id of a name is a content hash of it ([`NameId`]): the kernel and the document
//! compute the same id without a shared counter, and a table lost and rebuilt gives the same ids again. The port says
//! a name and its id; this module keeps them ([`NameTable`]) and stores what a reference asks for ([`TopoRef`]). The
//! rules that decide which face gets which name live in the kernel implementation.
//!
//! - The table ([`NameTable`]): every name the document's references may stand on, the merges that made a name give
//!   way, and the translations by the structure of a name (absorbed, piece to whole, same recipe, other piece).
//! - The reference ([`TopoRef`], [`TopoQuery`], [`Cardinality`]): a reference is a query, not a number; a reference
//!   that does not resolve is a [`RefFault`], never a guess.

pub use qymcad_kernel_port::{
    CutOff, EdgeName, FaceName as TopoName, FaceRole as TopoRole, Lean, NameId, Side as FaceSide, VertexEnd, VertexName,
};

mod query;
mod table;

pub use query::*;
pub use table::*;
