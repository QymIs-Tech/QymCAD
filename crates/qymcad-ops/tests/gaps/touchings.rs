//! Curves made to touch keep touching where they touch now: the place of a touching is read again before every solve,
//! and a touching a solve carried past the end of a curve is held at that end.

use qymcad_doc::{
    ConstraintKind, CurveRef, DimLabel, DimMode, DistanceAxis, EllipseFrame, EntityKind, Id, LabelAlong, LabelStand,
    RoundSize, SketchPointRec, SketchRec, SplineEnds, ValueInput,
};
use qymcad_math::Point2;
use qymcad_ops::{
    AddConstraint, AddDimension, CircleBy, DragPoints, EllipseBy, HeldSize, HeldTie, LineBy, OpDoor, OpRequest,
    SetValue, Shape, SketchOp, SplineBy, Spot, TouchPair, ValueOp, tangency,
};

use crate::bench::{Bench, at, curves};

/// The constraints that make `pair` touch, laid as the tool lays them.
fn touch(bench: &mut Bench, sketch: Id<SketchRec>, pair: &TouchPair) {
    let found = bench.doc(|doc| tangency(doc.sketch(sketch).expect("the sketch"), pair)).expect("the two can touch");
    for kind in std::iter::once(found.touching).chain(found.held) {
        let _laid = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind,
            if_held: HeldTie::Refused,
        })));
    }
}

/// The kind of the curve `entity` of `sketch`.
fn kind_of(bench: &Bench, sketch: Id<SketchRec>, entity: Id<qymcad_doc::EntityRec>) -> EntityKind {
    bench.doc(|doc| doc.sketch(sketch).and_then(|s| s.entities.get(entity)).map(|e| e.kind.clone())).expect("the curve")
}

/// The least distance from `point` to the ellipse of semi-axes `axes` about the origin, by its turn sampled finely and
/// the nearest sample refined.
fn off_ellipse(point: Point2, axes: Axes) -> f64 {
    let on = |turn: f64| Point2 { x: axes.along_x * turn.cos(), y: axes.along_y * turn.sin() };
    let steps = 20_000;
    let mut best = f64::MAX;
    let mut best_turn = 0.0;
    for step in 0..steps {
        let turn = std::f64::consts::TAU * f64::from(step) / f64::from(steps);
        let apart = point.distance(on(turn));
        if apart < best {
            best = apart;
            best_turn = turn;
        }
    }
    let mut span = std::f64::consts::TAU / f64::from(steps);
    for _ in 0..60 {
        for turn in [best_turn - span, best_turn + span] {
            let apart = point.distance(on(turn));
            if apart < best {
                best = apart;
                best_turn = turn;
            }
        }
        span *= 0.5;
    }
    best
}

/// The semi-axes of an ellipse about the origin.
#[derive(Clone, Copy)]
struct Axes {
    along_x: f64,
    along_y: f64,
}

