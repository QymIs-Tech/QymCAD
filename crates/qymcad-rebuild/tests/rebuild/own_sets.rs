//! The sets of a blend that name what it does not take, and the spans of a partial fillet: a size or a radius given to
//! an edge the blend does not take is refused in words; a span that ends where it starts, or one edge given two spans
//! of its own, is refused in words where the record enters the kernel; a span with laws of its radius is built.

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
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        counted_from: Vec::new(),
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
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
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

/// Where a span starts and ends, shares of its edge.
#[derive(Clone, Copy)]
struct SpanShares {
    start: f64,
    end: f64,
}

/// A fillet R1 of the first edge of the block over the span from `start` to `end`, the edges of `own` given a span of
/// their own of 0.1 to 0.4 each, and how the node came out, as said.
fn span_state(span: SpanShares, own: usize) -> String {
    let SpanShares { start, end } = span;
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
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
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
    let backwards = span_state(SpanShares { start: 0.6, end: 0.4 }, 0);
    assert!(backwards.contains("rebuild-span-backwards"), "a span ending before it starts: {backwards}");
    let twice = span_state(SpanShares { start: 0.25, end: 0.75 }, 2);
    assert!(twice.contains("rebuild-edge-span-twice"), "an edge given two spans of its own: {twice}");
    for own in [0, 1] {
        let built = span_state(SpanShares { start: 0.25, end: 0.75 }, own);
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

/// Which end of its edge a point of a fillet is counted from.
#[derive(Clone, Copy, Debug)]
enum Count {
    FromStart,
    FromEnd,
}

/// The volume a fillet of the first edge of the block takes off, R1 at its end, R2 at the vertex it starts at and R2 at
/// a point `share` along it, counted from `count`.
fn point_counted(share: f64, count: Count) -> f64 {
    let mut bench = Bench::new(&format!("fillet-counted-{share}-{count:?}"));
    let block = bench.block(BLOCK);
    let body = bench.body(block).clone();
    let first = body.lines.first().cloned().expect("the block has edges");
    let ends = body.edge_vertices(first.name).expect("the first edge runs between two vertices");
    let edge = TopoRef::one(bench.pick(block, first.name));
    let counted_from = match count {
        Count::FromStart => Vec::new(),
        Count::FromEnd => {
            vec![qymcad_doc::CountedFrom { edge: edge.clone(), vertex: TopoRef::one(bench.pick(block, ends.end)) }]
        }
    };
    let spec = FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from,
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, first.name)]),
        radius: Value::literal(1.0),
        at_vertices: vec![qymcad_doc::VertexRadius {
            vertex: TopoRef::one(bench.pick(block, ends.start)),
            radius: Value::literal(2.0),
        }],
        edge_radii: Vec::new(),
        along: vec![qymcad_doc::PointRadius { edge, share: Value::literal(share), radius: Value::literal(2.0) }],
        transition: qymcad_doc::FilletTransition::Straight,
        reach: qymcad_doc::EdgeReach::PickedOnly,
        corner: qymcad_doc::FilletCorner::Ball,
        by: FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    };
    let node = bench.feature(FeatureKind::Fillet(spec));
    bench.settle();
    let before = bench.exact_volume(qymcad_rebuild::BodyKey::own(block));
    before - bench.exact_volume(qymcad_rebuild::BodyKey::own(node))
}

/// A POINT COUNTED FROM THE END OF ITS EDGE STANDS WHERE THE SHARE FROM THE OTHER END PUTS IT: the first edge of the
/// block rounded R2 at its start, R1 at its end and R2 at a point - 0.2 counted from the end takes off what 0.8 counted
/// from the start does (R2 held over four fifths of the edge), and not what 0.2 from the start does (a fifth).
#[test]
fn a_point_counted_from_the_end_of_its_edge_stands_where_the_share_from_the_other_end_puts_it() {
    let from_end = point_counted(0.2, Count::FromEnd);
    let far = point_counted(0.8, Count::FromStart);
    let near = point_counted(0.2, Count::FromStart);
    assert!(
        (from_end - far).abs() <= 1e-6 * far && (from_end - near).abs() > 1e-3 * near,
        "0.2 from the end {from_end}, 0.8 from the start {far}, 0.2 from the start {near}"
    );
}

