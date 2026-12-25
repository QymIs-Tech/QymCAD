//! A PROJECTED CURVE IS OF THE KIND ITS EDGE HAS NOW: an edge seen at another angle or drawn anew, that is a circle no
//! more but an ellipse, a line no more but a spline, or a spline through another number of nodes, is laid again under
//! the id of its curve, and what is tied to the curve is tied to it as it is now, or let go and named.
//! Reported behaviour: a projected curve whose edge changed kind stayed where the last edit of the sketch left it.

use std::collections::BTreeSet;

use qymcad_curve2::Curve;
use qymcad_doc::{
    BasePlane, ConstraintKind, ConstraintRec, CurveRef, DatumNumber, DatumValue, EntityKind, EntityRec, EntityUse, Id,
    LinePoints, Node, OffsetBase, PlaneRec, ProjectionFollow, SketchPointRec, SketchRec, SplineEnds, TopoRef, Turning,
    ValueInput, ValueKey,
};
use qymcad_math::{Point2, tol};
use qymcad_ops::{
    AddConstraint, ArcBy, CircleBy, EdgeRef, HeldTie, LineBy, OpRequest, PlacePoints, PointPlace, ProjSource,
    ProjectInto, Shape, SketchOp, SketchSeat, SplineBy, Spot,
};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Circle, curves, datum, plane_from, plane_made, points};

/// How high the bodies stand: the edge projected is the one at their top.
const HIGH: f64 = 10.0;

/// The kind of a curve, a spline by the number of its nodes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Line,
    Arc,
    Circle,
    Ellipse,
    EllipseArc,
    Spline { nodes: usize },
}

/// The kind of a stored curve.
fn kind_of(kind: &EntityKind) -> Kind {
    match kind {
        EntityKind::Line(_) => Kind::Line,
        EntityKind::Arc(_) => Kind::Arc,
        EntityKind::Circle { .. } => Kind::Circle,
        EntityKind::Ellipse { span: None, .. } => Kind::Ellipse,
        EntityKind::Ellipse { span: Some(_), .. } => Kind::EllipseArc,
        EntityKind::Spline { nodes, .. } => Kind::Spline { nodes: nodes.len() },
    }
}

/// The edge projected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    /// The whole circle of a cylinder.
    Circle,
    /// The arc of half a cylinder on a block.
    Arc,
    /// The spline over a block.
    Spline,
}

/// The heights of the three inner nodes of the spline over the block.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bend {
    left: f64,
    middle: f64,
    right: f64,
}

/// All three on the line of the ends: the edge is straight.
const FLAT: Bend = Bend { left: 0.0, middle: 0.0, right: 0.0 };
/// A gentle bow, laid through few nodes.
const GENTLE: Bend = Bend { left: 0.3, middle: 0.4, right: 0.3 };
/// Another gentle bow, laid through as many nodes: only their places and tangents differ.
const GENTLE_TOO: Bend = Bend { left: 0.2, middle: 0.5, right: 0.4 };
/// A deep wave, laid through more nodes than a gentle bow.
const WAVY: Bend = Bend { left: 14.0, middle: 1.0, right: 16.0 };

/// A body, the plane its top edge is projected onto, and the sketch there.
struct Scene {
    bench: Bench,
    sketch: Id<SketchRec>,
    plane: Id<PlaneRec>,
    base: Id<SketchRec>,
    /// The inner nodes of the spline over the block, left to right; empty for the other edges.
    inner: Vec<Id<SketchPointRec>>,
    /// The curve laid of the edge.
    curve: Id<EntityRec>,
}

/// The top edge of `node` standing the highest along Y: the arc or the spline over the block, the circle alone.
fn upper_edge(bench: &Bench, node: Id<Node>) -> qymcad_doc::NameId {
    let named = bench.edges_at(node, HIGH);
    let lowest = |name: qymcad_doc::NameId| {
        let lines = &bench.body(node).lines;
        let line = lines.iter().find(|line| line.name == name).expect("the edge is drawn");
        line.points.iter().map(|p| p.y).fold(f64::INFINITY, f64::min)
    };
    named.into_iter().max_by(|a, b| lowest(*a).total_cmp(&lowest(*b))).expect("an edge at the top")
}

