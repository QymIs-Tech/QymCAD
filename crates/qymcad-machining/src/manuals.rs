//! A manual step of the Machining's section as a request names it: its words in its field, its setup chosen in its
//! group. The one job owned here: a request on a manual step read into the step it asks ([`qymcad_cam::ManualStep`]),
//! and the key of the choice of a setup.

use qymcad_cam::{CamSection, ManualStep, SetupId, StepWords};
use qymcad_doc::Refusal;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::{ChoiceKey, SectionRequest};

use crate::named::{SectionRecord, SetupSort};
use crate::section::told;

/// The field of the words.
pub(crate) const WORDS: &str = "words";
/// The mode group of the setup the step stands in: its choices are the setups of the section, after the last one made.
pub(crate) const SETUP: &str = "setup";
/// The choice of the last setup made.
pub(crate) const LAST: &str = "last";

/// The key of the choice of the setup `id`.
pub(crate) fn setup_key(id: SetupId) -> Option<ChoiceKey> {
    ChoiceKey::new(&format!("{}{}", SetupId::row(SetupSort::Setup), id.raw())).ok()
}

/// Why a request on a manual step names nothing the CAM can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ManualSaid {
    /// No setup is made yet, so a step has no place.
    NoSetup,
    /// The setup chosen was removed since: the step is put in no other without a word.
    SetupGone,
}

impl Said for ManualSaid {
    fn phrase(&self) -> Phrase {
        match self {
            ManualSaid::NoSetup => Phrase::new(key!("cam-manual-no-setup")),
            ManualSaid::SetupGone => Phrase::new(key!("cam-manual-setup-gone")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ManualSaid::NoSetup | ManualSaid::SetupGone => Tone::Refusal,
        }
    }
}

/// THE MANUAL STEP `request` ASKS of `held`, changing `was`: its words as typed, in the setup chosen - the setup `was`
/// stands in, else the last made, when none is chosen.
///
/// # Errors
///
/// Words that are none ([`StepWords::new`]), no setup made yet, the setup chosen gone.
pub(crate) fn asked(
    request: &SectionRequest,
    held: &CamSection,
    was: Option<&ManualStep>,
) -> Result<ManualStep, Refusal> {
    let typed = request.words.iter().find(|set| set.field.as_str() == WORDS).map_or("", |set| set.text.as_str());
    let words = StepWords::new(typed).map_err(|refusal| told(&refusal))?;
    let chosen = request.choices.iter().find(|chosen| chosen.group.as_str() == SETUP).map(|chosen| &chosen.choice);
    let setup = match (chosen.filter(|choice| choice.as_str() != LAST), was) {
        (Some(choice), _) => {
            let mut setups = held.setups().map(|entry| entry.id);
            setups.find(|id| setup_key(*id).as_ref() == Some(choice)).ok_or_else(|| told(&ManualSaid::SetupGone))?
        }
        (None, Some(step)) => step.setup,
        (None, None) => held.setups().last().map(|entry| entry.id).ok_or_else(|| told(&ManualSaid::NoSetup))?,
    };
    Ok(ManualStep { setup, words })
}
