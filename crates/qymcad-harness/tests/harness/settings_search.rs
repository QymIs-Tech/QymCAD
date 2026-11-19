//! THE SEARCH OF THE SETTINGS finds a row by the words of its label in the language of the program: the label of the
//! opacity of the bar, a row of the page of the panels, typed into the search field of the settings window shows that
//! row and takes away the row of the language, which the page the window opens on shows, in English and in Russian.

use qymcad_harness::{CheckHome, Driver, Machine};
use qymcad_phrase::key;

use crate::params::TEXT_INPUT;

/// The program started on a fresh home speaking `locale`, the settings window open.
fn settings_in(locale: &str) -> Driver {
    let home = CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "settings-search")
        .expect("a home of the check");
    let machine = Machine { locale: locale.to_owned(), ..Machine::of(home) };
    let mut driver = Driver::start(machine).expect("the program starts");
    driver.menu(&[key!("menu-windows"), key!("win-settings")]).expect("Windows -> Settings");
    driver.settle().expect("the program comes to rest");
    driver
}

/// The search field of the settings window: the topmost field of text inside it.
fn search_field(driver: &Driver) -> egui::Rect {
    let window = driver.settings_window().expect("the settings window is open");
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == TEXT_INPUT)
        .filter_map(|node| node.bounds)
        .filter(|rect| window.contains(rect.center()))
        .min_by(|a, b| a.top().total_cmp(&b.top()))
        .expect("the settings window has a search field")
}

#[test]
fn the_search_of_the_settings_finds_a_row_by_its_label_in_english_and_in_russian() {
    let mut faults = Vec::new();
    for locale in ["en", "ru"] {
        let mut driver = settings_in(locale);
        let wanted = driver.say(key!("settings-bar-opacity"));
        let other = driver.say(key!("settings-language"));
        let shown_first = driver.widget(&other).is_some();
        let field = search_field(&driver);
        driver.click(field.center()).expect("the search field takes the keyboard");
        driver.type_text(&wanted).expect("the label typed");
        let found = driver.widget(&wanted).is_some_and(|node| node.bounds != Some(field));
        let left = driver.widget(&other).is_some();
        driver.quit();
        if !shown_first || !found || left {
            faults.push(format!(
                "{locale}: the row {other:?} shown before {shown_first}, {wanted:?} found {found}, {other:?} still \
                 shown {left}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
