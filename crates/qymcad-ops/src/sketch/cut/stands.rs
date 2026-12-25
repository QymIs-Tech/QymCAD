//! WHAT A CUT LEAVES TRUE. A piece lies where the curve ran, so a cut moves nothing; the solve after it moves whatever
//! a tie untrue where the drawing stands can be met by. The one job owned here: every tie the cut made untrue goes to
//! the piece it is true of, or is let go, and a tie the cut itself laid, or a hold on a straight it gave other points,
//! stays only where it holds something the rest does not. Reported behaviour: the corner of a rectangle trimmed away at
//! a circle gave the level of one side to the end of the other, 10 mm above it, and the rectangle was pulled aslant; a
//! closed spline trimmed twice kept what stood on its second piece tied to the first, and every cut after bent it more.

use std::collections::BTreeSet;

use qymcad_doc::{
    AnyId, ConstraintKind, ConstraintRec, CurveRef, DimMode, Edit, EntityKind, EntityRec, Id, LinePoints, Refusal,
    SketchPointRec, SketchRec, StoreEdit,
};
use qymcad_math::tol;

use super::super::carry::{LineMove, each_line_mut, each_point_held};
use super::super::solve::{Independence, Rowed, Solver, judge_in_order, problem_by};
use super::super::translate::{dimension_measure, solver_row, tie_off};
use super::super::work::{Work, numbers};
use crate::remove::{deletion, remove_all};
use crate::{Applied, Cascade, TrialProbe};

/// A curve cut: the sketch before the cut, and the pieces it left, the one that keeps the curve's id first.
#[derive(Clone, Copy)]
pub(super) struct Cut<'c> {
    pub(super) was: &'c SketchRec,
    pub(super) pieces: &'c [Id<EntityRec>],
}

/// A constraint and what it says from now on.
struct Given {
    tie: Id<ConstraintRec>,
    kind: ConstraintKind,
}

/// Gives every constraint `cut` made untrue to the piece it is true of; answers those true of none, for the delete
/// policy once the sketch is put back. A reference dimension true of none holds nothing: it stays where it is and shows
/// what is measured there now.
pub(super) fn settle_on_pieces(work: &mut Work<'_, '_>, cut: Cut<'_>) -> Vec<AnyId> {
    let Some(curve) = cut.pieces.first().and_then(|id| cut.was.entities.get(*id)) else { return Vec::new() };
    let points: BTreeSet<Id<SketchPointRec>> = curve.kind.points().into_iter().collect();
    let mut gone = Vec::new();
    let mut given = Vec::new();
    for tie in work.sketch.constraints.iter() {
        let Some(before) = cut.was.constraints.get(tie.id) else { continue };
        let mut touched = false;
        each_point_held(cut.was, &before.kind, &mut |point| touched |= points.contains(&point));
        if !touched || !untrue(&work.sketch, tie, cut.was) {
            continue;
        }
        let on_a_piece = kinds_on_pieces(&work.sketch, cut, &before.kind)
            .into_iter()
            .find(|kind| !untrue(&work.sketch, &ConstraintRec { kind: kind.clone(), ..tie.clone() }, cut.was));
        match on_a_piece {
            Some(kind) => given.push(Given { tie: tie.id, kind }),
            None if tie.dimension.as_ref().is_some_and(|dimension| dimension.mode == DimMode::Driven) => {}
            None => gone.push(AnyId::Constraint(tie.id)),
        }
    }
    let mut constraints = StoreEdit::over(&mut work.sketch.constraints);
    for Given { tie, kind } in given {
        if let Some(constraint) = constraints.get_mut(tie) {
            constraint.kind = kind;
        }
    }
    gone
}

/// Whether `tie` held in `was` and does not hold where `now` stands: a tie by how far it stands off, a dimension by
/// what it measures.
fn untrue(now: &SketchRec, tie: &ConstraintRec, was: &SketchRec) -> bool {
    let Some(before) = was.constraints.get(tie.id) else { return false };
    if tie.dimension.is_some() {
        let turns = matches!(tie.kind, ConstraintKind::Angle { .. } | ConstraintKind::AngleLines { .. });
        let within = if turns { tol::TANGENT.to_degrees() } else { tol::WELD.mm };
        let measures = dimension_measure(was, &[], &before.kind).zip(dimension_measure(now, &[], &tie.kind));
        return measures.is_some_and(|(then, now)| (then - now).abs() > within);
    }
    let within = |off: f64| off <= tol::WELD.mm;
    tie_off(was, &before.kind).is_none_or(within) && !tie_off(now, &tie.kind).is_none_or(within)
}

/// What `kind` says of each piece of the curve it named before the cut: of each piece of the spline cut, and of each
/// line lying on a line it names by ends no line runs between any more.
fn kinds_on_pieces(sketch: &SketchRec, cut: Cut<'_>, kind: &ConstraintKind) -> Vec<ConstraintKind> {
    let mut found = Vec::new();
    for piece in cut.pieces {
        let mut on_piece = kind.clone();
        let mut named = false;
        on_piece.each_curve_mut(&mut |curve| {
            if let CurveRef::Spline { curve } = curve
                && cut.pieces.first() == Some(curve)
            {
                *curve = *piece;
                named = true;
            }
        });
        if named {
            found.push(on_piece);
        }
    }
    let lines: Vec<LinePoints> = sketch
        .entities
        .iter()
        .filter_map(|entity| if let EntityKind::Line(line) = entity.kind { Some(line) } else { None })
        .collect();
    for from in lines_named(kind) {
        for to in lines.iter().filter_map(|line| piece_of(sketch, LineMove { from, to: *line })) {
            let mut on_piece = kind.clone();
            if (LineMove { from, to }).rename(&mut on_piece) {
                found.push(on_piece);
            }
        }
    }
    found
}

