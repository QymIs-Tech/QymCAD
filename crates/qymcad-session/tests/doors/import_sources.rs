//! AN IMPORT SOURCE GOES WITH ITS PART AND CAN BE BROUGHT IN AGAIN: the original a model was brought in from is kept
//! in the document; deleting the part it came in as takes it away, and brought in again from the document it lands
//! a second time; a drawing brought in again asks its plane again and lays a second sketch; a body brought in holds
//! its names when it is recognised again or rescaled, and through saving and opening.

use qymcad_doc::{AnyId, ComponentKind, ComponentRec, Id, ItemRef};
use qymcad_io::FileUnit;
use qymcad_ops::{Cascade, delete_request};
use qymcad_session::{FileOutcome, FileRequest, ImportFrom, OpOutcome, PendingAnswer, PendingLanding, PendingQuestion};

use crate::bench::Bench;

/// The import `from` read and landed as millimetres when it asks; the components the landing made - a file that
/// states its unit lands with no question, and its components are those new in the document.
pub(crate) fn land(bench: &mut Bench, from: ImportFrom) -> Vec<Id<ComponentRec>> {
    let there: Vec<Id<ComponentRec>> = bench.session.read().doc().components().store().ids().collect();
    let started = bench.session.file(crate::bench::import_of(from));
    assert!(matches!(started, FileOutcome::Started(_)), "{started:?}");
    bench.settle();
    if bench.session.read().pending().is_none() {
        let read = bench.session.read();
        return read.doc().components().store().ids().filter(|c| !there.contains(c)).collect();
    }
    let made = match bench.session.answer(PendingAnswer::Unit(FileUnit::Millimetre)) {
        OpOutcome::Done { made, .. } => made,
        other @ (OpOutcome::Unchanged | OpOutcome::Pending | OpOutcome::Refused(_) | OpOutcome::Busy) => {
            panic!("the model did not land: {other:?}")
        }
    };
    bench.settle();
    made.iter().filter_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).collect()
}

/// AN IMPORT SOURCE GOES WITH ITS PART: a block brought in from an STL keeps one original in the document; the part it
/// came in as deleted, the original is gone with it, and no row of a source stays.
#[test]
fn an_import_source_goes_with_its_part() {
    let mut bench = Bench::new("ported-source-goes");
    let file = crate::import::block_stl(&bench.folder());
    let made = land(&mut bench, ImportFrom::File(file));
    assert_eq!(bench.session.read().doc().sources().len(), 1, "the original is kept");
    let part = *made.first().expect("the part the file came in as");
    let items = [ItemRef::Record(AnyId::Component(part))];
    let delete = delete_request(bench.session.read().doc(), &items, Cascade::Alone).expect("a delete request");
    let _deleted = bench.run(&delete);
    bench.settle();
    assert!(bench.session.read().doc().component(part).is_none(), "the part is deleted");
    assert_eq!(bench.session.read().doc().sources().len(), 0, "its original went with it");
}

/// AN IMPORT SOURCE CAN BE BROUGHT IN AGAIN: the block brought in, then brought in again from the original the
/// document keeps - it lands a second time (asking for its unit as the file did), two bodies stand, and the document
/// still keeps one original.
#[test]
fn an_import_source_can_be_brought_in_again() {
    let mut bench = Bench::new("ported-source-again");
    let file = crate::import::block_stl(&bench.folder());
    let _first = land(&mut bench, ImportFrom::File(file));
    let source = bench.session.read().doc().sources().ids().next().expect("the original kept");
    let again = land(&mut bench, ImportFrom::Embedded(source));
    assert!(!again.is_empty(), "the original brought in again lands");
    assert_eq!(bench.session.read().derived().bodies().len(), 2, "two bodies stand");
    assert_eq!(bench.session.read().doc().sources().len(), 1, "one original is kept");
}

/// The drawing `from` read and answered with XY of the root; the question it asked before the answer.
pub(crate) fn drawn_on_xy(bench: &mut Bench, from: ImportFrom) -> Option<PendingQuestion> {
    let started = bench.session.file(crate::bench::import_of(from));
    assert!(matches!(started, FileOutcome::Started(_)), "{started:?}");
    bench.settle();
    let asked = bench.session.read().pending().map(PendingLanding::question);
    let part = bench.session.read().doc().root();
    let seat = qymcad_ops::SketchSeat::World(qymcad_doc::BasePlane::Xy);
    let _landed = bench.session.answer(PendingAnswer::Seat(qymcad_session::SeatAnswer { seat, part }));
    bench.settle();
    asked
}

