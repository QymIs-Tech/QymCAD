//! A face a reference names, moved by an edit and then lost by name, is found by place where it stood the last time a
//! rebuild found it by name, as the released program refreshed the place kept beside a face reference on every rebuild
//! that resolved it and kept that place in its file.

use qymcad_doc::{
    BodyRef, Combine, Extent, FeatureKind, Id, NameId, Node, NodePlace, Picked, PrismFeature, ShellFeature, ShellSide,
    SketchRec, Target, TopoRef, UndoOutcome, Value,
};
use qymcad_ops::{ChangeFeature, FeatureOp, NewFeature, OpRequest};
use qymcad_rebuild::{BodyKey, NodeNote, NodeOutcome};
use qymcad_session::{FileOutcome, FileRequest, NewKind};

use crate::bench::Bench;

/// A block of 20 x 20 x 10 extruded from the first of two squares drawn in one place, and a shell opened at its top.
struct Opened {
    /// The second square's sketch.
    second: Id<SketchRec>,
    /// The extrusion.
    prism: Id<Node>,
    /// The shell.
    shell: Id<Node>,
    /// The name of the top the shell opens, as picked.
    top: NameId,
}

/// The block and its shell, the top picked where it stands, 10 mm up; then the block made 20 tall: its top keeps its
/// name, so the rebuild finds it by name 20 mm up.
fn opened_then_taller(bench: &mut Bench) -> Opened {
    let first = bench.sketch();
    bench.square(first, 10.0);
    let second = bench.sketch();
    bench.square(second, 10.0);
    let prism = bench.extrude(first, 10.0);
    bench.settle();
    let key = BodyKey::own(prism);
    let top = bench.top_face(key);
    let seen = bench.session.read().derived().seen_place(key, top);
    let spec = FeatureKind::Shell(ShellFeature {
        source: BodyRef { node: key.node, slot: key.slot },
        open: TopoRef::picks(vec![Picked { name: top, seen }]),
        thickness: Value::literal(1.0),
        side: ShellSide::Inward,
    });
    let part = bench.part();
    let made =
        bench.run(&OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature { spec, part, place: NodePlace::AtBar }))));
    let shell = qymcad_doc::first_node(&made).expect("a shell");
    bench.settle();
    bench.height(prism, 20.0);
    bench.settle();
    assert_eq!(bench.top_face(key), top, "the taller top keeps its name");
    Opened { second, prism, shell, top }
}

/// The block extruded from the second square, 20 tall: the same block, its top named after the other square.
fn extruded_from_the_second(bench: &mut Bench, opened: &Opened) {
    let profiles = bench.session.read().doc().sketch(opened.second).map(|s| s.contours.ids().collect());
    let spec = FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles: profiles.expect("the second sketch"),
        extent: Extent::Length { value: Value::literal(20.0) },
        combine: Combine::Add(Target::PartBody),
    });
    let change = ChangeFeature { node: opened.prism, spec };
    let _changed = bench.run(&OpRequest::Feature(FeatureOp::Change(Box::new(change))));
    bench.settle();
    assert_ne!(bench.top_face(BodyKey::own(opened.prism)), opened.top, "the top is named after the other square");
}

/// How the shell stands.
#[derive(Debug, PartialEq)]
enum ShellStands {
    /// Refused.
    Red,
    /// Built, its open face found by its name.
    ByName,
    /// Built, its open face told found by place.
    ByPlace,
}

/// How the shell of `opened` stands now.
fn shell_stands(bench: &Bench, opened: &Opened) -> ShellStands {
    let read = bench.session.read();
    let derived = read.derived().node(opened.shell).expect("the shell derived");
    let by_place = derived.notes.iter().any(|n| matches!(n, NodeNote::FoundByPlace { was, .. } if *was == opened.top));
    match (&derived.outcome, by_place) {
        (NodeOutcome::Built, true) => ShellStands::ByPlace,
        (NodeOutcome::Built, false) => ShellStands::ByName,
        _ => ShellStands::Red,
    }
}

/// A BLOCK OPENED AT ITS TOP BY A SHELL, MADE TALLER, THEN EXTRUDED FROM ANOTHER SQUARE IN THE SAME PLACE: the taller
/// top keeps its name, so the rebuild finds it by name and keeps where it stands; extruded from another square, the
/// top is named after that square and the shell's pick is lost by name. It is found by place where the top stood the
/// last time it was found, 20 mm up, the step told in yellow; where the pick saw it, 10 mm up, no face stands. Measured
/// before: the shell went red, its open face lost.
#[test]
fn a_face_moved_then_renamed_is_found_where_it_stood_when_last_found_by_name() {
    let mut bench = Bench::new("witness");
    let opened = opened_then_taller(&mut bench);
    extruded_from_the_second(&mut bench, &opened);
    assert_eq!(shell_stands(&bench, &opened), ShellStands::ByPlace);
}

/// THE PLACE A FACE STOOD WHEN LAST FOUND BY NAME SURVIVES SAVING AND OPENING THE FILE: the block opened at its top and
/// made taller is saved, another document is started, the file is opened again, and the block is extruded from the
/// other square: the shell finds its open face 20 mm up, where it stood when last found, not 10 mm up, where it was
/// picked. Undone, the block is extruded from the first square again: the top wears its name, the shell finds it by
/// that name, and nothing is told found by place. Measured before: after opening the file the shell went red, its open
/// face lost where the pick saw it.
#[test]
fn the_place_a_face_last_stood_survives_saving_and_opening_and_undo_finds_it_by_name() {
    let mut bench = Bench::new("witness-saved");
    let opened = opened_then_taller(&mut bench);
    let saved = bench.folder().join("witness.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done);
    bench.settle();
    assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)));
    bench.settle();
    extruded_from_the_second(&mut bench, &opened);
    assert_eq!(shell_stands(&bench, &opened), ShellStands::ByPlace, "after opening the file");
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }), "the change undone");
    bench.settle();
    assert_eq!(bench.top_face(BodyKey::own(opened.prism)), opened.top, "undone, the top wears its name again");
    assert_eq!(shell_stands(&bench, &opened), ShellStands::ByName, "after undo");
}