/// Draws the three sides of the block under the curve that runs from `from` to `to`, on its ends.
fn sides(bench: &mut Bench, sketch: Id<SketchRec>, ends: LinePoints) {
    let below = |x: f64| Spot::At(Point2 { x, y: -10.0 });
    let right = bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(ends.start), to: below(10.0) }));
    let right = points(&right).last().copied().expect("the lower right corner");
    let bottom = bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(right), to: below(-10.0) }));
    let left = points(&bottom).last().copied().expect("the lower left corner");
    let _closed = bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(left), to: Spot::On(ends.end) }));
}

/// The ends of the curve of `sketch` drawn first, from the right one.
fn drawn_ends(bench: &Bench, sketch: Id<SketchRec>, curve: Id<EntityRec>) -> LinePoints {
    let held = bench.sketch_held(sketch);
    let kind = &held.entities.get(curve).expect("the curve drawn").kind;
    let ends = qymcad_ops::ends_of(kind).expect("an open curve");
    LinePoints { start: ends.start, end: ends.end }
}

impl Scene {
    /// The body of `edge` standing on XY, a datum plane 20 over XY, and the top edge projected into a sketch on it,
    /// following its body.
    fn new(name: &str, edge: Edge) -> Scene {
        let mut bench = Bench::new(name);
        let base = bench.sketch_on(SketchSeat::World(BasePlane::Xy));
        let mut inner = Vec::new();
        let at = |x: f64, y: f64| Spot::At(Point2 { x, y });
        match edge {
            Edge::Circle => bench.circle(base, Circle { centre: Point2::ORIGIN, radius: 10.0 }),
            Edge::Arc => {
                let made = bench.draw(
                    base,
                    Shape::Arc(ArcBy::Centre {
                        centre: at(0.0, 0.0),
                        start: at(10.0, 0.0),
                        end: Point2 { x: -10.0, y: 0.0 },
                        turning: Turning::CounterClockwise,
                    }),
                );
                let ends = drawn_ends(&bench, base, curves(&made)[0]);
                sides(&mut bench, base, ends);
            }
            Edge::Spline => {
                let nodes = vec![at(10.0, 0.0), at(5.0, 0.3), at(0.0, 0.4), at(-5.0, 0.3), at(-10.0, 0.0)];
                let made = bench.draw(base, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open }));
                let laid = points(&made);
                inner = vec![laid[3], laid[2], laid[1]];
                let ends = drawn_ends(&bench, base, curves(&made)[0]);
                sides(&mut bench, base, ends);
            }
        }
        let body = bench.extrude(base, HIGH);
        let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 20.0)));
        let plane = plane_made(&made).expect("the datum plane");
        let sketch = bench.sketch_on(SketchSeat::Datum(plane));
        let name = upper_edge(&bench, body);
        let source = ProjSource::Edges(vec![EdgeRef {
            body: Bench::body_ref(body),
            edges: TopoRef::picks(vec![bench.pick(body, name)]),
        }]);
        let made = bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
            sketch,
            source,
            follow: ProjectionFollow::Associative,
            usage: EntityUse::Geometry,
        })));
        bench.settle();
        let curve = curves(&made).first().copied().expect("the edge laid as a curve");
        Scene { bench, sketch, plane, base, inner, curve }
    }

    /// Tilts the plane of the sketch about X to `degrees`, and lets the rebuild land.
    fn tilt(&mut self, degrees: f64) {
        let key = ValueKey::Datum(DatumValue::Plane { datum: self.plane, field: DatumNumber::TiltX });
        let outcome = self.bench.set(key, ValueInput::Literal(degrees));
        assert!(matches!(outcome, OpOutcome::Done { .. }), "tilted to {degrees}: {outcome:?}");
        self.bench.settle();
    }

    /// Bends the spline over the block, and lets the rebuild land.
    fn bend(&mut self, bend: Bend) {
        let to = |x: f64, y: f64| Point2 { x, y };
        let at = [to(-5.0, bend.left), to(0.0, bend.middle), to(5.0, bend.right)];
        let places = self.inner.iter().zip(at).map(|(point, to)| PointPlace { point: *point, to }).collect();
        let sketch = self.base;
        let _placed = self.bench.run(&OpRequest::Sketch(SketchOp::PlacePoints(PlacePoints { sketch, places })));
        self.bench.settle();
    }

    /// The kind the projected curve is stored as, under the id it was laid with.
    fn kind(&self) -> Option<Kind> {
        self.bench.sketch_held(self.sketch).entities.get(self.curve).map(|e| kind_of(&e.kind))
    }

    /// The authored key of the document.
    fn key(&self) -> qymcad_doc::DocKey {
        self.bench.session.read().head().key
    }

    /// Ties `kind` in the sketch of the projection.
    fn tie(&mut self, kind: ConstraintKind) {
        let request = AddConstraint { sketch: self.sketch, kind, if_held: HeldTie::Refused };
        let _tied = self.bench.run(&OpRequest::Sketch(SketchOp::Constrain(request)));
        self.bench.settle();
    }

    /// What stands wrong in the sketch of the projection: the stored curve off the curve its body lays now, a point of
    /// the projection no curve of it stands on, a lone point left behind.
    fn faults(&self) -> Vec<String> {
        let held = self.bench.sketch_held(self.sketch);
        let mut faults = Vec::new();
        let laid = self.bench.derived().sketch(self.sketch).and_then(|s| s.projected.get(&self.curve)).cloned();
        let stored = held.entities.get(self.curve).and_then(|entity| held.curve(entity));
        match (laid, stored) {
            (Some(laid), Some(stored)) => {
                let there = Apart { of: &laid, from: &stored }.farthest();
                let off = there.max(Apart { of: &stored, from: &laid }.farthest());
                if off > 1e-6 {
                    faults.push(format!("the stored curve stands {off} off its edge"));
                }
            }
            (laid, stored) => faults.push(format!("no curve to compare: laid {laid:?}, stored {stored:?}")),
        }
        let foreign = held.projections.iter().any(|projection| {
            let curves = projection.curves.iter().filter_map(|curve| held.entities.get(curve.entity));
            let under: BTreeSet<_> = curves.flat_map(|entity| entity.kind.points()).collect();
            projection.points.iter().copied().collect::<BTreeSet<_>>() != under
        });
        if foreign {
            faults.push("the points of the projection are not those of its curves".to_owned());
        }
        let lone = held
            .points
            .ids()
            .filter(|p| !held.frame.holds(*p) && !held.entities.iter().any(|e| e.kind.stands_on(|on| on == *p)))
            .count();
        if lone > 0 {
            faults.push(format!("{lone} points stand alone"));
        }
        faults
    }
}