/// How a span is given to the first edge of the block: as the span of every edge, or as that edge's own.
#[derive(Clone, Copy, Debug)]
enum Given {
    Whole,
    Own,
}

/// The blend laid over a span of an edge.
#[derive(Clone, Copy, Debug)]
enum Blend {
    /// A fillet R1.
    Fillet,
    /// A chamfer of 1.
    Chamfer,
}

/// A span of the first edge of the block rounded R1 or bevelled 1: the blend, its two shares, how it is given and the
/// end it counts from.
#[derive(Clone, Copy, Debug)]
struct SpanAsked {
    blend: Blend,
    start: f64,
    end: f64,
    given: Given,
    count: Count,
}

/// The middle of the face the blend of the first edge of the block lays over the span `asked` - the round face of a
/// fillet, the slanted face of a chamfer: where along the edge the span stands.
fn span_middle(asked: SpanAsked) -> qymcad_math::Point3 {
    let SpanAsked { blend, start, end, given, count } = asked;
    let mut bench = Bench::new(&format!("{blend:?}-span-counted-{start}-{given:?}-{count:?}"));
    let block = bench.block(BLOCK);
    let body = bench.body(block).clone();
    let first = body.lines.first().cloned().expect("the block has edges");
    let ends = body.edge_vertices(first.name).expect("the first edge runs between two vertices");
    let edge = TopoRef::one(bench.pick(block, first.name));
    let counted_from = match count {
        Count::FromStart => Vec::new(),
        Count::FromEnd => {
            vec![qymcad_doc::CountedFrom { edge: edge.clone(), vertex: TopoRef::one(bench.pick(block, ends.end)) }]
        }
    };
    // given as its own, the span of every edge stands elsewhere and the edge's own takes its place
    let partial = match given {
        Given::Whole => qymcad_doc::FilletPartial::Span { start: Value::literal(start), end: Value::literal(end) },
        Given::Own => qymcad_doc::FilletPartial::Span { start: Value::literal(0.25), end: Value::literal(0.75) },
    };
    let edge_spans = match given {
        Given::Whole => Vec::new(),
        Given::Own => vec![qymcad_doc::EdgeOwnSpan { edge, start: Value::literal(start), end: Value::literal(end) }],
    };
    let kind = match blend {
        Blend::Fillet => FeatureKind::Fillet(FilletFeature {
            legs: qymcad_doc::FilletLegs::Equal,
            counted_from,
            edge_spans,
            partial,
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
        }),
        Blend::Chamfer => FeatureKind::Chamfer(ChamferFeature {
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
            edge_sizes: Vec::new(),
            partial,
            edge_spans,
            counted_from,
        }),
    };
    let node = bench.feature(kind);
    bench.settle();
    let worked = bench.body(node).clone();
    // the round face of a fillet; the face of a chamfer, the one plane slanted to every axis of the block
    let slanted = |normal: Option<qymcad_math::Unit3>| {
        normal.map(qymcad_math::Unit3::get).is_some_and(|n| n.x.abs().max(n.y.abs()).max(n.z.abs()) < 1.0 - 1e-6)
    };
    let face = worked
        .built
        .faces()
        .iter()
        .find(|face| match blend {
            Blend::Fillet => worked.surfaces.get(&face.name) == Some(&qymcad_kernel_port::SurfaceKind::Cylinder),
            Blend::Chamfer => {
                worked.surfaces.get(&face.name) == Some(&qymcad_kernel_port::SurfaceKind::Plane)
                    && slanted(face.face.normal())
            }
        })
        .expect("the span is worked by a face of its own");
    face.face.centroid()
}

