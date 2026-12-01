//! The driven copies of a sketch laid where their source puts them: the copies of a held offset at the distance its
//! dimension holds ([`super::held`]). Run after the solve of every run and inside it, with the edit, so a copy follows
//! its source within the step that moved the source and a laying that needs new points or curves takes their ids from
//! the edit. Their points are fixed in the solve ([`super::translate::sketch_problem`]): a copy is never dragged by a
//! constraint, only laid. The maps of the instances of a pattern are read here too ([`instance_maps`]): its copies are
//! laid when the pattern changes ([`super::counts`]), and between changes the solve holds them as the images of their
//! source by these maps ([`super::translate::sketch_problem`]).

use qymcad_curve2::Map2;
use qymcad_doc::{
    ConstraintRec, Edit, EntityRec, Evaluation, Id, PatternField, PatternKind, PatternNumber, PatternNumbers,
    PatternRec, Refusal, RowDirection, RowFrom, RowNumbers, RowWay, SketchItem, SketchItemValue, SketchRec, TwinBy,
    ValueKey, pattern_maps, twin_in_source,
};
use qymcad_math::{Angle, Vec2};

use super::work::Work;
use crate::Cascade;
use crate::remove::{deletion, remove_all};

/// Lays every pattern copy and every held offset copy of the sketch `id` where its source puts it, and takes out the
/// copies and points a held offset let go of.
pub(super) fn copies(edit: &mut Edit<'_>, id: Id<SketchRec>, evaluation: &Evaluation) -> Result<(), Refusal> {
    let mut work = Work::open(edit, id)?;
    let gone = super::held::follow(&mut work, evaluation)?;
    work.close()?;
    if gone.is_empty() {
        return Ok(());
    }
    let doomed = deletion(edit.view().as_view(), &gone, Cascade::Alone);
    remove_all(edit, &doomed)
}

/// The number of a pattern's value.
fn number(sketch: &SketchRec, evaluation: &Evaluation, number: PatternNumber) -> Option<f64> {
    let key = ValueKey::SketchItem(SketchItemValue { sketch: sketch.id, item: SketchItem::Pattern(number) });
    evaluation.number(&key).ok()
}

/// How many instances a direction of a pattern lays, the source counted.
fn count(sketch: &SketchRec, evaluation: &Evaluation, at: PatternNumber) -> Option<usize> {
    let n = number(sketch, evaluation, at)?;
    let n = qymcad_value::count_of(
        n,
        qymcad_value::CountRange { min: 1, max: qymcad_value::Limits::MAX_PATTERN_INSTANCES },
    )?;
    usize::try_from(n).ok()
}

/// The fields of one direction of a linear pattern.
#[derive(Clone, Copy)]
struct RowFields {
    /// How many.
    count: PatternField,
    /// How far apart.
    spacing: PatternField,
    /// The angle from what it is measured from.
    angle: PatternField,
}

/// The fields of the first direction.
const FIRST: RowFields =
    RowFields { count: PatternField::Count, spacing: PatternField::Spacing, angle: PatternField::Angle };

/// The fields of the second direction.
const SECOND: RowFields = RowFields {
    count: PatternField::SecondCount,
    spacing: PatternField::SecondSpacing,
    angle: PatternField::SecondAngle,
};

/// The heading a row's angle is measured from: an axis of the sketch, or a line of it from its start to its end, as
/// the line stands now, so the row turns with the line; `None` when the line is gone or has no length.
fn base_heading(sketch: &SketchRec, from: RowFrom) -> Option<Angle> {
    match from {
        RowFrom::AxisX => Some(Angle::ZERO),
        RowFrom::AxisY => Some(Angle::degrees(90.0)),
        RowFrom::Line(line) => line_heading(sketch, line),
    }
}

/// The heading of a line of the sketch from its start to its end, as it stands now; `None` when the curve is no line
/// or the line has no length ([`SketchRec::segment`]).
pub(super) fn line_heading(sketch: &SketchRec, line: Id<EntityRec>) -> Option<Angle> {
    let segment = sketch.segment(super::corner::line_points(sketch, line)?)?;
    Some((segment.to - segment.from).heading())
}

