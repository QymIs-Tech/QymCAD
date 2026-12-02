//! A NODE THAT FAILS IS TRIED ONCE PER CHANGE: a rounding of R50 on an edge of the block of 40 x 30 x 10, which
//! cannot be built, lands red once; thirty frames after it start no run of the rebuild and lay no new derived data,
//! the rounding staying red.

use std::time::Instant;

use qymcad_doc::{FeatureKind, FilletFeature, Id, Node, TopoRef, Value};
use qymcad_math::Vec3;
use qymcad_rebuild::NodeOutcome;

use crate::bench::Bench;

/// A block 40 x 30 x 10 and a rounding of R50 on an edge of its top, which the kernel refuses.
pub(crate) struct Refused {
    pub(crate) block: Id<Node>,
    pub(crate) rounding: Id<Node>,
}

/// The block and its refused rounding, made in the part worked in.
pub(crate) fn refused_rounding(bench: &mut Bench) -> Refused {
    let block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let edge = bench.edges_at(block, 10.0).first().copied().expect("an edge on the top of the block");
    let rounding = bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, edge)]),
        radius: Value::literal(50.0),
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
    Refused { block, rounding }
}

#[test]
fn a_node_that_fails_is_tried_once_per_change_and_not_on_every_frame() {
    let mut bench = Bench::new("failed-once");
    let Refused { rounding, .. } = refused_rounding(&mut bench);
    bench.settle();
    let failed = matches!(bench.state(rounding), Some(NodeOutcome::Failed { .. }));
    assert!(failed, "GUARD: the rounding of R50 on the block fails: {:?}", bench.state(rounding));
    let rev = bench.session.read().derived().rev();
    for _ in 0..30 {
        let _tick = bench.session.tick(Instant::now());
    }
    bench.settle();
    let after = bench.session.read().derived().rev();
    assert_eq!(after, rev, "thirty frames after the failure laid derived data again");
    assert!(matches!(bench.state(rounding), Some(NodeOutcome::Failed { .. })), "the rounding is no longer red");
}
