//! A reference dimension reads what it measures after every solve: the geometry it measures moved by a drag, the
//! number it holds follows, for every kind of dimension a reference can be. The released solve measured every
//! reference dimension again after each solve (`update_driven_dims`).

use qymcad_doc::{
    AnyId, ArcPoints, ConstraintKind, ConstraintRec, CurveRef, DimLabel, DimMode, DistanceAxis, EdgeEnd, EdgeSide,
    EntityKind, Id, LabelAlong, LabelStand, LinePoints, RoundSize, SketchPointRec, SketchRec, Turning, ValueInput,
};
use qymcad_math::Point2;
use qymcad_ops::{AddDimension, ArcBy, CircleBy, DragPoints, HeldSize, LineBy, OpRequest, Shape, SketchOp, Spot};

use crate::bench::{Bench, at, curves};

/// A reference dimension of the table: what it is called, the dimension, and how it measures the sketch.
struct Row {
    name: &'static str,
    constraint: Id<ConstraintRec>,
    kind: ConstraintKind,
}

/// A dimension to lay: what it is called and what it measures.
struct Laid {
    name: &'static str,
    kind: ConstraintKind,
}

/// A point dragged and where to.
struct Moved {
    point: Id<SketchPointRec>,
    to: Point2,
}

/// Where the points of the sketch stand now.
struct Sheet<'b> {
    bench: &'b Bench,
    sketch: Id<SketchRec>,
}

