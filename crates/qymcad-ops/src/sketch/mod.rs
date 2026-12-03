//! The behaviour of the requests of the Sketch workbench ([`SketchOp`]), the translator from a sketch record to the
//! solver's problem, and the sketch side of the settle.
//!
//! - `impl Operation for SketchOp`: a step name per variant ([`names`]); [`OpEffect::Topology`] for every variant that
//!   adds or removes points, curves, constraints, figures, patterns, texts, notes, projections or sketches;
//!   [`OpIntent::Solves`] for every variant that changes geometry held by constraints; THE check of each variant
//!   ([`check`]).
//! - [`apply_sketch`]: every variant, written through a working copy of the sketch ([`work`]) taken out of the edit and
//!   put back; deletes through the one delete policy ([`crate::remove`]).
//! - [`materialise_counts`]: the sides of polygons and the copies of patterns laid from their evaluated counts
//!   ([`counts`]).
//! - [`solve_touched`]: the solve of every sketch the edit changed ([`solve`], through the translator
//!   [`translate::sketch_problem`]), its projected curves first written where the rebuild laid them again
//!   ([`relaid`]), the driven copies laid after it ([`follow`]) and the contours found again with their ids kept
//!   ([`contours`]), from the projected curves as the rebuild laid them.

mod along_path;
mod apart;
mod badges;
mod carry;
mod check;
mod constrain;
mod contours;
mod copy;
mod corner;
mod counts;
mod crossing;
mod cut;
mod draw;
mod edge_dim;
mod follow;
pub(crate) use copy::rows_let_go;
pub(crate) use follow::led_size;
mod frames;
mod geometry;
mod ghost;
mod glyphs;
pub use glyphs::{text_lines, text_place};
mod held;
mod index;
mod items;
mod laid;
mod lay;
mod limit;
mod merge;
mod names;
mod offset;
mod offset_hold;
mod outward;
mod pairs;
mod prep;
mod project;
mod rect;
mod refusals;
mod relaid;
mod seat;
mod shapes;
mod sizes;
mod solve;
mod standings;
mod ties;
mod touch;
mod translate;
mod work;

use qymcad_doc::{DocView, Edit, OpName, Refusal};

use crate::operation::refused_first;
use crate::{Applied, ApplyCtx, CheckCtx, Cost, OpEffect, OpIntent, Operation, SketchOp};

pub use apart::{ApartSide, SketchApart, curve_distance_places, least_distance};
pub use badges::{TieKind, TieMark, draw_ties};
pub(crate) use contours::ContourPass;
pub use contours::after_frames;
pub use corner::curves_ending_at;
pub(crate) use counts::materialise_counts;
pub use cut::{step_cuts, trail_crosses};
pub use frames::{DragHold, FrameCtx};
pub use geometry::{EndIds, LineFrom, ends_of, farther_end};
pub use ghost::{
    MarkKind, SheetLine, SheetMark, break_marks, corner_lines, extend_lines, extend_marks, offset_lines, offset_side,
    shape_lines, trim_lines,
};
pub(crate) use items::delete_items;
pub use items::{carried_with, carries, follows_body};
pub use laid::reference_point;
pub use limit::{CornerLimit, corner_limit};
pub use merge::stitched_points;
pub use names::deleted_said;
pub use pairs::{CornerPair, CornerPairs, corner_pairs};
pub(crate) use seat::{drop_refs, left_unread};
pub(crate) use sizes::{size_key, size_keys};
pub use solve::{CopyRead, SolvedMarks, solved_copy};
pub(crate) use solve::{KeptSettles, Pace, Settling, solve_touched, values_reached};
pub use solve::{RepeatedPins, repeated_pins};
pub use standings::{
    AsReference, ConstraintStanding, ConstraintStandings, FreedomAnswer, SketchFreedom, SketchStandings, StandingOf,
    as_reference, sketch_freedom, sketch_standings,
};
pub use touch::{Tangency, TouchPair, tangency};
pub(crate) use translate::KeptProblem;
pub use translate::{dimension_measure, held_points, sketch_problem};

