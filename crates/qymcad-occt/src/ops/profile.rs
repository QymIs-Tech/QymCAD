//! The operations that sweep plane profiles and make primitives: prism, revolve, sweep, loft, primitive. Each builds
//! its tool alone, measures it, and combines it with the source by one boolean, so the door judges the intent against
//! the tool the person drew.

use qymcad_kernel_port::{
    Combine, FaceOn, InputBody, Joining, LoftAsk, LoftResult, NameId, Named, PrimitiveAsk, PrismAsk, PrismReach,
    RefusalReason, RevolveAsk, SolidIndex, SweepAsk, SweepPath, ToolEnds, Way,
};

use super::{Made, NamedList, OpCx, on_edges, on_faces, tool_volume};
use crate::bridge::{self, Combined, LoftMakes, PrismTool, ProfileSet, Refused, Shape, SweepLine, SweepTool};
use crate::memo::{Asked, MemoKey};
use qymcad_math::{Length, Placement};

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
        PrismReach::UpToFace { start, face, carry, way, crossing } => {
            let held = ocx.held(face.body, InputBody::Source)?;
            let moved = carried(ocx, held, carry)?;
            let body = moved.as_ref().unwrap_or(held);
            on_faces(ocx.cx, body, &[face.face], || {
                let reach = bridge::PrismReach::UpToFace { start, body, face: face.face, way, crossing };
                bridge::prism(ocx.cx, PrismTool { profiles: set, reach })
            })?
        }
        PrismReach::AlongFace { face, carry, depth } => along_face(ocx, set, AlongFace { face, carry, depth })?,
        PrismReach::UpToPlane { start, plane, way } => {
            let reach = bridge::PrismReach::UpToPlane { start, plane, way };
            bridge::prism(ocx.cx, PrismTool { profiles: set, reach })?
        }
    };
    combined(ocx, tool, ask.combine)
}

/// THE BODY OF A FACE A PRISM MEETS, WHERE ITS PART STANDS IN THE PRISM'S: a body of another part moved by `carry`, its
/// names kept so the face is found by its name; `None` for a body of the part built, met where it is.
fn carried(ocx: &OpCx<'_>, held: &Shape, carry: Placement) -> Result<Option<Shape>, Refused> {
    if carry == Placement::IDENTITY {
        return Ok(None);
    }
    Ok(Some(bridge::moved(ocx.cx, held, carry, bridge::MovedLabels::Kept)?))
}

/// A layer under a face a prism keeps: the face, where its body stands, how deep.
#[derive(Clone, Copy)]
struct AlongFace {
    face: FaceOn,
    carry: Placement,
    depth: Length,
}

/// THE TOOL OF A PRISM ALONG A FACE: the plate the face makes `depth` into its material (a negative thickness against
/// the face's outward normal), kept where the regions pushed through it both ways stand - the regions cut into a
/// layer that follows the face. A face of another part is met where that part stands in this one.
fn along_face(ocx: &OpCx<'_>, set: ProfileSet<'_>, along: AlongFace) -> Result<Shape, Refused> {
    let held = ocx.held(along.face.body, InputBody::Source)?;
    let moved = carried(ocx, held, along.carry)?;
    let body = moved.as_ref().unwrap_or(held);
    let thickness = Length::mm(-along.depth.mm);
    let plate = on_faces(ocx.cx, body, &[along.face.face], || {
        bridge::thicken(ocx.cx, body, bridge::Plate { face: along.face.face, thickness, join: None })
    })?;
    let mut tool: Option<Shape> = None;
    for region in set.regions {
        let one = ProfileSet { plane: set.plane, regions: core::slice::from_ref(region) };
        let near = nearest_layer(ocx, one, &plate)?;
        tool = Some(match tool {
            None => near,
            Some(base) => bridge::boolean(ocx.cx, Combined { base: &base, tool: &near, joining: Joining::Add })?,
        });
    }
    tool.ok_or_else(|| Refused::of(RefusalReason::NoProfile, "prism/along-face"))
}

/// THE LAYER ONE REGION CUTS OUT OF A PLATE, ON THE SIDE OF THE SKETCH: the region pushed through the plate both ways
/// meets it wherever the face is crossed - a ball's plate on its top and on its bottom - and the piece nearest the
/// sketch plane is the one the face shows the sketch.
fn nearest_layer(ocx: &OpCx<'_>, one: ProfileSet<'_>, plate: &Shape) -> Result<Shape, Refused> {
    let reach = bridge::PrismReach::ThroughAll { way: Way::BothWays, against: plate };
    let column = bridge::prism(ocx.cx, PrismTool { profiles: one, reach })?;
    let met = bridge::boolean(ocx.cx, Combined { base: &column, tool: plate, joining: Joining::Intersect })?;
    let pieces = bridge::solids(ocx.cx, &met)?;
    if pieces.len() < 2 {
        return Ok(met);
    }
    let sketch = one.plane.plane();
    let mut nearest = qymcad_math::Best::least();
    for (at, piece) in pieces.iter().enumerate() {
        nearest.offer(sketch.depth(piece.centre).abs(), at);
    }
    let nearest = nearest.found().ok_or_else(|| Refused::fault("prism/along-face", "a plate met in no piece"))?;
    let index = u32::try_from(nearest).map_err(|_| Refused::fault("prism/along-face", "a piece past u32"))?;
    bridge::take_solid(ocx.cx, &met, SolidIndex { index })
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
    let tool = along_path(ocx, &ask.path, |path| bridge::sweep(ocx.cx, SweepTool { profiles: set, path }))?;
    combined(ocx, tool, ask.combine)
}

/// THE PATH A SWEEP OR A LOFT RUNS ALONG, handed to `work` as the bridge reads it: a sketch's chain as it is, edges
/// of a held body checked by their names ([`path_edges`]).
fn along_path<T>(
    ocx: &OpCx<'_>,
    path: &SweepPath,
    work: impl FnOnce(SweepLine<'_>) -> Result<T, Refused>,
) -> Result<T, Refused> {
    match path {
        SweepPath::Sketch { path } => work(SweepLine::Sketch(path)),
        SweepPath::Edges { body, edges } => {
            let held = ocx.held(*body, InputBody::PathBody)?;
            path_edges(ocx, held, edges, || work(SweepLine::Edges { body: held, edges }))
        }
    }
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
    let makes = LoftMakes::of(ask.result);
    let made = match &ask.path {
        None => bridge::loft(ocx.cx, &ask.sections, ask.walls, makes, None)?,
        Some(path) => along_path(ocx, path, |line| bridge::loft(ocx.cx, &ask.sections, ask.walls, makes, Some(line)))?,
    };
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
