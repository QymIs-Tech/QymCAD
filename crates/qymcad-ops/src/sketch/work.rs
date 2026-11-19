//! The working copy of one sketch inside an edit: the sketch record taken out of the draft, written point by point,
//! curve by curve, and put back whole. A sketch's own stores are shared with the revision until they are first
//! written, so the copy costs the stores the operation changes.
//!
//! The copy is taken out rather than borrowed because new ids come from the edit itself ([`Edit::new_id`]): a borrow of
//! the sketch through the edit's store guard would forbid asking the edit for an id while the sketch is held.

use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, Dimension, Edit, EntityKind, EntityRec, EntityUse, Id, LabelStand, PointMade,
    Refusal, SketchPointRec, SketchRec, StoreEdit,
};
use qymcad_math::{Point2, tol};

use crate::Applied;

/// One sketch taken out of the draft of an edit, written, and put back by [`Work::close`].
pub(super) struct Work<'a, 'h> {
    /// The edit the sketch is put back into.
    pub(super) edit: &'a mut Edit<'h>,
    /// The sketch as it is being written.
    pub(super) sketch: SketchRec,
    /// The records made so far, for the step's account.
    made: Vec<AnyId>,
}

impl<'a, 'h> Work<'a, 'h> {
    /// The sketch `id` of the draft, taken out to be written.
    pub(super) fn open(edit: &'a mut Edit<'h>, id: Id<SketchRec>) -> Result<Work<'a, 'h>, Refusal> {
        let sketch = edit.view().sketch(id).cloned().ok_or_else(|| Refusal::gone(AnyId::Sketch(id)))?;
        Ok(Work { edit, sketch, made: Vec::new() })
    }

    /// Where a point stands.
    pub(super) fn at(&self, point: Id<SketchPointRec>) -> Option<Point2> {
        self.sketch.point_at(point)
    }

    /// The first of `among` standing at `at`, within [`tol::SAME_POINT`].
    pub(super) fn standing_at(
        &self,
        among: impl IntoIterator<Item = Id<SketchPointRec>>,
        at: Point2,
    ) -> Option<Id<SketchPointRec>> {
        among.into_iter().find(|p| self.at(*p).is_some_and(|q| q.distance(at) <= tol::SAME_POINT.mm))
    }

    /// A new point at `at`, drawn.
    pub(super) fn point(&mut self, at: Point2) -> Result<Id<SketchPointRec>, Refusal> {
        self.point_made(at, PointMade::Drawn)
    }

    /// A new point at `at`, made as `made` says.
    pub(super) fn point_made(&mut self, at: Point2, made: PointMade) -> Result<Id<SketchPointRec>, Refusal> {
        let id = self.edit.new_id();
        StoreEdit::over(&mut self.sketch.points).insert(SketchPointRec { id, at, made })?;
        self.made.push(AnyId::SketchPoint(id));
        Ok(id)
    }

    /// Moves a point to `to`; a point that is not there is left alone.
    pub(super) fn move_point(&mut self, point: Id<SketchPointRec>, to: Point2) {
        if let Some(p) = StoreEdit::over(&mut self.sketch.points).get_mut(point) {
            p.at = to;
        }
    }

    /// A new curve.
    pub(super) fn entity(&mut self, kind: EntityKind, usage: EntityUse) -> Result<Id<EntityRec>, Refusal> {
        let id = self.edit.new_id();
        StoreEdit::over(&mut self.sketch.entities).insert(EntityRec { id, kind, usage })?;
        self.made.push(AnyId::Entity(id));
        Ok(id)
    }

    /// The curve `id` given another shape, keeping its id and its use.
    pub(super) fn reshape(&mut self, id: Id<EntityRec>, kind: EntityKind) {
        if let Some(entity) = StoreEdit::over(&mut self.sketch.entities).get_mut(id) {
            entity.kind = kind;
        }
    }

    /// A new constraint that measures nothing.
    pub(super) fn constraint(&mut self, kind: ConstraintKind) -> Result<Id<ConstraintRec>, Refusal> {
        self.constraint_with(kind, None)
    }

    /// A new constraint, with the dimension it carries when it measures.
    pub(super) fn constraint_with(
        &mut self,
        kind: ConstraintKind,
        dimension: Option<Dimension>,
    ) -> Result<Id<ConstraintRec>, Refusal> {
        let id = self.edit.new_id();
        // a linear dimension the view would place stands outside the shape it measures
        let dimension = dimension.map(|mut held| {
            if held.label.stand == LabelStand::Default
                && let Some(label) = super::outward::outward(&self.sketch, &kind)
            {
                held.label = label;
            }
            held
        });
        StoreEdit::over(&mut self.sketch.constraints).insert(ConstraintRec { id, kind, dimension })?;
        self.made.push(AnyId::Constraint(id));
        Ok(id)
    }

    /// Notes a record made outside the helpers above (a figure, a pattern, a text), for the step's account.
    pub(super) fn made(&mut self, id: AnyId) {
        self.made.push(id);
    }

    /// Puts the sketch back into the draft and answers what was made.
    pub(super) fn close(self) -> Result<Applied, Refusal> {
        let Work { edit, sketch, made } = self;
        let id = sketch.id;
        let mut sketches = edit.sketches();
        let slot = sketches.get_mut(id).ok_or_else(|| Refusal::gone(AnyId::Sketch(id)))?;
        *slot = sketch;
        Ok(Applied { made, removed: Vec::new() })
    }
}

/// THE NUMBERS OF AN EDIT: the evaluation of the revision it was opened on while nothing has been written into it (a
/// draft nothing has written holds the values of that revision, evaluated when it was committed), else its draft
/// evaluated now. Measured: on the shipped case example the four evaluations of a frame of a drag were 11 % of it,
/// and the release of a drag of the sketch of 95 curves of korobochka evaluated every value once more, 0.05 ms of its
/// 0.5.
pub(super) fn numbers(edit: &Edit<'_>) -> std::sync::Arc<qymcad_doc::Evaluation> {
    if edit.touched().is_empty() {
        std::sync::Arc::clone(&edit.base().evaluation)
    } else {
        std::sync::Arc::new(qymcad_doc::evaluate(edit.view().doc(), &crate::Specs))
    }
}
