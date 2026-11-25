//! The translators of the nodes that cut or weld a helix on a round face: a thread and an auger, and the rim and the
//! run they read.

use qymcad_curve2::thread::{
    AugerSpec, CustomProfile, Hand as CurveHand, Pitch, ThreadOnFace, ThreadSide, ThreadSpec, ThreadStandard, runs_past,
};
use qymcad_curve2::wire::encode_curves;
use qymcad_doc::{AugerFeature, ByStandard, FeatureField, Id, Node, Refusal, ThreadFeature, ThreadPitch, TopoRef};
use qymcad_kernel_port::{
    Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun, KernelRefusal, OpKind, RefusalReason, Work,
};
use qymcad_math::{AxisLine, Length, tol};
use qymcad_mesh::EdgeShape;
use qymcad_mesh::cylinders::{self, Around};
use qymcad_phrase::key;

use super::Asked;
use crate::ctx::{Ctx, carried, kernel_refusal, what};
use crate::{BodyKey, Found, RebuildRefusal};

/// The axis and radius of a circular rim, its axis turned along the cylinder of the rim's radius, the way the face it
/// bounds runs from it ([`qymcad_mesh::cylinders::analyse`]), so the helix runs along the material; towards the centre
/// of the body's box only where no cylinder of that radius is found. The centre of the box alone misleads where the
/// mass of the body lies past the rim (a boss on a flange, a collar under the thread): the helix ran into the air and
/// only the run-outs cut, rings at the end and a step below. The released rebuild took the same rule
/// (`axis_along_cylinder`).
fn rim(ctx: &Ctx<'_>, body: BodyKey, edge: &TopoRef) -> Result<Rim, Refusal> {
    let one = ctx.resolve_one(edge, body, what(key!("rebuild-what-rim")))?;
    let derived = ctx.body(body)?;
    let found = derived.built.edges().iter().find(|e| e.name == one.name);
    let Some(EdgeShape::Circular(circle)) = found.map(|e| e.shape) else {
        return Err(RebuildRefusal::EdgeNotRound.of_node(body.node));
    };
    let around =
        Around::Rim { axis: AxisLine { origin: circle.centre, direction: circle.axis }, radius: circle.radius };
    // the cylinder the rim bounds, read off the mesh as the released program read it: the way into the material and
    // how far the face runs from the rim, what a thread is held to run within
    let reading = cylinders::analyse(derived.built.mesh(), around).ok();
    let direction = reading.map_or_else(
        || {
            let inward = derived
                .built
                .mesh()
                .bounds()
                .centre()
                .is_none_or(|centre| (centre - circle.centre).dot(circle.axis.get()) >= 0.0);
            if inward { circle.axis } else { circle.axis.reversed() }
        },
        |reading| reading.along,
    );
    let axis = AxisLine { origin: circle.centre, direction };
    Ok(Rim { axis, radius: circle.radius, run: reading.map(|r| r.span), found: carried(&one.resolved) })
}

/// A circular rim read as a helix's axis, and the length of the cylinder it bounds.
struct Rim {
    axis: AxisLine,
    radius: Length,
    /// How far the cylinder the rim bounds runs from it along the axis; `None` for a rim no cylinder is read at.
    run: Option<Length>,
    found: Vec<Found>,
}

/// The run of a helix along its axis.
fn helix_run(ctx: &Ctx<'_>, node: Id<Node>) -> Result<HelixRun, Refusal> {
    Ok(HelixRun {
        length: ctx.length(node, FeatureField::Length)?,
        lead_in: ctx.length(node, FeatureField::LeadIn)?,
        lead_out: ctx.length(node, FeatureField::LeadOut)?,
    })
}

/// A HELIX NO LONGER THAN ITS FACE, as the released rebuild refused a thread past its cylinder: a thread and an
/// auger's flight alike, past the end it would hang in air.
///
/// # Errors
///
/// [`RefusalReason::ThreadLongerThanFace`] when `run` runs past the face `rim` bounds.
fn within_face(rim: &Rim, run: &HelixRun, node: Id<Node>) -> Result<(), Refusal> {
    match rim.run.filter(|face| runs_past(ThreadOnFace { length: run.length, face: *face })) {
        Some(face) => {
            let reason = RefusalReason::ThreadLongerThanFace { length: run.length, face };
            Err(kernel_refusal(KernelRefusal { op: OpKind::Helical, reason }, node))
        }
        None => Ok(()),
    }
}

/// The hand of a helix as the kernel reads it.
fn hand_of(hand: CurveHand) -> Hand {
    match hand {
        CurveHand::Right => Hand::Right,
        CurveHand::Left => Hand::Left,
    }
}

/// A size the standard gives unless the person set one.
fn by_standard(
    ctx: &Ctx<'_>,
    node: Id<Node>,
    size: &ByStandard,
    field: FeatureField,
) -> Result<Option<Length>, Refusal> {
    match size {
        ByStandard::Standard => Ok(None),
        ByStandard::Given(_) => ctx.length(node, field).map(Some),
    }
}

