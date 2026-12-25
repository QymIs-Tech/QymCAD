//! A PROJECTION FOLLOWS ITS REBUILT BODY: a block 10 x 10 x 5 about the origin, a sketch on the XZ plane projecting the
//! outline of the block's side facing -Y, following it - as construction or as geometry; the block made 8 high, the
//! curves of the projection stored in the sketch stand where the side stands now, 8 high, with no edit of the sketch.
//! Reported behaviour: a face projected as construction stayed where it was after the
//! part was rebuilt, and every curve dimensioned to it with it.

use qymcad_doc::{
    BasePlane, ConstraintKind, DimLabel, DimMode, EntityKind, EntityUse, LabelAlong, LabelStand, ProjectionFollow,
    RoundSize, SketchPointRec, SketchRec, ValueInput,
};
use qymcad_math::{Point2, Vec3};
use qymcad_ops::{
    AddConstraint, AddDimension, CircleBy, DragPoints, HeldSize, HeldTie, LineBy, OpDoor, OpRequest, ProjSource,
    ProjectInto, Shape, SketchOp, SketchSeat, Spot,
};
use qymcad_session::GestureStep;

use crate::bench::{Bench, Circle, curves};

/// A block and a sketch its side is projected into.
pub(crate) struct Outline {
    pub(crate) bench: Bench,
    pub(crate) block: qymcad_doc::Id<qymcad_doc::Node>,
    pub(crate) sketch: qymcad_doc::Id<SketchRec>,
}

/// A block 10 x 10 x 5 about the origin, the outline of its side facing -Y projected as `usage` into a sketch on the
/// XZ plane, following it.
pub(crate) fn outline_projected(name: &str, usage: EntityUse) -> Outline {
    let mut bench = Bench::new(name);
    let block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
    let side = bench.face_towards(block, Vec3 { x: 0.0, y: -1.0, z: 0.0 });
    let face = bench.face_ref(block, side);
    let sketch = bench.sketch_on(SketchSeat::World(BasePlane::Xz));
    let _projected = bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::FaceOutline(face),
        follow: ProjectionFollow::Associative,
        usage,
    })));
    Outline { bench, block, sketch }
}

/// The highest point of the curves the projections of `sketch` hold, along the sketch's Y: the height of the side.
pub(crate) fn top_of_projection(bench: &Bench, sketch: qymcad_doc::Id<SketchRec>) -> Option<f64> {
    let held = bench.sketch_held(sketch);
    held.projections
        .iter()
        .flat_map(|projection| projection.points.iter())
        .filter_map(|point| held.point_at(*point))
        .map(|at| at.y.abs())
        .reduce(f64::max)
}

