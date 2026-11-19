//! The identifier rule, by one table of texts over the character classes, and its agreement with the tokenizer and
//! with completion.

use std::collections::BTreeMap;

use qymcad_phrase::{MessageKey, Said, Tone};
use qymcad_value::{ExprError, Formula, Ident, IdentError, caret_word};

/// A text and what [`Ident::new`] makes of it: the name, or the refusal.
struct Row {
    text: &'static str,
    want: Result<&'static str, IdentError>,
}

const ROWS: &[Row] = &[
    Row { text: "w", want: Ok("w") },
    Row { text: "_w", want: Ok("_w") },
    Row { text: "_", want: Ok("_") },
    Row { text: "w2", want: Ok("w2") },
    Row { text: "W", want: Ok("W") },
    Row { text: "  w  ", want: Ok("w") },
    Row { text: "ширина", want: Ok("ширина") },
    Row { text: "Ширина_2", want: Ok("Ширина_2") },
    Row { text: "E", want: Ok("E") },
    Row { text: "Pi", want: Ok("Pi") },
    Row { text: "inf", want: Ok("inf") },
    Row { text: "nan", want: Ok("nan") },
    Row { text: "", want: Err(IdentError::Empty) },
    Row { text: "   ", want: Err(IdentError::Empty) },
    Row { text: "2w", want: Err(IdentError::BadStart { found: '2' }) },
    Row { text: "\u{2212}w", want: Err(IdentError::BadStart { found: '\u{2212}' }) },
    Row { text: "-w", want: Err(IdentError::BadStart { found: '-' }) },
    Row { text: "\u{b0}", want: Err(IdentError::BadStart { found: '\u{b0}' }) },
    Row { text: ".w", want: Err(IdentError::BadStart { found: '.' }) },
    Row { text: "w\u{2212}1", want: Err(IdentError::BadChar { found: '\u{2212}' }) },
    Row { text: "w\u{b0}", want: Err(IdentError::BadChar { found: '\u{b0}' }) },
    Row { text: "моя длина", want: Err(IdentError::BadChar { found: ' ' }) },
    Row { text: "a.b", want: Err(IdentError::BadChar { found: '.' }) },
    Row { text: "a-b", want: Err(IdentError::BadChar { found: '-' }) },
    Row { text: "a,b", want: Err(IdentError::BadChar { found: ',' }) },
    Row { text: "pi", want: Err(IdentError::Constant { name: "pi" }) },
    Row { text: "tau", want: Err(IdentError::Constant { name: "tau" }) },
    Row { text: "e", want: Err(IdentError::Constant { name: "e" }) },
];

#[test]
fn every_row_of_the_identifier_table_gives_its_outcome() {
    for row in ROWS {
        let got = Ident::new(row.text);
        let got_text = got.as_ref().map(Ident::as_str).map_err(|refused| *refused);
        assert_eq!(got_text, row.want, "{:?}", row.text);
    }
}

#[test]
fn the_tokenizer_reads_every_name_the_rule_takes_as_one_name() {
    for row in ROWS {
        let Ok(name) = row.want else { continue };
        let ident = Ident::new(name).unwrap();
        let formula = Formula::parse(row.text).unwrap();
        let names: Vec<&Ident> = formula.names().collect();
        assert_eq!(names, vec![&ident], "{:?}", row.text);
        let mut scope = BTreeMap::new();
        scope.insert(ident, 7.0);
        assert_eq!(formula.eval(&scope).map(|value| value.to_string()), Ok("7".to_owned()), "{:?}", row.text);
    }
}

#[test]
fn the_tokenizer_never_reads_a_refused_name_as_one_name() {
    for row in ROWS {
        let Err(refused) = row.want else { continue };
        let names: Option<usize> = Formula::parse(row.text).ok().map(|formula| formula.names().count());
        match refused {
            // a constant is read as the constant, not as a name
            IdentError::Constant { .. } => assert_eq!(names, Some(0), "{:?}", row.text),
            // blank text, a bad first character or a character inside: never exactly one whole name
            IdentError::Empty | IdentError::BadStart { .. } | IdentError::BadChar { .. } => {
                let one_whole = Formula::parse(row.text).is_ok_and(|formula| {
                    formula.names().count() == 1 && formula.names().all(|name| name.as_str() == row.text.trim())
                });
                assert!(!one_whole, "{:?} read as one name", row.text);
            }
        }
    }
}