/// The lines `kind` names as a direction or a straight.
fn lines_named(kind: &ConstraintKind) -> Vec<LinePoints> {
    if let ConstraintKind::Horizontal { first, second } | ConstraintKind::Vertical { first, second } = kind {
        return vec![LinePoints { start: *first, end: *second }];
    }
    let mut lines = Vec::new();
    each_line_mut(&mut kind.clone(), &mut |line| lines.push(*line));
    lines
}

/// The line `to` run the way the line `from` runs, where it is a shorter piece of it; `None` for a line off it.
fn piece_of(sketch: &SketchRec, LineMove { from: whole, to: line }: LineMove) -> Option<LinePoints> {
    let (from, to) = (sketch.point_at(whole.start)?, sketch.point_at(whole.end)?);
    let (start, end) = (sketch.point_at(line.start)?, sketch.point_at(line.end)?);
    let run = qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 { from, to });
    let on = |at: qymcad_math::Point2| run.nearest(at).point.distance(at) <= tol::WELD.mm;
    let shorter = start.distance(end) < from.distance(to) - tol::WELD.mm;
    if !(on(start) && on(end) && shorter) {
        return None;
    }
    let along = (end - start).dot(to - from) > 0.0;
    Some(if along { line } else { LinePoints { start: line.end, end: line.start } })
}

/// LETS GO OF THE TIES THE CUTS LAID, AND OF THE HOLDS THEY GAVE OTHER POINTS ([`given_others`]), that hold nothing the
/// sketch does not hold without them, judged by `probe` where the drawing stands, the first laid kept before the later
/// ones. A tie the probe cannot judge now stays, and so does one that stood before the cut and contradicts the rest:
/// the person sees it. Reported behaviour: a side parted in two had its far piece cut back to an end already on the
/// near one, and two ties said the same three points stand on one straight.
pub(super) fn keep_what_holds(
    edit: &mut Edit<'_>,
    sketch: Id<SketchRec>,
    applied: &mut Applied,
    probe: &dyn TrialProbe,
) -> Result<(), Refusal> {
    let laid: Vec<ConstraintRec> = {
        let view = edit.view();
        let Some(held) = view.sketch(sketch) else { return Ok(()) };
        let base = edit.base().view();
        let mut laid = base.sketch(sketch).map(|was| given_others(Recut { was, now: held })).unwrap_or_default();
        let made = |tie: &&ConstraintRec| applied.made.contains(&AnyId::Constraint(tie.id));
        laid.extend(held.constraints.iter().filter(made).cloned());
        laid
    };
    if laid.is_empty() {
        return Ok(());
    }
    let evaluation = numbers(edit);
    let Some(mut without) = edit.view().sketch(sketch).cloned() else { return Ok(()) };
    let row_of = |tie: &ConstraintRec| Some(Rowed { of: tie.id, row: solver_row(&without, &tie.kind, None)? });
    let rowed: Vec<Rowed<Id<ConstraintRec>>> = laid.iter().filter_map(row_of).collect();
    // a tie of no row (a point fixed in place) stays in the sketch the others are judged against
    for Rowed { of, .. } in &rowed {
        let _out = StoreEdit::over(&mut without.constraints).remove(*of);
    }
    let solver = Solver::Probe(probe);
    let mut roots = Vec::new();
    judge_in_order(problem_by(&without, &evaluation, solver), rowed, solver, &mut |tie, found| {
        let tie_id = AnyId::Constraint(tie);
        Ok(match found {
            Independence::Holds | Independence::Unjudged => Some(tie),
            Independence::Conflicts if !applied.made.contains(&tie_id) => None,
            Independence::Redundant | Independence::Conflicts => {
                roots.push(tie_id);
                None
            }
        })
    })?;
    let doomed = deletion(edit.view().as_view(), &roots, Cascade::Alone);
    remove_all(edit, &doomed)?;
    applied.removed.extend(doomed.iter().filter(|gone| !applied.made.contains(gone)));
    applied.made.retain(|made| !doomed.contains(made));
    Ok(())
}

/// A sketch before its cuts and after them.
#[derive(Clone, Copy)]
struct Recut<'c> {
    was: &'c SketchRec,
    now: &'c SketchRec,
}

/// The holds of a point on a straight that stood before the cuts and name other points after them, but the dimensions
/// and the ties of a figure, which goes with a tie of its own. Two such holds come to say one thing of the same three
/// points where the end of a straight moves; a relation of two lines is the person's and is not asked: judging those of
/// an array of 200 rectangles posed its points nine times over for one trim.
fn given_others(Recut { was, now }: Recut<'_>) -> Vec<ConstraintRec> {
    let own: BTreeSet<Id<ConstraintRec>> = now.figures.iter().flat_map(|f| f.own.iter().copied()).collect();
    let renamed = |tie: &&ConstraintRec| {
        matches!(tie.kind, ConstraintKind::PointOnLine { .. })
            && tie.dimension.is_none()
            && !own.contains(&tie.id)
            && was.constraints.get(tie.id).is_some_and(|before| before.kind != tie.kind)
    };
    now.constraints.iter().filter(renamed).cloned().collect()
}