/// Why the check of a drawing refuses `shape` drawn in `sketch`, by the same check its request runs; `None` when it
/// would be laid. What a drawing tool asks at the click that completes a shape, so a circle or an arc the clicks give
/// no size is refused at that click in the words of its way of drawing, as the released tools refused it there.
#[must_use]
pub fn shape_refusal(
    view: DocView<'_>,
    sketch: qymcad_doc::Id<qymcad_doc::SketchRec>,
    shape: &crate::Shape,
) -> Option<Refusal> {
    let draw = crate::DrawShape {
        sketch,
        shape: shape.clone(),
        usage: qymcad_doc::EntityUse::Geometry,
        ties: crate::Ties::None,
    };
    check::over(view, |at| check::drawing(at, &draw).err())
}

/// Whether the sketch holds already what the constraint `add` ties: its row adds nothing to the rank of the rows of the
/// sketch at the solution, as the check of the constraint judges it. What the constraint tool asks before Apply: a
/// constraint held already is not laid again, and the tool says so in words of information.
/// A constraint the check refuses for anything else is not held: its own refusal says why.
pub fn tie_held(view: DocView<'_>, add: &crate::AddConstraint, probe: &dyn crate::TrialProbe) -> bool {
    matches!(check::over(view, |at| check::tie_holding(at, add, probe)), Ok(solve::Independence::Redundant))
}

/// The mode a new dimension `add` would be laid in, judged by the check its write runs: as asked, or as a reference
/// where a driving one adds nothing to the rank of the rows of the sketch at the solution and asks to be laid as one
/// ([`crate::HeldSize::Reference`]). What a dimension tool says before Apply, so the note "laid as a reference" stands
/// on its plate for a size the other constraints hold, not only for a repeat of one. The rank is asked of `probe`'s
/// solve: a solve not answered (its threads busy) answers the mode asked.
///
/// # Errors
///
/// The refusal of the check of the dimension.
pub fn dimension_laid_as(
    view: DocView<'_>,
    add: &crate::AddDimension,
    probe: &dyn crate::TrialProbe,
) -> Result<qymcad_doc::DimMode, Refusal> {
    check::over(view, |at| check::laid_mode(at, add, probe))
}

/// What a new dimension `add` would stand as against its sketch, judged by the check its write runs: a reference, a
/// driving one, or a driving one that argues with the others - laid, the sketch showing the conflict, as the released
/// dimension tool laid it saying so (`sk-length-conflict`, `sk-dim-conflict`, `sk-angle-conflict`). The rank is asked
/// of `probe`'s solve: a solve not answered (its threads busy) answers a driving one.
///
/// # Errors
///
/// The refusal of the check of the dimension.
pub fn dimension_standing(
    view: DocView<'_>,
    add: &crate::AddDimension,
    probe: &dyn crate::TrialProbe,
) -> Result<crate::DimStanding, Refusal> {
    check::over(view, |at| check::standing(at, add, probe))
}

/// The misfit a new driving dimension `add` leaves in its sketch at its value: the root of the sum of the squares of
/// the residuals of the rows, solved by `probe` with it laid - the number said when a value past what the sketch
/// reaches is rolled back to what it measures (`sk-dim-incompatible`). `None` where the check of the dimension would
/// refuse it, or no solve answered.
#[must_use]
pub fn dimension_misfit(view: DocView<'_>, add: &crate::AddDimension, probe: &dyn crate::TrialProbe) -> Option<f64> {
    check::over(view, |at| check::misfit(at, add, probe))
}

/// The mode a new dimension on a body edge `on` would be laid in, judged by the run its write makes on a scratch copy
/// (the edge projected, the dimension checked against the sketch with the curve in it): a reference where the body
/// holds what a driving one measures (the size of the curve, the distance between two edges that both follow their
/// body) and it asks to be laid as one ([`crate::DimensionOnEdge::if_held`]). What the dimension tool says before
/// Apply for an edge picked, as [`dimension_laid_as`] for the sketch's own geometry: the edge's curve is not in the
/// document before the request runs, so the judgement needs the projection the write makes.
///
/// # Errors
///
/// The refusal of the request.
pub fn edge_dimension_laid_as(ctx: &CheckCtx<'_>, on: &crate::DimensionOnEdge) -> Result<qymcad_doc::DimMode, Refusal> {
    edge_dim::laid_mode(ctx, on)
}

/// The curve `entity` of `sketch` as a constraint refers to it whole: what a step of a batch puts a curve an earlier
/// step made in by, and a tie between two curves of a sketch in work names them by. `None` when the curve is gone.
pub(crate) fn curve_ref_of(
    sketch: &qymcad_doc::SketchRec,
    entity: qymcad_doc::Id<qymcad_doc::EntityRec>,
) -> Option<qymcad_doc::CurveRef> {
    let laid = sketch.entities.get(entity)?;
    Some(geometry::curve_ref(&laid.kind, entity))
}

