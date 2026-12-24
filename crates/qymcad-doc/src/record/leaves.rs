//! A SKETCH, OR SOME OF ITS CURVES, OUT OF THE DOCUMENT IT WAS TAKEN FROM: a copy held past that document names planes,
//! faces, bodies and variables another document gives to things of its own. The one job owned here: the copy made to
//! stand by itself - its numbers as they stood, no reference out of it.

use crate::evaluate::Evaluation;
use crate::evaluate::walk::{SketchSlot, by_mut};
use crate::records::{BasePlane, ConstraintRec, EntityRec, FigureRec, FrameShift, ProjectionRec, SketchPlane};
use crate::{Id, SketchRec, StoreEdit, Value, ValueInput, ValueKey};

/// Curves of a sketch with what ties and shapes them, held apart from it.
pub struct CurvesLeaving<'a> {
    /// The sketch they were taken from.
    pub sketch: Id<SketchRec>,
    /// The curves.
    pub entities: &'a mut Vec<EntityRec>,
    /// The constraints among them.
    pub constraints: &'a mut Vec<ConstraintRec>,
    /// The figures they make.
    pub figures: &'a mut Vec<FigureRec>,
}

/// Why a copy cannot stand by itself: a formula of it has no number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NoNumber {
    /// The value of the formula.
    pub key: ValueKey,
}

/// Formulas read as the numbers they stand at, and the first that has none.
struct Numbered<'a> {
    evaluation: &'a Evaluation,
    missed: Option<NoNumber>,
}

impl Numbered<'_> {
    /// The formula `value` holds under `key` made its number.
    fn read(&mut self, value: &mut Value, key: ValueKey) {
        let ValueInput::Formula(formula) = value.input() else { return };
        match self.evaluation.number(&key).or_else(|_| formula.eval(self.evaluation)) {
            Ok(number) => *value = Value::literal(number),
            Err(_) => self.missed = self.missed.take().or(Some(NoNumber { key })),
        }
    }

    /// Every value read, or the first that has no number.
    fn done(self) -> Result<(), NoNumber> {
        self.missed.map_or(Ok(()), Err)
    }
}

impl CurvesLeaving<'_> {
    /// THE CURVES LEAVE THEIR DOCUMENT, the values of which stood at `evaluation`: every formula becomes its number and
    /// a reference forgets the formula it kept.
    ///
    /// # Errors
    ///
    /// [`NoNumber`] for a formula with no number: in another document it would read the names of that one.
    pub fn leave(self, evaluation: &Evaluation) -> Result<(), NoNumber> {
        let CurvesLeaving { sketch, entities, constraints, figures } = self;
        let key = |slot: SketchSlot| slot.key(sketch);
        let mut numbered = Numbered { evaluation, missed: None };
        for constraint in constraints {
            let slot = SketchSlot::Dimension(constraint.id);
            if let Some(dimension) = &mut constraint.dimension {
                numbered.read(&mut dimension.value, key(slot));
                dimension.kept = None;
            }
        }
        for entity in entities {
            by_mut::entity_values(entity, &mut |at, value| numbered.read(value, key(SketchSlot::Item(at))));
        }
        for figure in figures {
            by_mut::figure_values(figure, &mut |at, value| numbered.read(value, key(SketchSlot::Item(at))));
        }
        numbered.done()
    }
}

impl SketchRec {
    /// Lets go the projections `which` takes: their curves stay where they stand as plain geometry.
    pub fn release_projections(&mut self, which: impl Fn(&ProjectionRec) -> bool) {
        let released: Vec<Id<ProjectionRec>> = self.projections.iter().filter(|p| which(p)).map(|p| p.id).collect();
        for id in released {
            let _released = StoreEdit::over(&mut self.projections).remove(id);
        }
    }

    /// THE SKETCH LEAVES ITS DOCUMENT, the values of which stood at `evaluation`: its numbers as of curves
    /// ([`CurvesLeaving::leave`]), its projections plain geometry, the file it came from forgotten; a plane that is a
    /// record or a face of that document is XY, the origin of the sketch at the origin there.
    ///
    /// # Errors
    ///
    /// [`NoNumber`] for a formula with no number.
    pub fn leave_document(&mut self, evaluation: &Evaluation) -> Result<(), NoNumber> {
        let sketch = self.id;
        let mut numbered = Numbered { evaluation, missed: None };
        by_mut::sketch_values(self, &mut |slot, value| numbered.read(value, slot.key(sketch)));
        numbered.done()?;
        for constraint in self.constraints.map_mut().values_mut() {
            if let Some(dimension) = &mut constraint.dimension {
                dimension.kept = None;
            }
        }
        self.release_projections(|_| true);
        self.source = None;
        if let SketchPlane::Datum(_) | SketchPlane::Face { .. } = self.plane {
            self.plane = SketchPlane::World(BasePlane::Xy);
            self.frame.shift = FrameShift::Projected;
        }
        Ok(())
    }
}
