//! The checks of the requests on a sketch that are more than a call, one function a request: the tables of
//! `check.rs` hand each request to its own.

use qymcad_doc::{AnyId, DimMode, Name, Refusal, SketchRec};

use super::super::corner::{corners, cut_of};
use super::super::cut::{at_an_end, extensions, trail_crosses, trim_plan};
use super::super::refusals as r;
use super::super::sizes::{corner_size, resize_fits};
use super::super::solve::independence;
use super::{Checked, entities, held_alone, judged, layout, seat, sketch, there};
use crate::{CornerSet, ItemTransform, SketchSize, TrialProbe, sketch_size_spec};

/// The component of a new sketch is there and its seat is one it may take.
pub(super) fn create_check(view: Checked<'_>, new: &crate::NewSketch) -> Result<(), Refusal> {
    let part = view.component(new.part).ok_or_else(|| Refusal::gone(AnyId::Component(new.part)))?;
    seat(view, part.id, &new.seat)
}

/// A sketch seated again: it is there, and the new seat suits its part.
pub(super) fn reseat_check(view: Checked<'_>, change: &crate::ReplaceSeat) -> Result<(), Refusal> {
    sketch(view, change.sketch)?;
    let part = qymcad_doc::node_holding(view.view, AnyId::Sketch(change.sketch))
        .map(|n| n.part)
        .ok_or_else(|| Refusal::gone(AnyId::Sketch(change.sketch)))?;
    seat(view, part, &change.seat)
}

/// The sketch is there and its new origin is a place.
pub(super) fn origin_check(view: Checked<'_>, origin: &crate::SketchOrigin) -> Result<(), Refusal> {
    sketch(view, origin.sketch).and_then(|_| if origin.at.is_finite() { Ok(()) } else { Err(r::no_size()) })
}

/// A name given is not empty and not taken beside it.
pub(super) fn rename_check(view: Checked<'_>, rename: &crate::RenameRec<SketchRec>) -> Result<(), Refusal> {
    sketch(view, rename.id)?;
    match &rename.name {
        Name::Given(text) if text.trim().is_empty() => Err(r::name_empty(rename.id)),
        Name::Given(text) if rename.beside.iter().any(|shown| shown == text.trim()) => {
            Err(r::name_taken_here(rename.id, text.trim()))
        }
        Name::Given(_) | Name::Auto(_) => Ok(()),
    }
}

/// The label moved is of a dimension still there.
pub(super) fn label_check(view: Checked<'_>, label: &crate::MoveDimLabel) -> Result<(), Refusal> {
    let s = sketch(view, label.sketch)?;
    let held = s.constraints.get(label.constraint).ok_or_else(|| Refusal::gone(AnyId::Constraint(label.constraint)))?;
    if held.dimension.is_none() { Err(r::not_a_dimension(label.constraint)) } else { Ok(()) }
}

/// The dimension is there, and made driving it adds a hold that argues with nothing.
pub(super) fn driven_check(
    view: Checked<'_>,
    probe: &dyn TrialProbe,
    change: &crate::SetDimMode,
) -> Result<(), Refusal> {
    let s = sketch(view, change.sketch)?;
    let held =
        s.constraints.get(change.constraint).ok_or_else(|| Refusal::gone(AnyId::Constraint(change.constraint)))?;
    if held.dimension.is_none() {
        return Err(r::not_a_dimension(change.constraint));
    }
    if change.mode == DimMode::Driving {
        let mut driving = s.clone();
        if let Some(c) = qymcad_doc::StoreEdit::over(&mut driving.constraints).get_mut(change.constraint)
            && let Some(d) = c.dimension.as_mut()
        {
            d.mode = DimMode::Driving;
        }
        let problem = probe.sketch_problem(&driving, view.values);
        let key = qymcad_solver::sketch::ConstraintKey { raw: change.constraint.raw() };
        held_alone(independence(&problem, key, probe))?;
    }
    Ok(())
}

