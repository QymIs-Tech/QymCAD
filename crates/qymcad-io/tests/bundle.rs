//! The bundle contract: a document read back with its cache only when the cache's stamp is the document's key, a
//! template written without a cache, an embedded original reused by its digest and never by its size, and an empty
//! document refused over a file that holds work, which stays as it was; the bytes of a cache handed to the rebuild's
//! reader with the document's key, and a cache the reader refuses dropped whole.

use std::path::PathBuf;

use qymcad_doc::{
    ComponentKind, ComponentRec, DocKey, DocView, Document, DocumentFile, Edit, Grounding, History, IdAlloc, Name,
    OpName, Producer, Refusal, Settle, SideEntry, SourceRec, SpecSource, UndoCap, ValueKey, Visibility, to_file,
};
use qymcad_io::{
    Bundle, BundleCache, BundleKind, CacheBytes, CacheRead, ContentWeight, FileRefusal, OverwriteGuard, ReadLimits,
    Writing, content_weight, open_bundle_with, read_bundle, save_bundle, write_bundle,
};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey, ShapeBytes};
use qymcad_math::Placement;
use qymcad_phrase::{Phrase, key};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// Every value takes any number; a settle that does nothing.
struct Plain;

impl SpecSource for Plain {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-1.0e12..=1.0e12).expect("a range"),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        }
    }
}

