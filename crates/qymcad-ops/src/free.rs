//! The behaviour of the requests on the free contours ([`FreeContourOp`]): the check and the write of each. The copies
//! and the combinations are worked out on the exact curves by the plane geometry's own doors
//! ([`qymcad_curve2::Contour::offset`], [`qymcad_curve2::boolean2::apply`], [`qymcad_curve2::Map2`],
//! [`qymcad_curve2::Curve::scaled`]); what they make is laid as new contours, what they move is written in place.
//!
//! An offset of a closed contour lays both sides and keeps the copies that enclose more (outwards) or less (inwards)
//! than the contour, whichever way it runs, as the card of a contour offered it.

use qymcad_curve2::boolean2::{Op, Operands, apply};
use qymcad_curve2::{Closure, Contour, Map2, Offset, OffsetSide, Segment2, TaggedEdge};
use qymcad_doc::{AnyId, DocView, Edit, FreeContourRec, Id, LaidCurves, OpName, Refusal, RefusalPlace};
use qymcad_math::{Point2, Vec2};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::Limits;

use crate::operation::said;
use crate::{Applied, CombineHow, ContourFrom, FreeContourOp, MirrorAcross, OffsetWay};

/// The phrase of the step of `op`.
pub(crate) fn name(op: &FreeContourOp) -> OpName {
    OpName::new(Phrase::new(match op {
        FreeContourOp::Offset(_) => key!("op-free-contour-offset"),
        FreeContourOp::Mirror(_) => key!("op-free-contour-mirror"),
        FreeContourOp::Row(_) => key!("op-free-contour-row"),
        FreeContourOp::Combine(_) => key!("op-free-contour-combine"),
        FreeContourOp::Move(_) => key!("op-free-contour-move"),
        FreeContourOp::Turn(_) => key!("op-free-contour-turn"),
        FreeContourOp::Scale(_) => key!("op-free-contour-scale"),
        FreeContourOp::Delete(_) => key!("op-free-contour-delete"),
    }))
}

/// The refusal that a free contour is gone.
fn gone() -> Refusal {
    said(Phrase::new(key!("free-contour-gone")), RefusalPlace::Whole)
}

/// The refusal of a number of no use (a distance or a factor at or below zero, a count under two, a step of nothing).
fn no_size() -> Refusal {
    said(Phrase::new(key!("sketch-shape-no-size")), RefusalPlace::Whole)
}

/// The contour of the free contour `id`.
fn contour_of(view: DocView<'_>, id: Id<FreeContourRec>) -> Result<Contour<()>, Refusal> {
    let record = view.free_contour(id).ok_or_else(gone)?;
    record.contour().map_err(|_| said(Phrase::new(key!("free-contour-broken")), RefusalPlace::Whole))
}

/// The contour a copy is taken from: a free contour, or the outline of a contour of a sketch as its curves stand.
fn source_of(view: DocView<'_>, from: ContourFrom) -> Result<Contour<()>, Refusal> {
    match from {
        ContourFrom::Free(id) => contour_of(view, id),
        ContourFrom::Sketch(at) => {
            let sketch = view.sketch(at.sketch).ok_or_else(gone)?;
            let contour = sketch.contours.get(at.contour).ok_or_else(gone)?;
            let outline = sketch
                .contour_outline(contour, LaidCurves::Nothing)
                .ok_or_else(|| said(Phrase::new(key!("free-contour-broken")), RefusalPlace::Whole))?;
            Contour::new(outline.edges().iter().map(|e| TaggedEdge { curve: e.curve.clone(), tag: () }).collect())
                .map_err(|_| said(Phrase::new(key!("free-contour-broken")), RefusalPlace::Whole))
        }
    }
}

/// The contour `from` names, which must close.
fn closed_of(view: DocView<'_>, from: ContourFrom) -> Result<Contour<()>, Refusal> {
    let contour = source_of(view, from)?;
    if contour.closure() == Closure::Closed {
        Ok(contour)
    } else {
        Err(said(Phrase::new(key!("free-contour-not-closed")), RefusalPlace::Whole))
    }
}

/// The centre a contour is mirrored, turned and scaled about: the centre of its area, or the middle of its box for an
/// open one.
fn centre_of(contour: &Contour<()>) -> Option<Point2> {
    contour.centroid().or_else(|| contour.bounds().centre())
}

/// A contour taken through `map`.
fn mapped(contour: &Contour<()>, map: Map2) -> Contour<()> {
    contour.transformed(map)
}

