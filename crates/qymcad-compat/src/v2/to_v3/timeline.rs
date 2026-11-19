//! The timeline: which old nodes the step keeps and the bodies they make, then each kept node as a node of schema 3,
//! the holders of sketches and datums the old timeline lacked, and the rollback bar.
//!
//! Schema 2 named a body by the id of its mesh; schema 3 by the node that makes it and the slot of the node. The first
//! pass walks the timeline in order and gives every body a node and a slot - the node's own body slot 0, the further
//! pieces of a cut and of a split the slots after it in the order schema 2 listed them. A node that reads a body, a
//! sketch, a contour, a datum or a component that is gone cannot be stated in schema 3; it is left out and counted,
//! and so is every node after it that reads what it made.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    BodyRef, BodySlot, CompPatternRec, ComponentRec, FeatureCode, FeatureKind, Id, NameKind, Node, NodeState,
    RollbackBar, Target, TimelineFile,
};

use super::super::old::DocumentFile as OldDocument;
use super::super::old::feature::{FeatureKind as OldKind, FeatureNode};
use super::sketch::Sketches;
use super::{Ctx, id, name_of};
use crate::note::LeftWhat;
use crate::refusal::UpgradeRefusal;

/// Where an old body stands in schema 3: the node that makes it, its slot, and the part it belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BodyAt {
    /// The node.
    pub(crate) node: u64,
    /// The slot.
    pub(crate) slot: u32,
    /// The component the body belongs to.
    pub(crate) part: u64,
}

impl BodyAt {
    /// The reference of schema 3 to the body.
    pub(crate) fn body_ref(self) -> Result<BodyRef, UpgradeRefusal> {
        Ok(BodyRef { node: id(self.node)?, slot: BodySlot { index: self.slot } })
    }
}

/// The nodes the step keeps.
pub(crate) struct Kept {
    /// The ids of the kept nodes.
    pub(crate) nodes: BTreeSet<u64>,
}

/// The timeline of schema 3 and the patterns of components its nodes hold.
pub(crate) struct Built {
    /// The timeline.
    pub(crate) timeline: TimelineFile,
    /// The patterns of components.
    pub(crate) comp_patterns: BTreeMap<Id<CompPatternRec>, CompPatternRec>,
}

/// The part a node of the old timeline stands in.
pub(crate) fn part_of(cx: &Ctx<'_>, node: &FeatureNode) -> u64 {
    node.parent.unwrap_or(cx.root)
}

/// The bodies an old node makes, each with its slot.
fn made(kind: &OldKind) -> Vec<u64> {
    match kind {
        OldKind::SplitBody { bodies, .. } | OldKind::ComponentPattern { bodies, .. } => bodies.clone(),
        OldKind::Revolve { body, pieces, .. }
        | OldKind::Sweep { body, pieces, .. }
        | OldKind::Loft { body, pieces, .. }
        | OldKind::Combine { body, pieces, .. }
        | OldKind::Hole { body, pieces, .. }
        | OldKind::BodyBoolean { body, pieces, .. } => {
            core::iter::once(*body).chain(pieces.iter().skip(1).map(|p| p.body)).collect()
        }
        OldKind::Extrude { body, .. }
        | OldKind::Box3 { body, .. }
        | OldKind::Cylinder { body, .. }
        | OldKind::Sphere { body, .. }
        | OldKind::Fillet { body, .. }
        | OldKind::Patch { body, .. }
        | OldKind::SurfaceReplace { body, .. }
        | OldKind::Trim { body, .. }
        | OldKind::Stitch { body, .. }
        | OldKind::MeshSolid { body, .. }
        | OldKind::MeshRecognised { body, .. }
        | OldKind::FaceCopy { body, .. }
        | OldKind::OffsetSurface { body, .. }
        | OldKind::Chamfer { body, .. }
        | OldKind::Cone { body, .. }
        | OldKind::Torus { body, .. }
        | OldKind::Prism { body, .. }
        | OldKind::Shell { body, .. }
        | OldKind::Draft { body, .. }
        | OldKind::LinearArray { body, .. }
        | OldKind::CircularArray { body, .. }
        | OldKind::MirrorPart { body, .. }
        | OldKind::Thicken { body, .. }
        | OldKind::SplitFace { body, .. }
        | OldKind::PartInstance { body, .. }
        | OldKind::Mirror { body, .. }
        | OldKind::Thread { body, .. }
        | OldKind::Auger { body, .. }
        | OldKind::RemoveFace { body, .. }
        | OldKind::PushFace { body, .. }
        | OldKind::Move { body, .. }
        | OldKind::Piece { body, .. }
        | OldKind::Import { body, .. }
        | OldKind::MeshPiece { body, .. } => vec![*body],
        OldKind::Sketch { .. } | OldKind::Plane { .. } | OldKind::DatumPoint { .. } | OldKind::DatumAxis { .. } => {
            Vec::new()
        }
    }
}

