//! The kinds of node that make a body from a profile or from nothing - the extrusion, the cut or boss by extrusion,
//! the revolve, the sweep, the loft and the primitives - and the dispatch of every old kind to its module.
//!
//! Schema 2 had an extrusion making a new body and a "combine" cutting, adding or intersecting with a body by
//! extrusion; schema 3 has one prism whose [`Combine`] says which. A tool that made a body of its own makes a new body;
//! a tool that met a body meets the body of its part when it met the body the part ends in, and the piece otherwise.

use qymcad_doc::{
    Axis2, Combine, CompPatternRec, ContourRec, EdgePath, Extent, FeatureKind, Id, LoftFeature, LoftResult, LoftWalls,
    PrimitiveFeature, PrimitiveShape, PrismFeature, RevolveAxis, RevolveFeature, Sides, SweepFeature, SweepPath, Turn,
    Way,
};

use qymcad_math::Placement;

use super::super::old::feature::{Extent as OldExtent, FeatureKind as OldKind, FeatureNode, Reach};
use super::sketch::Sketches;
use super::timeline::{Live, closed_contours, part_of, regions};
use super::topo::{Picks, RefOf};
use super::{Ctx, id};
use crate::refusal::UpgradeRefusal;

/// A node converted: a kind, or a pattern of components with the record its node holds.
pub(crate) enum Converted {
    /// The kind of the node.
    Kind(Box<FeatureKind>),
    /// A pattern of components: its record; the node holds it.
    Pattern(Box<CompPatternRec>),
}

/// The kind of schema 3 an old node is; `None` when it cannot be stated (it is counted left out where it is found).
pub(crate) fn kind(
    cx: &mut Ctx<'_>,
    node: &FeatureNode,
    live: &Live,
    sketches: &Sketches,
) -> Result<Option<Converted>, UpgradeRefusal> {
    let made = match &node.kind {
        OldKind::Sketch { sketch } => Some(FeatureKind::Sketch(id(*sketch)?)),
        OldKind::Plane { plane } => Some(FeatureKind::Plane(id(*plane)?)),
        OldKind::DatumPoint { point } => Some(FeatureKind::Point(id(*point)?)),
        OldKind::DatumAxis { axis } => Some(FeatureKind::Axis(id(*axis)?)),
        OldKind::Extrude { .. } | OldKind::Combine { .. } => prism(cx, node, live, sketches)?,
        OldKind::Revolve { .. } => revolve(cx, node, live, sketches)?,
        OldKind::Sweep { .. } => sweep(cx, node, live, sketches)?,
        OldKind::Loft { .. } => loft(cx, node, live, sketches)?,
        OldKind::Box3 { .. }
        | OldKind::Cylinder { .. }
        | OldKind::Sphere { .. }
        | OldKind::Cone { .. }
        | OldKind::Torus { .. }
        | OldKind::Prism { .. } => primitive(cx, node),
        OldKind::Fillet { .. }
        | OldKind::Chamfer { .. }
        | OldKind::Shell { .. }
        | OldKind::Draft { .. }
        | OldKind::Hole { .. }
        | OldKind::Thread { .. }
        | OldKind::Auger { .. }
        | OldKind::PushFace { .. }
        | OldKind::RemoveFace { .. }
        | OldKind::Thicken { .. } => super::finish::kind(cx, node)?,
        OldKind::ComponentPattern { .. } => {
            return Ok(super::assembly::comp_pattern(cx, node)?.map(|p| Converted::Pattern(Box::new(p))));
        }
        OldKind::Patch { .. }
        | OldKind::SurfaceReplace { .. }
        | OldKind::Trim { .. }
        | OldKind::Stitch { .. }
        | OldKind::MeshSolid { .. }
        | OldKind::MeshRecognised { .. }
        | OldKind::FaceCopy { .. }
        | OldKind::OffsetSurface { .. }
        | OldKind::LinearArray { .. }
        | OldKind::CircularArray { .. }
        | OldKind::MirrorPart { .. }
        | OldKind::SplitFace { .. }
        | OldKind::PartInstance { .. }
        | OldKind::Mirror { .. }
        | OldKind::SplitBody { .. }
        | OldKind::Move { .. }
        | OldKind::Piece { .. }
        | OldKind::BodyBoolean { .. }
        | OldKind::Import { .. }
        | OldKind::MeshPiece { .. } => super::copies::kind(cx, node)?,
    };
    Ok(made.map(|kind| Converted::Kind(Box::new(kind))))
}

