//! THE TWO LEGS OF A FILLET on its bar: the mode "Two legs", the fields of the first and the second leg at the edges,
//! the first face of each edge taken as the kernel's first side by the axes, and the arrow of the first leg of each
//! edge clicked to flip it - the edges turned kept as a chamfer of two distances keeps them
//! ([`super::super::turning`]). The one job owned here: what the fillet records of its legs and reads back of them.

use qymcad_doc::{ChamferReference, FaceOfPair, FeatureCode, FeatureField, FilletLegs, LegOrder};
use qymcad_phrase::key;
use qymcad_tool::{SlotKey, ToolRead, ToolState, Wanted, usual};

use super::super::kit::{self, FieldDraft};
use super::super::turning::Turning;
use super::FILLET_RADIUS;
use super::size::{By, FILLET_SECOND_LEG, LegKeys};
use crate::common::PartFault;

/// The legs of a fillet: their fields and the edges turned.
pub(super) struct Legs {
    pub(super) keys: LegKeys,
    /// The edges turned, the arrows that turn them and the clicks that let them go: the chamfer's door.
    pub(super) turning: Turning,
}

impl Legs {
    /// The keys of the legs and of the edges turned.
    pub(super) fn new() -> Result<Legs, PartFault> {
        Ok(Legs { keys: LegKeys::new()?, turning: Turning::new()? })
    }

    /// Lays the fields of the two legs at `edges`, the slot of the edges turned and the arrow of the first leg of each
    /// edge into `spec`, shown under the mode "Two legs" only; the legs typed are kept for the next take.
    pub(super) fn lay(&self, spec: &mut qymcad_tool::ToolSpec, by: &By, edges: &SlotKey) {
        let leg = |key: &qymcad_tool::FieldKey, caption, field, default| {
            kit::field(FieldDraft {
                key: key.clone(),
                caption,
                kind: FeatureCode::Fillet,
                field,
                default,
                at: edges.clone(),
                shown: kit::when_mode(&by.group, &by.legs),
            })
        };
        spec.fields.push(leg(&self.keys.first, key!("cmd-leg1"), FeatureField::Radius, FILLET_RADIUS));
        spec.fields.push(leg(&self.keys.second, key!("cmd-leg2"), FeatureField::FilletSecond, FILLET_SECOND_LEG));
        spec.slots.push(self.turning.slot(&kit::when_mode(&by.group, &by.legs)));
        spec.handles.push(self.turning.handle());
        kit::keeping(spec, &[&self.keys.first, &self.keys.second]);
    }

    /// What the fillet records of its legs, and the field its radius - the first leg - is read from: two legs under the
    /// mode "Two legs", the first face of each edge its first side by the axes, the edges turned by their arrows; equal
    /// legs otherwise, the radius read where the caller reads it.
    pub(super) fn record(
        &self,
        inputs: usual::Inputs<'_>,
        by: &By,
        read: &ToolRead<'_>,
        source: qymcad_doc::BodyRef,
    ) -> Result<Recorded, Wanted> {
        if !kit::chosen(inputs, &by.group, &by.legs) {
            return Ok(Recorded { legs: FilletLegs::Equal, first: None });
        }
        let second = kit::value(inputs, &self.keys.second)?;
        let turned = self.turning.recorded(inputs, source, read);
        let reference = ChamferReference { face: None, otherwise: FaceOfPair::First, order: LegOrder::Axes, turned };
        Ok(Recorded { legs: FilletLegs::Two { second, reference }, first: Some(kit::value(inputs, &self.keys.first)?) })
    }

    /// The legs read back on a reopen: the mode "Two legs" chosen and its edges turned put back, the second leg's
    /// field filled by its name with the reopen's other fields.
    pub(super) fn read_back(&self, legs: &FilletLegs, source: qymcad_doc::BodyRef, by: &By, state: &mut ToolState) {
        let FilletLegs::Two { second: _, reference } = legs else { return };
        kit::set_mode(state, &by.group, &by.legs);
        self.turning.read_back(state, source, &reference.turned);
    }
}

/// What the fillet records of its legs.
pub(super) struct Recorded {
    /// The legs.
    pub(super) legs: FilletLegs,
    /// The first leg, the radius of a fillet of two legs; `None` for equal legs.
    pub(super) first: Option<qymcad_doc::Value>,
}
