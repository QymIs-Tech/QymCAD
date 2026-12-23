//! THE COPIES OF BODIES: an exact body is copied as the kernel saves it, the same bytes asked twice; a document saved
//! and opened again copies the body it opened from its file, the same bytes; a mesh is copied by its triangles and
//! drawn from them; a body not built has no shape and is refused in words. The plate a sketch cuts is copied with no
//! body of it in the document: as thick as asked under the plane of the sketch, its openings cut and an island in an
//! opening standing; the same bytes whatever else of the document changes; a sketch that closes nothing refused.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use qymcad_doc::{BodyRef, BodySlot, Id, SideFile, SketchRec};
use qymcad_kernel_port::{
    Answer, BodyBlob, BodyBlobs, BodyKey, DiagnosticSink, Fineness, GeomQuality, KernelFactory, KernelSettings,
    Question, ShapeBytes, SolidInfo,
};
use qymcad_math::{Length, Point2, Vec2, Vec3};
use qymcad_occt::OcctFactory;
use qymcad_ops::{DerivedFacts, PlateAsk, ShapeDrawn, ShapeOf};
use qymcad_rebuild::Sheetness;
use qymcad_session::{CopyRefused, FileOutcome, FileRequest, ImportFrom, NewKind};
use qymcad_threads::{ThreadCount, ThreadPool};

use crate::bench::{Bench, Circle, Rect};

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

/// The ask of the copies of `bodies`.
fn of_bodies(bodies: &[BodyRef]) -> Vec<ShapeOf> {
    bodies.iter().copied().map(ShapeOf::Body).collect()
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
    let first = bench.session.read().copy_shapes(&of_bodies(&exact)).expect("the exact bodies are copied");
    assert!(first.iter().all(|copy| !copy.bytes.is_empty()), "a copy holds no bytes");
    assert_eq!(
        first.iter().map(|copy| copy.of).collect::<Vec<_>>(),
        of_bodies(&exact),
        "the copies stand in the order asked"
    );
    let again = bench.session.read().copy_shapes(&of_bodies(&exact)).expect("copied again");
    assert_eq!(first, again, "the same body copied twice gave other bytes");
    let saved = bench.folder().join("copies.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done);
    bench.settle();
    assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)));
    bench.settle();
    let opened =
        bench.session.read().copy_shapes(&of_bodies(&exact)).expect("the bodies of the file opened are copied");
    assert_eq!(first, opened, "the body opened from its file copies other bytes");
}

#[test]
fn a_mesh_is_copied_by_its_triangles_and_drawn_again_from_the_copy_to_the_bit() {
    let mut bench = Bench::new("copies-mesh");
    let stl = crate::import::block_stl(&bench.folder());
    crate::import_sources::land(&mut bench, ImportFrom::File(stl));
    let mesh = *bodies(&bench, Sheetness::Mesh).first().expect("GUARD: the STL block is a mesh body");
    let copies = bench.session.read().copy_shapes(&[ShapeOf::Body(mesh)]).expect("a mesh is copied");
    let side = SideFile::new(Arc::clone(&copies[0].bytes));
    for fineness in [Fineness::View, Fineness::Within(Length::mm(0.01))] {
        let ask = |bench: &Bench| bench.session.read().facts().drawn_shape(&side, fineness);
        let _asked = ask(&bench);
        bench.settle();
        let ShapeDrawn::Drawn(drawn) = ask(&bench) else { panic!("the copy of a mesh is not drawn") };
        let ShapeDrawn::Drawn(stands) = bench.session.read().facts().body_drawn(mesh) else {
            panic!("the mesh of the CAD is not drawn")
        };
        assert_eq!(drawn.built.mesh().vertices(), stands.built.mesh().vertices(), "a corner of the copy moved");
        assert_eq!(
            drawn.built.mesh().triangles(),
            stands.built.mesh().triangles(),
            "a triangle of the copy is another"
        );
        assert_eq!(drawn.built.faces().len(), stands.built.faces().len(), "the copy is cut into other faces");
        assert!(drawn.strays.mm.abs() < f64::EPSILON, "a mesh strays from itself");
    }
}

