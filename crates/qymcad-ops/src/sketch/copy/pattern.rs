//! A pattern of a sketch laid and taken apart: the copies of what it holds at the places its layout gives, and the
//! pattern deleted with what it laid.

use super::{
    AnyId, Applied, CircularPattern, Edit, LinearPattern, PatternAt, PatternKind, PatternLayout, PatternRec,
    PatternRow, Refusal, RowDirection, RowFrom, SketchPattern, StoreEdit, Value, ValueInput, Work,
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
                spacing: value(&r.spacing),
                direction: RowDirection {
                    from: r.direction.from,
                    angle: value(&r.direction.angle),
                    way: r.direction.way,
                },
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
        PatternLayout::Path(along) => PatternKind::Path(qymcad_doc::PathPattern {
            path: along.path.clone(),
            count: value(&along.count),
            spacing: value(&along.spacing),
            fill: along.fill,
            turn: along.turn,
            way: along.way,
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

/// THE ROWS MEASURED FROM A LINE A DELETE TAKES let go of it: each is measured from the sketch's X axis instead, its
/// angle turned by the heading the line stood at, so the copies stay where they stand and go on following their
/// source; left on a line gone, the row would lay nothing again and its copies would stand free. A pattern the delete
/// takes too is left as it is.
pub(crate) fn rows_let_go(edit: &mut Edit<'_>, doomed: &std::collections::BTreeSet<AnyId>) {
    let mut lines_gone: Vec<RowLetGo> = Vec::new();
    {
        let view = edit.view();
        let view = view.as_view();
        let touched: std::collections::BTreeSet<_> = doomed.iter().filter_map(|id| view.sketch_of(*id)).collect();
        for sketch in view.sketches().iter().filter(|sketch| touched.contains(&sketch.id)) {
            for p in sketch.patterns.iter().filter(|p| !doomed.contains(&AnyId::Pattern(p.id))) {
                let PatternKind::Linear(linear) = &p.kind else { continue };
                let mut look = |place: RowPlace, row: &PatternRow| {
                    let RowFrom::Line(line) = row.direction.from else { return };
                    if !doomed.contains(&AnyId::Entity(line)) {
                        return;
                    }
                    // a line of no length has no heading: the row goes to the X axis with its angle as it is
                    let heading = super::super::follow::line_heading(sketch, line).unwrap_or(qymcad_math::Angle::ZERO);
                    lines_gone.push(RowLetGo { sketch: sketch.id, pattern: p.id, place, heading });
                };
                look(RowPlace::First, &linear.first);
                if let Some(second) = &linear.second {
                    look(RowPlace::Second, second);
                }
            }
        }
    }
    for gone in lines_gone {
        let mut sketches = edit.sketches();
        let Some(sketch) = sketches.get_mut(gone.sketch) else { continue };
        let mut patterns = StoreEdit::over(&mut sketch.patterns);
        let Some(pattern) = patterns.get_mut(gone.pattern) else { continue };
        let PatternKind::Linear(linear) = &mut pattern.kind else { continue };
        let row = match gone.place {
            RowPlace::First => Some(&mut linear.first),
            RowPlace::Second => linear.second.as_mut(),
        };
        let Some(row) = row else { continue };
        row.direction.from = RowFrom::AxisX;
        // a formula that would nest too deep to take the heading as a term gives way to the heading alone: the row
        // keeps the way the line ran, the formula's own turn let go
        let heading = gone.heading.to_degrees();
        row.direction.angle = turned_by(&row.direction.angle, heading).unwrap_or_else(|| Value::literal(heading));
    }
}

/// A row of a pattern whose line a delete takes, and the heading the line stood at.
struct RowLetGo {
    sketch: qymcad_doc::Id<qymcad_doc::SketchRec>,
    pattern: qymcad_doc::Id<PatternRec>,
    place: RowPlace,
    heading: qymcad_math::Angle,
}

/// Which row of a linear pattern.
#[derive(Clone, Copy)]
enum RowPlace {
    /// The first.
    First,
    /// The second.
    Second,
}

/// An angle turned by `by` degrees ([`ValueInput::plus`]); `None` for a formula that would nest too deep.
fn turned_by(angle: &Value, by: f64) -> Option<Value> {
    angle.input().plus(by).map(Value::typed)
}
