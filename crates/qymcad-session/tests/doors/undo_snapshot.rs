//! THE UNDO HISTORY IS CHEAP: the bytes of an embedded original are one shared buffer, never copied into a step. The
//! depth of undo following the setting is held by `tests/doors/history.rs`
//! `::a_cap_changed_in_the_settings_holds_at_once_and_is_read_back`.

use std::sync::Arc;

use qymcad_doc::UndoOutcome;
use qymcad_io::FileUnit;
use qymcad_session::{FileOutcome, FileRequest, ImportFrom, OpOutcome, PendingAnswer};

use crate::bench::Bench;

/// How many steps are laid over the import: the 40 of the released check on an assembly of 89 MB of sources.
const STEPS: usize = 40;

/// The block of `crate::import::block_stl` brought in from its file as millimetres, landed as one step.
fn import_block(bench: &mut Bench) {
    let file = crate::import::block_stl(&bench.folder());
    let started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
    assert!(matches!(started, FileOutcome::Started(_)), "{started:?}");
    bench.settle();
    let landed = bench.session.answer(PendingAnswer::Unit(FileUnit::Millimetre));
    assert!(matches!(landed, OpOutcome::Done { .. }), "{landed:?}");
    bench.settle();
}

/// The buffer of the one embedded original of the head.
fn source_bytes(bench: &Bench) -> Arc<[u8]> {
    let read = bench.session.read();
    let source = read.doc().sources().iter().next().map(|s| Arc::clone(s.bytes.bytes()));
    source.expect("the original embedded")
}

/// AN UNDO STEP NEVER CARRIES THE BYTES OF AN EMBEDDED ORIGINAL: 40 steps over an import, each head holds the one
/// buffer the import read (the same allocation, not a copy); all 40 taken back, the buffer is still that one, whole,
/// and a save after it writes the file.
#[test]
fn an_undo_step_shares_the_bytes_of_an_embedded_original() {
    let mut bench = Bench::new("ported-undo-shares-bytes");
    import_block(&mut bench);
    let read = source_bytes(&bench);
    let mut faults = Vec::new();
    for step in 0..STEPS {
        bench.param(&format!("p{step}"), 1.0);
        if !Arc::ptr_eq(&source_bytes(&bench), &read) {
            faults.push(format!("step {step}: the head holds a copy of the original's bytes"));
        }
    }
    for step in 0..STEPS {
        if !matches!(bench.session.undo(), UndoOutcome::Undone { .. }) {
            faults.push(format!("undo {step} took nothing back"));
        }
        if !Arc::ptr_eq(&source_bytes(&bench), &read) {
            faults.push(format!("undo {step}: the head holds a copy of the original's bytes"));
        }
    }
    let saved = bench.folder().join("block.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
    bench.settle();
    if bench.session.read().dirty() != qymcad_session::Dirty::Clean || !saved.is_file() {
        faults.push(String::from("the document after all the undos did not save whole"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
