//! THE TRANSLATOR of a sketch into the sketch solver's problem ([`sketch_problem`]): the one place a sketch record
//! becomes points, radii and constraint rows, so the solve of a run, the check of a new constraint and a preview put
//! the same question to the solver.
//!
//! The keys the solver hands back are the document's ids: a constraint's own id for a constraint of the person, and,
//! for a row a curve or an item holds itself by (the ends of an arc on its circle, the typed width of an ellipse), the
//! id of that curve or item marked with the kind of row in its top byte ([`RowKey`]). Ids are handed out from 1 and
//! grow by one per record, so they never reach the top byte; [`owner_of`] reads a key back.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_curve2::{Closure, Winding};
use qymcad_doc::{
    ArcPoints, ConstraintKind, ConstraintRec, CurveRef, DimMode, DimensionValue, DistanceAxis, EdgeSide, EllipseFrame,
    EntityKind, EntityRec, Evaluation, FigureShape, Id, LinePoints, RoundSize, SketchItem, SketchItemValue,
    SketchPointRec, SketchRec, SplineEnds, SplineNode, Touch, Turning, Value, ValueKey,
};
use qymcad_math::{Angle, Length};
use qymcad_solver::sketch::{
    ArcKeys, ConstraintKey, CurveVar, DistanceAxis as Along, EllipseKeys, EllipseSpan as SolverSpan, Fixedness,
    KeyedConstraint, LineKeys, PointKey, PointVar, RadiusVar, ReadValue, Rim, RimSide, Role, SketchProblem,
    SolverConstraint, SplineVar, Touch as SolverTouch, TouchPlaces,
};

use super::carry::each_point_held;

mod kept;
mod polygon;
mod rows;

pub(crate) use kept::{Change, KeptProblem};
pub(super) use rows::{curve_var, solver_row};

/// The bit the kind of a row is shifted to in a key: the top byte of the 64 bits.
const ROW_SHIFT: u32 = 56;

/// What a key of a row the solver holds stands for, besides a constraint of the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowKey {
    /// The start of an arc held on its circle; the id is the arc's.
    ArcStart,
    /// The end of an arc held on its circle.
    ArcEnd,
    /// The semi-axes of an ellipse held square; the id is the ellipse's.
    EllipseSquare,
    /// The start of an arc of an ellipse held on it.
    SpanFrom,
    /// The end of an arc of an ellipse held on it.
    SpanTo,
    /// The typed width of an ellipse.
    EllipseWidth,
    /// The typed height of an ellipse.
    EllipseHeight,
    /// The typed turn of an ellipse.
    EllipseTurn,
    /// The typed turn of a regular polygon; the id is the figure's.
    PolygonTurn,
    /// The radius of a circle projected from a body, held as the body gives it; the id is the circle's.
    ProjectedRadius,
    /// A constraint asked for and not yet in the sketch: what the check of a new constraint tries.
    Candidate,
    /// A point of a copy of a pattern held as the image of its source; the id is the point's.
    PatternImage,
    /// A corner of a regular polygon held as the one before it turned by 360 deg / n; the id is the corner's.
    PolygonStep,
    /// The radius of a round a frame of a drag would shrink to nothing, held at its size as the drag began; the id is
    /// the round's.
    HeldRadius,
}

impl RowKey {
    /// The number of the kind, in the top byte.
    fn tag(self) -> u64 {
        match self {
            RowKey::ArcStart => 1,
            RowKey::ArcEnd => 2,
            RowKey::EllipseSquare => 3,
            RowKey::SpanFrom => 4,
            RowKey::SpanTo => 5,
            RowKey::EllipseWidth => 6,
            RowKey::EllipseHeight => 7,
            RowKey::EllipseTurn => 8,
            RowKey::PolygonTurn => 9,
            RowKey::Candidate => 10,
            RowKey::ProjectedRadius => 11,
            RowKey::PatternImage => 12,
            RowKey::PolygonStep => 13,
            RowKey::HeldRadius => 14,
        }
    }