/// What a request makes and changes: new contours and contours rewritten.
struct Outcome {
    /// Contours laid new.
    made: Vec<Contour<()>>,
    /// Contours rewritten in place.
    rewritten: Vec<Rewritten>,
    /// Contours deleted.
    deleted: Vec<Id<FreeContourRec>>,
}

/// A contour written again under its id.
struct Rewritten {
    /// The contour.
    id: Id<FreeContourRec>,
    /// Its curves now.
    contour: Contour<()>,
}

impl Outcome {
    /// New contours only.
    fn made(made: Vec<Contour<()>>) -> Outcome {
        Outcome { made, rewritten: Vec::new(), deleted: Vec::new() }
    }

    /// One contour rewritten.
    fn rewritten(id: Id<FreeContourRec>, contour: Contour<()>) -> Outcome {
        Outcome { made: Vec::new(), rewritten: vec![Rewritten { id, contour }], deleted: Vec::new() }
    }
}

/// THE WORK of a request on the free contours, read off the document: the check and the write both run it, so the
/// field and Apply refuse alike.
fn worked(view: DocView<'_>, op: &FreeContourOp) -> Result<Outcome, Refusal> {
    match op {
        FreeContourOp::Offset(offset) => offset_worked(view, offset),
        FreeContourOp::Mirror(mirror) => mirror_worked(view, mirror),
        FreeContourOp::Row(row) => row_worked(view, row),
        FreeContourOp::Combine(combine) => combine_worked(view, combine),
        FreeContourOp::Move(shift) => move_worked(view, shift),
        FreeContourOp::Turn(turn) => turn_worked(view, turn),
        FreeContourOp::Scale(scale) => scale_worked(view, scale),
        FreeContourOp::Delete(delete) => delete_worked(view, delete),
    }
}

/// The copies of a closed contour offset, kept on the side its way names.
fn offset_worked(view: DocView<'_>, offset: &crate::FreeOffset) -> Result<Outcome, Refusal> {
    let contour = closed_of(view, offset.contour)?;
    if !(offset.distance.mm.is_finite() && offset.distance.mm > 0.0) {
        return Err(no_size());
    }
    let base = contour.signed_area().abs();
    let mut made = Vec::new();
    for side in [OffsetSide::Left, OffsetSide::Right] {
        let copies = contour.offset(Offset { distance: offset.distance, side }).unwrap_or_default();
        made.extend(copies.into_iter().filter(|copy| {
            let area = copy.signed_area().abs();
            match offset.way {
                OffsetWay::Outwards => area > base,
                OffsetWay::Inwards => area < base,
            }
        }));
    }
    nothing_made(Outcome::made(made))
}

/// A copy mirrored across the upright or level line through the contour's centre.
fn mirror_worked(view: DocView<'_>, mirror: &crate::FreeMirror) -> Result<Outcome, Refusal> {
    let contour = source_of(view, mirror.contour)?;
    let centre = centre_of(&contour).ok_or_else(no_size)?;
    let way = match mirror.across {
        MirrorAcross::Upright => Vec2 { x: 0.0, y: 1.0 },
        MirrorAcross::Level => Vec2 { x: 1.0, y: 0.0 },
    };
    let line = Segment2 { from: centre, to: centre + way };
    let map = Map2::mirror(line).ok_or_else(no_size)?;
    Ok(Outcome::made(vec![mapped(&contour, map)]))
}

/// The copies of a row, each one step further.
fn row_worked(view: DocView<'_>, row: &crate::FreeRow) -> Result<Outcome, Refusal> {
    let contour = source_of(view, row.contour)?;
    let fits = row.count >= 2 && row.count <= Limits::MAX_PATTERN_INSTANCES;
    let steps = row.step.x.is_finite() && row.step.y.is_finite() && row.step.length() > 0.0;
    if !fits || !steps {
        return Err(no_size());
    }
    let made = (1..row.count).map(|k| mapped(&contour, Map2::shift(row.step * f64::from(k)))).collect();
    Ok(Outcome::made(made))
}

