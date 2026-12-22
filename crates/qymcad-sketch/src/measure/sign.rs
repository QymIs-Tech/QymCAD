//! The sign before a round value in the box of a dimension: "R" for a radius, the diameter's sign for a diameter,
//! chosen from a list to switch the value between them, as the released box of a dimension led a round value by its
//! sign (`dim_rows`). The one job owned here: which size a round dimension's box shows, the number in its field written
//! anew as the other size when the sign is changed, and the switch of a dimension held in the other size.

use qymcad_doc::{AnyId, ConstraintKind, DimensionValue, InputSlot, RoundSize, ValueInput};
use qymcad_ops::{BatchStep, DimSwitch, OpRequest, SketchOp, StepDoes, SwitchDimension};
use qymcad_phrase::key;
use qymcad_tool::{
    BoxCell, BoxField, BoxLayout, BoxRow, BoxSection, ChoiceKey, FactKey, FieldEntry, FieldInput, FieldKey, GroupPlace,
    ModeGroup, ModeIs, ModeKey, Shown, SwitchKey, ToolRead, ToolState,
};

use super::shared::builtin;
use crate::common::named;
use qymcad_tool::kit::KitFault;
use qymcad_tool::kit::{choice, hinted};

/// The sign of a round value and its two choices.
pub(super) struct RoundSign {
    /// The sign.
    sign: ModeKey,
    /// The diameter shown.
    by_diameter: ChoiceKey,
    /// The radius shown.
    by_radius: ChoiceKey,
    /// The fact of a dimension reopened that measures a round curve: the sign stands in its box.
    round: FactKey,
}

impl RoundSign {
    /// The sign, its names checked.
    pub(super) fn new() -> Result<RoundSign, KitFault> {
        Ok(RoundSign {
            sign: named("sign", ModeKey::new)?,
            by_diameter: named("by-diameter", ChoiceKey::new)?,
            by_radius: named("by-radius", ChoiceKey::new)?,
            round: named("round-held", FactKey::new)?,
        })
    }

    /// The group in the box, shown while `shown` holds.
    pub(super) fn group(&self, shown: Shown) -> ModeGroup {
        let hint = builtin(key!("sk-toggle-rad-dia"));
        ModeGroup {
            place: GroupPlace::Row,
            key: self.sign.clone(),
            caption: None,
            choices: vec![
                hinted(choice(&self.by_diameter, builtin(key!("sk-sign-diameter"))), hint.clone()),
                hinted(choice(&self.by_radius, builtin(key!("sk-sign-radius"))), hint),
            ],
            default: self.by_diameter.clone(),
            shown,
        }
    }

    /// The fact of a dimension reopened that measures a round curve.
    pub(super) fn round(&self) -> &FactKey {
        &self.round
    }

    /// The row of the value led by the sign, "ref." after it: while the sign is hidden, the value's own caption.
    pub(super) fn layout(&self, value: &FieldKey, reference: &SwitchKey) -> BoxLayout {
        let field = BoxCell::Field(BoxField { key: value.clone(), tag: None, reference: Some(reference.clone()) });
        let row = BoxRow { caption: None, cells: vec![field] }.led(&self.sign);
        BoxLayout { sections: vec![BoxSection::plain(vec![row])], foot: Vec::new() }
    }

    /// The size the sign shows, once one is set.
    pub(super) fn size(&self, state: &ToolState) -> Option<RoundSize> {
        match state.choice(&self.sign) {
            Some(choice) if *choice == self.by_diameter => Some(RoundSize::Diameter),
            Some(choice) if *choice == self.by_radius => Some(RoundSize::Radius),
            Some(_) | None => None,
        }
    }

    /// The choice of the sign that shows `size`.
    pub(super) fn showing(&self, size: RoundSize) -> ModeIs {
        let choice = match size {
            RoundSize::Diameter => self.by_diameter.clone(),
            RoundSize::Radius => self.by_radius.clone(),
        };
        ModeIs { group: self.sign.clone(), choice }
    }

    /// The sign set to show `size`.
    pub(super) fn set(&self, state: &mut ToolState, size: RoundSize) {
        let ModeIs { group, choice } = self.showing(size);
        state.modes.insert(group, choice);
    }

    /// The sign changed: the number in `value` written anew as the size the sign shows now, half a diameter or twice a
    /// radius; a formula stays as it was typed. `None` for any other choice.
    pub(super) fn chose(&self, state: &ToolState, mode: &ModeIs, value: &FieldKey) -> Option<ToolState> {
        if mode.group != self.sign {
            return None;
        }
        let shown = self.size(state)?;
        let entry = state.entry(value)?;
        let FieldInput::Parsed(ValueInput::Literal(number)) = entry.input else { return None };
        let anew = match shown {
            RoundSize::Diameter => number * 2.0,
            RoundSize::Radius => number / 2.0,
        };
        let mut next = state.clone();
        let mut written = FieldEntry::of_input(&ValueInput::Literal(anew), entry.origin);
        written.name = entry.name.clone();
        next.fields.insert(value.clone(), written);
        Some(next)
    }
}

/// The size a round dimension `held` measures, when it is one.
pub(crate) fn held_round(held: DimensionValue, read: &ToolRead<'_>) -> Option<RoundSize> {
    let sketch = read.doc.sketch(held.sketch)?;
    let ConstraintKind::Diameter { centre: _, size } = sketch.constraints.get(held.constraint)?.kind else {
        return None;
    };
    Some(size)
}

/// The dimension a box reopened edits, when it edits one.
pub(super) fn reopened_dimension(state: &ToolState, read: &ToolRead<'_>) -> Option<DimensionValue> {
    let record @ AnyId::Constraint(constraint) = state.editing.record()? else { return None };
    Some(DimensionValue { sketch: read.doc.sketch_of(record)?, constraint })
}

/// The step that switches `held` to measure `shown`, when it measures the other size; made for `field`.
pub(crate) fn switch_step(
    held: DimensionValue,
    shown: Option<RoundSize>,
    field: &FieldKey,
    read: &ToolRead<'_>,
) -> Option<BatchStep> {
    let shown = shown?;
    if held_round(held, read)? == shown {
        return None;
    }
    let switch = SwitchDimension { sketch: held.sketch, constraint: held.constraint, to: DimSwitch::Round(shown) };
    Some(BatchStep {
        at: Some(InputSlot { code: field.code().clone() }),
        does: StepDoes::Request(OpRequest::Sketch(SketchOp::SwitchDimension(switch))),
    })
}
