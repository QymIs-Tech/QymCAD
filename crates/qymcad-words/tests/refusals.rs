//! Every refusal a module below the words says has words in every language of the embedded catalogue: no key on
//! screen, no substitution left as `{ $name }`, the fragment the person typed shown as typed, numbers with a dot,
//! English without a Cyrillic letter, Russian with words of its own.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use qymcad_phrase::{Arg, LanguageChoice, LanguageCode, Phrase, Said, key};
use qymcad_value::{CODE_LIMIT, CodeError, ExprError, Formula, Ident, IdentError, LimitError, Range};
use qymcad_words::{Catalogue, KeyStyle, SystemLocale, Words};

/// One refusal and the fragments its words must show in every language.
struct Case {
    /// What the row is, for the report.
    why: &'static str,
    /// The phrase the refusal says.
    phrase: Phrase,
    /// The text the person typed or the numbers the refusal carries, each standing in the words as given.
    shows: Vec<&'static str>,
}

/// The case of a refusal.
fn case(why: &'static str, said: &dyn Said, shows: &[&'static str]) -> Case {
    Case { why, phrase: said.phrase(), shows: shows.to_vec() }
}

/// A name of a formula.
fn ident(text: &str) -> Ident {
    Ident::new(text).expect("a name")
}

/// A range of a field.
fn range(span: std::ops::RangeInclusive<f64>) -> Range {
    Range::new(span).expect("a range")
}

/// A refusal of a formula and the fragment typed beside it.
struct ExprRow {
    why: &'static str,
    error: ExprError,
    shows: &'static [&'static str],
}

