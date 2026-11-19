//! A rename and a mention search find a name only where it stands whole: the rows of the released probes that the
//! table of `tests/rename.rs` lacks, and the name read from a file that could overlap itself.
//!
//! A name of letters, digits and `_` cannot overlap itself; the released program met `a+a` in `a+a+a` only because a
//! project file could hold any name. Here every name of a file goes through [`Ident::new`] when it is read, so the
//! overlapping name is refused at the reader, before any rename sees it.

use qymcad_value::{Formula, Ident, Rename};
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error as ReadError, StrDeserializer};

/// A formula, a rename, and the text after it.
struct RenameRow {
    formula: &'static str,
    from: &'static str,
    to: &'static str,
    after: &'static str,
}

const RENAMES: &[RenameRow] = &[
    RenameRow { formula: "wall+w", from: "w", to: "shirina", after: "wall+shirina" },
    // the released row was `pow(w,2)`; `pow` is no function of the language, so the word stands in a call of `max`
    RenameRow { formula: "max(w,2)", from: "w", to: "shirina", after: "max(shirina,2)" },
    RenameRow { formula: "w2+w_1+w", from: "w", to: "s", after: "w2+w_1+s" },
    RenameRow { formula: "(w+h)/w", from: "w", to: "s", after: "(s+h)/s" },
    RenameRow { formula: "h*2", from: "w", to: "s", after: "h*2" },
    RenameRow { formula: "ширина*2", from: "ширина", to: "длина", after: "длина*2" },
    RenameRow {
        formula: "ширина_общая+ширина", from: "ширина", to: "w", after: "ширина_общая+w"
    },
];

#[test]
fn the_released_rows_of_rename_replace_whole_names_only() {
    let mut wrong = Vec::new();
    for row in RENAMES {
        let formula = Formula::parse(row.formula).expect("a formula");
        let rename = Rename { from: Ident::new(row.from).expect("a name"), to: Ident::new(row.to).expect("a name") };
        let renamed = formula.renamed(&rename);
        if renamed.text() != row.after || Formula::parse(row.after).ok().as_ref() != Some(&renamed) {
            wrong.push(format!("{:?}: {:?}", row.formula, renamed.text()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A formula and whether it reads a name as a whole name.
struct Mention {
    formula: &'static str,
    name: &'static str,
    reads: bool,
}

const MENTIONS: &[Mention] = &[
    Mention { formula: "L*2", name: "L", reads: true },
    Mention { formula: "2*L + 3", name: "L", reads: true },
    Mention { formula: "Length/2", name: "Length", reads: true },
    Mention { formula: "Length/2", name: "L", reads: false },
    Mention { formula: "HOLE_D", name: "D", reads: false },
    Mention { formula: "ширина_общая", name: "ширина", reads: false },
    Mention { formula: "ширина_общая+ширина", name: "ширина", reads: true },
    Mention { formula: "длина", name: "длина", reads: true },
    // a name is mentioned only in its own case
    Mention { formula: "H*2", name: "H", reads: true },
    Mention { formula: "H*2", name: "h", reads: false },
    Mention { formula: "h*2", name: "H", reads: false },
];

#[test]
fn a_name_is_mentioned_only_where_it_stands_whole_and_in_its_own_case() {
    let mut wrong = Vec::new();
    for row in MENTIONS {
        let formula = Formula::parse(row.formula).expect("a formula");
        let name = Ident::new(row.name).expect("a name");
        if formula.mentions(&name) != row.reads {
            wrong.push(format!("{:?} reads {:?}: {}", row.formula, row.name, !row.reads));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The names a project file of the released program could hold and the rule refuses: each is refused when the file
/// is read, by the key of its refusal.
#[test]
fn a_stored_name_against_the_rule_is_refused_by_the_reader() {
    let mut wrong = Vec::new();
    let stored = [Stored { text: "a+a", key: "ident-bad-char" }, Stored { text: "", key: "ident-empty" }];
    for Stored { text, key } in stored {
        let read: StrDeserializer<'_, ReadError> = text.into_deserializer();
        let got = Ident::deserialize(read).map(|name| name.as_str().to_owned()).map_err(|error| error.to_string());
        if got.as_ref().err().map(String::as_str) != Some(key) {
            wrong.push(format!("{text:?}: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A name as a file holds it and the key it is refused by.
struct Stored {
    text: &'static str,
    key: &'static str,
}
