//! Items of a sketch deleted, texts and notes rewritten, the size of a rectangle or a slot set, and points dragged.
//!
//! A delete takes the items by the one delete policy ([`crate::remove`]); besides, the points of a deleted curve that
//! no curve stands on any more go with it, a figure that lost a curve takes its own constraints along, and a
//! constraint naming a deleted line by its two ends goes when no line of the sketch runs between them any more.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    AnyId, ConstraintKind, CurveRef, DimMode, Edit, EntityKind, FigureShape, Id, LinePoints, Refusal, SketchPointRec,
    SketchRec, StoreEdit, ValueInput,
};

use super::counts::{PolygonSides, drop_records, lay_polygon, sides_of};
use super::geometry::axes;
use super::shapes::is_line_between;
use super::sizes::{SizeKept, figure_measure, held_dimension, lay_sizes, write_values};
use super::work::Work;
use crate::remove::{Gathered, remove_all};
use crate::{
    Applied, Cascade, DeleteItems, DragPoints, FigureSize, PlacePoints, SetFigure, SetNote, SetText, SketchItems,
    SketchSize,
};
use qymcad_math::Point2;
use qymcad_solver::sketch::{Drag, SketchResult};

/// The roots a choice of items names.
fn roots(items: &SketchItems) -> Vec<AnyId> {
    let mut out: Vec<AnyId> = items.points.iter().map(|p| AnyId::SketchPoint(*p)).collect();
    out.extend(items.entities.iter().map(|e| AnyId::Entity(*e)));
    out.extend(items.constraints.iter().map(|c| AnyId::Constraint(*c)));
    out.extend(items.texts.iter().map(|t| AnyId::Text(*t)));
    out.extend(items.notes.iter().map(|n| AnyId::Note(*n)));
    out
}

/// Whether `point` is a point of a projection that follows its body: the body sets where it stands, so it is neither
/// dragged nor deleted by itself.
#[must_use]
pub fn follows_body(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    following(sketch).any(|projection| projection.points.contains(&point))
}

/// The curves of `sketch` a projection that follows its body lays: the body sets them at every rebuild. All of them at
/// once: asked of one curve after another, a sketch of n projected curves walked n * n of them for every scene made.
#[must_use]
pub fn curves_following(sketch: &SketchRec) -> BTreeSet<Id<qymcad_doc::EntityRec>> {
    following(sketch).flat_map(|projection| projection.curves.iter().map(|laid| laid.entity)).collect()
}

/// The projections of `sketch` that follow their body.
fn following(sketch: &SketchRec) -> impl Iterator<Item = &qymcad_doc::ProjectionRec> {
    sketch.projections.iter().filter(|projection| projection.follow == qymcad_doc::ProjectionFollow::Associative)
}

/// Deletes items of a sketch. A point of a projection that follows its body, named by itself, is left out: the body
/// sets where it stands; a curve of the projection named cuts it, its points with it.
pub(crate) fn delete_items(edit: &mut Edit<'_>, op: &DeleteItems) -> Result<Applied, Refusal> {
    let mut asked = roots(&op.items);
    if let Some(sketch) = edit.view().sketch(op.sketch) {
        asked.retain(|id| !matches!(id, AnyId::SketchPoint(point) if follows_body(sketch, *point)));
    }
    let gathered = Gathered::of(edit.view().as_view());
    let first = gathered.deletion(&asked, Cascade::Alone);
    if let Some(sketch) = edit.view().sketch(op.sketch) {
        asked.extend(left_over(sketch, &first));
        asked.extend(lone_middles(sketch, &first));
        asked.extend(anchors_let_go(sketch, &first));
    }
    let doomed = gathered.deletion(&asked, Cascade::Alone);
    let kept = edit.view().sketch(op.sketch).map(|sketch| kept_sides(sketch, &doomed)).unwrap_or_default();
    remove_all(edit, &doomed)?;
    let mut work = Work::open(edit, op.sketch)?;
    for sides in &kept {
        for kind in side_ties(&work, sides) {
            work.constraint(kind)?;
        }
    }
    super::rect::take_turns_back(&mut work)?;
    let made = work.close()?.made;
    Ok(Applied { made, removed: doomed.into_iter().collect() })
}

/// The sides a broken rectangle keeps, in order round it, each `None` where it was deleted.
struct KeptSides {
    /// The four places round the rectangle.
    ring: [Option<LinePoints>; 4],
}

