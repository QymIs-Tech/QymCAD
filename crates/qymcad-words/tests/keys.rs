//! The keys inside a sentence and a stored key alone, in every style, for the cases the released probes held that
//! `tests/say.rs` does not: a key with a name of several letters (`Ctrl+Enter`) after a dash, a key at the end of a
//! sentence, the Mac's own Control key inside a sentence and in Mac words, a stored Control key off a Mac, and the
//! Russian caption of Copy read from the embedded catalogue.

use std::sync::Arc;

use qymcad_phrase::{Key, LanguageChoice, LanguageCode, Phrase, key};
use qymcad_words::{Catalogue, FtlFile, KeyStyle, LanguageSource, SystemLocale, Words};

/// The English sentences of the released probes, one per key.
const SENTENCES: &str = "language-name = English
press-paste = pick the target component and press Ctrl+V
level-up = Go one level up \u{2014} Ctrl+Enter
control-a = press Control+A in a field
";

/// Words over the sentences in `style`.
fn words(style: KeyStyle) -> Words {
    let source = LanguageSource {
        folder: "en".to_owned(),
        files: vec![FtlFile { name: "main.ftl".to_owned(), bytes: SENTENCES.as_bytes().to_vec() }],
    };
    let catalogue = Arc::new(Catalogue::from_sources(vec![source]));
    Words::new(catalogue, &LanguageChoice::FollowSystem, &SystemLocale::stand_in("en"), style)
}

/// A sentence, a style, what it reads.
struct Sentence {
    key: Key,
    style: KeyStyle,
    want: &'static str,
}

#[test]
fn every_key_inside_a_released_sentence_is_written_in_its_style() {
    let rows = [
        Sentence {
            key: key!("press-paste"),
            style: KeyStyle::MacSymbols,
            want: "pick the target component and press \u{2318}V",
        },
        Sentence {
            key: key!("press-paste"),
            style: KeyStyle::Plain,
            want: "pick the target component and press Ctrl+V",
        },
        Sentence { key: key!("level-up"), style: KeyStyle::MacSymbols, want: "Go one level up \u{2014} \u{2318}Enter" },
        Sentence { key: key!("level-up"), style: KeyStyle::MacWords, want: "Go one level up \u{2014} Cmd+Enter" },
        Sentence { key: key!("control-a"), style: KeyStyle::MacSymbols, want: "press \u{2303}A in a field" },
        Sentence { key: key!("control-a"), style: KeyStyle::MacWords, want: "press Control+A in a field" },
        Sentence { key: key!("control-a"), style: KeyStyle::Plain, want: "press Control+A in a field" },
    ];
    let mut wrong: Vec<String> = Vec::new();
    for row in &rows {
        let said = words(row.style).say(&Phrase::new(row.key));
        if said != row.want {
            wrong.push(format!("{} in {:?}: {said:?}, want {:?}", row.key.as_str(), row.style, row.want));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A stored key, a style, its label.
struct Label {
    stored: &'static str,
    style: KeyStyle,
    want: &'static str,
}

#[test]
fn the_mac_control_key_is_its_own_modifier_and_off_a_mac_a_stored_key_reads_as_stored() {
    let rows = [
        Label { stored: "Control+Shift+J", style: KeyStyle::MacWords, want: "Control+Shift+J" },
        Label { stored: "Control+J", style: KeyStyle::Plain, want: "Control+J" },
        Label { stored: "Control+Shift+J", style: KeyStyle::MacSymbols, want: "\u{2303}\u{21E7}J" },
    ];
    let mut wrong: Vec<String> = Vec::new();
    for row in &rows {
        let label = words(row.style).key_label(row.stored);
        if label != row.want {
            wrong.push(format!("{} in {:?}: {label:?}, want {:?}", row.stored, row.style, row.want));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_russian_caption_of_copy_from_the_catalogue_writes_its_key_with_the_mac_symbol() {
    let catalogue = Arc::new(Catalogue::embedded());
    let choice = LanguageChoice::Chosen(LanguageCode::parse("ru").expect("ru"));
    let system = SystemLocale::stand_in("en");
    let plain = Words::new(Arc::clone(&catalogue), &choice, &system, KeyStyle::Plain);
    let mac = Words::new(catalogue, &choice, &system, KeyStyle::MacSymbols);
    let copy = Phrase::new(key!("act-copy-ctrl-c"));
    let stored = plain.say(&copy);
    assert!(stored.contains("Ctrl+C"), "the Russian caption of Copy holds no stored key: {stored:?}");
    assert_eq!(mac.say(&copy), stored.replace("Ctrl+C", "\u{2318}C"), "a key after a word of another script");
}
