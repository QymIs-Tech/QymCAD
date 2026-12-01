//! ESC HELD DOWN, PASSED ON AND SHARED WITH THE OTHER KEYS: the repeats of a press stay where the press went, a window
//! that does not close passes the key to the one under it, a window the person came back to is the only one given its
//! Esc back, and the keys pressed with Esc in one frame still do their work.
use crate::gui::hand::Hand;
use crate::gui::tests::{line_in_hand, InEnglish};
use crate::gui::App;
use crate::i18n::tr;
use egui::Key;

/// How Esc comes in a frame.
enum Esc {
    /// Pressed now.
    Down,
    /// A repeat the system sends while it is held.
    Repeat,
    /// Let go.
    Up,
}

fn esc(how: Esc) -> egui::Event {
    let (pressed, repeat) = match how {
        Esc::Down => (true, false),
        Esc::Repeat => (true, true),
        Esc::Up => (false, false),
    };
    egui::Event::Key { key: Key::Escape, physical_key: None, pressed, repeat, modifiers: Default::default() }
}

fn open_settings(hand: &mut Hand) -> bool {
    hand.press_word(&tr("menu-windows"), egui::Pos2::ZERO) && hand.press_word(&tr("menu-settings"), egui::Pos2::ZERO) && hand.window_titled(&tr("win-settings")).is_some()
}

/// A point of the view no window, panel or bar covers.
fn empty_view(hand: &mut Hand) -> Option<egui::Pos2> {
    hand.frame(Vec::new());
    let screen = hand.screen();
    (0..100)
        .map(|k| egui::pos2(screen.x * (0.2 + 0.06 * (k % 10) as f32), screen.y * (0.3 + 0.06 * (k / 10) as f32)))
        .find(|at| hand.top_layer_at(*at).is_some_and(|l| l.order == egui::Order::Background))
}

/// Reported behaviour: Esc held in a value field of the parameters cancelled the edit, and its repeats put the line in
/// hand down behind the window.
#[test]
fn esc_held_in_a_field_of_the_parameters_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    app.project.parameters.push(qymcad_core::model::Param { name: "t".into(), expr: "6".into(), value: 6.0 });
    app.project.eval_parameters();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    let typed = hand.type_after_word("t", "8");
    hand.frame(vec![esc(Esc::Down)]);
    for _ in 0..4 {
        hand.frame(vec![esc(Esc::Repeat)]);
    }
    hand.frame(vec![esc(Esc::Up)]);
    let held = hand.app.tools.armed.drawing();
    assert!(line && opened && typed, "setup: (line: {line}, parameters: {opened}, t typed into: {typed})");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "the repeats of Esc held in the field put the line down");
}

/// Reported behaviour: on a slow frame the last repeat of a held Esc came with its release, and that repeat put the line
/// in hand down after the press had closed the settings.
#[test]
fn the_last_repeat_and_the_release_in_one_frame_keep_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = open_settings(&mut hand);
    hand.frame(vec![esc(Esc::Down)]);
    hand.frame(vec![esc(Esc::Repeat), esc(Esc::Up)]);
    let (settings, held) = (hand.window_titled(&tr("win-settings")).is_some(), hand.app.tools.armed.drawing());
    assert!(line && opened, "setup: (line: {line}, settings: {opened})");
    assert!(!settings, "the press left the settings open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "the repeat that came with the release put the line down");
}

/// A SEARCH IS NEVER LEFT BEHIND: it stands over the work for a word to be typed. Reported behaviour: Ctrl+K, a click
/// on the empty view and Esc left the command search open.
#[test]
fn esc_after_a_press_on_the_view_closes_the_command_search() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    hand.press_word(&tr("start-close"), egui::Pos2::ZERO);
    hand.chord(egui::Modifiers::COMMAND, Key::K);
    let opened = hand.window_titled(&tr("cs-title")).is_some();
    let empty = empty_view(&mut hand);
    if let Some(at) = empty {
        hand.click_screen(at);
    }
    let still = hand.window_titled(&tr("cs-title")).is_some();
    hand.key(Key::Escape);
    let open = hand.window_titled(&tr("cs-title")).is_some();
    assert!(opened && empty.is_some() && still, "setup: (search opened: {opened}, empty view: {empty:?}, search after the click: {still})");
    assert!(!open, "Esc after a press on the view left the command search open");
}

/// Reported behaviour: File -> Save as a template, a click on the empty view and Esc left the window open.
#[test]
fn esc_after_a_press_on_the_view_closes_the_save_as_a_template() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    hand.press_word(&tr("start-close"), egui::Pos2::ZERO);
    let asked = hand.press_word(&tr("menu-file"), egui::Pos2::ZERO) && hand.press_word(&tr("file-save-as-template"), egui::Pos2::ZERO) && hand.window_titled(&tr("file-save-as-template")).is_some();
    let empty = empty_view(&mut hand);
    if let Some(at) = empty {
        hand.click_screen(at);
    }
    hand.key(Key::Escape);
    let open = hand.window_titled(&tr("file-save-as-template")).is_some();
    assert!(asked && empty.is_some(), "setup: (window: {asked}, empty view: {empty:?})");
    assert!(!open, "Esc after a press on the view left the save as a template open");
}

