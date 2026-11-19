//! The operations that sweep plane profiles and make primitives: prism, revolve, sweep, loft, primitive. Each builds
//! its tool alone, measures it, and combines it with the source by one boolean, so the door judges the intent against
//! the tool the person drew.

use qymcad_kernel_port::{
    Combine, InputBody, LoftAsk, LoftResult, NameId, Named, PrimitiveAsk, PrismAsk, PrismReach, RefusalReason,
    RevolveAsk, SweepAsk, SweepPath, ToolEnds,
};

use super::{Made, NamedList, OpCx, on_edges, on_faces, tool_volume};
use crate::bridge::{self, Combined, LoftMakes, PrismTool, ProfileSet, Refused, Shape, SweepLine, SweepTool};
use crate::memo::{Asked, MemoKey};

/// The tool combined with the source as asked: a new body is the tool itself.
fn combined(ocx: &OpCx<'_>, tool: Shape, combine: Combine) -> Result<Made, Refused> {
    let volume = tool_volume(ocx.cx, &tool)?;
    match combine.joining() {
        None => Ok(Made::with_tool(tool, volume)),
        Some(joining) => {
            let shape = bridge::boolean(ocx.cx, Combined { base: ocx.source()?, tool: &tool, joining })?;
            Ok(Made::with_tool(shape, volume))
        }
    }
}

/// A profile set with at least one region; none is no profile.
fn profiles(ask: &qymcad_kernel_port::Profiles) -> Result<ProfileSet<'_>, Refused> {
    if ask.regions.is_empty() {
        return Err(Refused::of(RefusalReason::NoProfile, "profile/regions"));
    }
    Ok(ProfileSet { plane: ask.plane, regions: &ask.regions })
}

/// A prism: the regions pushed along the normal of their plane.
pub(super) fn prism(ocx: &mut OpCx<'_>, ask: &PrismAsk) -> Result<Made, Refused> {
    let set = profiles(&ask.profiles)?;
    let tool = match ask.reach {
        PrismReach::Span(span) => {
            let cut_against = match span.ends {
                ToolEnds::Kept => None,
                ToolEnds::OneSidedCut => ocx.source,
            };
            let reach = bridge::PrismReach::Span { start: span.start, length: span.length, cut_against };
            bridge::prism(ocx.cx, PrismTool { profiles: set, reach })?
        }
        PrismReach::ThroughAll { way } => {
            let against = ocx.source()?;
            exact_box_known(ocx, against)?;
            let reach = bridge::PrismReach::ThroughAll { way, against };
            bridge::prism(ocx.cx, PrismTool { profiles: set, reach })?
        }
        PrismReach::UpToFace { start, face, way, crossing } => {
            let body = ocx.held(face.body, InputBody::Source)?;
            on_faces(ocx.cx, body, &[face.face], || {
                let reach = bridge::PrismReach::UpToFace { start, body, face: face.face, way, crossing };
                bridge::prism(ocx.cx, PrismTool { profiles: set, reach })
            })?
        }
        PrismReach::UpToPlane { start, plane, way } => {
            let reach = bridge::PrismReach::UpToPlane { start, plane, way };
            bridge::prism(ocx.cx, PrismTool { profiles: set, reach })?
        }
    };
    combined(ocx, tool, ask.combine)
}

/// THE EXACT BOX OF THE BODY A CUT THROUGH ALL READS, told to it from the session's memory where a body of the same blob
/// was boxed before, else asked of it (the bridge keeps it on the shape) and kept: the reach of the tool is the one
/// the exact box gives either way.
fn exact_box_known(ocx: &mut OpCx<'_>, body: &Shape) -> Result<(), Refused> {
    let key = MemoKey::of(ocx.cx, body, Asked::default().tag(EXACT_BOX))?;
    if let Some(exact) = ocx.memo.exact_box(&key) {
        return bridge::keep_exact_box(ocx.cx, body, exact);
    }
    let exact = bridge::bounds(ocx.cx, body, bridge::BoxMethod::Exact)?;
    ocx.memo.keep_box(key, exact);
    Ok(())
}

/// The tag of the key of an exact box in the session's memory.
const EXACT_BOX: u8 = 0xB0;

/// A revolve: the regions turned about an axis.
pub(super) fn revolve(ocx: &mut OpCx<'_>, ask: &RevolveAsk) -> Result<Made, Refused> {
    let tool = bridge::revolve(ocx.cx, profiles(&ask.profiles)?, ask.axis, ask.turn)?;
    combined(ocx, tool, ask.combine)
}

/// A sweep: the regions carried along a path.
pub(super) fn sweep(ocx: &mut OpCx<'_>, ask: &SweepAsk) -> Result<Made, Refused> {
    let set = profiles(&ask.profiles)?;
    let tool = match &ask.path {
        SweepPath::Sketch { path } => {
            bridge::sweep(ocx.cx, SweepTool { profiles: set, path: SweepLine::Sketch(path) })?
        }
        SweepPath::Edges { body, edges } => {
            let held = ocx.held(*body, InputBody::PathBody)?;
            path_edges(ocx, held, edges, || {
                bridge::sweep(ocx.cx, SweepTool { profiles: set, path: SweepLine::Edges { body: held, edges } })
            })?
        }
    };
    combined(ocx, tool, ask.combine)
}

/// The edges of a sweep path checked: none is a path that names nothing, all lost is `PathEdgesLost`, and the lost
/// names are filled into any refusal of `work`.
fn path_edges<T>(
    ocx: &OpCx<'_>,
    body: &Shape,
    edges: &[NameId],
    work: impl FnOnce() -> Result<T, Refused>,
) -> Result<T, Refused> {
    on_edges(ocx.cx, body, NamedList { names: edges, what: Named::PathEdges }, work).map_err(|refused| {
        if let RefusalReason::EdgesNotFound { lost, .. } = refused.reason() {
            refused.with_reason(RefusalReason::PathEdgesLost { lost })
        } else {
            refused
        }
    })
}

/// A loft through sections: a solid tool combined as asked, or a sheet of its own.
pub(super) fn loft(ocx: &mut OpCx<'_>, ask: &LoftAsk) -> Result<Made, Refused> {
    if ask.sections.len() < 2 {
        let given = qymcad_value::count32(ask.sections.len());
        return Err(Refused::of(RefusalReason::LoftNeedsTwoSections { given }, "loft/sections"));
    }
    let made = bridge::loft(ocx.cx, &ask.sections, ask.walls, LoftMakes::of(ask.result))?;
    match ask.result {
        LoftResult::Solid { combine } => combined(ocx, made, combine),
        LoftResult::Surface => Ok(Made::plain(made)),
    }
}

/// A primitive placed in the world.
pub(super) fn primitive(ocx: &mut OpCx<'_>, ask: &PrimitiveAsk) -> Result<Made, Refused> {
    let tool = bridge::primitive(ocx.cx, ask.shape, ask.placement)?;
    combined(ocx, tool, ask.combine)
}