/// How an old tool with target body `src` (0 for none) and boolean `op` (0 cut, 1 add, 2 intersect) meets bodies.
fn combine(cx: &Ctx<'_>, live: &Live, node: &FeatureNode, src: u64, op: u8) -> Result<Combine, UpgradeRefusal> {
    if src == 0 {
        return Ok(Combine::NewBody);
    }
    let target = live.target(cx, super::timeline::Met { part: part_of(cx, node), src })?;
    Ok(match op {
        0 => Combine::Cut(target),
        2 => Combine::Intersect(target),
        _ => Combine::Add(target),
    })
}

/// The contours of schema 3 the regions of an old profile operation are; `None` when one is not in its sketch.
fn profiles(node: &FeatureNode, cx: &Ctx<'_>, sketches: &Sketches) -> Option<Vec<Id<ContourRec>>> {
    let picked = regions(cx.old, &node.kind)?;
    picked.into_iter().map(|c| sketches.contour(c)).collect()
}

/// How far an old extrusion reaches from its plane: one side, both ways, two sides, through all. The side schema 2
/// kept as a flag (`reach` backward) is the sign of the length: the first side negated, the second side staying the
/// other side from it; through all, which has no number, keeps it as its side.
fn extent(cx: &mut Ctx<'_>, node: u64, reach: &Reach3) -> Extent {
    let backward = reach.extent.reach == Reach::Backward;
    if reach.extent.through {
        return match reach.extent.reach {
            Reach::BothWays => Extent::ThroughAllBothSides,
            Reach::Forward => Extent::ThroughAll { side: Sides::AlongNormal },
            Reach::Backward => Extent::ThroughAll { side: Sides::AgainstNormal },
        };
    }
    let height = reach.height.abs();
    let first = if backward { cx.negated(node, "height", height) } else { cx.value(node, "height", height) };
    match reach.extent.reach {
        Reach::BothWays => Extent::Symmetric { value: first },
        Reach::Forward | Reach::Backward if reach.down.abs() > 0.0 => {
            Extent::TwoSides { first, second: cx.value(node, "down", reach.down.abs()) }
        }
        Reach::Forward | Reach::Backward => Extent::Length { value: first },
    }
}

/// The numbers of an old extrusion's reach.
struct Reach3 {
    height: f64,
    down: f64,
    extent: OldExtent,
}

/// An extrusion or a cut, boss or intersection by extrusion.
fn prism(
    cx: &mut Ctx<'_>,
    node: &FeatureNode,
    live: &Live,
    sketches: &Sketches,
) -> Result<Option<FeatureKind>, UpgradeRefusal> {
    let (reach, src, op) = if let OldKind::Extrude { height, reach, down, .. } = &node.kind {
        (Reach3 { height: *height, down: *down, extent: OldExtent { through: false, reach: *reach } }, 0, 1)
    } else if let OldKind::Combine { src, height, op, extent, down, .. } = &node.kind {
        (Reach3 { height: *height, down: *down, extent: *extent }, *src, *op)
    } else {
        return Ok(None);
    };
    let Some(profiles) = profiles(node, cx, sketches) else { return Ok(None) };
    let combine = combine(cx, live, node, src, op)?;
    let extent = extent(cx, node.id, &reach);
    Ok(Some(FeatureKind::Prism(PrismFeature { faces: Vec::new(), profiles, extent, combine })))
}

/// A revolve.
fn revolve(
    cx: &mut Ctx<'_>,
    node: &FeatureNode,
    live: &Live,
    sketches: &Sketches,
) -> Result<Option<FeatureKind>, UpgradeRefusal> {
    let OldKind::Revolve { axis, angle, axis_datum, axis_line, reach, src, op, .. } = &node.kind else {
        return Ok(None);
    };
    let Some(profiles) = profiles(node, cx, sketches) else { return Ok(None) };
    let axis = if *axis_line != 0 && sketches.has_entity(*axis_line) {
        RevolveAxis::Line(id(*axis_line)?)
    } else if *axis_datum != 0 {
        RevolveAxis::Datum(id(*axis_datum)?)
    } else if *axis == 0 {
        RevolveAxis::Sketch(Axis2::X)
    } else {
        RevolveAxis::Sketch(Axis2::Y)
    };
    // the backward way schema 2 kept as a flag is the sign of the angle
    let turn = match reach {
        Reach::Forward => Turn { angle: cx.value(node.id, "angle", *angle), way: Way::OneWay },
        Reach::Backward => Turn { angle: cx.negated(node.id, "angle", *angle), way: Way::OneWay },
        Reach::BothWays => Turn { angle: cx.value(node.id, "angle", *angle), way: Way::BothWays },
    };
    let combine = combine(cx, live, node, *src, *op)?;
    Ok(Some(FeatureKind::Revolve(RevolveFeature { profiles, axis, turn, combine, faces: Vec::new() })))
}

