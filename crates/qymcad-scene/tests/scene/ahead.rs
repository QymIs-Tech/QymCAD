//! THE HEAVY BLOCKS OF THE BODIES OF A DOCUMENT ARE LAID AHEAD OF THE FRAME: while a job lays them the bodies are left
//! out of the scene, the frame that takes them places no triangle, and the scene is the one it would have laid.

use std::fmt::Write as _;
use std::path::PathBuf;

use qymcad_doc::{BodyRef, FeatureKind, MoveBy, MoveFeature, MoveKeeps, Value, XyzValues};
use qymcad_io::FileUnit;
use qymcad_math::Vec3;
use qymcad_math::work::{WorkKind, counted};
use qymcad_scene::{LeftOut, SceneCache, SceneItem};
use qymcad_session::{FileOutcome, ImportFrom, PendingAnswer};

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
    for ready in ahead.laid(None, &|| false).expect("nobody stops it") {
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

/// A FEATURE ON A HEAVY BODY, and its undo, are laid by the frame: the body it made comes in the place of the one it
/// was made on, and left out for a job it would vanish from the screen after every Enter.
#[test]
fn a_heavy_body_made_of_one_shown_does_not_vanish_after_the_feature_nor_after_its_undo() {
    let mut bench = of_a_relief("ahead-feature");
    let ask = ViewAsk::default();
    let mut cache = SceneCache::default();
    let shown = |bench: &Bench, cache: &mut SceneCache, step: &str| {
        assert!(bench.ahead(&ask, cache).is_none(), "{step}: the body is left out for a job");
        assert_eq!(bench.scene(&ask, cache).items().len(), 1, "{step}: one body is shown");
    };
    assert_eq!(bench.scene(&ask, &mut cache).items().len(), 1, "GUARD: the relief is shown");
    let source = bench.derived().bodies().keys().next().map(|key| BodyRef::from(*key)).expect("GUARD: the relief");
    let zero = || XyzValues { x: Value::literal(0.0), y: Value::literal(0.0), z: Value::literal(0.0) };
    let by = MoveBy { shift: XyzValues { x: Value::literal(5.0), ..zero() }, turn: zero() };
    let _node = bench.feature(FeatureKind::Move(MoveFeature { source, by, keeps: MoveKeeps::Moved }));
    shown(&bench, &mut cache, "moved");
    bench.undo_steps(1);
    shown(&bench, &mut cache, "taken back");
    // another document in its place has nothing on the screen to vanish
    let other = of_a_relief("ahead-feature-other");
    cache.forget_bodies();
    assert!(other.ahead(&ask, &cache).is_some(), "the bodies of a document opened are laid by the frame");
}

#[test]
fn a_light_document_is_laid_by_its_frame() {
    let mut bench = Bench::new("ahead-light");
    let _block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    assert!(bench.ahead(&ViewAsk::default(), &SceneCache::default()).is_none());
}