/// Whether an old node makes old body `body`.
pub(crate) fn makes(kind: &OldKind, body: u64) -> bool {
    made(kind).contains(&body)
}

/// What an old node reads that must be there for it to stand: bodies, sketches, datums and components, each by its
/// old id.
#[derive(Default)]
struct Reads {
    bodies: Vec<u64>,
    sketches: Vec<u64>,
    planes: Vec<u64>,
    axes: Vec<u64>,
    components: Vec<u64>,
    records: Vec<u64>,
}

/// What an old node reads.
fn reads(kind: &OldKind) -> Reads {
    let mut r = Reads::default();
    let mut body = |b: u64| {
        if b != 0 {
            r.bodies.push(b);
        }
    };
    match kind {
        OldKind::Sketch { sketch } | OldKind::Extrude { sketch, .. } => r.sketches.push(*sketch),
        OldKind::Plane { plane } => r.planes.push(*plane),
        OldKind::DatumPoint { point } => r.records.push(*point),
        OldKind::DatumAxis { axis } => r.axes.push(*axis),
        OldKind::Revolve { sketch, src, axis_datum, .. } => {
            body(*src);
            r.sketches.push(*sketch);
            r.axes.push(*axis_datum);
        }
        OldKind::Sweep { sketch, path_sketch, along, src, .. } => {
            body(*src);
            if let Some(along) = along {
                body(along.body);
            } else {
                r.sketches.push(*path_sketch);
            }
            r.sketches.push(*sketch);
        }
        OldKind::Loft { sketches, src, .. } => {
            body(*src);
            r.sketches.extend(sketches.iter().copied());
        }
        OldKind::Combine { src, sketch, .. } | OldKind::Hole { src, sketch, .. } => {
            body(*src);
            r.sketches.push(*sketch);
        }
        OldKind::CircularArray { src, axis, .. } => {
            body(*src);
            r.axes.push(*axis);
        }
        OldKind::SplitFace { src, datum, face, .. }
        | OldKind::SplitBody { src, datum, face, .. }
        | OldKind::Mirror { src, datum, face, .. } => {
            body(*src);
            match face {
                Some(face) => body(face.body),
                None => r.planes.push(*datum),
            }
        }
        OldKind::Thicken { src, join, .. } => {
            body(*src);
            body(*join);
        }
        OldKind::SurfaceReplace { src, surface, .. } => {
            body(*src);
            body(*surface);
        }
        OldKind::Trim { src, tool, .. } => {
            body(*src);
            body(*tool);
        }
        OldKind::Stitch { parts, .. } => parts.iter().for_each(|p| body(*p)),
        OldKind::BodyBoolean { a, b, .. } => {
            body(*a);
            body(*b);
        }
        OldKind::MirrorPart { src_comp, .. } | OldKind::PartInstance { src_comp, .. } => r.components.push(*src_comp),
        OldKind::ComponentPattern { src, copies, .. } => {
            r.components.push(*src);
            r.components.extend(copies.iter().copied());
        }
        OldKind::Fillet { src, .. }
        | OldKind::Patch { src, .. }
        | OldKind::MeshSolid { src, .. }
        | OldKind::MeshRecognised { src, .. }
        | OldKind::FaceCopy { src, .. }
        | OldKind::OffsetSurface { src, .. }
        | OldKind::Chamfer { src, .. }
        | OldKind::Shell { src, .. }
        | OldKind::Draft { src, .. }
        | OldKind::LinearArray { src, .. }
        | OldKind::Thread { src, .. }
        | OldKind::Auger { src, .. }
        | OldKind::RemoveFace { src, .. }
        | OldKind::PushFace { src, .. }
        | OldKind::Move { src, .. }
        | OldKind::Piece { src, .. } => body(*src),
        OldKind::Box3 { .. }
        | OldKind::Cylinder { .. }
        | OldKind::Sphere { .. }
        | OldKind::Cone { .. }
        | OldKind::Torus { .. }
        | OldKind::Prism { .. }
        | OldKind::Import { .. }
        | OldKind::MeshPiece { .. } => {}
    }
    r
}

