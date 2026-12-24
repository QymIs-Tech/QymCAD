//! The walk of a node of the timeline. The record a node holds its place for (a sketch, a datum, a pattern of
//! components) and the part it belongs to are its structure; everything it builds from (contours, bodies, faces,
//! datums, other parts, embedded files) is an input.

use super::{AnyId, ContourRec, Id, Node, Record, RefSet, Walk, Walker, walk_body, walk_input, walk_own, walk_part};

use super::topo::topo;
use crate::records::{
    ArrayAxis, ArrayRow, AugerFeature, AxisOnBody, BodyAxis, BodyBooleanFeature, ChamferFeature, ChamferReference,
    CircularArrayFeature, Combine, CountedFrom, DraftFeature, EdgeOwnChamfer, EdgeOwnRadius, EdgeOwnSpan, EdgePath,
    EdgeStep, Extent, FaceCopyFeature, FaceRef, FaceSection, FeatureKind, FeaturePlane, FilletFeature, FilletLegs,
    HoleFeature, HolePlace, ImportFeature, InstanceFeature, LinearArrayFeature, LoftFeature, LoftResult,
    MeshPieceFeature, MeshRecognisedFeature, MeshSolidFeature, MirrorFeature, MirrorPartFeature, MoveFeature,
    OffsetSurfaceFeature, PatchFeature, PieceFeature, PointRadius, PrimitiveFeature, PrismFeature, PushFaceFeature,
    RemoveFaceFeature, RevolveAxis, RevolveFeature, RowStep, ShellFeature, SketchRec, SplitBodyFeature,
    SplitFaceFeature, StitchFeature, SurfaceReplaceFeature, SweepFeature, SweepPath, Target, ThickenFeature,
    ThickenJoin, ThreadFeature, TrimFeature, VertexPair, VertexRadius,
};

impl Walk for Node {
    fn walk(&mut self, w: &mut dyn Walker) {
        let Node { id, name: _, kind, part: owner, state: _, dropped: _ } = self;
        walk_own(w, id);
        walk_part(w, owner);
        walk_kind(w, kind);
    }
}

impl FeatureKind {
    /// The references the operation holds, in the order of its fields: what [`crate::Record::refs`] lists for a node
    /// holding it, less the part the node belongs to. A check of an operation not stored yet (a tool's request, a
    /// node's new operation) reads its references here, with no node and no id made up for it.
    #[must_use]
    pub fn refs(&self) -> RefSet {
        let mut refs = RefSet::new();
        let mut copy = self.clone();
        walk_kind(&mut refs, &mut copy);
        refs
    }

    /// The kept file the operation reads, when it is an import of a solid or a piece of a mesh: THE one read of the file
    /// a node reads, for the readers of an import brought in again, the digest of the rebuild and the rescale.
    #[must_use]
    pub fn source(&self) -> Option<Id<crate::SourceRec>> {
        match self {
            FeatureKind::Import(import) => Some(import.source),
            FeatureKind::MeshPiece(piece) => Some(piece.source),
            FeatureKind::Sketch(_)
            | FeatureKind::Plane(_)
            | FeatureKind::Point(_)
            | FeatureKind::Axis(_)
            | FeatureKind::CompPattern(_)
            | FeatureKind::Prism(_)
            | FeatureKind::Revolve(_)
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
            | FeatureKind::CircularArray(_)
            | FeatureKind::BodyBoolean(_)
            | FeatureKind::Move(_)
            | FeatureKind::Piece(_)
            | FeatureKind::MirrorPart(_)
            | FeatureKind::Instance(_)
            | FeatureKind::MeshSolid(_)
            | FeatureKind::MeshRecognised(_) => None,
        }
    }
}

/// Walks the operation of a node: the record it holds its place for as structure, everything it builds from as input.
pub(super) fn walk_kind(w: &mut dyn Walker, kind: &mut FeatureKind) {
    match kind {
        FeatureKind::Sketch(sketch) => walk_part(w, sketch),
        FeatureKind::Plane(plane) => walk_part(w, plane),
        FeatureKind::Point(point) => walk_part(w, point),
        FeatureKind::Axis(axis) => walk_part(w, axis),
        FeatureKind::CompPattern(pattern) => walk_part(w, pattern),
        FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_) => profiles(w, kind),
        FeatureKind::Fillet(_)
        | FeatureKind::Chamfer(_)
        | FeatureKind::Shell(_)
        | FeatureKind::Draft(_)
        | FeatureKind::Hole(_)
        | FeatureKind::Thread(_)
        | FeatureKind::Auger(_)
        | FeatureKind::PushFace(_)
        | FeatureKind::RemoveFace(_)
        | FeatureKind::Thicken(_) => finishes(w, kind),
        FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::SurfaceReplace(_)
        | FeatureKind::Patch(_)
        | FeatureKind::Stitch(_)
        | FeatureKind::Trim(_)
        | FeatureKind::SplitFace(_)
        | FeatureKind::SplitBody(_) => surfaces(w, kind),
        FeatureKind::Mirror(_)
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => copies(w, kind),
    }
}

