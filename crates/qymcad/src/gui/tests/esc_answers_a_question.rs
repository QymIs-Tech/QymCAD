//! ESC ANSWERS A QUESTION "NO" AND GOES NO FURTHER: the question is a window in front, its Esc handed over by the door of
//! the window in front and taken off the frame. Reported behaviour: Esc on the question of a delete answered it and was
//! read again behind, by the ladder of Esc, which let the selection go.
use crate::gui::hand::Hand;
use crate::gui::tests::{line_in_hand, InEnglish};
use crate::gui::App;
use crate::i18n::tr;
use egui::Key;

#[test]
fn esc_on_the_question_of_a_delete_keeps_the_node_and_the_selection() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    hand.click2d(0.0, 0.0).click2d(30.0, 0.0).key(Key::Escape).key(Key::Escape).ctrl(Key::Enter);
    let name = crate::i18n::tr1("name-sketch-n", "v", "1");
    let row = hand.press_word(&name, egui::pos2(0.0, 200.0));
    let chosen = hand.app.chosen.sel;
    hand.key(Key::Delete);
    let asked = hand.window_titled(&tr("win-delete-q")).is_some();
    hand.key(Key::Escape);
    let (still_asked, kept, sel) = (hand.window_titled(&tr("win-delete-q")).is_some(), hand.shows(&name), hand.app.chosen.sel);
    let picked = chosen != qymcad_ui_state::Sel::None;
    assert!(line && row && asked && picked, "setup: (line: {line}, row pressed: {row}, sketch chosen: {picked}, asked: {asked})");
    assert!(!still_asked, "Esc left the question of the delete open");
    assert!(kept, "Esc on the question deleted the sketch");
    assert!(sel == chosen, "Esc on the question was read again behind it and let the selection go");
}
