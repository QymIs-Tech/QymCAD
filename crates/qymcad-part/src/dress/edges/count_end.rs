//! THE END EACH EDGE OF A BLEND COUNTS ITS SHARES FROM: an arrow at that end of each edge with a point along it or a
//! span, standing out of the end along the line of the edge, away from it; clicked, the shares are counted from the
//! other end, every number of a point and of the edge's own span turned so the geometry stays where it stood
//! (`s` to `1 - s`, a span `(s, e)` to `(1 - e, 1 - s)`); the span shared by every edge moves to the other end of that
//! edge. The fillet and the chamfer record the end of every such edge ([`qymcad_doc::CountedFrom`]), so a point stands
//! where it was put whichever way the body walks the edge after a change upstream. The one job owned here: the ends
//! the shares of a fillet or a chamfer count from.

use qymcad_doc::{
    BodyRef, CountedFrom, EdgeSlot, FeatureField, NameId, Picked, PointSlot, TopoKind, TopoQuery, TopoRef, ValueInput,
};
use qymcad_math::Relative;
use qymcad_tool::{
    Condition, Drives, FieldEntry, FieldKey, FieldOrigin, HandleClick, HandleItem, HandleKey, HandleKind, HandlePlace,
    HandleRate, HandleSpec, ItemField, Lit, Need, Shown, SlotKey, SlotSpec, SlotValue, SwitchKey, ToolRead, ToolState,
    usual,
};

use super::super::kit::{self, MANY, SlotDraft};
use crate::common::{PartFault, bare, element_of};

/// The keys the ends read and write: the slot of the edges, the points along them where the blend has any, the
/// switches of the span and the fields of each edge's own span.
#[derive(Clone, Copy)]
pub(in crate::dress) struct EndKeys<'a> {
    /// The edges picked.
    pub(in crate::dress) edges: &'a SlotKey,
    /// The points along them, `None` for a blend with no points (the chamfer).
    pub(in crate::dress) points: Option<PointKeys<'a>>,
    /// "Span of the edge".
    pub(in crate::dress) span: &'a SwitchKey,
    /// "Span per edge".
    pub(in crate::dress) span_per_edge: &'a SwitchKey,
    /// Where each edge's own span starts.
    pub(in crate::dress) own_start: &'a FieldKey,
    /// Where it ends.
    pub(in crate::dress) own_end: &'a FieldKey,
}

/// The points along the edges of a fillet: their slot, the field of their shares and whether they are offered now.
#[derive(Clone, Copy)]
pub(in crate::dress) struct PointKeys<'a> {
    /// The points.
    pub(in crate::dress) slot: &'a SlotKey,
    /// The share of each point.
    pub(in crate::dress) share: &'a FieldKey,
    /// Whether they are offered now: their shares count only then.
    pub(in crate::dress) offered: Offered,
}

/// Whether the points along the edges are offered: the fillet by the radius with no radius per edge.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::dress) enum Offered {
    /// Offered.
    Yes,
    /// Not offered.
    No,
}

/// Which end of its edge a share counts from, against the way the body walks the edge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Counting {
    /// From the vertex the body starts the edge at: the share is the body's own.
    FromStart,
    /// From the other end: the body's share is one less the share.
    FromEnd,
}

impl Counting {
    /// The share `share` counted this way as the body counts it: from its start.
    pub(super) fn walked(self, share: f64) -> f64 {
        match self {
            Counting::FromStart => share,
            Counting::FromEnd => 1.0 - share,
        }
    }
}

/// The ends the shares count from: the arrow, and two slots kept in step - the edges whose end is set and, at the same
/// place, the vertex each counts from.
pub(in crate::dress) struct CountEnds {
    handle: HandleKey,
    edges: SlotKey,
    vertices: SlotKey,
}

impl CountEnds {
    /// The arrow `count-end` and its two slots.
    pub(super) fn new() -> Result<CountEnds, PartFault> {
        Ok(CountEnds {
            handle: HandleKey::new("count-end")?,
            edges: SlotKey::new("counted-edges")?,
            vertices: SlotKey::new("counted-from")?,
        })
    }

    /// The spec of the arrow: clicked, it turns its edge's end.
    pub(super) fn spec(&self) -> HandleSpec {
        HandleSpec::of_command(&self.handle, HandleKind::Arrow, Drives::Clicked)
    }

    /// The two slots, never shown and never filled by a click: the arrow fills them.
    pub(super) fn slots(&self) -> [SlotSpec; 2] {
        let hidden = |key: &SlotKey, kind: qymcad_pick::WantKind| {
            let mut slot = kit::slot(SlotDraft {
                key: key.clone(),
                ask: qymcad_phrase::key!("hint-fillet-point"),
                readout: qymcad_phrase::key!("opt-selected-n"),
                kinds: vec![kind],
                takes: MANY,
                need: Need::Optional,
                shown: Shown::When(Condition::Any(Vec::new())),
            });
            slot.picks = Shown::When(Condition::Any(Vec::new()));
            slot
        };
        [
            hidden(&self.edges, qymcad_pick::WantKind::SharpEdge),
            hidden(&self.vertices, qymcad_pick::WantKind::AnyVertex),
        ]
    }

