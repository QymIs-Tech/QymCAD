//! The bundle as a zip: the one writer and the one reader of its entries.

use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read, Seek, Write};
use std::sync::Arc;

use qymcad_compat::{KeptNames, SCHEMA, UpgradeNote, UpgradeRefusal, upgrade};
use qymcad_doc::{DocumentFile, NameTable, Section, SideFile, SideName, SourceEntry, to_ron};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey, ShapeBytes};
use qymcad_threads::ThreadBudget;
use qymcad_value::Code;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::bundle::{Bundle, BundleCache, BundleKind, CacheBytes, KeptBytes, KeptGeometry, PartManifest, PngBytes};
use crate::format::FormatId;
use crate::limits::ReadLimits;
use crate::refusal::{CountWhat, FileRefusal, FileSpot};

/// The entry naming the kind of the bundle and the schema of its document.
const HEAD: &str = "bundle.ron";
/// The entry naming the schema of a bundle of schema 2, which wrote no [`HEAD`].
const OLD_META: &str = "meta.ron";
/// The picture of a bundle of schema 2.
const OLD_THUMBNAIL: &str = "thumb.png";
/// The entry of the document.
const DOCUMENT: &str = "document.ron";
/// The entry of the digests of the embedded originals.
const SOURCES: &str = "sources.ron";
/// The folder of the sections add-ons keep, one `<code>.ron` each, its side files in `<code>.side/`.
const SECTIONS_FOLDER: &str = "workbenches/";
/// The extension of a section of an add-on.
const SECTION_EXTENSION: &str = ".ron";
/// The ending of the folder of the side files of a section, after its code.
const SIDE_FOLDER: &str = ".side/";
/// The entry of the digests of the side files of a section, in their folder: its name starts with a dot, which no
/// name of a side file does.
const SIDE_DIGESTS: &str = ".digests.ron";
/// The entry of the manifest of a library part.
const PART: &str = "part.ron";
/// The entry of the picture.
const THUMBNAIL: &str = "thumbnail.png";
/// The entry of the names a library part's records read.
const NAMES: &str = "names.ron";
/// The entry of the derived data.
const DERIVED: &str = "cache/derived.bin";
/// The bytes of the derived data one entry holds: the rest goes into entries of its own, each packed on a thread of its
/// own.
const DERIVED_PIECE: usize = 1 << 23;
/// The folder of the shapes of the bodies.
const BREP_FOLDER: &str = "cache/brep/";
/// The extension of a shape of a body.
const BREP_EXTENSION: &str = ".brep";
/// The entry of the bodies whose shape is written once, under another body.
const BREP_SAME: &str = "cache/brep/same.ron";

/// A body whose shape is the very shape of another: the file writes the shape once. Left out by a reader that knows no
/// such entry, the body is built again when it is asked for, as every body the cache lacks.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct SameShape {
    /// The body.
    body: u64,
    /// The body its shape is written under.
    written: u64,
}

/// The entry of the piece `piece` of the derived data.
fn derived_entry(piece: usize) -> String {
    if piece == 0 { DERIVED.to_owned() } else { format!("{DERIVED}.{piece}") }
}

/// What `bundle.ron` holds: the kind of the bundle and the schema its document is written in
/// ([`qymcad_compat::SCHEMA`] for a bundle this build writes).
#[derive(Serialize, Deserialize)]
struct Head {
    kind: BundleKind,
    schema_version: u32,
}

/// What `meta.ron` of a bundle of schema 2 holds: the number of its schema.
#[derive(Deserialize)]
struct OldMeta {
    schema_version: u32,
}

/// The digest of one embedded original, by the raw id of its source.
#[derive(Serialize, Deserialize)]
struct SourceDigest {
    id: u64,
    sha256: String,
}

/// The entry of an embedded original.
fn source_entry(id: u64, extension: &str) -> String {
    format!("sources/{id}.{extension}")
}

/// The entry of the file an embedded original reads beside itself at `place` among its side files: by its place, as
/// the name the original gives it may hold folders.
fn side_entry(id: u64, place: usize) -> String {
    format!("sources/{id}.side/{place}")
}

/// One entry of an embedded original in the bundle: the original, or a file it reads beside itself.
struct Packed<'s> {
    name: String,
    bytes: &'s [u8],
}

