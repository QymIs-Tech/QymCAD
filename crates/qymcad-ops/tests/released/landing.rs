//! A BLEND LANDS ON THE EDGE OF A STEP: every way of blending an edge against every way of landing on the boundary.
//! OCCT degenerates exactly there - a chamfer of 4 on an edge 4 from a step was refused while 3.99999 built - and a
//! person drawing to a dimension lands there on purpose. The oracle of a cell: the node is built, the volume is the one
//! computed by hand, the face eaten whole leaves the faces of a clean result, and a rounding R1 beside it builds.
//! A cut or a boss lands flush with a face of the block it meets alike: the faces of the clean result, its volume, one
//! body, and a rounding R1 after it. A node keeps what
//! its rebuild said of it - a warning beside a blend built a hair short, the reason of a cut that took nothing - through
//! saving and opening, said before any rebuild.

use qymcad_doc::{
    ChamferFeature, ChamferReference, ChamferSize, Combine, Extent, FaceOfPair, FeatureKind, FilletFeature, Id, Node,
    Target, TopoRef, Value, VertexRadius,
};
use qymcad_math::{Point2, Vec2, Vec3};

use crate::bench::{Bench, Block, Rect};
use crate::kit::{Came, Leg, contours_of, lines, make, prism};

/// The length of the bar along Z.
const LENGTH: f64 = 20.0;

/// The width of the upper step: a leg of this on the top of the step reaches the edge where it goes down.
const STEP: f64 = 4.0;

/// The bar: an L of 30 x 6 with a step of 4 x 4 on its left end, 20 long.
const BAR_VOLUME: f64 = (30.0 * 6.0 + STEP * 4.0) * LENGTH;

/// The faces of the bar: six sides of the section and two ends.
const BAR_FACES: usize = 8;

/// The corners of the section of the bar, in order round it.
const SECTION: [Point2; 6] = [
    Point2 { x: 0.0, y: 0.0 },
    Point2 { x: 30.0, y: 0.0 },
    Point2 { x: 30.0, y: 6.0 },
    Point2 { x: STEP, y: 6.0 },
    Point2 { x: STEP, y: 10.0 },
    Point2 { x: 0.0, y: 10.0 },
];

/// The bar laid on a bench of its own: its node.
fn stepped_bar(bench: &mut Bench) -> Id<Node> {
    let sketch = bench.sketch();
    let legs: Vec<Leg> =
        (0..SECTION.len()).map(|k| Leg { from: SECTION[k], to: SECTION[(k + 1) % SECTION.len()] }).collect();
    let _sides = lines(bench, sketch, &legs);
    let bar = bench.prism(sketch, Extent::Length { value: Value::literal(LENGTH) }, Combine::Add(Target::PartBody));
    bench.settle();
    bar
}

/// The edge of the body of `node` running along Z through `at`.
fn edge_along_z(bench: &Bench, node: Id<Node>, at: Point2) -> Option<qymcad_doc::NameId> {
    bench
        .body(node)
        .lines
        .iter()
        .find(|line| {
            line.points.iter().all(|p| (p.x - at.x).abs() < 1e-3 && (p.y - at.y).abs() < 1e-3)
                && line.points.iter().any(|p| p.z > 1.0)
        })
        .map(|line| line.name)
}

/// A way of blending the edge of the bar at (0, 10): what the person picks in the tool.
#[derive(Clone, Copy, Debug)]
enum Blend {
    /// One setback on both faces.
    Chamfer,
    /// A setback on each face, both the size.
    ChamferTwoLegs,
    /// A setback of the size at 45 deg.
    ChamferLegAndAngle,
    /// A rounding of one radius.
    Fillet,
    /// A rounding with its radius set again at both ends of the edge.
    FilletAtVertices,
}

/// Every way of blending.
const BLENDS: [Blend; 5] =
    [Blend::Chamfer, Blend::ChamferTwoLegs, Blend::ChamferLegAndAngle, Blend::Fillet, Blend::FilletAtVertices];