/// One refusal of every kind of `ExprError`.
fn every_expression_error() -> Vec<ExprRow> {
    let row = |why: &'static str, error: ExprError, shows: &'static [&'static str]| ExprRow { why, error, shows };
    vec![
        row("unknown character", ExprError::UnknownChar { found: '\u{A7}' }, &["\u{A7}"]),
        row("bad number", ExprError::BadNumber { text: "1.2.3".into() }, &["1.2.3"]),
        row("unknown function", ExprError::UnknownFn { name: "foo".into() }, &["foo"]),
        row("unknown name", ExprError::UnknownName { name: ident("w") }, &["w"]),
        row("one argument", ExprError::NeedsOneArg { func: "sin".into() }, &["sin"]),
        row("two arguments", ExprError::NeedsTwoArgs { func: "pow".into() }, &["pow"]),
        row("paren not closed", ExprError::ExpectedParen, &[]),
        row("call not closed", ExprError::ExpectedParenAfterArgs, &[]),
        row("unexpected token", ExprError::UnexpectedToken { text: "/".into() }, &["/"]),
        row("unexpected end", ExprError::UnexpectedEnd, &[]),
        row("trailing input", ExprError::TrailingInput { text: ")".into() }, &[")"]),
        row("not a number", ExprError::NotANumber, &[]),
        row("too deep", ExprError::TooDeep { limit: 256 }, &["256"]),
        row("unit of another quantity", ExprError::UnitOfOtherQuantity { text: "deg".into() }, &["deg"]),
        row("decimal comma", ExprError::Comma, &[]),
    ]
}

/// The cases of [`every_expression_error`].
fn every_expression_refusal() -> Vec<Case> {
    every_expression_error().iter().map(|row| case(row.why, &row.error, row.shows)).collect()
}

/// The place of a kind in [`every_expression_error`]: the match has no catch-all arm, so a new kind of refusal
/// does not compile until it is listed here and given a row.
fn kind_of(error: &ExprError) -> usize {
    match error {
        ExprError::UnknownChar { .. } => 0,
        ExprError::BadNumber { .. } => 1,
        ExprError::UnknownFn { .. } => 2,
        ExprError::UnknownName { .. } => 3,
        ExprError::NeedsOneArg { .. } => 4,
        ExprError::NeedsTwoArgs { .. } => 5,
        ExprError::ExpectedParen => 6,
        ExprError::ExpectedParenAfterArgs => 7,
        ExprError::UnexpectedToken { .. } => 8,
        ExprError::UnexpectedEnd => 9,
        ExprError::TrailingInput { .. } => 10,
        ExprError::NotANumber => 11,
        ExprError::TooDeep { .. } => 12,
        ExprError::UnitOfOtherQuantity { .. } => 13,
        ExprError::Comma => 14,
    }
}

/// The number of kinds [`kind_of`] lists.
const EXPRESSION_KINDS: usize = 15;

/// Every other refusal of `qymcad-value`, and the released note about references found by place.
fn every_other_refusal() -> Vec<Case> {
    vec![
        case("empty name", &IdentError::Empty, &[]),
        case("name starts badly", &IdentError::BadStart { found: '2' }, &["2"]),
        case("name holds a dot", &IdentError::BadChar { found: '.' }, &["."]),
        case("name of a constant", &IdentError::Constant { name: "pi" }, &["pi"]),
        case("empty code", &CodeError::Empty, &[]),
        case("code starts badly", &CodeError::BadStart { found: '-' }, &["-"]),
        case("code holds a capital", &CodeError::BadChar { found: 'A' }, &["A"]),
        case("code too long", &CodeError::TooLong { limit: CODE_LIMIT }, &["64"]),
        case("code reserved", &CodeError::Reserved { code: "general".into() }, &["general"]),
        // the released probe wrote 12.5 and 20.25 into an auger refusal; a range of a field carries the same numbers
        case("below a range", &LimitError::Below(range(12.5..=20.25)), &["12.5", "20.25"]),
        case("above a range", &LimitError::Above(range(12.5..=20.25)), &["12.5", "20.25"]),
        case("below an open range", &LimitError::Below(range(1.5..=f64::INFINITY)), &["1.5"]),
        case("above an open range", &LimitError::Above(range(f64::NEG_INFINITY..=99.5)), &["99.5"]),
        case("zero", &LimitError::Zero, &[]),
        case("a fraction", &LimitError::NotWhole, &[]),
        case("not finite", &LimitError::NotFinite, &[]),
        Case {
            why: "references found by place",
            phrase: Phrase::new(key!("io-rebound-by-place")).with("n", Arg::Count(3)),
            shows: vec!["3"],
        },
    ]
}

/// The words of the embedded catalogue in `code`.
fn words_in(catalogue: &Arc<Catalogue>, code: &LanguageCode) -> Words {
    let choice = LanguageChoice::Chosen(code.clone());
    Words::new(Arc::clone(catalogue), &choice, &SystemLocale::stand_in("en"), KeyStyle::Plain)
}

/// True for a release run, where every language must hold its own words.
fn release() -> bool {
    std::env::var("QYMCAD_TIER").as_deref() == Ok("release")
}

/// A Cyrillic letter.
fn cyrillic(c: char) -> bool {
    ('\u{400}'..='\u{4FF}').contains(&c)
}

/// The faults of the words of `case` in the language of `words`.
fn faults_of(words: &Words, case: &Case) -> Vec<String> {
    let place = format!("{} ({}): {}", words.language().as_str(), case.phrase.key.text(), case.why);
    let said = words.say(&case.phrase);
    let mut faults = Vec::new();
    if said == case.phrase.key.text() || said.trim().is_empty() {
        faults.push(format!("{place}: no words, the screen shows {said:?}"));
    }
    if said.contains("{$") || said.contains("{ $") {
        faults.push(format!("{place}: a substitution left unfilled in {said:?}"));
    }
    if said.contains('\u{2068}') || said.contains('\u{2069}') {
        faults.push(format!("{place}: an isolate mark in {said:?}"));
    }
    if said.contains("None") || said.contains("Some(") {
        faults.push(format!("{place}: a debug name in {said:?}"));
    }
    for fragment in case.shows.iter().filter(|fragment| !said.contains(**fragment)) {
        faults.push(format!("{place}: {fragment:?} is not shown as given in {said:?}"));
    }
    if words.language() == &LanguageCode::english() && said.chars().any(cyrillic) {
        faults.push(format!("{place}: a Cyrillic letter in English: {said:?}"));
    }
    if release() && words.say_in(words.language(), &case.phrase).is_none() {
        faults.push(format!("{place}: the language has no words of its own; its reader sees English"));
    }
    faults
}

#[test]
fn the_rows_list_every_kind_of_expression_refusal_once() {
    let errors: Vec<ExprError> = every_expression_error().into_iter().map(|row| row.error).collect();
    let kinds: BTreeSet<usize> = errors.iter().map(kind_of).collect();
    assert_eq!(kinds, (0..EXPRESSION_KINDS).collect(), "a kind of refusal has no row");
    assert_eq!(errors.len(), EXPRESSION_KINDS, "a kind of refusal has two rows");
}

#[test]
fn every_refusal_of_the_values_says_words_in_every_language() {
    let catalogue = Arc::new(Catalogue::embedded());
    let cases: Vec<Case> = every_expression_refusal().into_iter().chain(every_other_refusal()).collect();
    let mut faults: Vec<String> = Vec::new();
    for entry in catalogue.languages() {
        let words = words_in(&catalogue, &entry.code);
        for case in &cases {
            faults.extend(faults_of(&words, case));
        }
    }
    assert!(faults.is_empty(), "{} refusals would show no words:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn a_refusal_in_russian_is_said_in_words_of_its_own() {
    let catalogue = Arc::new(Catalogue::embedded());
    let english = words_in(&catalogue, &LanguageCode::english());
    let russian = words_in(&catalogue, &LanguageCode::parse("ru").expect("ru"));
    let mut same: Vec<String> = Vec::new();
    for case in every_expression_refusal().iter().chain(every_other_refusal().iter()) {
        let en = english.say(&case.phrase);
        if russian.say(&case.phrase) == en {
            same.push(format!("{} ({}): {en:?}", case.why, case.phrase.key.text()));
        }
    }
    assert!(same.is_empty(), "{} refusals read the same in Russian and English:\n{}", same.len(), same.join("\n"));
}

/// A typed formula and the refusal it meets.
struct Typed {
    text: &'static str,
    want: ExprError,
    shows: &'static str,
}

/// The refusal a formula meets when parsed, or when its value is asked with no names in scope.
fn refusal_of(text: &str) -> Option<ExprError> {
    match Formula::parse(text) {
        Err(error) => Some(error),
        Ok(formula) => formula.eval(&BTreeMap::<Ident, f64>::new()).err(),
    }
}

#[test]
fn a_typed_formula_is_refused_for_its_own_reason_and_the_words_show_what_was_typed() {
    let rows = [
        Typed { text: "60 +", want: ExprError::UnexpectedEnd, shows: "" },
        Typed { text: "2 *", want: ExprError::UnexpectedEnd, shows: "" },
        Typed { text: "3 -", want: ExprError::UnexpectedEnd, shows: "" },
        Typed { text: "w/", want: ExprError::UnexpectedEnd, shows: "" },
        Typed { text: "w/2", want: ExprError::UnknownName { name: ident("w") }, shows: "w" },
        Typed { text: "wat(2)", want: ExprError::UnknownFn { name: "wat".into() }, shows: "wat" },
        Typed { text: "60 )", want: ExprError::TrailingInput { text: ")".into() }, shows: ")" },
    ];
    let catalogue = Arc::new(Catalogue::embedded());
    let mut faults: Vec<String> = Vec::new();
    for row in &rows {
        let got = refusal_of(row.text);
        if got.as_ref() != Some(&row.want) {
            faults.push(format!("{:?}: refused as {got:?}, the released program said {:?}", row.text, row.want));
            continue;
        }
        let shows = if row.shows.is_empty() { Vec::new() } else { vec![row.shows] };
        let case = Case { why: row.text, phrase: row.want.phrase(), shows };
        for entry in catalogue.languages() {
            let words = words_in(&catalogue, &entry.code);
            faults.extend(faults_of(&words, &case));
            let said = words.say(&case.phrase);
            for debug in ["RParen", "UnexpectedToken", "UnknownFn"].iter().filter(|debug| said.contains(**debug)) {
                faults.push(format!("{}: {:?} says the variant {debug} in {said:?}", entry.code.as_str(), row.text));
            }
        }
    }
    assert!(faults.is_empty(), "{} formulas are refused wrong:\n{}", faults.len(), faults.join("\n"));
}