/// THE NODE THAT HOLDS `record` IN THE TIMELINE - the node of a sketch, a datum or a pattern of components - the
/// inverse of [`held_by`]; `None` for a record no node holds.
#[must_use]
pub fn node_holding(view: crate::DocView<'_>, record: AnyId) -> Option<&Node> {
    view.timeline().in_order().find(|node| held_by(&node.kind) == Some(record))
}

/// THE SKETCHES OF OTHER COMPONENTS `node` BUILDS FROM, each once in the order its inputs name them: the sketches of
/// the contours it reads ([`crate::FeatureKind::refs`]) held by a node of a component other than the node's own - a
/// profile, a path or a section drawn beside the part, in the assembly or in a part next to it. What an external
/// reference to a sketch is held for, and what the rebuild reads a sketch beside the part by.
#[must_use]
pub fn foreign_sketches(view: crate::DocView<'_>, node: &Node) -> Vec<Id<SketchRec>> {
    let foreign = |sketch: &Id<SketchRec>| {
        node_holding(view, AnyId::Sketch(*sketch)).is_some_and(|holder| holder.part != node.part)
    };
    sketches_read(view, &node.kind, SketchReads::Contours).into_iter().filter(foreign).collect()
}

/// Which records of a sketch name it as read by a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SketchReads {
    /// Its contours only: what a feature builds from.
    Contours,
    /// The sketch named whole or any record of it: a contour, a curve, a point.
    Any,
}

/// THE SKETCHES A NODE OF `kind` READS, each once in the order its inputs name them, through the records `reads` says.
#[must_use]
pub fn sketches_read(view: crate::DocView<'_>, kind: &FeatureKind, reads: SketchReads) -> Vec<Id<SketchRec>> {
    let mut sketches = Vec::new();
    for id in kind.refs().ids() {
        let sketch = match (id, reads) {
            (AnyId::Sketch(sketch), SketchReads::Any) => Some(sketch),
            (AnyId::Contour(_), SketchReads::Contours) | (_, SketchReads::Any) => view.sketch_of(id),
            (_, SketchReads::Contours) => None,
        };
        if let Some(sketch) = sketch.filter(|sketch| !sketches.contains(sketch)) {
            sketches.push(sketch);
        }
    }
    sketches
}

/// THE REFERENCES OF THE RECORD `held` A NODE HOLDS ITS PLACE FOR - a sketch, a datum plane, axis or point: what it
/// stands on, by id and by name. Empty for any other record, and one gone.
#[must_use]
pub fn held_refs(view: crate::DocView<'_>, held: AnyId) -> RefSet {
    let mut refs = RefSet::new();
    match held {
        AnyId::Sketch(sketch) => view.sketch(sketch).iter().for_each(|record| record.refs(&mut refs)),
        AnyId::Plane(plane) => view.plane(plane).iter().for_each(|record| record.refs(&mut refs)),
        AnyId::Axis(axis) => view.axis(axis).iter().for_each(|record| record.refs(&mut refs)),
        AnyId::Point(point) => view.point(point).iter().for_each(|record| record.refs(&mut refs)),
        AnyId::Param(_)
        | AnyId::SketchPoint(_)
        | AnyId::Entity(_)
        | AnyId::Constraint(_)
        | AnyId::Figure(_)
        | AnyId::Pattern(_)
        | AnyId::Text(_)
        | AnyId::Note(_)
        | AnyId::Projection(_)
        | AnyId::Offset(_)
        | AnyId::Contour(_)
        | AnyId::Node(_)
        | AnyId::Component(_)
        | AnyId::Connector(_)
        | AnyId::Joint(_)
        | AnyId::Mate(_)
        | AnyId::Relation(_)
        | AnyId::CompPattern(_)
        | AnyId::ExternalRef(_)
        | AnyId::Source(_)
        | AnyId::FreeContour(_) => {}
    }
    refs
}

