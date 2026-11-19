//! The overlays of the tool in hand. The one job owned here: what the tool's own state shows over the view - the inputs
//! it derived (picks lit, the plane taken, the axis), the ghost following the pointer, the preview of what Apply would
//! make, and its handles - as one list in that order.
//!
//! The preview of a body is the faces the node adds filled, as the released preview filled a command's new faces, and
//! the outline of every face of the body the kernel's trial would land: the sides of a face's triangles that no other
//! triangle of the same face shares, which are the face's edges.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_mesh::{Built, Triangle, Triangle3, VertexIndex};
use qymcad_ops::Preview;
use qymcad_raster::{Cover, Dash, DrawLayout, OverDepth, Overlay, OverlayList, OverlayRole, Space, Stroke};
use qymcad_tool::ToolView;

use crate::ToolHandles;

/// The width of the outline of a preview body, points.
const PREVIEW_LINE: f64 = 1.6;

/// THE OVERLAYS OF THE TOOL IN HAND: the picks it holds lit in `scene` ([`held_picks_overlays`]), its inputs, the
/// ghost of the pointer, the outline of the previewed body and its handles, laid as `handles` (made by
/// [`ToolHandles::lay`] for the camera of the frame and handed to the pick too).
#[must_use]
pub fn tool_overlays(
    scene: &qymcad_scene::Scene,
    view: &ToolView<'_>,
    handles: &Arc<ToolHandles>,
    sag: qymcad_math::Length,
) -> OverlayList {
    let mut list = held_picks_overlays(scene, view, sag);
    list.items.extend(view.derived.inputs.items.iter().cloned());
    if let Some(ghost) = view.follow.ghost() {
        list.items.extend(ghost.items.iter().cloned());
    }
    match view.preview {
        Some(Preview::Body(body)) => {
            // laid in the frame of the part, placed where the part stands
            let space = Space::Sheet(qymcad_math::Frame3::WORLD.moved(body.world));
            list.items.extend(fresh_fill(&body.fresh, space));
            list.items.extend(outline(&body.trial.built, space));
        }
        Some(Preview::Refused(_) | Preview::Pending | Preview::Shown | Preview::Nothing) | None => {}
    }
    let layout: Arc<dyn DrawLayout> = handles.clone();
    list.items.push(Overlay::Layout { layout });
    list
}

/// THE PICKS THE TOOL IN HAND HOLDS, LIT: every thing of the model a slot holds (a face, an edge, a body, a record of a
/// sketch), lit as the selection is ([`crate::picked_overlays`]), as the released commands lit what they had taken.
/// Reported behaviour: an edge taken by the fillet stood unlit, nothing in the view telling it was held.
#[must_use]
pub fn held_picks_overlays(scene: &qymcad_scene::Scene, view: &ToolView<'_>, sag: qymcad_math::Length) -> OverlayList {
    crate::picked_overlays(scene, &held_picks(view), sag)
}

/// The things of the model the shown slots of the tool in hand hold: a slot kept out of sight (the end a reopened
/// joint stood on) lights nothing, as the records it holds count as held by nothing ([`qymcad_tool::ToolState::records_held`]).
#[must_use]
pub fn held_picks(view: &ToolView<'_>) -> Vec<qymcad_select::Picked> {
    view.spec
        .slots
        .iter()
        .filter(|slot| slot.shown.holds(view.state))
        .flat_map(|slot| items_of(view.state.values(&slot.key)))
        .collect()
}

/// The things of the model among the values of a slot: a thing picked, and the thing a place in space was taken on (a
/// corner a measure stands on); a plane, an axis, a free place in space or a place on the sheet is no pick the
/// selection lights.
#[must_use]
pub fn items_of(values: &[qymcad_tool::SlotValue]) -> Vec<qymcad_select::Picked> {
    use qymcad_tool::SlotValue;
    values
        .iter()
        .filter_map(|value| match value {
            SlotValue::Item(picked) => Some(*picked),
            SlotValue::Space(place) => place.on,
            SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Sheet(_) => None,
        })
        .collect()
}

/// The fill of the faces a node adds ([`qymcad_ops::PreviewBody::fresh`]): their triangles in the green of what is
/// added, 110 of 255, over everything, as the released preview filled a command's new faces with no test of depth - the
/// faces a fillet, a shell or a hole adds lie inside the body they change, where the model would hide them; nothing
/// when it adds none. The triangles are shared, not copied.
fn fresh_fill(fresh: &Arc<[Triangle3]>, space: Space) -> Option<Overlay> {
    (!fresh.is_empty()).then(|| Overlay::Triangles {
        space,
        triangles: Arc::clone(fresh),
        role: OverlayRole::Add,
        cover: Cover::Trial,
        depth: OverDepth::OnTop,
    })
}

/// One side of a triangle, by its two corners in order of their places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Side {
    low: VertexIndex,
    high: VertexIndex,
}

impl Side {
    /// The three sides of `triangle`.
    fn of_triangle(triangle: &Triangle) -> [Side; 3] {
        let [a, b, c] = triangle.corners;
        let side = |p: VertexIndex, q: VertexIndex| Side { low: p.min(q), high: p.max(q) };
        [side(a, b), side(b, c), side(c, a)]
    }
}

/// The outline of every face of `built`: each side of a face's triangles that the face's other triangles do not share.
fn outline<T>(built: &Built<T>, space: Space) -> Vec<Overlay> {
    let mesh = built.mesh();
    let vertices = mesh.vertices();
    let triangles = mesh.triangles();
    let stroke = Stroke { width: PREVIEW_LINE, dash: Dash::Solid, depth: OverDepth::Hidden };
    let mut lines = Vec::new();
    for face in built.faces() {
        let mut sides: BTreeMap<Side, u32> = BTreeMap::new();
        for index in face.face.triangles() {
            let Some(triangle) = usize::try_from(index.get()).ok().and_then(|at| triangles.get(at)) else { continue };
            for side in Side::of_triangle(triangle) {
                *sides.entry(side).or_insert(0) += 1;
            }
        }
        for (side, count) in sides {
            if count != 1 {
                continue;
            }
            let at = |v: VertexIndex| usize::try_from(v.get()).ok().and_then(|slot| vertices.get(slot)).copied();
            if let (Some(from), Some(to)) = (at(side.low), at(side.high)) {
                lines.push(Overlay::Lines { space, points: vec![from, to], role: OverlayRole::Preview, stroke });
            }
        }
    }
    lines
}