    /// The key of this kind of row for the record numbered `raw`.
    pub(super) fn key(self, raw: u64) -> ConstraintKey {
        ConstraintKey { raw: (self.tag() << ROW_SHIFT) | raw }
    }

    /// Every kind, for reading a key back.
    const ALL: [RowKey; 14] = [
        RowKey::ArcStart,
        RowKey::ArcEnd,
        RowKey::EllipseSquare,
        RowKey::SpanFrom,
        RowKey::SpanTo,
        RowKey::EllipseWidth,
        RowKey::EllipseHeight,
        RowKey::EllipseTurn,
        RowKey::PolygonTurn,
        RowKey::Candidate,
        RowKey::ProjectedRadius,
        RowKey::PatternImage,
        RowKey::PolygonStep,
        RowKey::HeldRadius,
    ];
}

/// What a key of the solver stands for in the sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Owner {
    /// A constraint or a dimension of the person, by its id.
    Constraint(u64),
    /// A row a curve or an item holds itself by: its kind and the id of the curve or item.
    Row {
        /// The kind.
        row: RowKey,
        /// The id of the curve or item.
        raw: u64,
    },
}

/// What a key stands for.
pub(super) fn owner_of(key: ConstraintKey) -> Owner {
    let tag = key.raw >> ROW_SHIFT;
    let raw = key.raw & ((1_u64 << ROW_SHIFT) - 1);
    match RowKey::ALL.iter().find(|r| r.tag() == tag) {
        Some(row) => Owner::Row { row: *row, raw },
        None => Owner::Constraint(key.raw),
    }
}

/// The key of a point.
pub(super) fn pk(point: Id<SketchPointRec>) -> PointKey {
    PointKey { raw: point.raw() }
}

/// `problem` with the points of `held` held still: what a drag holds besides the point it leads, what a size kept
/// holds, what points placed where typed hold while the sketch is solved about them.
pub(super) fn held_still(problem: &SketchProblem, held: &BTreeSet<PointKey>) -> SketchProblem {
    let mut holding = problem.clone();
    for point in &mut holding.points {
        if held.contains(&point.key) {
            point.fixed = Fixedness::Fixed;
        }
    }
    holding
}

/// The keys of a line by its ends.
pub(super) fn lk(line: LinePoints) -> LineKeys {
    LineKeys { from: pk(line.start), to: pk(line.end) }
}

/// The winding of a turning.
fn winding(turning: Turning) -> Winding {
    match turning {
        Turning::CounterClockwise => Winding::CounterClockwise,
        Turning::Clockwise => Winding::Clockwise,
    }
}

/// The keys of an arc.
fn ak(arc: ArcPoints) -> ArcKeys {
    ArcKeys { centre: pk(arc.centre), start: pk(arc.start), end: pk(arc.end), winding: winding(arc.turning) }
}

/// The keys of an ellipse.
fn ek(frame: EllipseFrame) -> EllipseKeys {
    EllipseKeys { centre: pk(frame.centre), major: pk(frame.major), minor: pk(frame.minor) }
}

/// THE PROBLEM A SKETCH PUTS TO THE SOLVER, every value evaluated: every point (the frame, the points of projections
/// that follow their body, of offset copies and the pinned points fixed), the radius of every circle
/// and arc by its centre, every constraint of the person whose values have numbers, and the rows every curve holds
/// itself by. A dimension whose value has no number is left out: its fault is in the evaluation.
///
/// The rows stand in the order the released solver laid them: the constraints of the person first, in their order,
/// then the rows the curves and figures hold themselves by. A step sums the products of the rows into the normal
/// matrix one by one, so another order rounds the sums apart in the last bit, and the polish of a part with free
/// motions carries that far: with the curves' rows first, the value tried on the second sketch of the propeller example
/// left its rectangle 5.8e-4 mm off where the released program left it, a frame of a drag of
/// `samples/sketch_line_test.qcad` 3.3e-5 mm off.
#[must_use]
pub fn sketch_problem(sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
    laid_whole(sketch, evaluation).problem
}

