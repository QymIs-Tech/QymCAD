//! THE HELP FOLLOWS THE LANGUAGE OF THE WINDOW while its own language is not set: a program speaking Russian reads
//! its help in Russian; the language of the window changed in the settings, the help changes with it (to English for a
//! language the help has no articles in), and the language chosen back brings the Russian help back.

use qymcad_harness::{CheckHome, Driver, Machine};
use qymcad_phrase::LanguageCode;

#[test]
fn the_help_follows_the_language_of_the_window_while_its_own_is_not_set() {
    let home = CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "help-follows-the-window")
        .expect("a home of the check");
    let mut driver =
        Driver::start(Machine { locale: "ru".to_owned(), ..Machine::of(home) }).expect("the program starts");
    let russian = LanguageCode::parse("ru").expect("a language code");
    let first = driver.harness().help_language();
    let switch = driver.switch_language().expect("another language chosen");
    let other = driver.harness().help_language();
    driver.switch_back(switch).expect("Russian chosen back");
    let back = driver.harness().help_language();
    driver.quit();
    assert_eq!(first.as_ref(), Some(&russian), "a program speaking Russian reads its help in {first:?}");
    assert!(other.is_some() && other != first, "the window changed its language and the help stayed {other:?}");
    assert_eq!(back.as_ref(), Some(&russian), "Russian chosen back, the help is read in {back:?}");
}
