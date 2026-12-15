//! THE ROW OF A QUESTION OF TWO ANSWERS, one for every question the program asks so: Enter is yes, Esc is no, the two
//! buttons, and the words that say the keys.

use qymcad_phrase::{Key, key};
use qymcad_words::Words;

use crate::ask::YesNo;

/// The words of the two answers.
#[derive(Clone, Copy)]
pub(crate) struct Answers {
    /// The words of yes.
    pub(crate) yes: Key,
    /// The words of no.
    pub(crate) no: Key,
}

/// The two answers drawn in `ui`: the answer given this frame, by a key or a button.
pub(crate) fn yes_or_no(ui: &mut egui::Ui, words: &Words, answers: Answers) -> Option<YesNo> {
    let mut answer = None;
    if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
        answer = Some(YesNo::Yes);
    } else if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        answer = Some(YesNo::No);
    }
    let _row = ui.horizontal(|ui| {
        if ui.button(words.say_key(answers.yes)).clicked() {
            answer = Some(YesNo::Yes);
        }
        if ui.button(words.say_key(answers.no)).clicked() {
            answer = Some(YesNo::No);
        }
        ui.weak(words.say_key(key!("confirm-keys")));
    });
    answer
}