/// The sides of every rectangle the delete breaks but does not take whole.
fn kept_sides(sketch: &SketchRec, doomed: &BTreeSet<AnyId>) -> Vec<KeptSides> {
    let line = |entity: Id<qymcad_doc::EntityRec>| {
        if doomed.contains(&AnyId::Entity(entity)) {
            return None;
        }
        match sketch.entities.get(entity)?.kind {
            EntityKind::Line(line) => Some(line),
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                None
            }
        }
    };
    sketch
        .figures
        .iter()
        .filter(|figure| doomed.contains(&AnyId::Figure(figure.id)))
        .filter_map(|figure| match &figure.shape {
            FigureShape::Rectangle(frame) => {
                let sides = frame.sides;
                Some(KeptSides { ring: [sides.first, sides.second, sides.third, sides.fourth].map(line) })
            }
            FigureShape::Polygon(_) | FigureShape::Slot => None,
        })
        .filter(|kept| kept.ring.iter().flatten().count() > 0)
        .collect()
}

/// THE TIES THE LINES OF A BROKEN RECTANGLE KEEP, as a person's lines would be held: a side standing level is held
/// Horizontal, one standing upright Vertical, two sides meeting square on a rectangle turned off the axes
/// Perpendicular, and the two sides left across from each other where one side went Equal. Reported behaviour: a side of
/// a rectangle deleted left the other lines held by nothing, though they still stood level and square.
fn side_ties(work: &Work<'_, '_>, kept: &KeptSides) -> Vec<ConstraintKind> {
    let direction = |line: LinePoints| Some(work.at(line.end)? - work.at(line.start)?);
    // a side stands on an axis when it leans off it by no more than two lines held parallel may
    let slope = qymcad_math::tol::PARALLEL.to_radians().tan();
    let level = |line: LinePoints| direction(line).is_some_and(|d| d.y.abs() <= d.x.abs() * slope);
    let upright = |line: LinePoints| direction(line).is_some_and(|d| d.x.abs() <= d.y.abs() * slope);
    let mut ties = Vec::new();
    for line in kept.ring.iter().flatten().copied() {
        if level(line) {
            ties.push(ConstraintKind::Horizontal { first: line.start, second: line.end });
        } else if upright(line) {
            ties.push(ConstraintKind::Vertical { first: line.start, second: line.end });
        }
    }
    let on_axes = kept.ring.iter().flatten().all(|line| level(*line) || upright(*line));
    if !on_axes {
        for at in 0..4 {
            if let (Some(first), Some(second)) = (kept.ring[at], kept.ring[(at + 1) % 4]) {
                ties.push(ConstraintKind::Perpendicular { first, second });
            }
        }
    }
    if kept.ring.iter().flatten().count() == 3 {
        let gone = kept.ring.iter().position(Option::is_none);
        let across = gone.and_then(|gone| Some([kept.ring[(gone + 1) % 4]?, kept.ring[(gone + 3) % 4]?]));
        if let Some([first, second]) = across {
            ties.push(ConstraintKind::Equal { first, second });
        }
    }
    ties
}

/// What goes with a delete besides what the policy takes: orphaned points, the own constraints of broken figures, and
/// the constraints on deleted lines.
fn left_over(sketch: &SketchRec, doomed: &BTreeSet<AnyId>) -> Vec<AnyId> {
    let going = |e: AnyId| doomed.contains(&e);
    let staying: Vec<&qymcad_doc::EntityRec> = sketch.entities.iter().filter(|e| !going(AnyId::Entity(e.id))).collect();
    let used: BTreeSet<Id<SketchPointRec>> = staying.iter().flat_map(|e| e.kind.points()).collect();
    let mut out = Vec::new();
    let mut lines: Vec<LinePoints> = Vec::new();
    for entity in sketch.entities.iter().filter(|e| going(AnyId::Entity(e.id))) {
        out.extend(
            entity
                .kind
                .points()
                .into_iter()
                .filter(|p| !used.contains(p) && !sketch.frame.holds(*p))
                .map(AnyId::SketchPoint),
        );
        if let EntityKind::Line(line) = entity.kind {
            lines.push(line);
        }
    }
    for figure in sketch.figures.iter().filter(|f| going(AnyId::Figure(f.id))) {
        out.extend(figure.own.iter().map(|c| AnyId::Constraint(*c)));
        // A RECTANGLE LOSING A SIDE IS BROKEN: its diagonals go with the side, and its centre - a point of the rectangle
        // no curve stands on - with them; four plain lines are left, with nothing of the rectangle on them
        if let FigureShape::Rectangle(frame) = &figure.shape {
            if let Some(d) = frame.diagonals {
                out.extend([AnyId::Entity(d.first_third), AnyId::Entity(d.second_fourth)]);
            }
            if !sketch.frame.holds(frame.centre) {
                out.push(AnyId::SketchPoint(frame.centre));
            }
        }
    }
    let axis = axes(sketch);
    let stands = |line: LinePoints| axis.contains(&line) || staying.iter().any(|e| is_line_between(&e.kind, line));
    let lost: Vec<LinePoints> = lines.into_iter().filter(|l| !stands(*l)).collect();
    let names_lost = |line: &LinePoints| lost.iter().any(|l| is_line_between(&EntityKind::Line(*l), *line));
    for constraint in sketch.constraints.iter() {
        if line_refs(&constraint.kind).iter().any(names_lost) {
            out.push(AnyId::Constraint(constraint.id));
        }
    }
    out
}

