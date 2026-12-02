//! A SET OF EDGES DESCRIBED, NOT LISTED: the block of 40 x 30 x 10 about the origin, its upright edge at (20, 15)
//! rounded R5, so its top runs a line, the arc of the rounding and a line on, smooth, and meets its other sides at
//! sharp corners. A tangent chain grown from the long side along y = 15 takes that side, the arc and the side along
//! x = 20, and stops at the corners; every edge of the top takes its five edges; both describe the same edges once the
//! document is saved and opened in a later run.

use qymcad_doc::{FeatureKind, FilletFeature, Id, NameId, Node, TopoQuery, TopoRef, Value};
use qymcad_math::{Vec3, tol};
use qymcad_rebuild::{BodyKey, ShapeHeld};

use crate::bench::{Bench, UP};

/// The block rounded on its upright edge at (20, 15): the rounding.
fn rounded(bench: &mut Bench) -> Id<Node> {
    let block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let upright = bench
        .body(block)
        .lines
        .iter()
        .find(|line| line.points.iter().all(|p| (p.x - 20.0).abs() < 1e-6 && (p.y - 15.0).abs() < 1e-6))
        .map(|line| line.name)
        .expect("the upright edge at (20, 15)");
    let rounding = bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, upright)]),
        radius: Value::literal(5.0),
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
    rounding
}

/// The two descriptions read: the tangent chain of the side along y = 15, every edge of the top.
struct Described {
    chain: TopoQuery,
    top: TopoQuery,
}

/// The descriptions of `rounding` as a person makes them by a click on the side and on the top.
fn described(bench: &Bench, rounding: Id<Node>) -> Described {
    let side = bench
        .body(rounding)
        .lines
        .iter()
        .find(|line| line.points.iter().all(|p| (p.y - 15.0).abs() < 1e-6 && (p.z - 10.0).abs() < 1e-6))
        .map(|line| line.name)
        .expect("the top side along y = 15");
    let top = bench.face_towards(rounding, UP);
    Described {
        chain: TopoQuery::TangentChain {
            seed: Box::new(TopoQuery::Pick(bench.pick(rounding, side))),
            within: tol::DESCRIBED_TURN,
        },
        top: TopoQuery::Adjacent { faces: Box::new(TopoQuery::Pick(bench.pick(rounding, top))) },
    }
}

/// The edges `query` describes on the body of `rounding`, sorted.
fn resolved(bench: &Bench, rounding: Id<Node>, query: &TopoQuery) -> Vec<NameId> {
    let mut names = bench
        .derived()
        .resolve(&TopoRef::many(query.clone()), BodyKey::own(rounding))
        .unwrap_or_else(|refusal| panic!("{query:?} does not resolve: {refusal:?}"));
    names.sort_unstable();
    names
}

/// The edges of the top of `rounding` that run along y = 15, along x = 20, or round the rounding, sorted.
fn smooth_run(bench: &Bench, rounding: Id<Node>) -> Vec<NameId> {
    let on_top = bench.edges_at(rounding, 10.0);
    let mut run: Vec<NameId> = bench
        .body(rounding)
        .lines
        .iter()
        .filter(|line| on_top.contains(&line.name))
        .filter(|line| line.points.iter().all(|p| p.x >= 15.0 - 1e-6 || (p.y - 15.0).abs() < 1e-6))
        .filter(|line| line.points.iter().all(|p| p.y >= 10.0 - 1e-6 || (p.x - 20.0).abs() < 1e-6))
        .map(|line| line.name)
        .collect();
    run.sort_unstable();
    run
}

#[test]
fn a_tangent_chain_stops_at_sharp_corners_and_every_edge_of_a_face_holds_once_the_file_is_opened() {
    let mut first = Bench::new("ported-edge-sets");
    let rounding = rounded(&mut first);
    let descriptions = described(&first, rounding);
    let mut top_edges = first.edges_at(rounding, 10.0);
    top_edges.sort_unstable();
    let run = smooth_run(&first, rounding);
    let chain = resolved(&first, rounding, &descriptions.chain);
    let top = resolved(&first, rounding, &descriptions.top);
    let bench = first.reopened("rounded.qcad");
    let held = bench.body(rounding).shape;
    let chain_opened = resolved(&bench, rounding, &descriptions.chain);
    let top_opened = resolved(&bench, rounding, &descriptions.top);
    assert_eq!(top_edges.len(), 5, "GUARD: the top of the rounded block has five edges: {top_edges:?}");
    assert_eq!(run.len(), 3, "GUARD: a side, the arc and a side run smooth: {run:?}");
    assert_eq!(chain, run, "the tangent chain of the side along y = 15");
    assert_eq!(top, top_edges, "every edge of the top");
    assert_eq!(held, ShapeHeld::BlobOnly, "GUARD: the body opened is the one the file kept, not built again");
    assert_eq!(chain_opened, chain, "the tangent chain on the body just opened");
    assert_eq!(top_opened, top, "every edge of the top on the body just opened");
}
