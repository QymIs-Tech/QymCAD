//! Drawing: every shape of [`Shape`] laid into a sketch as points, curves and the constraints a figure holds itself
//! by, and, where the drawing asks for it, tied to what it landed on and lines up with ([`super::ties`]: a point on a
//! curve or at its middle, a line level, upright, square, parallel or equal to another, a circle touching the curves it
//! was drawn against). A tie the sketch holds already or that would argue with it is left out: the drawing is never
//! refused for a tie it did not ask for by name.

use std::collections::BTreeSet;

use qymcad_curve2::{Curve, Sweep};
use qymcad_doc::{
    AnyId, ConstraintKind, CurveRef, DimLabel, DimMode, Dimension, Edit, EllipseFrame, EllipseSpan, EllipseValues,
    EntityKind, EntityRec, EntityUse, Evaluation, FigureRec, FigureShape, Id, LabelAlong, LabelStand, LinePoints,
    NoteRec, OnCircle, PolygonFrame, RectAnchor, RectCorners, RectDiagonals, RectFrame, RectSides, Refusal, RoundSize,
    SketchPointRec, SplineNode, StoreEdit, TextRec, Turning, Value, evaluate,
};
use qymcad_math::{Angle, Length, Point2, tol};
use qymcad_solver::sketch::SolverConstraint;

use super::counts::{PolygonSides, lay_polygon};
use super::shapes::{PolygonRing, SlotAt, arc_at, ellipse_arc_at, ellipse_at, polygon_ring, rect_corners, slot_at};
use super::solve::{Ground, Independence};
use super::ties::{Axis, along_axis, lined_up, on_curves};
use super::translate::solver_row;
use super::work::Work;
use crate::{
    Applied, CircleBy, DrawShape, LineBy, PolygonBy, PolygonFit, RectBy, Shape, SlotBy, Specs, SplineBy, Spot, Ties,
    TouchPair, TrialProbe,
};

/// What a drawing left to tie: the ties it suggests and the new points that may have landed on a curve.
#[derive(Default)]
struct Drawn {
    /// The ties suggested by the shape itself (level lines, an arc touching the curve it leaves).
    ties: Vec<ConstraintKind>,
    /// The new points, tied to the curves they landed on.
    landed: Vec<Id<SketchPointRec>>,
}

/// Draws a shape, tied, when ties are asked for, as the shape suggests.
pub(super) fn draw(edit: &mut Edit<'_>, op: &DrawShape, probe: &dyn TrialProbe) -> Result<Applied, Refusal> {
    let evaluation = evaluate(edit.view().doc(), &Specs);
    let mut work = Work::open(edit, op.sketch)?;
    let laid = lay_shape(&mut work, op)?;
    if op.ties == Ties::Auto {
        let ties = suggested(&work, &laid, &op.shape);
        let _kept = keep_independent(&mut work, &evaluation, ties, super::solve::Solver::Probe(probe))?;
    }
    work.close()
}

/// What laying a shape left: the curves the sketch held before it, and what it left to tie.
pub(super) struct Laid {
    /// The curves of the sketch before the shape was laid.
    before: BTreeSet<Id<EntityRec>>,
    /// What the drawing left to tie.
    drawn: Drawn,
}

/// The ties a shape laid into `work` suggests ([`super::ties`]): the shape's own (level lines, a round curve touching
/// what it was drawn against), each new point on the curve it landed on, each loose line lined up with the lines
/// drawn before it. Not yet judged against what the sketch holds.
pub(super) fn suggested(work: &Work<'_, '_>, laid: &Laid, shape: &Shape) -> Vec<ConstraintKind> {
    let mut ties = laid.drawn.ties.clone();
    for point in &laid.drawn.landed {
        on_curves(work, *point, &laid.before, &mut ties);
    }
    if lines_drawn(shape) {
        let lines: Vec<Id<EntityRec>> = work
            .sketch
            .entities
            .iter()
            .filter(|e| !laid.before.contains(&e.id) && matches!(e.kind, EntityKind::Line(_)))
            .map(|e| e.id)
            .collect();
        for line in lines {
            lined_up(work, line, &mut ties);
        }
    }
    ties
}

