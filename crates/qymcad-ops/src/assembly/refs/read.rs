//! WHAT A NODE READS OF A BODY that it may read on another part through an external reference: the faces it takes as
//! profiles or runs up to, the body it takes as the tool of a boolean, the edge its axis lies along - each read by
//! the kind of the node alone, one list the check, the references and the rebuild all read.

use qymcad_doc::{
    ArrayAxis, AxisOnBody, BodyAxis, BodyRef, Extent, ExternalSource, FaceRef, FeatureKind, RevolveAxis, Value,
};

/// THE FACES OF BODIES A NODE READS that it may read on another part through an external reference: the faces an
/// extrusion, a sweep or a loft takes as profiles and the face an extrusion runs up to. Empty for every other node.
#[must_use]
pub fn faces_read(kind: &FeatureKind) -> Vec<FaceRef> {
    match kind {
        FeatureKind::Prism(f) => {
            let mut faces = f.faces.clone();
            if let Extent::ToFace { body, face, .. } | Extent::AlongFace { body, face, .. } = &f.extent {
                faces.push(FaceRef { body: *body, face: face.clone() });
            }
            faces
        }
        FeatureKind::Sweep(f) => f.faces.clone(),
        FeatureKind::Revolve(f) => f.faces.clone(),
        FeatureKind::Loft(f) => f.face_sections.iter().map(|section| section.face.clone()).collect(),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => Vec::new(),
    }
}

/// `kind` with the faces it may read on another part let go ([`faces_read`]): its profile faces none, its extent up to
/// a face a length of nought. What the check reads the rest of a node by, so the body of another part a face is taken
/// from lets no other reference of the node through.
pub(crate) fn without_faces_read(kind: &FeatureKind) -> FeatureKind {
    let mut rest = kind.clone();
    match &mut rest {
        FeatureKind::Prism(f) => {
            f.faces.clear();
            if matches!(f.extent, Extent::ToFace { .. } | Extent::AlongFace { .. }) {
                f.extent = Extent::Length { value: Value::literal(0.0) };
            }
        }
        FeatureKind::Sweep(f) => f.faces.clear(),
        FeatureKind::Revolve(f) => f.faces.clear(),
        FeatureKind::Loft(f) => f.face_sections.clear(),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => {}
    }
    rest
}

/// THE BODY OF THE EDGE an axis of a revolution or of a circular pattern lies along: the one body of another part a
/// node may read, through an external reference to that edge ([`super::hold_edge_refs`]). `None` for any other node or
/// axis, and for a pattern whose axis lies on the body it copies: copying a body of another part stays refused.
pub(crate) fn edge_axis_body(kind: &FeatureKind) -> Option<BodyRef> {
    let body = axis_on_body(kind).filter(|on| matches!(on.axis, BodyAxis::Edge(_))).map(|on| on.body)?;
    let copied = matches!(kind, FeatureKind::CircularArray(f) if f.source == body);
    (!copied).then_some(body)
}

/// THE GEOMETRY OF A BODY A NODE READS that it may read on another part through an external reference, as the
/// sources of those references: the faces it takes as profiles or runs up to ([`faces_read`]) and the body it takes as
/// the tool of a boolean ([`boolean_tool_body`]). Of its own part or another's alike; the caller keeps those across.
pub(crate) fn geometry_read(kind: &FeatureKind) -> Vec<ExternalSource> {
    let faces = faces_read(kind).into_iter().map(|face| ExternalSource::Face { body: face.body, face: face.face });
    faces.chain(boolean_tool_body(kind).map(|body| ExternalSource::Body { body })).collect()
}

/// THE BODY A BOOLEAN OF TWO BODIES TAKES AS ITS TOOL: the one whole body of another part a node may read, through an
/// external reference to it ([`super::hold_edge_refs`]), while the person designs in context; it is read where its part
/// stands and stays in its part. `None` for any other node.
pub(crate) fn boolean_tool_body(kind: &FeatureKind) -> Option<BodyRef> {
    if let FeatureKind::BodyBoolean(boolean) = kind { Some(boolean.tool) } else { None }
}

/// The axis on a body a node lies its revolution or its circular pattern about; `None` for any other node or axis.
pub(crate) fn axis_on_body(kind: &FeatureKind) -> Option<&AxisOnBody> {
    match kind {
        FeatureKind::Revolve(f) => match &f.axis {
            RevolveAxis::Body(on) => Some(on),
            RevolveAxis::Sketch(_) | RevolveAxis::Line(_) | RevolveAxis::Datum(_) => None,
        },
        FeatureKind::CircularArray(f) => match &f.axis {
            ArrayAxis::Body(on) => Some(on),
            ArrayAxis::Part(_) | ArrayAxis::Datum(_) | ArrayAxis::Line(_) => None,
        },
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_)
        | FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => None,
    }
}