impl Sheet<'_> {
    fn at(&self, point: Id<SketchPointRec>) -> Point2 {
        at(self.bench, self.sketch, point)
    }

    /// The radius of the circle or arc about `centre`.
    fn radius(&self, centre: Id<SketchPointRec>) -> f64 {
        self.bench.doc(|doc| {
            let sketch = doc.sketch(self.sketch).expect("the sketch");
            sketch
                .entities
                .iter()
                .find_map(|e| match e.kind {
                    EntityKind::Circle { centre: c, radius } if c == centre => Some(radius.mm),
                    EntityKind::Arc(arc) if arc.centre == centre => {
                        Some(self.at(arc.start).distance(self.at(arc.centre)))
                    }
                    EntityKind::Line(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Arc(_)
                    | EntityKind::Ellipse { .. }
                    | EntityKind::Spline { .. } => None,
                })
                .expect("a round curve about the centre")
        })
    }

    /// The distance of `point` from the line through `line`.
    fn off_line(&self, point: Id<SketchPointRec>, line: LinePoints) -> f64 {
        qymcad_curve2::Segment2 { from: self.at(line.start), to: self.at(line.end) }.line_distance(self.at(point))
    }

    /// WHAT A DIMENSION MEASURES, worked out here from where the points stand, as the released program measured a
    /// reference dimension (`measure_driven`).
    fn measured(&self, kind: &ConstraintKind) -> f64 {
        match *kind {
            ConstraintKind::Distance { first, second, axis } => {
                let run = self.at(second) - self.at(first);
                match axis {
                    DistanceAxis::Aligned => run.length(),
                    DistanceAxis::Horizontal => run.x.abs(),
                    DistanceAxis::Vertical => run.y.abs(),
                }
            }
            ConstraintKind::DistancePL { point, line, .. } => self.off_line(point, line),
            ConstraintKind::AngleLines { first, second } => {
                let u = self.at(first.end) - self.at(first.start);
                let w = self.at(second.end) - self.at(second.start);
                u.angle_to(w).to_degrees()
            }
            ConstraintKind::Angle { from, vertex, to } => {
                let u = self.at(from) - self.at(vertex);
                let w = self.at(to) - self.at(vertex);
                u.angle_to(w).to_degrees()
            }
            ConstraintKind::Diameter { centre, size } => match size {
                RoundSize::Radius => self.radius(centre),
                RoundSize::Diameter => 2.0 * self.radius(centre),
            },
            ConstraintKind::EdgeDistance { first, second } => {
                let rim = |end: EdgeEnd| match end.side {
                    EdgeSide::Centre => 0.0,
                    EdgeSide::Near => -self.radius(end.centre),
                    EdgeSide::Far => self.radius(end.centre),
                };
                self.at(first.centre).distance(self.at(second.centre)) + rim(first) + rim(second)
            }
            ConstraintKind::ArcLength { arc } => {
                let (c, s, e) = (self.at(arc.centre), self.at(arc.start), self.at(arc.end));
                let (a0, a1) = ((s - c).heading().to_radians(), (e - c).heading().to_radians());
                let sweep = match arc.turning {
                    Turning::CounterClockwise => (a1 - a0).rem_euclid(std::f64::consts::TAU),
                    Turning::Clockwise => (a0 - a1).rem_euclid(std::f64::consts::TAU),
                };
                s.distance(c) * sweep
            }
            ConstraintKind::CurveDistance { from: CurveRef::Line(line), to: CurveRef::Round { centre } } => {
                // a line is read as its whole straight,
                // and the distance between the two ends the least distance is drawn between (`distance_ends`)
                (self.off_line(centre, line) - self.radius(centre)).abs()
            }
            ConstraintKind::Fixed { .. }
            | ConstraintKind::FixedRadius { .. }
            | ConstraintKind::Horizontal { .. }
            | ConstraintKind::Vertical { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Coincident { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Equal { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::Midpoint { .. }
            | ConstraintKind::MidpointOnArc { .. }
            | ConstraintKind::Tangent { .. }
            | ConstraintKind::CircleTangent { .. }
            | ConstraintKind::Symmetric { .. }
            | ConstraintKind::PointOnLine { .. }
            | ConstraintKind::EqualRadius { .. }
            | ConstraintKind::PointOnCircle { .. }
            | ConstraintKind::PointOnEllipse { .. }
            | ConstraintKind::PointOnCurve { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::Concentric { .. }
            | ConstraintKind::CurveDistance { .. } => panic!("no measure of {kind:?} in the table"),
        }
    }

    /// The value the dimension holds.
    fn held(&self, constraint: Id<ConstraintRec>) -> f64 {
        self.bench.doc(|doc| {
            let held = doc.sketch(self.sketch).and_then(|s| s.constraints.get(constraint)).expect("the dimension");
            match held.dimension.as_ref().map(|d| d.value.input()) {
                Some(ValueInput::Literal(v)) => *v,
                other => panic!("a reference holds no number: {other:?}"),
            }
        })
    }
}

/// The ends of a line made by a draw.
fn line_of(bench: &Bench, sketch: Id<SketchRec>, made: &[AnyId]) -> LinePoints {
    let entity = curves(made)[0];
    bench.doc(|doc| match doc.sketch(sketch).and_then(|s| s.entities.get(entity)).map(|e| e.kind.clone()) {
        Some(EntityKind::Line(line)) => line,
        other => panic!("a line was drawn: {other:?}"),
    })
}

/// The centre of a circle made by a draw.
fn centre_of(bench: &Bench, sketch: Id<SketchRec>, made: &[AnyId]) -> Id<SketchPointRec> {
    let entity = curves(made)[0];
    bench.doc(|doc| match doc.sketch(sketch).and_then(|s| s.entities.get(entity)).map(|e| e.kind.clone()) {
        Some(EntityKind::Circle { centre, .. }) => centre,
        other => panic!("a circle was drawn: {other:?}"),
    })
}

/// The points of an arc made by a draw.
fn arc_of(bench: &Bench, sketch: Id<SketchRec>, made: &[AnyId]) -> ArcPoints {
    let entity = curves(made)[0];
    bench.doc(|doc| match doc.sketch(sketch).and_then(|s| s.entities.get(entity)).map(|e| e.kind.clone()) {
        Some(EntityKind::Arc(arc)) => arc,
        other => panic!("an arc was drawn: {other:?}"),
    })
}

/// Two lines, two circles and an arc, no constraint between them: each moves alone.
#[test]
fn a_reference_dimension_reads_what_it_measures_after_every_solve() {
    let mut bench = Bench::new("reference-reads");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let line = |bench: &mut Bench, from, to| {
        let made = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) }));
        line_of(bench, sketch, &made)
    };
    let circle = |bench: &mut Bench, centre, rim| {
        let made = bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim }));
        centre_of(bench, sketch, &made)
    };
    let first = line(&mut bench, p(0.0, 0.0), p(30.0, 0.0));
    let second = line(&mut bench, p(0.0, 10.0), p(20.0, 25.0));
    let big = circle(&mut bench, p(50.0, 0.0), p(55.0, 0.0));
    let small = circle(&mut bench, p(70.0, 10.0), p(73.0, 10.0));
    let made = bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(p(0.0, -40.0)),
            start: Spot::At(p(10.0, -40.0)),
            end: p(0.0, -30.0),
            turning: Turning::CounterClockwise,
        }),
    );
    let arc = arc_of(&bench, sketch, &made);
    let laid = |name, kind| Laid { name, kind };
    let kinds = [
        laid(
            "a length",
            ConstraintKind::Distance { first: first.start, second: first.end, axis: DistanceAxis::Aligned },
        ),
        laid(
            "a run",
            ConstraintKind::Distance { first: second.start, second: second.end, axis: DistanceAxis::Horizontal },
        ),
        laid(
            "a rise",
            ConstraintKind::Distance { first: second.start, second: second.end, axis: DistanceAxis::Vertical },
        ),
        laid(
            "a distance from a line",
            ConstraintKind::DistancePL { point: second.start, line: first, side: qymcad_doc::CurveSide::Left },
        ),
        laid("an opening between lines", ConstraintKind::AngleLines { first, second }),
        laid("an angle at a vertex", ConstraintKind::Angle { from: first.end, vertex: first.start, to: second.end }),
        laid("a diameter", ConstraintKind::Diameter { centre: big, size: RoundSize::Diameter }),
        laid("a radius of an arc", ConstraintKind::Diameter { centre: arc.centre, size: RoundSize::Radius }),
        laid(
            "a gap between rims",
            ConstraintKind::EdgeDistance {
                first: EdgeEnd { centre: big, side: EdgeSide::Near },
                second: EdgeEnd { centre: small, side: EdgeSide::Near },
            },
        ),
        laid("an arc length", ConstraintKind::ArcLength { arc }),
        laid(
            "a distance from a line to a circle",
            ConstraintKind::CurveDistance { from: CurveRef::Line(first), to: CurveRef::Round { centre: small } },
        ),
    ];
    let label = DimLabel { stand: LabelStand::Default, along: LabelAlong::Default };
    let mut rows = Vec::new();
    for Laid { name, kind } in kinds {
        let value = Sheet { bench: &bench, sketch }.measured(&kind);
        let add = AddDimension {
            sketch,
            kind: kind.clone(),
            value: ValueInput::Literal(value),
            mode: DimMode::Driven,
            label,
            name: None,
            if_held: HeldSize::Reference,
        };
        let made = bench.run(&OpRequest::Sketch(SketchOp::Dimension(add)));
        let constraint = made
            .iter()
            .find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None })
            .expect("a dimension laid");
        rows.push(Row { name, constraint, kind });
    }
    // every point that a dimension measures dragged somewhere else, a solve after each
    let drags = [
        Moved { point: first.end, to: p(34.0, 6.0) },
        Moved { point: second.start, to: p(-3.0, 14.0) },
        Moved { point: second.end, to: p(18.0, 31.0) },
        Moved { point: big, to: p(52.0, 4.0) },
        Moved { point: small, to: p(77.0, -2.0) },
        Moved { point: arc.end, to: p(-6.0, -33.0) },
    ];
    let mut faults = Vec::new();
    for Moved { point, to } in drags {
        let _moved = bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![point], to })));
        let sheet = Sheet { bench: &bench, sketch };
        for row in &rows {
            let (held, measured) = (sheet.held(row.constraint), sheet.measured(&row.kind));
            if (held - measured).abs() > 1e-9 * measured.abs().max(1.0) {
                faults.push(format!("{}: holds {held}, measures {measured} after a drag to {to:?}", row.name));
            }
        }
    }
    assert!(faults.is_empty(), "{} readings wrong:\n{}", faults.len(), faults.join("\n"));
}

