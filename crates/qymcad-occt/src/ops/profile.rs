//! The operations that sweep plane profiles and make primitives: prism, revolve, sweep, loft, primitive. Each builds
//! its tool alone, measures it, and combines it with the source by one boolean, so the door judges the intent against
//! the tool the person drew.

use qymcad_curve2::wire::ProfileWire;
use qymcad_kernel_port::{
    Combine, FaceOn, InputBody, Joining, LayerWalls, LoftAsk, LoftResult, NameId, Named, PrimitiveAsk, PrismAsk,
    PrismReach, RefusalReason, RevolveAsk, SolidIndex, SweepAsk, SweepPath, ToolEnds, Way,
};

use super::{Made, NamedList, OpCx, carried, on_edges, on_faces, tool_volume};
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
    let tool = match &ask.reach {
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
            let reach = bridge::PrismReach::ThroughAll { way: *way, against };
            bridge::prism(ocx.cx, PrismTool { profiles: set, reach })?
        }
        PrismReach::UpToFace { start, faces, carry, way, crossing } => {
            let held = ocx.held(faces.body, InputBody::Source)?;
            let moved = carried(ocx, held, *carry)?;
            let body = moved.as_ref().unwrap_or(held);
            on_faces(ocx.cx, body, &faces.faces, || {
                let reach = bridge::PrismReach::UpToFace {
                    start: *start,
                    body,
                    faces: &faces.faces,
                    way: *way,
                    crossing: *crossing,
                };
                bridge::prism(ocx.cx, PrismTool { profiles: set, reach })
            })?
        }
        PrismReach::AlongFace { face, carry, depth, walls } => {
            along_face(ocx, set, AlongFace { face: *face, carry: *carry, depth: *depth, walls: *walls })?
        }
        PrismReach::UpToPlane { start, plane, way } => {
            let reach = bridge::PrismReach::UpToPlane { start: *start, plane: *plane, way: *way };
            bridge::prism(ocx.cx, PrismTool { profiles: set, reach })?
        }
    };
    combined(ocx, tool, ask.combine)
}

/// A layer under a face a prism keeps: the face, where its body stands, how deep and which way its walls stand.
#[derive(Clone, Copy)]
struct AlongFace {
    face: FaceOn,
    carry: Placement,
    depth: Length,
    walls: LayerWalls,
}

/// THE TOOL OF A PRISM ALONG A FACE: the plates the face makes `depth` into its material (a negative thickness against
/// the face's outward normal), one for each sheet of it that looks one way along the push, less what of it another
/// sheet hides from the sketch, kept where the regions pushed through them both ways stand - the regions cut into a
/// layer that follows the face. Straight walls are the regions' own sides, the plates cut by them; walls normal to the
/// face are raised with the plates, the sheets cut by them first. A face of another part is met where that part stands
/// in this one. Reported behaviour: a contour wider than the hole of a tube, pushed 1 mm along its round, cut the tube
/// through.
fn along_face(ocx: &OpCx<'_>, set: ProfileSet<'_>, along: AlongFace) -> Result<Shape, Refused> {
    let held = ocx.held(along.face.body, InputBody::Source)?;
    let moved = carried(ocx, held, along.carry)?;
    let body = moved.as_ref().unwrap_or(held);
    let pieces = match along.walls {
        LayerWalls::Straight => straight_layers(ocx, body, set, along)?,
        LayerWalls::NormalToFace => normal_layers(ocx, body, set, along)?,
    };
    let mut tool: Option<Shape> = None;
    for one in pieces {
        tool = Some(match tool {
            None => one,
            Some(base) => bridge::boolean(ocx.cx, Combined { base: &base, tool: &one, joining: Joining::Add })?,
        });
    }
    tool.ok_or_else(|| Refused::of(RefusalReason::NothingInCommon, "prism/along-face"))
}

