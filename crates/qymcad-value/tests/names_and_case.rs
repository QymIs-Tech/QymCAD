//! Names are case-sensitive, and the three constants are no names: the rows of the released probes that
//! `tests/idents.rs`, `tests/language.rs` and `tests/rename.rs` lack.

use std::collections::BTreeMap;

use qymcad_value::{Formula, Ident, IdentError, Rename};

/// A text and what [`Ident::new`] makes of it.
struct NameRow {
    text: &'static str,
    want: Result<&'static str, IdentError>,
}

const NAME_ROWS: &[NameRow] = &[
    NameRow { text: " pi ", want: Err(IdentError::Constant { name: "pi" }) },
    NameRow { text: "TAU", want: Ok("TAU") },
    NameRow { text: "e1", want: Ok("e1") },
    NameRow { text: "pi_2", want: Ok("pi_2") },
    NameRow { text: "taux", want: Ok("taux") },
    NameRow { text: "len", want: Ok("len") },
    NameRow { text: "_len2", want: Ok("_len2") },
    NameRow { text: "  len  ", want: Ok("len") },
];

#[test]
fn the_names_of_the_constants_are_refused_and_other_cases_and_longer_words_are_names() {
    let mut wrong = Vec::new();
    for row in NAME_ROWS {
        let got = Ident::new(row.text);
        let got_text = got.as_ref().map(Ident::as_str).map_err(|refused| *refused);
        if got_text != row.want {
            wrong.push(format!("{:?}: {got_text:?}", row.text));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every name that is like a constant and no constant reaches its value: `{name} * 2` with the name at 5 is 10, not
/// the constant times two.
#[test]
fn a_value_named_like_a_constant_in_another_case_is_read_by_a_formula() {
    let mut wrong = Vec::new();
    for name in ["E", "Pi", "TAU", "e1", "pi_2", "taux"] {
        let mut scope = BTreeMap::new();
        scope.insert(Ident::new(name).expect("no constant"), 5.0);
        let got = Formula::parse(&format!("{name} * 2")).and_then(|formula| formula.eval(&scope));
        if got != Ok(10.0) {
            wrong.push(format!("{name} * 2 -> {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn renaming_a_name_leaves_the_name_in_another_case() {
    let formula = Formula::parse("H*2+h").expect("a formula");
    let rename = Rename { from: Ident::new("H").expect("a name"), to: Ident::new("s").expect("a name") };
    assert_eq!(formula.renamed(&rename).text(), "s*2+h");
}
