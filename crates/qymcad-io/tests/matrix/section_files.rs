//! THE SECTIONS OF ADD-ONS IN THE FILE: any set of sections, each with any side files, reads back as written and gives
//! the same bytes written twice; a resave copies an unchanged side file from the file before as it lies, compressed,
//! and writes a changed one again; a side file whose section the file lacks is left unread.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

use proptest::prelude::*;
use qymcad_doc::{
    ComponentKind, ComponentRec, Document, DocumentFile, Grounding, IdAlloc, Name, Producer, Section, SideFile,
    SideName, Visibility, to_file,
};
use qymcad_io::{Bundle, BundleKind, ReadLimits, Writing, read_bundle, write_bundle};
use qymcad_math::Placement;
use qymcad_value::Code;

use crate::bundle_files::{big_original, raw_entry};

/// The file of a document of the root assembly holding `sections`.
fn document(sections: BTreeMap<Code, Section>) -> DocumentFile {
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
    let doc = Document::new(root).expect("a root assembly");
    let mut file = to_file(&doc, &Producer { build: "QymCAD test build".to_owned() }, &ids);
    file.sections = sections;
    file
}

/// A project bundle of `document`, with no cache and no picture.
fn bundle(document: DocumentFile) -> Bundle {
    Bundle {
        kind: BundleKind::Project,
        document,
        cache: None,
        part: None,
        thumbnail: None,
        upgraded: None,
        kept: None,
        names: None,
    }
}

/// One section drawn: its main bytes and its side files by name.
#[derive(Clone, Debug)]
struct SectionDraw {
    main: Vec<u8>,
    sides: Vec<SideDraw>,
}

/// One side file drawn.
#[derive(Clone, Debug)]
struct SideDraw {
    name: String,
    bytes: Vec<u8>,
}

/// The names of the side files a draw takes: of one character, the longest, with every sign a name may hold.
fn side_name() -> impl Strategy<Value = String> {
    prop_oneof![Just("a".to_owned()), Just("z".repeat(64)), "[a-z0-9][a-z0-9._-]{0,20}"]
}

/// A section of up to 4 side files of up to 4 KB each, its main bytes RON-like text or empty.
fn section_draw() -> impl Strategy<Value = SectionDraw> {
    let side =
        (side_name(), prop::collection::vec(any::<u8>(), 0..4096)).prop_map(|(name, bytes)| SideDraw { name, bytes });
    (prop::collection::vec(any::<u8>(), 0..256), prop::collection::vec(side, 0..4))
        .prop_map(|(main, sides)| SectionDraw { main, sides })
}

/// The sections of `draws`, coded `add-on-0`, `add-on-1`, ...
fn sections_of(draws: &[SectionDraw]) -> BTreeMap<Code, Section> {
    let mut sections = BTreeMap::new();
    for (place, draw) in draws.iter().enumerate() {
        let mut section = Section::new(Arc::from(draw.main.clone()));
        for side in &draw.sides {
            let name = SideName::new(&side.name).expect("a drawn name is a name of a side file");
            section.put_side(name, SideFile::new(Arc::from(side.bytes.clone())));
        }
        sections.insert(Code::new(&format!("add-on-{place}")).expect("a code"), section);
    }
    sections
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_sections_with_their_side_files_read_back_as_written_and_write_the_same_bytes_twice(
        draws in prop::collection::vec(section_draw(), 0..4),
    ) {
        let written = bundle(document(sections_of(&draws)));
        let first = write_bundle(&written, Writing::default()).expect("written");
        let second = write_bundle(&written, Writing::default()).expect("written again");
        prop_assert!(first == second, "the same sections wrote other bytes");
        let read = read_bundle(&first, &ReadLimits::STANDARD).expect("read");
        prop_assert_eq!(&read.document.sections, &written.document.sections);
        let again = write_bundle(&read, Writing { previous: Some(&first), threads: None }).expect("written from what was read");
        let reread = read_bundle(&again, &ReadLimits::STANDARD).expect("read again");
        prop_assert_eq!(&reread.document.sections, &written.document.sections);
    }
}

/// The section of the code `machining` with the main bytes `main` and the side file `part-1.brep` of `side`.
fn one_side(main: &[u8], side: Vec<u8>) -> BTreeMap<Code, Section> {
    let mut section = Section::new(Arc::from(main.to_vec()));
    section.put_side(SideName::new("part-1.brep").expect("a name"), SideFile::new(Arc::from(side)));
    BTreeMap::from([(Code::new("machining").expect("a code"), section)])
}

#[test]
fn a_resave_copies_an_unchanged_side_file_as_it_lies_and_writes_a_changed_one_again() {
    let name = "workbenches/machining.side/part-1.brep";
    let b = bundle(document(one_side(b"(parts: [])", big_original())));
    let first = write_bundle(&b, Writing::default()).expect("the first save");
    // the main bytes changed, the side file not: the side file is copied as it lies
    let changed_main = bundle(document(one_side(b"(parts: [1])", big_original())));
    let second = write_bundle(&changed_main, Writing { previous: Some(&first), threads: None })
        .expect("the save copying from the file before");
    assert!(raw_entry(&first, name) == raw_entry(&second, name), "the unchanged side file was compressed again");
    let read = read_bundle(&second, &ReadLimits::STANDARD).expect("the bundle reads back after the copy");
    assert_eq!(read.document.sections, changed_main.document.sections, "the copy damaged the section");
    // the side file changed to bytes of another length: written again, not copied
    let changed_side = bundle(document(one_side(b"(parts: [1])", b"OTHER".repeat(3000))));
    let third = write_bundle(&changed_side, Writing { previous: Some(&second), threads: None })
        .expect("the save of the changed side file");
    let read = read_bundle(&third, &ReadLimits::STANDARD).expect("load");
    assert_eq!(read.document.sections, changed_side.document.sections, "the file holds the old side file");
}

#[test]
fn a_side_file_whose_section_the_file_lacks_is_left_unread() {
    let b = bundle(document(one_side(b"(parts: [])", vec![1, 2, 3])));
    let written = write_bundle(&b, Writing::default()).expect("written");
    let mut zin = zip::ZipArchive::new(Cursor::new(written.as_slice())).expect("a zip");
    let mut zout = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for k in 0..zin.len() {
        let entry = zin.by_index_raw(k).expect("an entry");
        if entry.name() != "workbenches/machining.ron" {
            zout.raw_copy_file(entry).expect("copied");
        }
    }
    let orphaned = zout.finish().expect("a zip").into_inner();
    let read = read_bundle(&orphaned, &ReadLimits::STANDARD).expect("a file with an orphaned side file reads");
    assert!(read.document.sections.is_empty(), "an orphaned side file made a section: {:?}", read.document.sections);
}
