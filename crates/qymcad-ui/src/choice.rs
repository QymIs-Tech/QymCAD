//! One of named variants, chosen from a drop-down list. The variants carry their names as the person reads them, so
//! a choice among the variants of a setting, among the languages of the catalogue or among schemes draws the same
//! way, and a hover says what a variant does when it has words for it.

use egui::{ComboBox, Id, Ui};
use qymcad_phrase::{DisplayName, Key, Phrase};
use qymcad_settings::Choice;
use qymcad_words::Words;

/// Whether a variant can be chosen now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    /// It can.
    Open,
    /// It cannot: drawn dimmed, so the list says it is there.
    Dimmed,
}

/// A variant of a choice with its name.
#[derive(Clone, Debug, PartialEq)]
pub struct Labelled<T> {
    /// The variant.
    pub value: T,
    /// Its name: a catalogue phrase, or a name the person or the catalogue gave as text (a language's own name).
    pub label: DisplayName,
    /// What it does, shown on hover, when it has words for it.
    pub hint: Option<Phrase>,
    /// Whether it can be chosen now.
    pub offer: Offer,
}

impl<T> Labelled<T> {
    /// `value` named `label`, with no hint, to be chosen.
    pub fn new(value: T, label: DisplayName) -> Labelled<T> {
        Labelled { value, label, hint: None, offer: Offer::Open }
    }

    /// `value` named by the catalogue phrase `word`, with no hint, to be chosen.
    pub fn of_key(value: T, word: Key) -> Labelled<T> {
        Labelled::new(value, DisplayName::Made(Phrase::new(word)))
    }

    /// The same, saying `hint` when pointed at.
    #[must_use]
    pub fn hinted(self, hint: Option<Phrase>) -> Labelled<T> {
        Labelled { hint, ..self }
    }

    /// The same, offered as `offer`.
    #[must_use]
    pub fn offered(self, offer: Offer) -> Labelled<T> {
        Labelled { offer, ..self }
    }
}

/// What a choice is drawn from.
pub struct ChoiceList<'a, T> {
    /// The id of the drop-down, unique among the widgets on screen.
    pub id: Id,
    /// The variant chosen now.
    pub current: &'a T,
    /// Every variant, in the order listed.
    pub items: &'a [Labelled<T>],
    /// The words of the person's language.
    pub words: &'a Words,
}

/// Draws a choice; the variant the person picked, when it differs from the current one.
pub fn choice<T: Clone + PartialEq>(ui: &mut Ui, list: &ChoiceList<'_, T>) -> Option<T> {
    let words = list.words;
    let shown = list
        .items
        .iter()
        .find(|item| item.value == *list.current)
        .map(|item| words.name(&item.label))
        .unwrap_or_default();
    let mut picked = None;
    let _combo = ComboBox::from_id_salt(list.id).selected_text(shown).show_ui(ui, |ui| {
        for item in list.items {
            let here = item.value == *list.current;
            let label = egui::Button::selectable(here, words.name(&item.label));
            let mut response = ui.add_enabled(here || item.offer == Offer::Open, label);
            if let Some(hint) = &item.hint {
                response = response.on_hover_text(words.say(hint));
            }
            if response.clicked() && !here {
                picked = Some(item.value.clone());
            }
        }
    });
    picked
}

/// Every variant of a choice of the settings, named by its catalogue key, in the order the settings list them.
#[must_use]
pub fn choices_of<T: Choice>() -> Vec<Labelled<T>> {
    T::ALL
        .iter()
        .map(|variant| Labelled::of_key(*variant, variant.label()).hinted(variant.hint().map(Phrase::new)))
        .collect()
}