/// THE CENTRES THE CONSTRAINTS OF A SKETCH READ A CIRCLE OR AN ARC ABOUT beside the points they name: a held radius
/// reads the circle about its centre, a touching holds an end of an arc about its centre ([`on_the_arc`]). A circle or
/// an arc made or resized about one of them changes the row of that constraint.
#[derive(Clone, Debug, Default)]
pub(super) struct RoundReaders {
    /// The centres a held radius names.
    pub(super) held_radii: BTreeSet<Id<SketchPointRec>>,
    /// The centres a touching names.
    pub(super) touched_centres: BTreeSet<Id<SketchPointRec>>,
}

impl RoundReaders {
    /// `kind` read into the centres, where it is a held radius or a touching.
    fn read(&mut self, kind: &ConstraintKind) {
        if let ConstraintKind::FixedRadius { centre } = kind {
            let _new = self.held_radii.insert(*centre);
        }
        if let ConstraintKind::Tangent { centre, .. } = kind {
            let _new = self.touched_centres.insert(*centre);
        }
    }
}

/// A problem built whole ([`sketch_problem`]) and the centres its constraints read rounds about, gathered in the same
/// pass over the constraints.
pub(super) struct Laid {
    /// The problem.
    pub(super) problem: SketchProblem,
    /// The centres its constraints read rounds about.
    pub(super) rounds: RoundReaders,
}

/// [`sketch_problem`], with the centres its constraints read rounds about.
pub(super) fn laid_whole(sketch: &SketchRec, evaluation: &Evaluation) -> Laid {
    let walked = sketch.points.len() + sketch.constraints.len() + sketch.entities.len() + sketch.figures.len();
    qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, walked);
    let fixed = held_points(sketch);
    let points = sketch
        .points
        .iter()
        .map(|p| PointVar {
            key: pk(p.id),
            at: p.at,
            fixed: if fixed.contains(&p.id) { Fixedness::Fixed } else { Fixedness::Free },
        })
        .collect();
    let mut problem = SketchProblem { points, radii: Vec::new(), constraints: Vec::new() };
    let offset_sizes = sketch.offsets.iter().filter_map(|o| o.dimension).collect();
    let held = HeldByPattern::of(sketch, evaluation);
    let read = Keying {
        evaluation,
        own: sketch.figures.iter().flat_map(|f| f.own.iter().copied()).collect(),
        stepped: polygon::stepped(sketch),
        offset_sizes: &offset_sizes,
        held: &held,
    };
    let mut rounds = RoundReaders::default();
    for constraint in sketch.constraints.iter() {
        rounds.read(&constraint.kind);
        if let Some(row) = keyed(sketch, &read, constraint) {
            problem.constraints.push(row);
        }
    }
    curve_rows(sketch, evaluation, &mut problem);
    // a copy a pattern holds by its images holds itself by nothing more: its own rows would only repeat them
    problem.constraints.retain(|k| match owner_of(k.key) {
        Owner::Row { row, raw } => row == RowKey::Candidate || !read.held.items.contains(&raw),
        Owner::Constraint(_) => true,
    });
    image_rows(&held, &mut problem);
    Laid { problem, rounds }
}

/// WHAT THE PATTERNS OF A SKETCH HOLD BY THE IMAGES OF THEIR SOURCE: the points of the copies that stand as images
/// of a pattern whose numbers read, the curves every point of which is such an image and the figures made of them -
/// which lay no rows of their own - and the ties the patterns laid or those figures hold whose every point is held so,
/// which stand as references: shown, never holding, so they repeat no image and count as nothing redundant. A tie of
/// the radius of a round copy to its source, which no image holds, stays holding. A copy cut, or a pattern whose
/// numbers do not read, holds itself by its own rows as any curve.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct HeldByPattern {
    /// The image of each point held, by the point: the point of the source and the map of its instance.
    images: BTreeMap<Id<SketchPointRec>, Imaged>,
    /// The ids of the curves and figures held, as the keys of their rows carry them.
    items: BTreeSet<u64>,
    /// The ties standing as references.
    references: BTreeSet<Id<ConstraintRec>>,
}

