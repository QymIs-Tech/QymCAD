//! A document brought up saves and opens as itself: written as a bundle of the current schema and read back, it is the
//! document it became, nothing said about an upgrade; the reader reads the schema first - the current one as it is,
//! schema 2 through the steps, a newer one and one no released program wrote refused in words.

use std::io::{Cursor, Read, Write};

use qymcad_compat::{SCHEMA, UpgradeRefusal, upgrade};
use qymcad_doc::{DocumentFile, from_file};
use qymcad_io::{Bundle, BundleKind, FileRefusal, ReadLimits, Writing, read_bundle, write_bundle};
use qymcad_ops::OpsSettle;
use qymcad_threads::{ThreadCount, ThreadPool};
use zip::ZipArchive;
use zip::write::SimpleFileOptions;

use crate::old_bundle::{fixtures, name, open};
use crate::table::every_kind;

/// A project bundle of `document`, written.
fn written(document: DocumentFile) -> Vec<u8> {
    let bundle = Bundle {
        kind: BundleKind::Project,
        document,
        cache: None,
        part: None,
        thumbnail: None,
        upgraded: None,
        kept: None,
        names: None,
    };
    write_bundle(&bundle, Writing::default()).expect("a bundle written")
}

/// An entry of a bundle and the text it is to hold.
struct Entry<'t> {
    name: &'t str,
    text: &'t str,
}

/// The bytes of `bytes` with the entry named holding its text instead.
fn with_entry(bytes: &[u8], given: &Entry<'_>) -> Vec<u8> {
    let Entry { name: entry, text } = given;
    let mut zip = ZipArchive::new(Cursor::new(bytes)).expect("a zip");
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for at in 0..zip.len() {
        let mut file = zip.by_index(at).expect("an entry");
        let held = file.name().to_owned();
        let mut content = Vec::new();
        file.read_to_end(&mut content).expect("its bytes");
        out.start_file(held.as_str(), SimpleFileOptions::default()).expect("an entry written");
        out.write_all(if held == *entry { text.as_bytes() } else { &content }).expect("its bytes written");
    }
    out.finish().expect("a zip written").into_inner()
}

