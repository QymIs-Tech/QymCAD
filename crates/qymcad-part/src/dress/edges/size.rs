//! THE SIZE OF A FILLET ON ITS BAR: what the size is (by the radius, by a chord across the edge, a full round, two
//! legs), the curve across it (circular, conic, continuous in curvature) and the fields each takes - the radius, the
//! chord, the shoulder of a conic, the weight of the tangency - and the size the fillet records as its radius. The one
//! job owned here: these mode groups and fields and the size they give.

use qymcad_doc::{FeatureCode, FeatureField, FilletSection};
use qymcad_phrase::key;
use qymcad_tool::kit::builtin;
use qymcad_tool::{ChoiceKey, FieldKey, ModeKey, SlotKey, Wanted, usual};

use super::super::kit::{self, FieldDraft};
use super::{FILLET_CHORD, FILLET_RADIUS, FILLET_RHO};
use crate::common::PartFault;

/// THE MODE "BY RADIUS / BY CHORD / FULL ROUND" of the fillet, by the radius as a fresh take opens.
pub(super) fn by_mode(by: &By) -> qymcad_tool::ModeGroup {
    crate::common::captioned(
        key!("cmd-mode"),
        kit::modes(
            &by.group,
            &by.radius,
            vec![
                kit::choice(&by.radius, builtin(key!("cmd-by-radius"))),
                kit::choice(&by.chord, builtin(key!("cmd-by-chord"))),
                kit::choice(&by.full, builtin(key!("cmd-by-full-round"))),
                kit::choice(&by.legs, builtin(key!("cmd-by-two-legs"))),
            ],
        ),
    )
}

/// THE MODE "PROFILE" of the fillet - the curve across it: circular as a fresh take opens, conic, or curvature
/// continuous.
pub(super) fn profile_mode(profile: &Profile) -> qymcad_tool::ModeGroup {
    crate::common::captioned(
        key!("cmd-profile"),
        kit::modes(
            &profile.group,
            &profile.circular,
            vec![
                kit::choice(&profile.circular, builtin(key!("cmd-profile-circular"))),
                kit::choice(&profile.conic, builtin(key!("cmd-profile-conic"))),
                kit::choice(&profile.curvature, builtin(key!("cmd-profile-curvature"))),
            ],
        ),
    )
}

/// The mode group of the curve across a fillet, its three choices, and the field of the weight of its tangency.
pub(super) struct Profile {
    pub(super) group: ModeKey,
    pub(super) circular: ChoiceKey,
    pub(super) conic: ChoiceKey,
    pub(super) curvature: ChoiceKey,
    /// The field of the weight of the tangency of the curve continuous in curvature.
    pub(super) weight: FieldKey,
}

impl Profile {
    pub(super) fn new() -> Result<Profile, PartFault> {
        Ok(Profile {
            group: ModeKey::new("profile")?,
            circular: ChoiceKey::new("circular")?,
            conic: ChoiceKey::new("conic")?,
            curvature: ChoiceKey::new("curvature")?,
            weight: FieldKey::new("tangency-weight")?,
        })
    }

    /// The curve across the fillet the choice of `inputs` names, the shoulder of a conic read from `rho`.
    pub(super) fn section(&self, inputs: usual::Inputs<'_>, rho: &FieldKey) -> Result<FilletSection, Wanted> {
        Ok(if kit::chosen(inputs, &self.group, &self.conic) {
            FilletSection::Conic { rho: kit::value(inputs, rho)? }
        } else if kit::chosen(inputs, &self.group, &self.curvature) {
            FilletSection::CurvatureContinuous
        } else {
            FilletSection::Circular
        })
    }
}

/// The mode group of what the size of a fillet is, and its three choices.
pub(super) struct By {
    pub(super) group: ModeKey,
    pub(super) radius: ChoiceKey,
    pub(super) chord: ChoiceKey,
    /// A full round: the face clicked is replaced by a rounding touching it and its two sides.
    pub(super) full: ChoiceKey,
    /// Two legs: the first on the first face of each edge, the second on the other.
    pub(super) legs: ChoiceKey,
}

