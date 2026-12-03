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

/// THE OVERLAYS OF THE TOOL IN HAND: the fill and outline of the previewed body, over them the picks it holds lit in
/// `scene` ([`held_picks_overlays`]), its inputs and the ghost of the pointer, then its handles, laid as `handles`
/// (made by [`ToolHandles::lay`] for the camera of the frame and handed to the pick too).
#[must_use]
pub fn tool_overlays(
    scene: &qymcad_scene::Scene,
    view: &ToolView<'_>,
    handles: &Arc<ToolHandles>,
    sag: qymcad_math::Length,
) -> OverlayList {
    // THE PREVIEW FIRST, THE PICKS OVER IT: the fill of the new faces lies on top of the body at the cover of a trial
    // (110 of 255), and under it the line of an edge picked, of another set or of the row under the pointer reads in
    // no colour of its own - the front edge of a block rounded in two sets, its strip over the line of its corner
    let mut list = OverlayList::default();
    match view.preview {
        Some(Preview::Body(body)) => {
            // laid in the frame of the part, placed where the part stands
            let space = Space::Sheet(qymcad_math::Frame3::WORLD.moved(body.world));
            list.items.extend(fresh_fill(&body.fresh, space));
            list.items.extend(outline(&body.trial.built, space));
        }
        Some(Preview::Refused(_) | Preview::Pending | Preview::Shown | Preview::Nothing) | None => {}
    }
    list.items.extend(held_picks_overlays(scene, view, sag).items);
    list.items.extend(view.derived.inputs.items.iter().cloned());
    if let Some(ghost) = view.follow.ghost() {
        list.items.extend(ghost.items.iter().cloned());
    }
    // the ghost of a rounding the kernel refused, where it would run, while the refusal stands
    list.items.extend(view.ghost.and_then(crate::ghost::ghost_overlay));
    let layout: Arc<dyn DrawLayout> = handles.clone();
    list.items.push(Overlay::Layout { layout });
    list
}

/// WHAT A REFUSAL OF THE TOOL NAMES OVER THE VIEW: the edges it names (of a fillet that refused its radius, the edges
/// the kernel named of a blend it did not build) and the bodies they are lit on - each body an edge the tool picked
/// among them stands on, or, where it picked none of them, each body of its picks, once. A refusal of the trial stands
/// in the stage, the preview of a result let go.
struct RefusedEdges {
    items: Vec<qymcad_doc::ItemRef>,
    names: Vec<qymcad_doc::NameId>,
    /// The faces it names: too narrow for the radius refused.
    faces: Vec<qymcad_doc::NameId>,
}

/// What the refusal the tool stands at names over the view; nothing where it stands at none or names no edge.
fn refused_edges_of(view: &ToolView<'_>) -> RefusedEdges {
    let none = RefusedEdges { items: Vec::new(), names: Vec::new(), faces: Vec::new() };
    let qymcad_tool::Stage::Refused { refusal, .. } = view.stage else { return none };
    let qymcad_doc::RefusalCode::Kernel(kernel) = &refusal.cause else { return none };
    let names = kernel.reason.edges();
    let faces = kernel.reason.faces();
    if names.is_empty() && faces.is_empty() {
        return none;
    }
    let picks = held_picks(view);
    let is_named = |picked: &qymcad_select::Picked| picked.sub.is_some_and(|sub| names.contains(&sub.name()));
    // the body of an edge picked and named; where none picked is named (an edge further along the chain), the bodies
    // of the edges picked
    let any_named = picks.iter().any(is_named);
    let items = items_once(picks.iter().filter(|p| !any_named || is_named(p)));
    RefusedEdges { items, names, faces }
}

/// The items `picks` stand on, each once, in the order they first come.
fn items_once<'a>(picks: impl Iterator<Item = &'a qymcad_select::Picked>) -> Vec<qymcad_doc::ItemRef> {
    let mut items: Vec<qymcad_doc::ItemRef> = Vec::new();
    for picked in picks {
        if !items.contains(&picked.item) {
            items.push(picked.item);
        }
    }
    items
}

impl RefusedEdges {
    /// Whether `picked` is an edge this refusal names on a body it is lit on: lit as refused, not as held.
    fn holds(&self, picked: &qymcad_select::Picked) -> bool {
        self.items.contains(&picked.item) && picked.sub.is_some_and(|sub| self.names.contains(&sub.name()))
    }

    /// The edges named and the faces too narrow for them, lit in the colour of a refusal on the bodies they are lit
    /// on.
    fn lit(&self, scene: &qymcad_scene::Scene, sag: qymcad_math::Length) -> Vec<Overlay> {
        let mut lit: Vec<Overlay> = self
            .items
            .iter()
            .flat_map(|item| crate::edges_lit(scene, *item, &self.names, OverlayRole::Refusal, sag))
            .collect();
        if !self.faces.is_empty() {
            lit.extend(
                self.items.iter().filter_map(|item| crate::faces_lit(scene, *item, &self.faces, OverlayRole::Refusal)),
            );
        }
        lit
    }
}

