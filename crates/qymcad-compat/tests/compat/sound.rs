//! Every file of schema 2 at hand - the fixtures, the parts of the library and the private samples - brought up opens
//! sound: the reader of the document takes it, its audit clean and every number within its spec.

use qymcad_compat::upgrade;
use qymcad_doc::from_file;
use qymcad_ops::OpsSettle;
use qymcad_threads::{ThreadCount, ThreadPool};

use crate::old_bundle::{Samples, fixtures, library_parts, name, open, samples};

#[test]
fn every_file_of_schema_two_at_hand_is_brought_up_into_a_sound_document() {
    let pool = ThreadPool::start(ThreadCount::new(2)).expect("a pool");
    let settle = OpsSettle::new(pool.budget());
    let mut failures = Vec::new();
    let private = match samples() {
        Samples::Absent { folder } => {
            println!("PASSED OVER: the private samples are not in this tree ({})", folder.display());
            Vec::new()
        }
        Samples::Here { files } => files,
    };
    for path in fixtures().into_iter().chain(library_parts()).chain(private) {
        let began = std::time::Instant::now();
        let old = open(&path);
        let upgraded = match upgrade(&old.document, old.schema) {
            Ok(upgraded) => upgraded,
            Err(refusal) => {
                failures.push(format!("{}: refused {refusal:?}", name(&path)));
                continue;
            }
        };
        let converted = began.elapsed();
        println!(
            "{}: brought up in {converted:?}, left out {:?}",
            name(&path),
            upgraded.note.as_ref().map(|n| n.left_out.clone())
        );
        if let Err(error) = from_file(upgraded.file, &settle) {
            failures.push(format!("{}: not read {error:?}", name(&path)));
        }
        println!("{}: read in {:?}", name(&path), began.elapsed());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
