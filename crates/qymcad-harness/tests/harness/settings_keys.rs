//! THE PAGE OF THE KEYBOARD AND ESC, driven by hand in real frames, a circle in hand in the sketch behind the window.

use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::key;
use qymcad_tool::{Code, EntryDoor, ToolId};

use crate::start;

/// The circle of the sketch.
fn circle(driver: &Driver) -> ToolId {
    driver.tool("sketch", Code::new("circle").expect("a code")).expect("the tool")
}

/// Whether the settings window is open.
fn settings_open(driver: &Driver) -> bool {
    driver.settings_window().is_ok()
}

/// Whether the words of `key` stand on screen.
fn shown(driver: &Driver, words: qymcad_phrase::Key) -> bool {
    !driver.widgets(&driver.say(words)).is_empty()
}

/// A sketch holding the rectangle, the circle taken by its button, the settings open on the page of the keyboard.
fn circle_behind_the_keys(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
    let tool = circle(&driver);
    let _taken = driver.take_by(&tool, EntryDoor::Button).expect("the circle taken");
    driver.settle().expect("settled");
    driver.settings_page(key!("settings-sec-keyboard")).expect("the page of the keyboard");
    driver
}

/// The key button of the circle's row pressed, the table filtered to the circle first.
fn wait_for_the_circle(driver: &mut Driver) {
    let filter = driver.say(key!("hotkeys-filter-hint"));
    let field = driver.widgets(&filter).into_iter().find_map(|node| node.bounds).expect("the filter");
    driver.click(field.center()).expect("the filter clicked");
    let name = driver.say(key!("sk-circle"));
    driver.type_text(&name).expect("the circle typed");
    let button = driver
        .widgets("C")
        .into_iter()
        .filter(|node| node.role == "Button")
        .find_map(|node| node.bounds)
        .expect("the key of the circle");
    driver.click(button.center()).expect("the key pressed");
    driver.settle().expect("settled");
}

/// ESC AT THE QUESTION OF A CLASH ANSWERS "KEEP AS IT WAS": the circle's key asked to be L, which the line holds, the
/// question stands; Esc takes it away, the keys stay the factory ones, the settings stay open and the circle behind
/// them stays in hand. Red before: the question stood after Esc, and Esc put the circle down.
#[test]
fn esc_at_the_question_of_a_clash_keeps_the_key_and_reaches_nothing_behind() {
    let mut driver = circle_behind_the_keys("keys-esc-clash");
    wait_for_the_circle(&mut driver);
    driver.key(egui::Key::L).expect("L");
    driver.settle().expect("settled");
    assert!(shown(&driver, key!("hotkeys-cancel")), "GUARD: L, the line's key, asks the question of a clash");
    driver.key(egui::Key::Escape).expect("Esc");
    driver.settle().expect("settled");
    let asked = shown(&driver, key!("hotkeys-cancel"));
    let open = settings_open(&driver);
    let changed = driver.harness().settings().map(|settings| settings.hotkeys.changed().len());
    let held = driver.tool_in_hand();
    let circle = circle(&driver);
    driver.quit();
    assert!(!asked, "the question stands after Esc");
    assert!(open, "Esc at the question closed the settings");
    assert_eq!(changed, Some(0), "Esc at the question changed a key");
    assert_eq!(held, Some(circle), "Esc at the question reached the tool behind the settings");
}

/// ESC OVER THE TABLE OF THE KEYS, with no question asked, is the program's as over any page of the settings: the
/// settings stay open (no page of them closes by Esc) and the tool behind is put down, the same over General.
#[test]
fn esc_over_the_table_is_the_same_as_over_any_page() {
    let mut wrong = Vec::new();
    for page in [key!("settings-sec-keyboard"), key!("settings-sec-general")] {
        let mut driver = circle_behind_the_keys(&format!("keys-esc-{}", page.as_str()));
        driver.settings_page(page).expect("the page");
        driver.key(egui::Key::Escape).expect("Esc");
        driver.settle().expect("settled");
        let open = settings_open(&driver);
        let held = driver.tool_in_hand();
        driver.quit();
        if !open || held.is_some() {
            wrong.push(format!("{}: settings open {open}, in hand {held:?}", page.as_str()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// WHILE THE TABLE WAITS FOR A KEY NOTHING ELSE OF THE WINDOW IS REACHED: the wait stands over the whole window, so a
/// click on the cross of the settings closes nothing and the next key pressed is the key bound; the wait ends with it
/// and the keyboard is the program's again. The settings cannot be closed, folded or searched with the wait standing,
/// so no key is left waited for behind a window gone.
#[test]
fn while_the_table_waits_the_next_key_is_bound_and_nothing_else_is_reached() {
    let mut driver = circle_behind_the_keys("keys-wait-holds");
    driver.escape().expect("the circle put down");
    wait_for_the_circle(&mut driver);
    assert!(shown(&driver, key!("hotkeys-press")), "GUARD: the table waits for the circle's key");
    driver.close_settings_if_open().expect("the cross clicked");
    let open = settings_open(&driver);
    driver.key(egui::Key::J).expect("J");
    driver.settle().expect("settled");
    let waiting = shown(&driver, key!("hotkeys-press"));
    let changed = driver.harness().settings().map(|settings| settings.hotkeys.changed().len());
    driver.close_settings_if_open().expect("the settings closed");
    driver.key(egui::Key::J).expect("J again");
    driver.settle().expect("settled");
    let held = driver.tool_in_hand();
    let circle = circle(&driver);
    driver.quit();
    assert!(open, "the cross closed the settings with the wait standing");
    assert!(!waiting, "the table still waits after J");
    assert_eq!(changed, Some(1), "J is not the circle's key");
    assert_eq!(held, Some(circle), "J, the circle's key now, does not take the circle");
}