/// Lays the points, curves and own constraints of a shape into `work`, without its ties.
pub(super) fn lay_shape(work: &mut Work<'_, '_>, op: &DrawShape) -> Result<Laid, Refusal> {
    let before: BTreeSet<Id<EntityRec>> = work.sketch.entities.ids().collect();
    let points_before: BTreeSet<Id<SketchPointRec>> = work.sketch.points.ids().collect();
    let mut drawn = Drawn::default();
    let use_ = op.usage;
    match &op.shape {
        Shape::Point(spot) => drawn.landed.push(spot_point(work, *spot)?),
        Shape::Line(by) => line_shape(work, *by, use_, &mut drawn)?,
        Shape::Polyline(by) => polyline(work, by, use_, &mut drawn)?,
        Shape::Rect(by) => rect(work, *by, use_)?,
        Shape::Circle(by) => circle(work, by, use_, &mut drawn.ties)?,
        Shape::Arc(by) => arc(work, *by, use_, &mut drawn)?,
        Shape::Polygon(by) => polygon(work, by)?,
        Shape::Slot(by) => slot(work, by, use_)?,
        Shape::Ellipse(by) => {
            let oval = ellipse_at(&work.sketch, *by).ok_or_else(super::refusals::no_size)?;
            ellipse(work, by.centre, &Curve::Oval(oval), use_)?;
        }
        Shape::EllipseArc(by) => {
            let oval = ellipse_arc_at(&work.sketch, *by).ok_or_else(super::refusals::no_size)?;
            ellipse(work, by.ellipse.centre, &Curve::Oval(oval), use_)?;
        }
        Shape::Spline(by) => spline(work, by, use_)?,
        Shape::Text(by) => text(work, by, use_)?,
        Shape::Note(by) => {
            let id = work.edit.new_id();
            StoreEdit::over(&mut work.sketch.notes).insert(NoteRec { id, at: by.at, text: by.content.clone() })?;
            work.made(AnyId::Note(id));
        }
    }
    landed_where_clicked(work, &op.shape, &points_before, &mut drawn);
    Ok(Laid { before, drawn })
}

/// A line from one spot to another, levelled when it lies along an axis; its new ends landed where clicked.
fn line_shape(work: &mut Work<'_, '_>, by: LineBy, use_: EntityUse, drawn: &mut Drawn) -> Result<(), Refusal> {
    let LineBy { from, to } = by;
    let start = spot_point(work, from)?;
    let end = spot_point(work, to)?;
    work.entity(EntityKind::Line(LinePoints { start, end }), use_)?;
    level(work, LinePoints { start, end }, &mut drawn.ties);
    drawn.landed.extend(new_points(from, start).into_iter().chain(new_points(to, end)));
    Ok(())
}

/// A text laid with its outlines, its height a value of its own.
fn text(work: &mut Work<'_, '_>, by: &crate::TextBy, use_: EntityUse) -> Result<(), Refusal> {
    let id = work.edit.new_id();
    StoreEdit::over(&mut work.sketch.texts).insert(TextRec {
        id,
        at: by.at,
        height: Value::typed(by.height.clone()),
        turn: by.turn,
        text: by.content.clone(),
        usage: use_,
        outlines: by.outlines.clone(),
        font: by.font.clone(),
    })?;
    work.made(AnyId::Text(id));
    Ok(())
}

/// The new points standing where the shape was clicked ([`clicked`]), not counted yet, counted as landed.
fn landed_where_clicked(
    work: &Work<'_, '_>,
    shape: &Shape,
    points_before: &BTreeSet<Id<SketchPointRec>>,
    drawn: &mut Drawn,
) {
    // THE POINTS A DRAWING TOOL PUT DOWN WHERE IT WAS CLICKED are tied to what they landed on, whatever the tool: the
    // corners of a rectangle clicked, a centre, the ends of an arc, the nodes of a spline
    for place in clicked(shape) {
        let landed = work.sketch.points.iter().find(|p| {
            !points_before.contains(&p.id)
                && !drawn.landed.contains(&p.id)
                && p.at.distance(place) <= tol::SAME_POINT.mm
        });
        if let Some(point) = landed.map(|p| p.id) {
            drawn.landed.push(point);
        }
    }
}

