//! The kinds of node that copy, place, split or combine whole bodies, work on surfaces, or bring a body from a file:
//! arrays, mirrors, a rigid move, splits, booleans of two bodies, a piece made a part, the bodies a part takes from
//! another part, the surfaces, and the imports.

use qymcad_doc::{
    ArrayAxis, ArrayRow, BasePlane, BodyBooleanFeature, BodyOp, CircularArrayFeature, FaceCopyFeature, FeatureKind,
    FeaturePlane, ImportFeature, InstanceFeature, LinearArrayFeature, MeshPieceFeature, MeshRecognisedFeature,
    MeshSolidFeature, MirrorFeature, MirrorKeeps, MirrorPartFeature, MoveBy, MoveFeature, OffsetSurfaceFeature,
    PatchFeature, PatchMeeting, PieceFeature, RowStep, SourceItem, SplitBodyFeature, SplitFaceFeature, StitchFeature,
    SurfaceReplaceFeature, TrimFeature, XyzValues,
};
use qymcad_kernel_port::PieceCount;
use qymcad_math::Unit3;

use super::super::old::feature::{BodyFace, FeatureKind as OldKind, FeatureNode};
use super::topo::{Picks, Print, RefOf, point3, seen, unit3};
use super::{Ctx, broken, id};
use crate::refusal::UpgradeRefusal;

