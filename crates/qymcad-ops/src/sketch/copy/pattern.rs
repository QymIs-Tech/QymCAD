//! A pattern of a sketch laid and taken apart: the copies of what it holds at the places its layout gives, and the
//! pattern deleted with what it laid.

use super::{
    AnyId, Applied, CircularPattern, Edit, LinearPattern, PatternAt, PatternKind, PatternLayout, PatternRec,
    PatternRow, PatternStep, Refusal, SketchPattern, StoreEdit, Value, ValueInput, Work,
};

/// Makes a pattern, or changes one: the record written with its values; the copies are laid by the settle from the
/// evaluated counts. A change of the source lets the old copies go.
pub(in crate::sketch) fn pattern(edit: &mut Edit<'_>, op: &SketchPattern) -> Result<Applied, Refusal> {
    let mut work = Work::open(edit, op.sketch)?;
    let kind = pattern_kind(&op.layout);
    let gone = if let Some(id) = op.pattern {
        let mut patterns = StoreEdit::over(&mut work.sketch.patterns);
        let Some(record) = patterns.get_mut(id) else {
            return Err(Refusal::gone(AnyId::Pattern(id)));
        };
        record.kind = kind;
        record.source.clone_from(&op.source);
        record.points.clone_from(&op.points);
        Vec::<AnyId>::new()
    } else {
        let id = work.edit.new_id();
        StoreEdit::over(&mut work.sketch.patterns).insert(PatternRec {
            id,
            source: op.source.clone(),
            kind,
            copies: Vec::new(),
            points: op.points.clone(),
            point_copies: Vec::new(),
            ties: Vec::new(),
            images: Vec::new(),
        })?;
        work.made(AnyId::Pattern(id));
        Vec::new()
    };
    let applied = work.close()?;
    super::super::counts::drop_records(edit, &gone)?;
    Ok(applied)
}

/// The stored layout of a requested one.
fn pattern_kind(layout: &PatternLayout) -> PatternKind {
    let value = |input: &ValueInput| Value::typed(input.clone());
    match layout {
        PatternLayout::Linear(linear) => {
            let row = |r: &crate::PatternRowBy| PatternRow {
                count: value(&r.count),
                step: PatternStep { x: value(&r.step_x), y: value(&r.step_y) },
            };
            PatternKind::Linear(Box::new(LinearPattern {
                first: row(&linear.first),
                second: linear.second.as_ref().map(row),
            }))
        }
        PatternLayout::Circular { centre, count, total_angle } => PatternKind::Circular(CircularPattern {
            centre: *centre,
            count: value(count),
            total_angle: value(total_angle),
        }),
    }
}

/// Deletes a pattern: its copies go with it, with what stood on them (the records of the figures copied, their
/// centres), its source stays.
pub(in crate::sketch) fn delete_pattern(edit: &mut Edit<'_>, op: PatternAt) -> Result<Applied, Refusal> {
    let mut applied =
        super::super::counts::drop_laid(edit, op)?.ok_or_else(|| Refusal::gone(AnyId::Pattern(op.pattern)))?;
    let doomed = crate::remove::deletion(edit.view().as_view(), &[AnyId::Pattern(op.pattern)], crate::Cascade::Alone);
    crate::remove::remove_all(edit, &doomed)?;
    applied.removed.extend(doomed);
    applied.made.clear();
    Ok(applied)
}