/// A point of a copy as the image of a point of the source by the map of its instance.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Imaged {
    /// The point of the source.
    source: Id<SketchPointRec>,
    /// The map of the instance.
    map: qymcad_curve2::Map2,
}

impl HeldByPattern {
    pub(super) fn of(sketch: &SketchRec, evaluation: &Evaluation) -> HeldByPattern {
        let mut images = BTreeMap::new();
        let mut copies = Vec::new();
        let mut ties = Vec::new();
        for pattern in sketch.patterns.iter() {
            let Some(maps) = super::follow::instance_maps(sketch, pattern, evaluation) else { continue };
            for image in &pattern.images {
                let map = usize::try_from(image.instance).ok().and_then(|at| maps.get(at));
                if let Some(map) = map
                    && sketch.points.contains(image.source)
                    && sketch.points.contains(image.image)
                {
                    // two images on one point (copies joined end to end) hold it by the first
                    images.entry(image.image).or_insert(Imaged { source: image.source, map: *map });
                }
            }
            copies.extend(pattern.copies.iter().copied());
            ties.extend(pattern.ties.iter().copied());
        }
        let held_point = |p: Id<SketchPointRec>| images.contains_key(&p);
        let curves: BTreeSet<Id<EntityRec>> = copies
            .into_iter()
            .filter(|c| sketch.entities.get(*c).is_some_and(|e| e.kind.points().into_iter().all(held_point)))
            .collect();
        let figures: Vec<&qymcad_doc::FigureRec> = sketch
            .figures
            .iter()
            .filter(|f| !f.curves.is_empty() && f.curves.iter().all(|c| curves.contains(c)))
            .collect();
        // a tie with no point (between two splines by their curves) holds what no image does
        let on_held = |id: &Id<ConstraintRec>| {
            sketch.constraints.get(*id).is_some_and(|c| {
                let mut all = true;
                let mut any = false;
                c.kind.each_point(&mut |p| {
                    any = true;
                    all &= held_point(p);
                });
                all && any
            })
        };
        // the tie of a round copy to its source: its first centre the source's, its second that centre's image
        let to_its_source = |id: &Id<ConstraintRec>| {
            sketch.constraints.get(*id).is_some_and(|c| {
                let ConstraintKind::EqualRadius { first_centre, second_centre } = c.kind else { return false };
                images.get(&second_centre).is_some_and(|i| i.source == first_centre)
            })
        };
        let references = ties
            .into_iter()
            .filter(|id| !to_its_source(id))
            .chain(figures.iter().flat_map(|f| f.own.iter().copied()))
            .filter(on_held)
            .collect();
        let items = curves.iter().map(|c| c.raw()).chain(figures.iter().map(|f| f.id.raw())).collect();
        HeldByPattern { images, items, references }
    }
}

/// THE ROWS A PATTERN HOLDS ITS COPIES BY: every point held ([`HeldByPattern`]) where the map of its instance takes
/// the point of the source, so the copies follow an edit of the source and a size given to a copy sizes the source.
/// Reported behaviour: an edit of the source of a pattern left its copies where they were.
fn image_rows(held: &HeldByPattern, problem: &mut SketchProblem) {
    for (image, imaged) in &held.images {
        let row = SolverConstraint::Image { source: pk(imaged.source), image: pk(*image), map: imaged.map };
        problem.constraints.push(intrinsic(RowKey::PatternImage.key(image.raw()), row));
    }
}

/// Whether a point is laid by the frame, a projection that follows its body or an offset.
pub(super) fn held_by_layer(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    sketch.frame.holds(point) || laid_by_layer(sketch).contains(&point)
}

/// The points a projection that follows its body or an offset lays: each is pinned by what lays it.
pub(super) fn laid_by_layer(sketch: &SketchRec) -> BTreeSet<Id<SketchPointRec>> {
    let mut laid = BTreeSet::new();
    for projection in sketch.projections.iter().filter(|p| super::project::drives(p)) {
        laid.extend(projection.points.iter().copied());
        for curve in &projection.curves {
            laid.extend(laid_points(sketch, curve.entity));
        }
    }
    for offset in sketch.offsets.iter() {
        for copy in &offset.copies {
            laid.extend(laid_points(sketch, *copy));
        }
    }
    laid
}

