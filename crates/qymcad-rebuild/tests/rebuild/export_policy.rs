//! One export policy for every format: the export set holds the shown, unconsumed bodies of what is written, each
//! where the solved assembly stands it; a body a later node consumed, a body of a hidden part and the body a refused
//! node never made stay out.

use std::collections::BTreeSet;

use qymcad_doc::{ComponentRec, FeatureKind, FilletFeature, Id, TopoRef, Value, Visibility};
use qymcad_math::{Length, Placement, Vec3};
use qymcad_ops::{AssemblyOp, OpRequest, SetVisibility, VisibilityTarget};
use qymcad_rebuild::{BodyKey, ExportShape, ExportTarget, NodeOutcome, export_set};

use crate::bench::{Bench, Pocket};

/// The block of every part: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// The parts of the check and the bodies each must export.
struct Parts {
    /// A block, a pocket and a fillet: the block's and the pocket's bodies are consumed, the fillet's is written.
    chained: Id<ComponentRec>,
    chained_last: BodyKey,
    /// A block in a hidden part: nothing written.
    hidden: Id<ComponentRec>,
    /// A block standing 60 mm along X: written there.
    moved: Id<ComponentRec>,
    moved_body: BodyKey,
    /// A block, then a fillet of R50 the block has no room for: one body of the block's volume is written.
    refused: Id<ComponentRec>,
    refused_fillet: BodyKey,
}

/// A fillet of `radius` on the first edge of the own body of `node`.
/// Every edge of the body of `node` rounded `radius`, rolled on its edges.
pub(crate) fn every_edge(bench: &mut Bench, node: Id<qymcad_doc::Node>, radius: Length) -> Id<qymcad_doc::Node> {
    let edges: Vec<_> = bench.body(node).lines.iter().map(|l| l.name).collect();
    let picks = edges.into_iter().map(|edge| bench.pick(node, edge)).collect();
    bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(node),
        edges: TopoRef::picks(picks),
        radius: Value::literal(radius.mm),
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
    }))
}

fn fillet(
    bench: &mut Bench,
    node: Id<qymcad_doc::Node>,
    radius: Length,
    overflow: qymcad_doc::BlendOverflow,
) -> Id<qymcad_doc::Node> {
    let edge = bench.body(node).lines.first().map(|l| l.name).expect("an edge");
    bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(node),
        edges: TopoRef::picks(vec![bench.pick(node, edge)]),
        radius: Value::literal(radius.mm),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow,
    }))
}

/// The four parts built.
fn parts(bench: &mut Bench) -> Parts {
    let chained = bench.part();
    let block = bench.block(BLOCK);
    let pocket = bench.pocket(block, Pocket { half: 3.0, depth: Length::mm(3.0) });
    let last = fillet(bench, pocket, Length::mm(1.0), qymcad_doc::BlendOverflow::KeepEdge);
    let hidden = bench.new_part(Placement::shift(Vec3 { x: -60.0, y: 0.0, z: 0.0 }));
    let _hidden_block = bench.block_in(hidden, BLOCK);
    let moved = bench.new_part(Placement::shift(Vec3 { x: 60.0, y: 0.0, z: 0.0 }));
    let moved_block = bench.block_in(moved, BLOCK);
    let refused = bench.new_part(Placement::shift(Vec3 { x: 0.0, y: 60.0, z: 0.0 }));
    let refused_block = bench.block_in(refused, BLOCK);
    // every edge of the block R6, past half its least side (10): no such body, refused rolled or kept on the surface
    // alike (one edge alone R50 builds both ways: rolled on the far edges, or cut by them)
    let too_big = every_edge(bench, refused_block, Length::mm(6.0));
    bench.in_root();
    let hide = SetVisibility { target: VisibilityTarget::One(hidden), visibility: Visibility::Hidden };
    let _hidden = bench.run(&OpRequest::Assembly(AssemblyOp::Visibility(hide)));
    Parts {
        chained,
        chained_last: BodyKey::own(last),
        hidden,
        moved,
        moved_body: BodyKey::own(moved_block),
        refused,
        refused_fillet: BodyKey::own(too_big),
    }
}

#[test]
fn an_export_writes_the_shown_unconsumed_bodies_where_they_stand() {
    let mut bench = Bench::new("export-policy");
    let parts = parts(&mut bench);
    let mut failures = Vec::new();
    if !matches!(bench.state(parts.refused_fillet.node), Some(NodeOutcome::Failed { .. })) {
        failures.push(format!("the fillet of R50 stands {:?}, refused wanted", bench.state(parts.refused_fillet.node)));
    }
    let read = bench.session.read();
    let everything = export_set(&read.doc(), read.derived(), ExportTarget::Everything);
    let written: BTreeSet<BodyKey> =
        everything.items.iter().filter(|i| i.owner != parts.refused).map(|i| i.body).collect();
    let want: BTreeSet<BodyKey> = [parts.chained_last, parts.moved_body].into_iter().collect();
    if written != want {
        failures.push(format!("everything writes {written:?} besides the refused part, want {want:?}"));
    }
    let of_refused: Vec<f64> = everything
        .items
        .iter()
        .filter(|i| i.owner == parts.refused)
        .filter_map(|i| read.derived().body(i.body))
        .map(|b| b.built.mesh().volume())
        .collect();
    if of_refused.len() != 1 || of_refused.iter().any(|v| (v - 4000.0).abs() > 1e-6 * 4000.0) {
        failures.push(format!("the part of the refused fillet writes bodies of {of_refused:?} mm^3, one block wanted"));
    }
    for item in &everything.items {
        if item.shape != ExportShape::Exact {
            failures.push(format!("{:?} is written as {:?}", item.body, item.shape));
        }
        if item.owner == parts.hidden {
            failures.push(format!("{:?} of the hidden part is written", item.body));
        }
    }
    match everything.items.iter().find(|i| i.body == parts.moved_body) {
        Some(item) if (item.world.shift.x - 60.0).abs() < 1e-9 && item.owner == parts.moved => {}
        other => failures.push(format!("the moved part is written as {other:?}, at x = 60 wanted")),
    }
    let one = export_set(&read.doc(), read.derived(), ExportTarget::Component(parts.chained));
    let one: Vec<BodyKey> = one.items.iter().map(|i| i.body).collect();
    if one != vec![parts.chained_last] {
        failures.push(format!("the export of the chained part writes {one:?}"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