/// A thread cut on a cylinder or in a hole, its groove from the standard's formulas.
pub(super) fn thread(ctx: &Ctx<'_>, node: Id<Node>, f: &ThreadFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let rim = rim(ctx, body, &f.rim)?;
    let size = &f.size;
    let spec = ThreadSpec {
        standard: size.standard,
        nominal: ctx.length(node, FeatureField::Nominal)?,
        pitch: match size.pitch {
            ThreadPitch::Standard => Pitch::Standard,
            ThreadPitch::Given(_) => Pitch::Given(ctx.length(node, FeatureField::Pitch)?),
        },
        starts: ctx.count(node, FeatureField::Starts)?,
        hand: size.hand,
        side: size.side,
        fit: ctx.length(node, FeatureField::Fit)?,
        crest_radius: by_standard(ctx, node, &size.crest_radius, FeatureField::CrestRadius)?,
        root_radius: by_standard(ctx, node, &size.root_radius, FeatureField::RootRadius)?,
        custom: CustomProfile {
            depth: by_standard(ctx, node, &size.depth, FeatureField::ThreadDepth)?,
            angle: ctx.angle(node, FeatureField::ProfileAngle)?,
        },
    };
    let face = Length::mm(rim.radius.mm * 2.0);
    let geom = spec.geometry_in(Some(face));
    if !spec.fits_face(face) {
        let reason = RefusalReason::ThreadNotOfFace { nominal: spec.nominal, face };
        return Err(kernel_refusal(KernelRefusal { op: OpKind::Helical, reason }, node));
    }
    if spec.cut_too_deep(&geom, rim.radius) {
        let reason = RefusalReason::ThreadTooDeep {
            depth: geom.depth,
            radius: rim.radius,
            nominal: spec.nominal,
            pitch: geom.pitch,
        };
        return Err(kernel_refusal(KernelRefusal { op: OpKind::Helical, reason }, node));
    }
    let run = helix_run(ctx, node)?;
    within_face(&rim, &run, node)?;
    // A groove deeper than the pitch holds is built, not refused: its half-width is capped at 0.49 of the pitch and
    // the flanks meet short of the depth, as the released program built it (Filter-v2: pitch 5, depth 3.6 at 80 deg);
    // the tool says it on its plate. A clearance the groove has no room for moves the groove by the rest
    // (`crest_relief`), as released: M20 x 2.5 at 0.2 removes 645.9 mm^3 over 10 of a shaft of 20, 464.8 at 0.
    // The profile is laid from the face the rim lies on, not from the standard's stock: a hole of 34 for a thread of
    // minor 32.8 laid from the stock cut 26 % less (Filter-v2, 6847 -> 5067 mm^3). An ISO nut drilled under D1 is
    // cut from D1, where its groove begins.
    let surface = match (spec.side, spec.standard) {
        (ThreadSide::Internal, ThreadStandard::MetricIso) => Length::mm(rim.radius.mm.max(geom.minor.mm * 0.5)),
        (ThreadSide::Internal | ThreadSide::External, _) => rim.radius,
    };
    let work = Work::Helical(HelicalAsk {
        axis: rim.axis,
        radius: surface,
        profile: encode_curves(&geom.groove),
        pitch: HelixPitch { lead: geom.lead, starts: spec.starts, hand: hand_of(spec.hand) },
        run,
        kind: HelixKind::Groove,
        crest_relief: spec.radial_relief(),
    });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(rim.found))
}

/// An auger: a helical flight welded onto a shaft, the shaft's diameter taken from its rim.
pub(super) fn auger(ctx: &Ctx<'_>, node: Id<Node>, f: &AugerFeature) -> Result<Asked, Refusal> {
    let body = BodyKey::from(f.source);
    let rim = rim(ctx, body, &f.rim)?;
    let spec = AugerSpec {
        shaft: Length::mm(rim.radius.mm * 2.0),
        outer: ctx.length(node, FeatureField::OuterDiameter)?,
        pitch: ctx.length(node, FeatureField::Pitch)?,
        thickness: ctx.length(node, FeatureField::FlightThickness)?,
        starts: ctx.count(node, FeatureField::Starts)?,
        hand: f.size.hand,
        edge_radius: ctx.length(node, FeatureField::EdgeRadius)?,
    };
    if spec.outer.mm <= spec.shaft.mm + tol::PROFILE_WELD.mm {
        let reason = RefusalReason::AugerOuterNotAboveShaft { outer: spec.outer, shaft: spec.shaft };
        return Err(kernel_refusal(KernelRefusal { op: OpKind::Helical, reason }, node));
    }
    let run = helix_run(ctx, node)?;
    within_face(&rim, &run, node)?;
    let work = Work::Helical(HelicalAsk {
        axis: rim.axis,
        radius: rim.radius,
        profile: encode_curves(&spec.flight_profile()),
        pitch: HelixPitch { lead: spec.lead(), starts: spec.starts, hand: hand_of(spec.hand) },
        run,
        kind: HelixKind::Rib,
        crest_relief: Length::mm(0.0),
    });
    Ok(Asked::on(Some(ctx.held(body)?), work).found(rim.found))
}