/// A DRAWING KEPT AS A SOURCE IS BROUGHT IN AGAIN AND ASKS ITS PLANE AGAIN: the released program's DXF drawn on XY,
/// then brought in again from the original the document keeps, asks for its plane as the file did and, answered,
/// lays a second sketch beside the first; the document still keeps one original.
#[test]
fn a_drawing_kept_as_a_source_is_brought_in_again_and_asks_its_plane_again() {
    let mut bench = Bench::new("ported-drawing-again");
    let file =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-io/tests/data/released/drawing.dxf");
    let first = drawn_on_xy(&mut bench, ImportFrom::File(file));
    let source = bench.session.read().doc().sources().ids().next().expect("the original kept");
    let again = drawn_on_xy(&mut bench, ImportFrom::Embedded(source));
    let sketches = bench.session.read().doc().sketches().iter().filter(|sketch| sketch.source.is_some()).count();
    let kept = bench.session.read().doc().sources().len();
    assert_eq!(first, Some(PendingQuestion::Seat), "GUARD: the drawing from its file asks its plane");
    assert_eq!(again, Some(PendingQuestion::Seat), "the drawing brought in again does not ask its plane");
    assert_eq!(sketches, 2, "the drawing brought in again laid {sketches} sketches of it in all, not two");
    assert_eq!(kept, 1, "the document keeps {kept} originals, not one");
}

/// A REBUILD OF EVERYTHING BRINGS AN IMPORTED BODY BACK: the block brought in from an STL, every node built again
/// from nothing, stands as it stood, its names and its node's state the same.
#[test]
fn a_rebuild_of_everything_brings_an_imported_body_back() {
    let mut bench = Bench::new("ported-import-rebuilt");
    let file = crate::import::block_stl(&bench.folder());
    let landed = land(&mut bench, ImportFrom::File(file));
    assert!(!landed.is_empty(), "GUARD: the block lands");
    let shot = bench.shot();
    bench.built_anew();
    let differences = shot.differences(&bench.shot());
    assert!(differences.is_empty(), "the imported block rebuilt from nothing differs: {differences:#?}");
}

/// A MESH RECOGNISED AGAIN AT ANOTHER TOLERANCE KEEPS THE NAMES OF ITS FACES: the block brought in from an STL and
/// recognised at the tolerance of 1, its tolerance made 2, gives the same body under the same names - the block's
/// mesh is the same six planes at both.
#[test]
fn a_mesh_recognised_again_at_another_tolerance_keeps_the_names_of_its_faces() {
    use qymcad_doc::{FeatureField, FeatureKind, FeatureValue, MeshRecognisedFeature, Value, ValueInput, ValueKey};

    let mut bench = Bench::new("ported-recognised-again");
    let file = crate::import::block_stl(&bench.folder());
    let landed = land(&mut bench, ImportFrom::File(file));
    let part = *landed.first().expect("the block lands as a part");
    bench.enter(part);
    let mesh =
        bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the node of the mesh brought in");
    let recognised = bench.feature(FeatureKind::MeshRecognised(MeshRecognisedFeature {
        source: Bench::body_ref(mesh),
        tolerance: Value::literal(1.0),
        sharp: Value::literal(30.0),
        simplify: Value::literal(0.0),
    }));
    bench.settle();
    let at_one = bench.shot();
    let key = ValueKey::Feature(FeatureValue { node: recognised, field: FeatureField::RecogniseTolerance });
    let set = bench.set(key, ValueInput::Literal(2.0));
    bench.settle();
    let differences = at_one.differences(&bench.shot());
    let held = bench.doc(|doc| {
        let node = doc.timeline().node(recognised)?;
        if let FeatureKind::MeshRecognised(feature) = &node.kind { Some(feature.tolerance.clone()) } else { None }
    });
    assert!(matches!(set, OpOutcome::Done { .. }), "the tolerance made 2: {set:?}");
    assert_eq!(held, Some(Value::literal(2.0)), "GUARD: the recognition holds the tolerance of 2");
    assert!(differences.is_empty(), "recognised again at 2 the block differs: {differences:#?}");
}

