//! WHAT COOLS THE CUT OF AN OPERATION, chosen at its tool: off, a flood or a mist. The one job owned here: that
//! group of the tool and its row in the box, and the coolant a request names read back.

use qymcad_phrase::{Key, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    BoxOption, BoxRow, ChoiceKey, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome, Outcome,
    SectionRequest, ToolSpec, ToolState,
};
use qymcad_toolpath::Coolant;

/// THE ROW OF THE COOLANT in the box of the tool of `spec`, set once beside the speeds: one more group on the bar wraps
/// it onto a second row at a window 1280 wide, and the view moves 20 points under the box. `None` where the tool has no
/// such group.
pub(crate) fn coolant_row(spec: &ToolSpec) -> Option<BoxRow> {
    let group = spec.modes.iter().find(|group| group.key.as_str() == GROUP)?;
    Some(BoxRow::captioned(builtin(key!("cam-coolant"))).option(BoxOption::Mode(group.key.clone())))
}

/// The mode group of the coolant.
const GROUP: &str = "coolant";

/// A coolant as the bar offers it.
struct Offered {
    coolant: Coolant,
    code: &'static str,
    word: Key,
}

/// Every coolant, in the order of the bar.
const ALL: [Offered; 3] = [
    Offered { coolant: Coolant::Off, code: "off", word: key!("cam-coolant-off") },
    Offered { coolant: Coolant::Flood, code: "flood", word: key!("cam-coolant-flood") },
    Offered { coolant: Coolant::Mist, code: "mist", word: key!("cam-coolant-mist") },
];

/// THE COOLANT `request` ASKS; none where it says nothing of it.
pub(crate) fn asked(request: &SectionRequest) -> Coolant {
    let chosen = request.choices.iter().find(|chosen| chosen.group.as_str() == GROUP);
    let found = chosen.and_then(|is| ALL.iter().find(|one| one.code == is.choice.as_str()));
    found.map_or(Coolant::Off, |one| one.coolant)
}

/// THE GROUP "COOLANT" OF A TOOL: put on its bar, read into its request, set on a reopened record.
pub(crate) struct CoolantChoice {
    group: ModeKey,
}

impl CoolantChoice {
    /// The group of a tool.
    ///
    /// # Errors
    ///
    /// The code of the group is no code.
    pub(crate) fn new() -> Result<CoolantChoice, KitFault> {
        Ok(CoolantChoice { group: ModeKey::new(GROUP)? })
    }

    /// The group as the spec of the tool holds it: off first.
    ///
    /// # Errors
    ///
    /// The code of a choice is no code.
    pub(crate) fn spec(&self) -> Result<ModeGroup, KitFault> {
        let choice = |one: &Offered| -> Result<ModeChoice, KitFault> {
            Ok(ModeChoice { key: ChoiceKey::new(one.code)?, word: builtin(one.word), icon: None, hint: None })
        };
        let choices = ALL.iter().map(choice).collect::<Result<Vec<_>, _>>()?;
        Ok(ModeGroup {
            caption: Some(builtin(key!("cam-coolant"))),
            ..ModeGroup::plain(self.group.clone(), choices, ChoiceKey::new("off")?)
        })
    }

    /// The choice of every coolant in a contract, each making what `made` says.
    ///
    /// # Errors
    ///
    /// The code of a choice is no code.
    pub(crate) fn cases(&self, made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
        let case = |one: &Offered| -> Result<ModeCase, KitFault> {
            let chosen = ModeIs { group: self.group.clone(), choice: ChoiceKey::new(one.code)? };
            Ok(ModeCase { mode: chosen, outcome: ModeOutcome::Builds(made.clone()) })
        };
        ALL.iter().map(case).collect()
    }

    /// What is chosen, as a request carries it.
    pub(crate) fn asked(&self, state: &ToolState) -> Option<ModeIs> {
        state.chosen(&self.group)
    }

    /// `state` with `coolant` chosen.
    pub(crate) fn put(&self, mut state: ToolState, coolant: Coolant) -> ToolState {
        let code = ALL.iter().find(|one| one.coolant == coolant);
        if let Some(choice) = code.and_then(|one| ChoiceKey::new(one.code).ok()) {
            state.modes.insert(self.group.clone(), choice);
        }
        state
    }
}
