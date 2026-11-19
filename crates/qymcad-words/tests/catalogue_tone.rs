//! The familiar imperative the released list held and `tests/catalogue.rs` does not: no value of any language
//! of the embedded catalogue addresses the person with the familiar "izvol'" ("be so good as to").

use qymcad_words::Catalogue;

/// The familiar words of the released list that the contract of the catalogue lacks.
const FAMILIAR: [&str; 1] = ["\u{438}\u{437}\u{432}\u{43E}\u{43B}\u{44C}"];

#[test]
fn no_value_of_any_language_addresses_the_person_familiarly() {
    let catalogue = Catalogue::embedded();
    let mut wrong: Vec<String> = Vec::new();
    for language in catalogue.languages() {
        for entry in catalogue.entries(&language.code) {
            let low = entry.value.to_lowercase();
            for word in FAMILIAR.iter().filter(|word| low.split(|c: char| !c.is_alphabetic()).any(|t| t == **word)) {
                wrong.push(format!("{}/{} ({}): the familiar `{word}`", language.code.as_str(), entry.key, entry.file));
            }
        }
    }
    assert!(wrong.is_empty(), "{} values chat with the person:\n{}", wrong.len(), wrong.join("\n"));
}