/// THE MIDDLE OF A LINE A DELETED MIDPOINT HELD goes with it where nothing else stands on it or names it: no debris is
/// left behind.
pub(super) fn lone_middles(sketch: &SketchRec, doomed: &BTreeSet<AnyId>) -> Vec<AnyId> {
    let going = |c: Id<qymcad_doc::ConstraintRec>| doomed.contains(&AnyId::Constraint(c));
    sketch
        .constraints
        .iter()
        .filter(|c| going(c.id))
        .filter_map(|c| if let ConstraintKind::Midpoint { point, .. } = c.kind { Some(point) } else { None })
        .filter(|p| !sketch.frame.holds(*p))
        .filter(|p| !sketch.entities.iter().any(|e| e.kind.stands_on(|on| on == *p)))
        .filter(|p| !sketch.constraints.iter().filter(|c| !going(c.id)).any(|c| c.kind.ties_point(*p)))
        .map(AnyId::SketchPoint)
        .collect()
}

/// THE POINTS A DELETED DIMENSION STOOD ON BY ITSELF ([`SketchRec::dimension_anchors`]) go with it, their ties with
/// them, where no dimension left stands on them and no curve left is drawn on them: what the dimension made for itself
/// is not left behind.
pub(super) fn anchors_let_go(sketch: &SketchRec, doomed: &BTreeSet<AnyId>) -> Vec<AnyId> {
    let going = |c: Id<qymcad_doc::ConstraintRec>| doomed.contains(&AnyId::Constraint(c));
    let anchors = sketch.dimension_anchors();
    let drawn_on = |point| {
        let staying = sketch.entities.iter().filter(|e| !doomed.contains(&AnyId::Entity(e.id)));
        staying.into_iter().any(|e| e.kind.stands_on(|on| on == point))
    };
    let mut out = Vec::new();
    for point in anchors.points {
        let measured_still =
            sketch.constraints.iter().any(|c| c.dimension.is_some() && !going(c.id) && c.kind.ties_point(point));
        if measured_still || drawn_on(point) {
            continue;
        }
        out.push(AnyId::SketchPoint(point));
        let ties = sketch.constraints.iter().filter(|c| anchors.ties.contains(&c.id));
        out.extend(ties.filter(|c| c.kind.ties_point(point)).map(|c| AnyId::Constraint(c.id)));
    }
    out
}

