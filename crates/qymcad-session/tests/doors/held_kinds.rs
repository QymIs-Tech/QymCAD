//! EVERY KIND OF SKETCH DRAGGED THROUGH THE HOLD OF ITS GESTURE ENDS AS THE DRAG RUN FRAME BY FRAME: thirty separate
//! lines, arcs, rectangles, circles, hexagons, circles with a tangent line, an array of rectangles tied into one part,
//! and a mixture, each shape drawn by its tool and standing off the constraint it is then given; a point dragged six
//! frames and, again, a drag whose point changes after three frames. Every frame shows the points and the contours of
//! the drag run frame by frame, the points to the bit (`held.rs`), and the contour farthest from the drag keeps its id.
//! A dimension changed between two frames, as a person types it without letting go, is taken by the next frame.
//! A line of a
//! connected grid led across its neighbours and back ends the same way.

use qymcad_doc::{
    AnyId, ConstraintKind, DimLabel, DimMode, DimensionValue, DistanceAxis, EntityKind, EntityRec, Id, LabelAlong,
    LabelStand, LinePoints, RoundSize, SketchPointRec, SketchRec, Turning, ValueInput, ValueKey,
};
use qymcad_math::{Length, Point2, Vec2};
use qymcad_ops::{
    AddConstraint, AddDimension, ArcBy, CircleBy, DragPoints, HeldSize, HeldTie, LineBy, OpRequest, PolygonBy,
    PolygonFit, RectBy, Shape, SketchOp, Spot,
};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::{Bench, curves};
use crate::held::{Drag, Grip, Lead, nearest, twins};

/// A kind of sketch.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Lines,
    Arcs,
    Rectangles,
    Circles,
    Hexagons,
    Tangents,
    Array,
    Mixed,
}

const KINDS: [Kind; 8] = [
    Kind::Lines,
    Kind::Arcs,
    Kind::Rectangles,
    Kind::Circles,
    Kind::Hexagons,
    Kind::Tangents,
    Kind::Array,
    Kind::Mixed,
];

/// How far off its constraints a shape is drawn, deg.
const TILT: f64 = 2.0;

/// The sketch being drawn, and the state of the pseudo-random sequence of [`Kind::Mixed`].
struct Drawing<'b> {
    bench: &'b mut Bench,
    sketch: Id<SketchRec>,
    seed: u64,
}

