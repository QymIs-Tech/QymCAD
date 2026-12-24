//! A PART OF A DRAWING CARRIED BY A DRAG OR A TURN. The one job owned here: whether a drag or the Rotate tool takes
//! some curves of its sketch, or all of them, by themselves - every point of them, nothing tying them to what stays -
//! so that every frame is the same drawing with them carried; where the frames have carried them; and the shift of a
//! drag written once, when the gesture ends or its grip changes. A turn is written by its own request, run once at the
//! end.
//!
//! Such a frame writes nothing: the solve would answer the shift itself (every tie among the points holds wherever
//! they stand together), and the view draws what it drew before, moved. Measured on a drawing of 3 236 curves: a frame
//! that wrote its 4 593 points, solved them and laid the drawing again took 120 ms.

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_curve2::Map2;
use qymcad_doc::{
    AnyId, ConstraintKind, DistanceAxis, Edit, EntityKind, EntityRec, FigureShape, Id, Record, RefSet, Refusal,
    SketchPointRec, SketchRec, StoreEdit,
};
use qymcad_math::{Angle, Point2};

use super::work::Work;
use crate::{CheckCtx, DragPoints, ItemTransform, OpRequest, SketchOp};

/// WHAT A DRAG OR A TURN CARRIES OF A SKETCH and where from where its document still holds it: what the view draws
/// moved.
#[derive(Clone, Debug, PartialEq)]
pub struct CarriedSketch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points carried: every point of the curves carried and of no other curve.
    pub points: Arc<BTreeSet<Id<SketchPointRec>>>,
    /// Where to, in the plane of the sketch: a shift or a turn.
    pub by: Map2,
}

impl CarriedSketch {
    /// Whether what stands on `points` of the sketch is carried: a curve goes with all of its points or stays with all.
    #[must_use]
    pub fn takes(&self, points: &[Id<SketchPointRec>]) -> bool {
        points.iter().any(|point| self.points.contains(point))
    }

    /// WHAT THE TURN `request` CARRIES BY ITSELF, asked of the revision its gesture began on; `None` for any other
    /// request, and for a turn whose frames are to be written: one taking a text, or curves that do not go by
    /// themselves ([`goes_by_itself`]) or that something holds by the axes of the sheet ([`held_by_the_sheet`]).
    /// Measured on a drawing of 3 236 curves, a frame that wrote and solved its points took 120 ms.
    ///
    /// # Errors
    ///
    /// The refusal of the check of the request, the one its run asks first.
    pub fn turned(request: &OpRequest, ctx: &CheckCtx<'_>) -> Result<Option<CarriedSketch>, Refusal> {
        let OpRequest::Sketch(op) = request else { return Ok(None) };
        let SketchOp::Transform(items) = op else { return Ok(None) };
        let ItemTransform::Rotate { about, by } = &items.how else { return Ok(None) };
        if let Some(refusal) = super::check::refusal(op, ctx) {
            return Err(refusal);
        }
        let Some(sketch) = ctx.view.sketch(items.sketch) else { return Ok(None) };
        // the points its run takes: the centre of a rectangle goes with its sides
        let points = super::copy::points::moving(sketch, items);
        if !items.texts.is_empty() || !goes_by_itself(sketch, &points) || held_by_the_sheet(sketch, &points) {
            return Ok(None);
        }
        let turn = super::check::number(ctx.evaluation().as_ref(), by).map(Angle::degrees);
        Ok(turn.map(|turn| CarriedSketch {
            sketch: items.sketch,
            points: Arc::new(points),
            by: Map2::turn(*about, turn),
        }))
    }

    /// `sketch` with the points carried where the frames have carried them, the tangents given at them turned as they
    /// are: what is laid over it stands on.
    #[must_use]
    pub fn shown(&self, sketch: &SketchRec) -> SketchRec {
        let mut shown = sketch.clone();
        let mut points = StoreEdit::over(&mut shown.points);
        for point in self.points.iter() {
            if let Some(point) = points.get_mut(*point) {
                point.at = self.by.point(point.at);
            }
        }
        let splines: Vec<Id<EntityRec>> =
            sketch.entities.iter().filter(|e| matches!(e.kind, EntityKind::Spline { .. })).map(|e| e.id).collect();
        let mut curves = StoreEdit::over(&mut shown.entities);
        for spline in splines {
            if let Some(entity) = curves.get_mut(spline)
                && let EntityKind::Spline { nodes, .. } = &mut entity.kind
            {
                let going = nodes.iter_mut().filter(|node| self.points.contains(&node.point));
                going.for_each(|node| super::copy::carry_tangents(node, &|v| self.by.vector(v)));
            }
        }
        shown
    }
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
        let carried = CarriedSketch { sketch: op.sketch, points: Arc::new(points), by: Map2::shift(op.to - start) };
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
        let CarriedSketch { sketch, points, by } = &self.carried;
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
    let tied = sketch.constraints.iter().filter(|one| by_the_axes(&one.kind)).any(|one| {
        let mut goes = false;
        one.kind.each_point(&mut |point| goes |= gripped.contains(&point));
        goes
    });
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

/// What a drag or a turn would carry of a sketch.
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
        constraint.kind.each_point(&mut |point| {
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