/// The radius of the arc of `drawn` laid as `mode` with `value`; answers it.
fn radius_laid(bench: &mut Bench, drawn: &Drawn, mode: DimMode, value: f64) -> Id<ConstraintRec> {
    let Drawn { sketch, arc } = *drawn;
    let centre = arc.centre;
    let add = AddDimension {
        sketch,
        kind: ConstraintKind::Diameter { centre, size: RoundSize::Radius },
        value: ValueInput::Literal(value),
        mode,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Reference,
    };
    let laid = bench.run(&OpRequest::Sketch(SketchOp::Dimension(add)));
    laid.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None }).expect("a radius laid")
}

/// An arc drawn in a sketch of its own.
#[derive(Clone, Copy)]
struct Drawn {
    sketch: Id<SketchRec>,
    arc: ArcPoints,
}

/// An arc of radius 20 about the origin, from (20, 0) to (0, 20), in a sketch of its own.
fn arc_of_twenty(bench: &mut Bench) -> Drawn {
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2::ORIGIN),
            start: Spot::At(Point2 { x: 20.0, y: 0.0 }),
            end: Point2 { x: 0.0, y: 20.0 },
            turning: Turning::CounterClockwise,
        }),
    );
    let arc = arc_of(bench, sketch, &made);
    Drawn { sketch, arc }
}