/// The record a node holds its place in the timeline for (a sketch, a datum, a pattern of components), if any: the
/// record that goes with the node and the node that goes with it, the record a reader of the node reads through it.
#[must_use]
pub fn held_by(kind: &FeatureKind) -> Option<AnyId> {
    match kind {
        FeatureKind::Sketch(id) => Some(AnyId::Sketch(*id)),
        FeatureKind::Plane(id) => Some(AnyId::Plane(*id)),
        FeatureKind::Point(id) => Some(AnyId::Point(*id)),
        FeatureKind::Axis(id) => Some(AnyId::Axis(*id)),
        FeatureKind::CompPattern(id) => Some(AnyId::CompPattern(*id)),
        FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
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
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => None,
    }
}

/// Walks the operations that make a solid from a profile or from nothing.
fn profiles(w: &mut dyn Walker, kind: &mut FeatureKind) {
    match kind {
        FeatureKind::Prism(PrismFeature { profiles, faces, extent, combine: how }) => {
            contours(w, profiles);
            face_regions(w, faces);
            match extent {
                Extent::Length { value: _ }
                | Extent::Symmetric { value: _ }
                | Extent::TwoSides { first: _, second: _ }
                | Extent::ThroughAll { side: _ }
                | Extent::ThroughAllBothSides => {}
                Extent::ToFace { body, face, side: _, crossing: _ }
                | Extent::AlongFace { body, face, depth: _, walls: _ } => {
                    walk_body(w, body);
                    topo(w, face);
                }
                Extent::ToPlane { plane, side: _ } => feature_plane(w, plane),
            }
            combine(w, how);
        }
        FeatureKind::Revolve(RevolveFeature { profiles, faces, axis, turn: _, combine: how }) => {
            contours(w, profiles);
            face_regions(w, faces);
            match axis {
                RevolveAxis::Sketch(_) => {}
                RevolveAxis::Line(line) => walk_input(w, line),
                RevolveAxis::Datum(datum) => walk_input(w, datum),
                RevolveAxis::Body(on) => axis_on_body(w, on),
            }
            combine(w, how);
        }
        FeatureKind::Sweep(SweepFeature { profiles, faces, path, combine: how }) => {
            contours(w, profiles);
            face_regions(w, faces);
            sweep_path(w, path);
            combine(w, how);
        }
        FeatureKind::Loft(LoftFeature { sections, face_sections, walls: _, result, path }) => {
            contours(w, sections);
            if let Some(path) = path {
                sweep_path(w, path);
            }
            for FaceSection { place: _, face } in face_sections.iter_mut() {
                face_regions(w, core::slice::from_mut(face));
            }
            match result {
                LoftResult::Solid(how) => combine(w, how),
                LoftResult::Surface => {}
            }
        }
        FeatureKind::Primitive(PrimitiveFeature { shape: _, placement: _, combine: how }) => combine(w, how),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::CompPattern(_)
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
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => {}
    }
}

/// Walks a fillet: its body, its edges, the edges of its sets and spans, its points, vertices and counting ends.
fn fillet_refs(w: &mut dyn Walker, fillet: &mut FilletFeature) {
    let FilletFeature {
        source,
        edges,
        radius: _,
        at_vertices,
        edge_radii,
        along,
        transition: _,
        reach: _,
        corner: _,
        by: _,
        section: _,
        tangency: _,
        overflow: _,
        partial: _,
        edge_spans,
        counted_from,
        legs,
    } = fillet;
    walk_body(w, source);
    topo(w, edges);
    match legs {
        FilletLegs::Equal => {}
        FilletLegs::Two { second: _, reference } | FilletLegs::Tilted { tilt: _, reference } => {
            reference_refs(w, reference);
        }
    }
    for own in edge_radii {
        let EdgeOwnRadius { edge, radius: _ } = own;
        topo(w, edge);
    }
    for own in edge_spans {
        let EdgeOwnSpan { edge, start: _, end: _ } = own;
        topo(w, edge);
    }
    for counted in counted_from {
        let CountedFrom { edge, vertex } = counted;
        topo(w, edge);
        topo(w, vertex);
    }
    for point in along {
        let PointRadius { edge, share: _, radius: _ } = point;
        topo(w, edge);
    }
    for at in at_vertices {
        let VertexRadius { vertex, radius: _ } = at;
        topo(w, vertex);
    }
}

/// Walks a chamfer: its body, its edges, the edges of its sets, its reference face and the edges it turns.
fn chamfer_refs(w: &mut dyn Walker, chamfer: &mut ChamferFeature) {
    let ChamferFeature {
        source,
        edges,
        size: _,
        reference,
        reach: _,
        corner: _,
        edge_sizes,
        overflow: _,
        partial: _,
        edge_spans,
        counted_from,
    } = chamfer;
    walk_body(w, source);
    topo(w, edges);
    for own in edge_sizes {
        let EdgeOwnChamfer { edge, size: _ } = own;
        topo(w, edge);
    }
    for own in edge_spans {
        let EdgeOwnSpan { edge, start: _, end: _ } = own;
        topo(w, edge);
    }
    for counted in counted_from {
        let CountedFrom { edge, vertex } = counted;
        topo(w, edge);
        topo(w, vertex);
    }
    reference_refs(w, reference);
}

