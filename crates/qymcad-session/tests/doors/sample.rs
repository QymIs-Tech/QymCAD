//! The sample a first start opens with.

use qymcad_doc::{FeatureKind, Name};
use qymcad_session::{Dirty, FileOutcome, FileRequest, NewKind};

use crate::bench::{Bench, cube_of};

/// The sample is one part of the name the window gave, a sketch and its extrusion making a cube of 20 mm about the
/// origin, worked in from the root, with nothing to undo and nothing to save.
#[test]
fn the_sample_is_a_cube_of_twenty_with_nothing_to_undo() {
    let mut bench = Bench::new("sample");
    let name = "Sample cube".to_owned();
    let outcome = bench.session.file(FileRequest::New(NewKind::Sample { part_name: name.clone() }));
    assert_eq!(outcome, FileOutcome::Done);
    bench.settle();
    let read = bench.session.read();
    let doc = read.doc();
    let parts: Vec<_> = doc.components().children(doc.root()).collect();
    assert_eq!(parts.len(), 1, "one part");
    assert_eq!(parts[0].name, Name::Given(name));
    assert_eq!(read.context().active(), None, "the root is worked in");
    let prisms: Vec<_> = doc.timeline().in_order().filter(|n| matches!(n.kind, FeatureKind::Prism(_))).collect();
    assert_eq!(prisms.len(), 1, "one extrusion");
    let size = bench.size_of(prisms[0].id);
    assert!(cube_of(size, 20.0), "a cube of 20: {size:?}");
    assert!(read.names().undo.is_empty(), "nothing to undo");
    assert_eq!(read.dirty(), Dirty::Clean);
}