impl Settle for Plain {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

fn producer() -> Producer {
    Producer { build: "QymCAD test build".to_owned() }
}

fn root(ids: &mut IdAlloc) -> ComponentRec {
    ComponentRec {
        id: ids.fresh(),
        name: Name::Given("Root".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    }
}

/// The file of an empty document: the root assembly alone.
fn empty() -> DocumentFile {
    let mut ids = IdAlloc::past(1, None);
    let doc = Document::new(root(&mut ids)).expect("a root assembly");
    to_file(&doc, &producer(), &ids)
}

/// The file of a document holding one embedded original with `bytes`, and its key.
struct Full {
    file: DocumentFile,
    key: DocKey,
}

fn full(bytes: &[u8]) -> Full {
    let mut ids = IdAlloc::past(1, None);
    let mut history = History::new(Document::new(root(&mut ids)).expect("a root assembly"), UndoCap::FACTORY, &Plain);
    let owned = bytes.to_vec();
    let ran = history.run::<()>(OpName::new(Phrase::new(key!("op-test"))), &Plain, &mut |edit| {
        let source = SourceRec {
            id: edit.new_id(),
            file_name: "frame.dxf".to_owned(),
            extension: "dxf".to_owned(),
            bytes: owned.clone().into(),
            side: Vec::new(),
        };
        edit.sources().insert(source).expect("a source");
        Ok(())
    });
    ran.expect("the source is embedded");
    let head = history.head();
    Full { file: to_file(&head.doc, &producer(), history.ids()), key: head.key }
}

/// A cache whose derived bytes carry `stamp` as the rebuild stamps its own: the key of the document they were
/// derived from.
fn cache(stamp: DocKey) -> BundleCache {
    BundleCache {
        derived: CacheBytes { bytes: stamp.bits().to_le_bytes().to_vec() },
        blobs: BodyBlobs { blobs: vec![BodyBlob { body: BodyKey::from_bits(9), shape: ShapeBytes::new(vec![1]) }] },
    }
}

fn bundle(kind: BundleKind, document: DocumentFile, cache: Option<BundleCache>) -> Bundle {
    Bundle { kind, document, cache, part: None, thumbnail: None, upgraded: None, kept: None, names: None }
}

/// A file of its own under the folder of temporary files, removed with its backup when dropped.
struct Scratch {
    path: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let path = std::env::temp_dir().join(format!("qymcad-io-{}-{name}.qcad", std::process::id()));
        Scratch { path }
    }

    fn backup(&self) -> PathBuf {
        let mut name = self.path.file_name().expect("a name").to_owned();
        name.push(".bak");
        self.path.with_file_name(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_file(self.backup());
    }
}

/// A cache stamped with a key, and whether the reader keeps it.
struct Stamped {
    stamp: DocKey,
    kept: bool,
}

/// A CACHE COMES BACK ONLY WHEN ITS STAMP IS THE KEY OF THE DOCUMENT READ: the bundle reads back as written, and the
/// reader, handed the key of the document opened, keeps a cache stamped with it and refuses one of another document,
/// which is dropped.
#[test]
fn a_cache_comes_back_only_when_its_stamp_is_the_key_of_the_document_read() {
    let Full { file, key } = full(b"0\nEOF\n");
    let other = DocKey::from_bits(key.bits() ^ 1);
    for Stamped { stamp, kept } in [Stamped { stamp: key, kept: true }, Stamped { stamp: other, kept: false }] {
        let written = bundle(BundleKind::Project, file.clone(), Some(cache(stamp)));
        let bytes = write_bundle(&written, Writing::default()).expect("written");
        let read = read_bundle(&bytes, &ReadLimits::STANDARD).expect("read");
        assert_eq!(read, written, "the bundle reads back as written");
        let opened = open_bundle_with(read, &Plain, decode).expect("opened");
        assert_eq!(opened.opened.loaded.document.authored_key(), key, "the document opened is the one written");
        assert_eq!(opened.opened.cache.is_some(), kept, "stamp {stamp:?} against key {key:?}");
    }
}

#[test]
fn a_template_is_written_without_its_cache() {
    let Full { file, key } = full(b"0\nEOF\n");
    let bytes =
        write_bundle(&bundle(BundleKind::Template, file, Some(cache(key))), Writing::default()).expect("written");
    let read = read_bundle(&bytes, &ReadLimits::STANDARD).expect("read");
    assert_eq!(read.kind, BundleKind::Template);
    assert_eq!(read.cache, None);
}

#[test]
fn an_embedded_original_changed_to_the_same_length_is_written_again_not_copied() {
    let before = full(b"ABCDEF");
    let after = full(b"FEDCBA");
    assert_eq!(before.file.sources.keys().collect::<Vec<_>>(), after.file.sources.keys().collect::<Vec<_>>());
    let old = write_bundle(&bundle(BundleKind::Project, before.file, None), Writing::default()).expect("written");
    let new = write_bundle(
        &bundle(BundleKind::Project, after.file.clone(), None),
        Writing { previous: Some(&old), threads: None },
    )
    .expect("written");
    let read = read_bundle(&new, &ReadLimits::STANDARD).expect("read");
    assert_eq!(read.document.sources, after.file.sources);
    // the same bytes again are copied from the previous file and read back the same
    let again = write_bundle(
        &bundle(BundleKind::Project, after.file.clone(), None),
        Writing { previous: Some(&new), threads: None },
    )
    .expect("written");
    let read = read_bundle(&again, &ReadLimits::STANDARD).expect("read");
    assert_eq!(read.document.sources, after.file.sources);
}

/// AN EMBEDDED ORIGINAL KEEPS THE FILES IT READS BESIDE ITSELF through a save, a save that copies it from the file
/// before and a read: a glTF's buffer, under the name the glTF gives it, the bytes as read. Red before: the bundle
/// wrote the original alone, and the buffer was lost at the first save.
#[test]
fn an_embedded_original_keeps_the_files_it_reads_beside_itself() {
    let Full { mut file, .. } = full(b"{}");
    let side = vec![
        SideEntry { name: "scene.bin".to_owned(), bytes: vec![1, 2, 3].into() },
        SideEntry { name: "textures/wood.png".to_owned(), bytes: vec![4, 5].into() },
    ];
    file.sources.values_mut().for_each(|source| source.side.clone_from(&side));
    let first = write_bundle(&bundle(BundleKind::Project, file.clone(), None), Writing::default()).expect("written");
    let read = read_bundle(&first, &ReadLimits::STANDARD).expect("read");
    assert_eq!(read.document.sources, file.sources, "the first save");
    let again = write_bundle(
        &bundle(BundleKind::Project, file.clone(), None),
        Writing { previous: Some(&first), threads: None },
    )
    .expect("written");
    let read = read_bundle(&again, &ReadLimits::STANDARD).expect("read");
    assert_eq!(read.document.sources, file.sources, "a save copying from the file before");
}

/// THE FILE A SAVE REPLACES IS KEPT BY A RENAME, as the released save kept it (`project_file.rs`): the backup is the
/// very file that stood there, not a copy written again. Red before: the backup was a new file holding the old bytes,
/// a second write of the whole file at every save.
#[cfg(unix)]
#[test]
fn the_file_a_save_replaces_is_kept_by_a_rename() {
    use std::os::unix::fs::MetadataExt as _;
    let scratch = Scratch::new("rename");
    let Full { file, .. } = full(b"0\nEOF\n");
    let _first =
        save_bundle(&scratch.path, &bundle(BundleKind::Project, file.clone(), None), OverwriteGuard::Any, None)
            .expect("the first save");
    let stood = std::fs::metadata(&scratch.path).expect("the file").ino();
    let _second = save_bundle(&scratch.path, &bundle(BundleKind::Project, file, None), OverwriteGuard::Any, None)
        .expect("the second save");
    let kept = std::fs::metadata(scratch.backup()).expect("the backup").ino();
    assert_eq!(kept, stood, "the backup is another file than the one that stood there");
}

/// A SAVE NAMES A BACKUP ONLY WHEN ONE WAS KEPT: a folder standing where the backup goes cannot take the old file, the
/// save writes the new one and names no backup. Red before: it named the backup it had not made.
#[test]
fn a_save_names_a_backup_only_when_one_was_kept() {
    let scratch = Scratch::new("no-backup");
    let Full { file, .. } = full(b"0\nEOF\n");
    let _first =
        save_bundle(&scratch.path, &bundle(BundleKind::Project, file.clone(), None), OverwriteGuard::Any, None)
            .expect("the first save");
    let folder = scratch.backup();
    std::fs::create_dir_all(folder.join("inside")).expect("a folder where the backup goes");
    let saved = save_bundle(&scratch.path, &bundle(BundleKind::Project, file, None), OverwriteGuard::Any, None);
    let _cleared = std::fs::remove_dir_all(&folder);
    assert_eq!(saved.map(|s| s.backup), Ok(None), "a backup named where none was kept");
}

#[test]
fn an_empty_document_is_refused_over_a_file_that_holds_work_and_the_file_stays() {
    let scratch = Scratch::new("guard");
    let Full { file, .. } = full(b"0\nEOF\n");
    let weight = content_weight(&file);
    assert_eq!(weight, ContentWeight { records: 1 });
    let saved =
        save_bundle(&scratch.path, &bundle(BundleKind::Project, file, None), OverwriteGuard::RefuseEmptyOverFull, None)
            .expect("saved over nothing");
    assert_eq!(saved.backup, None);
    let on_disk = std::fs::read(&scratch.path).expect("the file");

    let refused = save_bundle(
        &scratch.path,
        &bundle(BundleKind::Project, empty(), None),
        OverwriteGuard::RefuseEmptyOverFull,
        None,
    );
    assert_eq!(refused, Err(FileRefusal::EmptyOverFull { existing: weight }));
    assert_eq!(std::fs::read(&scratch.path).expect("the file"), on_disk, "the file stays as it was");

    let replaced = save_bundle(&scratch.path, &bundle(BundleKind::Project, empty(), None), OverwriteGuard::Any, None)
        .expect("saved when asked");
    assert_eq!(replaced.backup.as_deref(), Some(scratch.backup().as_path()));
    assert_eq!(std::fs::read(scratch.backup()).expect("the backup"), on_disk, "the backup holds what was there");
    let read = read_bundle(&std::fs::read(&scratch.path).expect("the file"), &ReadLimits::STANDARD).expect("read");
    assert_eq!(content_weight(&read.document), ContentWeight { records: 0 });
}

/// A FILE HOLDING ONLY FREE CONTOURS HOLDS WORK: the empty document is refused over it, as the released guard counted
/// the contours of a project. Measured before: its weight read 0 and an empty document was written over it.
#[test]
fn a_file_of_free_contours_alone_holds_work() {
    let mut file = empty();
    let mut ids = IdAlloc::past(file.next_id, None);
    let id: qymcad_doc::Id<qymcad_doc::FreeContourRec> = ids.fresh();
    let side = |from: qymcad_math::Point2, to: qymcad_math::Point2| {
        qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from, to })
    };
    let at = |x: f64, y: f64| qymcad_math::Point2 { x, y };
    let edges = vec![
        side(at(0.0, 0.0), at(10.0, 0.0)),
        side(at(10.0, 0.0), at(10.0, 10.0)),
        side(at(10.0, 10.0), at(0.0, 0.0)),
    ];
    let _drawn = file.free_contours.insert(id, qymcad_doc::FreeContourRec { id, edges });
    assert_eq!(content_weight(&file), ContentWeight { records: 1 });
}

