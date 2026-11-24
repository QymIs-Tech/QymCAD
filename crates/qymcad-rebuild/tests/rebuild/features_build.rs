//! Every kind of node builds the body it describes, one body per part: the volume and the faces of the body a part
//! leaves after one node of each kind, on the bodies a person builds them on.

use std::f64::consts::PI;

use qymcad_doc::{
    ArrayRow, BasePlane, Cardinality, ChamferFeature, ChamferSize, Combine, Extent, FeatureKind, FilletBy,
    FilletFeature, Id, Lean, LinearArrayFeature, Node, PrimitiveFeature, PrimitiveShape, RowStep, ShellFeature,
    ShellSide, Target, TopoQuery, TopoRef, Value, XyzValues,
};
use qymcad_math::{Placement, Point2, Vec3};
use qymcad_ops::SketchSeat;
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Block, Circle, Tolerance, UP, Want};

/// A flat body is measured exactly: its mesh is its faces.
const FLAT: Tolerance = Tolerance { share: 1e-6 };

/// A round body is measured on its display mesh: the chords of its curves stand inside the surface, 3 % at most at
/// the default fineness on radii of 2 to 10 mm.
const ROUND: Tolerance = Tolerance { share: 0.03 };

/// A block with one corner rounded is measured on its display mesh too, but the round takes 0.1 to 0.2 mm^3 of a
/// 4000 mm^3 block: 1e-5 of the block (0.04 mm^3) tells a fillet built from none.
const ROUNDED_CORNER: Tolerance = Tolerance { share: 1e-5 };

/// The block the finishing nodes are laid on: 20 x 20 x 10 mm, 4000 mm^3.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// What a row builds.
#[derive(Clone, Debug)]
enum Build {
    /// A primitive alone in the part.
    Primitive(PrimitiveShape),
    /// A circle of this radius on XY extruded 10 mm.
    Disc { radius: f64 },
    /// The block, then a fillet of this size on its first edge, read as `by` says.
    BlockFillet { size: f64, by: FilletBy },
    /// The block, then a shell of this wall opened at its top.
    BlockShell { wall: f64 },
    /// The block, then a linear array of three along X, a step of this many mm apart, the copies overlapping.
    BlockArray { step: f64 },
}

/// A row: what is built and the body the part leaves.
struct Row {
    build: Build,
    volume: Want,
    faces: Option<usize>,
}

fn rows() -> Vec<Row> {
    let lit = Value::literal;
    let flat = |mm3| Want { mm3, within: FLAT };
    let round = |mm3| Want { mm3, within: ROUND };
    vec![
        Row {
            build: Build::Primitive(PrimitiveShape::Box { width: lit(10.0), depth: lit(20.0), height: lit(30.0) }),
            volume: flat(6000.0),
            faces: Some(6),
        },
        Row {
            build: Build::Primitive(PrimitiveShape::Cylinder { radius: lit(5.0), height: lit(10.0) }),
            volume: round(PI * 25.0 * 10.0),
            faces: Some(3),
        },
        Row {
            build: Build::Primitive(PrimitiveShape::Sphere { radius: lit(5.0) }),
            volume: round(4.0 / 3.0 * PI * 125.0),
            faces: None,
        },
        Row {
            build: Build::Primitive(PrimitiveShape::Cone { radius: lit(5.0), top_radius: lit(2.0), height: lit(10.0) }),
            volume: round(PI * 10.0 / 3.0 * (25.0 + 10.0 + 4.0)),
            faces: Some(3),
        },
        Row {
            build: Build::Primitive(PrimitiveShape::Torus { radius: lit(10.0), tube_radius: lit(2.0) }),
            volume: round(2.0 * PI * PI * 10.0 * 4.0),
            faces: None,
        },
        Row { build: Build::Disc { radius: 5.0 }, volume: round(PI * 25.0 * 10.0), faces: Some(3) },
        Row { build: Build::BlockShell { wall: 1.0 }, volume: flat(4000.0 - 18.0 * 18.0 * 9.0), faces: Some(11) },
        Row { build: Build::BlockArray { step: 15.0 }, volume: flat(50.0 * 20.0 * 10.0), faces: None },
        // The volume of a fillet is checked against the length of the edge it rounds (below), not a fixed number.
        Row { build: Build::BlockFillet { size: 1.0, by: FilletBy::Radius }, volume: round(0.0), faces: Some(7) },
        // a chord of sqrt 2 across the right angle of the block is the rounding of radius 1
        Row {
            build: Build::BlockFillet { size: std::f64::consts::SQRT_2, by: FilletBy::Chord },
            volume: round(0.0),
            faces: Some(7),
        },
    ]
}