/// A SPAN COUNTED FROM THE END OF ITS EDGE STANDS WHERE THE SHARES FROM THE OTHER END PUT IT, of a fillet and of a
/// chamfer, given to every edge or as the edge's own: 0.1 to 0.3 counted from the end works the piece 0.7 to 0.9
/// counted from the start works, and not the piece 0.1 to 0.3 from the start.
#[test]
fn a_span_counted_from_the_end_of_its_edge_stands_where_the_shares_from_the_other_end_put_it() {
    let mut faults = Vec::new();
    for blend in [Blend::Fillet, Blend::Chamfer] {
        for given in [Given::Whole, Given::Own] {
            let from_end = span_middle(SpanAsked { blend, start: 0.1, end: 0.3, given, count: Count::FromEnd });
            let far = span_middle(SpanAsked { blend, start: 0.7, end: 0.9, given, count: Count::FromStart });
            let near = span_middle(SpanAsked { blend, start: 0.1, end: 0.3, given, count: Count::FromStart });
            if from_end.distance(far) > 1e-3 || from_end.distance(near) < 1.0 {
                faults
                    .push(format!("{blend:?} {given:?}: from the end {from_end:?}, 0.7-0.9 {far:?}, 0.1-0.3 {near:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The volume a fillet of the first edge of the block takes off over `partial`, R1 at its end, and with `laws` given
/// R2 at the vertex it starts at and R3 at a point a fifth along, and how the node came out, as said.
fn law_over(partial: qymcad_doc::FilletPartial, laws: Laws) -> LawTaken {
    let mut bench = Bench::new("fillet-span-with-laws");
    let block = bench.block(BLOCK);
    let body = bench.body(block).clone();
    let first = body.lines.first().cloned().expect("the block has edges");
    let ends = body.edge_vertices(first.name).expect("the first edge runs between two vertices");
    let edge = TopoRef::one(bench.pick(block, first.name));
    let spec = FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, first.name)]),
        radius: Value::literal(1.0),
        at_vertices: match laws {
            Laws::Given => vec![qymcad_doc::VertexRadius {
                vertex: TopoRef::one(bench.pick(block, ends.start)),
                radius: Value::literal(2.0),
            }],
            Laws::None => Vec::new(),
        },
        edge_radii: Vec::new(),
        along: match laws {
            Laws::Given => {
                vec![qymcad_doc::PointRadius { edge, share: Value::literal(0.2), radius: Value::literal(3.0) }]
            }
            Laws::None => Vec::new(),
        },
        transition: qymcad_doc::FilletTransition::Straight,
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
    let before = bench.exact_volume(qymcad_rebuild::BodyKey::own(block));
    LawTaken { taken: before - bench.exact_volume(qymcad_rebuild::BodyKey::own(node)), state }
}

/// Whether a fillet of [`law_over`] holds its laws of the radius, or is R1 along the edge.
#[derive(Clone, Copy)]
enum Laws {
    Given,
    None,
}

/// What a fillet took off and how its node came out.
struct LawTaken {
    taken: f64,
    state: String,
}

/// A SPAN OF A FILLET WITH LAWS OF ITS RADIUS IS BUILT: the first edge of the block rounded over 0.25 to 0.75 with a
/// radius at its start vertex and at a point a fifth along - outside the span - is built, not refused, and takes off
/// less than the same laws over the whole edge and more than the span at R1: the law is above 1 all over the span.
#[test]
fn a_span_of_a_fillet_with_laws_of_its_radius_is_built_and_takes_off_less_than_the_whole_edge() {
    let middle = || qymcad_doc::FilletPartial::Span { start: Value::literal(0.25), end: Value::literal(0.75) };
    let span = law_over(middle(), Laws::Given);
    let constant = law_over(middle(), Laws::None);
    let whole = law_over(qymcad_doc::FilletPartial::Whole, Laws::Given);
    assert!(
        span.state.contains("Built")
            && whole.state.contains("Built")
            && span.taken > constant.taken * 1.1
            && span.taken < whole.taken,
        "the span took off {} ({}), at R1 {}, the whole edge {} ({})",
        span.taken,
        span.state,
        constant.taken,
        whole.taken,
        whole.state
    );
}