#[test]
fn an_empty_document_is_saved_over_nothing_and_over_an_empty_file() {
    let scratch = Scratch::new("empty");
    let empty_bundle = bundle(BundleKind::Project, empty(), None);
    save_bundle(&scratch.path, &empty_bundle, OverwriteGuard::RefuseEmptyOverFull, None).expect("saved over nothing");
    save_bundle(&scratch.path, &empty_bundle, OverwriteGuard::RefuseEmptyOverFull, None)
        .expect("saved over an empty file");
}

/// Why the reader of the checks refused cache bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Unread;

/// The reader of the checks, as the rebuild's reads its own: the stamp the bytes of [`cache`] carry, taken when it is
/// the key of the document handed, any other bytes refused.
fn decode(bytes: &[u8], key: &DocKey) -> Result<u128, Unread> {
    let stamp = <[u8; 16]>::try_from(bytes).map(u128::from_le_bytes).map_err(|_| Unread)?;
    if stamp == key.bits() { Ok(stamp) } else { Err(Unread) }
}

#[test]
fn the_bytes_of_a_cache_reach_the_reader_with_the_documents_key_and_a_refused_cache_is_dropped() {
    let Full { file, key } = full(b"0\nEOF\n");
    let read =
        open_bundle_with(bundle(BundleKind::Project, file.clone(), Some(cache(key))), &Plain, decode).expect("opened");
    assert_eq!(read.derived, CacheRead::Read { derived: key.bits() }, "read with the key of the document");
    assert!(read.opened.cache.is_some(), "the blobs stay with a cache that was read");

    let mut damaged = cache(key);
    damaged.derived = CacheBytes { bytes: vec![7] };
    let refused =
        open_bundle_with(bundle(BundleKind::Project, file.clone(), Some(damaged)), &Plain, decode).expect("opened");
    assert_eq!(refused.derived, CacheRead::Refused { why: Unread });
    assert!(refused.opened.cache.is_none(), "a cache the reader refuses is dropped whole");

    let bare = open_bundle_with(bundle(BundleKind::Project, file, None), &Plain, decode).expect("opened");
    assert_eq!(bare.derived, CacheRead::NoCache);
}