/// Whether `request` is a constraint asked to be left out where the sketch holds it already
/// ([`crate::HeldTie::LeftOut`]): what a batch counts to refuse a step whose every constraint was left out.
pub(crate) fn may_be_left_out(request: &crate::OpRequest) -> bool {
    matches!(
        request,
        crate::OpRequest::Sketch(SketchOp::Constrain(crate::AddConstraint { if_held: crate::HeldTie::LeftOut, .. }))
    )
}

/// The refusal of a step whose every constraint the sketch holds already: it would lay nothing, so it is refused as
/// one such constraint asked alone is.
pub(crate) fn all_held() -> Refusal {
    refusals::redundant()
}

impl Operation for SketchOp {
    fn name(&self, view: &DocView<'_>) -> OpName {
        OpName::new(names::step(self, *view))
    }

    fn effect(&self) -> OpEffect {
        match self {
            SketchOp::Create(_)
            | SketchOp::DeleteSketch(_)
            | SketchOp::Draw(_)
            | SketchOp::Constrain(_)
            | SketchOp::Dimension(_)
            | SketchOp::DimensionOnEdge(_)
            | SketchOp::DeleteItems(_)
            | SketchOp::Trim(_)
            | SketchOp::Extend(_)
            | SketchOp::Break(_)
            | SketchOp::CutAtCrossing(_)
            | SketchOp::PowerTrim(_)
            | SketchOp::Corner(_)
            | SketchOp::Offset(_)
            | SketchOp::Mirror(_)
            | SketchOp::Transform(_)
            | SketchOp::Pattern(_)
            | SketchOp::DeletePattern(_)
            | SketchOp::Project(_)
            | SketchOp::ReleaseProjection(_)
            | SketchOp::RemoveProjection(_)
            | SketchOp::LayProjections(_)
            | SketchOp::SetFigure(_)
            | SketchOp::SetCornerSize(_)
            | SketchOp::ReferencePoint(_)
            | SketchOp::Stitch(_)
            | SketchOp::MoveToComponent(_) => OpEffect::Topology,
            SketchOp::DragPoints(_) | SketchOp::PlacePoints(_) | SketchOp::SetNodeTangent(_) => OpEffect::Values,
            SketchOp::ReplaceSeat(_)
            | SketchOp::SetOrigin(_)
            | SketchOp::Rename(_)
            | SketchOp::SetDriven(_)
            | SketchOp::MoveLabel(_)
            | SketchOp::SetConstruction(_)
            | SketchOp::SetText(_)
            | SketchOp::SetNote(_)
            | SketchOp::SwitchDimension(_)
            | SketchOp::MoveNote(_)
            | SketchOp::AcceptFoundByPlace(_) => OpEffect::Structure,
        }
    }