/// Walks the reference of a blend measured from one face of each edge: the face chosen and the edges turned.
fn reference_refs(w: &mut dyn Walker, reference: &mut ChamferReference) {
    let ChamferReference { face, otherwise: _, order: _, turned } = reference;
    if let Some(face) = face {
        topo(w, face);
    }
    for edge in turned {
        topo(w, edge);
    }
}

/// Walks the operations that change a body in place.
fn finishes(w: &mut dyn Walker, kind: &mut FeatureKind) {
    match kind {
        FeatureKind::Fillet(fillet) => fillet_refs(w, fillet),
        FeatureKind::Chamfer(chamfer) => chamfer_refs(w, chamfer),
        FeatureKind::Shell(ShellFeature { source, open: faces, thickness: _, side: _, reach: _ })
        | FeatureKind::RemoveFace(RemoveFaceFeature { source, faces })
        | FeatureKind::PushFace(PushFaceFeature { source, face: faces, distance: _ })
        | FeatureKind::Thread(ThreadFeature { source, rim: faces, size: _, run: _ })
        | FeatureKind::Auger(AugerFeature { source, rim: faces, size: _, run: _ }) => {
            walk_body(w, source);
            topo(w, faces);
        }
        FeatureKind::Draft(DraftFeature { source, faces, neutral, angle: _, pull: _ }) => {
            walk_body(w, source);
            topo(w, faces);
            topo(w, neutral);
        }
        FeatureKind::Hole(HoleFeature { source, place, diameter: _, depth: _, shape: _ }) => {
            walk_body(w, source);
            match place {
                HolePlace::Face { face, shift: _ } => topo(w, face),
                HolePlace::SketchPoints { sketch, pull: _ } => walk_input(w, sketch),
            }
        }
        FeatureKind::Thicken(ThickenFeature { source, face, thickness: _, join }) => {
            walk_body(w, source);
            topo(w, face);
            match join {
                ThickenJoin::Alone => {}
                ThickenJoin::Into(into) => walk_body(w, into),
            }
        }
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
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
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => {}
    }
}

/// Walks the operations on surfaces and the splits by a plane.
fn surfaces(w: &mut dyn Walker, kind: &mut FeatureKind) {
    match kind {
        FeatureKind::FaceCopy(FaceCopyFeature { source, faces })
        | FeatureKind::OffsetSurface(OffsetSurfaceFeature { source, faces, offset: _ })
        | FeatureKind::Patch(PatchFeature { source, edges: faces, meeting: _ }) => {
            walk_body(w, source);
            topo(w, faces);
        }
        FeatureKind::SurfaceReplace(SurfaceReplaceFeature { source, faces, surface }) => {
            walk_body(w, source);
            topo(w, faces);
            walk_body(w, surface);
        }
        FeatureKind::Stitch(StitchFeature { sheets, tolerance: _ }) => {
            for sheet in sheets {
                walk_body(w, sheet);
            }
        }
        FeatureKind::Trim(TrimFeature { sheet, tool, keep: _ }) => {
            walk_body(w, sheet);
            walk_body(w, tool);
        }
        FeatureKind::SplitFace(SplitFaceFeature { source, plane, offset: _ })
        | FeatureKind::SplitBody(SplitBodyFeature { source, plane, offset: _, pieces: _ }) => {
            walk_body(w, source);
            feature_plane(w, plane);
        }
        FeatureKind::Mirror(MirrorFeature { source, features, plane, keeps: _ }) => {
            walk_body(w, source);
            for node in features.iter_mut() {
                walk_input(w, node);
            }
            feature_plane(w, plane);
        }
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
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
        | FeatureKind::LinearArray(_)
        | FeatureKind::CircularArray(_)
        | FeatureKind::BodyBoolean(_)
        | FeatureKind::Move(_)
        | FeatureKind::Piece(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_)
        | FeatureKind::MeshSolid(_)
        | FeatureKind::MeshRecognised(_) => {}
    }
}

/// Walks the path of a sweep or a loft: its contour, or its body and edges.
fn sweep_path(w: &mut dyn Walker, path: &mut SweepPath) {
    match path {
        SweepPath::Contour(contour) => walk_input(w, contour),
        SweepPath::Edges(EdgePath { body: on, edges }) => {
            walk_body(w, on);
            topo(w, edges);
        }
    }
}