/// Builds `build` in the part of `bench`; the volume the row wants when it depends on what was built.
fn build(bench: &mut Bench, build: &Build) -> Option<f64> {
    let lit = Value::literal;
    match build {
        Build::Primitive(shape) => {
            let spec = PrimitiveFeature {
                shape: shape.clone(),
                placement: Placement::IDENTITY,
                combine: Combine::Add(Target::PartBody),
            };
            let _node = bench.feature(FeatureKind::Primitive(spec));
            None
        }
        Build::Disc { radius } => {
            let sketch = bench.sketch_on(SketchSeat::World(BasePlane::Xy));
            bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: *radius });
            let _node = bench.prism(sketch, Extent::Length { value: lit(10.0) }, Combine::Add(Target::PartBody));
            None
        }
        Build::BlockFillet { size, by } => {
            let block = bench.block(BLOCK);
            let line = bench.body(block).lines.first().cloned().expect("the block has edges");
            let length = line.points.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>();
            let edges = TopoRef::picks(vec![bench.pick(block, line.name)]);
            let source = Bench::body_ref(block);
            let spec = FilletFeature {
                partial: qymcad_doc::FilletPartial::Whole,
                source,
                edges,
                radius: lit(*size),
                at_vertices: Vec::new(),
                edge_radii: Vec::new(),
                along: Vec::new(),
                transition: qymcad_doc::FilletTransition::Smooth,
                reach: qymcad_doc::EdgeReach::TangentChain,
                corner: qymcad_doc::FilletCorner::Ball,
                by: *by,
                section: qymcad_doc::FilletSection::Circular,
                tangency: Value::literal(1.0),
                overflow: qymcad_doc::BlendOverflow::KeepEdge,
            };
            let _node = bench.feature(FeatureKind::Fillet(spec));
            // the corner a fillet takes off: the square of the radius less the quarter circle, along the edge; a chord
            // across a right angle is the radius times sqrt 2
            let radius = match by {
                FilletBy::Radius => *size,
                FilletBy::Chord => size / std::f64::consts::SQRT_2,
                FilletBy::FullRound => return None,
            };
            Some(4000.0 - (1.0 - PI / 4.0) * radius * radius * length)
        }
        Build::BlockShell { wall } => {
            let block = bench.block(BLOCK);
            let top = bench.face_towards(block, UP);
            let open = TopoRef::picks(vec![bench.pick(block, top)]);
            let spec = ShellFeature {
                reach: qymcad_doc::EdgeReach::PickedOnly,
                source: Bench::body_ref(block),
                open,
                thickness: lit(*wall),
                side: ShellSide::Inward,
            };
            let _node = bench.feature(FeatureKind::Shell(spec));
            None
        }
        Build::BlockArray { step } => {
            let block = bench.block(BLOCK);
            let along = |count: f64, by: Vec3| ArrayRow {
                count: lit(count),
                step: RowStep::Vector(XyzValues { x: lit(by.x), y: lit(by.y), z: lit(by.z) }),
            };
            let spec = LinearArrayFeature {
                features: Vec::new(),
                source: Bench::body_ref(block),
                first: along(3.0, Vec3 { x: *step, y: 0.0, z: 0.0 }),
                second: along(1.0, Vec3::ZERO),
                third: along(1.0, Vec3::ZERO),
            };
            let _node = bench.feature(FeatureKind::LinearArray(spec));
            None
        }
    }
}