/// The lines a constraint names by their ends.
fn line_refs(kind: &ConstraintKind) -> Vec<LinePoints> {
    match kind {
        ConstraintKind::Orientation { side, .. } => vec![*side],
        ConstraintKind::Parallel { first, second }
        | ConstraintKind::Perpendicular { first, second }
        | ConstraintKind::Equal { first, second }
        | ConstraintKind::Collinear { first, second }
        | ConstraintKind::AngleLines { first, second } => vec![*first, *second],
        ConstraintKind::Tangent { line, .. }
        | ConstraintKind::PointOnLine { line, .. }
        | ConstraintKind::DistancePL { line, .. }
        | ConstraintKind::Midpoint { of: line, .. }
        | ConstraintKind::Symmetric { axis: line, .. } => vec![*line],
        ConstraintKind::CurveDistance { from, to } => [from, to]
            .into_iter()
            .filter_map(|c| match c {
                CurveRef::Line(line) => Some(*line),
                CurveRef::Point { .. }
                | CurveRef::Round { .. }
                | CurveRef::Arc(_)
                | CurveRef::Oval { .. }
                | CurveRef::Spline { .. } => None,
            })
            .collect(),
        ConstraintKind::Fixed { .. }
        | ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Horizontal { .. }
        | ConstraintKind::Vertical { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Distance { .. }
        | ConstraintKind::Angle { .. }
        | ConstraintKind::CircleTangent { .. }
        | ConstraintKind::EqualRadius { .. }
        | ConstraintKind::PointOnCircle { .. }
        | ConstraintKind::PointOnEllipse { .. }
        | ConstraintKind::PointOnCurve { .. }
        | ConstraintKind::TangentCurves { .. }
        | ConstraintKind::Concentric { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::ArcLength { .. }
        | ConstraintKind::MidpointOnArc { .. } => Vec::new(),
    }
}

/// Rewrites a text with the outlines the tool traced for it.
pub(super) fn set_text(edit: &mut Edit<'_>, op: &SetText) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let mut texts = StoreEdit::over(&mut work.sketch.texts);
    let text = texts.get_mut(op.text).ok_or_else(|| Refusal::gone(AnyId::Text(op.text)))?;
    text.text.clone_from(&op.content);
    text.outlines.clone_from(&op.outlines);
    text.font.clone_from(&op.font);
    work.close()?;
    if let Some(height) = &op.height {
        let key = qymcad_doc::ValueKey::SketchItem(qymcad_doc::SketchItemValue {
            sketch: op.sketch,
            item: qymcad_doc::SketchItem::TextHeight(op.text),
        });
        qymcad_doc::set_value(edit, key, height, &crate::Specs)?;
    }
    Ok(Applied::in_place())
}

/// Rewrites a note.
pub(super) fn set_note(edit: &mut Edit<'_>, op: &SetNote) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let mut notes = StoreEdit::over(&mut work.sketch.notes);
    let note = notes.get_mut(op.note).ok_or_else(|| Refusal::gone(AnyId::Note(op.note)))?;
    note.text.clone_from(&op.content);
    work.close()?;
    Ok(Applied::in_place())
}

/// Drags points: the first to `to`, the others by as much.
pub(super) fn drag(edit: &mut Edit<'_>, op: &DragPoints, probe: &dyn crate::TrialProbe) -> Result<Applied, Refusal> {
    let evaluation = super::work::numbers(edit);
    let floor = edit.base().view().sketch(op.sketch).map(round_radii).unwrap_or_default();
    probe.settle().kept().holding(op.sketch, |layouts| {
        let doors = DragDoors {
            solve: &mut |problem, led| probe.drag_sketch(problem, led),
            problem: &mut |sketch, evaluation| probe.sketch_problem(sketch, evaluation),
            preparing: &mut layouts.preparing,
            floor: &floor,
            led: None,
        };
        drag_solving(edit, op, &evaluation, doors)
    })
}

/// What a drag of sketch points asks of its caller: the solve of the pull, and the problem the sketch puts to the
/// solver, from the memo the caller keeps (the probe's for a run, the gesture's own for a frame) - built whole, a frame
/// among 4 096 lines walked every record of the sketch four times.
pub(super) struct DragDoors<'d> {
    /// The solve of the pull.
    pub(super) solve: &'d mut dyn FnMut(&qymcad_solver::sketch::SketchProblem, Drag) -> crate::SolveAnswer,
    /// The problem `sketch` puts to the solver with the numbers of the evaluation, as `sketch_problem` builds it.
    pub(super) problem: &'d mut dyn FnMut(&SketchRec, &qymcad_doc::Evaluation) -> qymcad_solver::sketch::SketchProblem,
    /// What the preparing of the sketch remembers: the settle's for a run, the gesture's own for a frame.
    pub(super) preparing: &'d mut super::preparing::KeptPreparing,
    /// The size of every circle and arc (its radius) and of every side of a polygon (its length) as the drag began
    /// ([`round_radii`]): a frame that shrinks one below [`LEAST_DRAGGED_SHARE`] of it is not written.
    pub(super) floor: &'d BTreeMap<Id<qymcad_doc::EntityRec>, f64>,
    /// Where the frame before led the first point to; none in the first frame and in a run. The points gripped beside it go by as
    /// much as the pointer went since, not since where the first point stands: a point its constraints hold short of
    /// the pointer stands behind it, and the others went over the way it lagged again in every frame - a spline tied to
    /// the X axis, led 4 mm up in 12 frames beside a line, sent the line 21 mm.
    pub(super) led: Option<Point2>,
}

/// How small a circle or an arc a drag may leave it, as a share of its radius when the drag began: below a tenth the
/// frame is not written and the round stops where it stood, as at a stop - the neighbours pulling a free radius to
/// nothing collapsed it into a point it did not grow back from. Reported behaviour: a circle with no size of its own,
/// held by its neighbours, dragged, could shrink into a point.
const LEAST_DRAGGED_SHARE: f64 = 0.1;

/// The size of every circle and arc of `sketch` (its radius) and of every side of a polygon (its length), by its
/// curve: what a drag holds a round and a polygon to. A polygon whose corner is dragged through its centre has a
/// solution with every side of no length, every corner on one point of its circle; the solve fell into it and the
/// polygon did not grow back. Reported behaviour: a polygon dragged by a corner through its centre fell apart.
pub(super) fn round_radii(sketch: &SketchRec) -> BTreeMap<Id<qymcad_doc::EntityRec>, f64> {
    let mut sizes = BTreeMap::new();
    for entity in sketch.entities.iter() {
        if let Some(radius) = sketch.radius_of(entity) {
            sizes.insert(entity.id, radius.mm);
        }
    }
    let polygon_sides = sketch
        .figures
        .iter()
        .filter(|figure| matches!(figure.shape, FigureShape::Polygon(_)))
        .flat_map(|figure| figure.curves.iter().copied());
    for side in polygon_sides {
        if let Some(qymcad_curve2::Curve::Line(line)) = sketch.entities.get(side).and_then(|e| sketch.curve(e)) {
            sizes.insert(side, line.from.distance(line.to));
        }
    }
    sizes
}

/// The rounds and the sides of a polygon of `sketch` that stand below the share of their size in `floor` they may
/// shrink to.
fn collapsed(sketch: &SketchRec, floor: &BTreeMap<Id<qymcad_doc::EntityRec>, f64>) -> Vec<Id<qymcad_doc::EntityRec>> {
    let below = |entity: Id<qymcad_doc::EntityRec>, began: f64| {
        let now = sketch.entities.get(entity).and_then(|record| sketch.curve(record));
        let least = LEAST_DRAGGED_SHARE * began;
        match now {
            Some(qymcad_curve2::Curve::Round(arc)) => arc.radius < least,
            Some(qymcad_curve2::Curve::Line(line)) => line.from.distance(line.to) < least,
            // a curve shrunk to a point lays no curve at all
            None => sketch.entities.get(entity).is_some(),
            Some(qymcad_curve2::Curve::Oval(_) | qymcad_curve2::Curve::Spline(_)) => false,
        }
    };
    floor.iter().filter_map(|(entity, began)| below(*entity, *began).then_some(*entity)).collect()
}

/// The rounds of `sketch` whose centre is the point led, `lead`, or one of `moved` (gripped with it, or carried by
/// it): dragged by its centre, a round goes whole. A round a dimension or a fix sizes already is held by it.
fn rounds_centred_on(
    sketch: &SketchRec,
    moved: &BTreeSet<Id<SketchPointRec>>,
    lead: Id<SketchPointRec>,
) -> Vec<Id<qymcad_doc::EntityRec>> {
    let sized = |centre: Id<SketchPointRec>| {
        sketch.constraints.iter().any(|c| {
            matches!(c.kind,
                ConstraintKind::Diameter { centre: of, .. } | ConstraintKind::FixedRadius { centre: of } if of == centre)
        })
    };
    sketch
        .entities
        .iter()
        .filter(|entity| {
            entity
                .kind
                .round_centre()
                .is_some_and(|centre| (centre == lead || moved.contains(&centre)) && !sized(centre))
        })
        .map(|entity| entity.id)
        .collect()
}

/// The rounds whose radius a frame holds, and the sizes it holds them at.
#[derive(Clone, Copy)]
struct Shrunk<'s> {
    rounds: &'s [Id<qymcad_doc::EntityRec>],
    floor: &'s BTreeMap<Id<qymcad_doc::EntityRec>, f64>,
}

