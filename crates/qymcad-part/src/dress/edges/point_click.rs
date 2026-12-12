//! THE POINTS OF A FILLET PUT BY CLICKS ON ITS EDGES: "Add a point" pressed sends the clicks on edges to the points -
//! each click on an edge puts a point there, at the share of the edge's length the click stands at, the edge picked
//! with it where it was not; pressed again the clicks pick edges again. Each point is a row of the bar with a cross
//! that takes it out. The one job owned here: the points of a fillet put by a click on an edge and taken out by the
//! cross of their row.

use qymcad_doc::ValueInput;
use qymcad_math::{Point3, Relative};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_pick::Hit;
use qymcad_tool::{
    FieldEntry, FieldKey, FieldOrigin, HitAnswer, ItemAt, ItemField, Pick, SlotItem, SlotKey, ToolRead, ToolState,
};

use crate::common::bare;

/// The fillet's own record while the clicks on edges put points.
pub(super) const POINT_NEXT: u8 = 5;

/// How many stations along an edge the share of a click is first looked for at, before it is halved down to
/// [`SHARE_STEP`]: 64 chords keep the nearest station on the chord holding the click on an edge that turns less than a
/// half turn between two of them.
const STATIONS: u32 = 64;

/// How fine the share of a click is found, and how it is written: a ten-thousandth of the edge, a hundredth of a
/// millimetre on an edge of 100 mm.
const SHARE_STEP: f64 = 1e-4;

/// Where the points are put: the slot of the edges picked, the slot of the points and the field of their shares.
#[derive(Clone, Copy)]
pub(super) struct PointKeys<'a> {
    /// The edges picked.
    pub(super) edges: &'a SlotKey,
    /// The points along the edges.
    pub(super) points: &'a SlotKey,
    /// The share of each point along its edge.
    pub(super) share: &'a FieldKey,
    /// The ends the shares count from.
    pub(super) ends: &'a super::count_end::CountEnds,
}

/// THE CLICK `pick` ON AN EDGE PUT AS A POINT, `answer` the click as the edges slot would take it: the edge picked
/// where it was not, a point on it at the share of its length nearest the click - the first point's share the field
/// itself, every later one its own. Any other click as it is.
pub(super) fn point_at_click(click: Click<'_, '_>, answer: HitAnswer, at: PointKeys<'_>) -> HitAnswer {
    let Click { state, pick, read } = click;
    let Hit::Edge { edge, at: clicked, .. } = pick.on else { return answer };
    let (HitAnswer::Fill(put) | HitAnswer::Toggle(put)) = &answer else { return answer };
    // the share under the click as the body walks the edge, counted from the end the edge counts from
    let Some(walked) = share_nearest(read, edge, clicked) else { return answer };
    let share = at.ends.counting(state, read, edge).walked(walked);
    let value = put.value;
    let mut next = state.clone();
    if !next.values(at.edges).contains(&value) {
        let current = next.current_set(at.edges);
        next.slots.entry(at.edges.clone()).or_default().values_in_set_mut(current).push(value);
    }
    let points = next.slots.entry(at.points.clone()).or_default();
    let item = qymcad_value::count32(points.values().len());
    points.values_mut().push(value);
    let entry = FieldEntry::of_input_shown(
        &ValueInput::Literal(share),
        FieldOrigin::Typed,
        super::shown_of(qymcad_doc::FeatureField::PointShare(qymcad_doc::PointSlot { index: 0 })),
    );
    if item == 0 {
        next.fields.insert(at.share.clone(), entry);
    } else {
        next.per_item.insert(ItemField { field: at.share.clone(), item }, entry);
    }
    HitAnswer::Replace(Box::new(next))
}

/// A click with the tool in hand: the tool's state, the pick and the document read.
#[derive(Clone, Copy)]
pub(super) struct Click<'s, 'r> {
    /// The state.
    pub(super) state: &'s ToolState,
    /// The pick.
    pub(super) pick: &'s Pick,
    /// The document read.
    pub(super) read: &'s ToolRead<'r>,
}

/// The share of the length of `edge` whose point stands nearest `clicked`, found at [`STATIONS`] stations and narrowed
/// down between the neighbours of the nearest to [`SHARE_STEP`], written to that step and held off the ends of the edge
/// by one step. `None` for an edge not built.
fn share_nearest(read: &ToolRead<'_>, edge: qymcad_select::SubRef, clicked: Point3) -> Option<f64> {
    let named = bare(edge.name());
    let distance =
        |share: f64| read.facts.edge_at(edge.body()?, &named, Relative::of(share)).map(|on| on.at.distance(clicked));
    let mut best = 0.0;
    let mut nearest = distance(0.0)?;
    for station in 1..=STATIONS {
        let share = f64::from(station) / f64::from(STATIONS);
        if let Some(d) = distance(share)
            && d < nearest
        {
            nearest = d;
            best = share;
        }
    }
    let mut low = (best - 1.0 / f64::from(STATIONS)).max(0.0);
    let mut high = (best + 1.0 / f64::from(STATIONS)).min(1.0);
    while high - low > SHARE_STEP {
        let third = (high - low) / 3.0;
        let a = distance(low + third)?;
        let b = distance(high - third)?;
        if a < b {
            high -= third;
        } else {
            low += third;
        }
    }
    // within the edge, off its ends: a point at an end of an open edge is no point along it
    let steps = 1.0 / SHARE_STEP;
    Some(((f64::midpoint(low, high) * steps).round() / steps).clamp(SHARE_STEP, 1.0 - SHARE_STEP))
}

/// THE ROWS OF THE POINTS OF A FILLET ON THE BAR: "Point n" for each point of the slot `points`, its cross taking that
/// point out with its share and radius, the points after it keeping theirs.
pub(super) fn point_rows(state: &ToolState, points: &SlotKey) -> Vec<SlotItem> {
    (0..state.values(points).len())
        .map(|at| SlotItem {
            at: ItemAt { slot: points.clone(), at },
            word: Phrase::new(key!("cmd-point-row")).with("n", Arg::count(at + 1)),
            pick: None,
            out_hint: Phrase::new(key!("cmd-remove-point")),
        })
        .collect()
}