#[test]
fn a_projection_follows_its_rebuilt_body_as_construction_or_as_geometry() {
    let mut faults = Vec::new();
    for usage in [EntityUse::Construction, EntityUse::Geometry] {
        let Outline { mut bench, block, sketch } = outline_projected(&format!("projection-follows-{usage:?}"), usage);
        bench.settle();
        let before = top_of_projection(&bench, sketch);
        if before.is_none_or(|top| (top - 5.0).abs() > 1e-6) {
            faults.push(format!("{usage:?}: GUARD the projection stands 5 high: {before:?}"));
            continue;
        }
        let low = bench.session.read().head().key;
        bench.height(block, 8.0);
        bench.settle();
        // the projection laid anew belongs to the step that made the block higher: undone once, both stand as before
        bench.undo_steps(1);
        bench.settle();
        if bench.session.read().head().key != low {
            faults.push(format!("{usage:?}: the height undone once, the document is not as it was before it"));
        }
        bench.redo_steps(1);
        bench.settle();
        let after = top_of_projection(&bench, sketch);
        if after.is_none_or(|top| (top - 8.0).abs() > 1e-6) {
            faults.push(format!("{usage:?}: the block made 8 high, the projection stands {after:?} high"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The request setting the height of `block`.
pub(crate) fn of_height(block: qymcad_doc::Id<qymcad_doc::Node>, height: f64) -> OpRequest {
    OpRequest::Value(qymcad_ops::ValueOp::SetValue(qymcad_ops::SetValue {
        key: qymcad_doc::ValueKey::Feature(qymcad_doc::FeatureValue {
            node: block,
            field: qymcad_doc::FeatureField::Distance,
        }),
        input: ValueInput::Literal(height),
    }))
}

/// The radius of the whole circle of `sketch` centred on `centre`.
fn radius_about(bench: &Bench, sketch: qymcad_doc::Id<SketchRec>, centre: qymcad_doc::Id<SketchPointRec>) -> f64 {
    let held = bench.sketch_held(sketch);
    held.entities
        .iter()
        .find_map(|entity| {
            if let EntityKind::Circle { centre: at, radius } = entity.kind
                && at == centre
            {
                Some(radius.mm)
            } else {
                None
            }
        })
        .unwrap_or(f64::NAN)
}

/// The centre of the whole circle of `sketch` that is, or is not, a curve of its projections, as `projected` says.
fn circle_centre(
    held: &SketchRec,
    projected: impl Fn(qymcad_doc::Id<qymcad_doc::EntityRec>) -> bool,
) -> Option<qymcad_doc::Id<SketchPointRec>> {
    held.entities.iter().find_map(|entity| match entity.kind {
        EntityKind::Circle { centre, .. } if projected(entity.id) => Some(centre),
        EntityKind::Circle { .. }
        | EntityKind::Line(_)
        | EntityKind::Arc(_)
        | EntityKind::Ellipse { .. }
        | EntityKind::Spline { .. } => None,
    })
}

/// How a curve drawn in the sketch of the bottom is tied to the circle projected there.
#[derive(Clone, Copy, Debug)]
enum RoundTie {
    /// A circle of an equal radius about the same centre.
    EqualAndConcentric,
    /// A circle touching it from outside.
    TouchingOutside,
    /// The start of a line on it.
    PointOn,
}

/// The cylinder of diameter `d1`, its bottom circle projected into a sketch on XY following it, and what is tied to
/// it there.
struct Round {
    bench: Bench,
    sketch: qymcad_doc::Id<SketchRec>,
    projected: qymcad_doc::Id<SketchPointRec>,
}

/// The cylinder of diameter `d1` = 35, 10 high, standing on XY about the origin; its bottom circle projected into a
/// sketch on XY, following it.
fn cylinder_projected(name: &str) -> Round {
    let mut bench = Bench::new(name);
    bench.param("d1", 35.0);
    let base = bench.sketch_on(SketchSeat::World(BasePlane::Xy));
    bench.circle(base, Circle { centre: Point2::ORIGIN, radius: 17.5 });
    let centre = circle_centre(&bench.sketch_held(base), |_| true).expect("the circle of the cylinder");
    let formula = qymcad_value::Formula::parse("d1").expect("a formula");
    let _sized = bench.run(&OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch: base,
        kind: ConstraintKind::Diameter { centre, size: RoundSize::Diameter },
        value: ValueInput::Formula(formula),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Refused,
    })));
    let cylinder = bench.extrude(base, 10.0);
    let bottom = bench.face_towards(cylinder, Vec3 { x: 0.0, y: 0.0, z: -1.0 });
    let face = bench.face_ref(cylinder, bottom);
    let sketch = bench.sketch_on(SketchSeat::World(BasePlane::Xy));
    let _projected = bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::FaceOutline(face),
        follow: ProjectionFollow::Associative,
        usage: EntityUse::Construction,
    })));
    let projected = circle_centre(&bench.sketch_held(sketch), |_| true).expect("the projected circle");
    Round { bench, sketch, projected }
}