/// A circle of radius 3 made to touch an ellipse of semi-axes 20 and 10 from inside at its top, its centre then dragged
/// round inside the ellipse a step of 9 deg at a time down to its bottom, as the frames of a drag go: after every step
/// the circle touches the ellipse where it was dragged to. Read only where it was made to touch, the touching jumped
/// to the outside of the ellipse past the left end (step 12 of 20), the circle 5 mm off where it was dragged.
#[test]
fn a_touching_follows_the_curves_where_they_touch_now() {
    let mut bench = Bench::new("touching-follows");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let made = bench.draw(
        sketch,
        Shape::Ellipse(EllipseBy { centre: Spot::At(p(0.0, 0.0)), major: p(20.0, 0.0), through: p(0.0, 10.0) }),
    );
    let ellipse: EllipseFrame = match kind_of(&bench, sketch, curves(&made)[0]) {
        EntityKind::Ellipse { frame, .. } => frame,
        other @ (EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. }) => {
            panic!("an ellipse was drawn: {other:?}")
        }
    };
    // the ellipse held where it was drawn
    for point in [ellipse.centre, ellipse.major, ellipse.minor] {
        let _pinned = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind: ConstraintKind::Fixed { point },
            if_held: HeldTie::Refused,
        })));
    }
    let made = bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(p(0.0, 7.0)), rim: p(3.0, 7.0) }));
    let centre: Id<SketchPointRec> = match kind_of(&bench, sketch, curves(&made)[0]) {
        EntityKind::Circle { centre, .. } => centre,
        other @ (EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. }) => {
            panic!("a circle was drawn: {other:?}")
        }
    };
    let label = DimLabel { stand: LabelStand::Default, along: LabelAlong::Default };
    let _radius = bench.run(&OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch,
        kind: ConstraintKind::Diameter { centre, size: RoundSize::Radius },
        value: ValueInput::Literal(3.0),
        mode: DimMode::Driving,
        label,
        name: None,
        if_held: HeldSize::Reference,
    })));
    touch(
        &mut bench,
        sketch,
        &TouchPair { first: CurveRef::Oval { ellipse, span: None }, second: CurveRef::Round { centre } },
    );
    let mut faults = Vec::new();
    for step in 1..=20 {
        let turn = (90.0 + 9.0 * f64::from(step)).to_radians();
        let to = p(17.0 * turn.cos(), 7.0 * turn.sin());
        let _moved = bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![centre], to })));
        let now = at(&bench, sketch, centre);
        let gap = off_ellipse(now, Axes { along_x: 20.0, along_y: 10.0 }) - 3.0;
        if gap.abs() > 1e-6 || now.distance(to) > 1.0 {
            faults.push(format!(
                "step {step}: the centre stands at {now:?} (dragged to {to:?}), off its touching by {gap}"
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A line made to touch the top of an arch drawn as a spline (its nodes held), the line then dragged along past the
/// top: the place they touch comes past the start of the line, and the start is held on the spline, the touching read
/// there.
#[test]
fn a_touching_carried_past_an_end_is_held_at_that_end() {
    let mut bench = Bench::new("touching-held-at-end");
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let nodes = vec![Spot::At(p(0.0, 0.0)), Spot::At(p(10.0, 5.0)), Spot::At(p(20.0, 0.0))];
    let made = bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open }));
    let spline = curves(&made)[0];
    let EntityKind::Spline { nodes, .. } = kind_of(&bench, sketch, spline) else { panic!("a spline was drawn") };
    for node in &nodes {
        let _pinned = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind: ConstraintKind::Fixed { point: node.point },
            if_held: HeldTie::Refused,
        })));
    }
    let made = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(p(5.0, 5.5)), to: Spot::At(p(15.0, 5.5)) }));
    let EntityKind::Line(line) = kind_of(&bench, sketch, curves(&made)[0]) else { panic!("a line was drawn") };
    touch(&mut bench, sketch, &TouchPair { first: CurveRef::Line(line), second: CurveRef::Spline { curve: spline } });
    let start = at(&bench, sketch, line.start);
    let _moved = bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
        sketch,
        grip: vec![line.start, line.end],
        to: Point2 { x: start.x + 8.0, y: start.y },
    })));
    let held = bench.sketch_held(sketch);
    let touching = held.constraints.iter().find_map(|c| {
        let ConstraintKind::TangentCurves { at_end, .. } = &c.kind else { return None };
        Some(*at_end)
    });
    let on_spline = held.constraints.iter().any(|c| {
        matches!(&c.kind, ConstraintKind::PointOnCurve { point, curve: CurveRef::Spline { curve } }
            if *point == line.start && *curve == spline)
    });
    assert_eq!(touching, Some(Some(line.start)), "the touching is read at the start of the line");
    assert!(
        on_spline,
        "the start of the line is held on the spline: {:?}",
        held.constraints.iter().collect::<Vec<_>>()
    );
    let made_any = held.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::PointOnLine { .. }));
    assert!(!made_any, "no end of the spline is held on the line");
}

/// A TOUCHING A DIMENSION TYPED ANEW CARRIES PAST AN END IS HELD AT THAT END, AND THE SKETCH SOLVED AGAIN HOLDS: the
/// line of [`a_touching_carried_past_an_end_is_held_at_that_end`] on the arch, its start dimensioned from the first
/// node of the arch along X and the dimension typed 13 - the start goes past the top the line touched at, the touching
/// is held at the start, and the second solve, which the end held still cannot satisfy, gives way: every row of the
/// sketch holds where it stands, the start 13 from the node, the end moved off where it stood.
/// The arch of three pinned nodes (0, 0) - (10, 5) - (20, 0), a line (5, 5.5) - (15, 5.5) made to touch it, and the
/// start of the line dimensioned along X from the first node.
struct Arch {
    bench: Bench,
    sketch: Id<SketchRec>,
    line: qymcad_doc::LinePoints,
    first: Id<SketchPointRec>,
    dimension: Id<qymcad_doc::ConstraintRec>,
}

