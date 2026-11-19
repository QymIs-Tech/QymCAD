//! The contract over the whole embedded catalogue, read only through [`Catalogue::entries`]: every language is read
//! without a fault, holds no key English lacks, agrees with English on the substitutions of every key, and every
//! value of every language obeys the rules of the words on screen.
//!
//! Completeness (every English key in every language) is a release check: between releases a key may arrive in
//! English only, and the reader of another language sees English for it.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_phrase::LanguageCode;
use qymcad_words::{Catalogue, CatalogueEntry};

/// The languages the repository ships; a fifth folder is a new row here, not a silent addition.
const SHIPPED: &[&str] = &["en", "kk", "ru", "uk"];

/// The words of the developer, not of the person at the part. Each row comes from a value that once carried it.
const INTERNAL_WORDS: &[&str] = &["persistent", "jacobian", "персистент", "якобиан", "топологи", "topology"];

/// The familiar imperative, which reads as chatting with the person: hints address the reader politely.
const FAMILIAR: &[&str] = &[
    "выбери",
    "кликни",
    "нажми",
    "укажи",
    "поставь",
    "возьми",
    "потяни",
    "открой",
    "закрой",
    "введи",
    "наведи",
    "щёлкни",
    "щелкни",
    "перетащи",
    "отпусти",
    "начни",
    "проверь",
    "задай",
    "жми",
    "ткни",
    "двигай",
    "тяни",
    "смотри",
    "сделай",
];

/// The characters besides ASCII and letters that a caption may hold: dashes, quotation marks, the ellipsis, the
/// middle dot, the degree, multiplication and superscript signs, the numero sign. Every other symbol (arrows,
/// mathematical operators, shapes, dingbats, the single angle quotation marks) is drawn by whichever font claimed it
/// first, often as a box; an icon belongs in the code.
const ALLOWED_SYMBOLS: &[char] = &[
    '\u{2014}', '\u{2013}', '\u{AB}', '\u{BB}', '\u{201C}', '\u{201D}', '\u{201E}', '\u{2018}', '\u{2019}', '\u{2026}',
    '\u{B7}', '\u{B0}', '\u{D7}', '\u{B2}', '\u{B3}', '\u{2116}', '\u{A0}',
];

/// True when `c` may stand in a caption.
fn drawable(c: char) -> bool {
    c.is_ascii() || c.is_alphabetic() || ALLOWED_SYMBOLS.contains(&c)
}

/// The code of a shipped language.
fn code(tag: &str) -> LanguageCode {
    LanguageCode::parse(tag).expect("a shipped language tag")
}

/// The entries of a language by key.
fn by_key(entries: &[CatalogueEntry]) -> BTreeMap<&str, &CatalogueEntry> {
    entries.iter().map(|entry| (entry.key.as_str(), entry)).collect()
}

#[test]
fn the_embedded_catalogue_reads_without_a_fault() {
    let catalogue = Catalogue::embedded();
    assert_eq!(catalogue.problems(), &[], "faults met while reading the catalogue");
    let codes: Vec<String> = catalogue.languages().into_iter().map(|entry| entry.code.as_str().to_owned()).collect();
    assert_eq!(codes, SHIPPED, "the languages of the catalogue");
    for entry in catalogue.languages() {
        assert_ne!(entry.self_name, entry.code.as_str(), "{} names itself", entry.code.as_str());
    }
    assert!(catalogue.entries(&LanguageCode::english()).len() > 2000, "suspiciously few English keys");
}

#[test]
fn no_language_holds_a_key_english_lacks_and_every_key_agrees_on_substitutions() {
    let catalogue = Catalogue::embedded();
    let english = by_key(catalogue.entries(&LanguageCode::english()));
    let mut wrong: Vec<String> = Vec::new();
    for tag in SHIPPED {
        for entry in catalogue.entries(&code(tag)) {
            match english.get(entry.key.as_str()) {
                None => wrong.push(format!("{tag}/{}: not in English", entry.key)),
                Some(reference) if reference.placeholders != entry.placeholders => wrong.push(format!(
                    "{tag}/{}: substitutions {:?}, English has {:?}",
                    entry.key, entry.placeholders, reference.placeholders
                )),
                Some(_) => {}
            }
        }
    }
    assert!(wrong.is_empty(), "{} keys disagree with English:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_language_holds_every_english_key_for_a_release() {
    if std::env::var("QYMCAD_TIER").as_deref() != Ok("release") {
        println!("PASSED OVER: the completeness of every language is a release check (QYMCAD_TIER=release)");
        return;
    }
    let catalogue = Catalogue::embedded();
    let english: BTreeSet<&str> =
        catalogue.entries(&LanguageCode::english()).iter().map(|entry| entry.key.as_str()).collect();
    let mut holes: Vec<String> = Vec::new();
    for tag in SHIPPED {
        let have: BTreeSet<&str> = catalogue.entries(&code(tag)).iter().map(|entry| entry.key.as_str()).collect();
        holes.extend(english.difference(&have).map(|key| format!("{tag}/{key}")));
    }
    assert!(
        holes.is_empty(),
        "{} keys shown in English to readers of another language:\n{}",
        holes.len(),
        holes.join("\n")
    );
}

#[test]
fn every_value_of_every_language_obeys_the_rules_of_the_words_on_screen() {
    let catalogue = Catalogue::embedded();
    let mut wrong: Vec<String> = Vec::new();
    for tag in SHIPPED {
        for entry in catalogue.entries(&code(tag)) {
            let place = format!("{tag}/{} ({})", entry.key, entry.file);
            let value = entry.value.trim();
            let low = entry.value.to_lowercase();
            let key_shape = entry.key.starts_with(|c: char| c.is_ascii_lowercase())
                && entry.key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !key_shape {
                wrong.push(format!("{place}: the key is not kebab-case"));
            }
            if value.is_empty() {
                wrong.push(format!("{place}: empty"));
            }
            if value.len() > 1 && value.starts_with('"') && value.ends_with('"') {
                wrong.push(format!("{place}: wrapped in bare quotes, which reach the screen; write {{ \" ... \" }}"));
            }
            for c in entry.value.chars().filter(|c| !drawable(*c)) {
                wrong.push(format!("{place}: the symbol U+{:04X} where a word belongs", u32::from(c)));
            }
            for word in INTERNAL_WORDS.iter().filter(|word| low.contains(**word)) {
                wrong.push(format!("{place}: the internal word `{word}`"));
            }
            for word in FAMILIAR.iter().filter(|word| low.split(|c: char| !c.is_alphabetic()).any(|t| t == **word)) {
                wrong.push(format!("{place}: the familiar `{word}`"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} values break the rules:\n{}", wrong.len(), wrong.join("\n"));
}

/// IN ENGLISH NO WORD ON SCREEN HOLDS A RUSSIAN LETTER: every value of the English catalogue, a refusal of the kernel
/// among them, is free of the letters a..ya of Russian.
#[test]
fn in_english_no_word_on_screen_holds_a_russian_letter() {
    let catalogue = Catalogue::embedded();
    let russian = |c: char| ('\u{0400}'..='\u{04ff}').contains(&c);
    let wrong: Vec<String> = catalogue
        .entries(&code("en"))
        .iter()
        .filter(|entry| entry.value.chars().any(russian))
        .map(|entry| format!("{} ({}): {}", entry.key, entry.file, entry.value))
        .collect();
    assert!(wrong.is_empty(), "{} English values hold a Russian letter:\n{}", wrong.len(), wrong.join("\n"));
}