/// The constraints tying `tie` to the projected circle of `round`, the curve drawn for it, and the point it is read by:
/// the centre of a circle drawn, the start of a line drawn.
fn tied(round: &mut Round, tie: RoundTie) -> qymcad_doc::Id<SketchPointRec> {
    let Round { bench, sketch, projected } = round;
    let shape = match tie {
        RoundTie::EqualAndConcentric => Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 3.0, y: 2.0 }),
            rim: Point2 { x: 11.0, y: 2.0 },
        }),
        RoundTie::TouchingOutside => Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 30.0, y: 0.0 }),
            rim: Point2 { x: 36.0, y: 0.0 },
        }),
        RoundTie::PointOn => {
            Shape::Line(LineBy { from: Spot::At(Point2 { x: 18.0, y: 1.0 }), to: Spot::At(Point2 { x: 26.0, y: 6.0 }) })
        }
    };
    let made = bench.draw(*sketch, shape);
    let held = bench.sketch_held(*sketch);
    let drawn =
        curves(&made).first().and_then(|curve| held.entities.get(*curve)).and_then(|entity| match entity.kind {
            EntityKind::Circle { centre, .. } => Some(centre),
            EntityKind::Line(ends) => Some(ends.start),
            EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
        });
    let drawn = drawn.expect("the curve drawn");
    let kinds = match tie {
        RoundTie::EqualAndConcentric => vec![
            ConstraintKind::Concentric { first_centre: *projected, second_centre: drawn },
            ConstraintKind::EqualRadius { first_centre: *projected, second_centre: drawn },
        ],
        RoundTie::TouchingOutside => vec![ConstraintKind::CircleTangent {
            first_centre: *projected,
            second_centre: drawn,
            touch: qymcad_doc::Touch::External,
        }],
        RoundTie::PointOn => vec![ConstraintKind::PointOnCircle { point: drawn, centre: *projected }],
    };
    for kind in kinds {
        let _tied = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch: *sketch,
            kind,
            if_held: HeldTie::Refused,
        })));
    }
    bench.settle();
    drawn
}

/// Whether the curve of `tie` read by `drawn` holds its tie to the projected circle of `round`, `radius` in radius.
fn holds(round: &Round, tie: RoundTie, drawn: qymcad_doc::Id<SketchPointRec>, radius: f64) -> bool {
    let held = round.bench.sketch_held(round.sketch);
    let centre = held.point_at(round.projected).unwrap_or(Point2::ORIGIN);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let shown = radius_about(&round.bench, round.sketch, round.projected);
    let at = held.point_at(drawn).unwrap_or(Point2::ORIGIN);
    near(shown, radius)
        && match tie {
            RoundTie::EqualAndConcentric => {
                near(radius_about(&round.bench, round.sketch, drawn), radius) && near(at.distance(centre), 0.0)
            }
            RoundTie::TouchingOutside => {
                near(at.distance(centre), radius + radius_about(&round.bench, round.sketch, drawn))
            }
            RoundTie::PointOn => near(at.distance(centre), radius),
        }
}

