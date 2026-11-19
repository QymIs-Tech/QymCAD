//! The program starts on every kind of home a person can have: an empty one (the first start), and one whose settings
//! file cannot be read - which is said, and the program runs with the factory settings.

use qymcad::harness::Harness;
use qymcad_home::Home;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_settings::Settings;

use crate::hand::{empty_home, start_on};

/// A kind of home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HomeKind {
    /// Nothing in it: the first start.
    Empty,
    /// A settings file of bytes that are no settings.
    BrokenSettings,
}

/// What a start on a home of `kind` gives: the warnings said and the settings the program runs with.
struct Started {
    kind: HomeKind,
    warnings: usize,
    settings: Settings,
    menu_seen: bool,
}

fn start(kind: HomeKind) -> Started {
    let home = empty_home();
    if kind == HomeKind::BrokenSettings {
        let file = Home::under(home.path()).settings_file();
        std::fs::create_dir_all(file.parent().expect("the settings file has a folder")).expect("its folder");
        std::fs::write(&file, b"(general: [this is not \x00 a settings record").expect("a broken settings file");
    }
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    let file_menu = harness.say(&Phrase::new(key!("menu-file")));
    let started = Started {
        kind,
        warnings: harness.told().iter().filter(|told| told.tone == Tone::Warning).count(),
        settings: harness.settings().expect("a running program has settings").clone(),
        menu_seen: harness.seen().nodes.iter().any(|node| node.label.as_deref() == Some(file_menu.as_str())),
    };
    harness.quit();
    started
}

#[test]
fn the_program_starts_on_every_kind_of_home_and_says_a_broken_settings_file() {
    let empty = start(HomeKind::Empty);
    let broken = start(HomeKind::BrokenSettings);
    for started in [&empty, &broken] {
        let kind = started.kind;
        assert!(started.menu_seen, "{kind:?}: the window shows its menu");
        assert_eq!(started.settings, Settings::default(), "{kind:?}: the program runs with the factory settings");
    }
    assert!(
        broken.warnings > empty.warnings,
        "a settings file that cannot be read is said: {} warnings against {} on an empty home",
        broken.warnings,
        empty.warnings
    );
}