/// EVERY WINDOW CLOSES ON ESC. Reported behaviour: Esc on the question of the quality of a mesh over the settings left
/// the question, put the line in hand down and never reached the settings.
#[test]
fn esc_on_the_quality_of_a_mesh_closes_it_and_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = open_settings(&mut hand);
    let stl = tr("file-export-as").replace("{ $format }", "STL");
    let title = crate::i18n::tr1("mesh-title", "format", "STL");
    let asked = hand.press_word(&tr("menu-file"), egui::Pos2::ZERO)
        && hand.press_word(&tr("file-export"), egui::Pos2::ZERO)
        && hand.press_word(&crate::i18n::tr1("file-export-as", "format", "STL"), egui::Pos2::ZERO);
    let shown = hand.window_titled(&title).is_some();
    hand.key(Key::Escape);
    let (still, settings, held) = (hand.window_titled(&title).is_some(), hand.window_titled(&tr("win-settings")).is_some(), hand.app.tools.armed.drawing());
    assert!(line && opened && asked && shown, "setup: (line: {line}, settings: {opened}, STL asked ({stl}): {asked}, question shown: {shown})");
    assert!(!still, "Esc left the question of the quality of a mesh open");
    assert!(settings, "Esc on the question closed the settings under it too");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "Esc on the question put the line down");
}

/// Reported behaviour: "Save as a part" from the menu of a part in the tree did not close on Esc.
#[test]
fn esc_closes_the_save_as_a_part() {
    let _en = InEnglish::new();
    let mut app = crate::gui::screen_keys::tests::plate();
    let name = app.project.components.iter().rev().find(|c| c.parent.is_some()).map(|c| crate::i18n::name(&c.name)).unwrap_or_default();
    let mut hand = Hand::new(&mut app);
    let menu = hand.right_click_word(&name, egui::pos2(0.0, 200.0));
    let asked = menu && hand.press_word(&tr("act-save-as-part"), egui::Pos2::ZERO) && hand.window_titled(&tr("io-save-as-part")).is_some();
    hand.key(Key::Escape);
    let open = hand.window_titled(&tr("io-save-as-part")).is_some();
    assert!(asked, "setup: (menu of {name:?}: {menu}, save as a part asked: {asked})");
    assert!(!open, "Esc left the save as a part open");
}

/// A WINDOW CLOSED IN THE FRAME BEFORE PASSES THE ESC ON. Reported behaviour: a window closed by its cross over the
/// settings and Esc in the very next frame put the line in hand down and left the settings open.
#[test]
fn esc_right_after_the_cross_of_about_closes_the_settings_under_it() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = open_settings(&mut hand);
    let about = hand.press_word(&tr("menu-help"), egui::Pos2::ZERO) && hand.press_word(&tr("help-about"), egui::Pos2::ZERO) && hand.window_titled(&tr("win-about")).is_some();
    let crossed = hand.close_titled(&tr("win-about"));
    // the frame About is closed in is the last it is drawn in; Esc comes in the frame right after
    for _ in 0..5 {
        if !hand.app.win.is(qymcad_ui_state::WinKind::About) {
            break;
        }
        hand.frame(Vec::new());
    }
    let closed = !hand.app.win.is(qymcad_ui_state::WinKind::About);
    hand.frame(vec![esc(Esc::Down), esc(Esc::Up)]);
    let (settings, held) = (hand.window_titled(&tr("win-settings")).is_some(), hand.app.tools.armed.drawing());
    assert!(line && opened && about && crossed && closed, "setup: (line: {line}, settings: {opened}, about: {about}, about crossed: {crossed}, closed: {closed})");
    assert!(!settings, "Esc right after About was closed left the settings open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "Esc right after About was closed put the line down");
}

/// A PRESS IN ONE WINDOW GIVES THAT WINDOW ITS ESC BACK, not every window left behind. Reported behaviour: with Help and
/// the parameters parked beside the view, a click into the parameters gave Help its Esc back too, and the Esc after the
/// one that closed the parameters closed Help.
#[test]
fn a_press_in_the_parameters_gives_help_no_esc_back() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    hand.press_word(&tr("start-close"), egui::Pos2::ZERO);
    let params = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    hand.key(Key::F1);
    let help = hand.app.win.help.open;
    let empty = empty_view(&mut hand);
    if let Some(at) = empty {
        hand.click_screen(at);
    }
    let back = hand.press_word(&tr("par-hint"), egui::Pos2::ZERO);
    hand.key(Key::Escape).key(Key::Escape);
    let (params_open, help_open) = (hand.shows(&tr("par-hint")), hand.app.win.help.open);
    assert!(params && help && empty.is_some() && back, "setup: (parameters: {params}, help: {help}, empty view: {empty:?}, pressed in the parameters: {back})");
    assert!(!params_open, "Esc after a press in the parameters left them open");
    assert!(help_open, "the second Esc closed Help, which the person had left behind");
}

/// THE KEYS PRESSED WITH ESC IN ONE FRAME DO THEIR WORK. Reported behaviour: Esc closing Help and Ctrl+Z in the same
/// frame closed Help and undid nothing.
#[test]
fn ctrl_z_in_the_frame_of_the_esc_of_a_window_undoes() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    hand.click2d(0.0, 0.0).click2d(30.0, 0.0).key(Key::Escape).key(Key::Escape);
    let steps = hand.app.disk.edits.undo.len();
    hand.key(Key::F1);
    let opened = hand.app.win.help.open;
    let z = |pressed| egui::Event::Key { key: Key::Z, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND };
    hand.frame_keys_held(egui::Modifiers::COMMAND, vec![esc(Esc::Down), z(true), esc(Esc::Up), z(false)]);
    hand.settle();
    let (help, steps_now) = (hand.app.win.help.open, hand.app.disk.edits.undo.len());
    assert!(line && opened && steps > 0, "setup: (line: {line}, help: {opened}, steps of undo: {steps})");
    assert!(!help, "Esc in the frame left Help open");
    assert!(steps_now < steps, "Ctrl+Z in the frame of the Esc undid nothing ({steps} -> {steps_now} steps)");
}
