//! THE SPAN OF EACH EDGE A BLEND WORKS, a fillet's or a chamfer's, in its box: the switch "Span of the edge" and its
//! two fields, where the span starts and ends in per cent of the edge's length, and the switch "Span per edge" with a
//! start and an end at each edge picked. The one job owned here: these switches, their fields and the record of the
//! spans they make, for every tool of edges that works a span.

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
pub(in crate::dress) const SPAN_START: f64 = 0.25;
/// Where the span ends as it opens.
pub(in crate::dress) const SPAN_END: f64 = 0.75;

/// Where a span of an edge runs in the contracts, shares of its length from its start.
#[derive(Clone, Copy, Debug)]
pub(in crate::dress) struct SpanShares {
    pub(in crate::dress) start: f64,
    pub(in crate::dress) end: f64,
}

/// Where the edge's own span starts and ends in the contracts: other than the blend's span, so a span of the edge that
/// does not reach the kernel shows.
pub(in crate::dress) const EDGE_SPAN_START: f64 = 0.1;
/// Where the edge's own span ends in the contracts.
pub(in crate::dress) const EDGE_SPAN_END: f64 = 0.4;

/// The keys of the span: the switch that asks for it and its two fields, and the span of each edge.
pub(in crate::dress) struct Span {
    /// The kind of node the spans are numbers of.
    kind: FeatureCode,
    pub(in crate::dress) switch: SwitchKey,
    pub(in crate::dress) start: FieldKey,
    pub(in crate::dress) end: FieldKey,
    /// The switch "Span per edge".
    pub(in crate::dress) per_edge: SwitchKey,
    pub(in crate::dress) own_start: FieldKey,
    pub(in crate::dress) own_end: FieldKey,
    /// The arrows at the start and the end of the span.
    arrows: super::span_arrow::SpanArrows,
    /// The ends the span and the points along each edge count from.
    pub(in crate::dress) ends: super::count_end::CountEnds,
}

impl Span {
    /// The keys of a fresh take of a tool making nodes of `kind`.
    pub(in crate::dress) fn new(kind: FeatureCode) -> Result<Span, PartFault> {
        Ok(Span {
            kind,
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

    /// The switches "Span of the edge", unticked as a fresh take opens - ticked, each edge is worked from the start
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
                kind: self.kind,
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
                kind: self.kind,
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
    pub(in crate::dress) fn defaults(&self, state: &ToolState) -> [FieldSet; 2] {
        let input = |key: &FieldKey, fallback| state.input(key).cloned().unwrap_or(ValueInput::Literal(fallback));
        [
            FieldSet { field: self.own_start.clone(), input: input(&self.start, SPAN_START) },
            FieldSet { field: self.own_end.clone(), input: input(&self.end, SPAN_END) },
        ]
    }

    /// How much of each edge the blend works, as the bar stands.
    pub(in crate::dress) fn partial(&self, inputs: usual::Inputs<'_>) -> Result<FilletPartial, Wanted> {
        Ok(match inputs.lit(&self.switch) {
            Lit::Off => FilletPartial::Whole,
            Lit::On => {
                FilletPartial::Span { start: kit::value(inputs, &self.start)?, end: kit::value(inputs, &self.end)? }
            }
        })
    }

    /// The edges picked given a span of their own, in the order of the slot, while both switches are ticked.
    pub(in crate::dress) fn edge_spans(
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

    /// The fields, the switches and the arrows of the spans laid on the `spec` of a blend at the slot `edges`, with the
    /// arrow of the end each edge counts from and its two slots.
    pub(in crate::dress) fn lay(&self, spec: &mut qymcad_tool::ToolSpec, edges: &SlotKey) {
        spec.fields.extend(self.fields(edges));
        spec.switches.extend(self.switches());
        spec.handles.extend(self.arrows.specs(self));
        spec.handles.push(self.ends.spec());
        spec.slots.extend(self.ends.slots());
    }

    /// The keys the ends the shares count from read and write ([`super::count_end`]): the edges at `edges`, the
    /// points along them where the blend has any, and the switches and fields of this span.
    pub(in crate::dress) fn end_keys<'a>(
        &'a self,
        edges: &'a SlotKey,
        points: Option<super::count_end::PointKeys<'a>>,
    ) -> super::count_end::EndKeys<'a> {
        super::count_end::EndKeys {
            edges,
            points,
            span: &self.switch,
            span_per_edge: &self.per_edge,
            own_start: &self.own_start,
            own_end: &self.own_end,
        }
    }

    /// Where the arrows of the span stand on the edges of `edges` ([`super::span_arrow::SpanArrows::places`]).
    pub(in crate::dress) fn arrows(
        &self,
        edges: &SlotKey,
        state: &ToolState,
        read: &ToolRead<'_>,
    ) -> Vec<qymcad_tool::HandlePlace> {
        self.arrows.places(self, edges, super::span_arrow::Read { state, read })
    }

    /// The switches and the spans of each edge of a fillet or a chamfer reopened.
    pub(in crate::dress) fn read_back(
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
pub(in crate::dress) struct SpanOn<'a> {
    pub(in crate::dress) edges: &'a SlotKey,
    pub(in crate::dress) source: qymcad_doc::BodyRef,
}

/// The cases of the span of an edge in the contract of a tool of edges: its switch, its typical numbers and the items
/// of each edge's own span ([`cases`]).
pub(in crate::dress) struct SpanCases {
    pub(in crate::dress) switch: qymcad_tool::SwitchCase,
    pub(in crate::dress) typical: Vec<qymcad_tool::FieldCase>,
    pub(in crate::dress) items: Vec<qymcad_tool::ItemCase>,
}

/// THE CASES OF THE SPAN OF AN EDGE A ROUNDING AND A CHAMFER ALIKE ARE HELD TO: the span switched on builds the
/// middle half; each number of the span and of the edge's own span opens where it is typed; each edge's own span by
/// its item - `by` the body a span of the edge builds.
pub(in crate::dress) fn cases(span: &Span, by: fn(SpanShares) -> qymcad_tool::Outcome) -> SpanCases {
    use qymcad_tool::{FieldCase, ItemCase, ItemField, Lit, ModeOutcome, SwitchCase, SwitchIs};
    let middle = by(SpanShares { start: SPAN_START, end: SPAN_END });
    let own_start = by(SpanShares { start: EDGE_SPAN_START, end: SPAN_END });
    let own_end = by(SpanShares { start: SPAN_START, end: EDGE_SPAN_END });
    let per_edge = Some(SwitchIs { key: span.per_edge.clone(), is: Lit::On });
    let item = |field: &FieldKey, typical, outcome| ItemCase {
        mode: None,
        switch: per_edge.clone(),
        at: ItemField { field: field.clone(), item: 0 },
        typical,
        outcome,
    };
    SpanCases {
        switch: SwitchCase {
            mode: None,
            switch: SwitchIs { key: span.switch.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(middle.clone()),
        },
        typical: vec![
            FieldCase { field: span.start.clone(), typical: SPAN_START, outcome: middle.clone() },
            FieldCase { field: span.end.clone(), typical: SPAN_END, outcome: middle },
            FieldCase { field: span.own_start.clone(), typical: EDGE_SPAN_START, outcome: own_start.clone() },
            FieldCase { field: span.own_end.clone(), typical: EDGE_SPAN_END, outcome: own_end.clone() },
        ],
        items: vec![item(&span.own_start, EDGE_SPAN_START, own_start), item(&span.own_end, EDGE_SPAN_END, own_end)],
    }
}
