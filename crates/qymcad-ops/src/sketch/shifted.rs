//! A PART OF A DRAWING CARRIED BY A DRAG, A TURN OR A SCALE. The one job owned here: whether a drag, the Rotate or the
//! Scale tool takes some curves of its sketch, or all of them, by themselves - every point of them, nothing tying them
//! to what stays - so that every frame is the same drawing with them carried; where the frames have carried them; and
//! the shift of a drag written once, when the gesture ends or its grip changes. A turn and a scale are written by their
//! own request, run once at the end.
//!
//! Such a frame writes nothing: the solve would answer the shift itself (every tie among the points holds wherever
//! they stand together), and the view draws what it drew before, moved. Measured on a drawing of 3 236 curves: a frame
//! that wrote its 4 593 points, solved them and laid the drawing again took 120 ms.

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_curve2::Map2;
use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, DistanceAxis, Edit, EntityKind, EntityRec, FigureShape, Id, Record, RefSet,
    Refusal, SketchPointRec, SketchRec, StoreEdit,
};
use qymcad_math::{Angle, Length, Point2, Vec2};

use super::carry::each_point_held;
use super::work::Work;
use crate::{CheckCtx, DragPoints, ItemTransform, OpRequest, SketchOp, TransformItems};

/// WHAT A DRAG, A TURN OR A SCALE CARRIES OF A SKETCH and where from where its document still holds it: what the view
/// draws moved.
#[derive(Clone, Debug, PartialEq)]
pub struct CarriedSketch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points carried: every point of the curves carried and of no other curve.
    pub points: Arc<BTreeSet<Id<SketchPointRec>>>,
    /// How many times its size it is taken about the zero of the sheet, before `by` takes it where it goes: 1 for a
    /// shift and for a turn.
    pub grown: f64,
    /// Where to, in the plane of the sketch: a shift or a turn.
    pub by: Map2,
}

impl CarriedSketch {
    /// Whether what stands on `points` of the sketch is carried: a curve goes with all of its points or stays with all.
    #[must_use]
    pub fn takes(&self, points: &[Id<SketchPointRec>]) -> bool {
        points.iter().any(|point| self.points.contains(point))
    }

    /// Where a point carried stands, from where the document holds it.
    #[must_use]
    pub fn point(&self, at: Point2) -> Point2 {
        self.by.point(Point2::ORIGIN.lerp(at, self.grown))
    }

    /// A tangent of a curve carried, from the one the document holds.
    #[must_use]
    pub fn vector(&self, v: Vec2) -> Vec2 {
        self.by.vector(v * self.grown)
    }

    /// WHAT THE TURN OR THE SCALE `request` CARRIES BY ITSELF, asked of the revision its gesture began on; `None` for
    /// any other request, and for one whose frames are to be written: one taking a text, or curves that do not go by
    /// themselves ([`goes_by_itself`]), a turn of what something holds by the axes of the sheet
    /// ([`held_by_the_sheet`]), a scale of what something holds by a size ([`held_by_a_size`]) or of one of two circles
    /// about one centre ([`every_circle_picked`]). Measured on a drawing
    /// of 3 236 curves, a frame that wrote and solved its points took 120 ms.
    ///
    /// # Errors
    ///
    /// The refusal of the check of the request, the one its run asks first.
    pub fn transformed(request: &OpRequest, ctx: &CheckCtx<'_>) -> Result<Option<CarriedSketch>, Refusal> {
        let OpRequest::Sketch(op) = request else { return Ok(None) };
        let SketchOp::Transform(items) = op else { return Ok(None) };
        let (ItemTransform::Rotate { .. } | ItemTransform::Scale { .. }) = &items.how else { return Ok(None) };
        if let Some(refusal) = super::check::refusal(op, ctx) {
            return Err(refusal);
        }
        let Some(sketch) = ctx.view.sketch(items.sketch) else { return Ok(None) };
        // the points its run takes: the centre of a rectangle goes with its sides
        let points = super::copy::points::moving(sketch, items);
        if !items.texts.is_empty() || !goes_by_itself(sketch, &points) {
            return Ok(None);
        }
        let values = ctx.evaluation();
        let number = |typed| super::check::number(values.as_ref(), typed);
        let sent = match &items.how {
            ItemTransform::Rotate { about, by } if !held_by_the_sheet(sketch, &points) => {
                number(by).map(|degrees| Sent { grown: 1.0, by: Map2::turn(*about, Angle::degrees(degrees)) })
            }
            ItemTransform::Scale { about, factor }
                if !held_by_a_size(sketch, &points) && every_circle_picked(sketch, items, &points) =>
            {
                number(factor).map(|grown| Sent { grown, by: Map2::shift((*about - Point2::ORIGIN) * (1.0 - grown)) })
            }
            ItemTransform::Rotate { .. }
            | ItemTransform::Scale { .. }
            | ItemTransform::Move { .. }
            | ItemTransform::Copy { .. } => None,
        };
        Ok(sent.map(|Sent { grown, by }| CarriedSketch { sketch: items.sketch, points: Arc::new(points), grown, by }))
    }