#[test]
fn every_kind_of_node_builds_the_body_it_describes_one_body_per_part() {
    let mut failures = Vec::new();
    for (index, row) in rows().into_iter().enumerate() {
        let what = format!("row {index} {:?}", row.build);
        let mut bench = Bench::new(&format!("features-{index}"));
        let depends = build(&mut bench, &row.build);
        let part = bench.part();
        let failed: Vec<String> = bench
            .derived()
            .nodes()
            .iter()
            .filter(|(_, n)| n.outcome != NodeOutcome::Built)
            .map(|(id, n)| format!("{id:?} {:?}", n.outcome))
            .collect();
        if !failed.is_empty() {
            failures.push(format!("{what}: not built {failed:?}"));
            continue;
        }
        let shown = bench.derived().bodies().values().filter(|b| b.owner == part && b.consumed_by.is_none()).count();
        if shown != 1 {
            failures.push(format!("{what}: the part leaves {shown} bodies, one wanted"));
        }
        let want = depends.map_or(row.volume, |mm3| Want { mm3, within: ROUNDED_CORNER });
        let got = bench.part_volume(part);
        if !want.met_by(got) {
            failures.push(format!("{what}: volume {got:.3} mm^3, want {:.3}", want.mm3));
        }
        let faces = bench.part_body(part).map(|b| b.built.faces().len());
        match row.faces {
            Some(count) if faces != Some(count) => failures.push(format!("{what}: {faces:?} faces, want {count}")),
            Some(_) | None => {}
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A POCKET IS REPEATED BY A PATTERN AND A SKETCH IS NOT: the block 60 x 20 x 10 with a pocket 4 x 4 cut 2 deep at
/// its middle, a pattern of the pocket below it takes two more pockets 8 and 16 along X (12000 - 3 x 32 = 11904
/// mm^3); the same pattern put in above the pocket is refused, as it would stand before what it repeats;
/// a pattern of the sketch of the pocket, which makes no body, is refused in words, red.
#[test]
fn a_pocket_is_repeated_by_a_pattern_and_a_sketch_is_not() {
    let mut bench = Bench::new("pattern-of-a-pocket");
    let block = bench.block(Vec3 { x: 60.0, y: 20.0, z: 10.0 });
    let pocket = bench.pocket(block, crate::bench::Pocket { half: 2.0, depth: qymcad_math::Length::mm(2.0) });
    let below = bench.feature(crate::bench::row_of(pocket, Bench::body_ref(pocket), 3.0));
    bench.settle();
    let left = bench.exact_volume(qymcad_rebuild::BodyKey::own(below));
    let above = bench.outcome(
        &bench
            .create_at(crate::bench::row_of(pocket, Bench::body_ref(block), 3.0), qymcad_doc::NodePlace::After(block)),
    );
    let sketch = bench
        .doc(|view| {
            view.timeline().in_order().filter(|n| matches!(n.kind, FeatureKind::Sketch(_))).map(|n| n.id).last()
        })
        .expect("the sketch of the pocket");
    let of_sketch = bench.feature(crate::bench::row_of(sketch, Bench::body_ref(below), 3.0));
    bench.settle();
    let state = bench.state(of_sketch);
    let refused = if let Some(NodeOutcome::Failed { refusal, .. }) = &state {
        format!("{refusal:?}")
    } else {
        format!("not refused: {state:?}")
    };
    let order = format!("{above:?}");
    assert!(
        (left - 11904.0).abs() < 1e-3
            && order.contains("OrderBreaksInputs")
            && refused.contains("rebuild-not-repeatable"),
        "below: {left} mm^3, wanted 11904; above: {order}; of the sketch: {refused}"
    );
}

/// A FEATURE OF ANOTHER PART IS NOT REPEATED: a block in the part worked in and another block in a second part, a
/// pattern in the first naming the extrusion of the second: refused as reading another part, the first block kept.
#[test]
fn a_feature_of_another_part_is_not_repeated() {
    let mut bench = Bench::new("pattern-of-another-part");
    let home = bench.part();
    let block = bench.block(Vec3 { x: 60.0, y: 20.0, z: 10.0 });
    let other = bench.new_part(Placement::IDENTITY);
    let other_block = bench.block_in(other, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    bench.enter(home);
    let made = bench.outcome(&bench.create(crate::bench::row_of(other_block, Bench::body_ref(block), 3.0)));
    bench.settle();
    let state = if let qymcad_session::OpOutcome::Done { made, .. } = &made {
        qymcad_doc::first_node(made).and_then(|n| bench.state(n))
    } else {
        None
    };
    let told = if let Some(NodeOutcome::Failed { refusal, .. }) = &state {
        format!("{refusal:?}")
    } else {
        format!("not refused: {made:?}, {state:?}")
    };
    assert!(told.contains("OtherPart") || told.contains("other-part"), "{told}");
}

/// A FILLET BY A CHORD TAKES NO RADII AT VERTICES: the first edge of the block rounded by a chord of 2 with a radius of
/// 3 at a vertex of it is refused in words, red; the same fillet by the radius builds.
#[test]
fn a_fillet_by_a_chord_with_a_radius_at_a_vertex_is_refused_in_words() {
    for by in [FilletBy::Chord, FilletBy::Radius] {
        let mut bench = Bench::new("chord-at-vertices");
        let block = bench.block(BLOCK);
        let body = bench.body(block);
        let line = body.lines.first().cloned().expect("the block has edges");
        let end = line.points.first().copied().expect("the edge has points");
        let vertex = body.vertices.iter().find(|v| v.at.distance(end) < 1e-9).map(|v| v.name).expect("its vertex");
        let spec = FilletFeature {
            partial: qymcad_doc::FilletPartial::Whole,
            source: Bench::body_ref(block),
            edges: TopoRef::picks(vec![bench.pick(block, line.name)]),
            radius: Value::literal(2.0),
            at_vertices: vec![qymcad_doc::VertexRadius {
                vertex: TopoRef::one(bench.pick(block, vertex)),
                radius: Value::literal(3.0),
            }],
            edge_radii: Vec::new(),
            along: Vec::new(),
            transition: qymcad_doc::FilletTransition::Smooth,
            reach: qymcad_doc::EdgeReach::TangentChain,
            corner: qymcad_doc::FilletCorner::Ball,
            by,
            section: qymcad_doc::FilletSection::Circular,
            tangency: Value::literal(1.0),
            overflow: qymcad_doc::BlendOverflow::KeepEdge,
        };
        let node = bench.feature(FeatureKind::Fillet(spec));
        bench.settle();
        let state = bench.state(node);
        let refused = matches!(&state, Some(NodeOutcome::Failed { refusal, .. })
            if format!("{refusal:?}").contains("rebuild-chord-at-vertices"));
        let built = matches!(&state, Some(NodeOutcome::Built));
        match by {
            FilletBy::Chord => assert!(refused, "by a chord with a radius at a vertex: {state:?}, not refused"),
            FilletBy::Radius => assert!(built, "by the radius with a radius at a vertex: {state:?}, not built"),
            FilletBy::FullRound => {}
        }
    }
}

/// A way the first edge of the block is rounded for [`an_edge_given_a_radius_of_its_own_takes_it`].
#[derive(Clone, Copy, Debug)]
enum OwnCase {
    /// By the radius 2 of the fillet.
    Plain,
    /// By the fillet's radius 1 and a radius of its own, 2.
    Own,
    /// By a chord, with a radius of its own: refused.
    WithChord,
    /// Given a radius of its own twice: refused.
    Twice,
    /// With a radius of its own and a radius at a vertex: refused.
    AtVertex,
    /// With a radius of its own and a radius at a point along it: refused.
    AtPoint,
}

/// AN EDGE GIVEN A RADIUS OF ITS OWN TAKES IT: the first edge of the block rounded at the fillet's radius 1 with a
/// radius of its own of 2 is the same body as the edge rounded 2; given a radius of its own with a chord, with a radius
/// at a vertex or at a point along it, or twice, the fillet is refused in words, red.
#[test]
fn an_edge_given_a_radius_of_its_own_takes_it() {
    let mut volumes = Vec::new();
    for case in [OwnCase::Plain, OwnCase::Own, OwnCase::WithChord, OwnCase::Twice, OwnCase::AtVertex, OwnCase::AtPoint]
    {
        let mut bench = Bench::new("edge-radii");
        let block = bench.block(BLOCK);
        let line = bench.body(block).lines.first().cloned().expect("the block has edges");
        let edge = || TopoRef::one(bench.pick(block, line.name));
        let own = |radius: f64| qymcad_doc::EdgeOwnRadius { edge: edge(), radius: Value::literal(radius) };
        let radius = if matches!(case, OwnCase::Plain) { 2.0 } else { 1.0 };
        let edge_radii = match case {
            OwnCase::Plain => Vec::new(),
            OwnCase::Own | OwnCase::WithChord | OwnCase::AtVertex | OwnCase::AtPoint => vec![own(2.0)],
            OwnCase::Twice => vec![own(2.0), own(3.0)],
        };
        let by = if matches!(case, OwnCase::WithChord) { FilletBy::Chord } else { FilletBy::Radius };
        let at_vertices = if matches!(case, OwnCase::AtVertex) {
            let end = line.points.first().copied().expect("the edge has points");
            let body = bench.body(block);
            let vertex = body.vertices.iter().find(|v| v.at.distance(end) < 1e-9).map(|v| v.name).expect("its vertex");
            vec![qymcad_doc::VertexRadius {
                vertex: TopoRef::one(bench.pick(block, vertex)),
                radius: Value::literal(3.0),
            }]
        } else {
            Vec::new()
        };
        let spec = FilletFeature {
            partial: qymcad_doc::FilletPartial::Whole,
            source: Bench::body_ref(block),
            edges: TopoRef::picks(vec![bench.pick(block, line.name)]),
            radius: Value::literal(radius),
            at_vertices,
            edge_radii,
            along: if matches!(case, OwnCase::AtPoint) {
                vec![qymcad_doc::PointRadius { edge: edge(), share: Value::literal(0.5), radius: Value::literal(3.0) }]
            } else {
                Vec::new()
            },
            transition: qymcad_doc::FilletTransition::Smooth,
            reach: qymcad_doc::EdgeReach::TangentChain,
            corner: qymcad_doc::FilletCorner::Ball,
            by,
            section: qymcad_doc::FilletSection::Circular,
            tangency: Value::literal(1.0),
            overflow: qymcad_doc::BlendOverflow::KeepEdge,
        };
        let node = bench.feature(FeatureKind::Fillet(spec));
        bench.settle();
        let state = bench.state(node);
        let said =
            if let Some(NodeOutcome::Failed { refusal, .. }) = &state { format!("{refusal:?}") } else { String::new() };
        let refused_by = |key: &str| said.contains(key);
        match case {
            OwnCase::Plain | OwnCase::Own => {
                assert!(matches!(&state, Some(NodeOutcome::Built)), "{case:?}: {state:?}, not built");
                volumes.push(bench.node_volume(node));
            }
            OwnCase::WithChord | OwnCase::AtVertex | OwnCase::AtPoint => {
                assert!(refused_by("rebuild-edge-radii-mixed"), "{case:?}: {state:?}, not refused");
            }
            OwnCase::Twice => assert!(refused_by("rebuild-edge-radius-twice"), "{case:?}: {state:?}, not refused"),
        }
    }
    assert!(
        matches!(volumes.as_slice(), [plain, own] if (plain - own).abs() < 1e-6),
        "the edge rounded 2 and by a radius of its own of 2: {volumes:?}"
    );
}

/// The first edge of a block bevelled: the chamfer's size, and the sets of the edge (none, or each its size), and what
/// came of it - the volume of the node built, or the words of its refusal.
fn bevelled_first_edge(size: ChamferSize, sets: &[ChamferSize]) -> Result<f64, String> {
    let mut bench = Bench::new("chamfer-sets");
    let block = bench.block(BLOCK);
    let line = bench.body(block).lines.first().cloned().expect("the block has edges");
    let edge_sizes = sets
        .iter()
        .map(|size| qymcad_doc::EdgeOwnChamfer { edge: TopoRef::one(bench.pick(block, line.name)), size: size.clone() })
        .collect();
    let spec = ChamferFeature {
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, line.name)]),
        size,
        reference: qymcad_doc::ChamferReference {
            face: None,
            otherwise: qymcad_doc::FaceOfPair::First,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::ChamferCorner::Flat,
        edge_sizes,
    };
    let node = bench.feature(FeatureKind::Chamfer(spec));
    bench.settle();
    match bench.state(node) {
        Some(NodeOutcome::Built) => Ok(bench.node_volume(node)),
        state => Err(format!("{state:?}")),
    }
}

/// AN EDGE IN A SET OF A CHAMFER TAKES THE SIZE OF ITS SET: the first edge of the block bevelled at the chamfer's leg 1
/// in a set of each form - a leg of 2, two legs of 2 and 3, a leg of 2 at 30 deg, none of them the same either way
/// round - is the same body as the edge bevelled at the size of the set with no set; in two sets the chamfer is
/// refused in words, red.
#[test]
fn an_edge_in_a_set_of_a_chamfer_takes_the_size_of_its_set() {
    let value = Value::literal;
    let forms = [
        ChamferSize::Symmetric { distance: value(2.0) },
        ChamferSize::TwoDistances { first: value(2.0), second: value(3.0) },
        ChamferSize::DistanceAngle { distance: value(2.0), angle: value(30.0) },
    ];
    let one = ChamferSize::Symmetric { distance: value(1.0) };
    for form in &forms {
        let plain = bevelled_first_edge(form.clone(), &[]).expect("the edge at the size of the set");
        let set = bevelled_first_edge(one.clone(), std::slice::from_ref(form)).expect("the edge in the set");
        assert!((plain - set).abs() < 1e-6, "{form:?}: in the set {set}, at its size {plain}");
    }
    let twice = bevelled_first_edge(one, &forms[..2]);
    assert!(
        twice.as_ref().is_err_and(|said| said.contains("rebuild-edge-size-twice")),
        "an edge in two sets: {twice:?}, not refused"
    );
}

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

/// How the points of a fillet of [`a_point_along_an_edge_of_a_fillet_takes_its_radius_there`] are set.
#[derive(Clone, Copy, Debug)]
enum PointCase {
    /// One point in the middle of the edge rounded.
    Middle,
    /// The point on another edge of the block, one the fillet does not round.
    OffEdges,
    /// Two points at one share of the edge.
    Twice,
}

/// A POINT ALONG AN EDGE OF A FILLET TAKES ITS RADIUS THERE: the first edge of the block rounded R1 and R2 at its
/// middle builds and takes off more than R1 along it and less than R2; a point on an edge the fillet does not round,
/// and two points at one share of the edge, are refused in words, red.
#[test]
fn a_point_along_an_edge_of_a_fillet_takes_its_radius_there() {
    let mut volumes = Vec::new();
    for case in [PointCase::Middle, PointCase::OffEdges, PointCase::Twice] {
        let mut bench = Bench::new("edge-points");
        let block = bench.block(BLOCK);
        let lines = bench.body(block).lines.clone();
        let rounded = lines.first().map(|l| l.name).expect("the block has edges");
        let other = lines.get(1).map(|l| l.name).expect("the block has a second edge");
        let at = |name, share: f64| qymcad_doc::PointRadius {
            edge: TopoRef::one(bench.pick(block, name)),
            share: Value::literal(share),
            radius: Value::literal(2.0),
        };
        let along = match case {
            PointCase::Middle => vec![at(rounded, 0.5)],
            PointCase::OffEdges => vec![at(other, 0.5)],
            PointCase::Twice => vec![at(rounded, 0.5), at(rounded, 0.5)],
        };
        let picked = bench.pick(block, rounded);
        let fillet = |along: Vec<qymcad_doc::PointRadius>, radius: f64| FilletFeature {
            partial: qymcad_doc::FilletPartial::Whole,
            source: Bench::body_ref(block),
            edges: TopoRef::picks(vec![picked]),
            radius: Value::literal(radius),
            at_vertices: Vec::new(),
            edge_radii: Vec::new(),
            along,
            transition: qymcad_doc::FilletTransition::Smooth,
            reach: qymcad_doc::EdgeReach::TangentChain,
            corner: qymcad_doc::FilletCorner::Ball,
            by: FilletBy::Radius,
            section: qymcad_doc::FilletSection::Circular,
            tangency: Value::literal(1.0),
            overflow: qymcad_doc::BlendOverflow::KeepEdge,
        };
        let node = bench.feature(FeatureKind::Fillet(fillet(along, 1.0)));
        bench.settle();
        let state = bench.state(node);
        let said =
            if let Some(NodeOutcome::Failed { refusal, .. }) = &state { format!("{refusal:?}") } else { String::new() };
        match case {
            PointCase::Middle => {
                assert!(matches!(&state, Some(NodeOutcome::Built)), "{case:?}: {state:?}, not built");
                volumes.push(bench.node_volume(node));
                for radius in [1.0, 2.0] {
                    let plain = bench.feature(FeatureKind::Fillet(fillet(Vec::new(), radius)));
                    bench.settle();
                    volumes.push(bench.node_volume(plain));
                }
            }
            PointCase::OffEdges => assert!(said.contains("rebuild-point-off-edges"), "{case:?}: {state:?}"),
            PointCase::Twice => assert!(said.contains("rebuild-points-at-one-share"), "{case:?}: {state:?}"),
        }
    }
    assert!(
        matches!(volumes.as_slice(), [pointed, r1, r2] if pointed < r1 && pointed > r2),
        "the edge rounded R1 with R2 at its middle, R1 along and R2 along: {volumes:?}"
    );
}

/// What a rounding by rule of [`a_rounding_by_rule_takes_its_kind_of_edge_and_follows_the_part`] comes to: the volume
/// of its node built, or none where it is refused.
fn rounded_by_rule(bench: &mut Bench, on: Id<Node>, query: TopoQuery) -> Option<f64> {
    let node = bench.feature(FeatureKind::Fillet(FilletFeature {
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(on),
        edges: TopoRef { query, expect: Cardinality::AtLeastOne },
        radius: Value::literal(1.0),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    }));
    bench.settle();
    matches!(bench.state(node), Some(NodeOutcome::Built)).then(|| bench.node_volume(node))
}

/// A ROUNDING BY RULE TAKES ITS KIND OF EDGE AND FOLLOWS THE PART: on a plate 40 x 30 x 5 the outer edges are every
/// edge, the same body, and there is no inner edge to round, refused; with a wall 40 x 5 x 15 on its back edge the
/// inner edge rounded R1 fills its corner by (1 - pi/4) 40 mm^3, every edge takes more than the outer ones alone, and a
/// second wall put in upstream on the front edge brings its inner edge into the same rounding, twice the fill.
#[test]
fn a_rounding_by_rule_takes_its_kind_of_edge_and_follows_the_part() {
    let every = || TopoQuery::Adjacent { faces: Box::new(TopoQuery::Whole) };
    let leaning = |lean| TopoQuery::Leaning { edges: Box::new(every()), lean };
    let plate_block = Block { size: Vec3 { x: 40.0, y: 30.0, z: 5.0 }, at: Vec3::ZERO, combine: Combine::NewBody };
    let wall_at = |y: f64| Block {
        size: Vec3 { x: 40.0, y: 5.0, z: 15.0 },
        at: Vec3 { x: 0.0, y, z: 5.0 },
        combine: Combine::Add(Target::PartBody),
    };
    let mut bench = Bench::new("rounding-by-rule");
    let plate = bench.box_primitive(plate_block);
    bench.settle();
    let outer = rounded_by_rule(&mut bench, plate, leaning(Lean::Convex));
    let all = rounded_by_rule(&mut bench, plate, every());
    assert!(outer.is_some() && outer == all, "the plate: outer {outer:?}, every {all:?}");
    let inner = rounded_by_rule(&mut bench, plate, leaning(Lean::Concave));
    assert!(inner.is_none(), "the plate has no inner edge, and its rounding built {inner:?}");

    // the mesh lays a concave quarter of R1 in chords: a few tenths of a mm^3 off
    let fill = (1.0 - PI / 4.0) * 40.0;
    let mut bench = Bench::new("rounding-by-rule-walls");
    let plate = bench.box_primitive(plate_block);
    let wall = bench.box_primitive(wall_at(12.5));
    bench.settle();
    let bare = bench.node_volume(wall);
    let inner = rounded_by_rule(&mut bench, wall, leaning(Lean::Concave)).map(|v| v - bare);
    assert!(
        inner.is_some_and(|added| (added - fill).abs() < 0.5),
        "one wall: the inner edge added {inner:?}, not {fill}"
    );
    let outer = rounded_by_rule(&mut bench, wall, leaning(Lean::Convex)).expect("the outer edges rounded");
    let all = rounded_by_rule(&mut bench, wall, every()).expect("every edge rounded");
    assert!(all > outer, "every edge {all}, the outer ones {outer}: the inner edge lays material on");
    let _front = bench.box_primitive_at(wall_at(-12.5), qymcad_doc::NodePlace::After(plate));
    bench.settle();
    let bare = bench.node_volume(wall);
    let inner = rounded_by_rule(&mut bench, wall, leaning(Lean::Concave)).map(|v| v - bare);
    let twice = 2.0 * fill;
    assert!(
        inner.is_some_and(|added| (added - twice).abs() < 1.0),
        "two walls: the inner edges added {inner:?}, not {twice}"
    );
}

/// How the chamfer of [`a_chamfer_turned_on_an_edge_lays_its_first_leg_on_the_other_face`] is told its sides.
#[derive(Clone, Copy, Debug)]
enum TurnCase {
    /// The top front edge, no face chosen, the first side.
    AsAsked,
    /// The top front edge turned.
    Turned,
    /// The top front edge and the front right upright, the top chosen and the second side for the edges not on it.
    FaceAndSecond,
    /// The top front edge turned twice.
    TurnedTwice,
}

/// The two ends of a drawn line, in either order.
struct Ends {
    a: qymcad_math::Point3,
    b: qymcad_math::Point3,
}

/// The edge of the block of `node` whose drawn line runs between the two `ends`.
fn edge_between(bench: &Bench, node: Id<Node>, ends: &Ends) -> qymcad_doc::Picked {
    let Ends { a, b } = *ends;
    let near = |p: &qymcad_math::Point3, q: qymcad_math::Point3| p.distance(q) < 1e-6;
    let line = bench
        .body(node)
        .lines
        .iter()
        .find(|l| match (l.points.first(), l.points.last()) {
            (Some(first), Some(last)) => (near(first, a) && near(last, b)) || (near(first, b) && near(last, a)),
            _ => false,
        })
        .map(|l| l.name)
        .expect("the edge of the block");
    bench.pick(node, line)
}

/// The normals of the bevels of a chamfer of two legs 1 and 3 told its sides by `case`, or the words of its refusal.
fn turned_bevels(case: TurnCase) -> Result<Vec<Vec3>, String> {
    let mut bench = Bench::new("chamfer-turned");
    let block = bench.block(BLOCK);
    let p = |x, y, z| qymcad_math::Point3 { x, y, z };
    let front = edge_between(&bench, block, &Ends { a: p(-10.0, -10.0, 10.0), b: p(10.0, -10.0, 10.0) });
    let upright = edge_between(&bench, block, &Ends { a: p(10.0, -10.0, 0.0), b: p(10.0, -10.0, 10.0) });
    let top = bench.face_towards(block, UP);
    let mut reference = qymcad_doc::ChamferReference {
        face: None,
        otherwise: qymcad_doc::FaceOfPair::First,
        order: qymcad_doc::LegOrder::Axes,
        turned: Vec::new(),
    };
    let mut edges = vec![front];
    match case {
        TurnCase::AsAsked => {}
        TurnCase::Turned => reference.turned = vec![TopoRef::one(front)],
        TurnCase::FaceAndSecond => {
            edges.push(upright);
            reference.face = Some(TopoRef::one(bench.pick(block, top)));
            reference.otherwise = qymcad_doc::FaceOfPair::Second;
        }
        TurnCase::TurnedTwice => reference.turned = vec![TopoRef::one(front), TopoRef::one(front)],
    }
    let spec = ChamferFeature {
        source: Bench::body_ref(block),
        edges: TopoRef::picks(edges),
        size: ChamferSize::TwoDistances { first: Value::literal(1.0), second: Value::literal(3.0) },
        reference,
        reach: qymcad_doc::EdgeReach::PickedOnly,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: Vec::new(),
    };
    let node = bench.feature(FeatureKind::Chamfer(spec));
    bench.settle();
    match bench.state(node) {
        Some(NodeOutcome::Built) => Ok(bench
            .body(node)
            .built
            .faces()
            .iter()
            .filter_map(|f| f.face.normal())
            .map(qymcad_math::Unit3::get)
            .filter(|n| [n.x, n.y, n.z].iter().filter(|c| c.abs() > 0.1).count() > 1)
            .collect()),
        state => Err(format!("{state:?}")),
    }
}

/// A CHAMFER TURNED ON AN EDGE LAYS ITS FIRST LEG ON THE OTHER FACE: the top front edge of the block bevelled by legs 1
/// and 3 from its first side (the top, by the axes) leans its bevel to a normal of Z 1 / sqrt 10, turned 3 / sqrt 10;
/// with the top chosen and the second side for the edges not on it, the top front edge measures from the top and the
/// front right upright - on the front and the right, the front first by the axes - lays its first leg on the right, a
/// normal of X 1 / sqrt 10, where the first side alone gives 3 / sqrt 10; an edge turned twice is refused in words.
#[test]
fn a_chamfer_turned_on_an_edge_lays_its_first_leg_on_the_other_face() {
    let ten = 10.0_f64.sqrt();
    let leaning = |normals: &[Vec3], along: fn(&Vec3) -> f64, other: fn(&Vec3) -> f64, want: f64| {
        normals.iter().any(|n| other(n).abs() < 1e-6 && (along(n) - want).abs() < 1e-6)
    };
    let z = |n: &Vec3| n.z;
    let x = |n: &Vec3| n.x;
    let no_x = |n: &Vec3| n.x;
    let no_z = |n: &Vec3| n.z;
    let asked = turned_bevels(TurnCase::AsAsked).expect("the bevel as asked");
    assert!(leaning(&asked, z, no_x, 1.0 / ten), "as asked: {asked:?}");
    let turned = turned_bevels(TurnCase::Turned).expect("the bevel turned");
    assert!(leaning(&turned, z, no_x, 3.0 / ten), "turned: {turned:?}");
    let chosen = turned_bevels(TurnCase::FaceAndSecond).expect("the bevels from the top");
    assert!(leaning(&chosen, z, no_x, 1.0 / ten), "the top front edge from the top: {chosen:?}");
    assert!(leaning(&chosen, x, no_z, 1.0 / ten), "the upright from its second side: {chosen:?}");
    let twice = turned_bevels(TurnCase::TurnedTwice);
    assert!(twice.as_ref().is_err_and(|said| said.contains("rebuild-edge-turned-twice")), "turned twice: {twice:?}");
}