/// A sweep.
fn sweep(
    cx: &mut Ctx<'_>,
    node: &FeatureNode,
    live: &Live,
    sketches: &Sketches,
) -> Result<Option<FeatureKind>, UpgradeRefusal> {
    let OldKind::Sweep { path_sketch, path, along, src, op, .. } = &node.kind else { return Ok(None) };
    let Some(profiles) = profiles(node, cx, sketches) else { return Ok(None) };
    let path = if let Some(along) = along {
        let Some(body) = cx.bodies.get(&along.body).copied() else { return Ok(None) };
        let old = cx.old;
        let edges =
            RefOf { node: node.id, hint: None, names: &mut cx.names, picks: Picks::Any }.topo(old, &along.edges)?;
        SweepPath::Edges(EdgePath { body: body.body_ref()?, edges })
    } else {
        let chosen = if *path != 0 { Some(*path) } else { path_contour(cx, *path_sketch) };
        let Some(contour) = chosen.and_then(|c| sketches.contour(c)) else { return Ok(None) };
        SweepPath::Contour(contour)
    };
    let combine = combine(cx, live, node, *src, *op)?;
    Ok(Some(FeatureKind::Sweep(SweepFeature { faces: Vec::new(), profiles, path, combine })))
}

/// The path schema 2 took for a sweep that named none: the first open contour of the path sketch, else its first.
fn path_contour(cx: &Ctx<'_>, sketch: u64) -> Option<u64> {
    let old = cx.old;
    let s = old.sketches.iter().find(|s| s.id == sketch)?;
    let contour = |cid: &u64| old.contour_ids.iter().position(|c| c == cid).and_then(|at| old.contours.get(at));
    let has_points = |cid: &&u64| contour(cid).is_some_and(|c| c.points.len() >= 2);
    let open = |cid: &&u64| has_points(cid) && contour(cid).is_some_and(|c| !c.closed);
    s.contour_ids.iter().find(open).or_else(|| s.contour_ids.iter().find(has_points)).copied()
}

/// A loft: one contour of each section sketch, 0 for its first closed one.
fn loft(
    cx: &mut Ctx<'_>,
    node: &FeatureNode,
    live: &Live,
    sketches: &Sketches,
) -> Result<Option<FeatureKind>, UpgradeRefusal> {
    let OldKind::Loft { sketches: sections, contours, ruled, src, op, surface, .. } = &node.kind else {
        return Ok(None);
    };
    let mut picked = Vec::with_capacity(sections.len());
    for (place, sketch) in sections.iter().enumerate() {
        let named = contours.get(place).copied().filter(|c| *c != 0);
        let chosen = named.or_else(|| {
            let closed = closed_contours(cx.old, *sketch);
            if *surface { path_contour(cx, *sketch) } else { closed.first().copied() }
        });
        let Some(contour) = chosen.and_then(|c| sketches.contour(c)) else { return Ok(None) };
        picked.push(contour);
    }
    let walls = if *ruled { LoftWalls::Ruled } else { LoftWalls::Smooth };
    let result = if *surface { LoftResult::Surface } else { LoftResult::Solid(combine(cx, live, node, *src, *op)?) };
    Ok(Some(FeatureKind::Loft(LoftFeature { sections: picked, face_sections: Vec::new(), walls, result, path: None })))
}

/// A primitive at the origin of its part, a body of its own.
fn primitive(cx: &mut Ctx<'_>, node: &FeatureNode) -> Option<FeatureKind> {
    let n = node.id;
    let shape = if let OldKind::Box3 { dx, dy, dz, .. } = &node.kind {
        PrimitiveShape::Box {
            width: cx.value(n, "dx", *dx),
            depth: cx.value(n, "dy", *dy),
            height: cx.value(n, "dz", *dz),
        }
    } else if let OldKind::Cylinder { r, h, .. } = &node.kind {
        PrimitiveShape::Cylinder { radius: cx.value(n, "r", *r), height: cx.value(n, "h", *h) }
    } else if let OldKind::Sphere { r, .. } = &node.kind {
        PrimitiveShape::Sphere { radius: cx.value(n, "r", *r) }
    } else if let OldKind::Cone { r1, r2, h, .. } = &node.kind {
        PrimitiveShape::Cone {
            radius: cx.value(n, "r1", *r1),
            top_radius: cx.value(n, "r2", *r2),
            height: cx.value(n, "h", *h),
        }
    } else if let OldKind::Torus { major, minor, .. } = &node.kind {
        PrimitiveShape::Torus { radius: cx.value(n, "major", *major), tube_radius: cx.value(n, "minor", *minor) }
    } else if let OldKind::Prism { r, n: sides, h, .. } = &node.kind {
        PrimitiveShape::Prism {
            radius: cx.value(n, "r", *r),
            sides: cx.value(n, "n", f64::from(*sides)),
            height: cx.value(n, "h", *h),
        }
    } else {
        return None;
    };
    Some(FeatureKind::Primitive(PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody }))
}