    /// `sketch` with the points carried where the frames have carried them, the tangents given at them and the circles
    /// about them taken as they are: what is laid over it stands on.
    #[must_use]
    pub fn shown(&self, sketch: &SketchRec) -> SketchRec {
        let mut shown = sketch.clone();
        let mut points = StoreEdit::over(&mut shown.points);
        for point in self.points.iter() {
            if let Some(point) = points.get_mut(*point) {
                point.at = self.point(point.at);
            }
        }
        // a line, an arc and an ellipse stand on their points alone
        let sized = |kind: &EntityKind| matches!(kind, EntityKind::Spline { .. } | EntityKind::Circle { .. });
        let own: Vec<Id<EntityRec>> = sketch.entities.iter().filter(|e| sized(&e.kind)).map(|e| e.id).collect();
        let mut curves = StoreEdit::over(&mut shown.entities);
        for curve in own {
            match curves.get_mut(curve).map(|entity| &mut entity.kind) {
                Some(EntityKind::Spline { nodes, .. }) => {
                    let going = nodes.iter_mut().filter(|node| self.points.contains(&node.point));
                    going.for_each(|node| super::copy::carry_tangents(node, &|v| self.vector(v)));
                }
                Some(EntityKind::Circle { centre, radius }) if self.points.contains(centre) => {
                    *radius = Length::mm(radius.mm * self.grown);
                }
                Some(
                    EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. },
                )
                | None => {}
            }
        }
        shown
    }
}

/// Where a turn or a scale sends what it carries ([`CarriedSketch::grown`], [`CarriedSketch::by`]).
struct Sent {
    grown: f64,
    by: Map2,
}

/// A drag that carries what it grips: the points gripped, where the first of them stood, and how far they went.
#[derive(Clone, Debug)]
pub(super) struct Carry {
    grip: Arc<[Id<SketchPointRec>]>,
    start: Point2,
    carried: CarriedSketch,
}

impl Carry {
    /// The carry of `op` over `sketch`, when what it grips goes by itself ([`goes_by_itself`]).
    pub(super) fn of(sketch: &SketchRec, op: &DragPoints) -> Option<Carry> {
        let points: BTreeSet<_> = op.grip.iter().copied().collect();
        if !goes_by_itself(sketch, &points) {
            return None;
        }
        let start = sketch.point_at(*op.grip.first()?)?;
        let by = Map2::shift(op.to - start);
        let carried = CarriedSketch { sketch: op.sketch, points: Arc::new(points), grown: 1.0, by };
        Some(Carry { grip: Arc::from(op.grip.as_slice()), start, carried })
    }

    /// The carry led to where `op` leads it; `None` when it grips other points.
    pub(super) fn led(&self, op: &DragPoints) -> Option<Carry> {
        (self.carried.sketch == op.sketch && *self.grip == *op.grip).then(|| {
            let carried = CarriedSketch { by: Map2::shift(op.to - self.start), ..self.carried.clone() };
            Carry { carried, ..self.clone() }
        })
    }

    /// What it carries and how far.
    pub(super) fn carried(&self) -> CarriedSketch {
        self.carried.clone()
    }

    /// The shift written: every point carried moved by it. A shift of nothing writes nothing.
    ///
    /// # Errors
    ///
    /// The refusal of a sketch gone.
    pub(super) fn write(&self, edit: &mut Edit<'_>) -> Result<(), Refusal> {
        let CarriedSketch { sketch, points, grown: _, by } = &self.carried;
        if *by == Map2::IDENTITY {
            return Ok(());
        }
        let mut work = Work::open(edit, *sketch)?;
        super::copy::move_points(&mut work, points, *by);
        let _applied = work.close()?;
        Ok(())
    }
}

