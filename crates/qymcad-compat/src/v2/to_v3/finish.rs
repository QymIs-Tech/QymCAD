//! The kinds of node that change a body in place - fillet, chamfer, shell, draft, hole, thread, auger, push and remove
//! a face, thicken - each reading its body by the node that makes it and its faces and edges by references of schema 3.

use qymcad_curve2::thread::{Hand, ThreadSide, ThreadStandard};
use qymcad_doc::{
    AugerFeature, AugerSize, BodyRef, ByStandard, ChamferFeature, ChamferReference, ChamferSize, DraftFeature,
    FaceOfPair, FeatureKind, FilletFeature, FilletPartial, HelixRun, HoleFeature, HolePlace, HoleShape, HoleShift,
    LegOrder, Pull, PushFaceFeature, RemoveFaceFeature, ShellFeature, ShellSide, ThickenFeature, ThickenJoin,
    ThreadFeature, ThreadPitch, ThreadSize, TopoRef, VertexRadius,
};

use super::super::old::feature::{
    AugerSpec, ChamferMode, FeatureKind as OldKind, FeatureNode, ShellSide as OldShellSide,
    ThreadStandard as OldStandard,
};
use super::super::old::names::Ref;
use super::topo::{Picks, Print, RefOf, seen};
use super::{Ctx, broken, id};
use crate::refusal::UpgradeRefusal;

/// An old node and the old body whose faces its reference picks.
#[derive(Clone, Copy)]
pub(crate) struct FacesAt {
    /// The node.
    pub(crate) node: u64,
    /// The body.
    pub(crate) body: u64,
}

impl Ctx<'_> {
    /// The body of schema 3 old body `src` is.
    pub(crate) fn body(&self, src: u64) -> Result<BodyRef, UpgradeRefusal> {
        self.bodies.get(&src).ok_or_else(|| broken(src))?.body_ref()
    }

    /// An old reference of node `node` as a reference of schema 3.
    pub(crate) fn topo(&mut self, node: u64, reference: &Ref) -> Result<TopoRef, UpgradeRefusal> {
        let old = self.old;
        RefOf { node, hint: None, names: &mut self.names, picks: Picks::Any }.topo(old, reference)
    }

    /// An old reference of node `node` to faces of the old body `body`: a positional number names a cap of the
    /// extrusion the body is ([`super::topo::Names::positional_cap`]).
    pub(crate) fn faces_of(&mut self, at: FacesAt, reference: &Ref) -> Result<TopoRef, UpgradeRefusal> {
        let old = self.old;
        let picks = Picks::FacesOf { body: at.body };
        RefOf { node: at.node, hint: None, names: &mut self.names, picks }.topo(old, reference)
    }

    /// A reference of node `node` to the one element picked as `desc`.
    pub(crate) fn one(&mut self, node: u64, desc: u32) -> TopoRef {
        let old = self.old;
        RefOf { node, hint: None, names: &mut self.names, picks: Picks::Any }.one(old, desc)
    }
}