/// The union, the cut or the common part of two closed contours.
fn combine_worked(view: DocView<'_>, combine: &crate::FreeCombine) -> Result<Outcome, Refusal> {
    let first = closed_of(view, combine.first)?;
    let second = closed_of(view, combine.second)?;
    if combine.first == combine.second {
        return Err(said(Phrase::new(key!("free-contour-combine-itself")), RefusalPlace::Whole));
    }
    let how = match combine.how {
        CombineHow::Cut => Op::Subtract,
        CombineHow::Union => Op::Union,
        CombineHow::Intersect => Op::Intersect,
    };
    let made = apply(Operands { first: &[first], second: &[second] }, how);
    nothing_made(Outcome::made(made))
}

/// A contour moved, rewritten in place.
fn move_worked(view: DocView<'_>, shift: &crate::FreeMove) -> Result<Outcome, Refusal> {
    let contour = contour_of(view, shift.contour)?;
    if !(shift.by.x.is_finite() && shift.by.y.is_finite()) {
        return Err(no_size());
    }
    Ok(Outcome::rewritten(shift.contour, mapped(&contour, Map2::shift(shift.by))))
}

/// A contour turned about its centre, rewritten in place.
fn turn_worked(view: DocView<'_>, turn: &crate::FreeTurn) -> Result<Outcome, Refusal> {
    let contour = contour_of(view, turn.contour)?;
    let centre = centre_of(&contour).ok_or_else(no_size)?;
    if !turn.by.to_radians().is_finite() {
        return Err(no_size());
    }
    Ok(Outcome::rewritten(turn.contour, mapped(&contour, Map2::turn(centre, turn.by))))
}

/// A contour scaled about its centre, rewritten in place.
fn scale_worked(view: DocView<'_>, scale: &crate::FreeScale) -> Result<Outcome, Refusal> {
    let contour = contour_of(view, scale.contour)?;
    let centre = centre_of(&contour).ok_or_else(no_size)?;
    if !(scale.factor.is_finite() && scale.factor > 0.0) {
        return Err(no_size());
    }
    let curves: Option<Vec<_>> = contour.edges().iter().map(|edge| edge.curve.scaled(centre, scale.factor)).collect();
    let edges = curves.ok_or_else(no_size)?;
    let scaled =
        Contour::new(edges.into_iter().map(|curve| TaggedEdge { curve, tag: () }).collect()).map_err(|_| no_size())?;
    Ok(Outcome::rewritten(scale.contour, scaled))
}

/// Contours deleted, every one of them still there.
fn delete_worked(view: DocView<'_>, delete: &crate::FreeDelete) -> Result<Outcome, Refusal> {
    if delete.contours.is_empty() {
        return Err(said(Phrase::new(key!("sketch-nothing-chosen")), RefusalPlace::Whole));
    }
    if delete.contours.iter().any(|id| view.free_contour(*id).is_none()) {
        return Err(gone());
    }
    Ok(Outcome { made: Vec::new(), rewritten: Vec::new(), deleted: delete.contours.clone() })
}
/// An outcome that makes no contour, refused with the count of what came out (none).
fn nothing_made(outcome: Outcome) -> Result<Outcome, Refusal> {
    if outcome.made.is_empty() {
        Err(said(Phrase::new(key!("cp-bool-result")).with("n", Arg::Count(0)), RefusalPlace::Whole))
    } else {
        Ok(outcome)
    }
}

/// THE CHECK of a request on the free contours.
pub(crate) fn refusal(view: DocView<'_>, op: &FreeContourOp) -> Option<Refusal> {
    worked(view, op).err()
}

/// The curves of a contour, as a record keeps them.
fn curves_of(contour: &Contour<()>) -> Vec<qymcad_curve2::Curve> {
    contour.edges().iter().map(|edge| edge.curve.clone()).collect()
}

/// Writes a request on the free contours.
///
/// # Errors
///
/// The refusal of its check; an id taken (a fault of the allocator).
pub(crate) fn apply_free(op: &FreeContourOp, edit: &mut Edit<'_>) -> Result<Applied, Refusal> {
    let outcome = worked(edit.view().as_view(), op)?;
    let mut applied = Applied::in_place();
    for contour in &outcome.made {
        let id = edit.new_id();
        edit.free_contours().insert(FreeContourRec { id, edges: curves_of(contour) })?;
        applied.made.push(AnyId::FreeContour(id));
    }
    for rewritten in outcome.rewritten {
        if let Some(record) = edit.free_contours().get_mut(rewritten.id) {
            record.edges = curves_of(&rewritten.contour);
        }
    }
    for id in outcome.deleted {
        let _gone = edit.free_contours().remove(id);
        applied.removed.push(AnyId::FreeContour(id));
    }
    Ok(applied)
}