/// Whether everything an old node reads is there.
fn stands(cx: &Ctx<'_>, kind: &OldKind) -> bool {
    let old = cx.old;
    let mut r = reads(kind);
    for list in [&mut r.sketches, &mut r.planes, &mut r.axes, &mut r.records, &mut r.components] {
        list.retain(|raw| *raw != 0);
    }
    r.bodies.iter().all(|b| cx.bodies.contains_key(b))
        && r.sketches.iter().all(|s| old.sketches.iter().any(|k| k.id == *s))
        && r.planes.iter().all(|p| old.planes.iter().any(|k| k.id == *p))
        && r.axes.iter().all(|a| old.datum_axes.iter().any(|k| k.id == *a))
        && r.records.iter().all(|p| old.datum_points.iter().any(|k| k.id == *p))
        && r.components.iter().all(|c| old.components.iter().any(|k| k.id == *c))
}

/// THE FIRST PASS: which nodes the step keeps, and the body every kept node makes, into [`Ctx::bodies`].
pub(crate) fn bodies(cx: &mut Ctx<'_>) -> Result<Kept, UpgradeRefusal> {
    let mut kept = BTreeSet::new();
    for node in &cx.old.timeline {
        if !stands(cx, &node.kind) {
            cx.left(LeftWhat::StepWithoutBody);
            continue;
        }
        if profile_of(&node.kind).is_some() && regions(cx.old, &node.kind).is_none_or(|r| r.is_empty()) {
            cx.left(LeftWhat::StepWithoutProfile);
            continue;
        }
        let part = part_of(cx, node);
        for (slot, body) in made(&node.kind).into_iter().enumerate() {
            let slot = u32::try_from(slot).map_err(|_| super::broken(node.id))?;
            let part = match &node.kind {
                OldKind::ComponentPattern { copies, .. } => {
                    copies.get(usize::try_from(slot).unwrap_or(usize::MAX)).copied().unwrap_or(part)
                }
                OldKind::Sketch { .. }
                | OldKind::Plane { .. }
                | OldKind::DatumPoint { .. }
                | OldKind::DatumAxis { .. }
                | OldKind::Extrude { .. }
                | OldKind::Revolve { .. }
                | OldKind::Sweep { .. }
                | OldKind::Loft { .. }
                | OldKind::Box3 { .. }
                | OldKind::Cylinder { .. }
                | OldKind::Sphere { .. }
                | OldKind::Combine { .. }
                | OldKind::Fillet { .. }
                | OldKind::Patch { .. }
                | OldKind::SurfaceReplace { .. }
                | OldKind::Trim { .. }
                | OldKind::Stitch { .. }
                | OldKind::MeshSolid { .. }
                | OldKind::MeshRecognised { .. }
                | OldKind::FaceCopy { .. }
                | OldKind::OffsetSurface { .. }
                | OldKind::Chamfer { .. }
                | OldKind::Cone { .. }
                | OldKind::Torus { .. }
                | OldKind::Prism { .. }
                | OldKind::Shell { .. }
                | OldKind::Draft { .. }
                | OldKind::LinearArray { .. }
                | OldKind::CircularArray { .. }
                | OldKind::MirrorPart { .. }
                | OldKind::Thicken { .. }
                | OldKind::SplitFace { .. }
                | OldKind::PartInstance { .. }
                | OldKind::Mirror { .. }
                | OldKind::Hole { .. }
                | OldKind::Thread { .. }
                | OldKind::Auger { .. }
                | OldKind::RemoveFace { .. }
                | OldKind::SplitBody { .. }
                | OldKind::PushFace { .. }
                | OldKind::Move { .. }
                | OldKind::Piece { .. }
                | OldKind::BodyBoolean { .. }
                | OldKind::Import { .. }
                | OldKind::MeshPiece { .. } => part,
            };
            cx.bodies.insert(body, BodyAt { node: node.id, slot, part });
        }
        kept.insert(node.id);
    }
    Ok(Kept { nodes: kept })
}

