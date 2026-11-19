//! The operations on faces of a held body: tilted, pushed, removed, split; a body trimmed by a tool; the surface layer
//! (faces copied, offset, spanned, replaced, sheets stitched). Faces and edges are named, never indexed.

use qymcad_kernel_port::{
    DraftAsk, FaceSet, InputBody, Named, OffsetAsk, PatchAsk, PushAsk, RefusalReason, ReplaceAsk, SplitFacesAsk,
    StitchAsk, TrimAsk,
};

use super::{Made, NamedList, OpCx, on_edges, on_faces};
use crate::bridge::{self, DraftTool, Refused, ReplaceTool, Shape, Trimmed};

/// Faces tilted about a neutral plane.
pub(super) fn draft(ocx: &mut OpCx<'_>, ask: &DraftAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let tool = DraftTool { faces: &ask.faces, angle: ask.angle, pull: ask.pull, neutral: ask.neutral };
    on_faces(ocx.cx, source, &ask.faces, || bridge::draft(ocx.cx, source, tool)).map(Made::plain)
}

/// A face pushed along its own normal.
pub(super) fn push_face(ocx: &mut OpCx<'_>, ask: &PushAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    on_faces(ocx.cx, source, &[ask.face], || bridge::push_face(ocx.cx, source, ask.face, ask.distance)).map(Made::plain)
}

/// Faces removed and the neighbours extended to close the body.
pub(super) fn remove_faces(ocx: &mut OpCx<'_>, ask: &FaceSet) -> Result<Made, Refused> {
    let source = ocx.source()?;
    on_faces(ocx.cx, source, &ask.faces, || bridge::remove_faces(ocx.cx, source, &ask.faces)).map(Made::plain)
}

/// The faces a plane crosses split, the body staying one.
pub(super) fn split_faces(ocx: &mut OpCx<'_>, ask: &SplitFacesAsk) -> Result<Made, Refused> {
    Ok(Made::plain(bridge::split_faces(ocx.cx, ocx.source()?, ask.plane)?))
}

/// The body trimmed by a held tool, the piece nearest a point kept.
pub(super) fn trim(ocx: &mut OpCx<'_>, ask: &TrimAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let tool = ocx.held(ask.tool, InputBody::Tool)?;
    Ok(Made::plain(bridge::trim(ocx.cx, Trimmed { source, tool, keep: ask.keep })?))
}

/// Faces copied into a sheet.
pub(super) fn copy_faces(ocx: &mut OpCx<'_>, ask: &FaceSet) -> Result<Made, Refused> {
    let source = ocx.source()?;
    on_faces(ocx.cx, source, &ask.faces, || bridge::copy_faces(ocx.cx, source, &ask.faces)).map(Made::plain)
}

/// Faces offset into a sheet; a round face moved to or past its axis refused with its radius.
pub(super) fn offset_faces(ocx: &mut OpCx<'_>, ask: &OffsetAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    on_faces(ocx.cx, source, &ask.faces, || bridge::offset_faces(ocx.cx, source, &ask.faces, ask.distance))
        .map(Made::plain)
}

/// A surface spanned over edges of the body.
pub(super) fn patch(ocx: &mut OpCx<'_>, ask: &PatchAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let edges = NamedList { names: &ask.edges, what: Named::BoundaryEdges };
    on_edges(ocx.cx, source, edges, || bridge::patch(ocx.cx, source, &ask.edges, ask.continuity)).map(Made::plain)
}

/// Faces replaced by a held sheet.
pub(super) fn replace_faces(ocx: &mut OpCx<'_>, ask: &ReplaceAsk) -> Result<Made, Refused> {
    let source = ocx.source()?;
    let surface = ocx.held(ask.surface, InputBody::Surface)?;
    let tool = ReplaceTool { source, faces: &ask.faces, surface };
    on_faces(ocx.cx, source, &ask.faces, || bridge::replace_faces(ocx.cx, tool)).map(Made::plain)
}

/// Held sheets stitched into one; a surface that closes becomes a solid.
pub(super) fn stitch(ocx: &mut OpCx<'_>, ask: &StitchAsk) -> Result<Made, Refused> {
    if ask.sheets.is_empty() {
        return Err(Refused::of(RefusalReason::NothingNamed { what: Named::Sheets }, "stitch/sheets"));
    }
    let sheets: Vec<&Shape> =
        ask.sheets.iter().map(|key| ocx.held(*key, InputBody::Sheet)).collect::<Result<Vec<_>, Refused>>()?;
    Ok(Made::plain(bridge::stitch(ocx.cx, &sheets, ask.gap)?))
}