    /// Where the arrows stand: at the counting end of each edge with a point along it, or of every edge picked under a
    /// span, a twentieth in, pointing the way the shares run.
    pub(in crate::dress) fn places(
        &self,
        keys: EndKeys<'_>,
        state: &ToolState,
        read: &ToolRead<'_>,
    ) -> Vec<HandlePlace> {
        let mut places = Vec::new();
        for edge in edges_with_shares(keys, state) {
            let Some(body) = edge.body() else { continue };
            let Some(ends) = read.facts.edge_vertices(body, &bare(edge.name())) else { continue };
            let from = self.counted_from(state, edge.name()).unwrap_or(ends.start);
            let at_start = from == ends.start;
            let to = if at_start { ends.end } else { ends.start };
            // out of the end, away from the edge: along the edge an arrow covers the edge and the arrows of the points,
            // and a click meant for the edge or a press meant for a point is the arrow's
            let share = if at_start { 0.0 } else { 1.0 };
            let Some(on) = read.facts.edge_at(body, &bare(edge.name()), Relative::of(share)) else { continue };
            places.push(HandlePlace {
                handle: self.handle.clone(),
                at: on.at,
                dir: if at_start { on.along.reversed() } else { on.along },
                rate: HandleRate::AsDragged,
                item: HandleItem::EdgeEnd { edge: edge.name(), from, to },
            });
        }
        places
    }

    /// Which end the edge `edge` counts its shares from: from its end where the vertex set for it is the vertex the
    /// body ends the edge at; from its start otherwise - nothing set, a closed edge, an edge not built.
    pub(super) fn counting(&self, state: &ToolState, read: &ToolRead<'_>, edge: qymcad_select::SubRef) -> Counting {
        let Some(from) = self.counted_from(state, edge.name()) else { return Counting::FromStart };
        let Some(body) = edge.body() else { return Counting::FromStart };
        match read.facts.edge_vertices(body, &bare(edge.name())) {
            Some(ends) if ends.end == from && ends.start != from => Counting::FromEnd,
            Some(_) | None => Counting::FromStart,
        }
    }

    /// The vertex the edge `edge` counts from where its end is set.
    fn counted_from(&self, state: &ToolState, edge: NameId) -> Option<NameId> {
        let at = state.values(&self.edges).iter().position(|value| name_of(value) == Some(edge))?;
        state.values(&self.vertices).get(at).and_then(name_of)
    }

    /// THE ARROW OF AN END CLICKED: its edge counted from the other end, and every number along it turned so the
    /// geometry stays - each point's share `s` to `1 - s`, the edge's own span `(s, e)` to `(1 - e, 1 - s)` - each
    /// written as the value's own, so no other value following the field moves. `None` for another handle, a click on
    /// an end no longer counted from, no body known, or a share along the edge given as a formula, which cannot be
    /// turned.
    pub(in crate::dress) fn clicked(
        &self,
        keys: EndKeys<'_>,
        state: &ToolState,
        click: &HandleClick,
    ) -> Option<ToolState> {
        let HandleItem::EdgeEnd { edge, from, to } = click.item else { return None };
        if click.handle != self.handle || self.counted_from(state, edge).is_some_and(|now| now != from) {
            return None;
        }
        let body = state.values(keys.edges).iter().find_map(SlotValue::body)?;
        let on_edge = |slot: &SlotKey| -> Vec<u32> {
            let mut items = Vec::new();
            for (item, value) in (0_u32..).zip(state.values(slot)) {
                if name_of(value) == Some(edge) {
                    items.push(item);
                }
            }
            items
        };
        let mut turned: Vec<Turned<'_>> = Vec::new();
        if let Some(points) = keys.points {
            for item in on_edge(points.slot) {
                let of = FeatureField::PointShare(PointSlot { index: 0 });
                let value = 1.0 - number_at(state, points.share, item)?;
                turned.push(Turned { field: points.share, item, value, of });
            }
        }
        if state.lit(keys.span) == Lit::On && state.lit(keys.span_per_edge) == Lit::On {
            for item in on_edge(keys.edges) {
                let start = number_at(state, keys.own_start, item)?;
                let end = number_at(state, keys.own_end, item)?;
                turned.push(Turned {
                    field: keys.own_start,
                    item,
                    value: 1.0 - end,
                    of: FeatureField::OwnPartStart(EdgeSlot { index: 0 }),
                });
                turned.push(Turned {
                    field: keys.own_end,
                    item,
                    value: 1.0 - start,
                    of: FeatureField::OwnPartEnd(EdgeSlot { index: 0 }),
                });
            }
        }
        let mut next = state.clone();
        self.set(&mut next, body, Counted { edge, vertex: to });
        for one in turned {
            let entry = FieldEntry::of_input_shown(
                &ValueInput::Literal(one.value),
                FieldOrigin::Typed,
                super::shown_of(one.of),
            );
            next.per_item.insert(ItemField { field: one.field.clone(), item: one.item }, entry);
        }
        Some(next)
    }