/// The places a shape was clicked at where it puts a point of its own (a spot on a point of the sketch is that point
/// already), besides the ends of lines and the end of an arc, which are tied as they are laid.
fn clicked(shape: &Shape) -> Vec<Point2> {
    let at = |spot: &Spot| match spot {
        Spot::At(place) => Some(*place),
        Spot::On(_) => None,
    };
    match shape {
        Shape::Rect(RectBy::Corners { first, opposite }) => at(first).into_iter().chain([*opposite]).collect(),
        Shape::Rect(RectBy::Centre { centre, corner }) => at(centre).into_iter().chain([*corner]).collect(),
        Shape::Rect(RectBy::ThreePoints { first, second, .. }) => at(first).into_iter().chain([*second]).collect(),
        Shape::Circle(CircleBy::Centre { centre, .. }) => at(centre).into_iter().collect(),
        Shape::Arc(crate::ArcBy::Centre { centre, start, .. }) => at(centre).into_iter().chain(at(start)).collect(),
        Shape::Arc(crate::ArcBy::ThreePoints { start, .. }) => at(start).into_iter().collect(),
        Shape::Polygon(by) => at(&by.first).into_iter().collect(),
        Shape::Slot(by) => at(&by.first).into_iter().chain([by.second]).collect(),
        Shape::Ellipse(by) => at(&by.centre).into_iter().collect(),
        Shape::EllipseArc(by) => at(&by.ellipse.centre).into_iter().collect(),
        Shape::Spline(by) => by.nodes.iter().filter_map(at).collect(),
        Shape::Circle(CircleBy::ThreePoints { .. } | CircleBy::Touching { .. })
        | Shape::Arc(crate::ArcBy::Tangent { .. })
        | Shape::Point(_)
        | Shape::Line(_)
        | Shape::Polyline(_)
        | Shape::Text(_)
        | Shape::Note(_) => Vec::new(),
    }
}

/// Whether a shape is drawn as loose lines, which a drawing ties to the lines they line up with; the sides of a figure
/// are held by the figure itself.
fn lines_drawn(shape: &Shape) -> bool {
    match shape {
        Shape::Line(_) | Shape::Polyline(_) => true,
        Shape::Point(_)
        | Shape::Rect(_)
        | Shape::Circle(_)
        | Shape::Arc(_)
        | Shape::Polygon(_)
        | Shape::Slot(_)
        | Shape::Ellipse(_)
        | Shape::EllipseArc(_)
        | Shape::Spline(_)
        | Shape::Text(_)
        | Shape::Note(_) => false,
    }
}

/// A chain of lines, closed when asked.
fn polyline(
    work: &mut Work<'_, '_>,
    by: &crate::PolylineBy,
    use_: EntityUse,
    drawn: &mut Drawn,
) -> Result<(), Refusal> {
    let points: Vec<Id<SketchPointRec>> = by.points.iter().map(|s| spot_point(work, *s)).collect::<Result<_, _>>()?;
    for (spot, point) in by.points.iter().zip(&points) {
        drawn.landed.extend(new_points(*spot, *point));
    }
    let mut pairs: Vec<LinePoints> = points.windows(2).map(|w| LinePoints { start: w[0], end: w[1] }).collect();
    if by.ends == qymcad_doc::SplineEnds::Closed
        && let (Some(first), Some(last)) = (points.first(), points.last())
        && points.len() > 2
    {
        pairs.push(LinePoints { start: *last, end: *first });
    }
    for line in pairs {
        work.entity(EntityKind::Line(line), use_)?;
        level(work, line, &mut drawn.ties);
    }
    Ok(())
}

/// An arc.
fn arc(work: &mut Work<'_, '_>, by: crate::ArcBy, use_: EntityUse, drawn: &mut Drawn) -> Result<(), Refusal> {
    let at = arc_at(&work.sketch, by).ok_or_else(|| super::refusals::arc_no_size(&by))?;
    let centre = match by {
        crate::ArcBy::Centre { centre, .. } => centre_point(work, centre)?,
        crate::ArcBy::ThreePoints { .. } | crate::ArcBy::Tangent { .. } => work.point(at.centre)?,
    };
    let start = match by {
        crate::ArcBy::Centre { start, .. } | crate::ArcBy::ThreePoints { start, .. } => spot_point(work, start)?,
        crate::ArcBy::Tangent { at: point, .. } => point,
    };
    let end = match by {
        crate::ArcBy::ThreePoints { end, .. } => spot_point(work, end)?,
        crate::ArcBy::Centre { .. } | crate::ArcBy::Tangent { .. } => work.point(at.end)?,
    };
    let arc = qymcad_doc::ArcPoints { centre, start, end, turning: at.turning };
    let id = work.entity(EntityKind::Arc(arc), use_)?;
    if let crate::ArcBy::Tangent { from, .. } = by {
        drawn.ties.extend(tangency(work, Touching { other: from, round: id }));
    }
    drawn.landed.push(end);
    Ok(())
}