/// A CURVE TIED TO A PROJECTED CIRCLE FOLLOWS THE DIAMETER OF ITS BODY, over every tie and both ways: a cylinder of
/// diameter `d1` = 35, its bottom projected into a sketch following it, and a circle of an equal radius about the same
/// centre, a circle touching it from outside, or a line starting on it; `d1` set to 40 or to 30, the projected circle
/// stands at the new radius and the curve tied to it holds its tie. Reported behaviour: the projection grew with the
/// diameter while the circle made equal to it kept 17.5 - a whole circle re-laid about its own centre moves no point,
/// and the sketch was not settled again.
#[test]
fn a_curve_tied_to_a_projected_circle_follows_the_diameter_of_its_body_over_every_tie() {
    let mut faults = Vec::new();
    for tie in [RoundTie::EqualAndConcentric, RoundTie::TouchingOutside, RoundTie::PointOn] {
        for diameter in [40.0, 30.0] {
            let mut round = cylinder_projected(&format!("projection-round-{tie:?}-{diameter}"));
            let drawn = tied(&mut round, tie);
            if !holds(&round, tie, drawn, 17.5) {
                faults.push(format!("{tie:?}: GUARD the tie holds at d1 = 35"));
                continue;
            }
            round.bench.set_param("d1", diameter);
            if !holds(&round, tie, drawn, diameter / 2.0) {
                let shown = radius_about(&round.bench, round.sketch, round.projected);
                faults.push(format!("{tie:?}: d1 set to {diameter}, the projected circle {shown}, the tie broken"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How a curve drawn in the sketch of the side is tied to the outline projected there.
#[derive(Clone, Copy, Debug)]
enum Tie {
    /// A line collinear with the top side.
    Collinear,
    /// The start of a line on the top right corner.
    Coincident,
    /// A line as long as the right side.
    Equal,
    /// The start of a line in the middle of the right side.
    Midpoint,
}

/// The line of the projections of `held` along `side`: its ends both at `|y|` the height of the top, or both at `x` = 5.
fn projected_line(held: &SketchRec, side: Side) -> Option<qymcad_doc::LinePoints> {
    let projected: Vec<_> = held.projections.iter().flat_map(|p| p.curves.iter().map(|c| c.entity)).collect();
    let fits = |at: Point2| match side {
        Side::Top(height) => (at.y.abs() - height).abs() < 1e-6,
        Side::Right => (at.x - 5.0).abs() < 1e-6,
    };
    held.entities.iter().filter(|entity| projected.contains(&entity.id)).find_map(|entity| {
        let EntityKind::Line(ends) = entity.kind else { return None };
        let both = [held.point_at(ends.start), held.point_at(ends.end)];
        both.iter().all(|at| at.is_some_and(fits)).then_some(ends)
    })
}

/// A side of the outline projected.
#[derive(Clone, Copy, Debug)]
enum Side {
    /// The top, at this height.
    Top(f64),
    /// The right side.
    Right,
}

/// A LINE TIED TO THE PROJECTED OUTLINE OF A SIDE FOLLOWS ITS REBUILT BODY, over every kind of tie: the block made 8
/// high, a line collinear with the top stands on the new top, a line from the top right corner starts there, a line
/// as long as the right side is 8 long, a line from the middle of the right side starts at 4. Reported behaviour:
/// curves tied to a projection kept where they were while the projection followed its body.
#[test]
fn a_line_tied_to_a_projected_outline_follows_its_rebuilt_body_over_every_tie() {
    let mut faults = Vec::new();
    for tie in [Tie::Collinear, Tie::Coincident, Tie::Equal, Tie::Midpoint] {
        let Outline { mut bench, block, sketch } =
            outline_projected(&format!("projection-tie-{tie:?}"), EntityUse::Construction);
        let held = bench.sketch_held(sketch);
        let Some(top) = projected_line(&held, Side::Top(5.0)) else {
            faults.push(format!("{tie:?}: GUARD the top is projected"));
            continue;
        };
        let Some(right) = projected_line(&held, Side::Right) else {
            faults.push(format!("{tie:?}: GUARD the right side is projected"));
            continue;
        };
        // the sign of the height along the sketch's Y
        let up = held.point_at(top.start).map_or(1.0, |at| at.y.signum());
        let made = bench.draw(
            sketch,
            Shape::Line(LineBy {
                from: Spot::At(Point2 { x: 7.0, y: 6.0 * up }),
                to: Spot::At(Point2 { x: 9.0, y: 7.0 * up }),
            }),
        );
        let drawn = bench.sketch_held(sketch);
        let line = curves(&made)
            .first()
            .and_then(|line| drawn.entities.get(*line))
            .and_then(|entity| if let EntityKind::Line(ends) = entity.kind { Some(ends) } else { None });
        let Some(line) = line else {
            faults.push(format!("{tie:?}: GUARD the line drawn"));
            continue;
        };
        let kind = match tie {
            Tie::Collinear => ConstraintKind::Collinear { first: top, second: line },
            Tie::Coincident => {
                let corner = if held.point_at(top.start).is_some_and(|at| at.x > 0.0) { top.start } else { top.end };
                ConstraintKind::Coincident { first: corner, second: line.start }
            }
            Tie::Equal => ConstraintKind::Equal { first: right, second: line },
            Tie::Midpoint => ConstraintKind::Midpoint { point: line.start, of: right },
        };
        let _tied = bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind,
            if_held: HeldTie::Refused,
        })));
        bench.settle();
        bench.height(block, 8.0);
        bench.settle();
        let held = bench.sketch_held(sketch);
        let start = held.point_at(line.start).unwrap_or(Point2::ORIGIN);
        let end = held.point_at(line.end).unwrap_or(Point2::ORIGIN);
        let stands = match tie {
            Tie::Collinear => (start.y.abs() - 8.0).abs() < 1e-6 && (end.y.abs() - 8.0).abs() < 1e-6,
            Tie::Coincident => (start.x - 5.0).abs() < 1e-6 && (start.y.abs() - 8.0).abs() < 1e-6,
            Tie::Equal => (start.distance(end) - 8.0).abs() < 1e-6,
            Tie::Midpoint => (start.x - 5.0).abs() < 1e-6 && (start.y.abs() - 4.0).abs() < 1e-6,
        };
        if !stands {
            faults.push(format!("{tie:?}: the block made 8 high, the line stands from {start:?} to {end:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE CHECK OF A VALUE ANSWERS WHAT ITS RUN DOES where the sketch stands behind its body: the block made 8 high and
/// rebuilt under a drag that holds its lay back, the projected side is stored 5 high and stands 8 high. A point stands
/// 3 from its top corner, and its distance from the corner below is typed: past 3 + 5 and within 3 + 8 it is taken,
/// short of 8 - 3 and within 5 - 3 it is refused, by the check as by the run.
#[test]
fn a_value_typed_over_a_projection_behind_its_body_is_checked_as_it_is_run() {
    let mut faults = Vec::new();
    for typed in [3.0, 6.0, 10.0, 12.0] {
        let Outline { mut bench, block, sketch } =
            outline_projected(&format!("projection-behind-{typed}"), EntityUse::Construction);
        let held = bench.sketch_held(sketch);
        let right = projected_line(&held, Side::Right).expect("the right side is projected");
        let height = |point| held.point_at(point).map_or(0.0, |at| at.y);
        let (low, high) = if height(right.start).abs() < height(right.end).abs() {
            (right.start, right.end)
        } else {
            (right.end, right.start)
        };
        let up = height(high).signum();
        let made = bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 7.5, y: 5.0 * up })));
        let point = crate::bench::points(&made)[0];
        let distance = |first, size: f64| {
            let kind = ConstraintKind::Distance { first, second: point, axis: qymcad_doc::DistanceAxis::Aligned };
            OpRequest::Sketch(SketchOp::Dimension(AddDimension {
                sketch,
                kind,
                value: ValueInput::Literal(size),
                mode: DimMode::Driving,
                label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
                name: None,
                if_held: HeldSize::Refused,
            }))
        };
        let _near = bench.run(&distance(high, 3.0));
        let _far = bench.run(&distance(low, 5.5));
        let sized = bench.sketch_held(sketch).constraints.iter().filter(|c| c.dimension.is_some()).map(|c| c.id).max();
        let constraint = sized.expect("the distance laid");
        // through the session alone: the bench would let the rebuild land
        let _higher = bench.session.run(&of_height(block, 8.0));
        let still = Point2 { x: 7.5, y: 5.0 * up };
        let drag = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![point], to: still }));
        let _begun = bench.session.gesture(GestureStep::Begin(drag));
        bench.settle();
        let _dropped = bench.session.gesture(GestureStep::Cancel);
        if top_of_projection(&bench, sketch).is_none_or(|top| (top - 5.0).abs() > 1e-6) {
            faults.push(format!("{typed}: GUARD the lay held back, the projection is stored 5 high"));
            continue;
        }
        let key = qymcad_doc::ValueKey::Dimension(qymcad_doc::DimensionValue { sketch, constraint });
        let set = OpRequest::Value(qymcad_ops::ValueOp::SetValue(qymcad_ops::SetValue {
            key,
            input: ValueInput::Literal(typed),
        }));
        let checked = bench.session.check(&set).is_none();
        let taken = matches!(bench.outcome(&set), qymcad_session::OpOutcome::Done { .. });
        let stands = (5.0..=11.0).contains(&typed);
        if checked != stands || taken != stands {
            faults.push(format!("{typed}: holds {stands}, the check takes it {checked}, the run {taken}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