/// The entries of an embedded original: the original first, then every file it reads beside itself.
fn packed(id: u64, source: &SourceEntry) -> Vec<Packed<'_>> {
    let mut entries = vec![Packed { name: source_entry(id, &source.extension), bytes: source.bytes.bytes() }];
    entries.extend(
        source
            .side
            .iter()
            .enumerate()
            .map(|(place, side)| Packed { name: side_entry(id, place), bytes: side.bytes.bytes() }),
    );
    entries
}

/// The digest of the entries of an embedded original: of the original's bytes alone when it reads nothing beside
/// it, the digest a bundle of a file alone keeps; else of every name and its bytes in order.
fn digest_of(entries: &[Packed<'_>]) -> String {
    if let [alone] = entries {
        return digest(alone.bytes);
    }
    let mut hasher = Sha256::new();
    for entry in entries {
        hasher.update(entry.name.as_bytes());
        hasher.update(entry.bytes);
    }
    hex(&hasher.finalize())
}

/// The entry of the section an add-on of `code` keeps.
fn section_entry(code: &Code) -> String {
    format!("{SECTIONS_FOLDER}{code}{SECTION_EXTENSION}")
}

/// The folder of the side files of the section of `code`.
fn side_folder(code: &Code) -> String {
    format!("{SECTIONS_FOLDER}{code}{SIDE_FOLDER}")
}

/// The digest of one side file of a section, by its name: the FNV-1a digest the side file carries from the moment it
/// was made (the document's key is fed it), not a second digest of its bytes taken at every save as the embedded
/// originals' SHA-256 is.
#[derive(Serialize, Deserialize)]
struct SideDigest {
    name: String,
    fnv128: String,
}

/// The digest of bytes as hex.
fn digest(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// A digest as hex digits.
fn hex(sum: &[u8]) -> String {
    sum.iter().fold(String::with_capacity(64), |mut s, b| {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The format a bundle of a kind is.
fn format_of(kind: BundleKind) -> FormatId {
    match kind {
        BundleKind::Project | BundleKind::Template => FormatId::Qcad,
        BundleKind::Part => FormatId::Qpart,
    }
}

/// A refusal at an entry.
fn broken(kind: BundleKind, name: &str) -> FileRefusal {
    FileRefusal::Broken { format: format_of(kind), at: FileSpot::Entry { name: name.to_owned() } }
}

/// How a bundle is written.
#[derive(Clone, Copy, Debug, Default)]
pub struct Writing<'w> {
    /// The file being written over, where there is one: an embedded original whose digest that file records for the
    /// same source is copied from it as it lies, compressed, rather than compressed again. On an assembly with 89 MB of
    /// embedded originals that was four seconds of every save. The digest decides, never the size: an original edited
    /// in place to the same length is written again.
    pub previous: Option<&'w [u8]>,
    /// The threads the entries are compressed on; the calling thread alone when none are given. The bytes written are
    /// the same on any number of them.
    pub threads: Option<&'w ThreadBudget>,
}

/// The bytes of the bundle.
///
/// # Errors
///
/// [`FileRefusal::Document`] when the document would not read back; [`FileRefusal::Broken`] naming the entry the
/// zip writer failed on.
pub fn write_bundle(bundle: &Bundle, how: Writing<'_>) -> Result<Vec<u8>, FileRefusal> {
    let kind = bundle.kind;
    let text = to_ron(&bundle.document).map_err(|error| FileRefusal::Document { error })?;
    let mut out = Writer { entries: Vec::new(), kind };
    out.put_ron(HEAD, &Head { kind, schema_version: SCHEMA })?;
    out.put(DOCUMENT, text.as_bytes());
    out.put_sources(&bundle.document, how.previous)?;
    out.put_sections(&bundle.document, how.previous)?;
    if let Some(part) = &bundle.part {
        out.put_ron(PART, part)?;
    }
    if let Some(names) = &bundle.names {
        out.put_ron(NAMES, names)?;
    }
    if let Some(png) = &bundle.thumbnail {
        out.put(THUMBNAIL, &png.bytes);
    }
    out.put_cache(bundle)?;
    out.written(how.threads)
}

/// The previous file an entry may be copied from, and whether the entry's bytes are the ones it held there.
struct Kept<'z, 'b> {
    old: Option<&'z mut ZipArchive<Cursor<&'b [u8]>>>,
    same: bool,
}

/// One entry of a bundle being written.
enum EntryOut<'b> {
    /// Bytes to compress.
    Bytes { name: String, bytes: Cow<'b, [u8]> },
    /// A zip of the one entry, compressed already.
    Zipped { name: String, zip: Vec<u8> },
}

impl EntryOut<'_> {
    /// The name it is written under.
    fn name(&self) -> &str {
        match self {
            EntryOut::Bytes { name, .. } | EntryOut::Zipped { name, .. } => name,
        }
    }
}

/// The entries of a bundle being written, in their order, and the kind of the bundle.
struct Writer<'b> {
    entries: Vec<EntryOut<'b>>,
    kind: BundleKind,
}

/// An entry alone in a zip of its own.
struct Lone {
    name: String,
    zip: Vec<u8>,
}

/// The level the entries are compressed at: the file of an engine of 374 MB of embedded originals came to 419 MB at the
/// fastest level and to 321 MB at this one, saved in the same ten seconds.
const PACKED_AT: i64 = 3;

/// A zip of one entry, as the writer of the whole bundle copies it in.
fn zipped(name: &str, bytes: &[u8]) -> Option<Vec<u8>> {
    let options = SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(PACKED_AT));
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(name, options).ok()?;
    zip.write_all(bytes).ok()?;
    zip.finish().ok().map(Cursor::into_inner)
}

impl<'b> Writer<'b> {
    /// One entry, to be compressed.
    fn put(&mut self, name: &str, bytes: impl Into<Cow<'b, [u8]>>) {
        self.entries.push(EntryOut::Bytes { name: name.to_owned(), bytes: bytes.into() });
    }

    /// One entry of a value as RON text.
    fn put_ron<T: Serialize>(&mut self, name: &str, value: &T) -> Result<(), FileRefusal> {
        let text = ron_text(value).ok_or(broken(self.kind, name))?;
        self.put(name, text.into_bytes());
        Ok(())
    }

    /// The bytes of the bundle, every entry compressed on a thread of its own where `threads` are given.
    fn written(self, threads: Option<&ThreadBudget>) -> Result<Vec<u8>, FileRefusal> {
        let kind = self.kind;
        let pack = |entry: EntryOut<'b>| match entry {
            EntryOut::Bytes { name, bytes } => {
                zipped(&name, &bytes).map(|zip| Lone { name: name.clone(), zip }).ok_or(name)
            }
            EntryOut::Zipped { name, zip } => Ok(Lone { name, zip }),
        };
        let packed: Vec<Result<Lone, String>> = match threads {
            Some(threads) => {
                let names: Vec<String> = self.entries.iter().map(|entry| entry.name().to_owned()).collect();
                let packed = threads.map(self.entries, pack);
                packed.into_iter().zip(names).map(|(packed, name)| packed.unwrap_or(Err(name))).collect()
            }
            None => self.entries.into_iter().map(pack).collect(),
        };
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for entry in packed {
            let Lone { name, zip: alone } = entry.map_err(|name| broken(kind, &name))?;
            let copied = ZipArchive::new(Cursor::new(alone.as_slice()))
                .is_ok_and(|mut old| old.by_index_raw(0).is_ok_and(|file| zip.raw_copy_file(file).is_ok()));
            if !copied {
                return Err(broken(kind, &name));
            }
        }
        zip.finish().map(Cursor::into_inner).map_err(|_| broken(kind, DOCUMENT))
    }

    /// An entry copied as it lies from the previous file; whether it was.
    fn copy_raw(&mut self, old: &mut ZipArchive<Cursor<&[u8]>>, name: &str) -> bool {
        let Some(index) = old.index_for_name(name) else { return false };
        let mut alone = ZipWriter::new(Cursor::new(Vec::new()));
        let copied = old.by_index_raw(index).is_ok_and(|file| alone.raw_copy_file(file).is_ok());
        let Some(zip) = copied.then(|| alone.finish().ok()).flatten() else { return false };
        self.entries.push(EntryOut::Zipped { name: name.to_owned(), zip: zip.into_inner() });
        true
    }

    /// The embedded originals - each copied from `previous` as it lies where the digest it records is the one the
    /// original has now - then their digests.
    fn put_sources(&mut self, document: &'b DocumentFile, previous: Option<&[u8]>) -> Result<(), FileRefusal> {
        let mut old = previous.and_then(|p| ZipArchive::new(Cursor::new(p)).ok());
        let old_digests = recorded_digests(old.as_mut());
        let mut digests = Vec::with_capacity(document.sources.len());
        for (id, source) in &document.sources {
            let entries = packed(id.raw(), source);
            let sha256 = digest_of(&entries);
            let same = old_digests.get(&id.raw()) == Some(&sha256);
            for Packed { name, bytes } in entries {
                self.put_or_copy(Kept { old: old.as_mut(), same }, &name, bytes);
            }
            digests.push(SourceDigest { id: id.raw(), sha256 });
        }
        self.put_ron(SOURCES, &digests)
    }

    /// One entry copied as it lies from the previous file when `kept.same` says its bytes are the ones it held, else
    /// written: THE door of an entry kept across saves, for the embedded originals and the side files of sections.
    fn put_or_copy(&mut self, kept: Kept<'_, '_>, name: &str, bytes: &'b [u8]) {
        let reused = kept.same && kept.old.is_some_and(|z| self.copy_raw(z, name));
        if !reused {
            self.put(name, bytes);
        }
    }

    /// The sections add-ons keep: each main bytes, then its side files - each copied from `previous` as it lies where
    /// the digest it records is the one the file has now - and their digests.
    fn put_sections(&mut self, document: &'b DocumentFile, previous: Option<&[u8]>) -> Result<(), FileRefusal> {
        let mut old = previous.and_then(|p| ZipArchive::new(Cursor::new(p)).ok());
        for (code, section) in &document.sections {
            self.put(&section_entry(code), &**section.main());
            let folder = side_folder(code);
            let digests_entry = format!("{folder}{SIDE_DIGESTS}");
            let old_digests: BTreeMap<String, String> =
                recorded::<SideDigest>(old.as_mut(), &digests_entry).into_iter().map(|d| (d.name, d.fnv128)).collect();
            let mut digests = Vec::new();
            for side in section.sides() {
                let fnv128 = hex(&side.file.digest().to_be_bytes());
                let same = old_digests.get(side.name.as_str()) == Some(&fnv128);
                let name = format!("{folder}{}", side.name.as_str());
                self.put_or_copy(Kept { old: old.as_mut(), same }, &name, side.file.bytes());
                digests.push(SideDigest { name: side.name.as_str().to_owned(), fnv128 });
            }
            if !digests.is_empty() {
                self.put_ron(&digests_entry, &digests)?;
            }
        }
        Ok(())
    }

    /// The cache of the bodies; a template is written without one, as a new document starts from it and rebuilds.
    fn put_cache(&mut self, bundle: &'b Bundle) -> Result<(), FileRefusal> {
        if let (Some(cache), BundleKind::Project | BundleKind::Part) = (&bundle.cache, self.kind) {
            for (piece, bytes) in cache.derived.bytes.chunks(DERIVED_PIECE).enumerate() {
                self.put(&derived_entry(piece), bytes);
            }
            // by the bytes the bodies share: a part standing a thousand times is written once
            let mut written: HashMap<*const u8, u64> = HashMap::new();
            let mut same = Vec::new();
            for blob in &cache.blobs.blobs {
                let body = blob.body.bits();
                match written.entry(blob.shape.bytes().as_ptr()) {
                    Entry::Occupied(first) => same.push(SameShape { body, written: *first.get() }),
                    Entry::Vacant(place) => {
                        place.insert(body);
                        self.put(&format!("{BREP_FOLDER}{body}{BREP_EXTENSION}"), blob.shape.bytes());
                    }
                }
            }
            if !same.is_empty() {
                self.put_ron(BREP_SAME, &same)?;
            }
        }
        Ok(())
    }
}