/// The curve trimmed is there and has a piece to take near the click.
pub(super) fn trim_check(view: Checked<'_>, trim: &crate::TrimAt) -> Result<(), Refusal> {
    let s = sketch(view, trim.sketch)?;
    there(s.entities.get(trim.entity), AnyId::Entity(trim.entity))?;
    trim_plan(s, trim.entity, trim.near).map(|_| ()).ok_or_else(r::no_size)
}

/// The curve and the curve it runs to are there, and its way on meets something.
pub(super) fn extend_check(view: Checked<'_>, extend: &crate::ExtendCurve) -> Result<(), Refusal> {
    let s = sketch(view, extend.sketch)?;
    there(s.entities.get(extend.entity), AnyId::Entity(extend.entity))?;
    if let crate::ExtendTill::Curve(to) = extend.till {
        there(s.entities.get(to), AnyId::Entity(to))?;
    }
    extensions(s, *extend).map(|_| ())
}

/// The curve is there and is not broken at an end.
pub(super) fn break_check(view: Checked<'_>, at: &crate::BreakAt) -> Result<(), Refusal> {
    let s = sketch(view, at.sketch)?;
    there(s.entities.get(at.entity), AnyId::Entity(at.entity))?;
    if at_an_end(s, at.entity, at.at) { Err(r::break_at_end()) } else { Ok(()) }
}

/// Two curves of the sketch, not one, that cross.
pub(super) fn crossing_check(view: Checked<'_>, at: &crate::CrossingAt) -> Result<(), Refusal> {
    let s = sketch(view, at.sketch)?;
    there(s.entities.get(at.first), AnyId::Entity(at.first))?;
    there(s.entities.get(at.second), AnyId::Entity(at.second))?;
    if at.first == at.second {
        return Err(r::no_crossing());
    }
    super::super::cut::crossing_to_cut(s, *at).map(drop)
}

/// A trail of two points or more that crosses a curve.
pub(super) fn power_trim_check(view: Checked<'_>, path: &crate::TrimPath) -> Result<(), Refusal> {
    let s = sketch(view, path.sketch)?;
    if path.path.len() < 2 {
        return Err(r::too_few_points());
    }
    if trail_crosses(s, &path.path) { Ok(()) } else { Err(r::no_crossing()) }
}

/// The curves of the corners are there and each corner fits its size.
pub(super) fn corner_check(view: Checked<'_>, cut: &crate::CornerCut) -> Result<(), Refusal> {
    let s = sketch(view, cut.sketch)?;
    if let CornerSet::Pair { first, second, .. } = &cut.corners {
        there(s.entities.get(*first), AnyId::Entity(*first))?;
        there(s.entities.get(*second), AnyId::Entity(*second))?;
    }
    if let CornerSet::Curves(picked) = &cut.corners {
        picked.iter().try_for_each(|e| there(s.entities.get(*e), AnyId::Entity(*e)))?;
    }
    if let CornerSet::Set { crossings, .. } = &cut.corners {
        crossings
            .iter()
            .flat_map(|c| [c.first, c.second])
            .try_for_each(|e| there(s.entities.get(e), AnyId::Entity(e)))?;
    }
    let size = corner_size(view.values, &cut.tool)?;
    for at in corners(s, &cut.corners)? {
        cut_of(s, &at, size).ok_or_else(|| r::corner_does_not_fit(at.place()))?;
    }
    Ok(())
}

/// A corner is resized, and its new size is in range.
pub(super) fn corner_size_check(view: Checked<'_>, size: &crate::CornerSize) -> Result<(), Refusal> {
    let s = sketch(view, size.sketch)?;
    there(s.entities.get(size.corner), AnyId::Entity(size.corner))?;
    if !resize_fits(s, size) {
        return Err(r::not_a_corner());
    }
    corner_size(view.values, &size.tool).map(|_| ())
}

/// The curves are there, the distance is in range, and the offset can be laid.
pub(super) fn offset_check(view: Checked<'_>, offset: &crate::OffsetItems) -> Result<(), Refusal> {
    let s = sketch(view, offset.sketch)?;
    entities(view, offset.sketch, &offset.entities)?;
    let laid = super::super::sizes::offset_laying(view.values, offset)?;
    super::super::offset::plan(s, &laid.op, laid.distance).map(|_| ()).map_err(r::offset)
}