impl Drawing<'_> {
    /// The next number of the pseudo-random sequence, in `0..n`.
    fn pick(&mut self, n: u64) -> u64 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.seed >> 33) % n
    }

    /// The curves `shape` drew.
    fn draw(&mut self, shape: Shape) -> Vec<Id<EntityRec>> {
        curves(&self.bench.draw(self.sketch, shape))
    }

    /// A constraint laid, left out where the sketch holds it already.
    fn tie(&mut self, kind: ConstraintKind) {
        let request = AddConstraint { sketch: self.sketch, kind, if_held: HeldTie::LeftOut };
        let _laid = self.bench.run(&OpRequest::Sketch(SketchOp::Constrain(request)));
    }

    /// A driving dimension of `value` laid; answers it.
    fn size(&mut self, kind: ConstraintKind, value: f64) -> Option<Id<qymcad_doc::ConstraintRec>> {
        let request = AddDimension {
            sketch: self.sketch,
            kind,
            value: ValueInput::Literal(value),
            mode: DimMode::Driving,
            label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
            name: None,
            if_held: HeldSize::Refused,
        };
        let made = self.bench.run(&OpRequest::Sketch(SketchOp::Dimension(request)));
        made.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None })
    }

    /// The ends of the line `curve`.
    fn ends(&self, curve: Id<EntityRec>) -> LinePoints {
        match self.bench.sketch_held(self.sketch).entities.get(curve).map(|e| e.kind.clone()) {
            Some(EntityKind::Line(ends)) => ends,
            other => panic!("not a line: {other:?}"),
        }
    }

    /// The point of the sketch standing nearest `near`.
    fn near(&self, near: Point2) -> Id<SketchPointRec> {
        nearest(self.bench, self.sketch, near).point
    }

    fn line(&mut self, at: Point2, tilt: f64) {
        let t = tilt.to_radians();
        let to = Point2 { x: at.x + 10.0 * t.cos(), y: at.y + 10.0 * t.sin() };
        let line = self.draw(Shape::Line(LineBy { from: Spot::At(at), to: Spot::At(to) }))[0];
        let LinePoints { start, end } = self.ends(line);
        self.tie(ConstraintKind::Horizontal { first: start, second: end });
    }

    fn arc(&mut self, at: Point2, tilt: f64) {
        let t = tilt.to_radians();
        let centre = Point2 { x: at.x + 5.0, y: at.y };
        let start = Point2 { x: centre.x + 5.0 * t.cos(), y: centre.y + 5.0 * t.sin() };
        let end = Point2 { x: centre.x - 5.0 * t.cos(), y: centre.y + 5.0 * t.sin() + 0.2 };
        let arc = self.draw(Shape::Arc(ArcBy::Centre {
            centre: Spot::At(centre),
            start: Spot::At(start),
            end,
            turning: Turning::CounterClockwise,
        }))[0];
        let Some(EntityKind::Arc(of)) = self.bench.sketch_held(self.sketch).entities.get(arc).map(|e| e.kind.clone())
        else {
            panic!("an arc drawn")
        };
        self.tie(ConstraintKind::Horizontal { first: of.start, second: of.end });
    }

    /// A rectangle 10 x 6 with its lower left corner at `at`; answers its lower side.
    fn rectangle(&mut self, at: Point2) -> LinePoints {
        let _sides = self.draw(Shape::Rect(RectBy::Corners {
            first: Spot::At(at),
            opposite: Point2 { x: at.x + 10.0, y: at.y + 6.0 },
        }));
        LinePoints { start: self.near(at), end: self.near(Point2 { x: at.x + 10.0, y: at.y }) }
    }

    /// The straight distance between the ends of `side`.
    fn across(side: LinePoints) -> ConstraintKind {
        ConstraintKind::Distance { first: side.start, second: side.end, axis: DistanceAxis::Aligned }
    }

    fn sized_rectangle(&mut self, at: Point2) {
        let low = self.rectangle(at);
        let _width = self.size(Self::across(low), 11.0);
    }

    fn circle(&mut self, at: Point2) {
        let centre = Point2 { x: at.x + 5.0, y: at.y + 5.0 };
        let rim = Point2 { x: centre.x + 4.0, y: centre.y };
        let _circle = self.draw(Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim }));
        let centre = self.near(centre);
        let _diameter = self.size(ConstraintKind::Diameter { centre, size: RoundSize::Diameter }, 4.5);
    }

    fn hexagon(&mut self, at: Point2, tilt: f64) {
        let t = tilt.to_radians();
        let centre = Point2 { x: at.x + 5.0, y: at.y + 5.0 };
        let corner = Point2 { x: centre.x + 5.0 * t.cos(), y: centre.y + 5.0 * t.sin() };
        let sides = self.draw(Shape::Polygon(PolygonBy {
            first: Spot::At(centre),
            second: corner,
            sides: ValueInput::Literal(6.0),
            fit: PolygonFit::Inscribed,
        }));
        let held = self.bench.sketch_held(self.sketch);
        let side = sides.iter().find_map(|c| match held.entities.get(*c).map(|e| &e.kind) {
            Some(EntityKind::Line(ends)) => Some(*ends),
            _ => None,
        });
        let _side = self.size(Self::across(side.expect("a side of the hexagon")), 6.0);
    }

    fn tangent(&mut self, at: Point2, tilt: f64) {
        let t = tilt.to_radians();
        let centre = Point2 { x: at.x + 5.0, y: at.y + 5.0 };
        let rim = Point2 { x: centre.x + 3.0, y: centre.y };
        let _circle = self.draw(Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim }));
        let from = Point2 { x: at.x, y: at.y + 1.5 };
        let to = Point2 { x: at.x + 10.0 * t.cos(), y: at.y + 1.5 + 10.0 * t.sin() };
        let line = self.draw(Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) }))[0];
        let ends = self.ends(line);
        let centre = self.near(centre);
        self.tie(ConstraintKind::Tangent { line: ends, centre, fallback_radius: Length::mm(3.0) });
        self.tie(ConstraintKind::Horizontal { first: ends.start, second: ends.end });
    }
}