/// The sketch and the picked contours of an old profile operation.
pub(crate) struct ProfileOf<'k> {
    /// The sketch.
    pub(crate) sketch: u64,
    /// The contours picked; empty or 0 for the first closed one.
    pub(crate) profiles: &'k [u64],
    /// The contours picked as filled.
    pub(crate) fill: &'k [u64],
}

/// The profile of an old node that extrudes, revolves or sweeps regions of a sketch.
pub(crate) fn profile_of(kind: &OldKind) -> Option<ProfileOf<'_>> {
    const NONE: &[u64] = &[];
    match kind {
        OldKind::Extrude { sketch, profiles, fill, .. } | OldKind::Combine { sketch, profiles, fill, .. } => {
            Some(ProfileOf { sketch: *sketch, profiles, fill })
        }
        OldKind::Revolve { sketch, profiles, .. } | OldKind::Sweep { sketch, profiles, .. } => {
            Some(ProfileOf { sketch: *sketch, profiles, fill: NONE })
        }
        OldKind::Sketch { .. }
        | OldKind::Plane { .. }
        | OldKind::DatumPoint { .. }
        | OldKind::DatumAxis { .. }
        | OldKind::Loft { .. }
        | OldKind::Box3 { .. }
        | OldKind::Cylinder { .. }
        | OldKind::Sphere { .. }
        | OldKind::Fillet { .. }
        | OldKind::Patch { .. }
        | OldKind::SurfaceReplace { .. }
        | OldKind::Trim { .. }
        | OldKind::Stitch { .. }
        | OldKind::MeshSolid { .. }
        | OldKind::MeshRecognised { .. }
        | OldKind::FaceCopy { .. }
        | OldKind::OffsetSurface { .. }
        | OldKind::Chamfer { .. }
        | OldKind::Cone { .. }
        | OldKind::Torus { .. }
        | OldKind::Prism { .. }
        | OldKind::Shell { .. }
        | OldKind::Draft { .. }
        | OldKind::LinearArray { .. }
        | OldKind::CircularArray { .. }
        | OldKind::MirrorPart { .. }
        | OldKind::Thicken { .. }
        | OldKind::SplitFace { .. }
        | OldKind::PartInstance { .. }
        | OldKind::ComponentPattern { .. }
        | OldKind::Mirror { .. }
        | OldKind::Hole { .. }
        | OldKind::Thread { .. }
        | OldKind::Auger { .. }
        | OldKind::RemoveFace { .. }
        | OldKind::SplitBody { .. }
        | OldKind::PushFace { .. }
        | OldKind::Move { .. }
        | OldKind::Piece { .. }
        | OldKind::BodyBoolean { .. }
        | OldKind::Import { .. }
        | OldKind::MeshPiece { .. } => None,
    }
}

