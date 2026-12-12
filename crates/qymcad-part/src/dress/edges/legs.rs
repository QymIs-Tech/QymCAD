//! THE TWO LEGS OF A FILLET on its bar: the mode "Two legs", the fields of the first and the second leg at the edges;
//! by a chord, the field "Tilt" and the ring about the first edge that turns the chord, so its legs on the two faces
//! differ; the first face of each edge taken as the kernel's first side by the axes, and the arrow of the first leg of
//! each edge clicked to flip it - the edges turned kept as a chamfer of two distances keeps them
//! ([`super::super::turning`]). The one job owned here: what the fillet records of its legs and reads back of them.

use qymcad_doc::ValueInput;
use qymcad_doc::{ChamferReference, FaceOfPair, FeatureCode, FeatureField, FilletLegs, LegOrder};
use qymcad_math::{Relative, tol};
use qymcad_phrase::key;
use qymcad_tool::{
    Condition, Drives, FieldKey, HandleItem, HandleKey, HandleKind, HandlePlace, HandleRate, HandleSpec, Shown,
    SlotKey, ToolRead, ToolState, Wanted, usual,
};

use super::super::kit::{self, FieldDraft};
use super::super::turning::Turning;
use super::FILLET_RADIUS;
use super::size::{By, FILLET_SECOND_LEG, LegKeys};
use crate::common::PartFault;
use crate::common::mode_is;

/// The legs of a fillet: their fields, the tilt of its chord and its ring, and the edges turned.
pub(super) struct Legs {
    pub(super) keys: LegKeys,
    /// The tilt of the chord.
    pub(super) tilt: FieldKey,
    /// The ring about the first edge that turns the chord.
    ring: HandleKey,
    /// The edges turned, the arrows that turn them and the clicks that let them go: the chamfer's door.
    pub(super) turning: Turning,
}

impl Legs {
    /// The keys of the legs and of the edges turned.
    pub(super) fn new() -> Result<Legs, PartFault> {
        Ok(Legs {
            keys: LegKeys::new()?,
            tilt: FieldKey::new("chord-tilt")?,
            ring: HandleKey::new("tilt-ring")?,
            turning: Turning::new()?,
        })
    }

    /// Lays the fields of the two legs at `edges`, the slot of the edges turned and the arrow of the first leg of each
    /// edge into `spec`, the legs shown under the mode "Two legs" and the tilt of the chord and its ring by a chord;
    /// the edges turned stand under both; the numbers typed are kept for the next take.
    pub(super) fn lay(&self, spec: &mut qymcad_tool::ToolSpec, by: &By, edges: &SlotKey) {
        let leg = |key: &FieldKey, caption, field, default| {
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
        spec.fields.push(kit::field(FieldDraft {
            key: self.tilt.clone(),
            caption: key!("f-chord-tilt"),
            kind: FeatureCode::Fillet,
            field: FeatureField::ChordTilt,
            default: 0.0,
            at: edges.clone(),
            shown: kit::when_mode(&by.group, &by.chord),
        }));
        spec.handles.push(HandleSpec::of_command(&self.ring, HandleKind::Ring, Drives::Field(self.tilt.clone())));
        // the edges turned stand wherever the legs differ: two legs, or a chord turned
        let uneven = Shown::When(Condition::Any(vec![mode_is(&by.group, &by.legs), mode_is(&by.group, &by.chord)]));
        spec.slots.push(self.turning.slot(&uneven));
        spec.handles.push(self.turning.handle());
        kit::keeping(spec, &[&self.keys.first, &self.keys.second, &self.tilt]);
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
        let turned = || self.turning.recorded(inputs, source, read);
        let reference =
            |turned| ChamferReference { face: None, otherwise: FaceOfPair::First, order: LegOrder::Axes, turned };
        if kit::chosen(inputs, &by.group, &by.chord) {
            // a chord turned by a tilt typed; a tilt of a plain nothing lays the chord evenly, as it always did
            let tilt = kit::value(inputs, &self.tilt)?;
            if matches!(tilt.input(), ValueInput::Literal(deg) if deg.abs() <= tol::VALUE) {
                return Ok(Recorded { legs: FilletLegs::Equal, first: None });
            }
            return Ok(Recorded { legs: FilletLegs::Tilted { tilt, reference: reference(turned()) }, first: None });
        }
        if !kit::chosen(inputs, &by.group, &by.legs) {
            return Ok(Recorded { legs: FilletLegs::Equal, first: None });
        }
        let second = kit::value(inputs, &self.keys.second)?;
        let reference = reference(turned());
        Ok(Recorded { legs: FilletLegs::Two { second, reference }, first: Some(kit::value(inputs, &self.keys.first)?) })
    }

    /// The legs read back on a reopen: the mode "Two legs" chosen and its edges turned put back, the second leg's
    /// field filled by its name with the reopen's other fields.
    pub(super) fn read_back(&self, legs: &FilletLegs, source: qymcad_doc::BodyRef, by: &By, state: &mut ToolState) {
        let reference = match legs {
            FilletLegs::Equal => return,
            FilletLegs::Two { second: _, reference } => {
                kit::set_mode(state, &by.group, &by.legs);
                reference
            }
            // the chord's own mode is set by the record's `by`; its tilt is filled by its name
            FilletLegs::Tilted { tilt: _, reference } => reference,
        };
        self.turning.read_back(state, source, &reference.turned);
    }
}

impl Legs {
    /// THE RING THAT TURNS THE CHORD, by a chord only: at the middle of the first edge picked, about the edge, a degree
    /// dragged a degree of the tilt. None before an edge is picked or while it is not built.
    pub(super) fn ring_place(
        &self,
        state: &ToolState,
        edges: &SlotKey,
        by: &By,
        read: &ToolRead<'_>,
    ) -> Option<HandlePlace> {
        if state.choice(&by.group) != Some(&by.chord) {
            return None;
        }
        let edge = state.values(edges).iter().find_map(crate::common::element_of)?.sub;
        let middle = read.facts.edge_at(edge.body()?, &crate::common::bare(edge.name()), Relative::of(MIDDLE))?;
        Some(HandlePlace {
            handle: self.ring.clone(),
            at: middle.at,
            dir: middle.along,
            rate: HandleRate::AsDragged,
            item: HandleItem::Whole,
        })
    }
}

/// The share of the first edge the ring stands at: its middle.
const MIDDLE: f64 = 0.5;

/// What the fillet records of its legs.
pub(super) struct Recorded {
    /// The legs.
    pub(super) legs: FilletLegs,
    /// The first leg, the radius of a fillet of two legs; `None` for equal legs.
    pub(super) first: Option<qymcad_doc::Value>,
}