/// The pieces of the layers under the face `along` names of `body` that each region of `set` cuts out; a region that
/// meets none refuses the whole.
fn straight_layers(ocx: &OpCx<'_>, body: &Shape, set: ProfileSet<'_>, along: AlongFace) -> Result<Vec<Shape>, Refused> {
    let of = bridge::PlateOf::Parted { along: set.plane.normal(), from: set.plane.origin };
    let layers = layers_of(ocx, body, along, of)?;
    let mut pieces = Vec::new();
    for region in set.regions {
        let cut = cut_of(ocx, one_of(set, region), &layers)?;
        if cut.is_empty() {
            return Err(Refused::of(RefusalReason::NothingInCommon, "prism/along-face"));
        }
        pieces.extend(cut);
    }
    Ok(pieces)
}

/// The layers raised from what of the face `along` names of `body` stands within the regions of `set`.
fn normal_layers(ocx: &OpCx<'_>, body: &Shape, set: ProfileSet<'_>, along: AlongFace) -> Result<Vec<Shape>, Refused> {
    let columns = set.regions.iter().map(|region| column_through(ocx, one_of(set, region), body));
    let columns = columns.collect::<Result<Vec<Shape>, Refused>>()?;
    let of = bridge::PlateOf::Within { along: set.plane.normal(), from: set.plane.origin, columns: &columns };
    let layers = layers_of(ocx, body, along, of)?;
    // every region met the face, else the plates are refused: none of them left is a layer too deep for the face
    if layers.is_empty() { Err(Refused::of(RefusalReason::ThickenNotBuilt, "prism/along-face")) } else { Ok(layers) }
}

/// The one `region` of `set`, on its plane.
fn one_of<'a>(set: ProfileSet<'a>, region: &'a ProfileWire) -> ProfileSet<'a> {
    ProfileSet { plane: set.plane, regions: core::slice::from_ref(region) }
}

/// The layers under the face `along` names of `body`, raised from what `of` it says, each a solid of its own.
fn layers_of(ocx: &OpCx<'_>, body: &Shape, along: AlongFace, of: bridge::PlateOf<'_>) -> Result<Vec<Shape>, Refused> {
    let plate = bridge::Plate { face: along.face.face, thickness: Length::mm(-along.depth.mm), join: None, of };
    let plates = on_faces(ocx.cx, body, &[along.face.face], || bridge::thicken(ocx.cx, body, plate))?;
    let count = qymcad_value::count32(bridge::solids(ocx.cx, &plates)?.len());
    (0..count).map(|index| bridge::take_solid(ocx.cx, &plates, SolidIndex { index })).collect()
}

/// The regions of `one` pushed both ways through `against`.
fn column_through(ocx: &OpCx<'_>, one: ProfileSet<'_>, against: &Shape) -> Result<Shape, Refused> {
    let reach = bridge::PrismReach::ThroughAll { way: Way::BothWays, against };
    bridge::prism(ocx.cx, PrismTool { profiles: one, reach })
}

/// What the one region of `one`, pushed through both ways, cuts out of each of `layers` it meets.
fn cut_of(ocx: &OpCx<'_>, one: ProfileSet<'_>, layers: &[Shape]) -> Result<Vec<Shape>, Refused> {
    let mut cut = Vec::new();
    for layer in layers {
        let column = column_through(ocx, one, layer)?;
        let common = Combined { base: &column, tool: layer, joining: Joining::Intersect };
        match bridge::boolean(ocx.cx, common) {
            Ok(shape) => cut.push(shape),
            Err(refused) if refused.reason() == RefusalReason::NothingInCommon => {}
            Err(refused) => return Err(refused),
        }
    }
    Ok(cut)
}

/// THE EXACT BOX OF THE BODY A CUT THROUGH ALL READS, told to it from the session's memory where a body of the same
/// blob was boxed before, else asked of it (the bridge keeps it on the shape) and kept: the reach of the tool is the
/// one the exact box gives either way.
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
