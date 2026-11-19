//! The one container of a document: a project (`.qcad`), a library part (`.qpart`) and a template are each a
//! [`Bundle`], read by [`read_bundle`], written by [`write_bundle`], put on the disk by [`save_bundle`].
//!
//! A bundle is a zip of: `bundle.ron` (what kind of bundle, and the schema its document is written in:
//! [`qymcad_compat::SCHEMA`]), `document.ron` (the [`DocumentFile`], authored data
//! only), `sources/<id>.<ext>` (the embedded originals of imports, with `sources.ron` holding the digest of each),
//! `workbenches/<code>.ron` (the section each add-on keeps, byte for byte), `part.ron` (the manifest of a library
//! part), `thumbnail.png`, and the `cache/` section: the derived data of the rebuild (`cache/derived.bin`, opaque
//! here, stamped by the rebuild with the [`DocKey`] of the document it was derived from) and the shapes of the bodies
//! (`cache/brep/<body>.brep`). [`open_bundle_with`] hands the cache to the rebuild's reader with the key of the
//! document it read, and keeps it only when the reader takes it; a cache of another document or one that does not
//! read is dropped and a rebuild follows, so a stale cache cannot reach the screen: it is derived, and a rebuild makes
//! it again. The one stamp is the rebuild's, beside the version of its layout.
//!
//! The schema is read first. A bundle of the current schema is read as it is; a bundle of an earlier one - the
//! released program wrote schema 2, with `meta.ron` in place of the head, the meshes it derived beside the document and
//! no cache this build reads - has its document brought to the current schema by [`qymcad_compat::upgrade`], which
//! says what it left out ([`Bundle::upgraded`]), and the meshes and faces it kept of its bodies are handed on unread
//! ([`Bundle::kept`]) for the file to show while it is rebuilt; a bundle of a newer schema is refused in words.

mod package;
mod store;

pub use package::{read_bundle, read_part_manifest, read_thumbnail, write_bundle};
pub use store::{OverwriteGuard, Saved, save_bundle};

use qymcad_compat::{KeptFiles, KeptNames, UpgradeNote};
use qymcad_doc::{DocKey, DocumentFile, Loaded, NameTable, SpecSource, from_file};
use qymcad_kernel_port::BodyBlobs;
use serde::{Deserialize, Serialize};

use crate::refusal::FileRefusal;

/// What a bundle holds a document for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BundleKind {
    /// A document a person works on.
    Project,
    /// A component kept in the library, to be inserted into assemblies.
    Part,
    /// A document new documents start from; written without a cache.
    Template,
}

/// The bytes of a PNG picture, opaque here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PngBytes {
    /// The bytes.
    pub bytes: Vec<u8>,
}

/// The derived data of the rebuild as it serialises it, opaque here: the rebuild writes and reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheBytes {
    /// The bytes.
    pub bytes: Vec<u8>,
}

/// The cache section: what a rebuild derived from the document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleCache {
    /// The derived data: meshes, faces, node states, the names table, stamped by the rebuild with the key of the
    /// document it was derived from.
    pub derived: CacheBytes,
    /// The shapes of the bodies, as the kernel saved them.
    pub blobs: BodyBlobs,
}

/// The meshes and faces of the bodies a bundle of schema 2 kept beside its document (`meshes/<id>.ron`,
/// `faces/<id>.ron`), unread, with the names the step of its document gives them: what the file shows the moment it
/// opens, while the rebuild makes its bodies again ([`qymcad_compat::kept_body`] reads them).
#[derive(Clone, Debug, PartialEq)]
pub struct KeptGeometry {
    /// The names the step gave.
    pub names: KeptNames,
    /// The files of every body whose mesh and faces are both in the bundle.
    pub bodies: Vec<KeptBytes>,
}

/// The files of one kept body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptBytes {
    /// The old id of the body.
    pub id: u64,
    /// `meshes/<id>.ron`.
    pub mesh: Vec<u8>,
    /// `faces/<id>.ron`.
    pub faces: Vec<u8>,
    /// `brep/<id>.brep`: the exact shape as the released kernel wrote it, every face and edge marked with the descriptor
    /// of its name in the document's table (`qymcad_kernel_port::KernelSession::load_released` reads it); `None` when the
    /// file kept no shape of the body.
    pub released: Option<Vec<u8>>,
}

impl KeptBytes {
    /// The files as the reader of a kept body takes them.
    #[must_use]
    pub fn files(&self) -> KeptFiles<'_> {
        KeptFiles { id: self.id, mesh: &self.mesh, faces: &self.faces }
    }
}

/// The manifest of a library part: what the library shows without opening the document.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartManifest {
    /// The name of the part, as the person gave it.
    pub name: String,
    /// A line or two shown on hover and in the properties.
    #[serde(default)]
    pub description: String,
    /// Words to find it by.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Who drew it.
    #[serde(default)]
    pub author: String,
}