/// A curve and the one its places are measured from.
#[derive(Clone, Copy)]
struct Apart<'a> {
    of: &'a Curve,
    from: &'a Curve,
}

impl Apart<'_> {
    /// How far the farthest place of the one stands from the other.
    fn farthest(self) -> f64 {
        self.of.polyline(tol::SAG_MAX).iter().map(|p| self.from.nearest(*p).point.distance(*p)).fold(0.0, f64::max)
    }
}

/// What is done to a scene between two looks at its projected curve.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    /// The plane of the sketch tilted about X, deg.
    Tilt(f64),
    /// The spline over the block bent.
    Bent(Bend),
}

/// What the projected curve is after a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expected {
    /// Of this kind.
    Is(Kind),
    /// A spline, through however many nodes.
    ASpline,
}

/// A change and the kind the projected curve has after it.
#[derive(Clone, Copy, Debug)]
struct Step {
    change: Change,
    kind: Expected,
}

/// An edge and what is done to it, in order.
struct Row {
    edge: Edge,
    steps: Vec<Step>,
}

/// Every kind of edge through every kind it can turn into, and back.
fn table() -> Vec<Row> {
    let tilt = |degrees: f64, kind: Kind| Step { change: Change::Tilt(degrees), kind: Expected::Is(kind) };
    let bent = |bend: Bend, kind: Expected| Step { change: Change::Bent(bend), kind };
    vec![
        Row {
            edge: Edge::Circle,
            steps: vec![
                tilt(30.0, Kind::Ellipse),
                tilt(50.0, Kind::Ellipse),
                tilt(0.0, Kind::Circle),
                tilt(90.0, Kind::Line),
                tilt(30.0, Kind::Ellipse),
                tilt(90.0, Kind::Line),
                tilt(0.0, Kind::Circle),
            ],
        },
        Row {
            edge: Edge::Arc,
            steps: vec![
                tilt(30.0, Kind::EllipseArc),
                tilt(0.0, Kind::Arc),
                tilt(90.0, Kind::Line),
                tilt(30.0, Kind::EllipseArc),
                tilt(90.0, Kind::Line),
                tilt(0.0, Kind::Arc),
            ],
        },
        Row {
            edge: Edge::Spline,
            steps: vec![
                bent(GENTLE_TOO, Expected::ASpline),
                bent(WAVY, Expected::ASpline),
                bent(GENTLE, Expected::ASpline),
                bent(FLAT, Expected::Is(Kind::Line)),
                bent(WAVY, Expected::ASpline),
                bent(FLAT, Expected::Is(Kind::Line)),
            ],
        },
    ]
}