/// The digests the previous file records, by the raw id of their source.
fn recorded_digests(old: Option<&mut ZipArchive<Cursor<&[u8]>>>) -> BTreeMap<u64, String> {
    recorded::<SourceDigest>(old, SOURCES).into_iter().map(|d| (d.id, d.sha256)).collect()
}

/// THE RECORDS OF DIGESTS the previous file keeps in its entry `name`: none when there is no previous file, no such
/// entry, or it does not read.
fn recorded<T: for<'de> Deserialize<'de>>(old: Option<&mut ZipArchive<Cursor<&[u8]>>>, name: &str) -> Vec<T> {
    old.and_then(|z| entry(z, name, u64::MAX).ok().flatten())
        .and_then(|b| ron::de::from_bytes::<Vec<T>>(&b).ok())
        .unwrap_or_default()
}

/// A value as RON text.
fn ron_text<T: Serialize>(value: &T) -> Option<String> {
    ron::ser::to_string(value).ok()
}

/// The bytes of an entry, unpacked to at most `most` bytes; `None` when the bundle has no such entry.
fn entry<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str, most: u64) -> Result<Option<Vec<u8>>, FileRefusal> {
    let Ok(file) = zip.by_name(name) else { return Ok(None) };
    let mut bytes = Vec::new();
    file.take(most.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|_| FileRefusal::Broken { format: FormatId::Qcad, at: FileSpot::Entry { name: name.to_owned() } })?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > most {
        return Err(FileRefusal::TooMany { what: CountWhat::Bytes, limit: most });
    }
    Ok(Some(bytes))
}