/// The [`Arch`] drawn on a bench of its own named `name`.
fn arch(name: &str) -> Arch {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let p = |x, y| Point2 { x, y };
    let nodes = vec![Spot::At(p(0.0, 0.0)), Spot::At(p(10.0, 5.0)), Spot::At(p(20.0, 0.0))];
    let made = bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open }));
    let spline = curves(&made)[0];
    let EntityKind::Spline { nodes, .. } = kind_of(&bench, sketch, spline) else { panic!("a spline was drawn") };
    for node in &nodes {
        let _pinned = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind: ConstraintKind::Fixed { point: node.point },
            if_held: HeldTie::Refused,
        })));
    }
    let first = nodes[0].point;
    let made = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(p(5.0, 5.5)), to: Spot::At(p(15.0, 5.5)) }));
    let EntityKind::Line(line) = kind_of(&bench, sketch, curves(&made)[0]) else { panic!("a line was drawn") };
    touch(&mut bench, sketch, &TouchPair { first: CurveRef::Line(line), second: CurveRef::Spline { curve: spline } });
    let along = (at(&bench, sketch, line.start).x - at(&bench, sketch, first).x).abs();
    let laid = bench.run(&OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch,
        kind: ConstraintKind::Distance { first, second: line.start, axis: DistanceAxis::Horizontal },
        value: ValueInput::Literal(along),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Reference,
    })));
    let dimension = laid
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(c) = id { Some(*c) } else { None })
        .expect("GUARD: the dimension laid");
    Arch { bench, sketch, line, first, dimension }
}

#[test]
fn a_touching_a_value_carries_past_an_end_is_held_there_and_the_sketch_holds() {
    let Arch { mut bench, sketch, line, first, dimension } = arch("touching-past-end-by-value");
    let end_before = at(&bench, sketch, line.end);
    let _typed = bench.set(
        qymcad_doc::ValueKey::Dimension(qymcad_doc::DimensionValue { sketch, constraint: dimension }),
        ValueInput::Literal(13.0),
    );
    bench.settle();
    let held = bench.sketch_held(sketch);
    let mut faults: Vec<String> = Vec::new();
    let from_node = at(&bench, sketch, line.start).x - at(&bench, sketch, first).x;
    if (from_node - 13.0).abs() > 1e-6 {
        faults.push(format!("the start stands {from_node} from the node along X"));
    }
    let touching = held.constraints.iter().find_map(|c| {
        let ConstraintKind::TangentCurves { at_end, .. } = &c.kind else { return None };
        Some(*at_end)
    });
    if touching != Some(Some(line.start)) {
        faults.push(format!("the touching is read at {touching:?}, not at the start"));
    }
    let evaluation = bench.doc(|view| qymcad_doc::evaluate(view.doc(), &qymcad_ops::Specs));
    let problem = qymcad_ops::sketch_problem(&held, &evaluation);
    let off: Vec<f64> = qymcad_solver::sketch::residuals_standing(&problem)
        .into_iter()
        .map(|r| r.residual)
        .filter(|r| r.abs() > 1e-6)
        .collect();
    if !off.is_empty() {
        faults.push(format!("rows that do not hold where the sketch stands: {off:?}"));
    }
    if at(&bench, sketch, line.end).distance(end_before) <= 1e-3 {
        faults.push("the end stayed where it stood: the held solve was kept".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SECOND SOLVE THAT DOES NOT REACH REFUSES THE VALUE AS THE FIRST DOES: the [`Arch`] with the end of its line
/// pinned, the dimension typed 13 - the first solve reaches (the line turns about its pinned end to touch the arch),
/// the touching goes past the start and is held there, and the start cannot be both on the arch 13 from the node and on
/// a line through the pinned end that touches it: the value is refused in words - by the check before Enter as by the
/// run - and the start stands where it stood. Red before: the second solve's best compromise was written as solved
/// and the value taken; the check, solving once, let it pass.
#[test]
fn a_second_solve_that_does_not_reach_refuses_the_value_as_the_first_does() {
    let Arch { mut bench, sketch, line, first, dimension } = arch("touching-past-end-pinned");
    let _pinned = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
        sketch,
        kind: ConstraintKind::Fixed { point: line.end },
        if_held: HeldTie::Refused,
    })));
    let start_before = at(&bench, sketch, line.start);
    let key = qymcad_doc::ValueKey::Dimension(qymcad_doc::DimensionValue { sketch, constraint: dimension });
    let thirteen = ValueInput::Literal(13.0);
    let checked = bench
        .session
        .check(&OpRequest::Value(ValueOp::SetValue(SetValue { key: key.clone(), input: thirteen.clone() })));
    let typed = bench.set(key, thirteen);
    bench.settle();
    let from_node = at(&bench, sketch, line.start).x - at(&bench, sketch, first).x;
    assert!(
        checked.is_some()
            && matches!(typed, qymcad_session::OpOutcome::Refused(_))
            && at(&bench, sketch, line.start).distance(start_before) < 1e-9,
        "checked {checked:?}; typed 13: {typed:?}; the start stands {from_node} from the node"
    );
}
