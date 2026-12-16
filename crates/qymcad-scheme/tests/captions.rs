//! Every colour, group and section of a colour scheme and every button and message of the scheme editor has words in
//! every language of the embedded catalogue: the screen of the scheme shows no key and no unfilled substitution.

use std::sync::Arc;

use qymcad_phrase::{Arg, LanguageChoice, Phrase, key};
use qymcad_scheme::{Role, RoleGroup, RoleSection};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

/// The buttons and captions of the scheme editor the released probe listed.
const EDITOR: [qymcad_phrase::Key; 18] = [
    key!("scheme-edit"),
    key!("scheme-duplicate"),
    key!("scheme-delete"),
    key!("scheme-save"),
    key!("scheme-name"),
    key!("scheme-rename"),
    key!("scheme-is-light"),
    key!("scheme-shading"),
    key!("scheme-shade-body"),
    key!("scheme-shade-body-hint"),
    key!("scheme-shade-mesh"),
    key!("scheme-shade-mesh-hint"),
    key!("scheme-shade-viewcube"),
    key!("scheme-shade-viewcube-hint"),
    key!("scheme-body-lighten"),
    key!("scheme-body-lighten-hint"),
    key!("scheme-body-saturate"),
    key!("scheme-body-saturate-hint"),
];

/// Every phrase of the scheme screen: each role, group and section caption, each editor button, and each message
/// with the values the released probe filled in.
fn every_phrase() -> Vec<Phrase> {
    let mut phrases: Vec<Phrase> = Role::ALL.iter().map(|role| Phrase::new(role.key())).collect();
    phrases.extend(RoleGroup::ALL.iter().map(|group| Phrase::new(group.key())));
    phrases.push(Phrase::new(RoleSection::Sketch.key()));
    phrases.extend(EDITOR.iter().map(|key| Phrase::new(*key)));
    let text = |value: &str| Arg::Text(value.to_owned());
    phrases.push(Phrase::new(key!("scheme-created")).with("name", text("X")).with("path", text("/p")));
    phrases.push(Phrase::new(key!("resource-written")).with("path", text("/p")));
    phrases.push(Phrase::new(key!("copy-of")).with("name", text("X")));
    phrases.push(Phrase::new(key!("copy-of-n")).with("name", text("X")).with("n", text("2")));
    phrases.push(Phrase::new(key!("scheme-deleted")).with("name", text("X")));
    let failures = [key!("scheme-load-failed")];
    for failed in failures {
        phrases.push(Phrase::new(failed).with("error", text("e")));
    }
    phrases
}

#[test]
fn every_caption_of_the_scheme_screen_has_words_in_every_language() {
    let catalogue = Arc::new(Catalogue::embedded());
    let release = std::env::var("QYMCAD_TIER").as_deref() == Ok("release");
    let phrases = every_phrase();
    let mut holes: Vec<String> = Vec::new();
    for entry in catalogue.languages() {
        let choice = LanguageChoice::Chosen(entry.code.clone());
        let words = Words::new(Arc::clone(&catalogue), &choice, &SystemLocale::stand_in("en"), KeyStyle::Plain);
        for phrase in &phrases {
            let place = format!("{}/{}", entry.code.as_str(), phrase.key.text());
            let said = words.say(phrase);
            if said == phrase.key.text() || said.trim().is_empty() {
                holes.push(format!("{place}: no words"));
            } else if said.contains("{$") || said.contains("{ $") {
                holes.push(format!("{place}: a substitution left unfilled in {said:?}"));
            }
            // between releases a caption may come in English only; a release holds every language whole
            if release && words.say_in(&entry.code, phrase).is_none() {
                holes.push(format!("{place}: shown in English to the reader of this language"));
            }
        }
    }
    assert!(holes.is_empty(), "the scheme screen would show keys:\n{}", holes.join("\n"));
}
