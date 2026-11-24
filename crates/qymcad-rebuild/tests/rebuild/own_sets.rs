//! The sets of a blend that name what it does not take, and the spans of a partial fillet: a size or a radius given to
//! an edge the blend does not take is refused in words; a span that ends where it starts, or one edge given two spans
//! of its own, is refused in words where the record enters the kernel.

use qymcad_doc::{ChamferFeature, ChamferSize, FeatureKind, FilletBy, FilletFeature, TopoRef, Value};
use qymcad_math::Vec3;

use crate::bench::Bench;

/// The block the blends are laid on: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// AN EDGE GIVEN A SIZE OF ITS OWN THAT THE CHAMFER DOES NOT TAKE IS REFUSED IN WORDS: the first edge of the block
/// bevelled 1 with a set of 2 on its second edge, which the chamfer does not take, is refused
/// `rebuild-edge-set-off-edges`, not built at 1 with the size given to nothing. Red: it was built, the set dropped
/// unsaid.
#[test]
fn an_edge_given_a_size_of_its_own_off_the_edges_of_the_chamfer_is_refused_in_words() {
    let mut bench = Bench::new("chamfer-set-off-edges");
    let block = bench.block(BLOCK);
    let lines = bench.body(block).lines.clone();
    let first = lines.first().cloned().expect("the block has edges");
    let second = lines.get(1).cloned().expect("the block has two edges");
    let spec = ChamferFeature {
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, first.name)]),
        size: ChamferSize::Symmetric { distance: Value::literal(1.0) },
        reference: qymcad_doc::ChamferReference {
            face: None,
            otherwise: qymcad_doc::FaceOfPair::First,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::PickedOnly,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: vec![qymcad_doc::EdgeOwnChamfer {
            edge: TopoRef::one(bench.pick(block, second.name)),
            size: ChamferSize::Symmetric { distance: Value::literal(2.0) },
        }],
    };
    let node = bench.feature(FeatureKind::Chamfer(spec));
    bench.settle();
    let state = format!("{:?}", bench.state(node));
    assert!(state.contains("rebuild-edge-set-off-edges"), "a set off the edges of the chamfer: {state}");
}

/// AN EDGE GIVEN A RADIUS OF ITS OWN THAT THE FILLET DOES NOT ROUND IS REFUSED IN WORDS: the first edge of the block
/// rounded R1 with a radius of 2 given to its second edge, which the fillet does not round, is refused
/// `rebuild-edge-set-off-edges`. Red: it was built at R1, the radius given to nothing unsaid.
#[test]
fn an_edge_given_a_radius_of_its_own_off_the_edges_of_the_fillet_is_refused_in_words() {
    let mut bench = Bench::new("fillet-set-off-edges");
    let block = bench.block(BLOCK);
    let lines = bench.body(block).lines.clone();
    let first = lines.first().cloned().expect("the block has edges");
    let second = lines.get(1).cloned().expect("the block has two edges");
    let spec = FilletFeature {
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, first.name)]),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: vec![qymcad_doc::EdgeOwnRadius {
            edge: TopoRef::one(bench.pick(block, second.name)),
            radius: Value::literal(2.0),
        }],
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::PickedOnly,
        corner: qymcad_doc::FilletCorner::Ball,
        by: FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    };
    let node = bench.feature(FeatureKind::Fillet(spec));
    bench.settle();
    let state = format!("{:?}", bench.state(node));
    assert!(state.contains("rebuild-edge-set-off-edges"), "a radius off the edges of the fillet: {state}");
}

/// A fillet R1 of the first edge of the block over the span from `start` to `end`, the edges of `own` given a span of
/// their own of 0.1 to 0.4 each, and how the node came out, as said.
fn span_state(start: f64, end: f64, own: usize) -> String {
    let mut bench = Bench::new("fillet-spans");
    let block = bench.block(BLOCK);
    let lines = bench.body(block).lines.clone();
    let first = lines.first().cloned().expect("the block has edges");
    let edge_spans = (0..own)
        .map(|_| qymcad_doc::EdgeOwnSpan {
            edge: TopoRef::one(bench.pick(block, first.name)),
            start: Value::literal(0.1),
            end: Value::literal(0.4),
        })
        .collect();
    let spec = FilletFeature {
        edge_spans,
        partial: qymcad_doc::FilletPartial::Span { start: Value::literal(start), end: Value::literal(end) },
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, first.name)]),
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::PickedOnly,
        corner: qymcad_doc::FilletCorner::Ball,
        by: FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    };
    let node = bench.feature(FeatureKind::Fillet(spec));
    bench.settle();
    format!("{:?}", bench.state(node))
}

/// A SPAN OF A FILLET IS REFUSED IN WORDS WHERE IT CANNOT BE: a span ending before it starts is refused
/// `rebuild-span-backwards`, one edge given two spans of its own `rebuild-edge-span-twice`; the middle half, and the
/// edge given one span of its own, are built.
#[test]
fn a_span_of_a_fillet_that_cannot_be_is_refused_in_words_and_one_that_can_is_built() {
    let backwards = span_state(0.6, 0.4, 0);
    assert!(backwards.contains("rebuild-span-backwards"), "a span ending before it starts: {backwards}");
    let twice = span_state(0.25, 0.75, 2);
    assert!(twice.contains("rebuild-edge-span-twice"), "an edge given two spans of its own: {twice}");
    for own in [0, 1] {
        let built = span_state(0.25, 0.75, own);
        assert!(built.contains("Built"), "{own} spans of its own: {built}");
    }
}

/// THE POINT OF AN EDGE AT A SHARE OF IT walks its line from its first point: on every edge of the block, the share 0
/// is the edge's start, 1 its end, 0.25 a quarter of the way, the way it runs the chord from start to end, its length
/// the distance between them.
#[test]
fn the_point_of_an_edge_at_a_share_of_it_walks_its_line_from_its_start() {
    let mut bench = Bench::new("edge-at");
    let block = bench.block(BLOCK);
    let body = bench.body(block);
    let mut faults = Vec::new();
    for line in body.lines.iter() {
        let Some(start) = line.points.first().copied() else { continue };
        let Some(end) = line.points.last().copied() else { continue };
        let length = start.distance(end);
        for share in [0.0, 0.25, 1.0] {
            let Some(on) = body.edge_at(line.name, qymcad_math::Relative::of(share)) else {
                faults.push(format!("{:?} at {share}: none", line.name));
                continue;
            };
            let want = start + (end - start) * share;
            let along = (end - start) * (1.0 / length);
            if on.at.distance(want) > 1e-9
                || (on.length.mm - length).abs() > 1e-9
                || (on.along.get() - along).length() > 1e-9
            {
                faults.push(format!("{:?} at {share}: {on:?}, not {want:?}", line.name));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:?}");
}