/// The kind of schema 3 an old node that changes a body in place is.
pub(crate) fn kind(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<Option<FeatureKind>, UpgradeRefusal> {
    let n = node.id;
    Ok(Some(match &node.kind {
        OldKind::Fillet { .. } | OldKind::Chamfer { .. } => blend(cx, node)?,
        OldKind::Shell { src, thickness, faces, side, .. } => FeatureKind::Shell(ShellFeature {
            reach: qymcad_doc::EdgeReach::PickedOnly,
            source: cx.body(*src)?,
            open: cx.faces_of(FacesAt { node: n, body: *src }, faces)?,
            thickness: cx.value(n, "thickness", *thickness),
            side: match side {
                OldShellSide::Inward => ShellSide::Inward,
                OldShellSide::Outward => ShellSide::Outward,
                OldShellSide::Centred => ShellSide::Centred,
            },
        }),
        OldKind::Draft { src, faces, neutral, angle, flip, .. } => FeatureKind::Draft(DraftFeature {
            source: cx.body(*src)?,
            faces: cx.faces_of(FacesAt { node: n, body: *src }, faces)?,
            neutral: cx.faces_of(FacesAt { node: n, body: *src }, neutral)?,
            angle: cx.value(n, "angle", *angle),
            pull: if *flip { Pull::AgainstNormal } else { Pull::AlongNormal },
        }),
        OldKind::Hole { .. } => hole(cx, node)?,
        OldKind::Thread { .. } => thread(cx, node)?,
        OldKind::Auger { src, edge, spec, length, lead_in, lead_out, .. } => {
            let rim = cx.one(n, *edge);
            let run = run(cx, n, &Run { length: *length, lead_in: *lead_in, lead_out: *lead_out });
            FeatureKind::Auger(AugerFeature { source: cx.body(*src)?, rim, size: auger(cx, n, spec), run })
        }
        OldKind::PushFace { src, face, dist, .. } => FeatureKind::PushFace(PushFaceFeature {
            source: cx.body(*src)?,
            face: cx.faces_of(FacesAt { node: n, body: *src }, face)?,
            distance: cx.value(n, "dist", *dist),
        }),
        OldKind::RemoveFace { src, faces, .. } => {
            let source = cx.body(*src)?;
            let faces = cx.faces_of(FacesAt { node: n, body: *src }, faces)?;
            FeatureKind::RemoveFace(RemoveFaceFeature { source, faces })
        }
        OldKind::Thicken { src, face, thickness, join, .. } => FeatureKind::Thicken(ThickenFeature {
            source: cx.body(*src)?,
            face: cx.one(n, *face),
            // schema 2 kept the side of the plate as the sign of its thickness, as schema 3 does
            thickness: cx.value(n, "thickness", *thickness),
            join: if *join == 0 { ThickenJoin::Alone } else { ThickenJoin::Into(cx.body(*join)?) },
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
        | OldKind::Patch { .. }
        | OldKind::SurfaceReplace { .. }
        | OldKind::Trim { .. }
        | OldKind::Stitch { .. }
        | OldKind::MeshSolid { .. }
        | OldKind::MeshRecognised { .. }
        | OldKind::FaceCopy { .. }
        | OldKind::OffsetSurface { .. }
        | OldKind::Cone { .. }
        | OldKind::Torus { .. }
        | OldKind::Prism { .. }
        | OldKind::LinearArray { .. }
        | OldKind::CircularArray { .. }
        | OldKind::MirrorPart { .. }
        | OldKind::SplitFace { .. }
        | OldKind::PartInstance { .. }
        | OldKind::ComponentPattern { .. }
        | OldKind::Mirror { .. }
        | OldKind::SplitBody { .. }
        | OldKind::Move { .. }
        | OldKind::Piece { .. }
        | OldKind::BodyBoolean { .. }
        | OldKind::Import { .. }
        | OldKind::MeshPiece { .. } => return Ok(None),
    }))
}

/// A fillet or a chamfer.
fn blend(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<FeatureKind, UpgradeRefusal> {
    let n = node.id;
    Ok(match &node.kind {
        OldKind::Fillet { src, radius, edges, at_vertices, .. } => {
            let mut vertices = Vec::with_capacity(at_vertices.len());
            for at in at_vertices {
                vertices.push(VertexRadius {
                    vertex: cx.topo(n, &at.vertex)?,
                    radius: qymcad_doc::Value::literal(at.radius),
                });
            }
            FeatureKind::Fillet(FilletFeature {
                legs: qymcad_doc::FilletLegs::Equal,
                counted_from: Vec::new(),
                edge_spans: Vec::new(),
                partial: FilletPartial::Whole,
                source: cx.body(*src)?,
                edges: cx.topo(n, edges)?,
                radius: cx.value(n, "radius", *radius),
                at_vertices: vertices,
                edge_radii: Vec::new(),
                along: Vec::new(),
                transition: qymcad_doc::FilletTransition::Smooth,
                reach: qymcad_doc::EdgeReach::TangentChain,
                corner: qymcad_doc::FilletCorner::Ball,
                by: qymcad_doc::FilletBy::Radius,
                section: qymcad_doc::FilletSection::Circular,
                tangency: qymcad_doc::Value::literal(1.0),
                overflow: qymcad_doc::BlendOverflow::KeepEdge,
            })
        }
        OldKind::Chamfer { src, dist, edges, mode, d2, flip, ref_face, .. } => {
            let distance = cx.value(n, "dist", *dist);
            let size = match mode {
                ChamferMode::Symmetric => ChamferSize::Symmetric { distance },
                ChamferMode::TwoDist => ChamferSize::TwoDistances { first: distance, second: cx.value(n, "d2", *d2) },
                ChamferMode::DistAngle => ChamferSize::DistanceAngle { distance, angle: cx.value(n, "d2", *d2) },
            };
            let face = if *ref_face == 0 { None } else { Some(cx.one(n, *ref_face)) };
            // The released program took the face of an edge first in the walk of its body; the file holds no walk
            // order of the faces at an edge, so a side named with no face chosen keeps that order (a chamfer of
            // 10 x 30 on a short face laid the other way round is no chamfer at all), and a face picked by hand is
            // carried as the face itself.
            let otherwise = if *flip { FaceOfPair::Second } else { FaceOfPair::First };
            let order = if *ref_face == 0 { LegOrder::Walk } else { LegOrder::Axes };
            FeatureKind::Chamfer(ChamferFeature {
                source: cx.body(*src)?,
                edges: cx.topo(n, edges)?,
                size,
                reference: ChamferReference { face, otherwise, order, turned: Vec::new() },
                reach: qymcad_doc::EdgeReach::TangentChain,
                corner: qymcad_doc::ChamferCorner::Flat,
                overflow: qymcad_doc::BlendOverflow::KeepEdge,
                edge_sizes: Vec::new(),
                partial: FilletPartial::Whole,
                edge_spans: Vec::new(),
                counted_from: Vec::new(),
            })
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
        | OldKind::Patch { .. }
        | OldKind::SurfaceReplace { .. }
        | OldKind::Trim { .. }
        | OldKind::Stitch { .. }
        | OldKind::MeshSolid { .. }
        | OldKind::MeshRecognised { .. }
        | OldKind::FaceCopy { .. }
        | OldKind::OffsetSurface { .. }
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
        | OldKind::MeshPiece { .. } => return Err(broken(n)),
    })
}

/// A hole on a face, or holes at the points of a sketch.
fn hole(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<FeatureKind, UpgradeRefusal> {
    let OldKind::Hole { src, face, point, normal, diameter, depth, kind, dia2, depth2, sketch, flip, shift, .. } =
        &node.kind
    else {
        return Err(broken(node.id));
    };
    let n = node.id;
    let place = if *sketch == 0 {
        let old = cx.old;
        let face =
            RefOf { node: n, hint: seen(Print { at: point, way: normal }), names: &mut cx.names, picks: Picks::Any }
                .topo(old, face)?;
        let shift = HoleShift { u: cx.value(n, "off_u", shift.u), v: cx.value(n, "off_v", shift.v) };
        HolePlace::Face { face, shift }
    } else {
        HolePlace::SketchPoints {
            sketch: id(*sketch)?,
            pull: if *flip { Pull::AgainstNormal } else { Pull::AlongNormal },
        }
    };
    let shape = match kind {
        1 => HoleShape::Counterbore { diameter: cx.value(n, "dia2", *dia2), depth: cx.value(n, "depth2", *depth2) },
        2 => HoleShape::Countersink { diameter: cx.value(n, "dia2", *dia2), depth: cx.value(n, "depth2", *depth2) },
        _ => HoleShape::Simple,
    };
    Ok(FeatureKind::Hole(HoleFeature {
        source: cx.body(*src)?,
        place,
        diameter: cx.value(n, "diameter", *diameter),
        depth: cx.value(n, "depth", *depth),
        shape,
    }))
}

/// How far a helix runs, as the file kept it.
struct Run {
    length: f64,
    lead_in: f64,
    lead_out: f64,
}

/// The run of a thread or an auger.
fn run(cx: &mut Ctx<'_>, n: u64, run: &Run) -> HelixRun {
    HelixRun {
        length: cx.value(n, "length", run.length),
        lead_in: cx.value(n, "lead_in", run.lead_in),
        lead_out: cx.value(n, "lead_out", run.lead_out),
    }
}

/// A size the standard gives unless the file set one: a number kept, or a formula for it.
fn by_standard(cx: &mut Ctx<'_>, n: u64, key: &str, set: Option<f64>) -> ByStandard {
    match (cx.formula(n, key), set) {
        (Some(value), _) => ByStandard::Given(value),
        (None, Some(number)) => ByStandard::Given(qymcad_doc::Value::literal(number)),
        (None, None) => ByStandard::Standard,
    }
}

/// A thread.
fn thread(cx: &mut Ctx<'_>, node: &FeatureNode) -> Result<FeatureKind, UpgradeRefusal> {
    let OldKind::Thread { src, edge, spec, length, lead_in, lead_out, .. } = &node.kind else {
        return Err(broken(node.id));
    };
    let n = node.id;
    let standard = match spec.standard {
        OldStandard::MetricIso => ThreadStandard::MetricIso,
        OldStandard::TrapezoidalTr => ThreadStandard::TrapezoidalTr,
        OldStandard::Acme => ThreadStandard::Acme,
        OldStandard::RoundRd => ThreadStandard::RoundRd,
        OldStandard::Buttress => ThreadStandard::Buttress,
        OldStandard::Custom => ThreadStandard::Custom,
    };
    let pitch = match cx.formula(n, "pitch") {
        Some(value) => ThreadPitch::Given(value),
        None if spec.pitch > 0.0 => ThreadPitch::Given(qymcad_doc::Value::literal(spec.pitch)),
        None => ThreadPitch::Standard,
    };
    let depth = by_standard(cx, n, "depth", (spec.custom_depth > 0.0).then_some(spec.custom_depth));
    let size = ThreadSize {
        standard,
        nominal: cx.value(n, "nominal", spec.nominal_d),
        pitch,
        fit: cx.value(n, "fit", spec.fit),
        crest_radius: by_standard(cx, n, "crest_r", spec.crest_r),
        root_radius: by_standard(cx, n, "root_r", spec.root_r),
        profile_angle: cx.value(n, "angle", spec.custom_angle),
        depth,
        starts: cx.value(n, "starts", f64::from(spec.starts.max(1))),
        hand: if spec.left { Hand::Left } else { Hand::Right },
        side: if spec.internal { ThreadSide::Internal } else { ThreadSide::External },
    };
    let rim = cx.one(n, *edge);
    let run = run(cx, n, &Run { length: *length, lead_in: *lead_in, lead_out: *lead_out });
    Ok(FeatureKind::Thread(ThreadFeature { source: cx.body(*src)?, rim, size, run }))
}

/// The size of an auger: its shaft is read off its rim, so the shaft diameter the file kept is not carried.
fn auger(cx: &mut Ctx<'_>, n: u64, spec: &AugerSpec) -> AugerSize {
    AugerSize {
        pitch: cx.value(n, "pitch", spec.pitch),
        outer_diameter: cx.value(n, "outer", spec.outer_d),
        flight_thickness: cx.value(n, "thickness", spec.thickness),
        edge_radius: cx.value(n, "edge_r", spec.edge_r),
        starts: cx.value(n, "starts", f64::from(spec.starts.max(1))),
        hand: if spec.left { Hand::Left } else { Hand::Right },
    }
}
