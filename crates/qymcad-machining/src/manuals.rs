//! A manual step of the Machining's section as a request names it: its words in its field, its setup chosen in its
//! group ([`crate::op_setup`]). The one job owned here: a request on a manual step read into the step it asks
//! ([`qymcad_cam::ManualStep`]).

use qymcad_cam::{CamSection, ManualStep, StepWords};
use qymcad_doc::Refusal;
use qymcad_phrase::{Phrase, Said, Tone, key};
use qymcad_tool::SectionRequest;

use crate::op_setup::{self, SetupAsked};
use crate::section::told;

/// The field of the words.
pub(crate) const WORDS: &str = "words";

/// Why a manual step has no place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ManualSaid {
    /// No setup is made yet.
    NoSetup,
}

impl Said for ManualSaid {
    fn phrase(&self) -> Phrase {
        match self {
            ManualSaid::NoSetup => Phrase::new(key!("cam-manual-no-setup")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ManualSaid::NoSetup => Tone::Refusal,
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
    let one = match op_setup::asked(request, held)? {
        SetupAsked::Of(setup) => Some(setup),
        SetupAsked::Unsaid => was.map(|step| step.setup),
        SetupAsked::Last => None,
    };
    let last = || held.setups().last().map(|entry| entry.id);
    let setup = one.or_else(last).ok_or_else(|| told(&ManualSaid::NoSetup))?;
    Ok(ManualStep { setup, words })
}
