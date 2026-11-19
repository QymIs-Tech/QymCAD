//! OPENING IS NOT AN EDIT, AND WHAT WAS AUTHORED SURVIVES A SAVE AND AN OPEN: a document saved and opened in a fresh
//! session holds the same authored key, its bodies, nothing to undo, and is clean through any number of frames and
//! rebuilds; the first real edit makes it dirty.

use std::path::PathBuf;
use std::time::Instant;

use qymcad_doc::DocKey;
use qymcad_session::{Dirty, FileOutcome, FileRequest};

use qymcad_math::Vec3;

use crate::bench::Bench;

/// What a saved document was: the file, its authored key, and the size of every body by its key.
struct Saved {
    path: PathBuf,
    key: DocKey,
    bodies: Vec<String>,
}

/// Every body derived now by its key, with the size of its box.
fn bodies(bench: &Bench) -> Vec<String> {
    let read = bench.session.read();
    let shown = read.derived().bodies().iter();
    shown.map(|(key, body)| format!("{key:?} {:?}", body.built.mesh().bounds().size())).collect()
}

/// A block, a parameter and a named node, saved as `name` in the bench's folder.
fn a_saved_block(bench: &mut Bench, name: &str) -> Saved {
    let node = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    bench.param("w", 40.0);
    let rename = qymcad_ops::OpRequest::Timeline(qymcad_ops::TimelineOp::Rename(qymcad_ops::RenameRec {
        beside: Vec::new(),
        id: node,
        name: qymcad_doc::Name::Given(String::from("Base")),
    }));
    let _renamed = bench.run(&rename);
    bench.settle();
    let path = bench.folder().join(name);
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.read().dirty(), Dirty::Clean, "saved");
    Saved { path, key: bench.session.read().head().key, bodies: bodies(bench) }
}

/// A DOCUMENT OPENED IS AS IT WAS SAVED AND CLEAN: in a later run of the program the file opens with the authored
/// key it was saved with and the same bodies; nothing to undo or redo; clean after the opening, after 30 frames each
/// showing the bodies, and after a rebuild of everything; the rebuild the opening runs says no fault; then a real
/// edit makes it dirty.
#[test]
fn a_document_opened_is_as_it_was_saved_and_clean() {
    let mut first = Bench::new("ported-open-no-edit");
    let saved = a_saved_block(&mut first, "block.qcad");
    let mut bench = first.next_run();
    bench.param("left_behind", 1.0);
    let _discard = bench.session.file(FileRequest::Open(saved.path.clone()));
    let _answered = bench.session.unsaved(qymcad_session::UnsavedAnswer::Discard);
    bench.settle();
    let mut faults = Vec::new();
    {
        let read = bench.session.read();
        if read.head().key != saved.key {
            faults.push(String::from("the document opened is not the document saved"));
        }
        if read.names() != qymcad_doc::HistoryNames::default() {
            faults.push(format!("the opening left steps to undo or redo: {:?}", read.names()));
        }
        if read.dirty() != Dirty::Clean {
            faults.push(String::from("dirty right after the opening"));
        }
        if read.file().path.as_deref() != Some(saved.path.as_path()) {
            faults.push(format!("the document's file is {:?}", read.file().path));
        }
        if !read.faults().is_empty() {
            faults.push(format!("the opening says faults: {:?}", read.faults()));
        }
    }
    if bodies(&bench) != saved.bodies {
        faults.push(String::from("the bodies opened differ from those saved"));
    }
    for frame in 0..30 {
        let _tick = bench.session.tick(Instant::now());
        if bench.session.read().derived().bodies().is_empty() {
            faults.push(format!("frame {frame}: no body on screen"));
        }
        if bench.session.read().dirty() != Dirty::Clean {
            faults.push(format!("frame {frame}: dirty"));
        }
    }
    bench.session.rebuild_everything();
    bench.settle();
    if bench.session.read().dirty() != Dirty::Clean {
        faults.push(String::from("dirty after a rebuild of everything"));
    }
    bench.param("h", 5.0);
    if bench.session.read().dirty() != Dirty::Changed {
        faults.push(String::from("a real edit after the opening left the document clean"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// AN OPEN OVER A DIRTY DOCUMENT ASKS FIRST, AND CANCEL STAYS: the document is as it was, still dirty, its steps
/// still there.
#[test]
fn an_open_over_a_dirty_document_asks_and_cancel_stays() {
    let mut first = Bench::new("ported-open-asks");
    let saved = a_saved_block(&mut first, "block.qcad");
    first.param("after", 2.0);
    let key = first.session.read().head().key;
    let steps = first.session.read().names().undo.len();
    let asked = first.session.file(FileRequest::Open(saved.path));
    assert!(matches!(asked, FileOutcome::Asking(_)), "{asked:?}");
    let _stayed = first.session.unsaved(qymcad_session::UnsavedAnswer::Cancel);
    first.settle();
    let read = first.session.read();
    assert_eq!(read.head().key, key, "the document stays");
    assert_eq!(read.dirty(), Dirty::Changed, "still dirty");
    assert_eq!(read.names().undo.len(), steps, "its steps stay");
}

/// AN EDIT RIGHT AFTER THE OPENING REBUILDS WHAT IT CHANGES: the block of 20 x 20 x 10 saved, opened in a later run,
/// its extrusion given 15 at once stands 15 high; the opening kept no body that an edit would leave standing.
#[test]
fn an_edit_right_after_the_opening_rebuilds_what_it_changes() {
    let mut first = Bench::new("ported-open-then-edit");
    let saved = a_saved_block(&mut first, "block.qcad");
    let mut bench = first.next_run();
    let _opening = bench.session.file(FileRequest::Open(saved.path.clone()));
    bench.settle();
    let node = bench
        .doc(|doc| {
            doc.timeline().in_order().find(|n| matches!(n.kind, qymcad_doc::FeatureKind::Prism(_))).map(|n| n.id)
        })
        .expect("the opened document holds the extrusion");
    bench.height(node, 15.0);
    bench.settle();
    let size = bench.size_of(node);
    assert!((size.z - 15.0).abs() < 1e-6, "the block opened and given 15 stands {} high", size.z);
}
