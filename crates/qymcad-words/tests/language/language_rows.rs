//! The language the embedded catalogue speaks: the languages come from its folders, each named in itself; a choice
//! of another language changes the words and a missing key shows the key; an unknown code speaks English; the names
//! the program makes follow the language and the names a person types stay as typed; the build watches the folder.

use std::sync::Arc;

use qymcad_phrase::{Arg, DisplayName, Key, LanguageChoice, LanguageCode, Phrase, key};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

/// The words of the embedded catalogue for a choice.
fn words_for(catalogue: &Arc<Catalogue>, choice: &LanguageChoice) -> Words {
    Words::new(Arc::clone(catalogue), choice, &SystemLocale::stand_in("en"), KeyStyle::Plain)
}

/// The choice of the language `tag`.
fn chosen(tag: &str) -> LanguageChoice {
    LanguageChoice::Chosen(LanguageCode::parse(tag).expect("a tag"))
}

/// A Cyrillic letter.
fn cyrillic(c: char) -> bool {
    ('\u{400}'..='\u{4FF}').contains(&c)
}

#[test]
fn the_languages_of_the_embedded_catalogue_are_named_in_themselves() {
    let names: Vec<String> = Catalogue::embedded()
        .languages()
        .into_iter()
        .filter(|entry| ["en", "ru"].contains(&entry.code.as_str()))
        .map(|entry| format!("{}={}", entry.code.as_str(), entry.self_name))
        .collect();
    assert_eq!(names, ["en=English", "ru=\u{420}\u{443}\u{441}\u{441}\u{43A}\u{438}\u{439}"]);
}

#[test]
fn another_language_says_words_of_its_own_and_a_missing_key_shows_the_key() {
    let catalogue = Arc::new(Catalogue::embedded());
    let english = words_for(&catalogue, &chosen("en"));
    let russian = words_for(&catalogue, &chosen("ru"));
    assert_eq!(english.say_key(key!("menu-file")), "File");
    for menu in [key!("menu-file"), key!("file-save-as"), key!("file-save"), key!("help-about")] {
        let said = russian.say(&Phrase::new(menu));
        assert_ne!(said, english.say(&Phrase::new(menu)), "{}: the Russian words are the English ones", menu.as_str());
        assert_ne!(said, menu.as_str(), "{}: the key itself", menu.as_str());
    }
    assert_eq!(russian.say_key(key!("no-such-key-at-all")), "no-such-key-at-all", "a missing key is shown");
}

#[test]
fn an_unknown_language_code_speaks_english() {
    let catalogue = Arc::new(Catalogue::embedded());
    let unknown = words_for(&catalogue, &chosen("kl-XX"));
    assert_eq!(unknown.language(), &LanguageCode::english(), "an unknown code is brought to English");
    assert_eq!(unknown.say_key(key!("menu-file")), "File");
}

/// The names the program gives a document's nodes.
const MADE_NAMES: [Key; 7] = [
    key!("name-sketch"),
    key!("name-plane"),
    key!("name-assembly"),
    key!("name-part"),
    key!("name-instance"),
    key!("name-datum-point"),
    key!("name-datum-axis"),
];

#[test]
fn a_made_name_follows_the_language_and_a_typed_name_stays_as_typed() {
    let catalogue = Arc::new(Catalogue::embedded());
    let english = words_for(&catalogue, &chosen("en"));
    let russian = words_for(&catalogue, &chosen("ru"));
    let mut wrong: Vec<String> = Vec::new();
    for made in MADE_NAMES {
        let name = DisplayName::Made(Phrase::new(made));
        let en = english.name(&name);
        let ru = russian.name(&name);
        if en == made.as_str() || ru == made.as_str() {
            wrong.push(format!("{}: shown as its key ({en:?}, {ru:?})", made.as_str()));
        }
        if en.chars().any(cyrillic) {
            wrong.push(format!("{}: a Cyrillic letter in English: {en:?}", made.as_str()));
        }
        if en == ru {
            wrong.push(format!("{}: the same in both languages, so not from the catalogue: {en:?}", made.as_str()));
        }
    }
    let body = DisplayName::Made(Phrase::new(key!("name-body")).with("v", Arg::Count(3)));
    for words in [&english, &russian] {
        let said = words.name(&body);
        if !said.contains('3') || said.contains("name-body") {
            wrong.push(format!("{}: the body number is lost or the key shown: {said:?}", words.language().as_str()));
        }
        for typed in ["\u{41A}\u{440}\u{44B}\u{448}\u{43A}\u{430}", "Top Case", "bracket-left", "M8", "name-part"] {
            let shown = words.name(&DisplayName::Given(typed.into()));
            if shown != typed {
                wrong.push(format!("{}: the typed name {typed:?} became {shown:?}", words.language().as_str()));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_build_watches_the_catalogue_folder() {
    let build = include_str!("../../build.rs");
    let watched = build.contains("cargo:rerun-if-changed=../../i18n");
    assert!(watched, "an edit of a .ftl file would not rebuild the words");
}
