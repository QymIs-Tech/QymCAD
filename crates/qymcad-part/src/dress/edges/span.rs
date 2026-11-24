//! THE SPAN OF EACH EDGE A FILLET ROUNDS, on its bar: the switch "Span of the edge" and its two fields, where the
//! span starts and ends as shares of the edge's length. The one job owned here: this switch, its fields and the
//! record of the span they make.

use qymcad_doc::{FeatureCode, FeatureField, FilletPartial};
use qymcad_phrase::key;
use qymcad_tool::kit::builtin;
use qymcad_tool::{FieldKey, Lit, Shown, SlotKey, SwitchKey, ToolState, Wanted, usual};

use super::super::kit::{self, FieldDraft};
use crate::common::PartFault;

/// Where the span opens: a quarter of the edge in from each end.
const SPAN_START: f64 = 0.25;
/// Where the span ends as it opens.
const SPAN_END: f64 = 0.75;

/// The keys of the span: the switch that asks for it and its two fields.
pub(super) struct Span {
    pub(super) switch: SwitchKey,
    start: FieldKey,
    end: FieldKey,
}

impl Span {
    /// The keys of a fresh take.
    pub(super) fn new() -> Result<Span, PartFault> {
        Ok(Span {
            switch: SwitchKey::new("span")?,
            start: FieldKey::new("span-start")?,
            end: FieldKey::new("span-end")?,
        })
    }

    /// The switch "Span of the edge", unticked as a fresh take opens: ticked, each edge is rounded from the start to
    /// the end of its span only, the rest left sharp and each end cut square.
    pub(super) fn switch(&self) -> qymcad_tool::SwitchSpec {
        let mut spec = kit::switch(&self.switch, key!("cmd-fillet-span"));
        spec.hint = Some(builtin(key!("cmd-fillet-span-hint")));
        spec.default = Lit::Off;
        spec
    }

    /// The two fields of the span at the edges, shown while the switch is ticked.
    pub(super) fn fields(&self, edges: &SlotKey) -> [qymcad_tool::FieldSpec; 2] {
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
        [
            field(&self.start, key!("f-part-start"), FeatureField::PartStart, SPAN_START),
            field(&self.end, key!("f-part-end"), FeatureField::PartEnd, SPAN_END),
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

    /// The switch of a fillet reopened.
    pub(super) fn read_back(&self, partial: &FilletPartial, state: &mut ToolState) {
        let lit = match partial {
            FilletPartial::Whole => Lit::Off,
            FilletPartial::Span { .. } => Lit::On,
        };
        kit::set_switch(state, &self.switch, lit);
    }
}