/// A spline through its nodes, each following its neighbours.
fn spline(work: &mut Work<'_, '_>, by: &SplineBy, use_: EntityUse) -> Result<(), Refusal> {
    let nodes: Vec<SplineNode> = by
        .nodes
        .iter()
        .map(|s| {
            spot_point(work, *s).map(|point| SplineNode {
                point,
                arrive: qymcad_doc::ArriveTangent::Automatic,
                leave: qymcad_doc::LeaveTangent::AsArrived,
            })
        })
        .collect::<Result<_, _>>()?;
    work.entity(EntityKind::Spline { nodes, ends: by.ends }, use_)?;
    Ok(())
}

/// The point of a spot: the point it names, or a new one where it stands. A spot on a point of the sheet's frame (the
/// origin, an axis guide) gets a point of its own there, held coincident with it: the frame is nobody's geometry, and
/// a shape welded into the origin made the origin its corner, so dragging the shape dragged the frame, and the shape
/// counted one point fewer than the released program laid. A shape drawn there after another joins the point the
/// first one took ([`joined`]).
fn spot_point(work: &mut Work<'_, '_>, spot: Spot) -> Result<Id<SketchPointRec>, Refusal> {
    match spot {
        Spot::On(point) if work.sketch.frame.holds(point) => match joined(work, point) {
            Some(corner) => Ok(corner),
            None => own_on_frame(work, point),
        },
        Spot::On(point) => Ok(point),
        Spot::At(at) => work.point(at),
    }
}

/// A point of its own on the frame point `frame`, held coincident with it.
fn own_on_frame(work: &mut Work<'_, '_>, frame: Id<SketchPointRec>) -> Result<Id<SketchPointRec>, Refusal> {
    let at = work.at(frame).unwrap_or(Point2::ORIGIN);
    let own = work.point(at)?;
    work.constraint(ConstraintKind::Coincident { first: frame, second: own })?;
    Ok(own)
}

/// THE POINT A SHAPE DRAWN ON THE FRAME POINT `frame` BEFORE TOOK THERE, held coincident with it: a second shape drawn
/// on the origin joins it, as the released drawing welded the points that met into one (`merge_close_points`). Two
/// lines drawn from the origin laid two corners there, and an angle between them stood on four points for three.
fn joined(work: &Work<'_, '_>, frame: Id<SketchPointRec>) -> Option<Id<SketchPointRec>> {
    work.sketch.constraints.iter().find_map(|c| {
        if let ConstraintKind::Coincident { first, second } = c.kind
            && first == frame
            && !work.sketch.frame.holds(second)
        {
            Some(second)
        } else {
            None
        }
    })
}

/// The point a new spot made, for the ties of what it landed on.
fn new_points(spot: Spot, point: Id<SketchPointRec>) -> Option<Id<SketchPointRec>> {
    match spot {
        Spot::At(_) => Some(point),
        Spot::On(_) => None,
    }
}

/// The centre of a new circle, arc or ellipse: every round curve owns its centre (its radius is the solver's unknown of
/// that centre), so a spot on a point another curve stands on - a corner of a rectangle, a centre - gets a point of its
/// own held coincident with it, and a spot on a point of the sheet's frame gets one held coincident ([`spot_point`]): a
/// circle about the origin made the origin its centre and laid no point of its own. Reported behaviour: a circle whose
/// centre was clicked onto a corner of a rectangle shared the corner, no tie was shown, and the circle could be neither
/// dragged by its centre nor moved - the corner moved with it, and the rectangle pulled it back.
fn centre_point(work: &mut Work<'_, '_>, spot: Spot) -> Result<Id<SketchPointRec>, Refusal> {
    let point = match spot {
        Spot::On(point) if !work.sketch.frame.holds(point) => point,
        Spot::On(point) => match joined(work, point) {
            Some(corner) => corner,
            None => return own_on_frame(work, point),
        },
        Spot::At(_) => return spot_point(work, spot),
    };
    let taken = work.sketch.entities.iter().any(|e| e.kind.stands_on(|on| on == point));
    if !taken {
        return Ok(point);
    }
    let at = work.at(point).unwrap_or(Point2::ORIGIN);
    let own = work.point(at)?;
    work.constraint(ConstraintKind::Coincident { first: point, second: own })?;
    Ok(own)
}

