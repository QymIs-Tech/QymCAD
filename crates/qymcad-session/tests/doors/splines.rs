//! A block raised from the region inside a spline loop and a ring raised around it, from the region between that loop
//! and a second one, united with the block: the wall the two share reaches the kernel as one curve both times, and the
//! union builds. A loop is a spline drawn closed, or an open spline whose last node is drawn on its first. Reported
//! behaviour: on a sample whose inner loop was an open spline of 688 nodes with its ends on one point, the union was
//! refused as turned inside out (1 842 103.7 -> -2 068 466.5 mm^3), where the released program builds 1 299 123.7.

use qymcad_curve2::wire::{EdgeShape, ProfileWire, SplineRecord};
use qymcad_doc::{
    AnyId, Combine, ContourRec, EntityRec, EntityUse, Extent, FeatureKind, Id, Node, PrismFeature, SketchRec,
    SplineEnds, Target, Value,
};
use qymcad_kernel_port::Work;
use qymcad_math::Point2;
use qymcad_ops::{DrawShape, OpRequest, Shape, SketchOp, SplineBy, Spot, Ties};
use qymcad_phrase::Said;
use qymcad_rebuild::{BodyKey, body_operation};

use crate::bench::Bench;

/// How a spline loop is drawn.
#[derive(Clone, Copy, Debug)]
enum Drawn {
    /// A spline drawn closed.
    Closed,
    /// An open spline, its last node on its first.
    EndsMet,
}

/// A loop about the origin: a mean radius, the waves on it, how deep they are, how many nodes lay it and how it is
/// drawn.
#[derive(Clone, Copy, Debug)]
struct Wavy {
    radius: f64,
    waves: f64,
    depth: f64,
    nodes: u32,
    drawn: Drawn,
}

impl Wavy {
    /// The nodes, counter-clockwise from the X axis, each once.
    fn points(self) -> Vec<Point2> {
        (0..self.nodes)
            .map(|k| {
                let turn = std::f64::consts::TAU * f64::from(k) / f64::from(self.nodes);
                let r = self.radius + self.depth * (self.waves * turn).sin();
                Point2 { x: r * turn.cos(), y: r * turn.sin() }
            })
            .collect()
    }

    /// The spline as a sketch tool draws it.
    fn spline(self) -> SplineBy {
        let mut nodes: Vec<Spot> = self.points().into_iter().map(Spot::At).collect();
        let ends = match self.drawn {
            Drawn::Closed => SplineEnds::Closed,
            Drawn::EndsMet => {
                nodes.extend(nodes.first().copied());
                SplineEnds::Open
            }
        };
        SplineBy { nodes, ends }
    }

    /// The area of the polygon of the nodes.
    fn area(self) -> f64 {
        qymcad_math::ring_area(&self.points())
    }
}

/// How high the block and the ring are raised.
const BLOCK: f64 = 10.0;
const RING: f64 = 20.0;

/// How far the volume of the union may stand off the areas of the node polygons times the heights: the spline bulges
/// past the chords of its nodes and the mesh of the body cuts inside its curves, measured 0.13 % on these loops.
const AREA_SHARE: f64 = 0.003;

/// The spline `by` drawn in `sketch`.
fn draw(bench: &mut Bench, sketch: Id<SketchRec>, by: SplineBy) -> Id<EntityRec> {
    let draw =
        DrawShape { sketch, shape: Shape::Spline(by), usage: EntityUse::Geometry, ties: Ties::None, under: Vec::new() };
    let made = bench.run(&OpRequest::Sketch(SketchOp::Draw(draw)));
    made.iter().find_map(|id| if let AnyId::Entity(e) = id { Some(*e) } else { None }).expect("a spline made")
}

/// The contour of `sketch` bounded by `curve` alone.
fn contour_of(bench: &Bench, sketch: Id<SketchRec>, curve: Id<EntityRec>) -> Id<ContourRec> {
    let read = bench.session.read();
    let sketch = read.doc().sketch(sketch);
    sketch.and_then(|s| s.contours.iter().find(|c| c.boundary == [curve]).map(|c| c.id)).expect("the contour")
}

/// `contour` raised `height` and united with the body of the part.
fn raise(bench: &mut Bench, contour: Id<ContourRec>, height: f64) -> Id<Node> {
    let prism = PrismFeature {
        faces: Vec::new(),
        profiles: vec![contour],
        extent: Extent::Length { value: Value::literal(height) },
        combine: Combine::Add(Target::PartBody),
    };
    bench.feature(FeatureKind::Prism(prism))
}

