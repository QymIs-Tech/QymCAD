//! A FILE SAVED OPENS WITHOUT BEING BUILT AGAIN: every file the released program shipped and every private sample of
//! this tree, opened, saved, and opened in a later run, takes the bodies the file kept - its opening builds no
//! operation, where building the same document again from nothing builds every one. The released program held the
//! examples and the samples to budgets of time measured on one machine; the count holds on any. A document of fewer
//! than [`FEW_NODES`] operations is passed over.

use std::fs;

use qymcad_session::{FileOutcome, FileRequest};

use crate::bench::Bench;
use crate::opened::released_files;

/// The fewest operations a document is counted with.
const FEW_NODES: usize = 10;

/// How many operations opening a saved document and building it again built.
#[derive(Debug)]
struct Built {
    open: u32,
    whole: u32,
}

/// `file` opened, saved and opened again in a later run, then built again from nothing; `None` for a document of
/// fewer than [`FEW_NODES`] operations.
fn built(file: &std::path::Path) -> Option<Built> {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut first = Bench::new(&format!("open-cost-{name}"));
    let copy = first.folder().join(&name);
    fs::copy(file, &copy).expect("a copy of the file");
    assert!(matches!(first.session.file(FileRequest::Open(copy)), FileOutcome::Started(_)), "{name}");
    first.settle();
    if first.session.read().doc().timeline().in_order().count() < FEW_NODES {
        return None;
    }
    let saved = first.folder().join(format!("saved-{name}"));
    assert!(matches!(first.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)), "{name}");
    first.settle();
    let mut bench = first.next_run();
    assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)), "{name}");
    bench.settle();
    let open = bench.session.read().derived().report().built;
    bench.session.rebuild_everything();
    bench.settle();
    Some(Built { open, whole: bench.session.read().derived().report().built })
}

#[test]
fn a_file_saved_opens_without_building_an_operation() {
    let mut counted = 0;
    let mut faults = Vec::new();
    for file in released_files() {
        let Some(built) = built(&file) else { continue };
        counted += 1;
        if built.open > 0 || built.whole == 0 {
            faults.push(format!("{}: {built:?}", file.display()));
        }
    }
    assert!(counted > 0, "GUARD: no document of {FEW_NODES} operations or more was counted");
    assert!(
        faults.is_empty(),
        "documents opened by building operations, or built again by none:\n  {}",
        faults.join("\n  ")
    );
}
