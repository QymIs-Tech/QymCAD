//! What the session names is named apart and never left blank: two parts made one after the other, two sketches of a
//! part, a part and its clone, the two connectors of a joint, and the root of a fresh document each have a name of their own, and a fresh document
//! is clean. The names are compared as the document holds them - a phrase the program made, or the text a person
//! typed - not as a language says them.
//!
//! Where two records stand side by side they never read alike in the person's words: a part brought in from a file
//! named as the automatic name of a part here is numbered; a part renamed to the name another part of its assembly
//! shows is refused, a sketch renamed to the name another sketch of its part shows is refused, and the same name for a
//! sketch of another part is taken.

use std::sync::Arc;

use qymcad_doc::{AnyId, ComponentRec, Id, Name, display_name};
use qymcad_io::FileUnit;
use qymcad_math::Placement;
use qymcad_phrase::{DisplayName, LanguageChoice, LanguageCode};
use qymcad_session::{
    Dirty, FileOutcome, FileRequest, ImportFrom, ImportRequest, OpOutcome, PendingAnswer, ShownNames,
};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

use crate::bench::Bench;

/// Records that should be named apart from one another, and what they are.
struct Apart {
    what: &'static str,
    records: Vec<AnyId>,
}

#[test]
fn what_the_session_makes_is_named_apart_and_never_blank() {
    let mut bench = Bench::new("names-apart");
    let mut failures = Vec::new();
    if bench.session.read().dirty() != Dirty::Clean {
        failures.push("a fresh document is not clean".to_owned());
    }
    let root = bench.root();
    let root_name = display_name(&bench.session.read().doc(), AnyId::Component(root));
    if matches!(&root_name, DisplayName::Given(text) if text.trim().is_empty()) {
        failures.push(format!("the root of a fresh document has no name: {root_name:?}"));
    }
    let first = bench.new_part(Placement::IDENTITY);
    let second = bench.new_part(Placement::IDENTITY);
    bench.enter(first);
    let one = bench.sketch();
    let two = bench.sketch();
    bench.in_root();
    let clone = crate::assembly::made(
        &mut bench,
        &qymcad_ops::OpRequest::Assembly(qymcad_ops::AssemblyOp::Clone(qymcad_ops::CloneComponent {
            source: first,
            into: root,
        })),
    );
    let _joint =
        crate::assembly::joined(&mut bench, qymcad_doc::JointKind::Rigid, crate::assembly::Ends { first, second });
    let read = bench.session.read();
    let doc = read.doc();
    let rows = [
        Apart {
            what: "two parts made one after the other",
            records: vec![AnyId::Component(first), AnyId::Component(second)],
        },
        Apart { what: "two sketches of a part", records: vec![AnyId::Sketch(one), AnyId::Sketch(two)] },
        Apart { what: "a part and its clone", records: vec![AnyId::Component(first), AnyId::Component(clone)] },
        Apart {
            what: "the two connectors of a joint",
            records: doc.connectors().ids().map(AnyId::Connector).collect(),
        },
    ];
    for Apart { what, records } in rows {
        if records.len() < 2 {
            failures.push(format!("setup: {what} are {} records, not two", records.len()));
        }
        let names: Vec<DisplayName> = records.iter().map(|r| display_name(&doc, *r)).collect();
        if (1..names.len()).any(|i| names[..i].contains(&names[i])) {
            failures.push(format!("{what} share a name: {names:?}"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The words of the program in English.
fn english() -> Words {
    Words::new(
        Arc::new(Catalogue::embedded()),
        &LanguageChoice::Chosen(LanguageCode::english()),
        &SystemLocale::stand_in("en"),
        KeyStyle::Plain,
    )
}

/// The name `record` shows in `words`.
fn shown(bench: &Bench, words: &Words, record: AnyId) -> String {
    words.name(&display_name(&bench.session.read().doc(), record))
}

/// The components of the root, by the names they show in `words`.
fn shown_in_root(bench: &Bench, words: &Words) -> Vec<String> {
    let read = bench.session.read();
    let doc = read.doc();
    let root = doc.root();
    doc.components().children(root).map(|c| words.name(&display_name(&doc, AnyId::Component(c.id)))).collect()
}

#[test]
fn a_part_read_from_a_file_named_as_an_automatic_name_here_is_numbered() {
    let mut bench = Bench::new("names-apart-import");
    let words = english();
    let here = bench.new_part(Placement::IDENTITY);
    let name = shown(&bench, &words, AnyId::Component(here));
    let file = crate::import::block_stl_as(&bench.folder(), &format!("{name}.stl"));
    let names = ShownNames::of(&bench.session.read().doc(), &|said| words.name(said));
    let request = FileRequest::Import(ImportRequest { from: ImportFrom::File(file), names });
    assert!(matches!(bench.session.file(request), FileOutcome::Started(_)), "the import");
    bench.settle();
    assert!(matches!(bench.session.answer(PendingAnswer::Unit(FileUnit::Millimetre)), OpOutcome::Done { .. }));
    bench.settle();
    let shown = shown_in_root(&bench, &words);
    let alike = shown.iter().filter(|s| **s == name).count();
    assert_eq!(alike, 1, "the parts of the root read {shown:?}: the part from the file {name}.stl beside {name}");
}

/// What a rename typed for `record` comes to, as the tree asks it with the window's words.
fn renamed(bench: &mut Bench, words: &Words, record: AnyId, text: &str) -> OpOutcome {
    let request = {
        let read = bench.session.read();
        qymcad_ops::rename_request(read.doc(), record, Name::Given(text.to_owned()), &|said| words.name(said))
    };
    bench.outcome(&request.expect("a rename"))
}

#[test]
fn a_part_or_a_sketch_renamed_to_the_name_shown_beside_it_is_refused() {
    let mut bench = Bench::new("names-apart-rename");
    let words = english();
    let first = bench.new_part(Placement::IDENTITY);
    let second: Id<ComponentRec> = bench.new_part(Placement::IDENTITY);
    let mut faults = Vec::new();
    let taken = shown(&bench, &words, AnyId::Component(first));
    if !matches!(renamed(&mut bench, &words, AnyId::Component(second), &taken), OpOutcome::Refused(_)) {
        faults.push(format!("a part renamed {taken} beside the part {taken} was taken"));
    }
    if !matches!(renamed(&mut bench, &words, AnyId::Component(second), "Housing"), OpOutcome::Done { .. }) {
        faults.push("a part renamed to a free name was refused".to_owned());
    }
    bench.enter(first);
    let one = bench.sketch();
    let two = bench.sketch();
    bench.in_root();
    bench.enter(second);
    let elsewhere = bench.sketch();
    bench.in_root();
    let sketch_taken = shown(&bench, &words, AnyId::Sketch(one));
    if !matches!(renamed(&mut bench, &words, AnyId::Sketch(two), &sketch_taken), OpOutcome::Refused(_)) {
        faults.push(format!("a sketch renamed {sketch_taken} beside the sketch {sketch_taken} of its part was taken"));
    }
    if !matches!(renamed(&mut bench, &words, AnyId::Sketch(elsewhere), &sketch_taken), OpOutcome::Done { .. }) {
        faults.push(format!("a sketch of another part renamed {sketch_taken} was refused"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
