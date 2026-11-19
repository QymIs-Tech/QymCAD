//! The regions one set of curves cuts are told apart: a circle cut by a chord is two pieces bounded by the same two
//! curves, and a node extruding one of them extrudes that piece - as built, after the sketch is edited elsewhere, after
//! the curves are moved together, and after the document is saved and opened again.

use core::f64::consts::PI;

use qymcad_doc::{
    Combine, ContourRec, EntityUse, Extent, FeatureKind, Id, LaidCurves, Node, PrismFeature, SketchRec, Target, Value,
};
use qymcad_math::{Box3, Point2, Vec2};
use qymcad_ops::{DrawShape, ItemTransform, LineBy, OpRequest, Shape, SketchOp, Spot, Ties, TransformItems};
use qymcad_rebuild::BodyKey;
use qymcad_session::{FileOutcome, FileRequest};

use crate::bench::{Bench, Circle, Rect};

/// The radius of the circle, in mm.
const RADIUS: f64 = 10.0;

/// How far the chord stands from the centre of the circle, in mm.
const CHORD: f64 = 4.0;

/// How far a measured area may stand off the exact one: the share of a tessellated round wall, measured under 0.2 %
/// on these pieces at the normal quality.
const SLACK: f64 = 0.01;

/// The height the first node extrudes its piece to, in mm.
const FIRST_HEIGHT: f64 = 5.0;

/// The height the second node extrudes its piece to, in mm: another than the first, so the volume after the second
/// node tells its piece from the first.
const SECOND_HEIGHT: f64 = 10.0;

/// The area of the smaller piece the chord cuts off the circle, in mm^2.
fn small_piece() -> f64 {
    RADIUS * RADIUS * (CHORD / RADIUS).acos() - CHORD * (RADIUS * RADIUS - CHORD * CHORD).sqrt()
}

/// The line `run` drawn in `sketch`.
fn line(bench: &mut Bench, sketch: Id<SketchRec>, run: LineBy) {
    let draw =
        DrawShape { sketch, shape: Shape::Line(run), usage: EntityUse::Geometry, ties: Ties::None, under: Vec::new() };
    let _made = bench.run(&OpRequest::Sketch(SketchOp::Draw(draw)));
}

/// A node extruding `profile` alone `height` up, united with the body of the part.
fn extrude(bench: &mut Bench, profile: Id<ContourRec>, height: f64) -> Id<Node> {
    let prism = PrismFeature {
        faces: Vec::new(),
        profiles: vec![profile],
        extent: Extent::Length { value: Value::literal(height) },
        combine: Combine::Add(Target::PartBody),
    };
    bench.feature(FeatureKind::Prism(prism))
}

/// The two nodes, the first extruding one piece, the second the other.
#[derive(Clone, Copy, Debug)]
struct Nodes {
    first: Id<Node>,
    second: Id<Node>,
}

/// The area of the piece each node extruded, read off the volumes of the bodies as built.
#[derive(Clone, Copy, Debug)]
struct Pieces {
    first: f64,
    second: f64,
}

/// The areas of the pieces as the bodies of `nodes` now stand.
fn pieces(bench: &Bench, nodes: Nodes) -> Pieces {
    let read = bench.session.read();
    let derived = read.derived();
    let volume = |node| derived.body(BodyKey::own(node)).map_or(f64::NAN, |b| b.built.mesh().volume());
    let after_first = volume(nodes.first);
    let after_second = volume(nodes.second);
    Pieces { first: after_first / FIRST_HEIGHT, second: (after_second - after_first) / SECOND_HEIGHT }
}

impl Pieces {
    /// Whether each piece is the piece of `want` within [`SLACK`].
    fn near(self, want: Pieces) -> bool {
        let close = |found: f64, wanted: f64| (found - wanted).abs() <= SLACK * wanted;
        close(self.first, want.first) && close(self.second, want.second)
    }
}

