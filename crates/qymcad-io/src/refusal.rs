//! Why a file was not read or written: [`FileRefusal`], the one refusal of the crate, and the place in a file it
//! names, [`FileSpot`].
//!
//! A refusal names the format and, where the file has one, the place: the line of a text file, the byte of a binary
//! one, the element of a structure by its kind and number, the entry of a package. The person reads where to look,
//! never the text of a parser library.

use qymcad_compat::UpgradeRefusal;
use qymcad_doc::LoadError;
use qymcad_mesh::MeshRefusal;
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

use crate::bundle::ContentWeight;
use crate::format::FormatId;

/// Why a file was not read or written. Nothing of a refused file is taken.
#[derive(Clone, Debug, PartialEq)]
pub enum FileRefusal {
    /// The bytes are not a file of the format they were read as.
    NotThisFormat {
        /// The format they were read as.
        format: FormatId,
    },
    /// The format is not read through this door: a project through the bundle, an exact file through the kernel.
    NotReadHere {
        /// The format asked.
        format: FormatId,
    },
    /// The format is not written through this door.
    NotWrittenHere {
        /// The format asked.
        format: FormatId,
    },
    /// The file ends before what it announces.
    Truncated {
        /// The format read.
        format: FormatId,
    },
    /// The file does not hold what its format says at a place.
    Broken {
        /// The format read.
        format: FormatId,
        /// Where.
        at: FileSpot,
    },
    /// A number of the file is NaN or infinite.
    NotFinite {
        /// The format read.
        format: FormatId,
        /// Where.
        at: FileSpot,
        /// The number as it was read: the word of a text file as it stands (`nan`, `1e39`), the value of a binary
        /// one as a number is written (`NaN`, `inf`, `-inf`); for a writer, the value handed to it. Empty where no
        /// single number is named (a curve judged whole).
        read: String,
    },
    /// An index names an item the file does not have, or is negative or not a whole number.
    IndexOutOfRange {
        /// The format read.
        format: FormatId,
        /// Where.
        at: FileSpot,
    },
    /// The file nests deeper than the reader follows.
    TooDeep {
        /// The format read.
        format: FormatId,
        /// The deepest level followed.
        limit: usize,
    },
    /// The file makes more of something than the reader takes: pieces placed, triangles, curves, bytes.
    TooMany {
        /// What was counted.
        what: CountWhat,
        /// The most taken.
        limit: u64,
    },
    /// The file holds nothing the format draws, or a writer was given nothing to write.
    Empty {
        /// The format.
        format: FormatId,
    },
    /// The file names a unit the program does not know.
    UnknownUnit {
        /// The format read.
        format: FormatId,
        /// The word the file gives.
        word: String,
    },
    /// A file the read one names beside itself (a glTF buffer, an OBJ material library) was not read.
    SideFile {
        /// The name the file gives.
        name: String,
        /// Why.
        why: SideWhy,
    },
    /// A mesh the file gives was refused.
    Mesh {
        /// Why.
        refusal: MeshRefusal,
    },
    /// A tree handed to a writer, or made by a reader, does not hang together.
    Tree {
        /// The place of the node in the tree.
        node: usize,
        /// What is wrong with it.
        why: TreeFault,
    },
    /// The document of a bundle was refused.
    Document {
        /// Why.
        error: LoadError,
    },
    /// The document of a bundle is of a schema this build does not bring up: a newer one, an earlier one no released
    /// program wrote, or a text its schema's shapes do not read.
    Schema {
        /// Why.
        refusal: UpgradeRefusal,
    },
    /// An empty document would be written over a file that holds work.
    EmptyOverFull {
        /// How much the file on the disk holds.
        existing: ContentWeight,
    },
    /// The disk refused.
    Disk {
        /// The refusal of the folder door.
        refusal: qymcad_home::Refusal,
    },
}

