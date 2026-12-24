//! THE COPIES OF BODIES: an exact body is copied as the kernel saves it, the same bytes asked twice; a document saved
//! and opened again copies the body it opened from its file, the same bytes; a mesh is copied by its triangles and
//! drawn from them; a body not built has no shape and is refused in words. The plate a sketch cuts is copied with no
//! body of it in the document: as thick as asked under the plane of the sketch, its openings cut and an island in an
//! opening standing; the same bytes whatever else of the document changes; a sketch that closes nothing refused.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use qymcad_doc::{BodyRef, BodySlot, Id, Picked, PlaceHint, SketchRec};
use qymcad_kernel_port::{
    Answer, BodyBlob, BodyBlobs, BodyKey, DiagnosticSink, Drawn, Fineness, GeomQuality, KernelFactory, KernelSettings,
    Question, ShapeBytes, SolidInfo, SurfaceKind,
};
use qymcad_math::work::{WorkKind, counted};
use qymcad_math::{Length, Point2, Point3, Unit3, Vec2, Vec3};
use qymcad_mesh::Triangle3;
use qymcad_occt::OcctFactory;
use qymcad_ops::{BodyDrawn, DerivedFacts, HoleEnd, HolesAsk, PlateAsk, ShapeCopy, ShapeDrawn, ShapeOf, holes_along};
use qymcad_rebuild::{NameOn, ShapeNames, Sheetness, name_on};
use qymcad_session::{CopyRefused, FileOutcome, FileRequest, ImportFrom, NewKind};
use qymcad_threads::{ThreadCount, ThreadPool};

