//! A document saved by the program opens from the derived data its file keeps: its bodies come back without a
//! rebuild, the same bodies, and the read of that data costs a time in proportion to its size.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use qymcad_session::{FileOutcome, FileRequest, NewKind};

use crate::bench::Bench;

/// The longest the reopening of a shipped example may take, held in the tier of time of a release build
/// ([`qymcad_math::work::measures_time`]): the reading of the cache is done by the text reader and is not counted. A
/// read that skipped its way through the cache once per number took 400 s on the cooler's 1.9 MB in a build for
/// speed, against 175 ms read once.
const REOPEN: Duration = Duration::from_secs(10);

/// Every body derived now as text, by its key: its mesh, faces and edges, its edges as drawn and its vertices, every
/// number in the shortest form that reads back as the same number.
fn bodies(bench: &Bench) -> Vec<String> {
    let read = bench.session.read();
    read.derived()
        .bodies()
        .iter()
        .map(|(key, body)| format!("{key:?} {:?} {:?} {:?}", body.built, body.lines, body.vertices))
        .collect()
}

/// The examples the released program shipped: files of the schema before, which keep no cache the rebuild reads.
pub(crate) fn examples() -> Vec<PathBuf> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../qymcad-compat/tests/fixtures");
    let mut files: Vec<PathBuf> = fs::read_dir(&folder)
        .expect("the fixtures of the compat crate")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "qcad"))
        .collect();
    files.sort();
    files
}

