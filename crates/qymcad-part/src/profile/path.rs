//! THE PATH A PROFILE RUNS ALONG, as a sweep and a loft hold it in a slot: a contour of a sketch (the row of a sketch
//! of one contour gives it, a sketch of several asks which), or a chain of edges of a body clicked in the view. The one
//! job owned here: what a path slot holds as a path, and the values a reopened node puts back into it.

use qymcad_doc::{
    AnyId, ContourAsked, ContourRec, ContourUse, DocView, EdgePath, Id, ItemRef, SketchRec, SweepPath, TopoKind,
    TopoRef,
};
use qymcad_pick::Hit;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::{HitAnswer, SlotKey, SlotValue, ToolRead, ToolState};

use super::regions::{closed_contours, contour_item, contour_value};
use crate::common::{element_of, picked_names, seen_pick};

/// What a path slot holds, as a path.
pub(super) enum PathHeld {
    /// A path.
    Path(SweepPath),
    /// A sketch of several contours: one of them is to be clicked on its sheet.
    Choose(Id<SketchRec>),
    /// Nothing that makes a path.
    Nothing,
}

/// THE PATH `slot` HOLDS: a contour clicked; the one contour of a sketch picked as its row (a sketch of several asks
/// which); or the edges picked, all of the body of the first.
pub(super) fn path_held(slot: &SlotKey, state: &ToolState, read: &ToolRead<'_>) -> PathHeld {
    let values = state.values(slot);
    if let Some(contour) = values.iter().find_map(contour_value) {
        return PathHeld::Path(SweepPath::Contour(contour));
    }
    // a curve of a sketch clicked in the view is the run of curves it lies in, open or closed: the path drawn
    if let Some(contour) = values.iter().find_map(|value| curve_contour(read.doc, value)) {
        return PathHeld::Path(SweepPath::Contour(contour));
    }
    if let Some(sketch) = values.iter().find_map(SlotValue::sketch) {
        return match contours(read.doc, sketch).as_slice() {
            [one] => PathHeld::Path(SweepPath::Contour(*one)),
            _ => PathHeld::Choose(sketch),
        };
    }
    let edges: Vec<_> = values.iter().filter_map(element_of).filter(|e| e.sub.kind() == TopoKind::Edge).collect();
    let Some(body) = edges.first().map(|edge| edge.sub.body()) else { return PathHeld::Nothing };
    let picks = edges.iter().filter(|edge| edge.sub.body() == body).map(|edge| seen_pick(read, *edge)).collect();
    PathHeld::Path(SweepPath::Edges(EdgePath { body, edges: TopoRef::picks(picks) }))
}

/// The values a path slot holds for `path`, put back when its node is reopened: its contour while it is still a run
/// ([`qymcad_doc::DocView::contour_use`]) - one lost since is left out, as the profile's are, and the path is picked
/// again - or its edges.
pub(super) fn path_values(path: &SweepPath, doc: DocView<'_>) -> Vec<SlotValue> {
    match path {
        SweepPath::Contour(contour) if doc.contour_use(*contour, ContourAsked::Run) == ContourUse::Usable => {
            vec![contour_item(*contour)]
        }
        SweepPath::Contour(_) => Vec::new(),
        SweepPath::Edges(edges) => picked_names(&edges.edges)
            .into_iter()
            .map(|name| {
                SlotValue::Item(Picked { item: ItemRef::Body(edges.body), sub: Some(SubRef::edge(edges.body, name)) })
            })
            .collect(),
    }
}

/// The contour of its sketch a curve clicked lies in: the run of curves end to end it bounds, still a run
/// ([`qymcad_doc::SketchRec::contour_use`]); `None` for any other value.
pub(super) fn curve_contour(doc: DocView<'_>, value: &SlotValue) -> Option<Id<ContourRec>> {
    let SlotValue::Item(Picked { item: ItemRef::Record(AnyId::Entity(curve)), sub: _ }) = value else { return None };
    let sketch = doc.sketch(doc.sketch_of(AnyId::Entity(*curve))?)?;
    sketch
        .contours
        .iter()
        .filter(|contour| contour.boundary.contains(curve))
        .find(|contour| sketch.contour_use(contour.id, ContourAsked::Run) == ContourUse::Usable)
        .map(|contour| contour.id)
}

/// Every contour of a sketch a path can run along, open or closed: a run of curves end to end still drawn
/// ([`qymcad_doc::SketchRec::contour_use`]); a contour waiting for its region or lost is no candidate.
pub(super) fn contours(doc: DocView<'_>, sketch: Id<SketchRec>) -> Vec<Id<ContourRec>> {
    doc.sketch(sketch).map_or_else(Vec::new, |s| s.usable_contours(ContourAsked::Run).map(|c| c.id).collect())
}

/// THE CLOSED CONTOUR A CURVE PUT INTO A PATH SLOT STANDS FOR, as the hit of that contour: what the sweep takes as its
/// profile and the loft as a section while they are still to be given - the rim of a small contour stands within reach
/// of a click inside it. `None` for an answer that puts no curve of a closed contour.
pub(super) fn closed_contour_hit(doc: DocView<'_>, answer: &HitAnswer) -> Option<Hit> {
    let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = answer else { return None };
    let contour = curve_contour(doc, &put.value)?;
    let sketch = doc.sketch_of(AnyId::Contour(contour))?;
    closed_contours(doc, sketch).contains(&contour).then_some(Hit::Contour { sketch, contour })
}
