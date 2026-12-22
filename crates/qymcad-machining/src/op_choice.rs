//! ONE THING CHOSEN AMONG A FEW AT THE TOOL OF AN OPERATION, as a table of the choices: its coolant, the cycle of a
//! drilling, the way down, a lead. The one job owned here: such a table made the mode group of a tool, its row in the
//! box, the condition a field is shown by, the cases of a contract, and read back from a request and a record.

use qymcad_phrase::Key;
use qymcad_tool::kit::{KitFault, builtin, named_choice};
use qymcad_tool::{
    BoxOption, BoxRow, ChoiceKey, Condition, ModeCase, ModeChoice, ModeGroup, ModeIs, ModeKey, ModeOutcome, Outcome,
    SectionRequest, ToolSpec, ToolState,
};

use crate::card_fields::Offered;

/// THE CHOICES OF ONE THING, in the order offered.
pub(crate) struct OpChoice<T: 'static> {
    /// The code of the group.
    pub(crate) group: &'static str,
    /// What is chosen.
    pub(crate) caption: Key,
    /// Every choice.
    pub(crate) all: &'static [Offered<T>],
    /// The one that stands until another is chosen.
    pub(crate) usual: T,
}

impl<T: Copy + PartialEq> OpChoice<T> {
    /// The key of the choice of `value`.
    pub(crate) fn key_of(&self, value: T) -> Result<ChoiceKey, KitFault> {
        let code = Offered::of(self.all, value).map_or("", |one| one.as_choice.code);
        Ok(ChoiceKey::new(code)?)
    }

    /// The word `value` is offered by; `None` for a value not offered.
    pub(crate) fn word_of(&self, value: T) -> Option<Key> {
        Offered::word_of(self.all, value)
    }

    /// The group as the spec of a tool holds it.
    ///
    /// # Errors
    ///
    /// The code of the group or of a choice is no code.
    pub(crate) fn spec(&self) -> Result<ModeGroup, KitFault> {
        let choice = |one: &Offered<T>| -> Result<ModeChoice, KitFault> {
            Ok(ModeChoice {
                key: ChoiceKey::new(one.as_choice.code)?,
                word: builtin(one.as_choice.word),
                icon: None,
                hint: None,
            })
        };
        let choices = self.all.iter().map(choice).collect::<Result<Vec<_>, _>>()?;
        Ok(ModeGroup {
            caption: Some(builtin(self.caption)),
            ..ModeGroup::plain(ModeKey::new(self.group)?, choices, self.key_of(self.usual)?)
        })
    }

    /// `value` chosen: what a field is shown by.
    ///
    /// # Errors
    ///
    /// A code is no code.
    pub(crate) fn is(&self, value: T) -> Result<Condition, KitFault> {
        Ok(Condition::Mode(ModeIs { group: ModeKey::new(self.group)?, choice: self.key_of(value)? }))
    }

    /// THE ROW OF THE GROUP in the box of the tool of `spec`, under its caption; `None` where the tool has no such
    /// group. One more group on the bar wraps it onto a second row at a window 1280 wide, and the view moves 20 points
    /// under the box.
    pub(crate) fn row(&self, spec: &ToolSpec) -> Option<BoxRow> {
        let group = self.group_in(spec)?;
        Some(BoxRow::captioned(builtin(self.caption)).option(BoxOption::Mode(group.key.clone())))
    }

    /// The group as the spec of a tool holds it; `None` where it holds none.
    fn group_in<'s>(&self, spec: &'s ToolSpec) -> Option<&'s ModeGroup> {
        spec.modes.iter().find(|group| group.key.as_str() == self.group)
    }

    /// Every choice in a contract, each making what `made` says.
    ///
    /// # Errors
    ///
    /// A code is no code.
    pub(crate) fn cases(&self, made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
        let case = |one: &Offered<T>| -> Result<ModeCase, KitFault> {
            let chosen = ModeIs { group: ModeKey::new(self.group)?, choice: ChoiceKey::new(one.as_choice.code)? };
            Ok(ModeCase { mode: chosen, outcome: ModeOutcome::Builds(made.clone()) })
        };
        self.all.iter().map(case).collect()
    }

    /// What is chosen, as a request carries it; `None` for a tool that has no such group.
    pub(crate) fn chosen(&self, state: &ToolState) -> Option<ModeIs> {
        state.chosen(&ModeKey::new(self.group).ok()?)
    }

    /// WHAT `request` ASKS; the usual one where it says nothing of it.
    pub(crate) fn asked(&self, request: &SectionRequest) -> T {
        let chosen = crate::named::chosen_in(&request.choices, self.group);
        let found = named_choice(self.all, |one| one.as_choice.code, chosen.map(|is| is.choice.as_str()));
        found.map_or(self.usual, |one| one.value)
    }

    /// `state` with `value` chosen.
    pub(crate) fn put(&self, mut state: ToolState, value: T) -> ToolState {
        if let (Ok(group), Ok(choice)) = (ModeKey::new(self.group), self.key_of(value)) {
            state.modes.insert(group, choice);
        }
        state
    }
}