/// A bundle opened as a zip, its kind and the schema of its document read.
struct Package<'b> {
    zip: ZipArchive<Cursor<&'b [u8]>>,
    kind: BundleKind,
    schema: u32,
    most: u64,
}

impl<'b> Package<'b> {
    /// THE SCHEMA FIRST: a bundle names the schema of its document in its head; a bundle of schema 2 wrote no head and
    /// names it in `meta.ron` (a project) or not at all (a library part, which is schema 2 by the build that wrote it).
    fn open(bytes: &'b [u8], limits: &ReadLimits) -> Result<Package<'b>, FileRefusal> {
        let not_bundle = FileRefusal::NotThisFormat { format: FormatId::Qcad };
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| not_bundle.clone())?;
        let most = limits.entry.most;
        if let Some(head) = entry(&mut zip, HEAD, most)? {
            let head: Head = ron::de::from_bytes(&head).map_err(|_| not_bundle)?;
            return Ok(Package { zip, kind: head.kind, schema: head.schema_version, most });
        }
        if let Some(meta) = entry(&mut zip, OLD_META, most)? {
            let meta: OldMeta = ron::de::from_bytes(&meta).map_err(|_| not_bundle)?;
            return Ok(Package { zip, kind: BundleKind::Project, schema: meta.schema_version, most });
        }
        if zip.index_for_name(PART).is_some() && zip.index_for_name(DOCUMENT).is_some() {
            return Ok(Package { zip, kind: BundleKind::Part, schema: OLD_PART_SCHEMA, most });
        }
        Err(not_bundle)
    }