/// The sketches an old node reads its curves and points from.
pub(crate) fn sketches_read(kind: &OldKind) -> Vec<u64> {
    match kind {
        OldKind::Sketch { sketch }
        | OldKind::Extrude { sketch, .. }
        | OldKind::Revolve { sketch, .. }
        | OldKind::Combine { sketch, .. }
        | OldKind::Hole { sketch, .. } => vec![*sketch],
        OldKind::Sweep { sketch, path_sketch, .. } => vec![*sketch, *path_sketch],
        OldKind::Loft { sketches, .. } => sketches.clone(),
        OldKind::Plane { .. }
        | OldKind::DatumPoint { .. }
        | OldKind::DatumAxis { .. }
        | OldKind::Box3 { .. }
        | OldKind::Cylinder { .. }
        | OldKind::Sphere { .. }
        | OldKind::Fillet { .. }
        | OldKind::Patch { .. }
        | OldKind::SurfaceReplace { .. }
        | OldKind::Trim { .. }
        | OldKind::Stitch { .. }
        | OldKind::MeshSolid { .. }
        | OldKind::MeshRecognised { .. }
        | OldKind::FaceCopy { .. }
        | OldKind::OffsetSurface { .. }
        | OldKind::Chamfer { .. }
        | OldKind::Cone { .. }
        | OldKind::Torus { .. }
        | OldKind::Prism { .. }
        | OldKind::Shell { .. }
        | OldKind::Draft { .. }
        | OldKind::LinearArray { .. }
        | OldKind::CircularArray { .. }
        | OldKind::MirrorPart { .. }
        | OldKind::Thicken { .. }
        | OldKind::SplitFace { .. }
        | OldKind::PartInstance { .. }
        | OldKind::ComponentPattern { .. }
        | OldKind::Mirror { .. }
        | OldKind::Thread { .. }
        | OldKind::Auger { .. }
        | OldKind::RemoveFace { .. }
        | OldKind::SplitBody { .. }
        | OldKind::PushFace { .. }
        | OldKind::Move { .. }
        | OldKind::Piece { .. }
        | OldKind::BodyBoolean { .. }
        | OldKind::Import { .. }
        | OldKind::MeshPiece { .. } => Vec::new(),
    }
}

/// The closed contours of an old sketch a profile may take, in the sketch's order.
pub(crate) fn closed_contours(old: &OldDocument, sketch: u64) -> Vec<u64> {
    let Some(s) = old.sketches.iter().find(|s| s.id == sketch) else { return Vec::new() };
    let mine: BTreeSet<u64> = s.contour_ids.iter().copied().collect();
    let closed: BTreeSet<u64> = old
        .contour_ids
        .iter()
        .zip(&old.contours)
        .filter(|(cid, c)| mine.contains(cid) && c.closed && c.points.len() >= 3)
        .map(|(cid, _)| *cid)
        .collect();
    s.contour_ids.iter().copied().filter(|cid| closed.contains(cid)).collect()
}

/// THE REGIONS of an old profile operation as schema 2 picked them: the contours named and the ones filled, 0 or none
/// standing for the first closed contour of the sketch, ordered by id - the order the caps of the regions were named
/// in. `None` for a node with no profile; empty when the sketch has no closed contour left.
pub(crate) fn regions(old: &OldDocument, kind: &OldKind) -> Option<Vec<u64>> {
    let ProfileOf { sketch, profiles, fill } = profile_of(kind)?;
    let closed = closed_contours(old, sketch);
    let first = closed.first().copied();
    let mut picked: Vec<u64> = profiles
        .iter()
        .chain(fill)
        .filter_map(|p| if *p == 0 { first } else { Some(*p) })
        .filter(|p| closed.contains(p))
        .collect();
    if picked.is_empty() {
        picked.extend(first);
    }
    picked.sort_unstable();
    picked.dedup();
    Some(picked)
}

/// The bodies live in each part as the nodes converted so far leave them: the last one made, unconsumed, is the body
/// a tool meeting "the body of its part" meets.
#[derive(Default)]
pub(crate) struct Live {
    bodies: BTreeMap<u64, Vec<u64>>,
}

/// A tool of a node meeting an old body: the part the node stands in and the body it meets.
#[derive(Clone, Copy)]
pub(crate) struct Met {
    /// The part.
    pub(crate) part: u64,
    /// The body met.
    pub(crate) src: u64,
}

