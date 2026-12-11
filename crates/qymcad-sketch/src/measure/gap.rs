//! The switch of the edges of a gap between circles, in the row of the value of a dimension reopened: "edge <->"
//! turns each end taken at an edge of its circle to the other edge, near for far, as the released press of the box of
//! a dimension did (`dim_rows`: `sk-edge-toggle`, under the pointer `sk-near-far-edge`); and the gap of what is
//! selected laid at once from the menu. The one job owned here: the switch, the fact of a gap reopened that shows it,
//! the step that turns the edges at Enter, and the gap laid from a selection.

use qymcad_doc::{
    AnyId, ConstraintKind, DimMode, DimensionValue, EdgeEnd, EdgeSide, InputSlot, ItemRef, SketchRec, ValueInput,
};
use qymcad_ops::{
    AddDimension, BatchStep, DimSwitch, GapSides, HeldSize, OpRequest, SketchOp, StepDoes, SwitchDimension,
};
use qymcad_phrase::key;
use qymcad_tool::{
    Condition, FactKey, FieldEntry, FieldKey, Lit, Shown, SwitchIs, SwitchKey, SwitchLook, SwitchSpec, ToolRead,
    ToolState,
};

use super::geometry;
use super::shared::{Sheet, builtin};
use crate::common::named;
use qymcad_tool::kit::KitFault;

/// The switch of the edges of a gap and the fact of a gap reopened.
pub(super) struct GapEdges {
    /// The switch: lit, each end at an edge goes to the other edge at Enter.
    switch: SwitchKey,
    /// The fact of a dimension reopened that measures a gap between circles: the switch stands in its box.
    gap: FactKey,
}

impl GapEdges {
    /// The switch, its names checked.
    pub(super) fn new() -> Result<GapEdges, KitFault> {
        Ok(GapEdges { switch: named("other-edges", SwitchKey::new)?, gap: named("gap-held", FactKey::new)? })
    }

    /// The switch on the bar of the box, shown while a gap is reopened.
    pub(super) fn spec(&self) -> SwitchSpec {
        SwitchSpec {
            look: SwitchLook::Tick,
            key: self.switch.clone(),
            word: builtin(key!("sk-edge-toggle")),
            default: Lit::Off,
            shown: Shown::When(Condition::Fact(self.gap.clone())),
            hint: Some(builtin(key!("sk-near-far-edge"))),
        }
    }

    /// The switch, as the row of the value lays it.
    pub(super) fn switch(&self) -> &SwitchKey {
        &self.switch
    }

    /// The fact set on a dimension reopened that measures a gap between circles.
    pub(super) fn reopened(&self, state: &mut ToolState, held: DimensionValue, read: &ToolRead<'_>) {
        if held_gap(held, read).is_some() {
            let _new = state.facts.insert(self.gap.clone());
        }
    }

    /// The switch set: the number in `value` written anew as the geometry measures the gap at the edges it will be
    /// taken at - the other edges lit, the edges laid off - so Enter sets what the person sees and nothing moves, as the
    /// released press took the value from the geometry. `None` for any other switch.
    pub(super) fn switched(
        &self,
        state: &ToolState,
        switch: &SwitchIs,
        value: &FieldKey,
        read: &ToolRead<'_>,
    ) -> Option<ToolState> {
        if switch.key != self.switch {
            return None;
        }
        let held = super::sign::reopened_dimension(state, read)?;
        let sketch = read.doc.sketch(held.sketch)?;
        let ConstraintKind::EdgeDistance { first, second } = sketch.constraints.get(held.constraint)?.kind else {
            return None;
        };
        let turn = |end: EdgeEnd| match switch.is {
            Lit::On => EdgeEnd { side: other(end.side), ..end },
            Lit::Off => end,
        };
        let kind = ConstraintKind::EdgeDistance { first: turn(first), second: turn(second) };
        let measured = geometry::measured(Sheet::open(read)?, &kind)?;
        let entry = state.entry(value)?;
        let mut next = state.clone();
        let mut written = FieldEntry::of_input(&ValueInput::Literal(measured), entry.origin);
        written.name = entry.name.clone();
        next.fields.insert(value.clone(), written);
        Some(next)
    }

    /// The step that turns the edges of `held` at Enter, when the switch is lit; made for `field`.
    pub(super) fn step(
        &self,
        state: &ToolState,
        held: DimensionValue,
        field: &FieldKey,
        read: &ToolRead<'_>,
    ) -> Option<BatchStep> {
        if state.lit(&self.switch) != Lit::On {
            return None;
        }
        let now = held_gap(held, read)?;
        let sides = GapSides { first: other(now.first), second: other(now.second) };
        let switch = SwitchDimension { sketch: held.sketch, constraint: held.constraint, to: DimSwitch::Gap(sides) };
        Some(BatchStep {
            at: Some(InputSlot { code: field.code().clone() }),
            does: StepDoes::Request(OpRequest::Sketch(SketchOp::SwitchDimension(switch))),
        })
    }
}

/// Where each end of the gap `held` measures is taken, when it measures one.
fn held_gap(held: DimensionValue, read: &ToolRead<'_>) -> Option<GapSides> {
    let sketch = read.doc.sketch(held.sketch)?;
    let ConstraintKind::EdgeDistance { first, second } = sketch.constraints.get(held.constraint)?.kind else {
        return None;
    };
    Some(GapSides { first: first.side, second: second.side })
}

/// The other edge of a circle: near for far and far for near; a centre stays a centre.
fn other(side: EdgeSide) -> EdgeSide {
    match side {
        EdgeSide::Centre => EdgeSide::Centre,
        EdgeSide::Near => EdgeSide::Far,
        EdgeSide::Far => EdgeSide::Near,
    }
}

/// THE EDGE DISTANCE OF WHAT IS SELECTED, LAID AT ONCE, as the released menu laid it (`sketch_context_menu`: the
/// gap measured as the sketch stands, driving, its label at its own place, `finish_dim`): two ends in the order
/// picked, a point at itself and a circle or an arc at its edge nearer the other end, at least one of them round.
/// `None` for anything else, the menu's item then greyed. A gap the others hold already is laid as a reference, as the
/// tool lays one.
pub(crate) fn gap_at_once(sketch: &SketchRec, picked: &[ItemRef]) -> Option<OpRequest> {
    let end = |item: &ItemRef| match item {
        ItemRef::Record(AnyId::SketchPoint(point)) if sketch.points.contains(*point) => {
            Some(EdgeEnd { centre: *point, side: EdgeSide::Centre })
        }
        ItemRef::Record(AnyId::Entity(curve)) => {
            sketch.entities.get(*curve)?.kind.round_centre().map(|centre| EdgeEnd { centre, side: EdgeSide::Near })
        }
        ItemRef::Record(_) | ItemRef::Body(_) | ItemRef::Laid(_) => None,
    };
    let [first, second] = picked else { return None };
    let (first, second) = (end(first)?, end(second)?);
    if first.side == EdgeSide::Centre && second.side == EdgeSide::Centre {
        return None;
    }
    let sheet = Sheet::of(sketch);
    let kind = ConstraintKind::EdgeDistance { first, second };
    let number = geometry::measured(sheet, &kind)?;
    Some(OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch: sketch.id,
        label: geometry::label(sheet, &kind, None),
        kind,
        value: ValueInput::Literal(number),
        mode: DimMode::Driving,
        name: None,
        if_held: HeldSize::Reference,
    })))
}
