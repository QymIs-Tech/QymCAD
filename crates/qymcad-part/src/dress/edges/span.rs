//! THE SPAN OF EACH EDGE A FILLET ROUNDS, in its box: the switch "Span of the edge" and its two fields, where the
//! span starts and ends as shares of the edge's length, and the switch "Span per edge" with a start and an end at each
//! edge picked. The one job owned here: these switches, their fields and the record of the spans they make.

use qymcad_doc::{
    Cardinality, EdgeOwnSpan, EdgeSlot, FeatureCode, FeatureField, FilletPartial, Picked, TopoKind, TopoQuery, TopoRef,
    ValueInput,
};
use qymcad_phrase::key;
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    Condition, FieldDefault, FieldKey, FieldSet, Lit, Shown, SlotKey, SwitchKey, ToolRead, ToolState, Wanted, usual,
};

use super::super::kit::{self, FieldDraft};
use super::super::per_item::{
    ItemRead, PerItemDraft, SetNumber, item_values, per_item_field, put_set_values, sets_of_equal,
};
use crate::common::PartFault;

/// Where the span opens: a quarter of the edge in from each end.
pub(super) const SPAN_START: f64 = 0.25;
/// Where the span ends as it opens.
pub(super) const SPAN_END: f64 = 0.75;

/// The keys of the span: the switch that asks for it and its two fields, and the span of each edge.
pub(super) struct Span {
    pub(super) switch: SwitchKey,
    pub(super) start: FieldKey,
    pub(super) end: FieldKey,
    /// The switch "Span per edge".
    pub(super) per_edge: SwitchKey,
    pub(super) own_start: FieldKey,
    pub(super) own_end: FieldKey,
    /// The arrows at the start and the end of the span.
    arrows: super::span_arrow::SpanArrows,
    /// The ends the span and the points along each edge count from.
    pub(super) ends: super::count_end::CountEnds,
}

impl Span {
    /// The keys of a fresh take.
    pub(super) fn new() -> Result<Span, PartFault> {
        Ok(Span {
            switch: SwitchKey::new("span")?,
            start: FieldKey::new("span-start")?,
            end: FieldKey::new("span-end")?,
            per_edge: SwitchKey::new("span-per-edge")?,
            own_start: FieldKey::new("edge-span-start")?,
            own_end: FieldKey::new("edge-span-end")?,
            arrows: super::span_arrow::SpanArrows::new()?,
            ends: super::count_end::CountEnds::new()?,
        })
    }

    /// The switches "Span of the edge", unticked as a fresh take opens - ticked, each edge is rounded from the start
    /// to the end of its span only, the rest left sharp and each end cut square - and, under it, "Span per edge".
    pub(super) fn switches(&self) -> [qymcad_tool::SwitchSpec; 2] {
        let mut span = kit::switch(&self.switch, key!("cmd-fillet-span"));
        span.hint = Some(builtin(key!("cmd-fillet-span-hint")));
        span.default = Lit::Off;
        let mut each = kit::switch(&self.per_edge, key!("cmd-span-per-edge"));
        each.hint = Some(builtin(key!("cmd-span-per-edge-hint")));
        each.default = Lit::Off;
        each.shown = Shown::When(kit::when_on(&self.switch));
        [span, each]
    }

    /// The two fields of the span at the edges, shown while the switch is ticked, and the start and the end of each
    /// edge's own span, shown while "Span per edge" is ticked too; each opens at the span as it stands (`defaults`).
    pub(super) fn fields(&self, edges: &SlotKey) -> [qymcad_tool::FieldSpec; 4] {
        let field = |key: &FieldKey, caption, field, default| {
            kit::field(FieldDraft {
                key: key.clone(),
                caption,
                kind: FeatureCode::Fillet,
                field,
                default,
                at: edges.clone(),
                shown: Shown::When(kit::when_on(&self.switch)),
            })
        };
        let each = Condition::All(vec![kit::when_on(&self.switch), kit::when_on(&self.per_edge)]);
        let own = |key: &FieldKey, caption, first| {
            per_item_field(PerItemDraft {
                grouping: qymcad_tool::Grouping::Each,
                key: key.clone(),
                kind: FeatureCode::Fillet,
                caption,
                first,
                slot: edges.clone(),
                shown: each.clone(),
                default: FieldDefault::Derived,
            })
        };
        [
            field(&self.start, key!("f-part-start"), FeatureField::PartStart, SPAN_START),
            field(&self.end, key!("f-part-end"), FeatureField::PartEnd, SPAN_END),
            own(&self.own_start, key!("f-part-start-of-edge"), FeatureField::OwnPartStart(EdgeSlot { index: 0 })),
            own(&self.own_end, key!("f-part-end-of-edge"), FeatureField::OwnPartEnd(EdgeSlot { index: 0 })),
        ]
    }

    /// The numbers each edge's own span opens at: the span of every edge as it stands.
    pub(super) fn defaults(&self, state: &ToolState) -> [FieldSet; 2] {
        let input = |key: &FieldKey, fallback| state.input(key).cloned().unwrap_or(ValueInput::Literal(fallback));
        [
            FieldSet { field: self.own_start.clone(), input: input(&self.start, SPAN_START) },
            FieldSet { field: self.own_end.clone(), input: input(&self.end, SPAN_END) },
        ]
    }