/// The number of cells along a side of the square grid that holds `n` shapes.
fn side_of(n: u32) -> u32 {
    let mut side = 1;
    while side * side < n {
        side += 1;
    }
    side
}

/// `n` shapes of `kind` drawn into `sketch`, on a grid 20 mm apart.
fn drawn(bench: &mut Bench, sketch: Id<SketchRec>, kind: Kind, n: u32) {
    let mut d = Drawing { bench, sketch, seed: 0x9E37_79B9_7F4A_7C15 };
    let side = side_of(n);
    let mut first_width: Option<LinePoints> = None;
    let mut corner_before: Option<Id<SketchPointRec>> = None;
    for k in 0..n {
        let at = Point2 { x: f64::from(k % side) * 20.0, y: f64::from(k / side) * 20.0 };
        match kind {
            Kind::Lines => d.line(at, TILT),
            Kind::Arcs => d.arc(at, TILT),
            Kind::Rectangles => d.sized_rectangle(at),
            Kind::Circles => d.circle(at),
            Kind::Hexagons => d.hexagon(at, TILT),
            Kind::Tangents => d.tangent(at, TILT),
            Kind::Array => {
                let low = d.rectangle(Point2 { x: f64::from(k) * 20.0, y: 0.0 });
                if let Some(first) = first_width {
                    d.tie(ConstraintKind::Equal { first, second: low });
                } else {
                    let _width = d.size(Drawing::across(low), 11.0);
                    first_width = Some(low);
                }
                if let Some(before) = corner_before {
                    let step =
                        ConstraintKind::Distance { first: before, second: low.start, axis: DistanceAxis::Horizontal };
                    let _step = d.size(step, 21.0);
                }
                corner_before = Some(low.start);
            }
            Kind::Mixed => {
                let tilt = 1.0 + f64::from(u32::try_from(d.pick(5)).unwrap_or(0));
                match d.pick(6) {
                    0 => d.line(at, tilt),
                    1 => d.arc(at, tilt),
                    2 => d.sized_rectangle(at),
                    3 => d.circle(at),
                    4 => d.hexagon(at, tilt),
                    _ => d.tangent(at, tilt),
                }
            }
        }
    }
}

/// The contour of the sketch of `grip` whose curves stand farthest from it, by the middle of its first curve.
fn farthest_contour(bench: &Bench, grip: &Grip) -> Option<Id<qymcad_doc::ContourRec>> {
    let held = bench.sketch_held(grip.sketch);
    let away = |c: &qymcad_doc::ContourRec| {
        let first = c.boundary.first().and_then(|e| held.entities.get(*e)).and_then(|e| held.curve(e));
        first.map_or(0.0, |curve| curve.half_way().point.distance(grip.at))
    };
    held.contours.iter().max_by(|a, b| away(a).total_cmp(&away(b))).map(|c| c.id)
}

/// The point of `sketch` at `place` in its list, and where it stands.
fn grip_at(bench: &Bench, sketch: Id<SketchRec>, place: usize) -> Grip {
    let held = bench.sketch_held(sketch);
    // a point of the frame is no grip: an end drawn on the origin is the origin itself, which no drag moves
    let point = held.points.iter().filter(|p| !held.frame.holds(p.id)).nth(place).expect("a point there");
    Grip { sketch, point: point.id, at: point.at }
}