/// The kind of schema 3 an old node that copies, places, splits or combines bodies is.
pub(crate) fn kind(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<Option<FeatureKind>, UpgradeRefusal> {
    if let Some(made) = surfaces(cx, node)? {
        return Ok(Some(made));
    }
    let n = node.id;
    Ok(Some(match &node.kind {
        OldKind::LinearArray { .. } => linear_array(cx, node)?,
        OldKind::CircularArray { src, count, angle, axis, .. } => FeatureKind::CircularArray(CircularArrayFeature {
            keeps: qymcad_doc::ArrayKeeps::United,
            features: Vec::new(),
            source: cx.body(*src)?,
            count: cx.value(n, "count", f64::from((*count).max(1))),
            angle: cx.value(n, "angle", *angle),
            axis: if *axis == 0 { ArrayAxis::Part(qymcad_doc::Axis3::Z) } else { ArrayAxis::Datum(id(*axis)?) },
        }),
        OldKind::MirrorPart { src_comp, ln, .. } => FeatureKind::MirrorPart(MirrorPartFeature {
            source: id(*src_comp)?,
            normal: unit3(ln).unwrap_or(Unit3::Z),
            of: None,
            plane: None,
        }),
        OldKind::PartInstance { src_comp, .. } => FeatureKind::Instance(InstanceFeature { source: id(*src_comp)? }),
        OldKind::SplitFace { src, plane, datum, offset, face, .. } => FeatureKind::SplitFace(SplitFaceFeature {
            source: cx.body(*src)?,
            plane: feature_plane(cx, n, &Plane { world: *plane, datum: *datum, face: face.as_ref() })?,
            offset: cx.value(n, "offset", *offset),
        }),
        OldKind::SplitBody { src, plane, datum, offset, bodies, face } => FeatureKind::SplitBody(SplitBodyFeature {
            source: cx.body(*src)?,
            plane: feature_plane(cx, n, &Plane { world: *plane, datum: *datum, face: face.as_ref() })?,
            offset: cx.value(n, "offset", *offset),
            pieces: PieceCount::of(u32::try_from(bodies.len()).map_err(|_| broken(n))?),
        }),
        OldKind::Mirror { src, plane, keep, datum, face, .. } => FeatureKind::Mirror(MirrorFeature {
            source: cx.body(*src)?,
            features: Vec::new(),
            plane: feature_plane(cx, n, &Plane { world: *plane, datum: *datum, face: face.as_ref() })?,
            keeps: if *keep { MirrorKeeps::Both } else { MirrorKeeps::Image },
        }),
        OldKind::Move { src, mat, .. } => FeatureKind::Move(MoveFeature {
            source: cx.body(*src)?,
            by: move_by(cx, n, mat),
            keeps: qymcad_doc::MoveKeeps::Moved,
        }),
        OldKind::Piece { src, .. } => FeatureKind::Piece(PieceFeature { source: cx.body(*src)? }),
        OldKind::BodyBoolean { a, b, op, .. } => FeatureKind::BodyBoolean(BodyBooleanFeature {
            base: cx.body(*a)?,
            tool: cx.body(*b)?,
            op: match op {
                0 => BodyOp::Cut,
                2 => BodyOp::Intersect,
                _ => BodyOp::Union,
            },
            met: qymcad_doc::ToolMet::InPart,
        }),
        OldKind::Import { source, solid, scale, .. } => FeatureKind::Import(ImportFeature {
            source: id(*source)?,
            solid: SourceItem { index: *solid },
            scale: cx.value(n, "scale", *scale),
            face_colours: Vec::new(),
        }),
        OldKind::MeshPiece { source, piece, scale, .. } => FeatureKind::MeshPiece(MeshPieceFeature {
            source: id(*source)?,
            piece: SourceItem { index: *piece },
            scale: cx.value(n, "scale", *scale),
        }),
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
        | OldKind::Thicken { .. }
        | OldKind::ComponentPattern { .. }
        | OldKind::Hole { .. }
        | OldKind::Thread { .. }
        | OldKind::Auger { .. }
        | OldKind::RemoveFace { .. }
        | OldKind::PushFace { .. } => return Ok(None),
    }))
}

/// The kind of schema 3 an old node that works on surfaces is: a patch, a replacement of faces, a trim, a stitch, a mesh
/// made solid or recognised, a copy or an offset of faces; `None` for any other node.
fn surfaces(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<Option<FeatureKind>, UpgradeRefusal> {
    let n = node.id;
    Ok(Some(match &node.kind {
        OldKind::Patch { src, edges, tangent, .. } => FeatureKind::Patch(PatchFeature {
            source: cx.body(*src)?,
            edges: cx.topo(n, edges)?,
            meeting: if *tangent { PatchMeeting::Tangent } else { PatchMeeting::Touching },
        }),
        OldKind::SurfaceReplace { src, faces, surface, .. } => FeatureKind::SurfaceReplace(SurfaceReplaceFeature {
            source: cx.body(*src)?,
            faces: cx.topo(n, faces)?,
            surface: cx.body(*surface)?,
        }),
        OldKind::Trim { src, tool, keep, .. } => {
            FeatureKind::Trim(TrimFeature { sheet: cx.body(*src)?, tool: cx.body(*tool)?, keep: point3(keep) })
        }
        OldKind::Stitch { parts, tol, .. } => {
            let sheets = parts.iter().map(|p| cx.body(*p)).collect::<Result<Vec<_>, _>>()?;
            FeatureKind::Stitch(StitchFeature { sheets, tolerance: cx.value(n, "tol", *tol) })
        }
        OldKind::MeshSolid { src, simplify, .. } => FeatureKind::MeshSolid(MeshSolidFeature {
            source: cx.body(*src)?,
            simplify: cx.value(n, "simplify", *simplify),
        }),
        OldKind::MeshRecognised { src, tol, sharp, simplify, .. } => {
            FeatureKind::MeshRecognised(MeshRecognisedFeature {
                source: cx.body(*src)?,
                tolerance: cx.value(n, "tol", *tol),
                sharp: cx.value(n, "sharp", *sharp),
                simplify: cx.value(n, "simplify", *simplify),
            })
        }
        OldKind::FaceCopy { src, faces, .. } => {
            FeatureKind::FaceCopy(FaceCopyFeature { source: cx.body(*src)?, faces: cx.topo(n, faces)? })
        }
        OldKind::OffsetSurface { src, faces, dist, .. } => FeatureKind::OffsetSurface(OffsetSurfaceFeature {
            source: cx.body(*src)?,
            faces: cx.topo(n, faces)?,
            offset: cx.value(n, "dist", *dist),
        }),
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
        | OldKind::MeshPiece { .. } => return Ok(None),
    }))
}

/// A linear array: up to three directions, a count of none meaning the direction is unused.
fn linear_array(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<FeatureKind, UpgradeRefusal> {
    let OldKind::LinearArray { src, dx, dy, dz, count, dx2, dy2, dz2, count2, dx3, dy3, dz3, count3, .. } = &node.kind
    else {
        return Err(broken(node.id));
    };
    let n = node.id;
    let mut row = |keys: [&str; 4], numbers: [f64; 3], count: u32| ArrayRow {
        count: cx.value(n, keys[3], f64::from(count.max(1))),
        step: RowStep::Vector(XyzValues {
            x: cx.value(n, keys[0], numbers[0]),
            y: cx.value(n, keys[1], numbers[1]),
            z: cx.value(n, keys[2], numbers[2]),
        }),
    };
    let first = row(["dx", "dy", "dz", "count"], [*dx, *dy, *dz], *count);
    let second = row(["dx2", "dy2", "dz2", "count2"], [*dx2, *dy2, *dz2], *count2);
    let third = row(["dx3", "dy3", "dz3", "count3"], [*dx3, *dy3, *dz3], *count3);
    Ok(FeatureKind::LinearArray(LinearArrayFeature {
        keeps: qymcad_doc::ArrayKeeps::United,
        features: Vec::new(),
        source: cx.body(*src)?,
        first,
        second,
        third,
    }))
}

/// The plane an old split or mirror reads: a world plane by its number (0 XY, 1 XZ, 2 YZ), a datum, or a face.
struct Plane<'p> {
    world: u8,
    datum: u64,
    face: Option<&'p BodyFace>,
}

/// The plane of schema 3 an old split or mirror reads.
fn feature_plane(cx: &mut Ctx<'_>, n: u64, plane: &Plane<'_>) -> Result<FeaturePlane, UpgradeRefusal> {
    if let Some(face) = plane.face {
        let old = cx.old;
        let hint = seen(Print { at: &face.face.centroid, way: &face.face.normal });
        let mut refs = RefOf { node: n, hint, names: &mut cx.names, picks: Picks::Any };
        return Ok(FeaturePlane::Face(refs.one(old, face.face.id)));
    }
    if plane.datum != 0 {
        return Ok(FeaturePlane::Datum(id(plane.datum)?));
    }
    Ok(FeaturePlane::World(match plane.world {
        1 => BasePlane::Xz,
        2 => BasePlane::Yz,
        _ => BasePlane::Xy,
    }))
}

/// The six numbers of a rigid move from the 3x4 matrix schema 2 kept: the shift its last column, the turns about X,
/// then Y, then Z its rotation read as `Rz * Ry * Rx`, in degrees.
fn move_by(cx: &mut Ctx<'_>, n: u64, mat: &[f64; 12]) -> MoveBy {
    let about_y = (-mat[8]).clamp(-1.0, 1.0).asin();
    let about_x = mat[9].atan2(mat[10]);
    let about_z = mat[4].atan2(mat[0]);
    MoveBy {
        shift: XyzValues { x: cx.value(n, "dx", mat[3]), y: cx.value(n, "dy", mat[7]), z: cx.value(n, "dz", mat[11]) },
        turn: XyzValues {
            x: qymcad_doc::Value::literal(about_x.to_degrees()),
            y: qymcad_doc::Value::literal(about_y.to_degrees()),
            z: qymcad_doc::Value::literal(about_z.to_degrees()),
        },
    }
}