/// A level or upright tie for a line drawn within the lean of an axis ([`super::ties::along_axis`]).
fn level(work: &Work<'_, '_>, line: LinePoints, ties: &mut Vec<ConstraintKind>) {
    let (Some(a), Some(b)) = (work.at(line.start), work.at(line.end)) else {
        return;
    };
    match along_axis(b - a) {
        Some(Axis::Level) => ties.push(ConstraintKind::Horizontal { first: line.start, second: line.end }),
        Some(Axis::Upright) => ties.push(ConstraintKind::Vertical { first: line.start, second: line.end }),
        None => {}
    }
}

/// The constraint that holds `point` on the stored curve `kind`.
pub(super) fn point_on(kind: &EntityKind, entity: Id<EntityRec>, point: Id<SketchPointRec>) -> ConstraintKind {
    match kind {
        EntityKind::Line(line) => ConstraintKind::PointOnLine { point, line: *line },
        EntityKind::Arc(arc) => ConstraintKind::PointOnCircle { point, centre: arc.centre },
        EntityKind::Circle { centre, .. } => ConstraintKind::PointOnCircle { point, centre: *centre },
        EntityKind::Ellipse { frame, .. } => ConstraintKind::PointOnEllipse { point, ellipse: *frame },
        EntityKind::Spline { .. } => ConstraintKind::PointOnCurve { point, curve: CurveRef::Spline { curve: entity } },
    }
}

/// A round curve and the curve it is to touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Touching {
    /// The curve touched.
    pub(super) other: Id<EntityRec>,
    /// The circle or arc that touches it.
    pub(super) round: Id<EntityRec>,
}

/// The constraint that makes `pair.round` (a circle or an arc) touch `pair.other`: the touching of the one rule of
/// two curves touching ([`super::touch::tangency`]), with no end held, since the round curve was laid where it
/// touches.
pub(super) fn tangency(work: &Work<'_, '_>, pair: Touching) -> Option<ConstraintKind> {
    let sketch = &work.sketch;
    let curve = |id: Id<EntityRec>| super::curve_ref_of(sketch, id);
    let pair = TouchPair { first: curve(pair.other)?, second: curve(pair.round)? };
    super::touch::tangency(sketch, &pair).map(|found| found.touching)
}

/// A tie suggested and its row as the solver reads it.
struct RowedTie {
    /// The tie.
    tie: ConstraintKind,
    /// The row.
    row: SolverConstraint,
}

/// Adds the ties one by one, each only where it holds something the sketch does not hold already and argues with
/// nothing, judged by `solver` on the geometry as drawn; answers the ties kept, in order.
pub(super) fn keep_independent(
    work: &mut Work<'_, '_>,
    evaluation: &Evaluation,
    ties: Vec<ConstraintKind>,
    solver: super::solve::Solver<'_>,
) -> Result<Vec<ConstraintKind>, Refusal> {
    let rowed: Vec<RowedTie> = ties
        .into_iter()
        .filter_map(|tie| solver_row(&work.sketch, &tie, None).map(|row| RowedTie { tie, row }))
        .collect();
    let mut kept = Vec::new();
    if rowed.is_empty() {
        return Ok(kept);
    }
    let rows: Vec<SolverConstraint> = rowed.iter().map(|rowed| rowed.row.clone()).collect();
    let mut ground = Ground::of(super::solve::problem_by(&work.sketch, evaluation, solver), &rows);
    for RowedTie { tie, row } in rowed {
        if ground.judge(row.clone(), solver) == Independence::Holds {
            ground.take(work.constraint(tie.clone())?, row);
            kept.push(tie);
        }
    }
    Ok(kept)
}