    /// How much of each edge the fillet rounds, as the bar stands.
    pub(super) fn partial(&self, inputs: usual::Inputs<'_>) -> Result<FilletPartial, Wanted> {
        Ok(match inputs.lit(&self.switch) {
            Lit::Off => FilletPartial::Whole,
            Lit::On => {
                FilletPartial::Span { start: kit::value(inputs, &self.start)?, end: kit::value(inputs, &self.end)? }
            }
        })
    }

    /// The edges picked given a span of their own, in the order of the slot, while both switches are ticked.
    pub(super) fn edge_spans(
        &self,
        inputs: usual::Inputs<'_>,
        read: &ToolRead<'_>,
        on: SpanOn<'_>,
    ) -> Result<Vec<EdgeOwnSpan>, Wanted> {
        if inputs.lit(&self.switch) == Lit::Off || inputs.lit(&self.per_edge) == Lit::Off {
            return Ok(Vec::new());
        }
        // the edges first, then the faces - every edge of which takes the face's span but those picked apart - the
        // order the reopen puts them back in (`kit::put_edges_or_faces`), so the first set holds the first edge
        // picked; the reopen finds a value's set by the names of its edges
        let at = |field, kind| ItemRead { slot: on.edges, field, kind, by: qymcad_tool::Grouping::Each };
        let edges = item_values(inputs, read, on.source, &at(&self.own_start, TopoKind::Edge))?;
        let edge_ends = item_values(inputs, read, on.source, &at(&self.own_end, TopoKind::Edge))?;
        let faces = item_values(inputs, read, on.source, &at(&self.own_start, TopoKind::Face))?;
        let face_ends = item_values(inputs, read, on.source, &at(&self.own_end, TopoKind::Face))?;
        let apart = TopoQuery::Picks(edges.iter().map(|one| one.pick).collect());
        let of_face = |face: Picked| TopoRef {
            query: TopoQuery::Minus {
                from: Box::new(TopoQuery::Adjacent { faces: Box::new(TopoQuery::Pick(face)) }),
                take: Box::new(apart.clone()),
            },
            expect: Cardinality::AtLeastOne,
        };
        // the two fields read over one slot: the k-th start and the k-th end are of the k-th item
        let mut spans = Vec::with_capacity(edges.len() + faces.len());
        let mut edge_ends = edge_ends.into_iter();
        for start in edges {
            let Some(end) = edge_ends.next() else { break };
            spans.push(EdgeOwnSpan { edge: TopoRef::one(start.pick), start: start.value, end: end.value });
        }
        let mut face_ends = face_ends.into_iter();
        for start in faces {
            let Some(end) = face_ends.next() else { break };
            spans.push(EdgeOwnSpan { edge: of_face(start.pick), start: start.value, end: end.value });
        }
        // edges given one span are one set of the node, its edges picked
        Ok(sets_of_equal(spans, |a, b| a.start == b.start && a.end == b.end, |set| &mut set.edge))
    }

    /// The fields and the switches of the spans laid on the fillet's `spec` at the slot `edges`, with the handle of
    /// `arrow` (one at every point along an edge).
    pub(super) fn lay(
        &self,
        spec: &mut qymcad_tool::ToolSpec,
        edges: &SlotKey,
        arrow: super::point_arrow::PointArrow,
    ) -> super::point_arrow::PointArrow {
        spec.fields.extend(self.fields(edges));
        spec.switches.extend(self.switches());
        spec.handles.push(arrow.spec());
        spec.handles.extend(self.arrows.specs(self));
        spec.handles.push(self.ends.spec());
        spec.slots.extend(self.ends.slots());
        arrow
    }

    /// Where the arrows of the span stand on the edges of `edges` ([`super::span_arrow::SpanArrows::places`]).
    pub(super) fn arrows(
        &self,
        edges: &SlotKey,
        state: &ToolState,
        read: &ToolRead<'_>,
    ) -> Vec<qymcad_tool::HandlePlace> {
        self.arrows.places(self, edges, super::span_arrow::Read { state, read })
    }

    /// The switches and the spans of each edge of a fillet reopened.
    pub(super) fn read_back(
        &self,
        partial: &FilletPartial,
        own: &[EdgeOwnSpan],
        edges: &SlotKey,
        state: &mut ToolState,
    ) {
        let lit = match partial {
            FilletPartial::Whole => Lit::Off,
            FilletPartial::Span { .. } => Lit::On,
        };
        kit::set_switch(state, &self.switch, lit);
        kit::set_switch(state, &self.per_edge, if own.is_empty() { Lit::Off } else { Lit::On });
        let starts: Vec<SetNumber<'_>> =
            own.iter().map(|one| SetNumber { edges: &one.edge, value: &one.start }).collect();
        put_set_values(
            state,
            &self.own_start,
            edges,
            &starts,
            super::shown_of(FeatureField::OwnPartStart(EdgeSlot { index: 0 })),
        );
        let ends: Vec<SetNumber<'_>> = own.iter().map(|one| SetNumber { edges: &one.edge, value: &one.end }).collect();
        put_set_values(
            state,
            &self.own_end,
            edges,
            &ends,
            super::shown_of(FeatureField::OwnPartEnd(EdgeSlot { index: 0 })),
        );
    }
}

/// Where the spans of each edge are read: the slot of the edges and the body they are picked on.
#[derive(Clone, Copy)]
pub(super) struct SpanOn<'a> {
    pub(super) edges: &'a SlotKey,
    pub(super) source: qymcad_doc::BodyRef,
}