/// One direction of a linear pattern in numbers: the step is the spacing along the heading of what it is measured
/// from turned by its angle, reversed when it runs against it.
fn row_numbers(sketch: &SketchRec, evaluation: &Evaluation, row: RowOf<'_>) -> Option<RowNumbers> {
    let at = |field| PatternNumber { pattern: row.pattern, field };
    let base = base_heading(sketch, row.direction.from)?;
    let turn = Angle::degrees(number(sketch, evaluation, at(row.fields.angle))?);
    let heading = Angle::radians(base.to_radians() + turn.to_radians());
    let spacing = number(sketch, evaluation, at(row.fields.spacing))?;
    let along = Vec2::at_heading(heading) * spacing;
    let step = match row.direction.way {
        RowWay::Along => along,
        RowWay::Against => -along,
    };
    Some(RowNumbers { count: count(sketch, evaluation, at(row.fields.count))?, step })
}

/// A direction of a pattern with its fields.
#[derive(Clone, Copy)]
struct RowOf<'a> {
    /// The pattern.
    pattern: Id<PatternRec>,
    /// Its stored direction.
    direction: &'a RowDirection,
    /// Its fields.
    fields: RowFields,
}

/// The rigid map of every instance of a pattern, the source (the identity) first; `None` when a value of its layout
/// has no number, or a row runs along a line that is gone.
pub(super) fn instance_maps(sketch: &SketchRec, pattern: &PatternRec, evaluation: &Evaluation) -> Option<Vec<Map2>> {
    let at = |field| PatternNumber { pattern: pattern.id, field };
    let row = |direction, fields| RowOf { pattern: pattern.id, direction, fields };
    let numbers = match &pattern.kind {
        PatternKind::Linear(linear) => PatternNumbers::Linear {
            first: row_numbers(sketch, evaluation, row(&linear.first.direction, FIRST))?,
            second: match &linear.second {
                Some(second) => Some(row_numbers(sketch, evaluation, row(&second.direction, SECOND))?),
                None => None,
            },
        },
        PatternKind::Circular(circular) => PatternNumbers::Circular {
            centre: circular.centre,
            count: count(sketch, evaluation, at(PatternField::Count))?,
            total: Angle::degrees(number(sketch, evaluation, at(PatternField::TotalAngle))?),
        },
        PatternKind::Path(path) => {
            let numbers = super::along_path::PathNumbers {
                count: count(sketch, evaluation, at(PatternField::Count))?,
                spacing: number(sketch, evaluation, at(PatternField::Spacing))?,
            };
            return super::along_path::path_maps(sketch, pattern, path, numbers);
        }
        // the copies of a mirror are laid by the mirror and held by ties, never laid again from a layout
        PatternKind::Mirror(_) => return None,
    };
    Some(pattern_maps(&numbers))
}

/// THE SIZE OF THE SOURCE A SIZE OF A COPY OF A PATTERN WAS CARRIED FROM: the dimension of the source of the same kind
/// standing on the points the copy's points are the images of, so a value typed for the copy is the value of the
/// source and every copy takes it, as a pattern of pro CAD sizes its instances by their source. `None` for a dimension
/// that is no size a pattern carried, or whose source is gone. Reported behaviour: a size changed on a copy changed
/// nothing; the copy's size only showed its source's.
pub(crate) fn led_size(sketch: &SketchRec, constraint: Id<ConstraintRec>) -> Option<Id<ConstraintRec>> {
    let copy = sketch.constraints.get(constraint)?;
    copy.dimension.as_ref()?;
    let pattern = sketch.patterns.iter().find(|p| p.ties.contains(&constraint))?;
    let by = TwinBy::of(&pattern.kind);
    twin_in_source(&pattern.images, copy, sketch.constraints.iter().filter(|c| c.dimension.is_some()), by)
}
