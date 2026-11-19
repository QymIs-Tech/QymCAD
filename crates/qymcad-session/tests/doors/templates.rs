//! A NEW DOCUMENT FROM A TEMPLATE: the template's content and properties come along, its path and its date do not -
//! it is dated by its own start - and the new document is clean with no step to undo.

use qymcad_ops::{DocOp, MetaChange, OpRequest};
use qymcad_session::{Dirty, FileOutcome, FileRequest, NewKind};

use qymcad_math::Vec3;

use crate::bench::Bench;

/// A DOCUMENT MADE FROM A TEMPLATE TAKES ITS WORK AND ITS PROPERTIES, NOT ITS PATH OR ITS DATE: a block with an author
/// and a version mark written as a template; a new document from it holds the block's node and the
/// properties, has no file (so Save asks for a path and never writes over the template), is dated by its own start
/// and not by the template, is clean and has nothing to undo; the template file is untouched by what follows.
#[test]
fn a_document_made_from_a_template_takes_its_work_and_properties_not_its_path() {
    let mut bench = Bench::new("ported-template");
    let _node = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let meta = MetaChange {
        title: String::from("Plate"),
        author: String::from("A. Person"),
        version: String::from("rev. B"),
        comment: String::new(),
    };
    let _meta = bench.run(&OpRequest::Doc(DocOp::SetMeta(meta.clone())));
    bench.settle();
    let template = bench.folder().join("plate-template.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveTemplate(template.clone())), FileOutcome::Started(_)));
    bench.settle();
    let template_bytes = std::fs::read(&template).expect("the template written");
    let nodes = bench.session.read().doc().timeline().len();
    let template_born = bench.session.read().doc().meta().created;
    // a second on: the clock of the dates counts seconds, so the new document's start is a later second
    std::thread::sleep(std::time::Duration::from_millis(1100));

    let _from = bench.session.file(FileRequest::New(NewKind::FromTemplate(template.clone())));
    let _discard = bench.session.unsaved(qymcad_session::UnsavedAnswer::Discard);
    bench.settle();
    let mut faults = Vec::new();
    {
        let read = bench.session.read();
        let doc = read.doc();
        if doc.timeline().len() != nodes {
            faults.push(format!("the template's {nodes} nodes did not come along: {}", doc.timeline().len()));
        }
        let got = doc.meta();
        if got.title != meta.title || got.author != meta.author || got.version != meta.version {
            faults.push(format!("the properties did not come along: {got:?}"));
        }
        let later = matches!((got.created, template_born), (Some(born), Some(template)) if born.unix_seconds > template.unix_seconds);
        if !later {
            faults.push(format!("the new document is dated {:?}, the template {template_born:?}", got.created));
        }
        if read.file().path.is_some() {
            faults.push(format!("the new document remembers a file: {:?}", read.file().path));
        }
        if read.dirty() != Dirty::Clean {
            faults.push(String::from("the new document is dirty"));
        }
        if !read.names().undo.is_empty() {
            faults.push(format!("the new document has steps to undo: {:?}", read.names().undo));
        }
    }
    bench.param("w", 1.0);
    if bench.session.file(FileRequest::Save) != FileOutcome::NeedsPath {
        faults.push(String::from("Save of the new document did not ask for a path"));
    }
    bench.settle();
    if std::fs::read(&template).ok().as_deref() != Some(template_bytes.as_slice()) {
        faults.push(String::from("the template file changed"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