/// THE PICKS THE TOOL IN HAND HOLDS, LIT: every thing of the model a slot holds (a face, an edge, a body, a record of a
/// sketch), lit as the selection is ([`crate::picked_overlays`]), as the released commands lit what they had taken.
/// Reported behaviour: an edge taken by the fillet stood unlit, nothing in the view telling it was held. The edges the
/// refusal the tool stands at names are lit in the colour of a refusal, an edge picked among them as refused and not as
/// held: lit as both, the light of the pick covered the refusal. What the operation takes beyond the picks
/// ([`qymcad_tool::Derived::taken`], the tangent chain of a blend) is lit in its own colour; the values of the row the
/// pointer stands on in the box (the edge of "Radius (2)") are lit as what is under the pointer.
#[must_use]
pub fn held_picks_overlays(scene: &qymcad_scene::Scene, view: &ToolView<'_>, sag: qymcad_math::Length) -> OverlayList {
    let refused = refused_edges_of(view);
    let others = in_other_sets(view);
    let held = held_lit(view, &refused, &others);
    let mut list = crate::picked_overlays(scene, &held, sag);
    list.items.extend(refused.lit(scene, sag));
    // the edges of the other sets of a slot muted beside those of the set picked into now
    for item in items_once(others.iter().filter(|p| !refused.holds(p))) {
        let names: Vec<qymcad_doc::NameId> = others
            .iter()
            .filter(|p| p.item == item && !refused.holds(p))
            .filter_map(|p| p.sub.map(|sub| sub.name()))
            .collect();
        list.items.extend(crate::edges_lit(scene, item, &names, OverlayRole::OtherSet, sag));
    }
    // the values of the row the pointer stands on in the box, lit over the rest as what is under the pointer
    let pointed = pointed_row_values(view);
    for item in items_once(pointed.iter()) {
        let names: Vec<qymcad_doc::NameId> =
            pointed.iter().filter(|p| p.item == item).filter_map(|p| p.sub.map(|sub| sub.name())).collect();
        list.items.extend(crate::edges_lit(scene, item, &names, OverlayRole::Highlight, sag));
    }
    // what the blend takes beyond the picks (its tangent chain), each edge lit once, a refused one as refused
    for item in items_once(view.derived.taken.iter().filter(|t| !refused.holds(t))) {
        let names: Vec<qymcad_doc::NameId> = view
            .derived
            .taken
            .iter()
            .filter(|t| t.item == item && !refused.holds(t))
            .filter_map(|t| t.sub.map(|sub| sub.name()))
            .collect();
        list.items.extend(crate::edges_lit(scene, item, &names, OverlayRole::Taken, sag));
    }
    list
}

/// The things of the model the row the pointer stands on in the box stands for ([`ToolView::pointed_row`]): the value
/// at the row's place for a field given per item, every value of the row's set for a field given per set; nothing with
/// no row pointed at, a row of a field not shown, or one whose place the slot no longer holds.
fn pointed_row_values(view: &ToolView<'_>) -> Vec<qymcad_select::Picked> {
    // a row of a field no longer shown (hidden by a switch while the pointer stood on it) lights nothing
    let Some(row) = view.pointed_row.filter(|row| view.shown_fields().iter().any(|field| field.key == row.field))
    else {
        return Vec::new();
    };
    let Some(qymcad_tool::FieldValue::PerItem(per)) = view.spec.field(&row.field).map(|field| &field.value) else {
        return Vec::new();
    };
    let values = view.state.values(&per.slot);
    let of_row: Vec<qymcad_tool::SlotValue> = match per.grouping {
        qymcad_tool::Grouping::Each => {
            usize::try_from(row.item).ok().and_then(|at| values.get(at)).copied().into_iter().collect()
        }
        qymcad_tool::Grouping::BySet => {
            let sets = view.state.sets.get(&per.slot).cloned().unwrap_or_default();
            values.iter().filter(|value| sets.set_of(value) == row.item).copied().collect()
        }
    };
    items_of(&of_row)
}

/// The things of the model the shown slots of the tool in hand hold in a set other than the one picked into now: the
/// values of a slot of sets ([`qymcad_tool::SlotSets`]) standing in another set.
fn in_other_sets(view: &ToolView<'_>) -> Vec<qymcad_select::Picked> {
    let mut others = Vec::new();
    for slot in view.spec.slots.iter().filter(|slot| slot.shown.holds(view.state)) {
        let Some(sets) = view.state.sets.get(&slot.key) else { continue };
        let values: Vec<qymcad_tool::SlotValue> =
            view.state.values(&slot.key).iter().filter(|v| sets.set_of(v) != sets.current()).copied().collect();
        others.extend(items_of(&values));
    }
    others
}

/// The things of the model the shown slots of the tool in hand hold: a slot kept out of sight (the end a reopened
/// joint stood on) lights nothing, as the records it holds count as held by nothing
/// ([`qymcad_tool::ToolState::records_held`]).
#[must_use]
pub fn held_picks(view: &ToolView<'_>) -> Vec<qymcad_select::Picked> {
    view.spec
        .slots
        .iter()
        .filter(|slot| slot.shown.holds(view.state))
        .flat_map(|slot| items_of(view.state.values(&slot.key)))
        .collect()
}

/// THE WHOLE BODIES AND COMPONENTS THE TOOL IN HAND HOLDS, painted hot by the scene ([`crate::painted_whole`]): the
/// picks it lights as held ([`held_picks_overlays`]), those refused or in another set of a slot left out.
#[must_use]
pub fn held_painted(view: &ToolView<'_>) -> Vec<qymcad_scene::ItemLook> {
    let refused = refused_edges_of(view);
    let others = in_other_sets(view);
    crate::painted_whole(&held_lit(view, &refused, &others))
}

/// The picks the tool holds lit as held: neither refused nor in another set of a slot.
fn held_lit(
    view: &ToolView<'_>,
    refused: &RefusedEdges,
    others: &[qymcad_select::Picked],
) -> Vec<qymcad_select::Picked> {
    held_picks(view).into_iter().filter(|p| !refused.holds(p) && !others.contains(p)).collect()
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
