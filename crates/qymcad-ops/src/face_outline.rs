//! The outline of a flat face of a body as a region of a plane: which edges lie on the face, each laid into the plane
//! ([`crate::flat_edge`]), arranged into regions, the face's own the one whose outer loop holds the others. The one job
//! for the profile a face of a body gives an extrusion and the outline of a face of a copy a machining lays; it reads
//! the body as it is drawn - its mesh and its lines - so a body the rebuild holds and a copy drawn from its bytes are
//! read alike.

use qymcad_curve2::arrange::{Region, TaggedCurve, regions};
use qymcad_doc::NameId;
use qymcad_kernel_port::EdgeLine;
use qymcad_math::{Frame3, Placement, tol};
use qymcad_mesh::Built;

/// THE EDGES ON THE FACE `face` among `lines` - the lines of a body as the kernel listed them - in their order: those
/// the kernel lists with the face on one of their sides now, whatever faces an edge's name was made between (the
/// edges of a strip of a face split by a piece added on it do not all name the strip). The one rule of "an edge lies
/// on a face".
pub fn edges_on(lines: &[EdgeLine], face: NameId) -> impl Iterator<Item = NameId> + '_ {
    lines_on(lines, face).map(|line| line.name)
}

/// The lines of the edges on the face `face` among `lines`, by the rule of [`edges_on`].
pub fn lines_on(lines: &[EdgeLine], face: NameId) -> impl Iterator<Item = &EdgeLine> + '_ {
    lines.iter().filter(move |line| line.faces.contains(&face))
}

/// The line of the edge `name` among `lines`; `None` for a name none of them bears.
#[must_use]
pub fn line_named(lines: &[EdgeLine], name: NameId) -> Option<&EdgeLine> {
    lines.iter().find(|line| line.name == name)
}

/// THE EDGE NAMED `name` OF THE BODY DRAWN LAID INTO THE PLANE `on` ([`crate::flat_edge`]), its line read where the
/// kernel drew it: the one lookup of an edge by its name for a laying. `None` for a name the body draws no edge under,
/// or an edge standing along the normal of the plane.
#[must_use]
pub fn flat_edge_named(body: BodyDrawn<'_>, name: NameId, on: FaceLaidOn) -> Option<qymcad_curve2::Curve> {
    let edge = body.built.edges().iter().find(|edge| edge.name == name)?;
    let line = line_named(body.lines, name);
    crate::flat_edge(edge, line, on.frame, on.carry)
}

/// A body as it is drawn: the mesh with its named faces and edges, and the lines of its edges.
#[derive(Clone, Copy, Debug)]
pub struct BodyDrawn<'a> {
    /// The mesh of the body with its named faces and edges.
    pub built: &'a Built<NameId>,
    /// Every named edge as it is drawn.
    pub lines: &'a [EdgeLine],
}

/// A face of a body as it is drawn: the mesh with its faces and edges, the lines of its edges, and the face's name.
#[derive(Clone, Copy, Debug)]
pub struct FaceDrawn<'a> {
    /// The mesh of the body with its named faces and edges.
    pub built: &'a Built<NameId>,
    /// Every named edge as it is drawn.
    pub lines: &'a [EdgeLine],
    /// The face.
    pub face: NameId,
}

/// Where the outline of a face is laid: the plane, and the placement the points of the body are first carried by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceLaidOn {
    /// The plane the outline is laid in.
    pub frame: Frame3,
    /// The placement carrying the body into the space of the plane.
    pub carry: Placement,
}

/// THE OUTLINE OF THE FACE `face` LAID IN THE PLANE `on`: its edges laid flat, arranged into regions with points
/// closer than `tol::SKETCH_WELD` taken as one, and the face's own region - the one of the greatest area, whose outer
/// loop holds the others, since inside a hole lies a region too - its outer loop and holes. Each curve is tagged with
/// the name of the edge it lies on, as the body names it now. `None` when the edges enclose no region.
#[must_use]
pub fn face_outline(face: &FaceDrawn<'_>, on: FaceLaidOn) -> Option<Region<NameId>> {
    let curves: Vec<TaggedCurve<NameId>> = edges_on(face.lines, face.face)
        .filter_map(|name| {
            let body = BodyDrawn { built: face.built, lines: face.lines };
            Some(TaggedCurve { curve: flat_edge_named(body, name, on)?, tag: name })
        })
        .collect();
    regions(&curves, tol::SKETCH_WELD)
        .list
        .into_iter()
        .max_by(|a, b| a.outer.signed_area().abs().total_cmp(&b.outer.signed_area().abs()))
}