    /// The document of the bundle in the current schema: read as it is when the bundle names the current schema,
    /// brought up step by step from an earlier one, refused in words from a newer one.
    fn document(&mut self) -> Result<Upgraded, FileRefusal> {
        let kind = self.kind;
        let text = self.entry(DOCUMENT)?.ok_or(broken(kind, DOCUMENT))?;
        let upgraded = upgrade(&text, self.schema).map_err(|refusal| match refusal {
            UpgradeRefusal::Document { error } => FileRefusal::Document { error },
            UpgradeRefusal::NotText { .. } => broken(kind, DOCUMENT),
            other @ (UpgradeRefusal::Newer { .. }
            | UpgradeRefusal::Older { .. }
            | UpgradeRefusal::Unreadable { .. }
            | UpgradeRefusal::Broken { .. }
            | UpgradeRefusal::Mesh { .. }) => FileRefusal::Schema { refusal: other },
        })?;
        Ok(Upgraded { document: upgraded.file, note: upgraded.note, kept: upgraded.kept })
    }

    /// The picture of the bundle, under the name its schema gave it.
    fn thumbnail(&mut self) -> Result<Option<PngBytes>, FileRefusal> {
        let name = if self.schema >= HEADED { THUMBNAIL } else { OLD_THUMBNAIL };
        Ok(self.entry(name)?.map(|bytes| PngBytes { bytes }))
    }

    fn entry(&mut self, name: &str) -> Result<Option<Vec<u8>>, FileRefusal> {
        let format = format_of(self.kind);
        entry(&mut self.zip, name, self.most).map_err(|refusal| {
            if let FileRefusal::Broken { at, .. } = refusal { FileRefusal::Broken { format, at } } else { refusal }
        })
    }

