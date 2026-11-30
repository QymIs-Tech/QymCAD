//! ESC CLOSES THE WINDOW IN FRONT, whichever it is and whatever it shows, and goes no further: the tool in hand behind
//! it keeps its place. Reported behaviour: with a line in hand, Esc on Settings -> General put the line down and kept
//! the settings, while on Settings -> Keyboard it closed the settings and kept the line - one key, two rules, chosen by
//! the section shown.
use crate::gui::hand::Hand;
use crate::gui::tests::{line_in_hand, InEnglish};
use crate::gui::App;
use crate::i18n::tr;
use egui::Key;

#[test]
fn esc_on_the_general_settings_closes_them_and_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let general = hand.press_word(&tr("menu-windows"), egui::Pos2::ZERO) && hand.press_word(&tr("menu-settings"), egui::Pos2::ZERO) && hand.press_word(&tr("settings-sec-general"), egui::Pos2::ZERO);
    let shown = hand.shows(&tr("settings-language"));
    hand.key(Key::Escape);
    let (open, held) = (hand.shows(&tr("settings-language")), hand.app.tools.armed.drawing());
    assert!(line && general && shown, "setup: (line: {line}, general opened: {general}, shown: {shown})");
    assert!(!open, "Esc on Settings -> General left the settings open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "Esc on Settings -> General reached the line in hand behind the settings");
}

#[test]
fn esc_on_the_parameters_closes_them_and_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    hand.key(Key::Escape);
    let (open, held) = (hand.shows(&tr("par-hint")), hand.app.tools.armed.drawing());
    assert!(line && opened, "setup: (line: {line}, parameters opened: {opened})");
    assert!(!open, "Esc on the parameters left them open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "Esc on the parameters reached the line in hand behind them");
}

/// Reported behaviour: the start screen raised from Windows -> Start screen over a line in hand went with Esc, and the
/// line went with it.
#[test]
fn esc_on_the_start_screen_asked_for_closes_it_and_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let raised = hand.press_word(&tr("menu-windows"), egui::Pos2::ZERO) && hand.press_word(&tr("win-start"), egui::Pos2::ZERO) && hand.shows(&tr("start-close"));
    hand.key(Key::Escape);
    let (open, held) = (hand.shows(&tr("start-close")), hand.app.tools.armed.drawing());
    assert!(line && raised, "setup: (line: {line}, start screen raised: {raised})");
    assert!(!open, "Esc on the start screen left it open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "Esc on the start screen reached the line in hand behind it");
}

/// Reported behaviour: Esc on the list of fonts closed it and put the text tool down as well.
#[test]
fn esc_on_the_font_list_closes_it_and_keeps_the_text_tool() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    hand.press_word(&tr("start-close"), egui::Pos2::ZERO);
    let sketch = hand.press_word(&tr("plane-xy-table"), egui::Pos2::ZERO);
    hand.sk_tool(qymcad_ui_state::SketchShape::Text).frame(Vec::new());
    let named = qymcad_ui_state::font_label(&hand.app.tool_prefs.font, "opt-font");
    let fonts = hand.press_word(&named, egui::Pos2::ZERO) && hand.app.font_cache.picker.open;
    hand.key(Key::Escape);
    let (open, held) = (hand.app.font_cache.picker.open, hand.app.tools.armed.drawing());
    assert!(sketch && fonts, "setup: (sketch: {sketch}, font list: {fonts})");
    assert!(!open, "Esc on the font list left it open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Text), "Esc on the font list reached the text tool behind it");
}

/// THE NOTICE OF A CRASH IS NO MENU: it stands over the windows on a layer of its own and asks nothing of Esc.
/// Reported behaviour: with the notice up, Esc closed no window at all.
#[test]
fn esc_on_the_parameters_closes_them_under_the_notice_of_a_crash() {
    let _en = InEnglish::new();
    let report = std::env::temp_dir().join(format!("qymcad-esc-notice-{}.txt", std::process::id()));
    std::fs::write(&report, "QymCAD 0.0.0\nPanic: a wall fell over\n").expect("the report is written");
    let mut app = App::default();
    app.disk.crash_report = vec![report.clone()];
    let mut hand = Hand::new(&mut app);
    let notice = hand.shows(&tr("crash-title")) || hand.words_drawn().iter().any(|(w, _)| w.contains(&tr("crash-title")));
    let opened = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    hand.key(Key::Escape);
    let open = hand.shows(&tr("par-hint"));
    let _ = std::fs::remove_file(&report);
    assert!(notice && opened, "setup: (notice up: {notice}, parameters opened: {opened})");
    assert!(!open, "Esc on the parameters left them open while the notice of a crash stood");
}