impl Live {
    /// The target of a tool of a node of `part` that meets old body `src`: the part body when `src` is it, the piece
    /// otherwise.
    pub(crate) fn target(&self, cx: &Ctx<'_>, met: Met) -> Result<Target, UpgradeRefusal> {
        let Met { part, src } = met;
        if self.bodies.get(&part).and_then(|b| b.last()) == Some(&src) {
            return Ok(Target::PartBody);
        }
        let at = cx.bodies.get(&src).ok_or_else(|| super::broken(src))?;
        Ok(Target::Piece(at.body_ref()?))
    }

    /// The old bodies a node consumed taken out, the ones it made put in, after it is converted to `kind`.
    fn step(&mut self, cx: &Ctx<'_>, node: &FeatureNode, kind: &FeatureKind) {
        let consumed: Vec<u64> = consumed(kind)
            .into_iter()
            .filter_map(|r| cx.bodies.iter().find(|(_, at)| at.node == r.node.raw() && at.slot == r.slot.index))
            .map(|(old, _)| *old)
            .collect();
        for list in self.bodies.values_mut() {
            list.retain(|b| !consumed.contains(b));
        }
        let part = part_of(cx, node);
        for body in made(&node.kind) {
            if cx.bodies.get(&body).is_some_and(|at| at.node == node.id && at.part == part) {
                self.bodies.entry(part).or_default().push(body);
            }
        }
    }
}

/// The bodies a node of schema 3 consumes, by the rule of the chain of the rebuild: a modifier its source, a boolean
/// of two bodies and a replacement both, a stitch every sheet, a thickening welded on the body it welds to.
fn consumed(kind: &FeatureKind) -> Vec<BodyRef> {
    match kind {
        FeatureKind::Fillet(f) => vec![f.source],
        FeatureKind::Chamfer(f) => vec![f.source],
        FeatureKind::Shell(f) => vec![f.source],
        FeatureKind::Draft(f) => vec![f.source],
        FeatureKind::Hole(f) => vec![f.source],
        FeatureKind::Thread(f) => vec![f.source],
        FeatureKind::Auger(f) => vec![f.source],
        FeatureKind::PushFace(f) => vec![f.source],
        FeatureKind::RemoveFace(f) => vec![f.source],
        FeatureKind::SplitFace(f) => vec![f.source],
        FeatureKind::SplitBody(f) => vec![f.source],
        FeatureKind::Mirror(f) => vec![f.source],
        FeatureKind::LinearArray(f) => vec![f.source],
        FeatureKind::CircularArray(f) => vec![f.source],
        FeatureKind::Move(f) => vec![f.source],
        FeatureKind::Piece(f) => vec![f.source],
        FeatureKind::MeshSolid(f) => vec![f.source],
        FeatureKind::MeshRecognised(f) => vec![f.source],
        FeatureKind::Thicken(f) => match f.join {
            qymcad_doc::ThickenJoin::Alone => Vec::new(),
            qymcad_doc::ThickenJoin::Into(join) => vec![join],
        },
        FeatureKind::SurfaceReplace(f) => vec![f.source, f.surface],
        FeatureKind::Stitch(f) => f.sheets.clone(),
        FeatureKind::Trim(f) => vec![f.sheet],
        FeatureKind::BodyBoolean(f) => vec![f.base, f.tool],
        FeatureKind::Prism(_)
        | FeatureKind::Revolve(_)
        | FeatureKind::Sweep(_)
        | FeatureKind::Loft(_)
        | FeatureKind::Primitive(_)
        | FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
        | FeatureKind::FaceCopy(_)
        | FeatureKind::OffsetSurface(_)
        | FeatureKind::Patch(_)
        | FeatureKind::MirrorPart(_)
        | FeatureKind::Instance(_)
        | FeatureKind::CompPattern(_)
        | FeatureKind::Import(_)
        | FeatureKind::MeshPiece(_) => Vec::new(),
    }
}