/// The wires node `node` hands the kernel, when it raises a prism.
fn wires(bench: &Bench, node: Id<Node>) -> Vec<ProfileWire> {
    let read = bench.session.read();
    let Ok(Some(op)) = body_operation(read.state(), read.derived(), node) else { return Vec::new() };
    if let Work::Prism(ask) = op.work { ask.profiles.regions } else { Vec::new() }
}

/// Which loops of a wire are read.
#[derive(Clone, Copy)]
enum Loops {
    /// The outer loop.
    Outer,
    /// The holes.
    Holes,
}

/// The spline records of the loops `which` of `wires`.
fn splines(wires: &[ProfileWire], which: Loops) -> Vec<SplineRecord> {
    let loops = wires.iter().flat_map(|w| match which {
        Loops::Outer => vec![w.outer().clone()],
        Loops::Holes => w.holes().to_vec(),
    });
    loops
        .flat_map(|l| l.edges)
        .filter_map(|e| if let EdgeShape::Spline(s) = e.shape { Some(s) } else { None })
        .collect()
}

/// One case: the loop the block is raised inside, and the loop the ring around it reaches to.
#[derive(Clone, Copy)]
struct Case {
    inner: Wavy,
    outer: Wavy,
}

/// What is wrong with the union of a block inside the inner loop of `case` and the ring around it, if anything.
fn wrong_with(case: Case) -> Option<String> {
    let Case { inner, outer } = case;
    let mut bench = Bench::new(&format!("splines-{:?}-{:?}", inner.drawn, outer.drawn));
    let sketch = bench.sketch();
    let inner_curve = draw(&mut bench, sketch, inner.spline());
    let outer_curve = draw(&mut bench, sketch, outer.spline());
    let block = contour_of(&bench, sketch, inner_curve);
    let ring = contour_of(&bench, sketch, outer_curve);
    let block_node = raise(&mut bench, block, BLOCK);
    let union = raise(&mut bench, ring, RING);
    bench.settle();
    let case = format!("inner {:?}, outer {:?}", inner.drawn, outer.drawn);
    let wall_of_block = splines(&wires(&bench, block_node), Loops::Outer);
    let wall_of_ring = splines(&wires(&bench, union), Loops::Holes);
    if wall_of_block.is_empty() || wall_of_block != wall_of_ring {
        let differ = |a: &[SplineRecord], b: &[SplineRecord]| {
            let knots = |r: &[SplineRecord]| r.iter().flat_map(|s| s.knots.clone()).collect::<Vec<f64>>();
            knots(a).iter().zip(knots(b)).filter(|(x, y)| x.to_bits() != y.to_bits()).count()
        };
        return Some(format!(
            "{case}: the shared wall reaches the kernel as two curves ({} knots differ, closure {:?} and {:?})",
            differ(&wall_of_block, &wall_of_ring),
            wall_of_block.first().map(|s| s.closure),
            wall_of_ring.first().map(|s| s.closure),
        ));
    }
    let read = bench.session.read();
    let derived = read.derived();
    if let Some(failed) = derived.report().failed.first() {
        return Some(format!("{case}: node {:?} refused: {:?}", failed.node, failed.refusal.phrase()));
    }
    let wanted = inner.area() * BLOCK + (outer.area() - inner.area()) * RING;
    let now = derived.body(BodyKey::own(union)).map_or(0.0, |b| b.built.mesh().volume());
    ((now - wanted).abs() > AREA_SHARE * wanted)
        .then(|| format!("{case}: the union is {now:.1} mm^3, the node polygons give {wanted:.1}"))
}

#[test]
fn a_ring_around_a_block_of_a_spline_loop_unites_with_it() {
    let inner = |drawn| Wavy { radius: 60.0, waves: 5.0, depth: 6.0, nodes: 690, drawn };
    let outer = |drawn| Wavy { radius: 100.0, waves: 3.0, depth: 8.0, nodes: 88, drawn };
    let cases = [
        Case { inner: inner(Drawn::Closed), outer: outer(Drawn::Closed) },
        Case { inner: inner(Drawn::EndsMet), outer: outer(Drawn::Closed) },
        Case { inner: inner(Drawn::Closed), outer: outer(Drawn::EndsMet) },
        Case { inner: inner(Drawn::EndsMet), outer: outer(Drawn::EndsMet) },
    ];
    let wrong: Vec<String> = cases.into_iter().filter_map(wrong_with).collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