/// A FIELD TYPED INTO TAKES ESC FIRST: the first Esc lets the field go, the second closes the window. egui gives up the
/// focus of a plain field on a bare Esc as the pass begins, before the door of the window in front reads the key.
/// Reported behaviour: Esc in "Search the settings" closed the whole window on the first press.
#[test]
fn esc_in_the_search_of_the_settings_lets_the_field_go_first() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    hand.press_word(&tr("start-close"), egui::Pos2::ZERO);
    let opened = hand.press_word(&tr("menu-windows"), egui::Pos2::ZERO) && hand.press_word(&tr("menu-settings"), egui::Pos2::ZERO);
    let typed = hand.press_word(&tr("settings-search"), egui::Pos2::ZERO);
    hand.type_text("zz");
    hand.key(Key::Escape);
    let after_one = hand.window_titled(&tr("win-settings")).is_some();
    hand.key(Key::Escape);
    let after_two = hand.window_titled(&tr("win-settings")).is_some();
    assert!(opened && typed, "setup: (settings opened: {opened}, search pressed: {typed})");
    assert!(after_one, "the first Esc in the search of the settings closed the settings");
    assert!(!after_two, "the second Esc left the settings open");
}

/// Reported behaviour: with the parameters open, F2 on a row of the tree, a name typed and Esc kept the half-typed name
/// as a step of the history: the window took the Esc, and the field saw its focus go without one.
#[test]
fn esc_in_a_rename_of_the_tree_under_the_parameters_keeps_the_name() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    hand.press_word(&tr("start-close"), egui::Pos2::ZERO);
    let opened = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    let steps = hand.app.disk.edits.undo.len();
    let row = hand.press_word("Part 1", egui::pos2(0.0, 200.0));
    hand.key(Key::F2);
    hand.type_text("Bracket");
    let typed = hand.words_drawn().iter().any(|(w, _)| w.contains("Bracket"));
    hand.key(Key::Escape);
    hand.settle();
    let (named, steps_now) = (hand.shows("Part 1") && !hand.shows("Bracket"), hand.app.disk.edits.undo.len());
    assert!(opened && row, "setup: (parameters opened: {opened}, row pressed: {row})");
    assert!(named && steps_now == steps, "Esc in the rename kept the name typed (the old name shown alone: {named}, steps of the history: {steps} -> {steps_now}, typed shown: {typed})");
}

/// A WINDOW LEFT FOR THE WORK HOLDS NO ESC: once the person has pressed on the view behind a window kept open, the work
/// is in front of the person, and Esc steps the tool back as it does with no window open. Reported behaviour: with the
/// parameters parked beside the view, Esc meant for the line being drawn closed the parameters instead.
#[test]
fn esc_after_a_press_on_the_view_reaches_the_line_not_the_parameters() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    hand.click2d(0.0, 0.0);
    hand.key(Key::Escape).key(Key::Escape);
    let (open, held) = (hand.shows(&tr("par-hint")), hand.app.tools.armed.drawing());
    assert!(line && opened, "setup: (line: {line}, parameters opened: {opened})");
    assert!(open, "Esc meant for the line closed the parameters left beside the view");
    assert_eq!(held, None, "two Esc after a press on the view did not put the line down");
}

/// A press inside the window again gives it back the Esc.
#[test]
fn esc_after_a_press_in_the_parameters_closes_them_again() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    hand.click2d(0.0, 0.0).key(Key::Escape);
    let back = hand.press_word(&tr("par-hint"), egui::Pos2::ZERO);
    hand.key(Key::Escape);
    let (open, held) = (hand.shows(&tr("par-hint")), hand.app.tools.armed.drawing());
    assert!(line && opened && back, "setup: (line: {line}, parameters opened: {opened}, pressed in them: {back})");
    assert!(!open, "Esc after a press in the parameters left them open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "Esc after a press in the parameters reached the line");
}

/// ESC IN A FIELD OF A WINDOW IS THE FIELD'S ALONE: it lets the field go, and neither the window nor the tool behind it
/// sees it. Reported behaviour: with a line in hand, Esc in the filter of Settings -> Keyboard let the field go and put
/// the line down.
#[test]
fn esc_in_the_filter_of_the_keys_lets_the_field_go_and_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = crate::gui::hotkeys::press_keyboard_settings(&mut hand);
    let typed = hand.press_word(&tr("hotkeys-filter-hint"), egui::Pos2::ZERO);
    hand.type_text("zz");
    hand.key(Key::Escape);
    let (after_one, held_one) = (hand.window_titled(&tr("win-settings")).is_some(), hand.app.tools.armed.drawing());
    hand.key(Key::Escape);
    let (after_two, held_two) = (hand.window_titled(&tr("win-settings")).is_some(), hand.app.tools.armed.drawing());
    assert!(line && opened && typed, "setup: (line: {line}, keyboard settings: {opened}, filter pressed: {typed})");
    assert!(after_one, "the first Esc in the filter of the keys closed the settings");
    assert_eq!(held_one, Some(qymcad_ui_state::SketchShape::Line), "the Esc that let the filter go put the line down too");
    assert!(!after_two, "the second Esc left the settings open");
    assert_eq!(held_two, Some(qymcad_ui_state::SketchShape::Line), "the Esc that closed the settings put the line down too");
}

