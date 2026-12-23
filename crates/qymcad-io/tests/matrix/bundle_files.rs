//! THE FILE OF A PROJECT: the same bundle gives the same bytes, written twice or read and written again; a resave
//! copies an unchanged embedded original from the file before as it lies, compressed, and writes a changed one again; a
//! damaged bundle is refused - not a zip, empty, a zip head over rubbish, cut at any byte, any entry it needs dropped -
//! naming the entry that is lost; a project saved under a path with spaces and another alphabet reads back whole.

use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::Arc;

use qymcad_doc::{
    ComponentKind, ComponentRec, Document, DocumentFile, Grounding, IdAlloc, Name, Producer, SideEntry, SourceEntry,
    SourceRec, Visibility, to_file,
};
use qymcad_io::{
    Bundle, BundleCache, BundleKind, CacheBytes, FileRefusal, FileSpot, FormatId, OverwriteGuard, PngBytes, ReadLimits,
    Writing, read_bundle, save_bundle, write_bundle,
};
use qymcad_kernel_port::{BodyBlob, BodyBlobs, BodyKey, ShapeBytes};
use qymcad_math::Placement;

/// The file of a document of the root assembly and one embedded original of `bytes`, reading `side` beside itself.
fn document(bytes: Vec<u8>, side: Vec<SideEntry>) -> DocumentFile {
    let mut ids = IdAlloc::past(1, None);
    let root = ComponentRec {
        id: ids.fresh(),
        name: Name::Given("Root".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let source = ids.fresh::<SourceRec>();
    let doc = Document::new(root).expect("a root assembly");
    let mut file = to_file(&doc, &Producer { build: "QymCAD test build".to_owned() }, &ids);
    let bytes: Arc<[u8]> = Arc::from(bytes);
    file.sources
        .insert(source, SourceEntry { file_name: "big.stp".to_owned(), extension: "stp".to_owned(), bytes, side });
    file
}

/// A project bundle of `document` with a picture and a cache.
fn bundle(document: DocumentFile) -> Bundle {
    let blob = |bits: u64| BodyBlob { body: BodyKey::from_bits(bits), shape: ShapeBytes::new(vec![1, 2, 3]) };
    Bundle {
        kind: BundleKind::Project,
        document,
        cache: Some(BundleCache {
            derived: CacheBytes { bytes: vec![9, 8, 7] },
            blobs: BodyBlobs { blobs: vec![blob(3), blob(17)] },
        }),
        part: None,
        thumbnail: Some(PngBytes { bytes: b"\x89PNG\r\n\x1a\n".to_vec() }),
        upgraded: None,
        kept: None,
        names: None,
    }
}

/// A small project: an original of a few bytes reading one file beside itself.
fn small() -> Bundle {
    let side = vec![SideEntry { name: "scene.bin".to_owned(), bytes: vec![1, 2, 3].into() }];
    bundle(document(b"ISO-10303-21;".to_vec(), side))
}

/// An original of 1.3 MB: a run of repetitions that compresses, and a tail of noise that does not.
pub(crate) fn big_original() -> Vec<u8> {
    let mut raw: Vec<u8> = (0..200_000u32).flat_map(|i| format!("LINE {i};").into_bytes()).collect();
    raw.extend((0..5000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13).to_le_bytes()[0]));
    raw
}

/// The names of the entries of a zip.
fn entries(bytes: &[u8]) -> Vec<String> {
    let zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    zip.file_names().map(str::to_owned).collect()
}

/// The bytes of an entry as they lie in the zip, compressed.
pub(crate) fn raw_entry(bytes: &[u8], name: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    let index = zip.index_for_name(name).expect("the entry");
    let mut out = Vec::new();
    zip.by_index_raw(index).expect("the entry").read_to_end(&mut out).expect("read");
    out
}

/// The entry of the one embedded original.
fn original_entry(bytes: &[u8]) -> String {
    entries(bytes)
        .into_iter()
        .find(|n| {
            n.starts_with("sources/")
                && std::path::Path::new(n).extension().is_some_and(|e| e.eq_ignore_ascii_case("stp"))
        })
        .expect("the original's entry")
}

#[test]
fn the_same_bundle_gives_the_same_bytes_written_twice_and_read_and_written_again() {
    let b = small();
    let first = write_bundle(&b, Writing::default()).expect("written");
    let second = write_bundle(&b, Writing::default()).expect("written again");
    assert!(first == second, "the same bundle wrote {} bytes and then {} other bytes", first.len(), second.len());
    let read = read_bundle(&first, &ReadLimits::STANDARD).expect("read");
    assert_eq!(read, b, "the bundle did not read back as written");
    let again = write_bundle(&read, Writing::default()).expect("written from what was read");
    assert!(first == again, "a bundle read and written again changed its bytes");
}

#[test]
fn a_resave_copies_an_unchanged_original_as_it_lies_and_writes_a_changed_one_again() {
    let raw = big_original();
    let b = bundle(document(raw.clone(), Vec::new()));
    let first = write_bundle(&b, Writing::default()).expect("the first save");
    let second = write_bundle(&b, Writing { previous: Some(&first), threads: None })
        .expect("the save copying from the file before");
    let name = original_entry(&first);
    assert!(raw_entry(&first, &name) == raw_entry(&second, &name), "the unchanged original was compressed again");
    let (was, now) = (first.len(), second.len());
    assert!(was.abs_diff(now) < was / 10, "the size of the bundle jumped: {was} -> {now}");
    let read = read_bundle(&second, &ReadLimits::STANDARD).expect("the bundle reads back after the copy");
    assert_eq!(read, b, "the copy damaged the bundle");

    // the same original id, its bytes changed to another length: written again, not copied
    let small_before = bundle(document(b"AAAA".repeat(1000), Vec::new()));
    let small_after = bundle(document(b"BBBBBB".repeat(2000), Vec::new()));
    let before = write_bundle(&small_before, Writing::default()).expect("save 1");
    let after = write_bundle(&small_after, Writing { previous: Some(&before), threads: None }).expect("save 2");
    let read = read_bundle(&after, &ReadLimits::STANDARD).expect("load");
    assert_eq!(read.document.sources, small_after.document.sources, "the file holds the old bytes of the original");
}

/// What a read of a damaged bundle must give.
enum Judged {
    /// This refusal.
    Refused(FileRefusal),
    /// Any refusal.
    AnyRefusal,
    /// The document as written.
    Whole,
}

/// One damaged file and what its read must give.
struct Case {
    what: String,
    bytes: Vec<u8>,
    judged: Judged,
}

/// A zip of the entries of `bytes` but `left`, each copied as it lies.
fn without(bytes: &[u8], left: &str) -> Vec<u8> {
    let mut zin = zip::ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    let mut zout = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for k in 0..zin.len() {
        let f = zin.by_index_raw(k).expect("an entry");
        if f.name() != left {
            zout.raw_copy_file(f).expect("copied");
        }
    }
    zout.finish().expect("closed").into_inner()
}

/// The refusal at the entry `name` of a project.
fn broken_at(name: &str) -> FileRefusal {
    FileRefusal::Broken { format: FormatId::Qcad, at: FileSpot::Entry { name: name.to_owned() } }
}

/// What a bundle without the entry `name` must read as: without its head it is no bundle; without its document or
/// an embedded original (or a file the original reads beside itself, `sources/<id>.side/<k>`) it is refused at that
/// entry; the digests are written again at a save, the picture is optional and the cache a rebuild makes again.
fn without_judged(name: &str) -> Judged {
    match name {
        "bundle.ron" => Judged::Refused(FileRefusal::NotThisFormat { format: FormatId::Qcad }),
        "sources.ron" | "thumbnail.png" => Judged::Whole,
        n if n.starts_with("cache/") => Judged::Whole,
        n if n == "document.ron" || n.starts_with("sources/") => Judged::Refused(broken_at(n)),
        _ => Judged::AnyRefusal,
    }
}

#[test]
fn a_damaged_bundle_is_refused_naming_what_is_lost() {
    let b = small();
    let full = write_bundle(&b, Writing::default()).expect("written");
    let not_bundle = FileRefusal::NotThisFormat { format: FormatId::Qcad };
    let mut cases = vec![
        Case {
            what: "not a zip at all".to_owned(),
            bytes: b"just text, not a bundle".to_vec(),
            judged: Judged::Refused(not_bundle.clone()),
        },
        Case { what: "an empty file".to_owned(), bytes: Vec::new(), judged: Judged::Refused(not_bundle) },
        Case {
            what: "a zip head over rubbish".to_owned(),
            bytes: b"PK\x03\x04 and then rubbish \xff\xfe\x00".to_vec(),
            judged: Judged::AnyRefusal,
        },
    ];
    for at in 0..full.len() {
        cases.push(Case {
            what: format!("cut at byte {at} of {}", full.len()),
            bytes: full[..at].to_vec(),
            judged: Judged::AnyRefusal,
        });
    }
    for name in entries(&full) {
        let judged = without_judged(&name);
        cases.push(Case { what: format!("without {name}"), bytes: without(&full, &name), judged });
    }
    let mut failures = Vec::new();
    for Case { what, bytes, judged } in &cases {
        let got = read_bundle(bytes, &ReadLimits::STANDARD);
        let fine = match (judged, &got) {
            (Judged::Refused(want), Err(refusal)) => want == refusal,
            (Judged::AnyRefusal, Err(_)) => true,
            (Judged::Whole, Ok(read)) => read.document == b.document,
            (Judged::Refused(_) | Judged::AnyRefusal, Ok(_)) | (Judged::Whole, Err(_)) => false,
        };
        if !fine {
            failures.push(format!("{what}: {got:?}"));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

#[test]
fn a_project_saved_under_a_path_of_spaces_and_another_alphabet_reads_back_whole() {
    let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/ported-io/папка с пробелами"));
    std::fs::create_dir_all(&dir).expect("a folder for the check");
    let path = dir.join("проект № 1 (копия).qcad");
    let _ = std::fs::remove_file(&path);
    let b = small();
    save_bundle(&path, &b, OverwriteGuard::RefuseEmptyOverFull, None).expect("saved under the path");
    let bytes = std::fs::read(&path).expect("the file is there under its name");
    assert_eq!(read_bundle(&bytes, &ReadLimits::STANDARD).expect("read"), b, "the project did not read back whole");
    let _ = std::fs::remove_file(&path);
}
