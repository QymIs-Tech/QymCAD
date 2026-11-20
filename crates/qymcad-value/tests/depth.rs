//! A formula nested too deep is refused, not left to run the stack out; a long formula that does not nest is read.
//!
//! `tests/language.rs` holds each way of nesting at the limit and one past it. These rows go to 20 000 levels, past
//! where a 2 MiB stack ran out in the released parser (about 4 375 parentheses): the limit is counted before the parse
//! descends, so a formula past it is refused in words, not by a stack run out, and a stored formula of that depth is
//! read, its file kept open, and named by its refusal at every evaluation. They run on the thread of the check, 2 MiB, a quarter of the
//! 8 MiB every thread of the program has, so a limit that holds here holds there with the rest of the stack in use.

use std::collections::BTreeMap;

use qymcad_value::{ExprError, Formula, Limits};
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::Error as ReadError;

/// Levels past where the released parser ran a 2 MiB stack out.
const DEEP: usize = 20_000;

/// Terms of the long flat sum: ten times the length of the flat row of `tests/language.rs`.
const FLAT_TERMS: usize = 100_001;

/// A way a formula nests, and a formula nested that way.
struct Nesting {
    what: &'static str,
    text: String,
}

/// What a way of nesting opens and closes round the core `1`.
struct Wrap {
    open: &'static str,
    close: &'static str,
}

/// `1` wrapped by `wrap`, `levels` times over.
fn nested(wrap: &Wrap, levels: usize) -> String {
    format!("{}1{}", wrap.open.repeat(levels), wrap.close.repeat(levels))
}

/// Every way of nesting, `levels` deep.
fn nestings(levels: usize) -> [Nesting; 4] {
    [
        Nesting { what: "parentheses", text: nested(&Wrap { open: "(", close: ")" }, levels) },
        Nesting { what: "function calls", text: nested(&Wrap { open: "abs(", close: ")" }, levels) },
        Nesting { what: "signs", text: format!("{}1", "-".repeat(levels)) },
        Nesting { what: "powers", text: format!("{}1", "1^".repeat(levels)) },
    ]
}

/// The outcome of `text` read and evaluated with no names.
fn outcome(text: &str) -> Result<f64, ExprError> {
    Formula::parse(text)?.eval(&BTreeMap::new())
}

#[test]
fn every_way_of_nesting_at_the_limit_is_read_and_one_past_it_is_refused() {
    let limit = Limits::MAX_FORMULA_DEPTH;
    let mut wrong = Vec::new();
    for Nesting { what, text } in nestings(limit) {
        // an even count of signs gives 1, as every other way does
        let want = if what == "signs" && limit % 2 == 1 { -1.0 } else { 1.0 };
        let got = outcome(&text);
        if got != Ok(want) {
            wrong.push(format!("{limit} levels of {what}: {got:?}"));
        }
    }
    for Nesting { what, text } in nestings(limit + 1) {
        let got = outcome(&text);
        if got != Err(ExprError::TooDeep { limit }) {
            wrong.push(format!("{} levels of {what}: {got:?}", limit + 1));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_way_of_nesting_twenty_thousand_deep_is_refused_before_the_stack_runs_out() {
    let mut wrong = Vec::new();
    for Nesting { what, text } in nestings(DEEP) {
        let got = outcome(&text);
        if got != Err(ExprError::TooDeep { limit: Limits::MAX_FORMULA_DEPTH }) {
            wrong.push(format!("{DEEP} levels of {what}: {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_long_flat_formula_is_not_counted_as_deep() {
    let text = format!("{}1", "1+".repeat(FLAT_TERMS - 1));
    let got = outcome(&text);
    assert_eq!(got.map(f64::to_bits), Ok(100_001.0_f64.to_bits()));
}

/// A stored formula nested too deep keeps its file open: the reader takes it, its text kept, and every evaluation of
/// it names the refusal, as the released program opened the file and named the value.
#[test]
fn a_stored_formula_nested_too_deep_is_read_and_its_evaluation_names_the_refusal() {
    let mut wrong = Vec::new();
    for Nesting { what, text } in nestings(DEEP) {
        let stored: serde::de::value::StringDeserializer<ReadError> = text.clone().into_deserializer();
        match Formula::deserialize(stored) {
            Ok(formula) => {
                let named = formula.eval(&BTreeMap::new());
                if named != Err(ExprError::TooDeep { limit: Limits::MAX_FORMULA_DEPTH }) {
                    wrong.push(format!("{DEEP} levels of {what}: its evaluation named {named:?}"));
                }
                if formula.text() != text {
                    wrong.push(format!("{DEEP} levels of {what}: its text was not kept"));
                }
            }
            Err(error) => wrong.push(format!("{DEEP} levels of {what}: the reader refused it: {error}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