/// Every shipped example opened, rebuilt, saved and opened again: the second opening reads its bodies from the file,
/// runs no rebuild, shows the same bodies to the last bit of every number, and, in the tier of time, takes no more than
/// [`REOPEN`].
#[test]
fn every_saved_example_opens_from_its_cache_with_the_same_bodies_in_a_time_of_its_size() {
    let mut wrong = Vec::new();
    for example in examples() {
        let label = example.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let mut bench = Bench::new(&format!("cache-{label}"));
        bench.opened_copy(&example, &format!("{label}.qcad"));
        let built = bodies(&bench);
        let saved = bench.folder().join(format!("{label}-saved.qcad"));
        assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)), "{label}");
        bench.settle();
        assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done, "{label}");
        bench.settle();
        let began = Instant::now();
        assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)), "{label}");
        bench.settle();
        let took = began.elapsed();
        let read = bench.session.read();
        if read.derived().report().spent != Duration::ZERO {
            wrong.push(format!("{label}: a rebuild ran on opening: {:?}", read.derived().report()));
        }
        if bodies(&bench) != built {
            wrong.push(format!("{label}: the bodies differ from those saved"));
        }
        if qymcad_math::work::measures_time() && took > REOPEN {
            wrong.push(format!("{label}: the reopening took {took:?}, more than {REOPEN:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A PART STANDING MANY TIMES IS KEPT ONCE: a block and its five clones saved and opened again show the same bodies
/// with no rebuild; the six draw one mesh, the file holds one run of bytes for the shape of all six, and each has its
/// exact shape in the kernel after the opening. Reported behaviour: an engine of 1295 bodies saved into 479 MB in over
/// a minute, every place of a part written whole.
#[test]
fn a_part_and_its_clones_are_kept_once_and_open_as_they_were() {
    use qymcad_ops::{AssemblyOp, CloneComponent, OpRequest};
    let mut bench = Bench::new("cache-clones");
    let source = bench.part();
    let _block = bench.block(qymcad_math::Vec3 { x: 20.0, y: 10.0, z: 5.0 });
    let root = bench.root();
    bench.in_root();
    for _ in 0..5 {
        let _clone = bench.run(&OpRequest::Assembly(AssemblyOp::Clone(CloneComponent { source, into: root })));
    }
    bench.settle();
    let built = bodies(&bench);
    let mut opened = bench.reopened("clones.qcad");
    let bytes = fs::read(bench.folder().join("clones.qcad")).expect("the file saved");
    let read = qymcad_io::read_bundle(&bytes, &qymcad_io::ReadLimits::STANDARD).expect("the file reads");
    let blobs = read.cache.expect("the file carries its cache").blobs.blobs;
    let apart: std::collections::HashSet<*const u8> = blobs.iter().map(|b| b.shape.bytes().as_ptr()).collect();
    assert_eq!((blobs.len(), apart.len()), (6, 1), "the bodies kept and the runs of bytes they stand in");
    assert_eq!(opened.session.read().derived().report().spent, Duration::ZERO, "a rebuild ran on opening");
    assert_eq!(bodies(&opened), built, "the bodies differ from those saved");
    let keys: Vec<_> = opened.derived().bodies().keys().copied().collect();
    let drawn: std::collections::HashSet<_> =
        opened.derived().bodies().values().map(|body| body.built.mesh().triangles().as_ptr()).collect();
    assert_eq!(drawn.len(), 1, "the meshes the six are drawn by");
    for key in keys {
        let volume = opened.exact_volume(key);
        assert!((volume - 1000.0).abs() < 1e-6, "{key:?} holds {volume} mm^3 in the kernel");
    }
}

/// A BODY BROUGHT IN AS IT CAME OPENS FROM ITS CACHE WITHOUT A RUN: a block written to STEP with a face taken out of
/// its shell (`tests/data/open-block.step`) brought in - its node notes it kept as it came; saved, a new document,
/// the file opened again - no rebuild runs, and the node still notes the body kept as it came. Reported behaviour: the
/// body was laid anew through the door at every open.
#[test]
fn a_body_brought_in_as_it_came_opens_from_its_cache_without_a_run() {
    use qymcad_kernel_port::LandingNote;
    use qymcad_rebuild::{KeptNote, NodeNote};
    let mut bench = Bench::new("cache-kept-as-it-came");
    let step = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/open-block.step");
    let file = bench.folder().join("open-block.step");
    fs::copy(&step, &file).expect("the STEP copied");
    crate::import_sources::land(&mut bench, qymcad_session::ImportFrom::File(file));
    let kept = |bench: &Bench, wanted: &dyn Fn(&NodeNote) -> bool| {
        let read = bench.session.read();
        read.doc()
            .timeline()
            .in_order()
            .any(|node| read.derived().node(node.id).is_some_and(|derived| derived.notes.iter().any(wanted)))
    };
    let landed = |note: &NodeNote| matches!(note, NodeNote::Landing(LandingNote::KeptAsItCame { .. }));
    assert!(kept(&bench, &landed), "GUARD: the body brought in is kept as it came");
    let saved = bench.folder().join("kept-saved.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(saved.clone())), FileOutcome::Started(_)));
    bench.settle();
    assert_eq!(bench.session.file(FileRequest::New(NewKind::Part)), FileOutcome::Done);
    bench.settle();
    assert!(matches!(bench.session.file(FileRequest::Open(saved)), FileOutcome::Started(_)));
    bench.settle();
    let spent = bench.session.read().derived().report().spent;
    let warned = |note: &NodeNote| matches!(note, NodeNote::Kept(KeptNote::KeptAsItCame));
    let still = kept(&bench, &warned);
    assert!(spent == Duration::ZERO && still, "on opening a run spent {spent:?}; the warning kept {still}");
}

/// A ROUNDING RUN OUT TO NOTHING OPENS FROM ITS CACHE SAYING SO: a cone of R10 and 20 high cut in half through its
/// axis, the generatrix on the cut that runs into the apex rounded R1, the edges picked only - its node notes the
/// rounding run out into the apex; saved and opened again, no rebuild runs and the node still notes it run out over
/// the same share.
#[test]
fn a_rounding_run_out_to_nothing_opens_from_its_cache_saying_so() {
    use qymcad_doc::{
        Combine, EdgeReach, FeatureKind, FilletBy, FilletCorner, FilletFeature, PrimitiveFeature, PrimitiveShape,
        Target, TopoRef, Value,
    };
    use qymcad_kernel_port::{EdgeLine, LandingNote};
    use qymcad_math::{Placement, Point3, Vec3};
    use qymcad_rebuild::NodeNote;
    let mut bench = Bench::new("cache-ran-out");
    bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cone {
            radius: Value::literal(10.0),
            top_radius: Value::literal(0.0),
            height: Value::literal(20.0),
        },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    }));
    bench.settle();
    let half = bench.box_primitive(crate::bench::Block {
        size: Vec3 { x: 30.0, y: 15.0, z: 30.0 },
        at: Vec3 { x: 0.0, y: -7.5, z: -5.0 },
        combine: Combine::Cut(Target::PartBody),
    });
    bench.settle();
    // the generatrix on the cut at +X, from (10, 0, 0) to the apex (0, 0, 20), the box centred on its shift in X and
    // Y, standing on it in Z
    let base = Point3 { x: 10.0, y: 0.0, z: 0.0 };
    let apex = Point3 { x: 0.0, y: 0.0, z: 20.0 };
    let through = |line: &&EdgeLine, at: Point3| line.points.iter().any(|p| p.distance(at) < 0.05);
    let edge = bench
        .body(half)
        .lines
        .iter()
        .find(|line| through(line, base) && through(line, apex))
        .map(|line| line.name)
        .expect("the generatrix on the cut");
    let rounding = bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(half),
        edges: TopoRef::picks(vec![bench.pick(half, edge)]),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: EdgeReach::PickedOnly,
        corner: FilletCorner::Ball,
        by: FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    }));
    bench.settle();
    let shares = |bench: &Bench| -> Vec<f64> {
        bench.derived().node(rounding).map_or_else(Vec::new, |derived| {
            derived
                .notes
                .iter()
                .filter_map(|note| {
                    if let NodeNote::Landing(LandingNote::RanOut { over }) = note { Some(over.share) } else { None }
                })
                .collect()
        })
    };
    let built = shares(&bench);
    assert!(
        !built.is_empty(),
        "GUARD: the generatrix of the half cone rounded R1 runs out: {:?}",
        bench.state(rounding)
    );
    let opened = bench.reopened("cache-ran-out.qcad");
    let spent = opened.session.read().derived().report().spent;
    let kept = shares(&opened);
    assert!(
        spent == Duration::ZERO && kept == built,
        "on opening a run spent {spent:?}; run out over {kept:?}, not {built:?}"
    );
}