    /// The end `counted` set in `state`: the edge's vertex replaced where it stands in the slots, else added.
    fn set(&self, state: &mut ToolState, body: BodyRef, counted: Counted) {
        let edge = crate::common::element_value(body, TopoKind::Edge, counted.edge);
        let vertex = crate::common::element_value(body, TopoKind::Vertex, counted.vertex);
        let at = state.values(&self.edges).iter().position(|value| name_of(value) == Some(counted.edge));
        let vertices = state.slots.entry(self.vertices.clone()).or_default();
        if let Some(held) = at.and_then(|at| vertices.values_mut().get_mut(at)) {
            *held = vertex;
        } else {
            vertices.values_mut().push(vertex);
            let current = state.current_set(&self.edges);
            state.slots.entry(self.edges.clone()).or_default().values_in_set_mut(current).push(edge);
        }
    }

    /// THE ENDS A FILLET OR A CHAMFER RECORDS: every edge with a point along it or a span, counted from the end set in
    /// the tool, else from the vertex its body starts it at now - so its shares stay where they stand after a change
    /// upstream.
    pub(in crate::dress) fn record(
        &self,
        keys: EndKeys<'_>,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
        source: BodyRef,
    ) -> Vec<CountedFrom> {
        let state = inputs.state();
        let mut out = Vec::new();
        for edge in edges_with_shares(keys, state) {
            // the end the person set needs no facts; the start the body walks from does
            let set = self.counted_from(state, edge.name());
            let Some(vertex) = set.or_else(|| read.facts.edge_vertices(source, &bare(edge.name())).map(|e| e.start))
            else {
                continue;
            };
            let seen = |name| TopoRef::one(Picked { name, seen: read.facts.seen_place(source, name) });
            out.push(CountedFrom { edge: seen(edge.name()), vertex: seen(vertex) });
        }
        out
    }

    /// The ends of a fillet or a chamfer reopened, back into the two slots in step: each pair whose edge and vertex are
    /// each one element picked, so the two slots keep their places together.
    pub(in crate::dress) fn read_back(&self, counted: &[CountedFrom], source: BodyRef, state: &mut ToolState) {
        for one in counted {
            let TopoQuery::Pick(edge) = &one.edge.query else { continue };
            let TopoQuery::Pick(vertex) = &one.vertex.query else { continue };
            let edge = crate::common::element_value(source, TopoKind::Edge, edge.name);
            let vertex = crate::common::element_value(source, TopoKind::Vertex, vertex.name);
            state.slots.entry(self.edges.clone()).or_default().values_mut().push(edge);
            state.slots.entry(self.vertices.clone()).or_default().values_mut().push(vertex);
        }
    }
}

/// An edge and the vertex it counts from.
#[derive(Clone, Copy)]
struct Counted {
    edge: NameId,
    vertex: NameId,
}

/// The edges whose shares count: the edges of the points while points are offered, and every edge picked while the span
/// is on; each once. The edges of a face picked are not among them: a span on them counts from their start.
fn edges_with_shares(keys: EndKeys<'_>, state: &ToolState) -> Vec<qymcad_select::SubRef> {
    let mut out: Vec<qymcad_select::SubRef> = Vec::new();
    let pointed = keys.points.filter(|points| points.offered == Offered::Yes);
    let spanned = state.lit(keys.span) == Lit::On;
    let points = pointed.map(|points| state.values(points.slot)).unwrap_or_default().iter();
    let picked = state.values(keys.edges).iter().filter(|_| spanned);
    for value in points.chain(picked) {
        let Some(element) = element_of(value) else { continue };
        if element.sub.kind() == TopoKind::Edge && !out.contains(&element.sub) {
            out.push(element.sub);
        }
    }
    out
}

/// The name of the element a value of a slot is.
fn name_of(value: &SlotValue) -> Option<NameId> {
    element_of(value).map(|element| element.sub.name())
}

/// The number a field holds for its value `item` (the field itself for the first), where it is a number and no formula.
fn number_at(state: &ToolState, field: &FieldKey, item: u32) -> Option<f64> {
    match state.item_input(field, item)? {
        ValueInput::Literal(number) => Some(*number),
        ValueInput::Formula(_) => None,
    }
}

/// A number of a value of a field, turned to count from the other end.
struct Turned<'k> {
    field: &'k FieldKey,
    item: u32,
    value: f64,
    /// The number of the fillet the field writes: what its text is shown in.
    of: FeatureField,
}
