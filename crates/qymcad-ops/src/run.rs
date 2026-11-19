//! The body of every run of the edit door: the check of the request against the draft, then the write of its family.
//!
//! The session hands [`run`] to [`qymcad_doc::History::run`] with [`crate::OpsSettle`]; one call is one undo step, or
//! a refusal and no change. The dispatch names every family and has no catch-all arm, so a family added to
//! [`OpRequest`] without its write does not compile.

use qymcad_doc::{DocView, Edit, OpName, Refusal};

use crate::assembly::apply_assembly;
use crate::batch::apply_batch;
use crate::doc_ops::apply_doc;
use crate::feature::apply_feature;
use crate::land::apply_land;
use crate::named::apply_named;
use crate::paste::apply_paste;
use crate::sketch::apply_sketch;
use crate::timeline_ops::apply_timeline;
use crate::value_ops::apply_value;
use crate::{Applied, ApplyCtx, CheckCtx, Cost, OpEffect, OpIntent, OpRequest, Operation};

/// Runs `request` inside an open edit: asks its check of the draft, then writes it through `edit`.
///
/// # Errors
///
/// The refusal of the check, or of a door of the document the write goes through. The history drops the draft then.
pub fn run(request: &OpRequest, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    if let Some(refusal) = request.refusal(&ctx.check_on(edit.view().as_view())) {
        return Err(refusal);
    }
    // a part taken away changes no colour of another
    let turns = qymcad_doc::part_turns(edit.view().as_view());
    let applied = write(request, edit, ctx)?;
    qymcad_doc::keep_colours_past_a_deletion(edit, turns);
    Ok(applied)
}

/// The write of `request`'s family, the check having run: what [`run`] does after the check, and what a request with
/// names writes before its names.
///
/// # Errors
///
/// The refusal of a door of the document the write goes through.
pub(crate) fn write(request: &OpRequest, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match request {
        OpRequest::Doc(op) => apply_doc(op, edit, ctx),
        OpRequest::Value(op) => apply_value(op, edit, ctx),
        OpRequest::Sketch(op) => apply_sketch(op, edit, ctx),
        OpRequest::Feature(op) => apply_feature(op, edit, ctx),
        OpRequest::Timeline(op) => apply_timeline(op, edit, ctx),
        OpRequest::Assembly(op) => apply_assembly(op, edit, ctx),
        OpRequest::Land(op) => apply_land(op, edit, ctx),
        OpRequest::Paste(op) => apply_paste(op, edit, ctx),
        OpRequest::Named(named) => apply_named(named, edit, ctx),
        OpRequest::Batch(batch) => apply_batch(batch, edit, ctx),
    }
}

/// The request as one operation: every answer is its family's.
impl Operation for OpRequest {
    fn name(&self, view: &DocView<'_>) -> OpName {
        family(self).name(view)
    }

    fn effect(&self) -> OpEffect {
        family(self).effect()
    }

    fn cost(&self) -> Cost {
        family(self).cost()
    }

    fn intent(&self) -> OpIntent {
        family(self).intent()
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        family(self).refusal(ctx)
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        run(self, edit, ctx)
    }
}

/// The family operation a request holds.
fn family(request: &OpRequest) -> &dyn Operation {
    match request {
        OpRequest::Doc(op) => op,
        OpRequest::Value(op) => op,
        OpRequest::Sketch(op) => op,
        OpRequest::Feature(op) => op,
        OpRequest::Timeline(op) => op,
        OpRequest::Assembly(op) => op,
        OpRequest::Land(op) => op,
        OpRequest::Paste(op) => op,
        OpRequest::Named(named) => named,
        OpRequest::Batch(batch) => batch,
    }
}