/// A place in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileSpot {
    /// The file as a whole.
    Whole,
    /// A line of a text file, counted from 1.
    Line {
        /// The line.
        line: usize,
    },
    /// A byte of a binary file, counted from 0.
    Byte {
        /// The offset.
        offset: usize,
    },
    /// An element of the file's structure, by kind and number counted from 1.
    Element {
        /// The kind.
        kind: ElementKind,
        /// The number.
        number: usize,
    },
    /// An entry of a package (a zip), by its name.
    Entry {
        /// The name.
        name: String,
    },
    /// An element of a binary file by kind and number counted from 1, at the byte the number in question starts at.
    ElementAt {
        /// The kind.
        kind: ElementKind,
        /// The number.
        number: usize,
        /// The byte, counted from 0.
        offset: usize,
    },
    /// An item of an element of a binary file - a value of a glTF accessor - by the element's kind and number and the
    /// item's number, each counted from 1, at the byte the item starts at.
    ItemAt {
        /// The kind of the element.
        kind: ElementKind,
        /// The number of the element.
        number: usize,
        /// The number of the item in it.
        item: usize,
        /// The byte, counted from 0.
        offset: usize,
    },
    /// An element of a text file by its kind and the line it stands on, counted from 1.
    ElementOnLine {
        /// The kind.
        kind: ElementKind,
        /// The line.
        line: usize,
    },
    /// An element by its kind and the name the file gives it (the id of a 3MF or AMF object, the name of a part of a
    /// package).
    Named {
        /// The kind.
        kind: ElementKind,
        /// The name.
        name: String,
    },
}

/// The kinds of element a [`FileSpot::Element`] names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementKind {
    /// A vertex.
    Vertex,
    /// A triangle (a facet of STL, a face of PLY).
    Triangle,
    /// A glTF accessor.
    Accessor,
    /// A glTF node.
    Node,
    /// A glTF buffer or buffer view.
    Buffer,
    /// A 3MF or AMF object.
    Object,
    /// A 3MF component or build item.
    Component,
    /// An AMF constellation or instance.
    Constellation,
    /// A header of a file (PLY, IGES global section).
    Header,
    /// A curve handed to a drawing writer.
    Curve,
    /// A transform placing an item or a component (3MF).
    Transform,
    /// The model part of a package (3MF).
    ModelPart,
}

/// What a [`FileRefusal::TooMany`] counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountWhat {
    /// Pieces and placements: nodes, components, instances, inserts.
    Pieces,
    /// Triangles.
    Triangles,
    /// Curves of a drawing.
    Curves,
    /// Bytes of one entry of a package.
    Bytes,
}

/// Why a side file was not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideWhy {
    /// The name leaves the folder of the file: absolute, or through `..`.
    Outside,
    /// No such file beside the read one, or no folder to look in.
    Missing,
}

/// What is wrong with a node of a [`crate::MeshTree`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeFault {
    /// Its parent does not stand before it.
    ParentNotBefore,
    /// The node it repeats does not stand before it, or carries no piece.
    RepeatNotAPiece,
    /// Its triangle colours are neither none nor one per triangle.
    ColoursMismatched {
        /// The colours given.
        colours: usize,
        /// The triangles of its mesh.
        triangles: usize,
    },
}

impl FileRefusal {
    /// The catalogue key of the refusal.
    #[must_use]
    pub fn key(&self) -> Key {
        match self {
            FileRefusal::NotThisFormat { .. } => key!("io-not-this-format"),
            FileRefusal::NotReadHere { .. } => key!("io-not-read-here"),
            FileRefusal::NotWrittenHere { .. } => key!("io-not-written-here"),
            FileRefusal::Truncated { .. } => key!("io-truncated"),
            FileRefusal::Broken { .. } => key!("io-broken"),
            FileRefusal::NotFinite { .. } => key!("io-not-finite"),
            FileRefusal::IndexOutOfRange { .. } => key!("io-index-out-of-range"),
            FileRefusal::TooDeep { .. } => key!("io-too-deep"),
            FileRefusal::TooMany { .. } => key!("io-too-many"),
            FileRefusal::Empty { .. } => key!("io-empty"),
            FileRefusal::UnknownUnit { .. } => key!("io-unknown-unit"),
            FileRefusal::SideFile { why: SideWhy::Outside, .. } => key!("io-side-file-outside"),
            FileRefusal::SideFile { why: SideWhy::Missing, .. } => key!("io-side-file-missing"),
            FileRefusal::Mesh { .. } => key!("io-mesh-refused"),
            FileRefusal::Tree { .. } => key!("io-tree-broken"),
            FileRefusal::Document { .. } => key!("io-document-refused"),
            FileRefusal::Schema { .. } => key!("io-schema-refused"),
            FileRefusal::EmptyOverFull { .. } => key!("io-empty-over-full"),
            FileRefusal::Disk { .. } => key!("io-disk"),
        }
    }
}