    /// The sections add-ons keep, byte for byte, each with its side files. An entry of the folder whose name is no
    /// code, and a side file whose name is none or whose section the file lacks, is no section of this program and is
    /// left in the zip unread.
    fn sections(&mut self) -> Result<BTreeMap<Code, Section>, FileRefusal> {
        let names: Vec<String> =
            self.zip.file_names().filter(|n| n.starts_with(SECTIONS_FOLDER)).map(str::to_owned).collect();
        let mut sections = BTreeMap::new();
        for name in &names {
            let code = name.strip_prefix(SECTIONS_FOLDER).and_then(|n| n.strip_suffix(SECTION_EXTENSION));
            let Some(code) = code.and_then(|c| Code::new(c).ok()) else { continue };
            let bytes = self.entry(name)?.ok_or(broken(self.kind, name))?;
            sections.insert(code, Section::new(Arc::from(bytes)));
        }
        for (code, section) in &mut sections {
            let folder = side_folder(code);
            for name in &names {
                let Some(side) = name.strip_prefix(&folder).and_then(SideName::new) else { continue };
                let bytes = self.entry(name)?.ok_or(broken(self.kind, name))?;
                section.put_side(side, SideFile::new(Arc::from(bytes)));
            }
        }
        Ok(sections)
    }

    fn manifest(&mut self) -> Result<Option<PartManifest>, FileRefusal> {
        let Some(bytes) = self.entry(PART)? else { return Ok(None) };
        ron::de::from_bytes(&bytes).map(Some).map_err(|_| broken(self.kind, PART))
    }

    fn names(&mut self) -> Result<Option<NameTable>, FileRefusal> {
        let Some(bytes) = self.entry(NAMES)? else { return Ok(None) };
        ron::de::from_bytes(&bytes).map(Some).map_err(|_| broken(self.kind, NAMES))
    }

    /// The cache, or none where it is missing or does not read: it is derived, and a rebuild makes it again; its own
    /// stamp says whether it is of this build. A bundle of schema 2 has none this build reads: its meshes and shapes
    /// were derived by another rebuild.
    fn cache(&mut self) -> Option<BundleCache> {
        if self.schema < HEADED {
            return None;
        }
        let derived = self.derived()?;
        Some(BundleCache { derived, blobs: self.blobs()? })
    }

    /// The derived data, its pieces put together.
    fn derived(&mut self) -> Option<CacheBytes> {
        let mut bytes = self.entry(DERIVED).ok()??;
        let mut piece = 1;
        while let Some(more) = self.entry(&derived_entry(piece)).ok()? {
            bytes.extend(more);
            piece += 1;
        }
        Some(CacheBytes { bytes })
    }

    /// The shapes of the bodies, one several bodies share read once.
    fn blobs(&mut self) -> Option<BodyBlobs> {
        let names: Vec<String> = self
            .zip
            .file_names()
            .filter(|n| n.starts_with(BREP_FOLDER) && n.ends_with(BREP_EXTENSION))
            .map(str::to_owned)
            .collect();
        let mut blobs = Vec::with_capacity(names.len());
        let mut again = Vec::new();
        for name in names {
            let bits = name.strip_prefix(BREP_FOLDER)?.strip_suffix(BREP_EXTENSION)?.parse::<u64>().ok()?;
            let bytes = self.entry(&name).ok()??;
            blobs.push(BodyBlob { body: BodyKey::from_bits(bits), shape: ShapeBytes::new(bytes) });
        }
        let same: Vec<SameShape> =
            self.entry(BREP_SAME).ok().flatten().and_then(|b| ron::de::from_bytes(&b).ok()).unwrap_or_default();
        blobs.sort_by_key(|b| b.body);
        for SameShape { body, written } in same {
            let Ok(at) = blobs.binary_search_by_key(&BodyKey::from_bits(written), |b| b.body) else { continue };
            let shape = blobs.get(at).map(|b| b.shape.clone());
            again.extend(shape.map(|shape| BodyBlob { body: BodyKey::from_bits(body), shape }));
        }
        blobs.append(&mut again);
        blobs.sort_by_key(|b| b.body);
        Some(BodyBlobs { blobs })
    }
}

