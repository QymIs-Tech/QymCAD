//! Every word the program may write is drawn by the window's own fonts: every character of every value of every
//! language of the catalogue has a glyph in the family the interface writes with. A character without one is drawn as
//! a box, and the reader of that language sees a hole in the sentence.

use std::collections::BTreeMap;

use qymcad::harness::Harness;
use qymcad_words::Catalogue;

use crate::hand::{empty_home, start_on};

#[test]
fn every_character_of_every_catalogue_value_in_every_language_has_a_glyph_in_the_windows_fonts() {
    let home = empty_home();
    let harness = Harness::start(start_on(&home)).expect("the program starts");
    let catalogue = Catalogue::embedded();
    let mut boxes: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for language in catalogue.languages() {
        for entry in catalogue.entries(&language.code) {
            let missing = harness.glyphs_missing(&entry.value).expect("the program runs");
            if !missing.is_empty() {
                let shown: String = missing.iter().fold(String::new(), |mut text, c| {
                    use std::fmt::Write as _;
                    let _written = write!(text, "U+{:04X} ", u32::from(*c));
                    text
                });
                boxes.entry(language.code.as_str().to_owned()).or_default().push(format!("{}: {shown}", entry.key));
            }
        }
    }
    assert!(boxes.is_empty(), "characters drawn as a box, by language: {boxes:#?}");
}

#[test]
fn a_character_no_font_holds_is_named_and_a_written_one_is_not() {
    let home = empty_home();
    let harness = Harness::start(start_on(&home)).expect("the program starts");
    let private_use = '\u{10FFFD}';
    let text = format!("Extrude {private_use} Выдавить");
    assert_eq!(harness.glyphs_missing(&text), Some(vec![private_use]));
}