/// The curves a projection that follows its body or an offset lays: their records hold the points [`laid_by_layer`]
/// pins and, for a projected circle, the radius its row reads.
pub(super) fn layer_curves(sketch: &SketchRec) -> BTreeSet<Id<EntityRec>> {
    let projected =
        sketch.projections.iter().filter(|p| super::project::drives(p)).flat_map(|p| p.curves.iter().map(|c| c.entity));
    let offset = sketch.offsets.iter().flat_map(|o| o.copies.iter().copied());
    projected.chain(offset).collect()
}

/// The points no solve moves: the frame of the sketch, what a projection or an offset lays, a point held fixed. A drag
/// of one of them moves nothing.
#[must_use]
pub fn held_points(sketch: &SketchRec) -> BTreeSet<Id<SketchPointRec>> {
    let mut fixed: BTreeSet<Id<SketchPointRec>> = sketch.frame.points().collect();
    fixed.extend(laid_by_layer(sketch));
    for constraint in sketch.constraints.iter() {
        if let ConstraintKind::Fixed { point } = constraint.kind {
            fixed.insert(point);
        }
    }
    fixed
}

/// The points a curve stands on.
fn laid_points(sketch: &SketchRec, entity: Id<EntityRec>) -> Vec<Id<SketchPointRec>> {
    sketch.entities.get(entity).map(|e| e.kind.points()).unwrap_or_default()
}

/// A row a curve or a figure holds itself by.
pub(super) fn intrinsic(key: ConstraintKey, constraint: SolverConstraint) -> KeyedConstraint {
    KeyedConstraint { key, constraint, role: Role::Intrinsic }
}

/// The radii and the rows the curves and figures hold themselves by.
fn curve_rows(sketch: &SketchRec, evaluation: &Evaluation, problem: &mut SketchProblem) {
    let projected: Vec<_> = sketch
        .projections
        .iter()
        .filter(|p| super::project::drives(p))
        .flat_map(|p| p.curves.iter().map(|c| c.entity))
        .collect();
    for entity in sketch.entities.iter() {
        let raw = entity.id.raw();
        match &entity.kind {
            EntityKind::Line(_) | EntityKind::Spline { .. } => {}
            EntityKind::Circle { centre, radius } => {
                problem.radii.extend(radius_var(sketch, entity));
                // a circle projected from a body has the radius the body gives it, not an unknown of its own
                if projected.contains(&entity.id) {
                    let row = SolverConstraint::Radius { centre: pk(*centre), value: *radius };
                    problem.constraints.push(intrinsic(RowKey::ProjectedRadius.key(raw), row));
                }
            }
            EntityKind::Arc(arc) => {
                let Some(var) = radius_var(sketch, entity) else { continue };
                problem.radii.push(var);
                problem.constraints.push(intrinsic(
                    RowKey::ArcStart.key(raw),
                    on_the_arc(sketch, Arm { centre: arc.centre, end: arc.start }),
                ));
                // an arc of a projection has its centre and both ends held by the body: one end on the circle sets
                // the radius, the other would say it again - a fillet of the body projected showed one redundant
                if !projected.contains(&entity.id) {
                    problem.constraints.push(intrinsic(
                        RowKey::ArcEnd.key(raw),
                        on_the_arc(sketch, Arm { centre: arc.centre, end: arc.end }),
                    ));
                }
            }
            EntityKind::Ellipse { frame, span, values } => {
                let axes = |end| LineKeys { from: pk(frame.centre), to: pk(end) };
                problem.constraints.push(intrinsic(
                    RowKey::EllipseSquare.key(raw),
                    SolverConstraint::Perpendicular { first: axes(frame.major), second: axes(frame.minor) },
                ));
                if let Some(span) = span {
                    let on = |point| SolverConstraint::PointOnEllipse { point: pk(point), ellipse: ek(*frame) };
                    problem.constraints.push(intrinsic(RowKey::SpanFrom.key(raw), on(span.from)));
                    problem.constraints.push(intrinsic(RowKey::SpanTo.key(raw), on(span.to)));
                }
                let typed = Typed { sketch, evaluation };
                if let Some(width) = typed.number(values.width.as_ref(), SketchItem::EllipseWidth(entity.id)) {
                    let constraint = SolverConstraint::Distance {
                        between: axes(frame.major),
                        along: Along::Direct,
                        value: Length::mm(width / 2.0),
                    };
                    problem.constraints.push(driving(RowKey::EllipseWidth.key(raw), constraint));
                }
                if let Some(height) = typed.number(values.height.as_ref(), SketchItem::EllipseHeight(entity.id)) {
                    let constraint = SolverConstraint::Distance {
                        between: axes(frame.minor),
                        along: Along::Direct,
                        value: Length::mm(height / 2.0),
                    };
                    problem.constraints.push(driving(RowKey::EllipseHeight.key(raw), constraint));
                }
                if let Some(turn) = typed.number(values.turn.as_ref(), SketchItem::EllipseTurn(entity.id)) {
                    let constraint =
                        SolverConstraint::Orientation { side: axes(frame.major), angle: Angle::degrees(turn) };
                    problem.constraints.push(driving(RowKey::EllipseTurn.key(raw), constraint));
                }
            }
        }
    }
    polygon_rows(sketch, evaluation, problem);
    polygon::steps(sketch, problem);
}