/// WHETHER THE POINTS `gripped` OF `sketch` GO BY THEMSELVES: more than one curve, each curve of the sketch gripped by
/// all of its points or by none ([`curves_going`]), no point held still ([`super::translate::held_points`]: the frame
/// of the sketch among them), nothing tying what goes to what stays ([`tied_to_the_rest`], [`figure_split`]) and
/// nothing laid from it ([`laid_from`]). A single curve is left to the solve: its box shows where it stands while it
/// is dragged.
fn goes_by_itself(sketch: &SketchRec, gripped: &BTreeSet<Id<SketchPointRec>>) -> bool {
    if !super::translate::held_points(sketch).is_disjoint(gripped) {
        return false;
    }
    let Some(curves) = curves_going(sketch, gripped) else { return false };
    let going = Going { curves, points: gripped };
    going.curves.len() > 1
        && !tied_to_the_rest(sketch, gripped)
        && !figure_split(sketch, &going)
        && !laid_from(sketch, &going)
}

/// WHETHER ANYTHING HOLDS THE POINTS `gripped` OF `sketch` BY THE AXES OF THE SHEET, so that a turn of them breaks it
/// and the solve answers something else than the drawing turned: a level or an upright tie, a size along an axis, the
/// turn typed of a polygon or of an ellipse. The turn a rectangle holds is turned with it. Every tie and size of any
/// other kind reads places from one another, which a turn keeps. Asked where nothing ties what goes to what stays.
fn held_by_the_sheet(sketch: &SketchRec, gripped: &BTreeSet<Id<SketchPointRec>>) -> bool {
    let tied = tied_by(sketch, gripped, |one| by_the_axes(&one.kind));
    let turned = |curve: &EntityRec| match &curve.kind {
        EntityKind::Ellipse { values, .. } => values.turn.is_some(),
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => false,
    };
    let goes = |curve: &EntityRec| curve.kind.points().iter().any(|point| gripped.contains(point));
    let figure = |shape: &FigureShape| match shape {
        FigureShape::Polygon(frame) => frame.turn.is_some(),
        FigureShape::Rectangle(_) | FigureShape::Slot => false,
    };
    tied || sketch.entities.iter().any(|curve| turned(curve) && goes(curve))
        || sketch
            .figures
            .iter()
            .filter(|one| figure(&one.shape))
            .any(|one| one.curves.iter().filter_map(|curve| sketch.entities.get(*curve)).any(goes))
}

/// WHETHER ANYTHING HOLDS THE POINTS `gripped` OF `sketch` BY A SIZE, so that a scale of them changes a number the
/// sketch keeps, or is pulled back to it: a dimension of a length, a radius held, the width or the height typed of an
/// ellipse. Every tie of any other kind reads places from one another, which a scale keeps. Asked where nothing ties
/// what goes to what stays.
fn held_by_a_size(sketch: &SketchRec, gripped: &BTreeSet<Id<SketchPointRec>>) -> bool {
    let sizes = |one: &ConstraintRec| {
        super::copy::measures_a_length(one) || matches!(one.kind, ConstraintKind::FixedRadius { .. })
    };
    let typed = |curve: &EntityRec| match &curve.kind {
        EntityKind::Ellipse { values, .. } => values.width.is_some() || values.height.is_some(),
        EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => false,
    };
    let goes = |curve: &EntityRec| curve.kind.points().iter().any(|point| gripped.contains(point));
    tied_by(sketch, gripped, sizes) || sketch.entities.iter().any(|curve| typed(curve) && goes(curve))
}

/// Whether every circle standing on `points` is one of those `items` picks: a circle about a centre shared with a
/// circle picked keeps its radius, and is not the drawing taken to another size.
fn every_circle_picked(sketch: &SketchRec, items: &TransformItems, points: &BTreeSet<Id<SketchPointRec>>) -> bool {
    let goes = |curve: &EntityRec| matches!(&curve.kind, EntityKind::Circle { centre, .. } if points.contains(centre));
    sketch.entities.iter().filter(|curve| goes(curve)).all(|curve| items.entities.contains(&curve.id))
}