/// The triangles the cylinder of `node` is drawn in.
fn cylinder_triangles(bench: &Bench, node: qymcad_doc::Id<qymcad_doc::Node>) -> usize {
    bench.body(node).built.mesh().triangles().len()
}

/// A FILE SAVED AT ANOTHER MESH DENSITY OPENS DRAWN AT THE PROGRAM'S OWN: a cylinder of radius 10 drawn at the draft
/// density and saved; the file opened by a program at the normal density draws the cylinder in the triangles a
/// cylinder built at the normal density holds, not in the draft ones the file's derived data kept. Reported
/// behaviour: the bodies stayed angular whatever precision was chosen.
#[test]
fn a_file_saved_at_another_mesh_density_opens_drawn_at_the_programs_own() {
    let rod = qymcad_doc::FeatureKind::Primitive(qymcad_doc::PrimitiveFeature {
        shape: qymcad_doc::PrimitiveShape::Cylinder {
            radius: qymcad_doc::Value::literal(10.0),
            height: qymcad_doc::Value::literal(20.0),
        },
        placement: qymcad_math::Placement::IDENTITY,
        combine: qymcad_doc::Combine::NewBody,
    });
    let mut normal = Bench::new("density-normal");
    let built = normal.feature(rod.clone());
    normal.settle();
    let wanted = cylinder_triangles(&normal, built);
    let mut draft = Bench::new("density-draft");
    let general = qymcad_settings::GeneralSettings {
        mesh_density: qymcad_settings::MeshDensity::Draft,
        ..draft.session.read().general().clone()
    };
    draft.session.settings_changed(general);
    let saved = draft.feature(rod);
    draft.settle();
    let coarse = cylinder_triangles(&draft, saved);
    let opened = draft.reopened("density-draft.qcad");
    let shown = cylinder_triangles(&opened, saved);
    assert!(coarse < wanted, "GUARD: the draft density lays fewer triangles: {coarse} against {wanted}");
    assert_eq!(shown, wanted, "the file saved at the draft density opened in {shown} triangles, {coarse} at the draft");
}