/// A ROUNDING HOLDS ITS EDGE WHEN THE MESH IS RECOGNISED AGAIN: the block brought in from an STL and recognised at the
/// tolerance of 1 and a sharpness of 30 deg, its bottom front edge along X rounded R1 in the part; recognised again at
/// a tolerance of 2 and a sharpness of 40, the faces of the block keep their names and the rounding still runs along
/// that edge.
#[test]
fn a_rounding_holds_its_edge_when_the_mesh_is_recognised_again() {
    use qymcad_doc::{
        FeatureField, FeatureKind, FeatureValue, FilletFeature, MeshRecognisedFeature, NameId, TopoRef, Value,
        ValueInput, ValueKey,
    };

    let mut bench = Bench::new("ported-recognised-rounding");
    let file = crate::import::block_stl(&bench.folder());
    let part = *land(&mut bench, ImportFrom::File(file)).first().expect("the block lands as a part");
    bench.enter(part);
    let mesh =
        bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the node of the mesh brought in");
    let recognised = bench.feature(FeatureKind::MeshRecognised(MeshRecognisedFeature {
        source: Bench::body_ref(mesh),
        tolerance: Value::literal(1.0),
        sharp: Value::literal(30.0),
        simplify: Value::literal(0.0),
    }));
    bench.settle();
    let names = |bench: &Bench| {
        let mut names: Vec<NameId> = bench.body(recognised).built.faces().iter().map(|f| f.name).collect();
        names.sort_unstable();
        names
    };
    let before = names(&bench);
    let edge = bench
        .body(recognised)
        .built
        .edges()
        .iter()
        .find(|e| (e.middle.x - 20.0).abs() < 1e-3 && e.middle.y.abs() < 1e-3 && e.middle.z.abs() < 1e-3)
        .map(|e| e.name)
        .expect("the bottom front edge along X");
    let rounding = bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(recognised),
        edges: TopoRef::picks(vec![bench.pick(recognised, edge)]),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    }));
    bench.settle();
    let set = |bench: &mut Bench, field: FeatureField, value: f64| {
        let key = ValueKey::Feature(FeatureValue { node: recognised, field });
        assert!(matches!(bench.set(key, ValueInput::Literal(value)), OpOutcome::Done { .. }), "{field:?} made {value}");
        bench.settle();
    };
    set(&mut bench, FeatureField::RecogniseTolerance, 2.0);
    set(&mut bench, FeatureField::SharpAngle, 40.0);
    assert!(bench.derived().report().failed.is_empty(), "recognised again, something refused");
    assert_eq!(names(&bench), before, "the faces of the block changed their names when it was recognised again");
    // the round face of R1 along the bottom front edge stands with its middle near x = 20, y and z under 1
    let key = qymcad_rebuild::BodyKey::own(rounding);
    let along = bench.body(rounding).built.faces().iter().any(|f| {
        bench
            .derived()
            .seen_place(key, f.name)
            .is_some_and(|seen| (seen.at.x - 20.0).abs() < 1.0 && seen.at.y < 1.0 && seen.at.z < 1.0)
    });
    assert!(along, "the rounding left the edge it was laid on");
}

/// The face of the rounding `node` standing with its middle near `near`, within 1 mm.
fn rounded_near(bench: &Bench, node: Id<qymcad_doc::Node>, near: qymcad_math::Point3) -> bool {
    let key = qymcad_rebuild::BodyKey::own(node);
    let derived = bench.derived();
    bench
        .body(node)
        .built
        .faces()
        .iter()
        .any(|f| derived.seen_place(key, f.name).is_some_and(|seen| seen.at.distance(near) < 1.0))
}

