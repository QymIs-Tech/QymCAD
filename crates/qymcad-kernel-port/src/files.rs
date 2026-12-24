//! What crosses the port in and out of files: the shape bytes of a body (one blob version, saved in the bundle), the
//! exact exchange formats, the tree an exact file is read into, the tree written out, and how an exchange fails. The
//! one job owned here is "the typed form of a file's content"; the readers and writers are the implementation's, and
//! they work on bytes: an embedded source is read from the bundle's bytes, never through a temporary file.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_math::{Box3, Placement, Rgb};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use serde::{Deserialize, Serialize};

use crate::{BodyKey, NameId};

/// The exact shape of one body as the kernel saves it: the shape and the names of its faces and edges, without
/// triangulation, in the one blob version the kernel reads. Opaque to everyone else. Shared, not copied: the solids of
/// one read of a large STEP file are hundreds of megabytes, and a rebuild hands each of them on several times.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShapeBytes {
    bytes: Arc<[u8]>,
}

impl ShapeBytes {
    /// Bytes the kernel wrote.
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> ShapeBytes {
        ShapeBytes { bytes: bytes.into() }
    }

    /// The bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The bytes, shared: a copy kept elsewhere is the same buffer.
    #[must_use]
    pub fn shared(&self) -> &Arc<[u8]> {
        &self.bytes
    }
}

/// One saved body: its key and its shape.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyBlob {
    /// The body.
    pub body: BodyKey,
    /// Its shape.
    pub shape: ShapeBytes,
}

/// The saved bodies of a document, as the bundle stores them.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BodyBlobs {
    /// The bodies.
    pub blobs: Vec<BodyBlob>,
}

/// The exact formats: files that carry faces and edges rather than triangles.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExactFormat {
    /// ISO 10303-21.
    Step,
    /// IGES 5.3.
    Iges,
}

/// The unit a file is written in. The model is in millimetres; a file in inches carries converted coordinates and says
/// so in its header.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LengthUnit {
    /// Millimetres.
    Millimetre,
    /// Inches.
    Inch,
}

/// Where the bytes of an exact file come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExchangeSource {
    /// A file on disk, chosen by the person.
    File {
        /// Its path.
        path: PathBuf,
    },
    /// Bytes already in memory: a source embedded in the document.
    Bytes {
        /// The bytes.
        bytes: Arc<[u8]>,
    },
}

/// The place of a node in the flat list of a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeIndex {
    /// The place, from 0.
    pub index: u32,
}

/// The place of a face among the faces of a read solid, in the order of its display mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FaceIndex {
    /// The place, from 0.
    pub index: u32,
}

/// A colour a file gives one face of a solid it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ReadFaceColour {
    /// The face.
    pub face: FaceIndex,
    /// Its colour.
    pub colour: Rgb,
}

/// The name a face of a read solid landed as: what turns a colour the file gives a face by its place
/// ([`ReadFaceColour`]) into a colour of a named face once the solid lands by [`crate::Work::LandImport`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ReadFaceName {
    /// The face, by its place among the faces of the solid as read.
    pub face: FaceIndex,
    /// The name of the landed face it is part of: its own, or the name of the neighbour it was merged into when the
    /// landing cleaned the solid.
    pub name: NameId,
}

/// One node of a tree read from a file: a product, an occurrence, a group.
#[derive(Clone, Debug, PartialEq)]
pub struct ImportNode {
    /// The name the file gives it, in UTF-8 (IGES names read as UTF-8 or Windows-1251); `None` where it gives none.
    pub name: Option<String>,
    /// Its parent; `None` at the top.
    pub parent: Option<NodeIndex>,
    /// Where it stands in its parent.
    pub place: Placement,
    /// The solid it carries; `None` for a group.
    pub solid: Option<SolidOfFile>,
    /// Its colour, where the file gives one (surface, generic or the majority of its faces).
    pub colour: Option<Rgb>,
    /// For a repeated occurrence of a product: the node of its first occurrence. The file holds the product once,
    /// and so does the reading.
    pub repeat_of: Option<NodeIndex>,
    /// Colours of single faces of its solid.
    pub face_colours: Vec<ReadFaceColour>,
}

/// The place of a solid among the solids of a read file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SolidOfFile {
    /// The place, from 0.
    pub index: u32,
}

/// One solid read from a file: its exact shape, landed later by [`crate::Work::LandImport`], how large it is and how
/// many faces it has. Its faces have no names yet (they are named by where they lie when the solid lands); a colour of
/// one counts it by its place ([`ReadFaceColour`]). It is meshed when it lands.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadSolid {
    /// The shape.
    pub shape: ShapeBytes,
    /// The box of its points in its own frame, as large as a display mesh of it.
    pub bounds: Box3,
    /// How many faces it has.
    pub faces: u32,
}