impl Blend {
    /// The node of this blend of `edge` of the body of `bar` by `size`.
    fn spec(self, bench: &Bench, bar: Id<Node>, size: f64) -> FeatureKind {
        let edge = edge_along_z(bench, bar, Point2 { x: 0.0, y: 10.0 }).expect("the edge at (0, 10)");
        let edges = TopoRef::picks(vec![bench.pick(bar, edge)]);
        let source = Bench::body_ref(bar);
        let chamfer = |size: ChamferSize| {
            FeatureKind::Chamfer(ChamferFeature {
                source,
                edges: edges.clone(),
                size,
                reference: ChamferReference {
                    face: None,
                    otherwise: FaceOfPair::First,
                    order: qymcad_doc::LegOrder::Axes,
                    turned: Vec::new(),
                },
                reach: qymcad_doc::EdgeReach::TangentChain,
                corner: qymcad_doc::ChamferCorner::Flat,
                overflow: qymcad_doc::BlendOverflow::KeepEdge,
                edge_sizes: Vec::new(),
                edge_spans: Vec::new(),
                partial: qymcad_doc::FilletPartial::Whole,
                counted_from: Vec::new(),
            })
        };
        let at_vertices = match self {
            Blend::FilletAtVertices => bench
                .body(bar)
                .vertices
                .iter()
                .filter(|v| v.at.x.abs() < 1e-3 && (v.at.y - 10.0).abs() < 1e-3)
                .map(|v| VertexRadius { vertex: TopoRef::one(bench.pick(bar, v.name)), radius: Value::literal(size) })
                .collect(),
            Blend::Chamfer | Blend::ChamferTwoLegs | Blend::ChamferLegAndAngle | Blend::Fillet => Vec::new(),
        };
        if matches!(self, Blend::FilletAtVertices) {
            assert_eq!(at_vertices.len(), 2, "GUARD: both ends of the edge at (0, 10) are vertices of the bar");
        }
        match self {
            Blend::Chamfer => chamfer(ChamferSize::Symmetric { distance: Value::literal(size) }),
            Blend::ChamferTwoLegs => {
                chamfer(ChamferSize::TwoDistances { first: Value::literal(size), second: Value::literal(size) })
            }
            Blend::ChamferLegAndAngle => {
                chamfer(ChamferSize::DistanceAngle { distance: Value::literal(size), angle: Value::literal(45.0) })
            }
            Blend::Fillet | Blend::FilletAtVertices => FeatureKind::Fillet(FilletFeature {
                legs: qymcad_doc::FilletLegs::Equal,
                counted_from: Vec::new(),
                edge_spans: Vec::new(),
                partial: qymcad_doc::FilletPartial::Whole,
                source,
                edges,
                radius: Value::literal(size),
                at_vertices,
                edge_radii: Vec::new(),
                along: Vec::new(),
                transition: qymcad_doc::FilletTransition::Smooth,
                reach: qymcad_doc::EdgeReach::TangentChain,
                corner: qymcad_doc::FilletCorner::Ball,
                by: qymcad_doc::FilletBy::Radius,
                section: qymcad_doc::FilletSection::Circular,
                tangency: Value::literal(1.0),
                overflow: qymcad_doc::BlendOverflow::KeepEdge,
            }),
        }
    }

    /// The area of the section this blend takes off a square edge by `size`.
    fn taken(self, size: f64) -> f64 {
        match self {
            Blend::Chamfer | Blend::ChamferTwoLegs | Blend::ChamferLegAndAngle => size * size / 2.0,
            Blend::Fillet | Blend::FilletAtVertices => size * size * (1.0 - std::f64::consts::FRAC_PI_4),
        }
    }
}

/// How the blend lands on the top of the step.
#[derive(Clone, Copy, Debug)]
enum Landing {
    /// Well inside the face: the control.
    Inside,
    /// Exactly to the edge: the top of the step eaten whole, the blend face in its place.
    ToTheEdge,
    /// A strip of 1e-6 left: a real face, narrower than anything a person draws.
    JustShort,
}

impl Landing {
    /// The size of the blend.
    fn size(self) -> f64 {
        match self {
            Landing::Inside => 3.0,
            Landing::ToTheEdge => STEP,
            Landing::JustShort => STEP - 1e-6,
        }
    }
}

#[test]
fn a_blend_lands_on_the_edge_of_a_step() {
    let mut faults = Vec::new();
    for blend in BLENDS {
        for landing in [Landing::Inside, Landing::ToTheEdge, Landing::JustShort] {
            let cell = format!("{blend:?} {} ({landing:?})", landing.size());
            let mut bench = Bench::new(&format!("ported-landing-{blend:?}-{landing:?}"));
            let bar = stepped_bar(&mut bench);
            let spec = blend.spec(&bench, bar, landing.size());
            let held = match make(&mut bench, spec) {
                Came::Built(held) => held,
                Came::Refused(why) => {
                    faults.push(format!("{cell}: refused - {why}"));
                    continue;
                }
            };
            let want = BAR_VOLUME - blend.taken(landing.size()) * LENGTH;
            if (held.volume - want).abs() > 1e-3 * want {
                faults.push(format!("{cell}: volume {:.4}, wanted {want:.4}", held.volume));
            }
            if matches!(landing, Landing::ToTheEdge) && held.faces != BAR_FACES {
                faults.push(format!("{cell}: {} faces, the clean result has {BAR_FACES}", held.faces));
            }
            let node = bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the blend");
            let Some(next) = edge_along_z(&bench, node, Point2 { x: STEP, y: 6.0 }) else {
                faults.push(format!("{cell}: no edge at ({STEP}, 6) to round next"));
                continue;
            };
            let beside = FeatureKind::Fillet(FilletFeature {
                legs: qymcad_doc::FilletLegs::Equal,
                counted_from: Vec::new(),
                edge_spans: Vec::new(),
                partial: qymcad_doc::FilletPartial::Whole,
                source: Bench::body_ref(node),
                edges: TopoRef::picks(vec![bench.pick(node, next)]),
                radius: Value::literal(1.0),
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
            });
            if let Came::Refused(why) = make(&mut bench, beside) {
                faults.push(format!("{cell}: the rounding R1 beside it refused - {why}"));
            }
        }
    }
    assert!(faults.is_empty(), "a blend landing on the edge of a step:\n{}", faults.join("\n"));
}

