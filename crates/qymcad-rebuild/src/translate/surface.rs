//! The translators of the nodes on surfaces and on the faces of a body as a surface: copy, offset, replace, patch,
//! stitch, trim, and the splits of faces and bodies by a plane.

use qymcad_doc::{
    BodyRef, FaceCopyFeature, FeatureField, FeaturePlane, Id, Node, OffsetSurfaceFeature, PatchFeature, PatchMeeting,
    Refusal, SplitBodyFeature, SplitFaceFeature, StitchFeature, SurfaceReplaceFeature, TopoRef, TrimFeature,
};
use qymcad_kernel_port::{
    Continuity, FaceSet, OffsetAsk, PatchAsk, ReplaceAsk, SplitAsk, SplitFacesAsk, StitchAsk, TrimAsk, Work,
};
use qymcad_math::Plane;
use qymcad_phrase::{Key, key};

use super::Asked;
use crate::BodyKey;
use crate::ctx::{Ctx, carried, what};

/// The plane a node cuts, splits or mirrors by, read at this rebuild: a base plane, a datum, or a flat face of `body`.
/// A base plane faces the positive axis across it ([`qymcad_doc::BasePlane::across`]), not the normal of its frame,
/// which for XZ is X x Z = -Y: one side for every offset from a base plane, as a datum and a section take it, so a
/// split offset 5 from XZ cuts at Y = +5 and its pieces take their slots from -Y to +Y. A mirror reads only the plane
/// itself, which the side does not change. The body a face is read on is asked only for a plane of a face (`body`): an
/// extrusion up to a base or datum plane may make a new body and work on none.
pub(super) fn feature_plane(
    ctx: &Ctx<'_>,
    plane: &FeaturePlane,
    body: impl FnOnce() -> Result<BodyKey, Refusal>,
) -> Result<PlaneRead, Refusal> {
    match plane {
        FeaturePlane::World(base) => {
            Ok(PlaneRead { plane: Plane { origin: base.frame().origin, normal: base.across() }, found: Vec::new() })
        }
        FeaturePlane::Datum(datum) => Ok(PlaneRead { plane: ctx.plane(*datum)?.frame.plane(), found: Vec::new() }),
        FeaturePlane::Face(face) => {
            let body = body()?;
            let one = ctx.resolve_one(face, body, what(key!("rebuild-what-cut-face")))?;
            Ok(PlaneRead { plane: ctx.face_plane(body, one.name)?, found: carried(&one.resolved) })
        }
    }
}

/// A plane read, with the names carried on the way.
pub(crate) struct PlaneRead {
    pub(crate) plane: Plane,
    pub(crate) found: Vec<crate::Found>,
}

/// The plane shifted along its normal by the node's split offset.
fn offset_plane(ctx: &Ctx<'_>, node: Id<Node>, read: &PlaneRead) -> Result<Plane, Refusal> {
    let by = ctx.number(node, FeatureField::SplitOffset)?;
    Ok(Plane { origin: read.plane.origin + read.plane.normal.get() * by, normal: read.plane.normal })
}

/// Faces copied out as a sheet.
pub(super) fn face_copy(ctx: &Ctx<'_>, f: &FaceCopyFeature) -> Result<Asked, Refusal> {
    on_face_set(
        ctx,
        FacesOf { source: f.source, faces: &f.faces, what: key!("rebuild-what-copied-faces") },
        Work::CopyFaces,
    )
}

/// Faces of a body a node works on, and the word for them in a refusal.
#[derive(Clone, Copy)]
pub(super) struct FacesOf<'f> {
    /// The body the faces are of.
    pub(super) source: BodyRef,
    /// The faces, as the node names them.
    pub(super) faces: &'f TopoRef,
    /// What they are called when one is not found.
    pub(super) what: Key,
}