#[test]
fn a_document_brought_up_saves_and_opens_as_the_document_it_became() {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let settle = OpsSettle::new(pool.budget());
    let mut documents = vec![("every kind".to_owned(), every_kind().file)];
    for path in fixtures() {
        let old = open(&path);
        documents.push((name(&path), upgrade(&old.document, old.schema).expect("brought up").file));
    }
    let mut wrong = Vec::new();
    for (label, document) in documents {
        let bytes = written(document.clone());
        let read = read_bundle(&bytes, &ReadLimits::STANDARD).expect("the bundle read back");
        if read.upgraded.is_some() {
            wrong.push(format!("{label}: a bundle of the current schema was brought up again"));
        }
        if read.document != document {
            wrong.push(format!("{label}: the document read back is not the one written"));
        }
        let first = from_file(read.document, &settle).expect("opened").document.authored_key();
        let again = written(document);
        let second = from_file(read_bundle(&again, &ReadLimits::STANDARD).expect("read").document, &settle)
            .expect("opened")
            .document
            .authored_key();
        if first != second {
            wrong.push(format!("{label}: saved twice, it opens as two documents"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_reader_reads_the_schema_first() {
    let current = written(every_kind().file);
    let mut zip = ZipArchive::new(Cursor::new(current.as_slice())).expect("a zip");
    let mut head = String::new();
    zip.by_name("bundle.ron").expect("a head").read_to_string(&mut head).expect("its text");
    assert!(head.contains(&format!("schema_version:{SCHEMA}")), "the head names the schema: {head}");
    let newer = with_entry(
        &current,
        &Entry {
            name: "bundle.ron",
            text: &head.replace(&format!("schema_version:{SCHEMA}"), &format!("schema_version:{}", SCHEMA + 1)),
        },
    );
    assert!(
        matches!(
            read_bundle(&newer, &ReadLimits::STANDARD),
            Err(FileRefusal::Schema { refusal: UpgradeRefusal::Newer { schema, current: SCHEMA } }) if schema == SCHEMA + 1
        ),
        "a newer schema is refused in words"
    );
    let older = with_entry(
        &current,
        &Entry { name: "bundle.ron", text: &head.replace(&format!("schema_version:{SCHEMA}"), "schema_version:1") },
    );
    assert!(
        matches!(
            read_bundle(&older, &ReadLimits::STANDARD),
            Err(FileRefusal::Schema { refusal: UpgradeRefusal::Older { schema: 1, .. } })
        ),
        "a schema no released program wrote is refused"
    );
    for path in fixtures() {
        let bytes = std::fs::read(&path).expect("the fixture");
        let read = read_bundle(&bytes, &ReadLimits::STANDARD).expect("a bundle of schema 2 read");
        let old = open(&path);
        let stepped = upgrade(&old.document, 2).expect("brought up").file;
        assert!(
            read.upgraded.as_ref().is_some_and(|n| n.from == 2 && n.to == SCHEMA),
            "{}: said as brought up",
            name(&path)
        );
        assert!(read.cache.is_none(), "{}: no cache of another rebuild is taken", name(&path));
        assert_eq!(read.document, stepped, "{}: the reader brings it up through the one door", name(&path));
    }
    assert!(matches!(upgrade(b"(", 2), Err(UpgradeRefusal::Unreadable { schema: 2, .. })));
    assert!(matches!(upgrade(b"(", SCHEMA), Err(UpgradeRefusal::Document { .. })));
}

/// A FILE OF SCHEMA 3 OPENS AS IT IS: the document of schema 4 is the text of schema 3, so a bundle of schema 3 - the
/// head of the bundle of the current schema named 3 - reads the same document, its cache and its picture, and its note
/// says it was brought from 3 to the current schema with nothing left out.
#[test]
fn a_file_of_schema_three_opens_as_it_is_with_its_cache_and_its_picture() {
    let bundle = Bundle {
        kind: BundleKind::Project,
        document: every_kind().file,
        cache: Some(qymcad_io::BundleCache {
            derived: qymcad_io::CacheBytes { bytes: vec![9, 8, 7] },
            blobs: qymcad_kernel_port::BodyBlobs::default(),
        }),
        part: None,
        thumbnail: Some(qymcad_io::PngBytes { bytes: b"\x89PNG\r\n\x1a\n".to_vec() }),
        upgraded: None,
        kept: None,
        names: None,
    };
    let current = write_bundle(&bundle, Writing::default()).expect("a bundle written");
    let mut zip = ZipArchive::new(Cursor::new(current.as_slice())).expect("a zip");
    let mut head = String::new();
    zip.by_name("bundle.ron").expect("a head").read_to_string(&mut head).expect("its text");
    let three = with_entry(
        &current,
        &Entry { name: "bundle.ron", text: &head.replace(&format!("schema_version:{SCHEMA}"), "schema_version:3") },
    );
    let now = read_bundle(&current, &ReadLimits::STANDARD).expect("the current file reads");
    let read = read_bundle(&three, &ReadLimits::STANDARD).expect("a file of schema 3 reads");
    assert_eq!(read.document, now.document, "the document of schema 3 is another document");
    assert_eq!(read.cache, now.cache, "the cache of a file of schema 3 is not read");
    assert_eq!(read.thumbnail, now.thumbnail, "the picture of a file of schema 3 is not read");
    let note = read.upgraded.expect("a note of the upgrade");
    assert_eq!(note.from, 3, "the note says the schema the file was of");
    assert_eq!(note.to, SCHEMA, "the note says the current schema");
    assert!(note.left_out.is_empty(), "nothing of a file of schema 3 is left out: {:?}", note.left_out);
}