/// The name of a format as an argument: a name in no language, shown as it is.
fn format_arg(format: FormatId) -> Arg {
    Arg::Text(format.format().name.to_owned())
}

impl Said for FileRefusal {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            FileRefusal::NotThisFormat { format }
            | FileRefusal::NotReadHere { format }
            | FileRefusal::NotWrittenHere { format }
            | FileRefusal::Truncated { format }
            | FileRefusal::Empty { format } => phrase.with("format", format_arg(*format)),
            FileRefusal::Broken { format, at }
            | FileRefusal::NotFinite { format, at, .. }
            | FileRefusal::IndexOutOfRange { format, at } => {
                phrase.with("format", format_arg(*format)).with("at", Arg::Phrase(Box::new(at.phrase())))
            }
            FileRefusal::TooDeep { format, limit } => {
                phrase.with("format", format_arg(*format)).with("limit", Arg::count(*limit))
            }
            FileRefusal::TooMany { what, limit } => {
                phrase.with("what", Arg::Phrase(Box::new(what.phrase()))).with("limit", Arg::count(*limit))
            }
            FileRefusal::UnknownUnit { format, word } => {
                phrase.with("format", format_arg(*format)).with("word", Arg::Text(word.clone()))
            }
            FileRefusal::SideFile { name, why: SideWhy::Outside | SideWhy::Missing } => {
                phrase.with("name", Arg::Text(name.clone()))
            }
            FileRefusal::Mesh { refusal } => phrase.with("why", Arg::Phrase(Box::new(refusal.phrase()))),
            FileRefusal::Tree { node, why } => {
                phrase.with("node", Arg::place(*node)).with("why", Arg::Phrase(Box::new(why.phrase())))
            }
            FileRefusal::Document { error } => phrase.with("why", Arg::Phrase(Box::new(error.phrase()))),
            FileRefusal::Schema { refusal } => phrase.with("why", Arg::Phrase(Box::new(refusal.phrase()))),
            FileRefusal::EmptyOverFull { existing } => phrase.with("count", Arg::count(existing.records)),
            FileRefusal::Disk { refusal } => phrase.with("why", Arg::Phrase(Box::new(refusal.phrase.clone()))),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            FileRefusal::NotThisFormat { .. }
            | FileRefusal::Truncated { .. }
            | FileRefusal::Broken { .. }
            | FileRefusal::NotFinite { .. }
            | FileRefusal::IndexOutOfRange { .. }
            | FileRefusal::TooDeep { .. }
            | FileRefusal::TooMany { .. }
            | FileRefusal::Empty { .. }
            | FileRefusal::UnknownUnit { .. }
            | FileRefusal::SideFile { .. }
            | FileRefusal::EmptyOverFull { .. } => Tone::Refusal,
            FileRefusal::NotReadHere { .. } | FileRefusal::NotWrittenHere { .. } | FileRefusal::Tree { .. } => {
                Tone::Error
            }
            // a refusal that wraps another says it in the tone of the one it wraps
            FileRefusal::Mesh { refusal } => refusal.tone(),
            FileRefusal::Document { error } => error.tone(),
            FileRefusal::Schema { refusal } => refusal.tone(),
            FileRefusal::Disk { refusal } => refusal.tone,
        }
    }
}

