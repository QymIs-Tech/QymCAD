//! THE COPIES OF BODIES: an exact body is copied as the kernel saves it, the same bytes asked twice; a document saved
//! and opened again copies the body it opened from its file, the same bytes; a mesh, and a body not built, have no
//! exact shape and are refused in words.

use std::fs;
use std::path::Path;

use qymcad_doc::{BodyRef, BodySlot};
use qymcad_rebuild::Sheetness;
use qymcad_session::{CopyRefused, FileOutcome, FileRequest, ImportFrom, NewKind};

use crate::bench::Bench;

/// The bodies of the document by how they are made: exact or a mesh.
fn bodies(bench: &Bench, mesh: Sheetness) -> Vec<BodyRef> {
    let read = bench.session.read();
    read.derived()
        .bodies()
        .iter()
        .filter(|(_, body)| (body.sheet == Sheetness::Mesh) == (mesh == Sheetness::Mesh))
        .map(|(key, _)| BodyRef::from(*key))
        .collect()
}

#[test]
fn an_exact_body_is_copied_the_same_bytes_before_and_after_its_file_is_opened_again() {
    let mut bench = Bench::new("copies-exact");
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/open-block.step");
    let file = bench.folder().join("open-block.step");
    fs::copy(&step, &file).expect("the STEP copied");
    crate::import_sources::land(&mut bench, ImportFrom::File(file));
    let exact = bodies(&bench, Sheetness::Solid);
    assert!(!exact.is_empty(), "GUARD: the block brought in is an exact body");
    let first = bench.session.read().copy_bodies(&exact).expect("the exact bodies are copied");
    assert!(first.iter().all(|copy| !copy.bytes.is_empty()), "a copy holds no bytes");
    assert_eq!(first.iter().map(|copy| copy.body).collect::<Vec<_>>(), exact, "the copies stand in the order asked");
    let again = bench.session.read().copy_bodies(&exact).expect("copied again");
    assert_eq!(first, again, "the same body copied twice gave other bytes");
    let saved = bench.folder().join("copies.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done);
    bench.settle();
    assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)));
    bench.settle();
    let opened = bench.session.read().copy_bodies(&exact).expect("the bodies of the file opened are copied");
    assert_eq!(first, opened, "the body opened from its file copies other bytes");
}

#[test]
fn a_mesh_and_a_body_not_built_have_no_exact_shape_and_are_refused() {
    let mut bench = Bench::new("copies-refused");
    let stl = crate::import::block_stl(&bench.folder());
    crate::import_sources::land(&mut bench, ImportFrom::File(stl));
    let meshes = bodies(&bench, Sheetness::Mesh);
    let mesh = *meshes.first().expect("GUARD: the STL block is a mesh body");
    let refused = bench.session.read().copy_bodies(&[mesh]);
    assert_eq!(refused, Err(CopyRefused::NoShape { body: mesh }), "a mesh was copied");
    let made = bench.session.read().doc().timeline().in_order().next().map(|node| node.id).expect("a node");
    let missing = BodyRef { node: made, slot: BodySlot { index: 9 } };
    let refused = bench.session.read().copy_bodies(&[missing]);
    assert_eq!(refused, Err(CopyRefused::NoShape { body: missing }), "a body not built was copied");
}