/// An exact file read with its structure. An IGES file with neither subfigures nor solids of its own (loose
/// surfaces, sewn) comes as one node per solid.
#[derive(Clone, Debug, PartialEq)]
pub struct ExactTree {
    /// The nodes, each naming its parent by place.
    pub nodes: Vec<ImportNode>,
    /// The solids, in the order [`ImportNode::solid`] counts them.
    pub solids: Vec<ReadSolid>,
    /// The nodes whose shape gave no face, left with no solid: an empty product of a file read beside its solids,
    /// said to the person rather than refusing the whole file.
    pub skipped: Vec<NodeIndex>,
}

/// A colour of one face of a body written out, by the face's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WriteFaceColour {
    /// The face.
    pub face: NameId,
    /// Its colour.
    pub colour: Rgb,
}

/// One node of a tree written out: an assembly, a part, an occurrence of a part met before.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportNode {
    /// The name written; names past ASCII are spelled as ISO 10303-21 holds them (`\X2\`, `\X4\`).
    pub name: String,
    /// Its parent; `None` at the top.
    pub parent: Option<NodeIndex>,
    /// Where it stands in its parent.
    pub place: Placement,
    /// The held body of a part; `None` for an assembly.
    pub body: Option<BodyKey>,
    /// For a repeated occurrence: the node whose product it repeats.
    pub same_as: Option<NodeIndex>,
    /// Its colour.
    pub colour: Option<Rgb>,
    /// Colours of single faces of its body.
    pub face_colours: Vec<WriteFaceColour>,
}

/// A tree to write out. A flat export is a tree of parts at the top.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ExportTree {
    /// The nodes, each naming its parent by place.
    pub nodes: Vec<ExportNode>,
}

/// Why an exchange did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExchangeError {
    /// The file is not there.
    FileMissing {
        /// The path asked.
        path: PathBuf,
    },
    /// The file is not a readable file of the format.
    NotReadable {
        /// The format it was read as.
        format: ExactFormat,
    },
    /// The file was read and holds no shape.
    NothingInside {
        /// The format it was read as.
        format: ExactFormat,
    },
    /// The tree to write is empty.
    NothingToWrite,
    /// The tree names a body the session does not hold.
    BodyNotHeld {
        /// The body.
        body: BodyKey,
    },
    /// The writer failed.
    WriteFailed {
        /// The format being written.
        format: ExactFormat,
    },
    /// The person asked it to stop: nothing of the file is kept.
    Stopped,
}

impl ExchangeError {
    /// The catalogue key of the error.
    #[must_use]
    pub fn key(&self) -> Key {
        match self {
            ExchangeError::FileMissing { .. } => key!("kernel-file-missing"),
            ExchangeError::NotReadable { .. } => key!("kernel-file-not-readable"),
            ExchangeError::NothingInside { .. } => key!("kernel-file-nothing-inside"),
            ExchangeError::NothingToWrite => key!("kernel-nothing-to-write"),
            ExchangeError::BodyNotHeld { .. } => key!("kernel-write-body-not-held"),
            ExchangeError::WriteFailed { .. } => key!("kernel-write-failed"),
            ExchangeError::Stopped => key!("kernel-stopped"),
        }
    }
}

/// The name of a format.
fn format_name(format: ExactFormat) -> Arg {
    Arg::Phrase(Box::new(Phrase::new(match format {
        ExactFormat::Step => key!("kernel-format-step"),
        ExactFormat::Iges => key!("kernel-format-iges"),
    })))
}

impl Said for ExchangeError {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match self {
            ExchangeError::FileMissing { path } => phrase.with("path", Arg::path(path)),
            ExchangeError::NotReadable { format }
            | ExchangeError::NothingInside { format }
            | ExchangeError::WriteFailed { format } => phrase.with("format", format_name(*format)),
            ExchangeError::NothingToWrite | ExchangeError::BodyNotHeld { .. } | ExchangeError::Stopped => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ExchangeError::FileMissing { .. }
            | ExchangeError::NotReadable { .. }
            | ExchangeError::NothingInside { .. }
            | ExchangeError::NothingToWrite => Tone::Refusal,
            ExchangeError::BodyNotHeld { .. } | ExchangeError::WriteFailed { .. } => Tone::Error,
            // the person asked it to stop
            ExchangeError::Stopped => Tone::Info,
        }
    }
}