/// A REFERENCE RADIUS OF AN ARC FOLLOWS ITS DRIVING ONE: an arc of radius 20 given a reference radius, then a driving
/// radius of 25: the arc comes to 25 and the reference says 25. Reported behaviour: the arc came to 25 and the
/// reference still said 20.
#[test]
fn a_reference_radius_of_an_arc_follows_its_driving_one() {
    let mut bench = Bench::new("reference-arc-radius");
    let drawn = arc_of_twenty(&mut bench);
    let Drawn { sketch, arc } = drawn;
    let reference = radius_laid(&mut bench, &drawn, DimMode::Driven, 20.0);
    let _driving = radius_laid(&mut bench, &drawn, DimMode::Driving, 25.0);
    let sheet = Sheet { bench: &bench, sketch };
    let held = sheet.held(reference);
    let stands = sheet.radius(arc.centre);
    assert!((stands - 25.0).abs() < 1e-6, "GUARD: the driving radius brought the arc to 25, not {stands}");
    assert!((held - 25.0).abs() < 1e-6, "the reference radius says {held}, the arc is 25");
}

/// A REFERENCE RADIUS OF AN ARC FOLLOWS A DRAG OF ITS END: the arc of radius 20, its centre fixed, given a reference
/// radius; its first end led out to 30 in five frames of one gesture: at the last frame, before the drag is let go,
/// the reference says the radius the end stands at.
#[test]
fn a_reference_radius_of_an_arc_follows_a_drag_of_its_end() {
    let mut bench = Bench::new("reference-arc-radius-dragged");
    let drawn = arc_of_twenty(&mut bench);
    let Drawn { sketch, arc } = drawn;
    let fixed = qymcad_ops::AddConstraint {
        sketch,
        kind: ConstraintKind::Fixed { point: arc.centre },
        if_held: qymcad_ops::HeldTie::Refused,
    };
    let _pinned = bench.run(&OpRequest::Sketch(SketchOp::Constrain(fixed)));
    let reference = radius_laid(&mut bench, &drawn, DimMode::Driven, 20.0);
    for k in 1..=5_u32 {
        let to = Point2 { x: 20.0 + 2.0 * f64::from(k), y: 0.0 };
        let drag = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![arc.start], to }));
        let step =
            if k == 1 { qymcad_session::GestureStep::Begin(drag) } else { qymcad_session::GestureStep::Update(drag) };
        let _framed = bench.session.gesture(step);
    }
    let sheet = Sheet { bench: &bench, sketch };
    let during = sheet.held(reference);
    let stands = sheet.at(arc.start).distance(sheet.at(arc.centre));
    let _done = bench.session.gesture(qymcad_session::GestureStep::Finish);
    assert!(stands > 25.0, "GUARD: the end was led out, it stands {stands} from the centre");
    assert!((during - stands).abs() < 1e-6, "while dragged the reference radius says {during}, the arc is {stands}");
}
