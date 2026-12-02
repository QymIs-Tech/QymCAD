//! THE KERNEL KEEPS ITS TIME: in the tier of time of a release build, a whole rebuild of the released case example
//! keeps within 9.6 s and of the filter within 9.67 s; the roundings of three blocks rebuild within 150 ms; and a
//! rebuild on one worker takes at least 1.20 times as long as on every core but one for the case, 1.15 for the filter,
//! the work being shared out. Each measure is the fastest of three: noise only ever makes a run slower.
//! Below that tier, or in a debug build, each says so and passes over.

use std::time::Duration;

use qymcad_doc::{FeatureField, FeatureKind, FeatureValue, FilletFeature, TopoRef, Value, ValueInput, ValueKey};
use qymcad_math::{Placement, Vec3};
use qymcad_threads::ThreadCount;

use crate::bench::Bench;

/// How many times each cost is measured; the fastest is kept.
const TRIES: u32 = 3;

/// The fastest whole rebuild of the example `file` on `workers` workers.
fn whole_rebuild(file: &str, workers: ThreadCount) -> Duration {
    let mut bench = Bench::on(&format!("kernel-time-{file}-{}", workers.get()), workers);
    bench.example_opened(file);
    (0..TRIES)
        .map(|_| {
            bench.session.rebuild_everything();
            bench.settle();
            bench.derived().report().spent
        })
        .min()
        .unwrap_or(Duration::MAX)
}

/// An example and what its rebuild keeps within.
struct Kept {
    file: &'static str,
    within: Duration,
    shared: f64,
}

const EXAMPLES: [Kept; 2] = [
    Kept { file: "QymBoxPc-Case.qcad", within: Duration::from_millis(9600), shared: 1.20 },
    Kept { file: "Filter-v2.qcad", within: Duration::from_millis(9670), shared: 1.15 },
];

#[test]
fn a_whole_rebuild_of_each_example_keeps_its_time_and_shares_its_work() {
    if !qymcad_math::work::measures_time() {
        println!("PASSED OVER: the time of the kernel is measured in the tier of time of a release build");
        return;
    }
    let mut faults = Vec::new();
    for kept in &EXAMPLES {
        let many = whole_rebuild(kept.file, ThreadCount::all_but_one());
        let one = whole_rebuild(kept.file, ThreadCount::new(1));
        println!("{}: {many:?} on every core but one, {one:?} on one", kept.file);
        if many > kept.within {
            faults.push(format!("{}: a whole rebuild took {many:?}, past {:?}", kept.file, kept.within));
        }
        if one.as_secs_f64() < many.as_secs_f64() * kept.shared {
            faults.push(format!("{}: one worker {one:?} against {many:?}, not {} times", kept.file, kept.shared));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE ROUNDINGS OF THREE BLOCKS REBUILD WITHIN 150 MS: three parts, each a block 40 x 30 x 10 with its four upright
/// edges rounded R2; the radius of the three made 2.1 and back, the fastest of three rebuilds of the roundings keeps
/// within 150 ms.
#[test]
fn the_roundings_of_three_blocks_rebuild_within_their_time() {
    if !qymcad_math::work::measures_time() {
        println!("PASSED OVER: the time of the kernel is measured in the tier of time of a release build");
        return;
    }
    let mut bench = Bench::new("kernel-time-roundings");
    let mut roundings = Vec::new();
    for step in 0..3_u32 {
        if step > 0 {
            let part = bench.new_part(Placement::shift(Vec3 { x: 60.0 * f64::from(step), y: 0.0, z: 0.0 }));
            bench.enter(part);
        }
        let block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
        let upright = bench.upright_edges(block);
        roundings.push(bench.feature(FeatureKind::Fillet(FilletFeature {
            legs: qymcad_doc::FilletLegs::Equal,
            counted_from: Vec::new(),
            edge_spans: Vec::new(),
            partial: qymcad_doc::FilletPartial::Whole,
            source: Bench::body_ref(block),
            edges: TopoRef::picks(upright),
            radius: Value::literal(2.0),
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
        })));
    }
    bench.settle();
    let mut fastest = Duration::MAX;
    for turn in 0..TRIES {
        let radius = if turn % 2 == 0 { 2.1 } else { 2.0 };
        for rounding in &roundings {
            let key = ValueKey::Feature(FeatureValue { node: *rounding, field: FeatureField::Radius });
            let _set = bench.set(key, ValueInput::Literal(radius));
        }
        bench.settle();
        fastest = fastest.min(bench.derived().report().spent);
    }
    assert!(fastest <= Duration::from_millis(150), "the roundings of three blocks rebuilt in {fastest:?}");
}