#[test]
fn every_kind_of_sketch_dragged_through_its_hold_ends_as_the_drag_run_frame_by_frame() {
    for kind in KINDS {
        let mut bench = Bench::new(&format!("held-kind-{kind:?}"));
        let sketch = bench.sketch();
        drawn(&mut bench, sketch, kind, 40);
        bench.settle();
        let fourth = grip_at(&bench, sketch, 3);
        let far = farthest_contour(&bench, &fourth);
        let frames = fourth.leads(Vec2 { x: 2.5, y: -1.5 }, 6);
        let _apart = twins(&mut bench, &Drag { sketch, frames: frames.clone() });
        // an array is one part: a corner of its first rectangle led along moves every rectangle of the row, the farthest
        // with it
        if !matches!(kind, Kind::Array) {
            for lead in &frames {
                let dragged = OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
                    sketch,
                    grip: vec![fourth.point],
                    to: lead.to,
                }));
                let moved = bench.session.run(&dragged);
                assert!(matches!(moved, OpOutcome::Done { .. }), "{kind:?}: the drag led to {:?}: {moved:?}", lead.to);
                let kept = far.is_none_or(|id| bench.sketch_held(sketch).contours.get(id).is_some());
                assert!(kept, "{kind:?}: the contour farthest from the drag lost its id led to {:?}", lead.to);
            }
            for _frame in &frames {
                assert!(matches!(bench.session.undo(), qymcad_doc::UndoOutcome::Undone { .. }), "the drag undone");
            }
        }
        // the dragged point changes in the middle of the drag
        let held = bench.sketch_held(sketch);
        let count = held.points.iter().filter(|p| !held.frame.holds(p.id)).count();
        let other = grip_at(&bench, sketch, count - 2);
        let switched: Vec<Lead> = frames.into_iter().take(3).chain(other.leads(Vec2 { x: 1.0, y: 1.0 }, 3)).collect();
        let _apart = twins(&mut bench, &Drag { sketch, frames: switched });
    }
}

/// A DIMENSION CHANGED BETWEEN TWO FRAMES IS TAKEN BY THE NEXT: six rectangles each 11 wide, a corner of the second
/// dragged 1 mm along, the width of the first typed 15 without letting go, the corner dragged on: the next frame shows
/// the first rectangle 15 wide, and that frame through the hold of its gesture is the frame run alone.
#[test]
fn a_dimension_changed_between_two_frames_is_taken_by_the_next() {
    let mut bench = Bench::new("held-dimension-between");
    let sketch = bench.sketch();
    let mut d = Drawing { bench: &mut bench, sketch, seed: 0 };
    let low = d.rectangle(Point2::ORIGIN);
    let width = d.size(Drawing::across(low), 11.0).expect("the width of the first");
    for k in 1..6_u32 {
        d.sized_rectangle(Point2 { x: f64::from(k) * 20.0, y: 0.0 });
    }
    bench.settle();
    let corner = nearest(&bench, sketch, Point2 { x: 30.0, y: 0.0 });
    let drag =
        |to: Point2| OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![corner.point], to }));
    let _first = bench.session.gesture(GestureStep::Begin(drag(Point2 { x: corner.at.x + 1.0, y: corner.at.y })));
    let typed = bench.set(ValueKey::Dimension(DimensionValue { sketch, constraint: width }), ValueInput::Literal(15.0));
    assert!(matches!(typed, OpOutcome::Done { .. }), "the width typed during a drag: {typed:?}");
    let next = Point2 { x: corner.at.x + 2.0, y: corner.at.y };
    let _apart = twins(&mut bench, &Drag { sketch, frames: vec![Lead { grip: vec![corner.point], to: next }] });
    let _framed = bench.session.gesture(GestureStep::Begin(drag(next)));
    let held = bench.sketch_held(sketch);
    let at = |id| held.point_at(id).expect("a corner");
    let shown = at(low.start).distance(at(low.end));
    let _done = bench.session.gesture(GestureStep::Finish);
    assert!((shown - 15.0).abs() < 1e-6, "the frame after the width was typed shows it {shown} wide, not 15");
}

/// Which line of a grid a drag leads: a row by its place from the bottom, or a column by its place from the left.
#[derive(Clone, Copy, Debug)]
enum GridLine {
    Row(usize),
    Column(usize),
}