#[test]
fn each_piece_a_chord_cuts_off_a_circle_is_extruded_by_its_own_node_after_an_edit_and_after_opening() {
    let mut bench = Bench::new("pieces");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: RADIUS });
    let at = |x: f64, y: f64| Spot::At(Point2 { x, y });
    line(&mut bench, sketch, LineBy { from: at(CHORD, -1.5 * RADIUS), to: at(CHORD, 1.5 * RADIUS) });
    let contours: Vec<Id<ContourRec>> =
        bench.session.read().doc().sketch(sketch).map(|s| s.contours.ids().collect()).expect("the sketch");
    let [one, other] = contours.as_slice() else { panic!("two pieces: {contours:?}") };
    let nodes =
        Nodes { first: extrude(&mut bench, *one, FIRST_HEIGHT), second: extrude(&mut bench, *other, SECOND_HEIGHT) };
    bench.settle();
    let small = small_piece();
    let large = PI * RADIUS * RADIUS - small;
    let mut wrong = Vec::new();
    let built = pieces(&bench, nodes);
    let apart =
        built.near(Pieces { first: small, second: large }) || built.near(Pieces { first: large, second: small });
    if !apart {
        wrong.push(format!("built: the pieces are {built:?} mm^2, not one of {small:.3} and one of {large:.3}"));
    }
    line(&mut bench, sketch, LineBy { from: at(30.0, 30.0), to: at(40.0, 30.0) });
    bench.settle();
    let edited = pieces(&bench, nodes);
    if !edited.near(built) {
        wrong.push(format!("a line drawn apart: the pieces went from {built:?} to {edited:?} mm^2"));
    }
    let path = bench.folder().join("pieces.qcad");
    let saved = bench.session.file(FileRequest::SaveAs(path.clone()));
    assert!(matches!(saved, FileOutcome::Done | FileOutcome::Started(_)), "{saved:?}, said {:?}", bench.said());
    bench.settle();
    assert!(matches!(bench.session.file(FileRequest::Open(path)), FileOutcome::Started(_)), "said {:?}", bench.said());
    bench.settle();
    let opened = pieces(&bench, nodes);
    if !opened.near(built) {
        wrong.push(format!("saved and opened: the pieces went from {built:?} to {opened:?} mm^2"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The x of the middle of the body `node` makes, as derived now.
fn middle_x(bench: &Bench, node: Id<Node>) -> f64 {
    let read = bench.session.read();
    let body = read.derived().body(BodyKey::own(node)).expect("the body is derived");
    match body.built.mesh().bounds() {
        Box3::Spanned(span) => f64::midpoint(span.min.x, span.max.x),
        Box3::Empty => f64::NAN,
    }
}

#[test]
fn the_halves_a_diameter_cuts_off_a_circle_keep_their_nodes_when_the_curves_are_moved_together() {
    let mut bench = Bench::new("halves-moved");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: RADIUS });
    let at = |x: f64, y: f64| Spot::At(Point2 { x, y });
    line(&mut bench, sketch, LineBy { from: at(0.0, -1.5 * RADIUS), to: at(0.0, 1.5 * RADIUS) });
    let contours: Vec<Id<ContourRec>> =
        bench.session.read().doc().sketch(sketch).map(|s| s.contours.ids().collect()).expect("the sketch");
    let [one, other] = contours.as_slice() else { panic!("two halves: {contours:?}") };
    let nodes =
        Nodes { first: extrude(&mut bench, *one, FIRST_HEIGHT), second: extrude(&mut bench, *other, SECOND_HEIGHT) };
    bench.settle();
    let half = PI * RADIUS * RADIUS / 2.0;
    let mut wrong = Vec::new();
    let built = pieces(&bench, nodes);
    if !built.near(Pieces { first: half, second: half }) {
        wrong.push(format!("built: the halves are {built:?} mm^2, not two of {half:.3}"));
    }
    let right = middle_x(&bench, nodes.first) > 0.0;
    let shift = 3.0 * RADIUS;
    let entities = bench.session.read().doc().sketch(sketch).map(|s| s.entities.ids().collect()).expect("the sketch");
    let how = ItemTransform::Move { by: Vec2 { x: shift, y: 0.0 } };
    let _moved = bench.run(&OpRequest::Sketch(SketchOp::Transform(TransformItems {
        sketch,
        entities,
        texts: Vec::new(),
        points: Vec::new(),
        how,
    })));
    bench.settle();
    let moved = pieces(&bench, nodes);
    if !moved.near(Pieces { first: half, second: half }) {
        wrong.push(format!("moved: the halves are {moved:?} mm^2, not two of {half:.3}"));
    }
    if (middle_x(&bench, nodes.first) > shift) != right {
        let side = if right { "right" } else { "left" };
        wrong.push(format!("moved by {shift} mm: the first node no longer extrudes the {side} half"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A NODE FOLLOWS ITS LOOP WHEN THE LOOPS SWAP PLACES: two squares of 20, one at 0..20 and one at 40..60 along X, the
/// first alone pushed up 10. Every curve moved 40 along X - the first square now where the second stood, the second
/// further on - the body stands at 40..60, 4000 mm^3: the node holds the loop it was made from, not the place it was
/// made at.
#[test]
fn a_node_follows_its_loop_when_the_loops_swap_places() {
    let mut bench = Bench::new("loops-swap");
    let sketch = bench.sketch();
    for x in [10.0, 50.0] {
        bench.rect(sketch, Rect { centre: Point2 { x, y: 10.0 }, half: Vec2 { x: 10.0, y: 10.0 } });
    }
    let first = {
        let held = bench.sketch_held(sketch);
        held.contours
            .iter()
            .find(|c| {
                held.contour_outline(c, LaidCurves::Nothing).is_some_and(|o| o.contains(Point2 { x: 10.0, y: 10.0 }))
            })
            .map(|c| c.id)
            .expect("the first square")
    };
    let node = extrude(&mut bench, first, 10.0);
    bench.settle();
    let entities = bench.session.read().doc().sketch(sketch).map(|s| s.entities.ids().collect()).expect("the sketch");
    let how = ItemTransform::Move { by: Vec2 { x: 40.0, y: 0.0 } };
    let _moved = bench.run(&OpRequest::Sketch(SketchOp::Transform(TransformItems {
        sketch,
        entities,
        texts: Vec::new(),
        points: Vec::new(),
        how,
    })));
    bench.settle();
    let volume = bench.part_volume(bench.part());
    let middle = middle_x(&bench, node);
    assert!(
        (middle - 50.0).abs() < 1e-6 && (volume - 4000.0).abs() < 1e-6,
        "moved 40, the body stands about x = {middle}, {volume} mm^3, not at 40..60 of 4000"
    );
}