/// `problem` with the radius of every round of `shrunk` held at its size there
/// ([`super::translate::RowKey::HeldRadius`]); a side of a polygon is held by its steps already, and a round whose
/// radius a dimension drives is held by it.
fn held_rounds(
    mut problem: qymcad_solver::sketch::SketchProblem,
    sketch: &SketchRec,
    shrunk: Shrunk<'_>,
) -> qymcad_solver::sketch::SketchProblem {
    for round in shrunk.rounds {
        let centre = sketch.entities.get(*round).and_then(|entity| entity.kind.round_centre());
        let Some(centre) = centre else { continue };
        let Some(began) = shrunk.floor.get(round) else { continue };
        let constraint = qymcad_solver::sketch::SolverConstraint::Radius {
            centre: super::translate::pk(centre),
            value: qymcad_math::Length::mm(*began),
        };
        problem
            .constraints
            .push(super::translate::intrinsic(super::translate::RowKey::HeldRadius.key(round.raw()), constraint));
    }
    problem
}

/// THE ONE DRAG OF SKETCH POINTS, with the values `evaluation`: the first point gripped led by the pointer through the
/// solver's soft pull (`solve`, a request whose drag is that point, the request the released program solved a frame
/// of a drag by), the drag of a run ([`drag`], the probe's solve) and of a frame of a held gesture ([`super::frames`],
/// a solve that keeps its layout). Around the pull, as the released frame laid it:
/// - a shape dragged by its centre goes with it as a whole: what the centre carries (the corners of a rectangle, the
///   ends of an arc, the axis ends of an ellipse) is moved with it before the solve, the centre with them. Left where
///   they stood, the drag pulled the centre alone: the middle of a rectangle's diagonal pulled it back by the two
///   corners on it, and an ellipse turned and changed shape about its axis ends;
/// - the other points gripped go by as much and are held there;
/// - a rectangle changes its size from where it was drawn: the corner across from a corner dragged alone is held (or
///   the centre a rectangle was drawn from).
///
/// A point the sketch holds still (a pin, the frame, what a projection or an offset lays) is not moved.
pub(super) fn drag_solving(
    edit: &mut Edit<'_>,
    op: &DragPoints,
    evaluation: &qymcad_doc::Evaluation,
    doors: DragDoors<'_>,
) -> Result<Applied, Refusal> {
    let DragDoors { solve, problem: problem_of, preparing, floor, led } = doors;
    let before = edit.base().view().sketch(op.sketch).cloned();
    let mut work = Work::open(edit, op.sketch)?;
    let Some((&lead, others)) = op.grip.split_first() else {
        return Err(Refusal::gone(AnyId::Sketch(op.sketch)));
    };
    let Some(start) = work.at(lead) else {
        return Err(Refusal::gone(AnyId::Sketch(op.sketch)));
    };
    // what the first point carries alone stands about it, wherever the solve left it
    let by = op.to - led.filter(|_| !others.is_empty()).unwrap_or(start);
    let still = super::translate::held_points(&work.sketch);
    let carried = carried_with(&work.sketch, lead);
    let mut moved: BTreeSet<Id<SketchPointRec>> = others.iter().copied().collect();
    if !carried.is_empty() {
        moved.insert(lead);
        moved.extend(carried);
    }
    for point in &moved {
        if !still.contains(point)
            && let Some(at) = work.at(*point)
        {
            work.move_point(*point, at + by);
        }
    }
    let mut held: Vec<Id<SketchPointRec>> = others.to_vec();
    let size = super::rect::SizeRead { now: &work.sketch, before: before.as_ref(), led: Some(lead) };
    held.extend(preparing.held_for_size(size));
    super::touch::touchings_follow(&mut work.sketch, preparing.index());
    // the size of every round as this frame begins: a round dragged by its centre keeps it (the circle goes whole, its
    // tangent neighbours following), and so does one the pull would shrink to nothing
    let sizes = round_radii(&work.sketch);
    let by_centre = rounds_centred_on(&work.sketch, &moved, lead);
    let keys: BTreeSet<_> = held.iter().filter(|p| **p != lead).map(|p| super::translate::pk(*p)).collect();
    // one solve of the frame: the points gripped with the lead and the corners a size holds kept still, the rounds of
    // `rounds` held at their size; a frame of a drag is a compromise with the pointer until the release solves it, so
    // what the solve reached is written whatever it leaves, as the released frame wrote it. `false` for a sketch with
    // nothing to solve.
    let mut pull = |work: &mut Work<'_, '_>, rounds: &[Id<qymcad_doc::EntityRec>]| {
        let problem = problem_of(&work.sketch, evaluation);
        if problem.constraints.is_empty() {
            return false;
        }
        let kept = Shrunk { rounds, floor: &sizes };
        let holding = held_rounds(super::translate::held_still(&problem, &keys), &work.sketch, kept);
        if let crate::SolveAnswer::Solved(solution) =
            solve(&holding, Drag { point: super::translate::pk(lead), to: op.to })
        {
            let (SketchResult::Solved { geometry } | SketchResult::Unsolved { best: geometry, .. }) = solution.result();
            super::solve::write_back(&mut work.sketch, &holding, geometry);
        }
        true
    };
    if !pull(&mut work, &by_centre) && !still.contains(&lead) {
        work.move_point(lead, op.to);
    }
    let shrunk = collapsed(&work.sketch, floor);
    if !shrunk.is_empty() {
        // the round the pull shrank is held at its size and the frame solved again: the neighbours move round it
        // rather than collapse it into a point
        let rounds: Vec<_> = shrunk.iter().chain(&by_centre).copied().collect();
        let _solved = pull(&mut work, &rounds);
        if !collapsed(&work.sketch, floor).is_empty() {
            // not written: the round stops where the frame before left it
            return Ok(Applied::in_place());
        }
    }
    work.close()?;
    Ok(Applied::in_place())
}