/// A LINE OF A CONNECTED GRID DRAGGED THROUGH THE HOLD OF ITS GESTURE ENDS AS THE DRAG RUN FRAME BY FRAME: a grid of
/// 12 level and 12 upright lines; the second end of a middle row, of the first row, of the last row and of a middle
/// column led across its line by 3, 9, 25, 9, -30 and 0 mm - over the next line and back - every frame showing the
/// points and the contours of the drag run frame by frame.
#[test]
fn a_line_of_a_connected_grid_dragged_through_its_hold_ends_as_the_drag_run_frame_by_frame() {
    for line in [GridLine::Row(5), GridLine::Row(0), GridLine::Row(11), GridLine::Column(6)] {
        let mut bench = Bench::new(&format!("held-grid-{line:?}"));
        let sketch = bench.sketch();
        let grid = bench.grid(sketch, 12);
        bench.settle();
        let curve = match line {
            GridLine::Row(k) => grid.rows[k],
            GridLine::Column(k) => grid.columns[k],
        };
        let across = match line {
            GridLine::Row(_) => Point2 { x: 0.0, y: 1.0 },
            GridLine::Column(_) => Point2 { x: 1.0, y: 0.0 },
        };
        let held = bench.sketch_held(sketch);
        let Some(EntityKind::Line(ends)) = held.entities.get(curve).map(|e| e.kind.clone()) else { panic!("a line") };
        let at = held.point_at(ends.end).expect("its end");
        let frames = [3.0, 9.0, 25.0, 9.0, -30.0, 0.0]
            .into_iter()
            .map(|step| Lead {
                grip: vec![ends.end],
                to: Point2 { x: at.x + across.x * step, y: at.y + across.y * step },
            })
            .collect();
        let _apart = twins(&mut bench, &Drag { sketch, frames });
    }
}

/// The radius of the round about `centre` in `sketch`, and how far below that centre the line `line` runs.
fn round_and_gap(bench: &Bench, sketch: Id<SketchRec>, centre: Id<SketchPointRec>, line: LinePoints) -> RoundAndGap {
    let held = bench.sketch_held(sketch);
    let radius = held
        .entities
        .iter()
        .find(|e| e.kind.round_centre() == Some(centre))
        .and_then(|e| held.curve(e))
        .map_or(f64::NAN, |curve| match curve {
            qymcad_curve2::Curve::Round(arc) => arc.radius,
            qymcad_curve2::Curve::Line(_) | qymcad_curve2::Curve::Oval(_) | qymcad_curve2::Curve::Spline(_) => f64::NAN,
        });
    let at = |id| held.point_at(id).expect("a point");
    RoundAndGap { radius, gap: at(centre).y - at(line.start).y }
}

/// The radius of a round and the gap from its centre down to a line.
#[derive(Clone, Copy, Debug)]
struct RoundAndGap {
    radius: f64,
    gap: f64,
}

/// A CIRCLE DRAGGED BY ITS CENTRE KEEPS ITS RADIUS, ITS TANGENT LINE FOLLOWING: a circle of radius 3 with no size of
/// its own and a level line tangent under it; the centre led down 4 mm in four frames, onto and past where the line
/// stood - the radius stays as it began and the line stays tangent (a radius below the centre), every frame. Reported
/// behaviour: a circle dragged by its centre towards a line tangent to it shrank into a point, then stopped dead.
#[test]
fn a_circle_dragged_by_its_centre_keeps_its_radius_its_tangent_line_following() {
    let mut bench = Bench::new("held-round-by-centre");
    let sketch = bench.sketch();
    let mut d = Drawing { bench: &mut bench, sketch, seed: 0 };
    d.tangent(Point2::ORIGIN, 0.0);
    bench.settle();
    let centre = nearest(&bench, sketch, Point2 { x: 5.0, y: 5.0 });
    let line = bench
        .sketch_held(sketch)
        .entities
        .iter()
        .find_map(|e| if let EntityKind::Line(ends) = e.kind { Some(ends) } else { None })
        .expect("GUARD: the line");
    let began = round_and_gap(&bench, sketch, centre.point, line);
    let mut faults = Vec::new();
    for step in 1..=4_u32 {
        let to = Point2 { x: centre.at.x, y: centre.at.y - f64::from(step) };
        let dragged = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![centre.point], to }));
        let moved = bench.session.run(&dragged);
        let now = round_and_gap(&bench, sketch, centre.point, line);
        let kept = (now.radius - began.radius).abs() < 1e-6 && (now.gap - now.radius).abs() < 1e-6;
        if !matches!(moved, OpOutcome::Done { .. }) || !kept {
            faults.push(format!("frame {step}: {moved:?}, {now:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
