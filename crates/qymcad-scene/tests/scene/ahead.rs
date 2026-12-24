//! THE HEAVY BLOCKS OF THE BODIES OF A DOCUMENT ARE LAID AHEAD OF THE FRAME: while a job lays them the scene before
//! stands, or the bodies are left out where there is none; the frame that takes them places no triangle and writes no
//! vertex of the card, and the scene is the one it would have laid.

use std::fmt::Write as _;
use std::path::PathBuf;

use qymcad_doc::{BodyRef, FeatureKind, MoveBy, MoveFeature, MoveKeeps, Value, XyzValues};
use qymcad_io::FileUnit;
use qymcad_math::Vec3;
use qymcad_math::work::{WorkKind, counted};
use qymcad_scene::{AheadWay, BlockAsk, BlockCache, BufferLimits, LeftOut, SceneCache, SceneItem, gpu_blocks};
use qymcad_session::{FileOutcome, ImportFrom, PendingAnswer};
use qymcad_settings::FaceShading;

use crate::kit::{Bench, ViewAsk, import_of};

/// How many squares a side the relief of the check has: 105 800 triangles.
const SIDE: u32 = 230;

/// A relief of [`SIDE`] x [`SIDE`] squares of a millimetre as an STL in the folder of `bench`.
fn relief(bench: &Bench) -> PathBuf {
    let mut triangles = Vec::new();
    for x in 0..SIDE {
        for y in 0..SIDE {
            triangles.push([[x, y], [x + 1, y], [x + 1, y + 1]]);
            triangles.push([[x, y], [x + 1, y + 1], [x, y + 1]]);
        }
    }
    let mut file = String::from("solid relief\n");
    for triangle in triangles {
        file.push_str("facet normal 0 0 0\nouter loop\n");
        for [x, y] in triangle {
            let (x, y) = (f64::from(x), f64::from(y));
            writeln!(file, "vertex {x} {y} {}", (x * 0.7).sin() + (y * 0.4).cos()).expect("a line of the file");
        }
        file.push_str("endloop\nendfacet\n");
    }
    let path = bench.folder().join("relief.stl");
    std::fs::write(&path, file).expect("the file written");
    path
}

/// How the blocks are laid ahead: for the smooth shading of the view, on this thread.
fn way() -> AheadWay {
    AheadWay { shading: FaceShading::Smooth, threads: None }
}

/// A card of the common limit, shading as [`way`] lays.
fn card_ask() -> BlockAsk {
    BlockAsk { limits: BufferLimits { max_buffer_bytes: 1 << 28 }, shading: FaceShading::Smooth }
}

/// A document of the relief brought in.
fn of_a_relief(name: &str) -> Bench {
    let mut bench = Bench::new(name);
    let file = relief(&bench);
    let started = bench.session.file(import_of(ImportFrom::File(file)));
    assert!(matches!(started, FileOutcome::Started(_)), "GUARD: {started:?}");
    bench.settle();
    let _landed = bench.session.answer(PendingAnswer::Unit(FileUnit::Millimetre));
    bench.settle();
    bench
}

#[test]
fn a_heavy_body_is_left_out_until_its_block_is_laid_and_the_frame_places_no_triangle() {
    let bench = of_a_relief("ahead-relief");
    let ask = ViewAsk::default();
    let whole = bench.scene(&ask, &mut SceneCache::default());
    assert_eq!(whole.items().len(), 1, "GUARD: the relief is shown");
    let mut cache = SceneCache::default();
    let ahead = bench.ahead(&ask, &cache).expect("a heavy body is laid by a job");
    cache.leave_out(Some(&ahead));
    let waiting = counted(|| bench.scene(&ask, &mut cache));
    assert_eq!(waiting.work.of(WorkKind::TrianglePlaced), 0, "the frame laid the block the job is laying");
    assert!(waiting.answer.items().is_empty(), "a body with no block is shown");
    assert!(waiting.answer.base_planes().is_empty(), "the planes of an empty document stand while bodies are laid");
    for ready in ahead.laid(&way(), &|| false).expect("nobody stops it") {
        cache.take(&ready);
    }
    cache.leave_out(None);
    assert_eq!(cache.leaves_out(), LeftOut::Nothing);
    let shown = counted(|| bench.scene(&ask, &mut cache));
    assert_eq!(shown.work.of(WorkKind::TrianglePlaced), 0, "the frame laid the block again");
    let triangles = |item: &SceneItem| item.own_triangles().to_vec();
    assert_eq!(triangles(&shown.answer.items()[0]), triangles(&whole.items()[0]), "the block laid ahead is another");
    assert!(bench.ahead(&ask, &cache).is_none(), "a block taken is asked again");
}