/// PLACES POINTS WHERE TYPED: each point of `op` that the sketch does not hold still goes to its place, and the sketch
/// is solved with them held there, so the ties of what they stand on follow (the ends of an arc stay on its round, a
/// line tangent to it stays tangent). A place the ties do not let the points stand at is refused in words, and so is
/// an arc whose ends are placed on one another.
pub(super) fn place(edit: &mut Edit<'_>, op: &PlacePoints, probe: &dyn crate::TrialProbe) -> Result<Applied, Refusal> {
    let evaluation = super::work::numbers(edit);
    let mut work = Work::open(edit, op.sketch)?;
    let still = super::translate::held_points(&work.sketch);
    for place in &op.places {
        if !still.contains(&place.point) {
            work.move_point(place.point, place.to);
        }
    }
    // an arc whose ends are placed on one another has no sweep: refused, as a drawing of it is
    let flat = work.sketch.entities.iter().any(|entity| match entity.kind {
        EntityKind::Arc(arc) => {
            let placed = op.places.iter().any(|place| place.point == arc.start || place.point == arc.end);
            let Some(start) = work.at(arc.start) else { return false };
            let Some(end) = work.at(arc.end) else { return false };
            placed && start.distance(end) <= qymcad_math::tol::SKETCH_WELD.mm
        }
        EntityKind::Line(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
            false
        }
    });
    if flat {
        return Err(super::refusals::no_size());
    }
    probe.settle().kept().holding(op.sketch, |layouts| {
        super::touch::touchings_follow(&mut work.sketch, layouts.preparing.index());
    });
    let problem = probe.sketch_problem(&work.sketch, &evaluation);
    if !problem.constraints.is_empty() {
        let keys: BTreeSet<_> = op.places.iter().map(|place| super::translate::pk(place.point)).collect();
        let crate::SolveAnswer::Solved(solution) =
            probe.solve_sketch(&super::translate::held_still(&problem, &keys), crate::ProblemOf::Sketch)
        else {
            return Err(super::refusals::placed_against_ties());
        };
        // what the ties do not let stand where it is placed is refused in words: left to the settle, the points went
        // back to where they stood and the box said nothing
        let SketchResult::Solved { geometry } = solution.result() else {
            return Err(super::refusals::placed_against_ties());
        };
        super::solve::write_back(&mut work.sketch, &problem, geometry);
    }
    work.close()?;
    Ok(Applied::in_place())
}