/// A PRESS ON THE MENU BAR IS NO PRESS ON THE WORK. Reported behaviour: with a line in hand and the settings open, Help
/// -> About opened from the menu and two Esc closed About and put the line down, the settings left open.
#[test]
fn esc_after_a_window_opened_from_the_menu_goes_to_the_settings() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = hand.press_word(&tr("menu-windows"), egui::Pos2::ZERO) && hand.press_word(&tr("menu-settings"), egui::Pos2::ZERO) && hand.window_titled(&tr("win-settings")).is_some();
    let about = hand.press_word(&tr("menu-help"), egui::Pos2::ZERO) && hand.press_word(&tr("help-about"), egui::Pos2::ZERO) && hand.window_titled(&tr("win-about")).is_some();
    hand.key(Key::Escape);
    let about_gone = hand.window_titled(&tr("win-about")).is_none();
    hand.key(Key::Escape);
    let (settings, held) = (hand.window_titled(&tr("win-settings")).is_some(), hand.app.tools.armed.drawing());
    assert!(line && opened && about && about_gone, "setup: (line: {line}, settings: {opened}, about: {about}, about closed by Esc: {about_gone})");
    assert!(!settings, "the second Esc left the settings open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "the second Esc put the line down, as if the menu bar were the work");
}

/// A FOLDED WINDOW STANDS ASIDE, and the window under it takes the Esc. Reported behaviour: with Help folded above the
/// settings, Esc put the line in hand down and left both windows.
#[test]
fn esc_under_a_folded_help_closes_the_settings_and_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let opened = hand.press_word(&tr("menu-windows"), egui::Pos2::ZERO) && hand.press_word(&tr("menu-settings"), egui::Pos2::ZERO) && hand.window_titled(&tr("win-settings")).is_some();
    let title = tr("help-title");
    hand.key(Key::F1);
    let help = hand.app.win.help.open && hand.window_titled(&title).is_some();
    let folded = hand.fold_titled(&title);
    hand.key(Key::Escape);
    let (settings, held) = (hand.window_titled(&tr("win-settings")).is_some(), hand.app.tools.armed.drawing());
    assert!(line && opened && help && folded, "setup: (line: {line}, settings: {opened}, help: {help}, help folded: {folded})");
    assert!(!settings, "Esc under the folded help left the settings open");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "Esc under the folded help put the line down");
}

/// ESC HELD DOWN CLOSES ONE WINDOW: the repeats the system sends while the key is held are the same press. Reported
/// behaviour: a held Esc closed every open window, one a frame, and then put the line in hand down.
#[test]
fn esc_held_down_closes_one_window_and_keeps_the_line() {
    let _en = InEnglish::new();
    let mut app = App::default();
    let mut hand = Hand::new(&mut app);
    let line = line_in_hand(&mut hand);
    let settings = hand.press_word(&tr("menu-windows"), egui::Pos2::ZERO) && hand.press_word(&tr("menu-settings"), egui::Pos2::ZERO) && hand.window_titled(&tr("win-settings")).is_some();
    let params = hand.press_word(&tr("wb-params"), egui::Pos2::ZERO) && hand.shows(&tr("par-hint"));
    let esc = |pressed, repeat| egui::Event::Key { key: Key::Escape, physical_key: None, pressed, repeat, modifiers: Default::default() };
    hand.frame(vec![esc(true, false)]);
    for _ in 0..6 {
        hand.frame(vec![esc(true, true)]);
    }
    hand.frame(vec![esc(false, false)]);
    let (both, held) = (u8::from(hand.window_titled(&tr("win-settings")).is_some()) + u8::from(hand.shows(&tr("par-hint"))), hand.app.tools.armed.drawing());
    assert!(line && settings && params, "setup: (line: {line}, settings: {settings}, parameters: {params})");
    assert_eq!(both, 1, "a held Esc did not close exactly one of the two windows");
    assert_eq!(held, Some(qymcad_ui_state::SketchShape::Line), "a held Esc put the line down");
}