#[test]
fn a_body_not_built_has_no_shape_and_is_refused() {
    let mut bench = Bench::new("copies-refused");
    let stl = crate::import::block_stl(&bench.folder());
    crate::import_sources::land(&mut bench, ImportFrom::File(stl));
    let made = bench.session.read().doc().timeline().in_order().next().map(|node| node.id).expect("a node");
    let missing = BodyRef { node: made, slot: BodySlot { index: 9 } };
    let refused = bench.session.read().copy_shapes(&[ShapeOf::Body(missing)]);
    assert_eq!(refused, Err(CopyRefused::NoShape { body: missing }), "a body not built was copied");
}

/// A rectangle of a sheet drawn: 100 x 60 about the origin, a hole of 20 in it and a pin of 10 in the hole.
fn sheet_drawn(bench: &mut Bench) -> Id<SketchRec> {
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 50.0, y: 30.0 } });
    for radius in [10.0, 5.0] {
        bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius });
    }
    sketch
}

/// The plate of `sketch`, `thickness` mm thick.
fn plate_of(sketch: Id<SketchRec>, thickness: f64) -> ShapeOf {
    ShapeOf::Plate(PlateAsk { sketch, thickness: Length::mm(thickness) })
}

/// The solids of the shape saved as `bytes`, read by a kernel session of its own.
fn solids(bytes: &Arc<[u8]>) -> Vec<SolidInfo> {
    let pool = ThreadPool::start(ThreadCount::new(1)).expect("a pool");
    let kernels = OcctFactory::start(&pool.budget(), &DiagnosticSink::silent()).expect("the kernel starts");
    let mut kernel = kernels.session(KernelSettings {
        quality: GeomQuality::Normal,
        threads: pool.budget(),
        diagnostics: DiagnosticSink::silent(),
        scratch: Path::new(env!("CARGO_TARGET_TMPDIR")).join("copies-scratch"),
    });
    let body = BodyKey::from_bits(1);
    let blobs = BodyBlobs { blobs: vec![BodyBlob { body, shape: ShapeBytes::new(bytes.to_vec()) }] };
    kernel.load_bodies(&blobs).expect("the copy read");
    match kernel.ask(&Question::Solids { body }) {
        Ok(Answer::Solids(solids)) => solids,
        other => panic!("the solids of the copy: {other:?}"),
    }
}

#[test]
fn the_plate_of_a_sketch_is_copied_with_its_openings_cut_and_no_body_made() {
    let mut bench = Bench::new("copies-plate");
    let sketch = sheet_drawn(&mut bench);
    let pi = std::f64::consts::PI;
    for thickness in [0.5, 3.0, 18.0] {
        let copies = bench.session.read().copy_shapes(&[plate_of(sketch, thickness)]).expect("the plate copied");
        let held = solids(&copies[0].bytes);
        assert_eq!(held.len(), 2, "{thickness} mm: the plate and the island in its opening");
        let volume: f64 = held.iter().map(|solid| solid.volume.mm3).sum();
        let area = 100.0 * 60.0 - pi * 100.0 + pi * 25.0;
        assert!((volume - area * thickness).abs() < 1e-6 * area, "{thickness} mm: {volume} mm^3");
        for solid in held {
            let z = solid.centre.z;
            assert!((z + thickness / 2.0).abs() < 1e-6, "{thickness} mm: not down from the sketch, middle {z}");
        }
    }
    assert!(bodies(&bench, Sheetness::Solid).is_empty(), "the plate stands in the document as a body");
}

#[test]
fn the_plate_of_a_sketch_keeps_its_bytes_whatever_else_changes_and_gives_others_when_it_does() {
    let mut bench = Bench::new("copies-plate-kept");
    let sketch = sheet_drawn(&mut bench);
    let copied = |bench: &Bench| bench.session.read().copy_shapes(&[plate_of(sketch, 3.0)]).expect("copied");
    let first = copied(&bench);
    assert_eq!(first, copied(&bench), "copied twice it gave other bytes");
    let _block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    bench.settle();
    assert_eq!(first, copied(&bench), "a block built beside changed the bytes of the plate");
    bench.circle(sketch, Circle { centre: Point2 { x: 35.0, y: 0.0 }, radius: 3.0 });
    bench.settle();
    assert_ne!(first, copied(&bench), "a hole more left the bytes as they were");
}

#[test]
fn a_sketch_that_closes_nothing_cuts_no_plate() {
    let mut bench = Bench::new("copies-plate-refused");
    let sketch = bench.sketch();
    let refused = bench.session.read().copy_shapes(&[plate_of(sketch, 3.0)]);
    assert!(matches!(refused, Err(CopyRefused::NoPlate(_))), "an empty sketch gave a plate: {refused:?}");
}
