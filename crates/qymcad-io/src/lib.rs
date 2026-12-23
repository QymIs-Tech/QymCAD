//! The files of the program: the project bundle, the one table of formats, and the readers and writers of the mesh
//! and drawing formats.
//!
//! - [`Bundle`]: the one container of a project (`.qcad`), a library part (`.qpart`) and a template. One reader
//!   ([`read_bundle`]), one writer ([`write_bundle`]) and one door to the disk ([`save_bundle`]): the authored
//!   document and the embedded originals beside a cache section stamped with the [`qymcad_doc::DocKey`] it was
//!   derived from, which [`open_bundle_with`] hands to the rebuild's reader with the key of the document read, so a
//!   document opens without being rebuilt.
//! - [`FORMATS`]: the one table of every format the program reads or writes, import and export alike. The choosers
//!   ([`choosable`]), the dispatch ([`format_of`], [`read_mesh`], [`read_drawing`]) and the export menu read it; a
//!   format missing from it cannot be opened. `.ron` is not in it: a project is a bundle.
//! - [`read_mesh`] / [`write_mesh`]: bytes in, a [`MeshTree`] out, and back. [`read_drawing`] / [`write_drawing`]:
//!   bytes in, [`DrawingCurves`] out, and back. Every reader checks what it reads at the border - numbers finite,
//!   indices in range, nesting and fan-out within [`ReadLimits`] - and refuses with a [`FileRefusal`]; none panics.
//!   Exact formats (STEP, IGES solids) are read and written by the kernel session, never here.
//! - [`write_page`]: a [`Page`] of words, tables and pictures written as one printable HTML file;
//!   [`data_uri`] is the one base64 of the crate, both ways.
//!
//! Every refusal of the crate is a [`FileRefusal`], said through [`qymcad_phrase::Said`].

mod bundle;
pub mod data_uri;
mod drawing;
mod format;
mod limits;
mod mesh;
mod numbers;
mod page;
mod place;
mod refusal;
mod released;
mod side;
mod tree;
mod unit;
mod xml;

pub use bundle::{
    Bundle, BundleCache, BundleKind, CacheBytes, CacheRead, ContentWeight, KeptBytes, KeptGeometry, Opened, OpenedWith,
    OverwriteGuard, PartManifest, PngBytes, Saved, Writing, content_weight, open_bundle_with, read_bundle,
    read_part_manifest, read_thumbnail, save_bundle, write_bundle,
};
pub use drawing::{DrawingCurves, EntityName, LeftOutCount, LeftOutWhy, Shown, read_drawing, write_drawing};
pub use format::{Choose, ColourHold, ExportWhat, FORMATS, Format, FormatId, Holds, Keeps, Lands, Want, Writes};
pub use format::{choosable, format_of, format_of_extension, named_for, named_with};
pub use limits::{ByteLimit, CurveLimit, PieceLimit, ReadLimits, TriangleLimit};
pub use mesh::{read_mesh, write_mesh};
pub use page::{CellAlign, Page, PageBlock, PageCell, PageFact, PagePicture, PageTable, write_page};
pub use refusal::{CountWhat, ElementKind, FileRefusal, FileSpot, SideWhy, TreeFault};
pub use side::{EmbeddedSide, FolderSide, KeptSide, NoSideFiles, RelativeName, SideFiles};
pub use tree::{
    GroupStand, GroupedPiece, MeshNode, MeshPiece, MeshTree, NodeContent, NumberedPiece, TreeIndex, WorldPiece,
};
pub use unit::{FileUnit, FileUnitSeen};