/// Whether a drag of `point` carries a shape with it: the centre of a rectangle, of an arc or of an ellipse. Such a
/// centre is dragged by itself though a midpoint holds it at the middle of the rectangle's diagonal.
#[must_use]
pub fn carries(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    !carried_with(sketch, point).is_empty()
}

/// The points a point carries when it is dragged: the corners of a rectangle or a polygon it is the centre of, the ends
/// of an arc and the axis ends and span ends of an ellipse it is the centre of. The drag moves them, and the snap of
/// the sheet is told so: the curves standing on them are no target of the drag that carries them.
#[must_use]
pub fn carried_with(sketch: &SketchRec, point: Id<SketchPointRec>) -> Vec<Id<SketchPointRec>> {
    let mut out = Vec::new();
    for figure in sketch.figures.iter() {
        if let FigureShape::Rectangle(frame) = &figure.shape
            && frame.centre == point
        {
            let c = frame.corners;
            out.extend([c.first, c.second, c.third, c.fourth]);
        }
        // the centre of a polygon carries its corners, as a rectangle's does: dragged alone the solve pulled the
        // corners after it from far off and fell into another winding - eight sides read as a triangle, and stayed so.
        // Reported behaviour: a polygon dragged by its centre jumped its number of sides.
        if let FigureShape::Polygon(frame) = &figure.shape
            && sketch
                .entities
                .get(frame.circle)
                .is_some_and(|circle| matches!(circle.kind, EntityKind::Circle { centre, .. } if centre == point))
        {
            for side in figure.curves.iter().filter_map(|curve| sketch.entities.get(*curve)) {
                if let EntityKind::Line(line) = &side.kind {
                    for corner in [line.start, line.end] {
                        if !out.contains(&corner) {
                            out.push(corner);
                        }
                    }
                }
            }
        }
    }
    for entity in sketch.entities.iter() {
        match &entity.kind {
            EntityKind::Arc(arc) if arc.centre == point => out.extend([arc.start, arc.end]),
            EntityKind::Ellipse { frame, .. } if frame.centre == point => {
                out.extend(entity.kind.points().into_iter().filter(|p| *p != point));
            }
            EntityKind::Line(_)
            | EntityKind::Arc(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => {}
        }
    }
    out.retain(|p| !sketch.frame.holds(*p));
    out
}

/// A size of a figure asked, and its value.
struct Asked<'v> {
    /// Which size.
    size: SketchSize,
    /// Its value now.
    value: &'v ValueInput,
}