#[test]
fn a_projected_curve_is_of_the_kind_its_edge_has_after_every_change() {
    let mut faults = Vec::new();
    for row in table() {
        let mut scene = Scene::new(&format!("projection-kinds-{:?}", row.edge), row.edge);
        faults.extend(scene.faults().into_iter().map(|fault| format!("GUARD {:?}: {fault}", row.edge)));
        for step in row.steps {
            let before = scene.key();
            match step.change {
                Change::Tilt(degrees) => scene.tilt(degrees),
                Change::Bent(bend) => scene.bend(bend),
            }
            let kind = scene.kind();
            let met = match step.kind {
                Expected::Is(expected) => kind == Some(expected),
                Expected::ASpline => matches!(kind, Some(Kind::Spline { .. })),
            };
            if !met {
                faults.push(format!("{:?} {step:?}: the projected curve is {kind:?}", row.edge));
            }
            faults.extend(scene.faults().into_iter().map(|fault| format!("{:?} {step:?}: {fault}", row.edge)));
            // the curve laid belongs to the change it follows from: one undo takes both back, one redo brings both
            let after = scene.key();
            scene.bench.undo_steps(1);
            if scene.key() != before {
                faults.push(format!("{:?} {step:?}: undone once, the change stands", row.edge));
            }
            scene.bench.redo_steps(1);
            if scene.key() != after {
                faults.push(format!("{:?} {step:?}: redone once, the curve is not as it was laid", row.edge));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_spline_edge_through_another_number_of_nodes_keeps_its_curve_and_the_points_of_its_ends() {
    let mut scene = Scene::new("projection-nodes", Edge::Spline);
    let ends = drawn_ends(&scene.bench, scene.sketch, scene.curve);
    let before = scene.kind();
    scene.bend(WAVY);
    let after = scene.kind();
    assert_ne!(before, after, "GUARD: the wave is laid through another number of nodes than the bow");
    assert_eq!(scene.faults(), Vec::<String>::new());
    assert_eq!(drawn_ends(&scene.bench, scene.sketch, scene.curve), ends, "the ends keep their points");
}

#[test]
fn a_projection_laid_once_more_after_its_edge_changed_kind_has_nothing_to_lay() {
    let mut scene = Scene::new("projection-again", Edge::Circle);
    scene.tilt(30.0);
    assert_eq!(scene.kind(), Some(Kind::Ellipse), "the edge is laid as the ellipse it is seen as");
    let lay = OpRequest::Sketch(SketchOp::LayProjections(qymcad_ops::LayProjections { sketch: scene.sketch }));
    let refusal = scene.bench.refused(&lay);
    let nothing = qymcad_phrase::Phrase::new(qymcad_phrase::key!("sketch-projections-nothing-to-lay"));
    assert_eq!(qymcad_phrase::Said::phrase(&refusal), nothing);
}

/// The constraints of `sketch` that name `point`.
fn ties_on(sketch: &SketchRec, point: Id<SketchPointRec>) -> Vec<ConstraintRec> {
    sketch.constraints.iter().filter(|c| c.kind.ties_point(point)).cloned().collect()
}

/// Whether the session named ties a changed edge let go of, as a warning.
fn warned(bench: &Bench) -> bool {
    bench.said().iter().any(|told| told.starts_with("Warning") && told.contains("session-projection-ties-dropped"))
}

#[test]
fn what_is_tied_to_a_projected_circle_follows_the_ellipse_it_becomes_or_is_let_go_and_named() {
    let mut scene = Scene::new("projection-ties-round", Edge::Circle);
    let held = scene.bench.sketch_held(scene.sketch);
    let centre = held.entities.get(scene.curve).and_then(|e| e.kind.round_centre()).expect("the projected circle");
    let drawn = scene.bench.draw(
        scene.sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2 { x: 1.0, y: 1.0 }), rim: Point2 { x: 9.0, y: 1.0 } }),
    );
    let own = points(&drawn).first().copied().expect("the centre of the circle drawn");
    let line = scene.bench.draw(
        scene.sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 2.0, y: 9.0 }), to: Spot::At(Point2 { x: 3.0, y: 20.0 }) }),
    );
    let start = points(&line).first().copied().expect("the start of the line drawn");
    scene.tie(ConstraintKind::Concentric { first_centre: centre, second_centre: own });
    scene.tie(ConstraintKind::EqualRadius { first_centre: centre, second_centre: own });
    scene.tie(ConstraintKind::PointOnCircle { point: start, centre });
    assert!(!warned(&scene.bench), "GUARD: nothing let go yet");

    scene.tilt(30.0);

    let held = scene.bench.sketch_held(scene.sketch);
    assert_eq!(scene.kind(), Some(Kind::Ellipse));
    let on = ties_on(&held, start);
    assert!(
        on.iter().any(|c| matches!(c.kind, ConstraintKind::PointOnEllipse { point, .. } if point == start)),
        "the point on the circle is on the ellipse: {on:?}"
    );
    let ellipse = held.entities.get(scene.curve).and_then(|e| held.curve(e)).expect("the ellipse");
    let stands = held.point_at(start).expect("the start stands");
    assert!(ellipse.nearest(stands).point.distance(stands) < 1e-6, "the point stands on the ellipse");
    let about = ties_on(&held, own);
    assert!(about.iter().any(|c| matches!(c.kind, ConstraintKind::Concentric { .. })), "still concentric: {about:?}");
    assert!(
        !about.iter().any(|c| matches!(c.kind, ConstraintKind::EqualRadius { .. })),
        "an ellipse has no radius to be equal to: {about:?}"
    );
    assert!(warned(&scene.bench), "the equality let go is named: {:?}", scene.bench.said());
}