/// A bundle in memory: the document and what travels with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Bundle {
    /// What the bundle holds a document for.
    pub kind: BundleKind,
    /// The document file, the bytes of its embedded originals inside it.
    pub document: DocumentFile,
    /// The cache section, where there is one.
    pub cache: Option<BundleCache>,
    /// The manifest of a library part.
    pub part: Option<PartManifest>,
    /// A picture of the document.
    pub thumbnail: Option<PngBytes>,
    /// What bringing the document from an earlier schema did, when the bundle was of one; `None` for a bundle of the
    /// current schema and for every bundle written. Said to the person once, when the document is opened.
    pub upgraded: Option<UpgradeNote>,
    /// The bodies a bundle of an earlier schema kept beside its document; `None` for a bundle of the current schema
    /// and for every bundle written.
    pub kept: Option<KeptGeometry>,
    /// The topological names the records of a library part read, as the part's own rebuild gives them: what its copy
    /// put into another document reads its faces and edges by, the part being written without a cache. `None` for a
    /// project and a template.
    pub names: Option<NameTable>,
}

/// How much work a document holds: its records beyond the root assembly. What tells an empty document from a full
/// one when a file is written over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ContentWeight {
    /// The records.
    pub records: u64,
}

/// The weight of a document file: every record it holds beyond the root assembly.
#[must_use]
pub fn content_weight(document: &DocumentFile) -> ContentWeight {
    let counts = [
        document.params.len(),
        document.names.len(),
        document.sketches.len(),
        document.timeline.nodes.len(),
        document.planes.len(),
        document.points.len(),
        document.axes.len(),
        document.components.items.len().saturating_sub(1),
        document.connectors.len(),
        document.joints.len(),
        document.mates.len(),
        document.relations.len(),
        document.comp_patterns.len(),
        document.external_refs.len(),
        document.sources.len(),
        document.free_contours.len(),
    ];
    let records = counts.iter().map(|c| u64::try_from(*c).unwrap_or(u64::MAX)).fold(0u64, u64::saturating_add);
    ContentWeight { records }
}

/// A bundle opened: the document checked and built, and the cache where its stamp is the document's key.
#[derive(Clone, Debug)]
pub struct Opened {
    /// What the bundle holds the document for.
    pub kind: BundleKind,
    /// The document, its next id and the build that wrote it.
    pub loaded: Loaded,
    /// The cache, only when it was derived from exactly this document.
    pub cache: Option<BundleCache>,
    /// The manifest of a library part.
    pub part: Option<PartManifest>,
    /// The picture of the document.
    pub thumbnail: Option<PngBytes>,
    /// What bringing the document from an earlier schema did, when it was of one.
    pub upgraded: Option<UpgradeNote>,
    /// The bodies an earlier schema kept beside the document.
    pub kept: Option<KeptGeometry>,
}

/// The document of a bundle checked and built ([`from_file`]), its cache as the bundle holds it: whether the cache was
/// derived from this very document is its reader's to say ([`open_bundle_with`]).
fn open_bundle(bundle: Bundle, specs: &dyn SpecSource) -> Result<Opened, FileRefusal> {
    let Bundle { kind, document, cache, part, thumbnail, upgraded, kept, names: _ } = bundle;
    let loaded = from_file(document, specs).map_err(|error| FileRefusal::Document { error })?;
    Ok(Opened { kind, loaded, cache, part, thumbnail, upgraded, kept })
}

/// The derived data of a bundle's cache as the reader of the rebuild read it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CacheRead<T, E> {
    /// Read: the document opens without being rebuilt.
    Read {
        /// The derived data.
        derived: T,
    },
    /// The bundle held no cache of this very document.
    NoCache,
    /// The reader refused the bytes; the cache was dropped whole, its shapes with it, and a rebuild follows.
    Refused {
        /// Why.
        why: E,
    },
}

/// A bundle opened with the derived data of its cache read back.
#[derive(Clone, Debug)]
pub struct OpenedWith<T, E> {
    /// The bundle opened; its cache only when the reader read it.
    pub opened: Opened,
    /// What the reader made of the cache.
    pub derived: CacheRead<T, E>,
}

/// THE OPEN PATH of a document with its derived data: the document checked and built ([`from_file`]), then the bytes
/// of its cache handed with the document's own key to `decode`, the reader of the rebuild that wrote them, which checks
/// the version of its layout and its stamp against the key. The files hold the bytes opaque; only the rebuild reads
/// them. A cache the reader refuses is dropped whole, so a stale or damaged cache cannot reach the screen.
///
/// # Errors
///
/// As `open_bundle`.
pub fn open_bundle_with<T, E>(
    bundle: Bundle,
    specs: &dyn SpecSource,
    decode: fn(&[u8], &DocKey) -> Result<T, E>,
) -> Result<OpenedWith<T, E>, FileRefusal> {
    let mut opened = open_bundle(bundle, specs)?;
    let derived = match &opened.cache {
        None => CacheRead::NoCache,
        Some(cache) => match decode(&cache.derived.bytes, &opened.loaded.document.authored_key()) {
            Ok(derived) => CacheRead::Read { derived },
            Err(why) => CacheRead::Refused { why },
        },
    };
    if matches!(derived, CacheRead::Refused { .. }) {
        opened.cache = None;
    }
    Ok(OpenedWith { opened, derived })
}