/// The radius an arc's unknown never goes under, mm.
const SMALLEST_RADIUS: f64 = 0.001;

/// The radius unknown of a circle or an arc as the sketch stands: a circle's own; an arc's the distance from its
/// centre to its start by `hypot`, as the drag reads it, and never under a thousandth of a millimetre. `None` for
/// another curve, or an arc whose points the sketch does not hold.
fn radius_var(sketch: &SketchRec, entity: &EntityRec) -> Option<RadiusVar> {
    match &entity.kind {
        EntityKind::Circle { centre, radius } => Some(RadiusVar { centre: pk(*centre), value: *radius }),
        EntityKind::Arc(arc) => {
            let (c, s) = (sketch.point_at(arc.centre)?, sketch.point_at(arc.start)?);
            let radius = (s - c).length().max(SMALLEST_RADIUS);
            Some(RadiusVar { centre: pk(arc.centre), value: Length::mm(radius) })
        }
        EntityKind::Line(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
    }
}

/// THE NUMBER A DIMENSION OF `kind` MEASURES in `sketch` as its points stand, `made` (points a step will make) read
/// as points of it: what its row of the solver reads ([`qymcad_solver::sketch::measure`]), in the units the dimension
/// holds (`dimension_value`). What a tool offers before a value is typed, so a dimension laid untouched moves
/// nothing, and the one measure the settle reads a reference dimension by. Laid out from the points the kind names,
/// those of the splines it names by their id among them, and the radii about them alone: a tool asks it every frame.
/// `None` for a kind that measures nothing, a point or a radius the sketch does not have, or a row with no finite
/// number.
#[must_use]
pub fn dimension_measure(sketch: &SketchRec, made: &[SketchPointRec], kind: &ConstraintKind) -> Option<f64> {
    let problem = problem_about(sketch, made, kind);
    let row = solver_row(sketch, kind, Some(0.0))?;
    Some(dimension_value(kind, qymcad_solver::sketch::measure(&problem, &row)?))
}

/// HOW FAR A TIE of `kind` that measures nothing stands off holding, with the points of `sketch` where they stand, mm;
/// `None` for a kind with no row (a pin, a dimension with no number).
pub(super) fn tie_off(sketch: &SketchRec, kind: &ConstraintKind) -> Option<f64> {
    let mut problem = problem_about(sketch, &[], kind);
    problem.constraints.push(intrinsic(RowKey::Candidate.key(0), solver_row(sketch, kind, None)?));
    qymcad_solver::sketch::residuals_standing(&problem).first().map(|row| row.residual)
}

/// The points and the radii a constraint of `kind` names, where they stand, with no row: those of `made` where the
/// sketch does not hold them.
fn problem_about(sketch: &SketchRec, made: &[SketchPointRec], kind: &ConstraintKind) -> SketchProblem {
    let mut named: BTreeSet<Id<SketchPointRec>> = BTreeSet::new();
    each_point_held(sketch, kind, &mut |p| {
        named.insert(p);
    });
    let at = |id: Id<SketchPointRec>| sketch.point_at(id).or_else(|| made.iter().find(|p| p.id == id).map(|p| p.at));
    let points = named.iter().filter_map(|id| Some(PointVar { key: pk(*id), at: at(*id)?, fixed: Fixedness::Free }));
    let about = |e: &&EntityRec| e.kind.round_centre().is_some_and(|centre| named.contains(&centre));
    let radii = sketch.entities.iter().filter(about).filter_map(|e| radius_var(sketch, e)).collect();
    SketchProblem { points: points.collect(), radii, constraints: Vec::new() }
}

/// THE VALUE A DIMENSION OF `kind` HOLDS for what its row reads: a length in millimetres - a diameter twice the
/// radius its row reads, a distance from a line its length (the side stays in the sign the translation reads) - or an
/// angle in degrees.
pub(super) fn dimension_value(kind: &ConstraintKind, read: ReadValue) -> f64 {
    let number = match read {
        ReadValue::Length(length) => length.mm,
        ReadValue::Angle(angle) => angle.to_degrees(),
    };
    if let ConstraintKind::Diameter { size: RoundSize::Diameter, .. } = kind {
        2.0 * number
    } else if let ConstraintKind::DistancePL { .. } = kind {
        number.abs()
    } else {
        number
    }
}

/// An end of an arc and its centre.
#[derive(Clone, Copy)]
pub(super) struct Arm {
    /// The centre of the arc.
    pub(super) centre: Id<SketchPointRec>,
    /// The end held on its circle.
    pub(super) end: Id<SketchPointRec>,
}

/// THE ROW THAT HOLDS AN END OF AN ARC ON ITS CIRCLE. Where a line touches the arc ([`ConstraintKind::Tangent`]) and
/// ends at that end - the end of a fillet - the end is held by the radius to it standing square to the line: on the
/// circle, the row of that end measures the radius along the normal of the line, as the row of the touching does, and
/// the rank took one of the two for redundant - every rounded corner showed one redundant constraint and one freedom
/// too many. The radius square to the line puts the centre at the distance r from the line, its foot on the line at the
/// end: the end is on the circle all the same, and the two rows look across and along the line.
pub(super) fn on_the_arc(sketch: &SketchRec, arm: Arm) -> SolverConstraint {
    let Arm { centre, end } = arm;
    let touched = sketch.constraints.iter().find_map(|c| {
        if let ConstraintKind::Tangent { line, centre: at, .. } = c.kind
            && at == centre
            && (line.start == end || line.end == end)
        {
            Some(line)
        } else {
            None
        }
    });
    match touched {
        Some(line) => {
            SolverConstraint::Perpendicular { first: LineKeys { from: pk(centre), to: pk(end) }, second: lk(line) }
        }
        None => SolverConstraint::PointOnCircle { point: pk(end), centre: pk(centre) },
    }
}

/// A row of a number the person typed.
fn driving(key: ConstraintKey, constraint: SolverConstraint) -> KeyedConstraint {
    KeyedConstraint { key, constraint, role: Role::Driving }
}

/// The typed numbers of the items of a sketch, read from the evaluation.
struct Typed<'s> {
    /// The sketch.
    sketch: &'s SketchRec,
    /// The evaluation.
    evaluation: &'s Evaluation,
}