/// A rectangle: four corners, four sides and the centre, held square by its own constraints, at its turn.
fn rect(work: &mut Work<'_, '_>, by: RectBy, use_: EntityUse) -> Result<(), Refusal> {
    let at = rect_corners(&work.sketch, by).ok_or_else(super::refusals::no_size)?;
    // the corner drawn from is the spot it was drawn from, wherever it stands round the rectangle
    let (drawn, from) = match by {
        RectBy::Corners { first, .. } | RectBy::ThreePoints { first, .. } => {
            let place = super::shapes::spot_at(&work.sketch, first).unwrap_or(at.first);
            let ring = [at.first, at.second, at.third, at.fourth];
            let k = ring.iter().position(|c| c.distance(place) <= tol::SAME_POINT.mm).unwrap_or(0);
            (Some(first), k)
        }
        RectBy::Centre { .. } => (None, 0),
    };
    let mut points = Vec::with_capacity(4);
    for (k, place) in [at.first, at.second, at.third, at.fourth].into_iter().enumerate() {
        points.push(match drawn {
            Some(spot) if k == from => spot_point(work, spot)?,
            Some(_) | None => work.point(place)?,
        });
    }
    let corners = RectCorners { first: points[0], second: points[1], third: points[2], fourth: points[3] };
    let first = points[from];
    let line = |a, b| LinePoints { start: a, end: b };
    let sides = RectSides {
        first: work.entity(EntityKind::Line(line(corners.first, corners.second)), use_)?,
        second: work.entity(EntityKind::Line(line(corners.second, corners.third)), use_)?,
        third: work.entity(EntityKind::Line(line(corners.third, corners.fourth)), use_)?,
        fourth: work.entity(EntityKind::Line(line(corners.fourth, corners.first)), use_)?,
    };
    let (centre, diagonals, anchor) = match by {
        RectBy::Centre { centre, .. } => {
            let centre = spot_point(work, centre)?;
            let diagonals = RectDiagonals {
                first_third: work
                    .entity(EntityKind::Line(line(corners.first, corners.third)), EntityUse::Construction)?,
                second_fourth: work
                    .entity(EntityKind::Line(line(corners.second, corners.fourth)), EntityUse::Construction)?,
            };
            (centre, Some(diagonals), RectAnchor::Centre)
        }
        RectBy::Corners { .. } | RectBy::ThreePoints { .. } => {
            (work.point(at.first.lerp(at.third, 0.5))?, None, RectAnchor::Corner(first))
        }
    };
    let turn = (at.second - at.first).heading();
    let mut own = Vec::new();
    for kind in rect_own(corners, centre, turn) {
        own.push(work.constraint(kind)?);
    }
    let mut curves = vec![sides.first, sides.second, sides.third, sides.fourth];
    if let Some(d) = diagonals {
        curves.extend([d.first_third, d.second_fourth]);
    }
    let id = work.edit.new_id();
    let frame = RectFrame { corners, sides, centre, diagonals, anchor };
    StoreEdit::over(&mut work.sketch.figures).insert(FigureRec {
        id,
        shape: FigureShape::Rectangle(frame),
        curves,
        own,
    })?;
    work.made(AnyId::Figure(id));
    Ok(())
}

/// The constraints a rectangle holds itself by while it holds its own turn: each side at its turn (the first and the
/// third at the turn of the first side, run the same way; the second and the fourth a quarter turn on), and its centre
/// on the middle of the diagonal from the first corner to the third. A turn per side rather than one turn and square
/// sides: a dragged corner changes the size and leaves the turn, the Rotate tool turns all four, and an angle dimension
/// put on a side takes all four away at once ([`rect_free`]).
pub(super) fn rect_own(corners: RectCorners, centre: Id<SketchPointRec>, turn: Angle) -> [ConstraintKind; 5] {
    let line = |start, end| LinePoints { start, end };
    let quarter = Angle::radians(turn.to_radians() + std::f64::consts::FRAC_PI_2);
    [
        ConstraintKind::Orientation { side: line(corners.first, corners.second), turn },
        ConstraintKind::Orientation { side: line(corners.fourth, corners.third), turn },
        ConstraintKind::Orientation { side: line(corners.second, corners.third), turn: quarter },
        ConstraintKind::Orientation { side: line(corners.first, corners.fourth), turn: quarter },
        ConstraintKind::Midpoint { point: centre, of: line(corners.first, corners.third) },
    ]
}

