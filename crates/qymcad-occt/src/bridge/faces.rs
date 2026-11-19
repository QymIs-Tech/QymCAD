//! The face layer: faces tilted, pushed, removed, split; a body trimmed by a tool; faces copied, spanned, replaced;
//! sheets stitched. Wraps the entries of `faces.cpp`.

#![expect(unsafe_code, reason = "the face entries of `crate::ffi`, called with requests whose lists live for the call")]

use qymcad_kernel_port::{Continuity, NameId};
use qymcad_math::{Angle, Length, Plane, Point3, Unit3};

use crate::ffi::{
    Code, QymContinuity, QymDraftAsk, QymFaceSetAsk, QymPatchAsk, QymPlaneAsk, QymPushAsk, QymReplaceAsk, QymShape,
    QymSlice, QymStitchAsk, QymTrimAsk, qym_build_copy_faces, qym_build_draft, qym_build_patch, qym_build_push_face,
    qym_build_remove_faces, qym_build_replace_faces, qym_build_split_faces, qym_build_stitch, qym_build_trim,
};

use super::handles::shape_out;
use super::status::Refused;
use super::{Context, Shape, name_record, name_records, plane_record, point_record, unit_record};

/// A draft as asked.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DraftTool<'a> {
    /// The faces to tilt.
    pub(crate) faces: &'a [NameId],
    /// The lean.
    pub(crate) angle: Angle,
    /// The direction the mould is drawn in.
    pub(crate) pull: Unit3,
    /// The plane where the faces keep their size.
    pub(crate) neutral: Plane,
}

/// Faces of `source` tilted; each side face a tilt makes labelled `DraftSide` after the face. The lean crosses as the
/// port holds it, a magnitude above zero ([`qymcad_kernel_port::DraftAsk::angle`]), and the way it opens as the
/// direction the mould is drawn in (`pull`): the C++ side refuses an angle at or below zero with
/// `NotAboveZero { Angle }` and tilts along `pull`, so which way a draft leans is said by the direction alone.
pub(crate) fn draft(cx: &Context, source: &Shape, tool: DraftTool<'_>) -> Result<Shape, Refused> {
    let names = name_records(tool.faces);
    let ask = QymDraftAsk {
        source: source.ptr(),
        faces: QymSlice::of(&names),
        angle: tool.angle.to_radians(),
        pull: unit_record(tool.pull),
        neutral: plane_record(tool.neutral),
    };
    shape_out("draft/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_draft(cx.record(), &raw const ask, out) }
    })
}

/// The face `face` of `source` pushed along its normal by `distance`.
pub(crate) fn push_face(cx: &Context, source: &Shape, face: NameId, distance: Length) -> Result<Shape, Refused> {
    let ask = QymPushAsk { source: source.ptr(), face: name_record(face), distance: distance.mm };
    shape_out("push-face/build", |out| {
        // SAFETY: the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_push_face(cx.record(), &raw const ask, out) }
    })
}

/// `faces` of `source` removed and the neighbours extended to close the body.
pub(crate) fn remove_faces(cx: &Context, source: &Shape, faces: &[NameId]) -> Result<Shape, Refused> {
    let names = name_records(faces);
    let ask = QymFaceSetAsk { source: source.ptr(), faces: QymSlice::of(&names) };
    shape_out("remove-faces/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_remove_faces(cx.record(), &raw const ask, out) }
    })
}

/// The faces of `source` that `plane` crosses split, the body one.
pub(crate) fn split_faces(cx: &Context, source: &Shape, plane: Plane) -> Result<Shape, Refused> {
    let ask = QymPlaneAsk { shape: source.ptr(), plane: plane_record(plane) };
    shape_out("split-faces/build", |out| {
        // SAFETY: the request and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_split_faces(cx.record(), &raw const ask, out) }
    })
}

/// A trim as asked: the body, the tool dividing it, a point on the side kept.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Trimmed<'a> {
    /// The body.
    pub(crate) source: &'a Shape,
    /// The tool.
    pub(crate) tool: &'a Shape,
    /// A point on the side kept.
    pub(crate) keep: Point3,
}

/// The piece of the body nearest the point kept.
pub(crate) fn trim(cx: &Context, trimmed: Trimmed<'_>) -> Result<Shape, Refused> {
    let ask = QymTrimAsk { source: trimmed.source.ptr(), tool: trimmed.tool.ptr(), keep: point_record(trimmed.keep) };
    shape_out("trim/build", |out| {
        // SAFETY: the request and the shapes it points to live for the call; `out` points at a local.
        unsafe { qym_build_trim(cx.record(), &raw const ask, out) }
    })
}

/// `faces` of `source` copied into a sheet, each labelled `Instance` after its face.
pub(crate) fn copy_faces(cx: &Context, source: &Shape, faces: &[NameId]) -> Result<Shape, Refused> {
    let names = name_records(faces);
    let ask = QymFaceSetAsk { source: source.ptr(), faces: QymSlice::of(&names) };
    shape_out("copy-faces/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_copy_faces(cx.record(), &raw const ask, out) }
    })
}

/// A surface spanned over `edges` of `source`, labelled `Patch`.
pub(crate) fn patch(cx: &Context, source: &Shape, edges: &[NameId], continuity: Continuity) -> Result<Shape, Refused> {
    let names = name_records(edges);
    let continuity = match continuity {
        Continuity::Tangent => QymContinuity::Tangent,
        Continuity::Position => QymContinuity::Position,
    };
    let ask = QymPatchAsk { source: source.ptr(), edges: QymSlice::of(&names), continuity: Code::of(continuity) };
    shape_out("patch/build", |out| {
        // SAFETY: the request, its list and the shape it points to live for the call; `out` points at a local.
        unsafe { qym_build_patch(cx.record(), &raw const ask, out) }
    })
}

/// A replacement as asked: the body, its faces replaced, the sheet put in their place.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ReplaceTool<'a> {
    /// The body.
    pub(crate) source: &'a Shape,
    /// The faces replaced.
    pub(crate) faces: &'a [NameId],
    /// The sheet.
    pub(crate) surface: &'a Shape,
}

/// Faces replaced by a sheet, sewn within the weld tolerance.
pub(crate) fn replace_faces(cx: &Context, tool: ReplaceTool<'_>) -> Result<Shape, Refused> {
    let names = name_records(tool.faces);
    let ask = QymReplaceAsk { source: tool.source.ptr(), faces: QymSlice::of(&names), surface: tool.surface.ptr() };
    shape_out("replace-faces/build", |out| {
        // SAFETY: the request, its list and the shapes it points to live for the call; `out` points at a local.
        unsafe { qym_build_replace_faces(cx.record(), &raw const ask, out) }
    })
}

/// Sheets stitched into one; a surface that closes becomes a solid.
pub(crate) fn stitch(cx: &Context, sheets: &[&Shape], gap: Length) -> Result<Shape, Refused> {
    let pointers: Vec<*const QymShape> = sheets.iter().map(|s| s.ptr()).collect();
    let ask = QymStitchAsk { sheets: QymSlice::of(&pointers), gap: gap.mm };
    shape_out("stitch/build", |out| {
        // SAFETY: the request, the list of sheets and the shapes it points to live for the call; `out` points at a
        // local.
        unsafe { qym_build_stitch(cx.record(), &raw const ask, out) }
    })
}