/// The faces of `of` resolved on their body and handed, as one set, to the work `work` makes of them.
pub(super) fn on_face_set(ctx: &Ctx<'_>, of: FacesOf<'_>, work: fn(FaceSet) -> Work) -> Result<Asked, Refusal> {
    let body = BodyKey::from(of.source);
    let faces = ctx.resolve(of.faces, body, what(of.what))?;
    let work = work(FaceSet { faces: faces.names.clone() });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(carried(&faces)))
}

/// Faces copied out as a sheet moved along their normals.
pub(super) fn offset_surface(ctx: &Ctx<'_>, node: Id<Node>, f: &OffsetSurfaceFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let faces = ctx.resolve(&f.faces, body, what(key!("rebuild-what-offset-faces")))?;
    let distance = ctx.length(node, FeatureField::OffsetDistance)?;
    let work = Work::OffsetFaces(OffsetAsk { faces: faces.names.clone(), distance });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(carried(&faces)))
}

/// Faces of a body replaced by a sheet.
pub(super) fn surface_replace(ctx: &Ctx<'_>, f: &SurfaceReplaceFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let faces = ctx.resolve(&f.faces, body, what(key!("rebuild-what-replaced-faces")))?;
    let surface = ctx.held(BodyKey::from(f.surface))?;
    let work = Work::ReplaceFaces(ReplaceAsk { faces: faces.names.clone(), surface });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(carried(&faces)))
}

/// A surface spanned over a chain of edges.
pub(super) fn patch(ctx: &Ctx<'_>, f: &PatchFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let edges = ctx.resolve(&f.edges, body, what(key!("rebuild-what-patch-edges")))?;
    let continuity = match f.meeting {
        PatchMeeting::Touching => Continuity::Position,
        PatchMeeting::Tangent => Continuity::Tangent,
    };
    let work = Work::Patch(PatchAsk { edges: edges.names.clone(), continuity });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(carried(&edges)))
}

/// Sheets sewn into one surface, or a solid when they close.
pub(super) fn stitch(ctx: &Ctx<'_>, node: Id<Node>, f: &StitchFeature) -> Result<Asked, Refusal> {
    let sheets = f.sheets.iter().map(|s| ctx.held(BodyKey::from(*s))).collect::<Result<Vec<_>, _>>()?;
    let gap = ctx.length(node, FeatureField::StitchTolerance)?;
    Ok(Asked::on(None, Work::Stitch(StitchAsk { sheets, gap })))
}

/// A sheet cut by a body, the piece nearest the point kept.
pub(super) fn trim(ctx: &Ctx<'_>, f: &TrimFeature) -> Result<Asked, Refusal> {
    let sheet = ctx.held(BodyKey::from(f.sheet))?;
    let tool = ctx.held(BodyKey::from(f.tool))?;
    Ok(Asked::on(Some(sheet), Work::Trim(TrimAsk { tool, keep: f.keep })))
}

/// Faces split by a plane, the body left whole.
pub(super) fn split_face(ctx: &Ctx<'_>, node: Id<Node>, f: &SplitFaceFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let read = feature_plane(ctx, &f.plane, || Ok(body))?;
    let plane = offset_plane(ctx, node, &read)?;
    Ok(Asked::on(Some(ctx.held(body)?), Work::SplitFaces(SplitFacesAsk { plane })).found(read.found))
}

/// The plane the node `node` splits its body by, read at this rebuild and shifted by its offset.
pub(crate) fn split_plane(ctx: &Ctx<'_>, node: Id<Node>, f: &SplitBodyFeature) -> Result<PlaneRead, Refusal> {
    let read = feature_plane(ctx, &f.plane, || Ok(BodyKey::from(f.source)))?;
    let plane = offset_plane(ctx, node, &read)?;
    Ok(PlaneRead { plane, found: read.found })
}

/// A body split by a plane into pieces, each a slot of the node.
pub(super) fn split_body(ctx: &Ctx<'_>, node: Id<Node>, f: &SplitBodyFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let PlaneRead { plane, found } = split_plane(ctx, node, f)?;
    Ok(Asked::on(Some(ctx.held(body)?), Work::SplitBody(SplitAsk { plane })).found(found).parting())
}
