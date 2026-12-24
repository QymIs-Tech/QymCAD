//! A PART OF A DRAWING CARRIED BY A DRAG. The one job owned here: whether a drag moves some curves of its sketch, or
//! all of them, by themselves - every point of them, nothing tying them to what stays - so that every frame is the
//! same drawing with them shifted; how far the frames have carried them; and that shift written once, when the gesture
//! ends or its grip changes.
//!
//! Such a frame writes nothing: the solve would answer the shift itself (every tie among the points holds wherever
//! they stand together), and the view draws what it drew before, moved. Measured on a drawing of 3 236 curves: a frame
//! that wrote its 4 593 points, solved them and laid the drawing again took 120 ms.

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_curve2::Map2;
use qymcad_doc::{AnyId, Edit, EntityRec, Id, Record, RefSet, Refusal, SketchPointRec, SketchRec, StoreEdit};
use qymcad_math::{Point2, Vec2};

use super::work::Work;
use crate::DragPoints;

/// WHAT A DRAG CARRIES OF A SKETCH and how far from where its document still holds it: what the view draws moved.
#[derive(Clone, Debug, PartialEq)]
pub struct CarriedSketch {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// The points carried: every point of the curves carried and of no other curve.
    pub points: Arc<BTreeSet<Id<SketchPointRec>>>,
    /// How far, in the plane of the sketch.
    pub by: Vec2,
}

impl CarriedSketch {
    /// Whether what stands on `points` of the sketch is carried: a curve goes with all of its points or stays with all.
    #[must_use]
    pub fn takes(&self, points: &[Id<SketchPointRec>]) -> bool {
        points.iter().any(|point| self.points.contains(point))
    }

    /// `sketch` with the points carried where the drag has carried them: what is laid over it stands on.
    #[must_use]
    pub fn shown(&self, sketch: &SketchRec) -> SketchRec {
        let mut shown = sketch.clone();
        let mut points = StoreEdit::over(&mut shown.points);
        for point in self.points.iter() {
            if let Some(point) = points.get_mut(*point) {
                point.at += self.by;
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
        let carried = CarriedSketch { sketch: op.sketch, points: Arc::new(points), by: op.to - start };
        Some(Carry { grip: Arc::from(op.grip.as_slice()), start, carried })
    }

    /// The carry led to where `op` leads it; `None` when it grips other points.
    pub(super) fn led(&self, op: &DragPoints) -> Option<Carry> {
        (self.carried.sketch == op.sketch && *self.grip == *op.grip).then(|| {
            let carried = CarriedSketch { by: op.to - self.start, ..self.carried.clone() };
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
        if *by == Vec2::ZERO {
            return Ok(());
        }
        let mut work = Work::open(edit, *sketch)?;
        super::copy::move_points(&mut work, points, Map2::shift(*by));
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

/// What a drag would carry of a sketch.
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