/// The block every flush tool meets: 40 x 30 x 10 about the origin, standing on the XY plane.
const BLOCK: Block = Block {
    size: Vec3 { x: 40.0, y: 30.0, z: 10.0 },
    // a box primitive stands on XY about where it is put
    at: Vec3::ZERO,
    combine: Combine::NewBody,
};

/// Its volume, mm^3.
const BLOCK_VOLUME: f64 = 40.0 * 30.0 * 10.0;

/// Which way a tool from the bottom of the block goes.
#[derive(Clone, Copy, Debug)]
enum Goes {
    /// Up into the block, cutting.
    Cut,
    /// Down from its bottom, adding.
    Boss,
}

impl Goes {
    /// The length of a prism going this way `height` from the bottom: up is the side of a positive length.
    fn length(self, height: f64) -> f64 {
        match self {
            Goes::Cut => height,
            Goes::Boss => -height,
        }
    }

    /// How the prism meets the block.
    fn combine(self) -> Combine {
        match self {
            Goes::Cut => Combine::Cut(Target::PartBody),
            Goes::Boss => Combine::Add(Target::PartBody),
        }
    }
}

/// A square of 10 drawn on the bottom of the block and pushed `height` the way it goes, and the clean result.
struct Flush {
    name: &'static str,
    tool: Rect,
    height: f64,
    goes: Goes,
    volume: f64,
    faces: usize,
}

/// The square of 10 about `centre`.
const fn square_at(centre: Point2) -> Rect {
    Rect { centre, half: Vec2 { x: 5.0, y: 5.0 } }
}

const FLUSH: [Flush; 6] = [
    // as deep as the block is thick: a hole right through, its far end flush with the top
    Flush {
        name: "a pocket exactly as deep as the block",
        tool: square_at(Point2 { x: 0.0, y: 0.0 }),
        height: 10.0,
        goes: Goes::Cut,
        volume: BLOCK_VOLUME - 1000.0,
        faces: 10,
    },
    // one side of the slot on the front face of the block: the front split in two, three walls of the slot
    Flush {
        name: "a slot through, flush with the front",
        tool: square_at(Point2 { x: 0.0, y: -10.0 }),
        height: 10.0,
        goes: Goes::Cut,
        volume: BLOCK_VOLUME - 1000.0,
        faces: 10,
    },
    // two sides on the faces of the corner: a step 5 high in the corner
    Flush {
        name: "a step flush in the corner",
        tool: square_at(Point2 { x: 15.0, y: 10.0 }),
        height: 5.0,
        goes: Goes::Cut,
        volume: BLOCK_VOLUME - 500.0,
        faces: 9,
    },
    // a boss standing on the bottom face: it touches the block along a face and joins it
    Flush {
        name: "a boss touching the bottom",
        tool: square_at(Point2 { x: 0.0, y: 0.0 }),
        height: 5.0,
        goes: Goes::Boss,
        volume: BLOCK_VOLUME + 500.0,
        faces: 11,
    },
    // a boss whose front is the front of the block carried down: the two fronts one face
    Flush {
        name: "a boss flush with the front",
        tool: square_at(Point2 { x: 0.0, y: -10.0 }),
        height: 5.0,
        goes: Goes::Boss,
        volume: BLOCK_VOLUME + 500.0,
        faces: 10,
    },
    // a boss 1e-6 short of the front: its front a face of its own, 1e-6 behind that of the block
    Flush {
        name: "a boss 1e-6 short of the front",
        tool: Rect { centre: Point2 { x: 0.0, y: -10.0 + 0.5e-6 }, half: Vec2 { x: 5.0, y: 5.0 - 0.5e-6 } },
        height: 5.0,
        goes: Goes::Boss,
        volume: BLOCK_VOLUME + 500.0,
        faces: 11,
    },
];