use crate::bench::{Bench, Circle, Jobs, Rect};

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
    assert!(first.iter().all(|copy| !copy.file.bytes().is_empty()), "a copy holds no bytes");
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
    let side = copied(&mut bench, ShapeOf::Body(mesh)).file;
    for fineness in [Fineness::View, Fineness::Within(Length::mm(0.01))] {
        let ask = |bench: &Bench| bench.session.read().facts().drawn_shape(&side, fineness);
        let _asked = ask(&bench);
        bench.settle();
        let ShapeDrawn::Drawn(drawn) = ask(&bench) else { panic!("the copy of a mesh is not drawn") };
        let _asked = bench.session.read().facts().body_drawn(mesh);
        bench.settle();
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

/// The copy of the shape `of`, asked again while a job writes it.
fn copied(bench: &mut Bench, of: ShapeOf) -> ShapeCopy {
    for _ in 0..3 {
        if let Ok(mut copies) = bench.session.read().copy_shapes(&[of]) {
            return copies.remove(0);
        }
        bench.settle();
    }
    let answer = bench.session.read().copy_shapes(&[of]);
    panic!("the shape is not copied: {answer:?}")
}

/// The copy of the mesh of `triangles`, brought in as an STL file, as the view draws it.
fn mesh_copy_drawn(folder: &str, triangles: &[Triangle3]) -> Arc<Drawn> {
    let mut bench = Bench::new(folder);
    let stl = crate::import::stl_of(&bench.folder(), "mesh.stl", triangles);
    crate::import_sources::land(&mut bench, ImportFrom::File(stl));
    let mesh = *bodies(&bench, Sheetness::Mesh).first().expect("GUARD: the STL file is a mesh body");
    let side = copied(&mut bench, ShapeOf::Body(mesh)).file;
    let ask = |bench: &Bench| bench.session.read().facts().drawn_shape(&side, Fineness::View);
    let _asked = ask(&bench);
    bench.settle();
    let ShapeDrawn::Drawn(drawn) = ask(&bench) else { panic!("the copy of the mesh is not drawn") };
    drawn
}

#[test]
fn the_copy_of_a_mesh_of_a_part_has_the_faces_and_the_hole_of_the_part() {
    let triangles: Vec<Triangle3> = crate::pocketed::block().into_iter().flat_map(|face| face.triangles).collect();
    let drawn = mesh_copy_drawn("copies-mesh-part", &triangles);
    let of_kind = |kind: SurfaceKind| drawn.faces.surfaces().values().filter(|one| **one == kind).count();
    assert_eq!(drawn.built.faces().len(), 12, "the faces of the block");
    assert_eq!(of_kind(SurfaceKind::Plane), 11);
    assert_eq!(of_kind(SurfaceKind::Cylinder), 1);
    // the wall of the hole is laid in 48 chords: a chord stands off its circle by R (1 - cos(pi / 48))
    let chord = crate::pocketed::RADIUS * (1.0 - (std::f64::consts::PI / 48.0).cos());
    assert!((drawn.rounded.mm - chord).abs() < 1e-5, "{} against {chord}", drawn.rounded.mm);
    let body = BodyDrawn { built: &drawn.built, lines: &drawn.lines };
    for down in [Unit3::Z.reversed(), Unit3::Z] {
        let found = holes_along(HolesAsk { body, kinds: &drawn.faces, down });
        let [hole] = &found.holes[..] else { panic!("one hole along {down:?}, found {found:?}") };
        assert!((hole.diameter.mm - 2.0 * crate::pocketed::RADIUS).abs() < 1e-4, "{hole:?}");
        assert!((hole.depth.mm - crate::pocketed::HEIGHT).abs() < 1e-4, "{hole:?}");
        assert_eq!(hole.end, HoleEnd::Through);
    }
}

/// A rough relief of 160 x 160 cells of 0.625 mm: every corner is moved up by a number of its own, up to 0.4 mm.
fn relief() -> Vec<Triangle3> {
    let height = |i: u32, j: u32| {
        let mut seed = u64::from(i * 1000 + j + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        seed = (seed ^ (seed >> 31)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        f64::from(u32::try_from(seed >> 54).expect("ten bits")) / 1024.0 * 0.4
    };
    let at = |i: u32, j: u32| {
        let (x, y) = (f64::from(i) * 0.625, f64::from(j) * 0.625);
        Point3 { x, y, z: 3.0 * (x * 0.31).sin() * (y * 0.17).cos() + height(i, j) }
    };
    let cells = (0..160).flat_map(|i| (0..160).map(move |j| (i, j)));
    cells
        .flat_map(|(i, j)| {
            let near = at(i, j);
            let far = at(i + 1, j + 1);
            [Triangle3 { corners: [near, at(i + 1, j), far] }, Triangle3 { corners: [near, far, at(i, j + 1)] }]
        })
        .collect()
}

#[test]
fn the_copy_of_a_relief_is_one_face_of_no_kind() {
    let triangles = relief();
    let drawn = mesh_copy_drawn("copies-mesh-relief", &triangles);
    assert_eq!(drawn.built.mesh().triangles().len(), triangles.len(), "a triangle of the relief is lost");
    assert_eq!(drawn.built.faces().len(), 1, "a relief has no faces to pick");
    assert!(drawn.faces.surfaces().is_empty(), "{:?}", drawn.faces);
}

/// A flat sheet of `side` x `side` squares of 1 mm, two triangles a square.
fn sheet_of(side: u32) -> Vec<Triangle3> {
    let at = |i: u32, j: u32| Point3 { x: f64::from(i), y: f64::from(j), z: 0.0 };
    let square = |i: u32, j: u32| {
        let [a, b, c, d] = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
        [Triangle3 { corners: [a, b, c] }, Triangle3 { corners: [a, c, d] }]
    };
    (0..side).flat_map(|j| (0..side).flat_map(move |i| square(i, j))).collect()
}

/// THE COPIES `landed` ARE LET GO BY THE SESSION once nobody asks for them, every one: they are held once less than
/// while they were asked. The bytes of an exact body stay with the body, as the kernel remembers them on its shape.
fn assert_let_go(bench: &mut Bench, landed: &[ShapeCopy]) {
    let holders = || landed.iter().map(|copy| Arc::strong_count(copy.file.bytes())).collect::<Vec<_>>();
    let asked = holders();
    let now = Instant::now();
    for seconds in [0, 20, 40] {
        let _tick = bench.session.tick(now + Duration::from_secs(seconds));
    }
    let kept = asked.iter().zip(holders()).filter(|(before, after)| *after >= **before).count();
    assert_eq!(kept, 0, "{kept} copies of {} are held with nobody asking for them", landed.len());
}

/// A HEAVY MESH IS WRITTEN BY A JOB: the first asking writes nothing and says it waits, and once the job landed the
/// copy is given, the same at every asking. Reported behaviour: bringing in a relief of a million triangles held the
/// window.
#[test]
fn a_heavy_mesh_is_copied_by_a_job_and_the_asking_writes_nothing() {
    let mut bench = Bench::new("copies-heavy-mesh");
    let stl = crate::import::stl_of(&bench.folder(), "sheet.stl", &sheet_of(102));
    crate::import_sources::land(&mut bench, ImportFrom::File(stl));
    let mesh = *bodies(&bench, Sheetness::Mesh).first().expect("GUARD: the sheet is a mesh body");
    let asked = [ShapeOf::Body(mesh)];
    let first = counted(|| bench.session.read().copy_shapes(&asked));
    assert_eq!(first.answer, Err(CopyRefused::Waiting), "the copy is not left to a job");
    assert_eq!(first.work.of(WorkKind::ShapeSaved), 0, "the asking wrote the mesh");
    bench.settle();
    let landed = counted(|| bench.session.read().copy_shapes(&asked));
    assert_eq!(landed.work.of(WorkKind::ShapeSaved), 0, "the copy landed was written again");
    let landed = landed.answer.expect("the copy landed");
    assert!(landed[0].file.bytes().starts_with(b"ply\n"), "the copy is no mesh file");
    assert_eq!(bench.session.read().copy_shapes(&asked).as_ref(), Ok(&landed), "asked again it is another copy");
    assert_let_go(&mut bench, &landed);
}

/// EXACT BODIES OF MANY FACES ARE COPIED BY A JOB, all by one, and the asking saves nothing: at the first asking the
/// copies wait, once landed they are the bytes the kernel saves of each body, in the order asked, and an asking of them
/// again saves nothing either; a few of the same bodies are copied at once, the same bytes. Reported behaviour: bringing
/// the bodies of an engine into the machining stopped the window.
#[test]
fn exact_bodies_of_many_faces_are_copied_by_one_job_and_the_asking_saves_nothing() {
    let mut bench = Bench::with_jobs("copies-exact-heavy", Jobs::OnWorkers);
    let step = crate::import_grows_with_its_file::solids(&bench.folder(), 170);
    crate::import_sources::land(&mut bench, ImportFrom::File(step));
    let exact = bodies(&bench, Sheetness::Solid);
    assert_eq!(exact.len(), 170, "GUARD: every block is an exact body");
    let asked = of_bodies(&exact);
    let first = counted(|| bench.session.read().copy_shapes(&asked));
    assert_eq!(first.answer, Err(CopyRefused::Waiting), "the copies are not left to a job");
    assert_eq!(first.work.of(WorkKind::ShapeSaved), 0, "the asking saved shapes");
    let written = crate::bench::work_of(|| bench.settle());
    assert_eq!(written.of(WorkKind::Derived), 1, "one job writes them all");
    let landed = counted(|| bench.session.read().copy_shapes(&asked));
    assert_eq!(landed.work.of(WorkKind::ShapeSaved), 0, "the copies landed were saved again");
    let landed = landed.answer.expect("the copies landed");
    assert_eq!(landed.iter().map(|copy| copy.of).collect::<Vec<_>>(), asked, "in the order asked");
    let few = bench.session.read().copy_shapes(&asked[..3]).expect("few faces are copied at once");
    assert_eq!(few[..], landed[..3], "a body copied by the job is another copy");
    drop(few);
    assert_let_go(&mut bench, &landed);
}

/// TWO HEAVY RUNS OF BODIES ARE COPIED EACH BY ITS JOB AND BOTH KEPT: asked for in turn, neither lets go of the copies of
/// the other, and once both landed both are given with no job more.
#[test]
fn two_heavy_runs_of_exact_bodies_do_not_let_go_of_each_others_copies() {
    let mut bench = Bench::with_jobs("copies-exact-two-runs", Jobs::OnWorkers);
    let step = crate::import_grows_with_its_file::solids(&bench.folder(), 170);
    crate::import_sources::land(&mut bench, ImportFrom::File(step));
    let one = of_bodies(&bodies(&bench, Sheetness::Solid));
    let other: Vec<ShapeOf> = one.iter().rev().copied().collect();
    for asked in [&one, &other] {
        assert_eq!(bench.session.read().copy_shapes(asked), Err(CopyRefused::Waiting), "GUARD: a job writes them");
    }
    let written = crate::bench::work_of(|| bench.settle());
    assert_eq!(written.of(WorkKind::Derived), 2, "a job a run");
    for asked in [&one, &other] {
        let copies = bench.session.read().copy_shapes(asked);
        assert_eq!(copies.map(|copies| copies.len()), Ok(asked.len()), "the copies of one run let go of the other's");
    }
}

/// A HEAVY MESH WHOSE WRITING ENDED WITH NOTHING - the threads it waited for ended - is said not written, the asking
/// writing nothing itself; asked again, another job writes it, and the copy is given.
#[test]
fn a_heavy_mesh_whose_writing_ended_with_nothing_is_said_and_written_by_a_job_when_asked_again() {
    let mut bench = Bench::with_jobs("copies-heavy-lost", Jobs::OnWorkers);
    let stl = crate::import::stl_of(&bench.folder(), "sheet.stl", &sheet_of(102));
    crate::import_sources::land(&mut bench, ImportFrom::File(stl));
    bench.settle();
    let mesh = *bodies(&bench, Sheetness::Mesh).first().expect("GUARD: the sheet is a mesh body");
    let asked = [ShapeOf::Body(mesh)];
    let held = bench.hold_workers();
    assert_eq!(bench.session.read().copy_shapes(&asked), Err(CopyRefused::Waiting), "GUARD: a job writes it");
    let _started = bench.session.tick(Instant::now());
    bench.pool_ended(held);
    let lost = counted(|| bench.session.read().copy_shapes(&asked));
    assert_eq!(lost.answer, Err(CopyRefused::NotWritten { body: mesh }), "the loss is not said");
    assert_eq!(lost.work.of(WorkKind::ShapeSaved), 0, "the asking wrote the mesh itself");
    assert_eq!(bench.session.read().copy_shapes(&asked), Err(CopyRefused::Waiting), "it is not written anew");
    bench.settle();
    assert!(bench.session.read().copy_shapes(&asked).is_ok(), "asked again it is not given");
}

/// A COPY OF A MESH WHOSE DRAWING ENDED WITH NOTHING is waited for no more - a part is brought in without it - and is
/// drawn anew when asked again.
#[test]
fn a_copy_whose_drawing_ended_with_nothing_is_not_waited_for_and_is_drawn_anew_when_asked_again() {
    let mut bench = Bench::with_jobs("copies-drawing-lost", Jobs::OnWorkers);
    let stl = crate::import::block_stl(&bench.folder());
    crate::import_sources::land(&mut bench, ImportFrom::File(stl));
    bench.settle();
    let mesh = *bodies(&bench, Sheetness::Mesh).first().expect("GUARD: the block is a mesh body");
    // its copy is written first, and drawn once asked again
    let _writing = bench.session.read().facts().body_drawn(mesh);
    bench.settle();
    let held = bench.hold_workers();
    assert_eq!(bench.session.read().copies_drawn(&[mesh]), Err(CopyRefused::Waiting), "GUARD: a job draws it");
    let _started = bench.session.tick(Instant::now());
    bench.pool_ended(held);
    assert_eq!(bench.session.read().copies_drawn(&[mesh]), Ok(()), "a drawing lost is waited for");
    assert_eq!(bench.session.read().copies_drawn(&[mesh]), Err(CopyRefused::Waiting), "it is not drawn anew");
    bench.settle();
    let drawn = bench.session.read().facts().body_drawn(mesh);
    assert!(matches!(drawn, ShapeDrawn::Drawn(_)), "asked again it is not drawn");
}

/// The block with its hole filled: the wall of the hole gone, and each side of its two rims joined to the middle of it,
/// facing up at the top and down at the bottom.
fn without_the_hole() -> Vec<crate::pocketed::CutFace> {
    let mut faces = crate::pocketed::block();
    let hole = faces.pop().expect("the wall of the hole");
    let crate::pocketed::Wall::Round(axis) = hole.wall else { panic!("GUARD: the last face is no hole") };
    for (place, height) in [(0, crate::pocketed::HEIGHT), (1, 0.0)] {
        let middle = Point3 { z: height, ..axis.origin };
        let sides = hole.triangles.iter().filter_map(|one| {
            let mut rim = one.corners.into_iter().filter(|at| (at.z - height).abs() < 1e-9);
            // a triangle of the wall has a side on one rim and a corner on the other
            rim.next().zip(rim.next())
        });
        let filled = sides.map(|(from, to)| {
            let up = (from - middle).cross(to - middle).z > 0.0;
            Triangle3 { corners: if up == (place == 0) { [middle, from, to] } else { [middle, to, from] } }
        });
        let filled: Vec<Triangle3> = filled.collect();
        faces[place].triangles.extend(filled);
    }
    faces
}

/// OF A MESH WITH ONE HOLE LESS every face but the wall of the hole is found again by where a cut kept it: the names of
/// the two copies are others, for their triangles are joined another way.
#[test]
fn of_a_mesh_without_its_hole_every_face_but_the_wall_of_the_hole_is_found_again() {
    let laid = |faces: Vec<crate::pocketed::CutFace>| -> Vec<Triangle3> {
        faces.into_iter().flat_map(|face| face.triangles).collect()
    };
    let was = mesh_copy_drawn("copies-hole-was", &laid(crate::pocketed::block()));
    let now = mesh_copy_drawn("copies-hole-gone", &laid(without_the_hole()));
    let names = qymcad_doc::NameTable::default();
    let shape = ShapeNames { built: &now.built, lines: &now.lines, kinds: &now.faces, names: &names };
    let mesh = was.built.mesh();
    let mut faults = Vec::new();
    for face in was.built.faces() {
        // the place a cut keeps: a point of a flat face facing its way, the middle of the axis of a hole
        let round = was.faces.axes().contains_key(&face.name);
        let of_a_triangle = || mesh.placed(face.face.triangles()[0]).expect("a triangle").centroid();
        let at = if round { face.face.centroid() } else { of_a_triangle() };
        let seen = Some(PlaceHint { at, way: face.face.normal() });
        let found = name_on(Picked { name: face.name, seen }, shape);
        if (found == NameOn::Lost) != round {
            faults.push(format!("{:?} at {at:?}, the wall of the hole {round}: {found:?}", face.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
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
        let held = solids(copies[0].file.bytes());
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