/// Whether a constraint of `sketch` that `holds` stands on a point `gripped`.
fn tied_by(sketch: &SketchRec, gripped: &BTreeSet<Id<SketchPointRec>>, holds: impl Fn(&ConstraintRec) -> bool) -> bool {
    sketch.constraints.iter().filter(|one| holds(one)).any(|one| {
        let mut goes = false;
        each_point_held(sketch, &one.kind, &mut |point| goes |= gripped.contains(&point));
        goes
    })
}

/// Whether a constraint reads the axes of the sheet: not turned with what it ties.
fn by_the_axes(kind: &ConstraintKind) -> bool {
    match kind {
        ConstraintKind::Fixed { .. } | ConstraintKind::Horizontal { .. } | ConstraintKind::Vertical { .. } => true,
        ConstraintKind::Distance { axis, .. } => match axis {
            DistanceAxis::Horizontal | DistanceAxis::Vertical => true,
            DistanceAxis::Aligned => false,
        },
        ConstraintKind::FixedRadius { .. }
        | ConstraintKind::Orientation { .. }
        | ConstraintKind::Coincident { .. }
        | ConstraintKind::Parallel { .. }
        | ConstraintKind::Perpendicular { .. }
        | ConstraintKind::Equal { .. }
        | ConstraintKind::Angle { .. }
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
        | ConstraintKind::AngleLines { .. }
        | ConstraintKind::Diameter { .. }
        | ConstraintKind::DistancePL { .. }
        | ConstraintKind::EdgeDistance { .. }
        | ConstraintKind::CurveDistance { .. }
        | ConstraintKind::ArcLength { .. } => false,
    }
}

/// What a drag, a turn or a scale would carry of a sketch.
struct Going<'a> {
    /// The curves every point of which it grips.
    curves: BTreeSet<Id<EntityRec>>,
    /// The points it grips.
    points: &'a BTreeSet<Id<SketchPointRec>>,
}

/// The curves of `sketch` standing on the points `gripped`; `None` where one stands on points that stay as well.
fn curves_going(sketch: &SketchRec, gripped: &BTreeSet<Id<SketchPointRec>>) -> Option<BTreeSet<Id<EntityRec>>> {
    let mut going = BTreeSet::new();
    for entity in sketch.entities.iter() {
        let points = entity.kind.points();
        let held = points.iter().filter(|point| gripped.contains(point)).count();
        if held == 0 {
            continue;
        }
        if held < points.len() {
            return None;
        }
        going.insert(entity.id);
    }
    Some(going)
}

/// Whether a constraint of `sketch` ties a point `gripped` to one that stays.
fn tied_to_the_rest(sketch: &SketchRec, gripped: &BTreeSet<Id<SketchPointRec>>) -> bool {
    sketch.constraints.iter().any(|constraint| {
        let (mut goes, mut stays) = (false, false);
        each_point_held(sketch, &constraint.kind, &mut |point| {
            if gripped.contains(&point) { goes = true } else { stays = true }
        });
        goes && stays
    })
}

/// Whether a figure of `sketch` holds curves that go beside curves that stay.
fn figure_split(sketch: &SketchRec, going: &Going<'_>) -> bool {
    sketch.figures.iter().any(|figure| {
        let goes = figure.curves.iter().filter(|curve| going.curves.contains(curve)).count();
        goes > 0 && goes < figure.curves.len()
    })
}

/// Whether a pattern or an offset of `sketch` reads anything that goes - its source, its copies, the path, the line or
/// the centre it is laid by: its copies are laid again as that moves, which only the settle of a frame does.
fn laid_from(sketch: &SketchRec, going: &Going<'_>) -> bool {
    let reads = |refs: &RefSet| {
        refs.ids().any(|id| {
            matches!(id, AnyId::Entity(curve) if going.curves.contains(&curve))
                || matches!(id, AnyId::SketchPoint(point) if going.points.contains(&point))
        })
    };
    let patterned = sketch.patterns.iter().any(|pattern| reads(&refs_of(pattern)));
    patterned || sketch.offsets.iter().any(|offset| reads(&refs_of(offset)))
}

/// The references `record` holds.
fn refs_of(record: &impl Record) -> RefSet {
    let mut refs = RefSet::new();
    record.refs(&mut refs);
    refs
}