#[test]
fn a_cut_or_a_boss_lands_flush() {
    let mut faults = Vec::new();
    for row in &FLUSH {
        let mut bench = Bench::new("ported-landing-flush");
        let _block = bench.box_primitive(BLOCK);
        let sketch = bench.sketch();
        bench.rect(sketch, row.tool);
        let extent = Extent::Length { value: Value::literal(row.goes.length(row.height)) };
        let spec = prism(contours_of(&bench, sketch), extent, row.goes.combine());
        let held = match make(&mut bench, spec) {
            Came::Built(held) => held,
            Came::Refused(why) => {
                faults.push(format!("{}: refused - {why}", row.name));
                continue;
            }
        };
        if (held.volume - row.volume).abs() > 1e-3 {
            faults.push(format!("{}: volume {:.6}, wanted {:.6}", row.name, held.volume, row.volume));
        }
        if held.bodies != 1 {
            faults.push(format!("{}: {} bodies, a part is one", row.name, held.bodies));
        }
        if held.faces != row.faces {
            faults.push(format!("{}: {} faces, the clean result has {}", row.name, held.faces, row.faces));
        }
        let node = bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the tool");
        let Some(next) = edge_along_z(&bench, node, Point2 { x: -20.0, y: -15.0 }) else {
            faults.push(format!("{}: no edge at (-20, -15) to round next", row.name));
            continue;
        };
        let after = FeatureKind::Fillet(FilletFeature {
            legs: qymcad_doc::FilletLegs::Equal,
            counted_from: Vec::new(),
            edge_spans: Vec::new(),
            partial: qymcad_doc::FilletPartial::Whole,
            source: Bench::body_ref(node),
            edges: TopoRef::picks(vec![bench.pick(node, next)]),
            radius: Value::literal(1.0),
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
        });
        if let Came::Refused(why) = make(&mut bench, after) {
            faults.push(format!("{}: the rounding R1 after it refused - {why}", row.name));
        }
    }
    assert!(faults.is_empty(), "cuts and bosses flush:\n{}", faults.join("\n"));
}

/// What the rebuild said of every node of `bench`: its notes and, for a node that failed, its refusal, in words.
fn said_of_nodes(bench: &Bench) -> Vec<String> {
    let read = bench.session.read();
    let derived = read.derived();
    let mut said: Vec<String> = derived
        .nodes()
        .iter()
        .filter(|(_, node)| !node.notes.is_empty())
        .map(|(id, node)| format!("{}: {:?}", id.raw(), node.notes))
        .collect();
    said.extend(derived.report().failed.iter().map(|f| format!("{}: {:?}", f.node.raw(), f.refusal)));
    said.sort();
    said
}

#[test]
fn a_node_keeps_what_its_rebuild_said_through_saving_and_opening() {
    let mut bench = Bench::new("ported-landing-kept-words");
    // the four top edges of a cube of 10 rounded R5 meet at its corners, which the exact construction of a limiting
    // blend does not take: the rounding is built a hair short and says so
    let cube = bench.box_primitive(Block {
        size: Vec3 { x: 10.0, y: 10.0, z: 10.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let top: Vec<_> = bench
        .body(cube)
        .built
        .edges()
        .iter()
        .filter(|e| (e.start.z - 10.0).abs() < 1e-9 && (e.end.z - 10.0).abs() < 1e-9)
        .map(|e| bench.pick(cube, e.name))
        .collect();
    assert_eq!(top.len(), 4, "GUARD: the top of the cube has four edges");
    let warned = FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(cube),
        edges: TopoRef::picks(top),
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
    });
    let _warned = make(&mut bench, warned);
    // a square far off the bar cut 5 into it: it takes nothing and the node goes red with its reason
    let far = bench.sketch();
    bench.rect(far, Rect { centre: Point2 { x: 500.0, y: 500.0 }, half: Vec2 { x: 2.0, y: 2.0 } });
    let missed =
        prism(contours_of(&bench, far), Extent::Length { value: Value::literal(5.0) }, Combine::Cut(Target::PartBody));
    let _missed = make(&mut bench, missed);
    let before = said_of_nodes(&bench);
    assert!(!bench.derived().report().failed.is_empty(), "GUARD: the cut that took nothing is not red");
    assert!(bench.derived().nodes().values().any(|n| !n.notes.is_empty()), "GUARD: no node was warned of: {before:?}");
    let path = bench.folder().join("kept-words.qcad");
    let saved = bench.session.file(qymcad_session::FileRequest::SaveAs(path.clone()));
    assert!(matches!(saved, qymcad_session::FileOutcome::Started(_) | qymcad_session::FileOutcome::Done), "{saved:?}");
    bench.settle();
    let opened = bench.session.file(qymcad_session::FileRequest::Open(path));
    assert!(matches!(opened, qymcad_session::FileOutcome::Started(_)), "the document opens: {opened:?}");
    bench.settle();
    let report = bench.derived().report();
    assert_eq!(report.built, 0, "opening ran {} operations again rather than read the file's cache", report.built);
    assert_eq!(said_of_nodes(&bench), before, "what the rebuild said of the nodes did not come back with the file");
}