/// The items are there, a scale factor and an angle are in range, and the factor changes a size.
pub(super) fn transform_check(view: Checked<'_>, transform: &crate::TransformItems) -> Result<(), Refusal> {
    let s = sketch(view, transform.sketch)?;
    if (transform.texts.is_empty() && transform.points.is_empty()) || !transform.entities.is_empty() {
        entities(view, transform.sketch, &transform.entities)?;
    }
    transform.texts.iter().try_for_each(|t| there(s.texts.get(*t), AnyId::Text(*t)))?;
    transform.points.iter().try_for_each(|p| there(s.points.get(*p), AnyId::SketchPoint(*p)))?;
    match &transform.how {
        ItemTransform::Scale { factor, .. } => {
            let factor = judged(view.values, factor, sketch_size_spec(SketchSize::ScaleFactor), "factor")?;
            if (factor - 1.0).abs() <= qymcad_math::tol::VALUE { Err(r::scale_of_nothing()) } else { Ok(()) }
        }
        ItemTransform::Rotate { by, .. } => {
            judged(view.values, by, sketch_size_spec(SketchSize::RotateTurn), "angle").map(|_| ())
        }
        ItemTransform::Move { .. } | ItemTransform::Copy { .. } => Ok(()),
    }
}

/// The sources are there, a pattern reopened is a layout, the layout is in range.
pub(super) fn pattern_check(view: Checked<'_>, pattern: &crate::SketchPattern) -> Result<(), Refusal> {
    let s = sketch(view, pattern.sketch)?;
    if pattern.points.is_empty() {
        entities(view, pattern.sketch, &pattern.source)?;
    }
    pattern.source.iter().try_for_each(|e| there(s.entities.get(*e), AnyId::Entity(*e)))?;
    pattern.points.iter().try_for_each(|p| there(s.points.get(*p), AnyId::SketchPoint(*p)))?;
    // a pattern reopened is a record of a layout, never a mirror, whose kind the layout would overwrite
    if let Some(id) = pattern.pattern {
        let laid = s.patterns.get(id).filter(|p| !matches!(p.kind, qymcad_doc::PatternKind::Mirror(_)));
        there(laid, AnyId::Pattern(id))?;
    }
    match &pattern.layout {
        crate::PatternLayout::Linear(linear) => row_lines(s, linear)?,
        crate::PatternLayout::Path(along) if !crate::sketch::along_path::is_a_path(s, &along.path) => {
            return Err(r::pattern_path());
        }
        crate::PatternLayout::Path(_) | crate::PatternLayout::Circular { .. } => {}
    }
    layout(view, &pattern.layout, pattern.pattern)
}

/// The lines the rows of a linear pattern are measured from: each a line of the sketch, never an arc or a curve gone,
/// and never a copy a pattern laid - the copies are laid again with new ids when a count or a source changes, and the
/// row would lose its line.
fn row_lines(s: &SketchRec, linear: &crate::LinearLayout) -> Result<(), Refusal> {
    let rows = std::iter::once(&linear.first).chain(linear.second.as_ref());
    for row in rows {
        if let qymcad_doc::RowFrom::Line(line) = row.direction.from
            && (s.laid_by_pattern(line) || crate::sketch::corner::line_points(s, line).is_none())
        {
            return Err(r::pattern_direction(line));
        }
    }
    Ok(())
}

/// The note is there and has words.
pub(super) fn note_check(view: Checked<'_>, note: &crate::SetNote) -> Result<(), Refusal> {
    there(sketch(view, note.sketch)?.notes.get(note.note), AnyId::Note(note.note))?;
    if note.content.trim().is_empty() { Err(r::note_empty()) } else { Ok(()) }
}

/// The sketch is there and something is bound again.
pub(super) fn found_check(view: Checked<'_>, found: &crate::AcceptSketchFound) -> Result<(), Refusal> {
    sketch(view, found.sketch)?;
    if found.rebinds.is_empty() { Err(r::rebind_unknown()) } else { Ok(()) }
}
