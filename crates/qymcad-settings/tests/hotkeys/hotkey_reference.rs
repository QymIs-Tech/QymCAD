//! THE REFERENCE OF THE KEYS HOLDS KEYS OF THE CATALOGUE, NOT PHRASES: every general row says what it does by a key of
//! the program's catalogue of its own, so a missing translation is a key the words crate sees, not a phrase frozen in
//! one language; and no two rows share one, so the reference never lists two actions as one.

use std::collections::BTreeSet;

use qymcad_phrase::MessageKey;
use qymcad_settings::hotkeys::general_rows;

#[test]
fn every_general_row_says_what_it_does_by_a_key_of_its_own() {
    let mut seen = BTreeSet::new();
    let mut wrong = Vec::new();
    for row in general_rows() {
        let MessageKey::Builtin(what) = &row.what else {
            wrong.push(format!("{} says what it does by a plugin's key", row.action));
            continue;
        };
        let spelled = what.as_str().to_owned();
        if !spelled.starts_with("hotkey-general-") {
            wrong.push(format!("{} says what it does by {spelled}, not a key of the general reference", row.action));
        }
        if !seen.insert(spelled.clone()) {
            wrong.push(format!("{} shares {spelled} with another row", row.action));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