/// The constraints that hold a rectangle's shape when something else holds its turn (an angle dimension on a side):
/// opposite sides parallel and the first two square.
pub(super) fn rect_free(corners: RectCorners) -> [ConstraintKind; 3] {
    let line = |start, end| LinePoints { start, end };
    [
        ConstraintKind::Parallel {
            first: line(corners.first, corners.second),
            second: line(corners.fourth, corners.third),
        },
        ConstraintKind::Parallel {
            first: line(corners.first, corners.fourth),
            second: line(corners.second, corners.third),
        },
        ConstraintKind::Perpendicular {
            first: line(corners.first, corners.second),
            second: line(corners.first, corners.fourth),
        },
    ]
}

/// A circle.
fn circle(
    work: &mut Work<'_, '_>,
    by: &CircleBy,
    use_: EntityUse,
    ties: &mut Vec<ConstraintKind>,
) -> Result<(), Refusal> {
    let round = super::check::circle_at(super::work::numbers(work.edit).as_ref(), &work.sketch, by)
        .ok_or_else(|| super::refusals::circle_no_size(by))?;
    let centre = match by {
        CircleBy::Centre { centre, .. } => centre_point(work, *centre)?,
        CircleBy::ThreePoints { .. } | CircleBy::Touching { .. } => work.point(round.centre)?,
    };
    let id = work.entity(EntityKind::Circle { centre, radius: Length::mm(round.radius) }, use_)?;
    if let CircleBy::Touching { curves, radius, .. } = by {
        let value = Dimension {
            value: Value::typed(radius.clone()),
            mode: DimMode::Driving,
            label: default_label(),
            kept: None,
        };
        work.constraint_with(ConstraintKind::Diameter { centre, size: RoundSize::Radius }, Some(value))?;
        for curve in curves {
            ties.extend(tangency(work, Touching { other: *curve, round: id }));
        }
    }
    Ok(())
}

/// The label of a dimension left where the view puts it.
pub(super) fn default_label() -> DimLabel {
    DimLabel { stand: LabelStand::Default, along: LabelAlong::Default }
}

/// A regular polygon: its construction circle and its sides, laid as every polygon is laid. By a side, the centre
/// stands the apothem `side / (2 tan(pi/n))` to the left of the way from the first end to the second, and the second
/// end is the first corner.
fn polygon(work: &mut Work<'_, '_>, by: &PolygonBy) -> Result<(), Refusal> {
    let sides = super::check::polygon_sides(super::work::numbers(work.edit).as_ref(), &by.sides)
        .ok_or_else(super::refusals::no_size)?;
    let PolygonRing { middle, radius, first } =
        polygon_ring(&work.sketch, by, sides).ok_or_else(super::refusals::no_size)?;
    let centre = match by.fit {
        PolygonFit::Inscribed | PolygonFit::Circumscribed => centre_point(work, by.first)?,
        PolygonFit::Edge => work.point(middle)?,
    };
    // circumscribed, the circle is the one the sides touch: its radius the apothem, the corners `r / cos(pi/n)` out
    let on_circle = match by.fit {
        PolygonFit::Inscribed | PolygonFit::Edge => OnCircle::Corners,
        PolygonFit::Circumscribed => OnCircle::Sides,
    };
    let circle_radius = match on_circle {
        OnCircle::Corners => radius,
        OnCircle::Sides => radius * qymcad_curve2::polygon::RegularRing::apothem_share(sides),
    };
    let circle =
        work.entity(EntityKind::Circle { centre, radius: Length::mm(circle_radius) }, EntityUse::Construction)?;
    let id = work.edit.new_id();
    // the turn it was drawn at held, the angle of its first corner from the centre: with its size and its centre held
    // the polygon is defined; the turn is a number of the polygon the person changes in its field, and a tie that
    // turns a side takes it over (`prep::polygon_gives_turn`). Reported behaviour: a polygon with its dimension and
    // its centre anchored stood yellow, its turn free.
    let turn = Some(Value::literal(Angle::radians(first).to_degrees()));
    let frame = PolygonFrame { circle, on_circle, sides: Value::typed(by.sides.clone()), turn };
    StoreEdit::over(&mut work.sketch.figures).insert(FigureRec {
        id,
        shape: FigureShape::Polygon(frame),
        curves: vec![circle],
        own: Vec::new(),
    })?;
    work.made(AnyId::Figure(id));
    lay_polygon(work, id, PolygonSides { count: sides, first: Some(first) })?;
    // the radius held by a driving dimension of the circle, so the polygon keeps its size while its centre stays free;
    // its leader half a side round from the first corner, into the gap between two corners, where the first corner (the
    // place the polygon was dragged to) would stand under the caption
    let label = DimLabel {
        stand: LabelStand::Toward(Angle::radians(
            first - qymcad_curve2::polygon::RegularRing::half_step(sides).to_radians(),
        )),
        along: LabelAlong::Default,
    };
    let held = Dimension { value: Value::literal(circle_radius), mode: DimMode::Driving, label, kept: None };
    work.constraint_with(ConstraintKind::Diameter { centre, size: RoundSize::Radius }, Some(held))?;
    Ok(())
}

