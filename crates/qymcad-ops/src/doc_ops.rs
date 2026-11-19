//! The changes of the document's own properties ([`DocOp`]): the person's title, author, version mark and comment,
//! the units. None of them can be refused: every value of their types is a valid property.
//! When the document was started is a fact of its making: the one change of it here is its date of birth
//! ([`DocOp::Born`]), what a new document and one started from a template are dated by, so neither carries the template's
//! date. The section an add-on keeps is written here too, as the bytes its own operation made: the add-on checked them,
//! the document keeps them. The free contours are changed here too ([`crate::free`]): they belong to the document as a
//! whole, to no sketch and no part.

use std::sync::Arc;

use qymcad_doc::{DocView, Edit, OpName, Refusal, Units};
use qymcad_phrase::{Arg, Key, Phrase, key};

use crate::operation::refused_first;
use crate::{Applied, ApplyCtx, CheckCtx, Cost, DocOp, MetaChange, OpEffect, OpIntent, Operation};

impl Operation for DocOp {
    fn name(&self, _view: &DocView<'_>) -> OpName {
        let phrase = match self {
            DocOp::SetMeta(_) => Phrase::new(key!("op-set-meta")),
            DocOp::SetUnits(units) => {
                Phrase::new(key!("op-set-units")).with("units", Arg::Phrase(Box::new(Phrase::new(units_key(*units)))))
            }
            DocOp::SetSection(write) => write.step.clone(),
            DocOp::Born(_) => Phrase::new(key!("op-date-created")),
            DocOp::Contour(op) => return crate::free::name(op),
        };
        OpName::new(phrase)
    }

    fn effect(&self) -> OpEffect {
        match self {
            DocOp::SetMeta(_) | DocOp::SetUnits(_) | DocOp::SetSection(_) | DocOp::Born(_) => OpEffect::Structure,
            DocOp::Contour(_) => OpEffect::Topology,
        }
    }

    fn cost(&self) -> Cost {
        match self {
            // A section is the add-on's: nothing the rebuild derives reads it.
            // A free contour reaches no body.
            DocOp::SetMeta(_) | DocOp::SetUnits(_) | DocOp::SetSection(_) | DocOp::Born(_) | DocOp::Contour(_) => {
                Cost::Light
            }
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            DocOp::SetMeta(_) | DocOp::SetUnits(_) | DocOp::SetSection(_) | DocOp::Born(_) | DocOp::Contour(_) => {
                OpIntent::Structure
            }
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        match self {
            DocOp::SetMeta(_) | DocOp::SetUnits(_) | DocOp::SetSection(_) | DocOp::Born(_) => None,
            DocOp::Contour(op) => crate::free::refusal(ctx.view, op),
        }
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_doc(self, edit, ctx)
    }
}

/// Writes a change of the document's properties. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// None for the properties: every value of their types is a valid property. The refusal of a request on the free
/// contours ([`crate::free`]).
pub(crate) fn apply_doc(op: &DocOp, edit: &mut Edit<'_>, _ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        DocOp::SetMeta(change) => {
            let MetaChange { title, author, version, comment } = change;
            let meta = edit.meta();
            meta.title.clone_from(title);
            meta.author.clone_from(author);
            meta.version.clone_from(version);
            meta.comment.clone_from(comment);
        }
        DocOp::SetUnits(units) => edit.settings().set_units(*units),
        DocOp::SetSection(write) => edit.sections().put(write.code.clone(), Arc::clone(&write.bytes)),
        DocOp::Born(at) => edit.meta().created = Some(*at),
        DocOp::Contour(op) => return crate::free::apply_free(op, edit),
    }
    Ok(Applied::in_place())
}

/// The catalogue key that names a unit.
fn units_key(units: Units) -> Key {
    match units {
        Units::Millimetre => key!("units-millimetre"),
        Units::Inch => key!("units-inch"),
    }
}