    fn cost(&self) -> Cost {
        match self {
            // A name, a label or a note reaches no profile.
            SketchOp::Rename(_) | SketchOp::MoveLabel(_) | SketchOp::SetNote(_) | SketchOp::MoveNote(_) => Cost::Light,
            SketchOp::Create(_)
            | SketchOp::ReplaceSeat(_)
            | SketchOp::SetOrigin(_)
            | SketchOp::DeleteSketch(_)
            | SketchOp::Draw(_)
            | SketchOp::Constrain(_)
            | SketchOp::Dimension(_)
            | SketchOp::DimensionOnEdge(_)
            | SketchOp::SetDriven(_)
            | SketchOp::SetConstruction(_)
            | SketchOp::DeleteItems(_)
            | SketchOp::Trim(_)
            | SketchOp::Extend(_)
            | SketchOp::Break(_)
            | SketchOp::CutAtCrossing(_)
            | SketchOp::PowerTrim(_)
            | SketchOp::Corner(_)
            | SketchOp::SetCornerSize(_)
            | SketchOp::Offset(_)
            | SketchOp::Mirror(_)
            | SketchOp::Transform(_)
            | SketchOp::Pattern(_)
            | SketchOp::DeletePattern(_)
            | SketchOp::Project(_)
            | SketchOp::ReleaseProjection(_)
            | SketchOp::RemoveProjection(_)
            | SketchOp::LayProjections(_)
            | SketchOp::DragPoints(_)
            | SketchOp::PlacePoints(_)
            | SketchOp::SetText(_)
            | SketchOp::SetFigure(_)
            | SketchOp::ReferencePoint(_)
            | SketchOp::SwitchDimension(_)
            | SketchOp::SetNodeTangent(_)
            | SketchOp::Stitch(_)
            | SketchOp::MoveToComponent(_)
            | SketchOp::AcceptFoundByPlace(_) => Cost::Heavy,
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            SketchOp::Draw(_)
            | SketchOp::Constrain(_)
            | SketchOp::Dimension(_)
            | SketchOp::DimensionOnEdge(_)
            | SketchOp::SetDriven(_)
            | SketchOp::DeleteItems(_)
            | SketchOp::Trim(_)
            | SketchOp::Extend(_)
            | SketchOp::Break(_)
            | SketchOp::CutAtCrossing(_)
            | SketchOp::PowerTrim(_)
            | SketchOp::Corner(_)
            | SketchOp::SetCornerSize(_)
            | SketchOp::Offset(_)
            | SketchOp::Mirror(_)
            | SketchOp::Transform(_)
            | SketchOp::Pattern(_)
            | SketchOp::DragPoints(_)
            | SketchOp::PlacePoints(_)
            | SketchOp::SetFigure(_)
            | SketchOp::ReferencePoint(_)
            | SketchOp::SwitchDimension(_)
            | SketchOp::SetNodeTangent(_)
            | SketchOp::Stitch(_) => OpIntent::Solves,
            SketchOp::Create(_)
            | SketchOp::ReplaceSeat(_)
            | SketchOp::SetOrigin(_)
            | SketchOp::Rename(_)
            | SketchOp::DeleteSketch(_)
            | SketchOp::MoveLabel(_)
            | SketchOp::SetConstruction(_)
            | SketchOp::DeletePattern(_)
            | SketchOp::Project(_)
            | SketchOp::ReleaseProjection(_)
            | SketchOp::RemoveProjection(_)
            | SketchOp::LayProjections(_)
            | SketchOp::SetText(_)
            | SketchOp::SetNote(_)
            | SketchOp::MoveNote(_)
            | SketchOp::MoveToComponent(_)
            | SketchOp::AcceptFoundByPlace(_) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        check::refusal(self, ctx).or_else(|| match self {
            SketchOp::LayProjections(lay) => project::nothing_to_lay(ctx.view, *lay, ctx.facts),
            SketchOp::DimensionOnEdge(dimension) => edge_dim::refusal(ctx, dimension),
            SketchOp::Create(_)
            | SketchOp::ReplaceSeat(_)
            | SketchOp::SetOrigin(_)
            | SketchOp::Rename(_)
            | SketchOp::DeleteSketch(_)
            | SketchOp::Draw(_)
            | SketchOp::Constrain(_)
            | SketchOp::Dimension(_)
            | SketchOp::SetDriven(_)
            | SketchOp::MoveLabel(_)
            | SketchOp::SetConstruction(_)
            | SketchOp::DeleteItems(_)
            | SketchOp::Trim(_)
            | SketchOp::Extend(_)
            | SketchOp::Break(_)
            | SketchOp::CutAtCrossing(_)
            | SketchOp::PowerTrim(_)
            | SketchOp::Corner(_)
            | SketchOp::SetCornerSize(_)
            | SketchOp::Offset(_)
            | SketchOp::Mirror(_)
            | SketchOp::Transform(_)
            | SketchOp::Pattern(_)
            | SketchOp::DeletePattern(_)
            | SketchOp::Project(_)
            | SketchOp::ReleaseProjection(_)
            | SketchOp::RemoveProjection(_)
            | SketchOp::DragPoints(_)
            | SketchOp::PlacePoints(_)
            | SketchOp::SetText(_)
            | SketchOp::SetNote(_)
            | SketchOp::SetFigure(_)
            | SketchOp::ReferencePoint(_)
            | SketchOp::SwitchDimension(_)
            | SketchOp::MoveNote(_)
            | SketchOp::SetNodeTangent(_)
            | SketchOp::Stitch(_)
            | SketchOp::MoveToComponent(_)
            | SketchOp::AcceptFoundByPlace(_) => None,
        })
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_sketch(self, edit, ctx)
    }
}

/// Writes a sketch request. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// The refusal of a door of the document the write goes through (an id taken, a timeline order broken), or of a fact
/// the check found as well (a shape of no size).
pub(crate) fn apply_sketch(op: &SketchOp, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        SketchOp::Create(new) => seat::create(edit, ctx, new),
        SketchOp::ReplaceSeat(change) => seat::replace_seat(edit, ctx, change),
        SketchOp::SetOrigin(origin) => seat::set_origin(edit, *origin),
        SketchOp::Rename(rename) => seat::rename(edit, rename),
        SketchOp::DeleteSketch(delete) => seat::delete(edit, *delete),
        SketchOp::Draw(draw) => draw::draw(edit, draw, ctx.probe),
        SketchOp::Constrain(add) => {
            let left_out = add.if_held == crate::HeldTie::LeftOut
                && check::over(edit.view().as_view(), |at| check::tie_holding(at, add, ctx.probe))?
                    == solve::Independence::Redundant;
            if left_out { Ok(Applied::in_place()) } else { constrain::constrain(edit, add, ctx.probe) }
        }
        SketchOp::Dimension(add) => {
            let mode = check::over(edit.view().as_view(), |at| check::laid_mode(at, add, ctx.probe))?;
            constrain::dimension(edit, add, mode)
        }
        SketchOp::DimensionOnEdge(dimension) => edge_dim::dimension_on_edge(edit, dimension, ctx),
        SketchOp::SetDriven(change) => constrain::set_driven(edit, *change),
        SketchOp::MoveLabel(label) => constrain::move_label(edit, *label),
        SketchOp::SetConstruction(change) => constrain::set_use(edit, change),
        SketchOp::DeleteItems(delete) => delete_items(edit, delete),
        SketchOp::Trim(trim) => cut::trim(edit, *trim),
        SketchOp::Extend(extend) => cut::extend(edit, *extend),
        SketchOp::Break(at) => cut::break_at(edit, *at),
        SketchOp::CutAtCrossing(at) => cut::cut_at_crossing(edit, *at),
        SketchOp::PowerTrim(path) => cut::power_trim(edit, path),
        SketchOp::Corner(cut) => {
            let size = sizes::corner_size(work::numbers(edit).as_ref(), &cut.tool)?;
            corner::corner(edit, cut, size)
        }
        SketchOp::SetCornerSize(size) => sizes::resize(edit, size),
        SketchOp::Offset(offset) => {
            let distance =
                check::number(work::numbers(edit).as_ref(), &offset.distance).ok_or_else(refusals::no_size)?;
            let laid = offset::laying(offset, distance);
            offset::offset(edit, &laid.op, laid.distance)
        }
        SketchOp::Mirror(mirror) => copy::mirror(edit, mirror),
        SketchOp::Transform(transform) => copy::transform(edit, transform),
        SketchOp::Pattern(pattern) => copy::pattern(edit, pattern),
        SketchOp::DeletePattern(at) => copy::delete_pattern(edit, *at),
        SketchOp::Project(project) => project::project(edit, project, ctx.facts),
        SketchOp::ReleaseProjection(at) => project::release(edit, *at),
        SketchOp::RemoveProjection(at) => project::remove(edit, *at),
        SketchOp::LayProjections(lay) => project::lay_projections(edit, *lay, ctx.facts),
        SketchOp::DragPoints(drag) => items::drag(edit, drag, ctx.probe),
        SketchOp::PlacePoints(place) => items::place(edit, place, ctx.probe),
        SketchOp::SetText(text) => items::set_text(edit, text),
        SketchOp::SetNote(note) => items::set_note(edit, note),
        SketchOp::SetFigure(figure) => items::set_figure(edit, figure),
        SketchOp::AcceptFoundByPlace(found) => seat::accept_found(edit, found),
        SketchOp::ReferencePoint(at) => laid::apply_reference(edit, at),
        SketchOp::SwitchDimension(change) => laid::apply_switch(edit, change),
        SketchOp::MoveNote(note) => laid::apply_move_note(edit, note),
        SketchOp::SetNodeTangent(tangent) => laid::apply_tangent(edit, tangent),
        SketchOp::Stitch(stitch) => laid::apply_stitch(edit, *stitch, ctx.probe),
        SketchOp::MoveToComponent(moved) => laid::apply_move_sketch(edit, *moved),
    }
}
