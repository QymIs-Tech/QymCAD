//! The behaviour of the landing requests ([`LandOp`]): what a file read by the formats becomes in the document.
//!
//! Every landing is one step of the edit door: the file is embedded ([`qymcad_doc::SourceRec`]) by the run that lands
//! it and by nothing before, so a landing that is refused or cancelled leaves no file behind. Reported behaviour: a
//! drawing import embedded its file when the command was taken, and the file stayed in the document after Esc.
//!
//! - Import: the tree of an exact file or the pieces of a mesh file, each solid or piece a part with its import node
//!   ([`qymcad_doc::ImportFeature`], [`qymcad_doc::MeshPieceFeature`]), each group of the file a subassembly, every
//!   one where the file places it, in the colours the file gave (`import`); a repeat of a product a part repeating
//!   the first ([`qymcad_doc::InstanceFeature`]); every name told apart from the names already here (`names`).
//! - Drawing: the curves of a drawing as a sketch on its seat, made by the sketch family's own create, the ends of the
//!   curves welded into shared points (`drawing`).
//! - Rescale: the factor of every import node reading the file, through the value door (`import`).
//! - Remove source: the file by the one delete policy (`crate::remove`): what reads it stays, red with the cause.
//! - Graft: a part of a library put in through [`qymcad_doc::graft()`] as from another document.

use qymcad_doc::{
    AnyId, ComponentKind, ComponentRec, DocView, Edit, Id, OpName, Origin, Refusal, SourceRec, StructureRefusal, graft,
};
use qymcad_phrase::{Arg, Phrase, key};

use crate::operation::refused_first;
use crate::remove::{deletion, remove_all};
use crate::{
    Applied, ApplyCtx, Cascade, CheckCtx, Cost, GraftPart, LandDrawing, LandImport, LandOp, OpEffect, OpIntent,
    Operation, RescaleImport,
};

mod drawing;
mod import;

pub(crate) use drawing::drawn_ahead;

impl Operation for LandOp {
    fn name(&self, view: &DocView<'_>) -> OpName {
        let phrase = match self {
            LandOp::Import(LandImport { source, .. }) => {
                Phrase::new(key!("op-land-import")).with("file", Arg::Text(source.file_name.clone()))
            }
            LandOp::Drawing(LandDrawing { source, .. }) => {
                Phrase::new(key!("op-land-drawing")).with("file", Arg::Text(source.file_name.clone()))
            }
            LandOp::Rescale(RescaleImport { source, .. }) => Phrase::new(key!("op-rescale-import"))
                .with("file", qymcad_doc::display_name_arg(view, AnyId::Source(*source))),
            LandOp::RemoveSource(source) => Phrase::new(key!("op-remove-source"))
                .with("file", qymcad_doc::display_name_arg(view, AnyId::Source(*source))),
            LandOp::Graft(_) => Phrase::new(key!("op-graft-part")),
        };
        OpName::new(phrase)
    }

    fn effect(&self) -> OpEffect {
        match self {
            LandOp::Import(_) | LandOp::Drawing(_) | LandOp::RemoveSource(_) | LandOp::Graft(_) => OpEffect::Topology,
            LandOp::Rescale(_) => OpEffect::Values,
        }
    }

    fn cost(&self) -> Cost {
        match self {
            // Bodies are raised from the file, scaled again, built from grafted nodes or turn red without their file.
            LandOp::Import(_) | LandOp::Rescale(_) | LandOp::RemoveSource(_) | LandOp::Graft(_) => Cost::Heavy,
            // A sketch of curves: the solve of one sketch, no body.
            LandOp::Drawing(_) => Cost::Light,
        }
    }

    fn intent(&self) -> OpIntent {
        match self {
            LandOp::Import(_)
            | LandOp::Drawing(_)
            | LandOp::Rescale(_)
            | LandOp::RemoveSource(_)
            | LandOp::Graft(_) => OpIntent::Structure,
        }
    }

    fn refusal(&self, ctx: &CheckCtx<'_>) -> Option<Refusal> {
        let view = &ctx.view;
        let view = *view;
        match self {
            LandOp::Import(land) => import::import_refusal(view, land),
            LandOp::Drawing(land) => drawing::drawing_refusal(ctx, land),
            LandOp::Rescale(rescale) => import::rescale_refusal(view, rescale),
            LandOp::RemoveSource(source) => source_gone(view, *source),
            LandOp::Graft(piece) => assembly_target(view, piece.into),
        }
    }

    fn apply(&self, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
        refused_first(self, edit, ctx)?;
        apply_land(self, edit, ctx)
    }
}

/// Writes a landing. Called by [`crate::run`] after the check.
///
/// # Errors
///
/// The refusal of a door the landing writes through: the component tree, the timeline, the sketch family's create,
/// the value door, the graft.
pub(crate) fn apply_land(op: &LandOp, edit: &mut Edit<'_>, ctx: &ApplyCtx<'_>) -> Result<Applied, Refusal> {
    match op {
        LandOp::Import(land) => import::land_import(edit, land),
        LandOp::Drawing(land) => drawing::land_drawing(edit, land, ctx),
        LandOp::Rescale(rescale) => import::rescale(edit, rescale),
        LandOp::RemoveSource(source) => {
            let doomed = deletion(edit.view().as_view(), &[AnyId::Source(*source)], Cascade::Alone);
            remove_all(edit, &doomed)?;
            Ok(Applied { made: Vec::new(), removed: doomed.into_iter().collect() })
        }
        LandOp::Graft(piece) => {
            let GraftPart { piece, into } = piece.as_ref();
            let root = graft(edit, piece.clone(), *into, Origin::OtherDocument)?.root;
            Ok(Applied::made(AnyId::Component(root)))
        }
    }
}

/// `None` when the embedded file exists, else the refusal that it is gone.
fn source_gone(view: DocView<'_>, source: Id<SourceRec>) -> Option<Refusal> {
    view.source(source).is_none().then_some(Refusal::gone(AnyId::Source(source)))
}

/// `None` when `into` is an assembly of the document, else why components cannot go into it: it is gone, or it is a
/// part (a part holds no components). The same answer the component tree's own guard gives at the write.
pub(crate) fn assembly_target(view: DocView<'_>, into: Id<ComponentRec>) -> Option<Refusal> {
    let cause = match view.component(into).map(|c| c.kind) {
        Some(ComponentKind::Assembly) => return None,
        Some(ComponentKind::Part) => StructureRefusal::PartTarget,
        None => StructureRefusal::Gone,
    };
    Some(Refusal::structure(cause, AnyId::Component(into)))
}