/// WHAT A FEATURE MADE OF A HEAVY BODY, and what its undo brings back, is laid by a job: the frames meanwhile lay
/// nothing and show the body as it was, so it does not vanish after every Enter; the frame after it shows the new one.
#[test]
fn a_heavy_body_changed_stands_as_it_was_until_the_job_has_laid_it() {
    let mut bench = of_a_relief("ahead-feature");
    let ask = ViewAsk::default();
    let mut cache = SceneCache::default();
    assert_eq!(bench.scene(&ask, &mut cache).items().len(), 1, "GUARD: the relief is shown");
    let source = bench.derived().bodies().keys().next().map(|key| BodyRef::from(*key)).expect("GUARD: the relief");
    let zero = || XyzValues { x: Value::literal(0.0), y: Value::literal(0.0), z: Value::literal(0.0) };
    let by = MoveBy { shift: XyzValues { x: Value::literal(5.0), ..zero() }, turn: zero() };
    let _node = bench.feature(FeatureKind::Move(MoveFeature { source, by, keeps: MoveKeeps::Moved }));
    laid_by_a_job(&bench, &mut cache, "moved");
    bench.undo_steps(1);
    laid_by_a_job(&bench, &mut cache, "taken back");
    // another document in its place shows nothing of the one before while its own bodies are laid
    let other = of_a_relief("ahead-feature-other");
    cache.of_document(1);
    let ahead = other.ahead(&ask, &cache).expect("the bodies of a document opened are laid by the frame");
    cache.leave_out(Some(&ahead));
    assert!(other.scene(&ask, &mut cache).items().is_empty(), "the bodies of the document before stay on the screen");
}

/// The frames of `bench` from the change of its heavy body to the one that shows it: the body before stands meanwhile,
/// and none of them places a triangle or writes a vertex.
fn laid_by_a_job(bench: &Bench, cache: &mut SceneCache, step: &str) {
    let ask = ViewAsk::default();
    let ahead = bench.ahead(&ask, cache).unwrap_or_else(|| panic!("{step}: the frame lays the body"));
    let before = bench.scene(&ask, &mut SceneCache::default()).items()[0].bounds();
    let mut card = BlockCache::default();
    cache.leave_out(Some(&ahead));
    let waiting = counted(|| bench.scene(&ask, cache));
    assert_eq!(waiting.answer.items().len(), 1, "{step}: the body vanished");
    assert_ne!(waiting.answer.items()[0].bounds(), before, "{step}: GUARD: the change is seen");
    assert_eq!(waiting.work.of(WorkKind::TrianglePlaced), 0, "{step}: the frame laid the block the job is laying");
    for ready in ahead.laid(&way(), &|| false).expect("nobody stops it") {
        cache.take(&ready);
    }
    cache.leave_out(None);
    let shown = counted(|| {
        let scene = bench.scene(&ask, cache);
        let _blocks = gpu_blocks(&scene, card_ask(), &mut card);
        scene
    });
    assert_eq!(shown.answer.items()[0].bounds(), before, "{step}: the body stays as it was");
    for kind in [WorkKind::TrianglePlaced, WorkKind::VertexWritten] {
        assert_eq!(shown.work.of(kind), 0, "{step}: the frame does {kind:?}");
    }
}

/// WHAT THE CARD TAKES OF A BLOCK LAID BY A JOB IS WHAT THE FRAME WOULD LAY, in either shading; a card of a small
/// buffer lays its own parts.
#[test]
fn the_card_takes_the_same_of_a_block_laid_ahead_as_of_one_laid_by_the_frame() {
    let bench = of_a_relief("ahead-card");
    let ask = ViewAsk::default();
    let by_frame = bench.scene(&ask, &mut SceneCache::default());
    let small = BufferLimits { max_buffer_bytes: 1 << 20 };
    for shading in [FaceShading::Smooth, FaceShading::Flat] {
        let mut cache = SceneCache::default();
        let ahead = bench.ahead(&ask, &cache).expect("GUARD: a heavy body");
        let way = AheadWay { shading, threads: None };
        ahead.laid(&way, &|| false).expect("nobody stops it").iter().for_each(|ready| cache.take(ready));
        let by_job = bench.scene(&ask, &mut cache);
        for limits in [card_ask().limits, small] {
            let laid = |scene| gpu_blocks(scene, BlockAsk { limits, shading }, &mut BlockCache::default()).pieces;
            assert_eq!(laid(&by_job), laid(&by_frame), "{shading:?}, {limits:?}");
        }
    }
}

#[test]
fn a_light_document_is_laid_by_its_frame() {
    let mut bench = Bench::new("ahead-light");
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    assert!(bench.ahead(&ViewAsk::default(), &SceneCache::default()).is_none());
}