/// A combine target's body taken out of the live bodies as the chain takes it: the body a tool meets is consumed.
fn meet(live: &mut Live, cx: &Ctx<'_>, part: u64, kind: &FeatureKind) {
    let combine = match kind {
        FeatureKind::Prism(f) => Some(f.combine),
        FeatureKind::Revolve(f) => Some(f.combine),
        FeatureKind::Sweep(f) => Some(f.combine),
        FeatureKind::Primitive(f) => Some(f.combine),
        FeatureKind::Loft(f) => match f.result {
            qymcad_doc::LoftResult::Solid(combine) => Some(combine),
            qymcad_doc::LoftResult::Surface => None,
        },
        FeatureKind::Sketch(_)
        | FeatureKind::Plane(_)
        | FeatureKind::Point(_)
        | FeatureKind::Axis(_)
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
        | FeatureKind::MeshRecognised(_) => None,
    };
    let target = match combine {
        Some(qymcad_doc::Combine::Add(t) | qymcad_doc::Combine::Cut(t) | qymcad_doc::Combine::Intersect(t)) => t,
        Some(qymcad_doc::Combine::NewBody) | None => return,
    };
    let gone = match target {
        Target::PartBody => live.bodies.get(&part).and_then(|b| b.last().copied()),
        Target::Piece(piece) => cx
            .bodies
            .iter()
            .find(|(_, at)| at.node == piece.node.raw() && at.slot == piece.slot.index)
            .map(|(old, _)| *old),
    };
    if let Some(gone) = gone {
        for list in live.bodies.values_mut() {
            list.retain(|b| *b != gone);
        }
    }
}

/// THE SECOND PASS: every kept node as a node of schema 3, the holders the old timeline lacked, the rollback bar.
pub(crate) fn nodes(cx: &mut Ctx<'_>, kept: &Kept, sketches: &Sketches) -> Result<Built, UpgradeRefusal> {
    let old = cx.old;
    let mut order = Vec::new();
    let mut nodes = BTreeMap::new();
    let mut comp_patterns = BTreeMap::new();
    let mut live = Live::default();
    let mut ordinals: BTreeMap<FeatureCode, u32> = BTreeMap::new();
    let mut last_kept: BTreeMap<usize, Id<Node>> = BTreeMap::new();
    for (place, node) in old.timeline.iter().enumerate() {
        if !kept.nodes.contains(&node.id) {
            continue;
        }
        let part = part_of(cx, node);
        let kind = match super::feature::kind(cx, node, &live, sketches)? {
            Some(super::feature::Converted::Kind(kind)) => *kind,
            Some(super::feature::Converted::Pattern(pattern)) => {
                let kind = FeatureKind::CompPattern(pattern.id);
                comp_patterns.insert(pattern.id, *pattern);
                kind
            }
            None => continue,
        };
        meet(&mut live, cx, part, &kind);
        live.step(cx, node, &kind);
        let ordinal = ordinals.entry(kind.code()).or_insert(0);
        *ordinal = ordinal.saturating_add(1);
        let kind_name = match kind {
            FeatureKind::Sketch(_) => NameKind::Sketch,
            FeatureKind::Plane(_) => NameKind::Plane,
            FeatureKind::Point(_) => NameKind::Point,
            FeatureKind::Axis(_) => NameKind::Axis,
            FeatureKind::CompPattern(_) => NameKind::CompPattern,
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
            | FeatureKind::MeshRecognised(_) => NameKind::Operation,
        };
        // a sketch and a datum shared their id with their node in schema 2; schema 3 gives every record an id of its
        // own, so the node of one is given a new id and the record keeps the old (curves and faces are named by it)
        let holds_record = matches!(
            kind,
            FeatureKind::Sketch(_) | FeatureKind::Plane(_) | FeatureKind::Point(_) | FeatureKind::Axis(_)
        );
        let node_id: Id<Node> = if holds_record { cx.fresh()? } else { id(node.id)? };
        let made = Node {
            id: node_id,
            name: name_of(&node.name, kind_name, *ordinal),
            kind,
            part: id::<ComponentRec>(part)?,
            state: if node.suppressed { NodeState::Suppressed } else { NodeState::Active },
        };
        order.push(node_id);
        nodes.insert(node_id, made);
        last_kept.insert(place, node_id);
    }
    holders(cx, sketches, &mut order, &mut nodes)?;
    let bar = bar(old, &last_kept);
    Ok(Built { timeline: TimelineFile { order, nodes, bar }, comp_patterns })
}