#[test]
fn what_is_tied_to_a_projected_line_follows_the_spline_it_becomes_or_is_let_go_and_named() {
    let mut scene = Scene::new("projection-ties-line", Edge::Spline);
    scene.bend(FLAT);
    let ends = drawn_ends(&scene.bench, scene.sketch, scene.curve);
    let made = scene.bench.draw(
        scene.sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 1.0, y: 3.0 }), to: Spot::At(Point2 { x: 6.0, y: 4.0 }) }),
    );
    let drawn = drawn_ends(&scene.bench, scene.sketch, curves(&made)[0]);
    scene.tie(ConstraintKind::PointOnLine { point: drawn.start, line: ends });
    scene.tie(ConstraintKind::Parallel { first: ends, second: drawn });

    scene.bend(WAVY);

    let held = scene.bench.sketch_held(scene.sketch);
    let on = ties_on(&held, drawn.start);
    let curve = CurveRef::Spline { curve: scene.curve };
    assert!(
        on.iter().any(|c| c.kind == ConstraintKind::PointOnCurve { point: drawn.start, curve: curve.clone() }),
        "the point on the line is on the spline: {on:?}"
    );
    assert!(!on.iter().any(|c| matches!(c.kind, ConstraintKind::Parallel { .. })), "no parallel of a spline: {on:?}");
    assert!(warned(&scene.bench), "the parallel let go is named: {:?}", scene.bench.said());
}

#[test]
fn a_projection_that_changes_kind_with_nothing_let_go_says_nothing_of_ties() {
    let mut scene = Scene::new("projection-ties-none", Edge::Circle);
    scene.tilt(30.0);
    scene.tilt(0.0);
    assert!(!warned(&scene.bench), "{:?}", scene.bench.said());
}
