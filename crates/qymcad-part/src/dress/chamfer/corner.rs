//! The group "Corner" of a chamfer: how its bevels meet at a corner of three, offered by the bar, read from it and
//! laid back on a reopen.

use qymcad_doc::ChamferCorner;
use qymcad_doc::{FeatureCode, FeatureField};
use qymcad_phrase::key;
use qymcad_tool::kit::builtin;
use qymcad_tool::{ChoiceKey, FieldKey, ModeKey, SlotKey, Wanted, usual};

use super::super::kit;
use crate::common::PartFault;

/// The group "Corner" of a chamfer: how its bevels meet at a corner of three - a flat patch, mitre lines, or a smooth
/// patch with each bevel standing back.
pub(super) struct Corner {
    pub(super) group: ModeKey,
    pub(super) flat: ChoiceKey,
    pub(super) mitre: ChoiceKey,
    pub(super) blend: ChoiceKey,
}

impl Corner {
    /// The field of how far each bevel stands back from a corner it blends, at the edges `edges`, shown while the
    /// corner is blended; `opens` its number on a fresh take.
    pub(super) fn setback_field(&self, key: &FieldKey, edges: &SlotKey, opens: f64) -> qymcad_tool::FieldSpec {
        kit::field(kit::FieldDraft {
            key: key.clone(),
            caption: key!("f-corner-setback"),
            kind: FeatureCode::Chamfer,
            field: FeatureField::Distance,
            default: opens,
            at: edges.clone(),
            shown: kit::when_mode(&self.group, &self.blend),
        })
    }

    pub(super) fn new() -> Result<Corner, PartFault> {
        Ok(Corner {
            group: ModeKey::new("corner")?,
            flat: ChoiceKey::new("flat")?,
            mitre: ChoiceKey::new("mitre")?,
            blend: ChoiceKey::new("blend")?,
        })
    }

    /// The group as the bar offers it.
    pub(super) fn mode(&self) -> qymcad_tool::ModeGroup {
        kit::captioned(
            key!("cmd-chamfer-corner"),
            kit::modes(
                &self.group,
                &self.flat,
                vec![
                    kit::choice(&self.flat, builtin(key!("cmd-corner-flat"))),
                    kit::choice(&self.mitre, builtin(key!("cmd-corner-mitre"))),
                    kit::choice(&self.blend, builtin(key!("cmd-corner-blend"))),
                ],
            ),
        )
    }

    /// The corner the bar asks, the setback of a blended one read from `setback`.
    pub(super) fn corner_of(&self, inputs: usual::Inputs<'_>, setback: &FieldKey) -> Result<ChamferCorner, Wanted> {
        Ok(if kit::chosen(inputs, &self.group, &self.mitre) {
            ChamferCorner::Mitre
        } else if kit::chosen(inputs, &self.group, &self.blend) {
            ChamferCorner::Blend { setback: kit::value(inputs, setback)? }
        } else {
            ChamferCorner::Flat
        })
    }

    /// The choice of a corner reopened.
    pub(super) fn choice_of(&self, corner: &ChamferCorner) -> &ChoiceKey {
        match corner {
            ChamferCorner::Flat => &self.flat,
            ChamferCorner::Mitre => &self.mitre,
            ChamferCorner::Blend { .. } => &self.blend,
        }
    }
}