impl By {
    /// The keys of the mode of the size: by the radius, by the chord, a full round.
    pub(super) fn new() -> Result<By, PartFault> {
        Ok(By {
            group: ModeKey::new("by")?,
            radius: ChoiceKey::new("by-radius")?,
            chord: ChoiceKey::new("by-chord")?,
            full: ChoiceKey::new("by-full-round")?,
            legs: ChoiceKey::new("by-two-legs")?,
        })
    }
}

/// The keys the fields of the size of a fillet are laid by.
pub(super) struct SizeKeys<'a> {
    pub(super) radius: &'a FieldKey,
    pub(super) chord: &'a FieldKey,
    pub(super) rho: &'a FieldKey,
    pub(super) edges: &'a SlotKey,
    pub(super) by: &'a By,
    pub(super) profile: &'a Profile,
}

/// The fields of the size of a fillet at its edges: the radius by the radius, the chord by a chord, the shoulder of a
/// conic profile.
pub(super) fn size_fields(keys: &SizeKeys<'_>) -> Vec<qymcad_tool::FieldSpec> {
    let SizeKeys { radius, chord, rho, edges, by, profile } = *keys;
    vec![
        kit::field(FieldDraft {
            key: radius.clone(),
            caption: key!("f-radius"),
            kind: FeatureCode::Fillet,
            field: FeatureField::Radius,
            default: FILLET_RADIUS,
            at: edges.clone(),
            shown: kit::when_mode(&by.group, &by.radius),
        }),
        kit::field(FieldDraft {
            key: chord.clone(),
            caption: key!("f-chord"),
            kind: FeatureCode::Fillet,
            field: FeatureField::Radius,
            default: FILLET_CHORD,
            at: edges.clone(),
            shown: kit::when_mode(&by.group, &by.chord),
        }),
        kit::field(FieldDraft {
            key: rho.clone(),
            caption: key!("f-rho"),
            kind: FeatureCode::Fillet,
            field: FeatureField::Rho,
            default: FILLET_RHO,
            at: edges.clone(),
            shown: kit::when_mode(&profile.group, &profile.conic),
        }),
        kit::field(FieldDraft {
            key: profile.weight.clone(),
            caption: key!("f-tangency-weight"),
            kind: FeatureCode::Fillet,
            field: FeatureField::TangencyWeight,
            default: TANGENCY_WEIGHT,
            at: edges.clone(),
            shown: kit::when_mode(&profile.group, &profile.curvature),
        }),
    ]
}

impl super::Fillet {
    /// THE SIZE THE FILLET RECORDS AS ITS RADIUS: the first leg of two legs, the chord by a chord, the radius by the
    /// radius; a full round reads no radius - the kernel finds the one its faces hold - and keeps the opening one.
    pub(super) fn sized(
        &self,
        inputs: usual::Inputs<'_>,
        first: Option<qymcad_doc::Value>,
    ) -> Result<qymcad_doc::Value, Wanted> {
        if let Some(first) = first {
            return Ok(first);
        }
        if kit::chosen(inputs, &self.by.group, &self.by.full) {
            return Ok(qymcad_doc::Value::literal(FILLET_RADIUS));
        }
        let chorded = kit::chosen(inputs, &self.by.group, &self.by.chord);
        kit::value(inputs, if chorded { &self.chord } else { &self.radius })
    }
}

/// The keys of the two legs of a fillet of two legs.
pub(super) struct LegKeys {
    /// The first leg, on the first face of each edge.
    pub(super) first: FieldKey,
    /// The second leg, on the other face.
    pub(super) second: FieldKey,
}

impl LegKeys {
    /// The keys of the two legs.
    pub(super) fn new() -> Result<LegKeys, PartFault> {
        Ok(LegKeys { first: FieldKey::new("first-leg")?, second: FieldKey::new("second-leg")? })
    }
}

/// The second leg of a fresh take: twice the first, so the rounding a person sees at once is plainly uneven.
pub(super) const FILLET_SECOND_LEG: f64 = 2.0 * FILLET_RADIUS;

/// The weight of the tangency of a fresh take: the curve the kernel lays of itself.
pub(super) const TANGENCY_WEIGHT: f64 = 1.0;