/// A slot: two straight sides touching two end arcs of one radius.
fn slot(work: &mut Work<'_, '_>, by: &SlotBy, use_: EntityUse) -> Result<(), Refusal> {
    let width = super::check::number(super::work::numbers(work.edit).as_ref(), &by.width).unwrap_or(0.0);
    let SlotAt { first: a, second: b, up } = slot_at(&work.sketch, by, width).ok_or_else(super::refusals::no_size)?;
    let first = centre_point(work, by.first)?;
    let second = work.point(b)?;
    let p1 = work.point(a + up)?;
    let p2 = work.point(b + up)?;
    let p3 = work.point(b - up)?;
    let p4 = work.point(a - up)?;
    let arc = |centre, start, end| qymcad_doc::ArcPoints { centre, start, end, turning: Turning::CounterClockwise };
    // the curves in the order a slot's sizes are read by: the side through the first ends of the arcs, the end about
    // the second centre (its two points the width is measured between), the other side, the end about the first centre
    let top = LinePoints { start: p1, end: p2 };
    let bottom = LinePoints { start: p3, end: p4 };
    let curves = vec![
        work.entity(EntityKind::Line(top), use_)?,
        work.entity(EntityKind::Arc(arc(second, p3, p2)), use_)?,
        work.entity(EntityKind::Line(bottom), use_)?,
        work.entity(EntityKind::Arc(arc(first, p1, p4)), use_)?,
    ];
    let tangent = |line, centre| ConstraintKind::Tangent { line, centre, fallback_radius: Length::mm(width / 2.0) };
    let own = vec![
        work.constraint(tangent(top, first))?,
        work.constraint(tangent(top, second))?,
        work.constraint(tangent(bottom, first))?,
        work.constraint(tangent(bottom, second))?,
        work.constraint(ConstraintKind::EqualRadius { first_centre: first, second_centre: second })?,
    ];
    let id = work.edit.new_id();
    StoreEdit::over(&mut work.sketch.figures).insert(FigureRec { id, shape: FigureShape::Slot, curves, own })?;
    work.made(AnyId::Figure(id));
    Ok(())
}

/// An ellipse or an arc of one, its centre on the spot.
fn ellipse(work: &mut Work<'_, '_>, centre: Spot, curve: &Curve, use_: EntityUse) -> Result<(), Refusal> {
    let Curve::Oval(oval) = curve else {
        return Err(super::refusals::no_size());
    };
    // its centre is its own, as a circle's is ([`centre_point`]): an ellipse about a corner holds it by a tie
    let frame = EllipseFrame {
        centre: centre_point(work, centre)?,
        major: work.point(oval.centre + oval.major)?,
        minor: work.point(oval.centre + oval.minor)?,
    };
    let span = match oval.sweep {
        Sweep::Whole => None,
        Sweep::Part(_) => Some(EllipseSpan {
            from: work.point(curve.at(0.0))?,
            to: work.point(curve.at(1.0))?,
            turning: Turning::CounterClockwise,
        }),
    };
    let values = Box::new(EllipseValues { width: None, height: None, turn: None });
    work.entity(EntityKind::Ellipse { frame, span, values }, use_)?;
    Ok(())
}
