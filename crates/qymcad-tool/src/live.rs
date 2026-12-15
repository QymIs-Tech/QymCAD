//! THE LIVE CHOICES OF A BAR: a mode group whose choices are data of the take (the controllers of the person's shelf),
//! not of the spec, each worded by the name its author gave it. The one job owned here: the choices of a group and
//! their words as the bar, the box and the host read them - the live ones a tool gave for this take, else the spec's.

use qymcad_phrase::{Arg, DisplayName, MessageKey, Phrase, key};

use crate::{ChoiceKey, Derived, ModeChoice, ModeGroup, ModeIs, ModeKey, OptionOf, OptionShown};

/// The choices a tool gives a mode group for this take in place of the spec's ([`Derived::choices`]): the spec holds
/// the one choice a fresh take opens on, the take every choice the data holds now.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveChoices {
    /// The group.
    pub group: ModeKey,
    /// The choices, in the order listed.
    pub choices: Vec<LiveChoice>,
}

/// One live choice: its key, and the name it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveChoice {
    /// Which choice: what the state holds and the request carries.
    pub key: ChoiceKey,
    /// The name shown: the person's own as written, or a name the program made.
    pub name: DisplayName,
}

impl LiveChoice {
    /// The choice `key` named by its own code: a thing of the shelf gone, its id all that is known of it.
    #[must_use]
    pub fn coded(key: &ChoiceKey) -> LiveChoice {
        LiveChoice { key: key.clone(), name: DisplayName::Given(key.as_str().to_owned()) }
    }
}

impl LiveChoices {
    /// THE CHOICES `choices` OF `group`, the one `chosen` kept among them when the data no longer holds its key (a
    /// setup reopened whose controller's file is gone), under the name it comes with, so the bar shows what the state
    /// holds: the one rule of a live choice gone.
    #[must_use]
    pub fn keeping(group: ModeKey, choices: Vec<LiveChoice>, chosen: Option<LiveChoice>) -> LiveChoices {
        let mut choices = choices;
        if let Some(chosen) = chosen
            && !choices.iter().any(|choice| choice.key == chosen.key)
        {
            choices.push(chosen);
        }
        LiveChoices { group, choices }
    }
}

impl Derived {
    /// THE CHOICES OF `group` FOR THIS TAKE: the live ones the tool gave, else - none given, or none in them - the
    /// spec's. The one door the bar, the box, the host and the checks list a group by; a live choice's word is
    /// read through [`Derived::choice_words`], which names it.
    #[must_use]
    pub fn choices_of(&self, group: &ModeGroup) -> Vec<ModeChoice> {
        // an empty live list stands for none: the spec's choice stays, so the bar never shows an empty list
        match self.choices.iter().find(|live| live.group == group.key && !live.choices.is_empty()) {
            Some(live) => live
                .choices
                .iter()
                .map(|choice| ModeChoice {
                    key: choice.key.clone(),
                    word: MessageKey::Builtin(key!("choice-named")),
                    icon: None,
                    hint: None,
                })
                .collect(),
            None => group.choices.clone(),
        }
    }

    /// THE WORDS OF A CHOICE of `group` as the bar shows them: the tool's for this take when it gave them, a live
    /// choice's name, else the choice's own. The frame draws them and a check finds the choice by them.
    #[must_use]
    pub fn choice_words(&self, group: &ModeKey, choice: &ModeChoice) -> OptionShown {
        let of = OptionOf::Choice(ModeIs { group: group.clone(), choice: choice.key.clone() });
        if let Some(words) = self.words_of(&of) {
            return words;
        }
        let live = self.choices.iter().filter(|live| live.group == *group).flat_map(|live| live.choices.iter());
        match live.into_iter().find(|live| live.key == choice.key) {
            Some(live) => OptionShown {
                word: Phrase::new(key!("choice-named")).with("name", Arg::from(live.name.clone())),
                hint: None,
            },
            None => {
                OptionShown { word: Phrase::of_key(choice.word.clone()), hint: choice.hint.clone().map(Phrase::of_key) }
            }
        }
    }
}