#[test]
fn a_degree_sign_in_a_formula_is_an_unknown_character() {
    assert_eq!(Formula::parse("w\u{b0}").unwrap_err(), ExprError::UnknownChar { found: '\u{b0}' });
}

#[test]
fn every_ident_error_is_said_as_a_refusal_with_its_own_key() {
    let errors = [
        IdentError::Empty,
        IdentError::BadStart { found: '2' },
        IdentError::BadChar { found: ' ' },
        IdentError::Constant { name: "tau" },
    ];
    let mut keys = Vec::new();
    for error in errors {
        assert_eq!(error.tone(), Tone::Refusal, "{error:?}");
        let MessageKey::Builtin(key) = error.phrase().key else { panic!("{error:?} is said by a plugin key") };
        keys.push(key.as_str());
    }
    assert_eq!(keys, ["ident-empty", "ident-bad-start", "ident-bad-char", "par-name-constant"]);
}

/// A text with the caret at its end, and the word completion matches.
struct Caret {
    text: &'static str,
    word: &'static str,
}

const CARETS: &[Caret] = &[
    Caret { text: "w + шир", word: "шир" },
    Caret { text: "2*w2", word: "w2" },
    Caret { text: "12", word: "" },
    Caret { text: "2w", word: "w" },
    Caret { text: "w\u{2212}", word: "" },
    Caret { text: "w\u{2212}h", word: "h" },
    Caret { text: "a\u{b0}b", word: "b" },
    Caret { text: "max(_x", word: "_x" },
    Caret { text: "", word: "" },
    Caret { text: "w ", word: "" },
];

#[test]
fn caret_word_takes_the_name_before_the_caret_by_the_same_rule() {
    for row in CARETS {
        let found = caret_word(row.text, row.text.len());
        assert_eq!(found.text, row.word, "{:?}", row.text);
        assert_eq!(&row.text[found.start..found.start + found.text.len()], row.word, "{:?}", row.text);
    }
}

#[test]
fn caret_word_inside_a_letter_or_past_the_end_moves_to_a_boundary() {
    // the first letter of the word is a Cyrillic letter of two bytes: a caret at byte 1 stands inside it
    assert_eq!(caret_word("шир", 1).text, "");
    assert_eq!(caret_word("шир", 3).text, "ш");
    assert_eq!(caret_word("шир", 100).text, "шир");
}

/// A text a file may hold as a name and the readable name it is mended to.
struct Mended {
    text: &'static str,
    want: &'static str,
}

/// THE NEAREST READABLE NAME MENDS WHAT THE RULE REFUSES AND KEEPS WHAT IT TAKES: every row of the table mends to a
/// name the rule takes, a name the rule takes is kept as the rule reads it, and the ways a file's name is refused
/// mend as the converter of old files renames a parameter (released: such a parameter stayed and could be renamed).
#[test]
fn the_readable_name_mends_what_the_rule_refuses_and_keeps_what_it_takes() {
    let mut faults = Vec::new();
    for row in ROWS {
        let mended = Ident::readable(row.text);
        if Ident::new(mended.as_str()).as_ref() != Ok(&mended) {
            faults.push(format!("{:?} mends to {:?}, which the rule refuses", row.text, mended.as_str()));
        }
        if let Ok(name) = row.want
            && mended.as_str() != name
        {
            faults.push(format!("{:?}, a name the rule takes as {name:?}, mends to {:?}", row.text, mended.as_str()));
        }
    }
    let mends = [
        Mended { text: "a+a", want: "a_a" },
        Mended { text: "2w", want: "v_2w" },
        Mended { text: "pi", want: "pi_v" },
        Mended { text: "", want: "v" },
        Mended { text: "моя длина", want: "моя_длина" },
        Mended { text: "bad name", want: "bad_name" },
    ];
    for row in mends {
        let got = Ident::readable(row.text);
        if got.as_str() != row.want {
            faults.push(format!("{:?} mends to {:?}, not {:?}", row.text, got.as_str(), row.want));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