impl FileSpot {
    /// The place as a phrase.
    #[must_use]
    pub fn phrase(&self) -> Phrase {
        match self {
            FileSpot::Whole => Phrase::new(key!("io-spot-whole")),
            FileSpot::Line { line } => Phrase::new(key!("io-spot-line")).with("line", Arg::count(*line)),
            FileSpot::Byte { offset } => Phrase::new(key!("io-spot-byte")).with("offset", Arg::count(*offset)),
            FileSpot::Element { kind, number } => Phrase::new(key!("io-spot-element"))
                .with("kind", Arg::Phrase(Box::new(Phrase::new(kind.key()))))
                .with("number", Arg::count(*number)),
            FileSpot::Entry { name } => Phrase::new(key!("io-spot-entry")).with("name", Arg::Text(name.clone())),
            FileSpot::ElementAt { kind, number, offset } => Phrase::new(key!("io-spot-element-at"))
                .with("kind", Arg::Phrase(Box::new(Phrase::new(kind.key()))))
                .with("number", Arg::count(*number))
                .with("offset", Arg::count(*offset)),
            FileSpot::ItemAt { kind, number, item, offset } => Phrase::new(key!("io-spot-item-at"))
                .with("kind", Arg::Phrase(Box::new(Phrase::new(kind.key()))))
                .with("number", Arg::count(*number))
                .with("item", Arg::count(*item))
                .with("offset", Arg::count(*offset)),
            FileSpot::ElementOnLine { kind, line } => Phrase::new(key!("io-spot-element-on-line"))
                .with("kind", Arg::Phrase(Box::new(Phrase::new(kind.key()))))
                .with("line", Arg::count(*line)),
            FileSpot::Named { kind, name } => Phrase::new(key!("io-spot-named"))
                .with("kind", Arg::Phrase(Box::new(Phrase::new(kind.key()))))
                .with("name", Arg::Text(name.clone())),
        }
    }
}

impl ElementKind {
    /// The catalogue key of the kind.
    #[must_use]
    pub const fn key(self) -> Key {
        match self {
            ElementKind::Vertex => key!("io-element-vertex"),
            ElementKind::Triangle => key!("io-element-triangle"),
            ElementKind::Accessor => key!("io-element-accessor"),
            ElementKind::Node => key!("io-element-node"),
            ElementKind::Buffer => key!("io-element-buffer"),
            ElementKind::Object => key!("io-element-object"),
            ElementKind::Component => key!("io-element-component"),
            ElementKind::Constellation => key!("io-element-constellation"),
            ElementKind::Header => key!("io-element-header"),
            ElementKind::Curve => key!("io-element-curve"),
            ElementKind::Transform => key!("io-element-transform"),
            ElementKind::ModelPart => key!("io-element-model-part"),
        }
    }
}

impl CountWhat {
    /// What was counted, as a phrase.
    #[must_use]
    pub fn phrase(self) -> Phrase {
        Phrase::new(match self {
            CountWhat::Pieces => key!("io-count-pieces"),
            CountWhat::Triangles => key!("io-count-triangles"),
            CountWhat::Curves => key!("io-count-curves"),
            CountWhat::Bytes => key!("io-count-bytes"),
        })
    }
}

impl TreeFault {
    /// The fault as a phrase.
    #[must_use]
    pub fn phrase(self) -> Phrase {
        match self {
            TreeFault::ParentNotBefore => Phrase::new(key!("io-tree-parent-not-before")),
            TreeFault::RepeatNotAPiece => Phrase::new(key!("io-tree-repeat-not-a-piece")),
            TreeFault::ColoursMismatched { colours, triangles } => Phrase::new(key!("io-tree-colours-mismatched"))
                .with("colours", Arg::count(colours))
                .with("triangles", Arg::count(triangles)),
        }
    }
}

impl From<MeshRefusal> for FileRefusal {
    fn from(refusal: MeshRefusal) -> FileRefusal {
        FileRefusal::Mesh { refusal }
    }
}
