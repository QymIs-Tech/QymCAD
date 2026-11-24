//! THE SIZE OF A FILLET ON ITS BAR: what the size is (by the radius, by a chord across the edge, a full round), the
//! curve across it (circular, conic, continuous in curvature) and the fields each takes - the radius, the chord, the
//! shoulder of a conic, the weight of the tangency. The one job owned here: these mode groups and fields.

use qymcad_doc::{FeatureCode, FeatureField, FilletSection};
use qymcad_phrase::key;
use qymcad_tool::kit::builtin;
use qymcad_tool::{ChoiceKey, FieldKey, ModeKey, SlotKey, Wanted, usual};

use super::super::kit::{self, FieldDraft};
use super::{FILLET_CHORD, FILLET_RADIUS, FILLET_RHO};
use crate::common::PartFault;

/// THE MODE "BY RADIUS / BY CHORD / FULL ROUND" of the fillet, by the radius as a fresh take opens: a list, as the rule
/// of the edges is: as buttons beside those of the profile they wrap the bar to a second row once an edge is picked, at
/// a width of 1280.
pub(super) fn by_mode(by: &By) -> qymcad_tool::ModeGroup {
    crate::common::listed(
        key!("cmd-mode"),
        kit::modes(
            &by.group,
            &by.radius,
            vec![
                kit::choice(&by.radius, builtin(key!("cmd-by-radius"))),
                kit::choice(&by.chord, builtin(key!("cmd-by-chord"))),
                kit::choice(&by.full, builtin(key!("cmd-by-full-round"))),
            ],
        ),
    )
}

/// THE MODE "PROFILE" of the fillet - the curve across it: circular as a fresh take opens, conic, or curvature
/// continuous; a list, as [`by_mode`] is.
pub(super) fn profile_mode(profile: &Profile) -> qymcad_tool::ModeGroup {
    crate::common::listed(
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
}

impl By {
    /// The keys of the mode of the size: by the radius, by the chord, a full round.
    pub(super) fn new() -> Result<By, PartFault> {
        Ok(By {
            group: ModeKey::new("by")?,
            radius: ChoiceKey::new("by-radius")?,
            chord: ChoiceKey::new("by-chord")?,
            full: ChoiceKey::new("by-full-round")?,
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

/// The weight of the tangency of a fresh take: the curve the kernel lays of itself.
pub(super) const TANGENCY_WEIGHT: f64 = 1.0;