/// A BODY BROUGHT IN FROM A FILE HOLDS ITS NAMES WHEN ITS SCALE IS CHANGED, and after saving and opening at the new
/// scale: a block of 20 x 10 x 5 written as STEP and brought in, its top front edge rounded R1 in the part, the scale
/// of the import made 2 - the rounding stands on the edge at twice its place, and after the document is saved and
/// opened again, raised from its file at the new scale, it still does.
#[test]
fn a_rescaled_import_holds_its_names_through_opening() {
    use qymcad_doc::{
        Combine, FeatureField, FeatureKind, FeatureValue, FilletFeature, TopoRef, Value, ValueInput, ValueKey,
    };
    use qymcad_io::FormatId;
    use qymcad_math::{Point3, Vec3};
    use qymcad_rebuild::ExportTarget;
    use qymcad_session::{ExportAsk, MeshDetail, ShownNames};

    let mut maker = Bench::new("ported-rescaled-import-maker");
    let _block = maker.box_primitive(crate::bench::Block {
        size: Vec3 { x: 20.0, y: 10.0, z: 5.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let step = maker.folder().join("block.step");
    let ask = ExportAsk {
        target: ExportTarget::Everything,
        format: FormatId::Step,
        to: step.clone(),
        names: ShownNames::default(),
        detail: MeshDetail::AsShown,
    };
    assert!(matches!(maker.session.file(FileRequest::Export(ask)), FileOutcome::Started(_)), "the block written");
    maker.settle();

    let mut bench = Bench::new("ported-rescaled-import");
    let landed = land(&mut bench, ImportFrom::File(step));
    let part = bench
        .doc(|doc| landed.iter().copied().find(|c| doc.component(*c).is_some_and(|c| c.kind == ComponentKind::Part)))
        .expect("the block lands as a part");
    bench.enter(part);
    let brought = bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the node brought in");
    let edge = bench
        .body(brought)
        .built
        .edges()
        .iter()
        .find(|e| (e.middle.x - 10.0).abs() < 1e-3 && e.middle.y.abs() < 1e-3 && (e.middle.z - 5.0).abs() < 1e-3)
        .map(|e| e.name)
        .expect("the top front edge");
    let rounding = bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(brought),
        edges: TopoRef::picks(vec![bench.pick(brought, edge)]),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    }));
    bench.settle();
    assert!(
        rounded_near(&bench, rounding, Point3 { x: 10.0, y: 0.3, z: 4.7 }),
        "GUARD: the rounding is not on the edge"
    );
    let scale = ValueKey::Feature(FeatureValue { node: brought, field: FeatureField::Scale });
    assert!(matches!(bench.set(scale, ValueInput::Literal(2.0)), OpOutcome::Done { .. }), "the scale made 2");
    bench.settle();
    let twice = Point3 { x: 20.0, y: 0.3, z: 9.7 };
    assert!(bench.derived().report().failed.is_empty(), "something refused at the new scale");
    assert!(rounded_near(&bench, rounding, twice), "at twice the scale the rounding left the edge at twice its place");
    let saved = bench.folder().join("rescaled.qcad");
    assert!(
        matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_) | FileOutcome::Done),
        "the document saved"
    );
    bench.settle();
    assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)), "the document opened");
    bench.settle();
    bench.built_anew();
    assert!(bench.derived().report().failed.is_empty(), "something refused after opening at the new scale");
    assert!(rounded_near(&bench, rounding, twice), "after opening at twice the scale the rounding left its edge");
}

/// THE BYTES OF A FILE ARE PASSED OVER FOR THEIR DIGEST ONCE, by the job that reads them: from the reading of a STEP
/// through its landing, its rebuild, an edit after it and a rebuild of everything the file is digested once, and once
/// more by the reading of the saved document, whatever a tick, a commit or a pass of the rebuild asks of it. A
/// file of 374 MB passed over by the landing, the tick or the pass holds a frame of the window each time.
#[test]
fn the_bytes_of_a_file_are_digested_once_from_its_reading_on() {
    use qymcad_math::work::WorkKind;

    let mut bench = Bench::new("file-digested-once");
    let file = crate::import_grows_with_its_file::solids(&bench.folder(), 2);
    let whole = std::fs::metadata(&file).expect("the file written").len();
    let brought = crate::bench::work_of(|| {
        let made = land(&mut bench, ImportFrom::File(file));
        assert!(!made.is_empty(), "GUARD: the file lands");
        bench.param("after", 1.0);
        bench.settle();
        bench.built_anew();
    });
    assert_eq!(brought.of(WorkKind::ByteDigested), whole, "from its reading to a rebuild of everything");
    let saved = bench.folder().join("digested.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)), "saved");
    bench.settle();
    let opened = crate::bench::work_of(|| {
        assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)), "opened");
        bench.settle();
    });
    assert_eq!(bench.session.read().doc().sources().len(), 1, "GUARD: the document holds the file");
    assert_eq!(opened.of(WorkKind::ByteDigested), whole, "from the opening of the document to its rebuild");
}