impl Package<'_> {
    /// The meshes and faces a bundle of schema 2 kept of its bodies, unread: a body whose two files are not both there,
    /// or do not unpack, is left to the rebuild.
    fn kept(&mut self, names: KeptNames) -> KeptGeometry {
        let ids: Vec<u64> = names.ids().collect();
        let mut bodies = Vec::with_capacity(ids.len());
        for id in ids {
            let mesh = self.entry(&format!("{OLD_MESHES}{id}{OLD_KEPT_EXTENSION}")).ok().flatten();
            let faces = self.entry(&format!("{OLD_FACES}{id}{OLD_KEPT_EXTENSION}")).ok().flatten();
            if let (Some(mesh), Some(faces)) = (mesh, faces) {
                bodies.push(KeptBytes { id, mesh, faces });
            }
        }
        KeptGeometry { names, bodies }
    }
}

/// The folder of the meshes a bundle of schema 2 kept of its bodies.
const OLD_MESHES: &str = "meshes/";
/// The folder of the faces of those meshes.
const OLD_FACES: &str = "faces/";
/// The extension of both.
const OLD_KEPT_EXTENSION: &str = ".ron";

/// The bundle of a file's bytes: the document with the bytes of its embedded originals put back, the cache where it
/// reads, the manifest, the picture. The document is not checked here: [`crate::open_bundle_with`] checks and builds
/// it.
///
/// # Errors
///
/// [`FileRefusal::NotThisFormat`] for bytes that are no bundle; [`FileRefusal::Document`] for a document text the
/// schema does not read; [`FileRefusal::Broken`] naming a missing embedded original or a manifest that does not
/// read; [`FileRefusal::TooMany`] for an entry that unpacks past [`ReadLimits::entry`].
pub fn read_bundle(bytes: &[u8], limits: &ReadLimits) -> Result<Bundle, FileRefusal> {
    let mut package = Package::open(bytes, limits)?;
    let kind = package.kind;
    let Upgraded { mut document, note, kept } = package.document()?;
    for (id, source) in &mut document.sources {
        let name = source_entry(id.raw(), &source.extension);
        let bytes = package.entry(&name)?.ok_or(broken(kind, &name))?;
        source.bytes = bytes.into();
        for (place, side) in source.side.iter_mut().enumerate() {
            let name = side_entry(id.raw(), place);
            side.bytes = package.entry(&name)?.ok_or(broken(kind, &name))?.into();
        }
    }
    document.sections = package.sections()?;
    let part = package.manifest()?;
    let thumbnail = package.thumbnail()?;
    let cache = package.cache();
    let kept = kept.map(|names| package.kept(names));
    let names = package.names()?;
    Ok(Bundle { kind, document, cache, part, thumbnail, upgraded: note, kept, names })
}

/// The manifest of a library part alone, without the document: what the library lists lazily.
///
/// # Errors
///
/// As [`read_bundle`]; [`FileRefusal::Broken`] at `part.ron` for a bundle without a manifest.
pub fn read_part_manifest(bytes: &[u8], limits: &ReadLimits) -> Result<PartManifest, FileRefusal> {
    let mut package = Package::open(bytes, limits)?;
    let kind = package.kind;
    package.manifest()?.ok_or(broken(kind, PART))
}

/// The picture of a bundle alone, without the document; `None` where it has none.
///
/// # Errors
///
/// As [`read_bundle`] for bytes that are no bundle.
pub fn read_thumbnail(bytes: &[u8], limits: &ReadLimits) -> Result<Option<PngBytes>, FileRefusal> {
    let mut package = Package::open(bytes, limits)?;
    package.thumbnail()
}

/// The document of a previous file in the current schema, for the weight of what it holds; `None` where it does not
/// read.
pub(crate) fn previous_document(bytes: &[u8]) -> Option<DocumentFile> {
    let mut package = Package::open(bytes, &ReadLimits::STANDARD).ok()?;
    package.document().ok().map(|upgraded| upgraded.document)
}

/// The document of a bundle in the current schema and what bringing it there did.
struct Upgraded {
    document: DocumentFile,
    note: Option<UpgradeNote>,
    kept: Option<KeptNames>,
}

/// The schema of a library part written by the released program: it wrote no head and no `meta.ron`.
const OLD_PART_SCHEMA: u32 = 2;

/// The first schema whose bundle writes its head ([`HEAD`]), its picture as [`THUMBNAIL`] and a cache this build reads
/// by its own stamp: every schema from it on keeps that shape of the bundle.
const HEADED: u32 = 3;