/// Where the rollback bar stands: below the kept node the old bar stood below, or at the start or the end.
fn bar(old: &OldDocument, last_kept: &BTreeMap<usize, Id<Node>>) -> RollbackBar {
    let Some(built) = old.rollback.and_then(|n| usize::try_from(n).ok()) else { return RollbackBar::AtEnd };
    if built >= old.timeline.len() {
        return RollbackBar::AtEnd;
    }
    match last_kept.range(..built).next_back() {
        Some((_, node)) => RollbackBar::After(*node),
        None => RollbackBar::AtStart,
    }
}

/// A node holding every sketch and datum no kept node holds: put right before the first node that reads it, at the
/// end of the timeline when none does. Schema 3 keeps the order of building of a sketch and a datum by its node.
fn holders(
    cx: &mut Ctx<'_>,
    sketches: &Sketches,
    order: &mut Vec<Id<Node>>,
    nodes: &mut BTreeMap<Id<Node>, Node>,
) -> Result<(), UpgradeRefusal> {
    let held: BTreeSet<qymcad_doc::AnyId> = nodes.values().filter_map(|n| qymcad_doc::held_by(&n.kind)).collect();
    let mut wanted: Vec<FeatureKind> = Vec::new();
    for sketch in sketches.records.keys() {
        if !held.contains(&qymcad_doc::AnyId::Sketch(*sketch)) {
            wanted.push(FeatureKind::Sketch(*sketch));
        }
    }
    for plane in &cx.old.planes {
        let plane = id(plane.id)?;
        if !held.contains(&qymcad_doc::AnyId::Plane(plane)) {
            wanted.push(FeatureKind::Plane(plane));
        }
    }
    for point in &cx.old.datum_points {
        let point = id(point.id)?;
        if !held.contains(&qymcad_doc::AnyId::Point(point)) {
            wanted.push(FeatureKind::Point(point));
        }
    }
    for axis in &cx.old.datum_axes {
        let axis = id(axis.id)?;
        if !held.contains(&qymcad_doc::AnyId::Axis(axis)) {
            wanted.push(FeatureKind::Axis(axis));
        }
    }
    let root = id::<ComponentRec>(cx.root)?;
    for kind in wanted {
        let Some(holds) = qymcad_doc::held_by(&kind) else { continue };
        let reader = order.iter().position(|n| nodes.get(n).is_some_and(|node| reads_record(node, holds)));
        let part = reader.and_then(|at| order.get(at)).and_then(|n| nodes.get(n)).map_or(root, |n| n.part);
        let node_id: Id<Node> = cx.fresh()?;
        let name_kind = if matches!(kind, FeatureKind::Plane(_)) {
            NameKind::Plane
        } else if matches!(kind, FeatureKind::Point(_)) {
            NameKind::Point
        } else if matches!(kind, FeatureKind::Axis(_)) {
            NameKind::Axis
        } else {
            NameKind::Sketch
        };
        let made = Node { id: node_id, name: name_of("", name_kind, 1), kind, part, state: NodeState::Active };
        nodes.insert(node_id, made);
        match reader {
            Some(at) => order.insert(at, node_id),
            None => order.push(node_id),
        }
    }
    Ok(())
}

/// Whether `node` reads the record `record`.
fn reads_record(node: &Node, record: qymcad_doc::AnyId) -> bool {
    use qymcad_doc::Record;
    let mut refs = qymcad_doc::RefSet::new();
    node.refs(&mut refs);
    refs.ids().any(|held| held == record)
}