impl Typed<'_> {
    /// The number of `item` where the curve holds a value for it.
    fn number(&self, given: Option<&Value>, item: SketchItem) -> Option<f64> {
        given?;
        self.evaluation.number(&ValueKey::SketchItem(SketchItemValue { sketch: self.sketch.id, item })).ok()
    }
}

/// The typed turn of every regular polygon: the first corner held at that angle from the centre.
fn polygon_rows(sketch: &SketchRec, evaluation: &Evaluation, problem: &mut SketchProblem) {
    for figure in sketch.figures.iter() {
        let FigureShape::Polygon(polygon) = &figure.shape else {
            continue;
        };
        if polygon.turn.is_none() {
            continue;
        }
        let key = ValueKey::SketchItem(SketchItemValue { sketch: sketch.id, item: SketchItem::PolygonTurn(figure.id) });
        let first = figure.curves.iter().filter_map(|c| sketch.entities.get(*c)).find_map(|e| match e.kind {
            EntityKind::Line(line) => Some(line.start),
            EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                None
            }
        });
        let centre = sketch.entities.get(polygon.circle).and_then(|e| e.kind.round_centre());
        if let (Ok(turn), Some(first), Some(centre)) = (evaluation.number(&key), first, centre) {
            let constraint = SolverConstraint::Orientation {
                side: LineKeys { from: pk(centre), to: pk(first) },
                angle: Angle::degrees(turn),
            };
            problem.constraints.push(driving(RowKey::PolygonTurn.key(figure.id.raw()), constraint));
        }
    }
}

