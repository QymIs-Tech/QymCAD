//! THE SKETCHES A SETTLE LEFT STANDING SOLVED, for the rebuild to read: a mark holds the stores of the sketch as the
//! settle wrote it, the curves of its projections it laid and the numbers its problem reads, and says that
//! [`crate::solved_copy`] answers nothing for exactly that sketch. The one job owned here: telling the rebuild, at
//! once, what the whole check of a sketch would find, where a settle already found it. Measured by `sketch_cost`: the
//! copy of the rebuild built the whole problem of a sketch of 400 rectangles at every step, 21 records walked of each
//! rectangle, to answer that the sketch stood where its settle left it.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_doc::{
    ConstraintRec, EntityRec, Evaluation, FigureRec, Id, OffsetRec, PatternRec, ProjectionRec, SketchFrame,
    SketchPointRec, SketchRec, Store, ValueKey,
};
use qymcad_math::Latest;

use super::kept::LayoutsBySketch;

/// The marks of the sketches last settled, shared by the clones of the settle that left them and by the rebuild.
#[derive(Clone, Default)]
pub struct SolvedMarks {
    marks: Arc<Mutex<Latest<SolvedMark, MARKS_KEPT>>>,
    /// What the copies of the rebuild keep of their solves ([`crate::solved_copy`]), apart from what the settles keep:
    /// the rebuild runs beside them.
    copies: LayoutsBySketch,
}

impl std::fmt::Debug for SolvedMarks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let held = self.marks.lock().map_or(0, |held| held.count());
        write!(f, "SolvedMarks({held} sketches)")
    }
}

/// What the check of a sketch reads beside the sketch: the curves of its projections laid and the numbers.
#[derive(Clone, Copy)]
pub(crate) struct Read<'r> {
    /// The curves of the projections, laid where the bodies stand.
    pub(crate) projected: &'r BTreeMap<Id<EntityRec>, qymcad_curve2::Curve>,
    /// The numbers of the document.
    pub(crate) evaluation: &'r Evaluation,
}

/// A sketch left standing solved: what it was, by the stores the settle wrote (held, so no later write can take their
/// place), and what was read beside it.
struct SolvedMark {
    sketch: Id<SketchRec>,
    frame: SketchFrame,
    points: Store<SketchPointRec>,
    entities: Store<EntityRec>,
    constraints: Store<ConstraintRec>,
    figures: Store<FigureRec>,
    patterns: Store<PatternRec>,
    offsets: Store<OffsetRec>,
    projections: Store<ProjectionRec>,
    projected: BTreeMap<Id<EntityRec>, qymcad_curve2::Curve>,
    numbers: Vec<NumberRead>,
}

/// A number the problem of a sketch reads, by its bits; `None` for a value of no number (a fault).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct NumberRead {
    key: ValueKey,
    bits: Option<u64>,
}

/// How many sketches are marked: those a step and the steps beside it settle, as many as the settle keeps the solves
/// of (`SETTLES_KEPT`), so a sketch whose solve is kept has its mark kept too.
const MARKS_KEPT: usize = 8;

impl SolvedMarks {
    /// No sketch marked yet, the copies of the rebuild solved through `copies`.
    pub(super) fn over(copies: LayoutsBySketch) -> SolvedMarks {
        SolvedMarks { marks: Arc::default(), copies }
    }

    /// What the copies of the rebuild keep of their solves.
    pub(super) fn copies(&self) -> &LayoutsBySketch {
        &self.copies
    }

    /// `sketch` marked as standing solved with what was read beside it, the latest; the oldest let go past
    /// [`MARKS_KEPT`], an earlier mark of the same sketch replaced.
    pub(crate) fn put(&self, sketch: &SketchRec, read: Read<'_>) {
        let mark = SolvedMark {
            sketch: sketch.id,
            frame: sketch.frame,
            points: sketch.points.clone(),
            entities: sketch.entities.clone(),
            constraints: sketch.constraints.clone(),
            figures: sketch.figures.clone(),
            patterns: sketch.patterns.clone(),
            offsets: sketch.offsets.clone(),
            projections: sketch.projections.clone(),
            projected: read.projected.clone(),
            numbers: numbers_read(sketch.id, read.evaluation),
        };
        let mut held = self.marks.lock().unwrap_or_else(PoisonError::into_inner);
        let _before = held.take(|kept| kept.sketch == sketch.id);
        held.keep(mark);
    }

    /// WHETHER `sketch` IS MARKED STANDING SOLVED as it is, with what is read beside it: the very stores the settle
    /// wrote, the same frame, curves laid and numbers.
    pub(crate) fn stands(&self, sketch: &SketchRec, read: Read<'_>) -> bool {
        let held = self.marks.lock().unwrap_or_else(PoisonError::into_inner);
        held.iter().any(|mark| mark.is(sketch, read))
    }
}

impl SolvedMark {
    /// Whether the mark is of `sketch` as it is, with what is read beside it: the very stores the settle wrote, the same
    /// frame, curves laid and numbers.
    fn is(&self, sketch: &SketchRec, read: Read<'_>) -> bool {
        self.sketch == sketch.id
            && self.points.shares(&sketch.points)
            && self.entities.shares(&sketch.entities)
            && self.constraints.shares(&sketch.constraints)
            && self.figures.shares(&sketch.figures)
            && self.patterns.shares(&sketch.patterns)
            && self.offsets.shares(&sketch.offsets)
            && self.projections.shares(&sketch.projections)
            && self.frame == sketch.frame
            && self.projected == *read.projected
            && self.numbers == numbers_read(sketch.id, read.evaluation)
    }
}

/// The numbers the problem of `sketch` reads: its dimensions and the numbers typed on its items, each with its key.
pub(super) fn numbers_read(sketch: Id<SketchRec>, evaluation: &Evaluation) -> Vec<NumberRead> {
    let of_sketch = |key: &ValueKey| {
        if let ValueKey::Dimension(dimension) = key {
            return dimension.sketch == sketch;
        }
        if let ValueKey::SketchItem(item) = key {
            return item.sketch == sketch;
        }
        false
    };
    let mut read: Vec<NumberRead> = evaluation
        .values()
        .iter()
        .filter(|&(key, _)| of_sketch(key))
        .map(|(key, value)| NumberRead { key: key.clone(), bits: Some(value.to_bits()) })
        .collect();
    let faults = evaluation.faults().keys().filter(|key| of_sketch(key));
    read.extend(faults.map(|key| NumberRead { key: key.clone(), bits: None }));
    read
}