/// A CACHE OF MANY PIECES AND OF SHAPES HELD BY SEVERAL BODIES comes back whole: twenty megabytes of derived bytes that
/// do not pack, three bodies of which two share a shape - read back as written, the shared shape still one run of bytes
/// and written once; and the file is byte for byte the same however many threads packed it.
#[test]
fn a_cache_of_many_pieces_and_shared_shapes_comes_back_and_no_count_of_threads_shows() {
    let Full { file, .. } = full(b"0\nEOF\n");
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut noise = |bytes: usize| -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes + 8);
        while out.len() < bytes {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            out.extend_from_slice(&state.to_le_bytes());
        }
        out
    };
    let shared = ShapeBytes::new(noise(300_000));
    let blob = |body: u64, shape: &ShapeBytes| BodyBlob { body: BodyKey::from_bits(body), shape: shape.clone() };
    let other = ShapeBytes::new(noise(1000));
    let held = BundleCache {
        derived: CacheBytes { bytes: noise(20_000_000) },
        blobs: BodyBlobs { blobs: vec![blob(4, &shared), blob(5, &other), blob(9, &shared)] },
    };
    let written = bundle(BundleKind::Project, file, Some(held));
    let alone = write_bundle(&written, Writing::default()).expect("written");
    assert!(alone.len() < 20_500_000, "the shared shape is written twice: {} bytes", alone.len());
    for threads in [1, 2, 8] {
        let pool = qymcad_threads::ThreadPool::start(qymcad_threads::ThreadCount::new(threads)).expect("a pool");
        let budget = pool.budget();
        let spread = write_bundle(&written, Writing { previous: None, threads: Some(&budget) }).expect("written");
        assert!(spread == alone, "{threads} threads wrote another file");
    }
    let read = read_bundle(&alone, &ReadLimits::STANDARD).expect("read");
    assert!(read == written, "the bundle does not read back as written");
    let blobs = read.cache.expect("the cache").blobs.blobs;
    let at = |body: u64| {
        let found = blobs.iter().find(|b| b.body == BodyKey::from_bits(body)).expect("the body");
        found.shape.bytes().as_ptr()
    };
    assert_eq!(at(4), at(9), "a shape two bodies share was read into two");
}