/// What every constraint of a sketch is keyed with, gathered once: asked of every figure and every offset for each
/// constraint, it made the problem of a grid of 2 048 rectangles cost 0.4 s of a 0.65 s frame of a drag.
struct Keying<'e> {
    /// The values of the draft.
    evaluation: &'e Evaluation,
    /// The constraints a figure holds itself by.
    own: BTreeSet<Id<ConstraintRec>>,
    /// The constraints of regular polygons their turned corners hold instead ([`polygon::stepped`]).
    stepped: BTreeSet<Id<ConstraintRec>>,
    /// The distances of the held offsets.
    offset_sizes: &'e BTreeSet<Id<ConstraintRec>>,
    /// What the patterns hold by their images.
    held: &'e HeldByPattern,
}

/// A constraint of the sketch as a keyed row of the solver; `None` for a pin (held as a fixed point), for the distance
/// of a held offset and for a dimension whose value has no number.
fn keyed(sketch: &SketchRec, read: &Keying<'_>, constraint: &ConstraintRec) -> Option<KeyedConstraint> {
    let evaluation = read.evaluation;
    // The distance of a held offset lays its copies after the solve; the solve does not hold it.
    if read.offset_sizes.contains(&constraint.id) || read.stepped.contains(&constraint.id) {
        return None;
    }
    let value = match &constraint.dimension {
        Some(_) => {
            let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: constraint.id });
            Some(evaluation.number(&key).ok()?)
        }
        None => None,
    };
    let row = solver_row(sketch, &constraint.kind, value)?;
    let own = read.own.contains(&constraint.id);
    let role = match (&constraint.dimension, own) {
        (Some(d), _) if d.mode == DimMode::Driven => Role::Reference,
        (Some(_) | None, _) if read.held.references.contains(&constraint.id) => Role::Reference,
        (Some(_) | None, true) => Role::Intrinsic,
        (Some(_) | None, false) => Role::Driving,
    };
    Some(KeyedConstraint { key: ConstraintKey { raw: constraint.id.raw() }, constraint: row, role })
}

/// The axis of a distance.
fn along(axis: DistanceAxis) -> Along {
    match axis {
        DistanceAxis::Aligned => Along::Direct,
        DistanceAxis::Horizontal => Along::AlongX,
        DistanceAxis::Vertical => Along::AlongY,
    }
}

/// Where on its circle an edge distance stands.
fn rim(side: EdgeSide) -> RimSide {
    match side {
        EdgeSide::Centre => RimSide::Centre,
        EdgeSide::Near => RimSide::Near,
        EdgeSide::Far => RimSide::Far,
    }
}