/// Sets the size of a rectangle (its corners laid from the corner or centre it grows from first), of a slot, or the
/// side of a polygon, each size kept as the dimension of it ([`super::sizes::figure_measure`]). A polygon sized by its
/// side lets go of the dimensions of the circle its corners stand on: the side holds that size already.
pub(super) fn set_figure(edit: &mut Edit<'_>, op: &SetFigure) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let figure = work.sketch.figures.get(op.figure).cloned().ok_or_else(|| Refusal::gone(AnyId::Figure(op.figure)))?;
    let values = super::work::numbers(work.edit);
    let view_numbers = |input: &ValueInput| super::check::number(values.as_ref(), input);
    let mut let_go: Vec<AnyId> = Vec::new();
    let asked = match (&figure.shape, &op.size) {
        (FigureShape::Rectangle(frame), FigureSize::Rect { width, height }) => {
            if let (Some(w), Some(h)) = (view_numbers(width), view_numbers(height)) {
                lay_rect(&mut work, frame, RectSize { width: w, height: h });
            }
            vec![
                Asked { size: SketchSize::RectWidth, value: width },
                Asked { size: SketchSize::RectHeight, value: height },
            ]
        }
        (FigureShape::Slot, FigureSize::Slot { length, width }) => {
            let length = length.as_ref().map(|value| Asked { size: SketchSize::SlotLength, value });
            let width = width.as_ref().map(|value| Asked { size: SketchSize::SlotWidth, value });
            length.into_iter().chain(width).collect()
        }
        (FigureShape::Polygon(frame), FigureSize::PolygonSide { side }) => {
            let_go = circle_sizes(&work.sketch, frame.circle);
            vec![Asked { size: SketchSize::PolygonSide, value: side }]
        }
        (FigureShape::Polygon(frame), FigureSize::PolygonWay { on_circle }) => {
            let count = sides_of(&work.sketch, &figure).len();
            let way = FigureShape::Polygon(qymcad_doc::PolygonFrame { on_circle: *on_circle, ..frame.clone() });
            if let Some(held) = StoreEdit::over(&mut work.sketch.figures).get_mut(op.figure) {
                held.shape = way;
            }
            let_go = lay_polygon(&mut work, op.figure, PolygonSides { count, first: None })?;
            Vec::new()
        }
        (FigureShape::Rectangle(_) | FigureShape::Slot | FigureShape::Polygon(_), _) => {
            return Err(super::refusals::figure_size());
        }
    };
    let mut sizes = Vec::new();
    for one in asked {
        let kind = figure_measure(&work.sketch, &figure, one.size).ok_or_else(super::refusals::figure_size)?;
        let mode = Some(if op.references.contains(&one.size) { DimMode::Driven } else { DimMode::Driving });
        sizes.push(SizeKept { held: held_dimension(&work.sketch, &kind), kind, value: one.value.clone(), mode });
    }
    let written = lay_sizes(&mut work, sizes)?;
    let mut applied = work.close()?;
    write_values(edit, op.sketch, written)?;
    drop_records(edit, &let_go)?;
    applied.removed.extend(let_go);
    Ok(applied)
}

/// The dimensions of the size of the circle about the centre of `circle`: its radius or its diameter, driving or not.
fn circle_sizes(sketch: &SketchRec, circle: Id<qymcad_doc::EntityRec>) -> Vec<AnyId> {
    let Some(EntityKind::Circle { centre, .. }) = sketch.entities.get(circle).map(|e| &e.kind) else {
        return Vec::new();
    };
    sketch
        .constraints
        .iter()
        .filter(|c| matches!(c.kind, ConstraintKind::Diameter { centre: at, .. } if at == *centre))
        .map(|c| AnyId::Constraint(c.id))
        .collect()
}

/// The width and height a rectangle is laid at.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RectSize {
    /// Along its first side.
    width: f64,
    /// Along its second side.
    height: f64,
}

/// Lays the corners of a rectangle at a size, keeping its turn and the corner or centre it grows from.
fn lay_rect(work: &mut Work<'_, '_>, frame: &qymcad_doc::RectFrame, size: RectSize) {
    let corners = frame.corners;
    let (Some(origin), Some(along), Some(across)) =
        (work.at(corners.first), work.at(corners.second), work.at(corners.fourth))
    else {
        return;
    };
    let (Some(width_way), Some(height_way)) = ((along - origin).unit(), (across - origin).unit()) else {
        return;
    };
    let width = width_way.get() * size.width;
    let height = height_way.get() * size.height;
    let order = [corners.first, corners.second, corners.third, corners.fourth];
    let laid = [origin, origin + width, origin + width + height, origin + height];
    let middle = origin + (width + height) * 0.5;
    let (held, laid_held) = match frame.anchor {
        qymcad_doc::RectAnchor::Centre => (origin.lerp(work.at(corners.third).unwrap_or(origin), 0.5), middle),
        qymcad_doc::RectAnchor::Corner(anchor) => {
            let index = order.iter().position(|q| *q == anchor).unwrap_or(0);
            (work.at(anchor).unwrap_or(origin), laid.get(index).copied().unwrap_or(origin))
        }
    };
    let shift = held - laid_held;
    for (point, at) in order.into_iter().zip(laid) {
        work.move_point(point, at + shift);
    }
    work.move_point(frame.centre, middle + shift);
}