/// Walks the operations that copy, place or combine whole bodies, and the ones that bring a body from a file.
fn copies(w: &mut dyn Walker, kind: &mut FeatureKind) {
    match kind {
        FeatureKind::Mirror(_) => surfaces(w, kind),
        FeatureKind::LinearArray(LinearArrayFeature { source, keeps: _, features, first, second, third }) => {
            walk_body(w, source);
            for node in features.iter_mut() {
                walk_input(w, node);
            }
            // The rows hold numbers only. Destructured so a reference added to a row has to be walked here.
            for row in [first, second, third] {
                let ArrayRow { count: _, step } = row;
                match step {
                    RowStep::Vector(_) => {}
                    RowStep::AlongEdge(EdgeStep { body: on, edge, length: _ }) => {
                        walk_body(w, on);
                        topo(w, edge);
                    }
                }
            }
        }
        FeatureKind::CircularArray(CircularArrayFeature { source, keeps: _, features, count: _, angle: _, axis }) => {
            walk_body(w, source);
            for node in features.iter_mut() {
                walk_input(w, node);
            }
            match axis {
                ArrayAxis::Part(_) => {}
                ArrayAxis::Datum(datum) => walk_input(w, datum),
                ArrayAxis::Line(line) => walk_input(w, line),
                ArrayAxis::Body(on) => axis_on_body(w, on),
            }
        }
        FeatureKind::BodyBoolean(BodyBooleanFeature { base, tool, op: _, met: _ }) => {
            walk_body(w, base);
            walk_body(w, tool);
        }
        FeatureKind::Move(MoveFeature { source, by: _, keeps: _ })
        | FeatureKind::Piece(PieceFeature { source })
        | FeatureKind::MeshSolid(MeshSolidFeature { source, simplify: _ })
        | FeatureKind::MeshRecognised(MeshRecognisedFeature { source, tolerance: _, sharp: _, simplify: _ }) => {
            walk_body(w, source);
        }
        FeatureKind::MirrorPart(MirrorPartFeature { source, normal: _, of, plane: _ }) => {
            walk_input(w, source);
            if let Some(of) = of {
                walk_input(w, of);
            }
        }
        FeatureKind::Instance(InstanceFeature { source }) => walk_input(w, source),
        FeatureKind::Import(ImportFeature { source, solid: _, scale: _, face_colours: _ })
        | FeatureKind::MeshPiece(MeshPieceFeature { source, piece: _, scale: _ }) => walk_input(w, source),
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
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
        | FeatureKind::SplitBody(_) => {}
    }
}

/// Walks the contours of a profile, a path or the sections of a loft.
fn contours(w: &mut dyn Walker, list: &mut [Id<ContourRec>]) {
    for contour in list {
        walk_input(w, contour);
    }
}

/// Walks the body a boolean of a node works on, when it names one.
fn combine(w: &mut dyn Walker, how: &mut Combine) {
    match how {
        Combine::NewBody
        | Combine::Add(Target::PartBody)
        | Combine::Cut(Target::PartBody)
        | Combine::Intersect(Target::PartBody) => {}
        Combine::Add(Target::Piece(piece))
        | Combine::Cut(Target::Piece(piece))
        | Combine::Intersect(Target::Piece(piece)) => walk_body(w, piece),
    }
}

/// Walks the faces of bodies taken as regions of a profile: each body read, then the face on it.
fn face_regions(w: &mut dyn Walker, faces: &mut [FaceRef]) {
    for FaceRef { body, face } in faces {
        walk_body(w, body);
        topo(w, face);
    }
}

/// Walks an axis taken from the geometry of a named body: the body read, then the geometry on it.
pub(super) fn axis_on_body(w: &mut dyn Walker, on: &mut AxisOnBody) {
    let AxisOnBody { body, axis } = on;
    walk_body(w, body);
    body_axis(w, axis);
}

/// Walks an axis taken from the geometry of a body.
fn body_axis(w: &mut dyn Walker, along: &mut BodyAxis) {
    match along {
        BodyAxis::Edge(edge) => topo(w, edge),
        BodyAxis::Face(face) => topo(w, face),
        BodyAxis::Vertices(VertexPair { from, to }) => {
            topo(w, from);
            topo(w, to);
        }
    }
}

/// Walks a plane a node cuts, splits or mirrors by.
fn feature_plane(w: &mut dyn Walker, plane: &mut FeaturePlane) {
    match plane {
        FeaturePlane::World(_) => {}
        FeaturePlane::Datum(datum) => walk_input(w, datum),
        FeaturePlane::Face(face) => topo(w, face),
    }
}
