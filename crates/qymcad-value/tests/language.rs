//! The formula language, specified by one table: formula text and the names in scope -> value or refusal.
//!
//! Values are compared by their canonical text ([`Formula::literal`], four decimals), the program's own rule for
//! "the same stored number".

use std::collections::{BTreeMap, BTreeSet};

use qymcad_phrase::{Arg, MessageKey, Said, Tone};
use qymcad_value::{ExprError, Formula, Ident, IdentError, Limits, Quantity};

/// A value in scope.
struct Named {
    name: &'static str,
    value: f64,
}

/// What a row expects.
enum Want {
    /// This value.
    Value(f64),
    /// This refusal.
    Refused(Refusal),
}

/// A refusal as a row writes it: the variant and the text it carries.
enum Refusal {
    UnknownChar { found: char },
    BadNumber { text: &'static str },
    UnknownFn { name: &'static str },
    UnknownName { name: &'static str },
    NeedsOneArg { func: &'static str },
    NeedsTwoArgs { func: &'static str },
    ExpectedParen,
    ExpectedParenAfterArgs,
    UnexpectedToken { text: &'static str },
    UnexpectedEnd,
    TrailingInput { text: &'static str },
    NotANumber,
    TooDeep { limit: usize },
    UnitOfOtherQuantity { text: &'static str },
    Comma,
}

/// One row: a formula, the values in scope, the outcome.
struct Row {
    text: &'static str,
    names: &'static [Named],
    want: Want,
}

const NONE: &[Named] = &[];
const W3: &[Named] = &[Named { name: "w", value: 3.0 }];
const CASES: &[Named] = &[Named { name: "H", value: 40.0 }, Named { name: "h", value: 20.0 }];
const BIG_E: &[Named] = &[Named { name: "E", value: 5.0 }];
const CYRILLIC: &[Named] = &[Named { name: "ширина", value: 50.0 }, Named { name: "шир", value: 4.0 }];
const INF: &[Named] = &[Named { name: "inf", value: 7.0 }];

/// A row of the table.
const fn row(text: &'static str, names: &'static [Named], want: Want) -> Row {
    Row { text, names, want }
}

const ROWS: &[Row] = &[
    // precedence and associativity
    row("2 + 3 * 4", NONE, Want::Value(14.0)),
    row("(2 + 3) * 4", NONE, Want::Value(20.0)),
    row("10 / 4", NONE, Want::Value(2.5)),
    row("10 - 4 - 3", NONE, Want::Value(3.0)),
    row("24 / 4 / 3", NONE, Want::Value(2.0)),
    row("2^3^2", NONE, Want::Value(512.0)),
    row("-w^2", W3, Want::Value(-9.0)),
    row("-2^2", NONE, Want::Value(-4.0)),
    row("(-2)^2", NONE, Want::Value(4.0)),
    row("2^-1", NONE, Want::Value(0.5)),
    row("2 * -3", NONE, Want::Value(-6.0)),
    row("+5", NONE, Want::Value(5.0)),
    row("--5", NONE, Want::Value(5.0)),
    // numbers
    row("12.5", NONE, Want::Value(12.5)),
    row(".5", NONE, Want::Value(0.5)),
    row("5.", NONE, Want::Value(5.0)),
    row("1e3", NONE, Want::Value(1000.0)),
    row("1e-3", NONE, Want::Value(0.001)),
    row("2.5E+2", NONE, Want::Value(250.0)),
    row("1e\u{2212}3", NONE, Want::Value(0.001)),
    // the Unicode minus is a minus
    row("5 \u{2212} 2", NONE, Want::Value(3.0)),
    row("\u{2212}w", W3, Want::Value(-3.0)),
    // functions, in any case; trigonometry in degrees
    row("sqrt(16)", NONE, Want::Value(4.0)),
    row("SQRT(16) + Max(1, 2)", NONE, Want::Value(6.0)),
    row("sin(90)", NONE, Want::Value(1.0)),
    row("cos(60)", NONE, Want::Value(0.5)),
    row("tan(45)", NONE, Want::Value(1.0)),
    row("asin(1)", NONE, Want::Value(90.0)),
    row("acos(0)", NONE, Want::Value(90.0)),
    row("atan(1)", NONE, Want::Value(45.0)),
    row("abs(-2)", NONE, Want::Value(2.0)),
    row("floor(2.7)", NONE, Want::Value(2.0)),
    row("ceil(2.1)", NONE, Want::Value(3.0)),
    row("round(2.5)", NONE, Want::Value(3.0)),
    row("ln(e)", NONE, Want::Value(1.0)),
    row("min(3, 7)", NONE, Want::Value(3.0)),
    row("max(1/0, 3) - max(1, 2)", NONE, Want::Refused(Refusal::NotANumber)),
    row("min(1/0, 3)", NONE, Want::Value(3.0)),
    // constants and names
    row("2 * pi", NONE, Want::Value(core::f64::consts::TAU)),
    row("PI", NONE, Want::Value(core::f64::consts::PI)),
    row("tau / 2", NONE, Want::Value(core::f64::consts::PI)),
    row("E", BIG_E, Want::Value(5.0)),
    row("e", BIG_E, Want::Value(core::f64::consts::E)),
    row("H - h", CASES, Want::Value(20.0)),
    row("ширина / 2 + шир", CYRILLIC, Want::Value(29.0)),
    row("inf", INF, Want::Value(7.0)),
    // refusals of the tokenizer
    row("2 # 3", NONE, Want::Refused(Refusal::UnknownChar { found: '#' })),
    row("w\u{b0}", W3, Want::Refused(Refusal::UnknownChar { found: '\u{b0}' })),
    row("1.2.3", NONE, Want::Refused(Refusal::BadNumber { text: "1.2.3" })),
    row(".", NONE, Want::Refused(Refusal::BadNumber { text: "." })),
    row("1e400", NONE, Want::Refused(Refusal::BadNumber { text: "1e400" })),
    // refusals of the parser
    row("foo(2)", NONE, Want::Refused(Refusal::UnknownFn { name: "foo" })),
    row("pi(2)", NONE, Want::Refused(Refusal::UnknownFn { name: "pi" })),
    row("sin(1, 2)", NONE, Want::Refused(Refusal::NeedsOneArg { func: "sin" })),
    row("Sin()", NONE, Want::Refused(Refusal::NeedsOneArg { func: "Sin" })),
    row("max(1)", NONE, Want::Refused(Refusal::NeedsTwoArgs { func: "max" })),
    row("max(1, 2, 3)", NONE, Want::Refused(Refusal::NeedsTwoArgs { func: "max" })),
    row("(2", NONE, Want::Refused(Refusal::ExpectedParen)),
    row("max(1, 2", NONE, Want::Refused(Refusal::ExpectedParenAfterArgs)),
    row("*3", NONE, Want::Refused(Refusal::UnexpectedToken { text: "*" })),
    row(")", NONE, Want::Refused(Refusal::UnexpectedToken { text: ")" })),
    row("2 +", NONE, Want::Refused(Refusal::UnexpectedEnd)),
    row("", NONE, Want::Refused(Refusal::UnexpectedEnd)),
    row("   ", NONE, Want::Refused(Refusal::UnexpectedEnd)),
    row("2 3", NONE, Want::Refused(Refusal::TrailingInput { text: "3" })),
    row("2w", W3, Want::Refused(Refusal::TrailingInput { text: "w" })),
    row("(1))", NONE, Want::Refused(Refusal::TrailingInput { text: ")" })),
    row("1,5", NONE, Want::Value(1.5)),
    row("40,5mm * 2", NONE, Want::Value(81.0)),
    row("1 + ,5", NONE, Want::Refused(Refusal::Comma)),
    row("(1,5)", NONE, Want::Value(1.5)),
    row("max((1,5), 1)", NONE, Want::Value(1.5)),
    row("max(1,5)", NONE, Want::Value(5.0)),
    row("1.5,5", NONE, Want::Refused(Refusal::Comma)),
    // refusals of evaluation
    row("w + 1", NONE, Want::Refused(Refusal::UnknownName { name: "w" })),
    row("W * 2", W3, Want::Refused(Refusal::UnknownName { name: "W" })),
    row("inf", NONE, Want::Refused(Refusal::UnknownName { name: "inf" })),
    row("nan", NONE, Want::Refused(Refusal::UnknownName { name: "nan" })),
    row("NaN", NONE, Want::Refused(Refusal::UnknownName { name: "NaN" })),
    row("infinity", NONE, Want::Refused(Refusal::UnknownName { name: "infinity" })),
    row("1/0", NONE, Want::Refused(Refusal::NotANumber)),
    row("sqrt(-1)", NONE, Want::Refused(Refusal::NotANumber)),
    row("1e308 * 10", NONE, Want::Refused(Refusal::NotANumber)),
];

/// A row of the units table: a formula typed for a value of a quantity, and its outcome.
struct UnitRow {
    quantity: Quantity,
    text: &'static str,
    want: Want,
}

/// A unit is read only where its place takes what it measures ([`Formula::units_fit`]).
const UNIT_ROWS: &[UnitRow] = &[
    UnitRow { quantity: Quantity::Length, text: "1in", want: Want::Value(25.4) },
    UnitRow { quantity: Quantity::Length, text: "2 * 1in + 1mm", want: Want::Value(51.8) },
    UnitRow { quantity: Quantity::Length, text: "10 * sin(30deg)", want: Want::Value(5.0) },
    UnitRow { quantity: Quantity::Length, text: "abs(-1cm)", want: Want::Value(10.0) },
    UnitRow { quantity: Quantity::Angle, text: "30\u{b0} + 1deg", want: Want::Value(31.0) },
    UnitRow { quantity: Quantity::Angle, text: "atan(1)", want: Want::Value(45.0) },
    UnitRow { quantity: Quantity::Count, text: "4", want: Want::Value(4.0) },
    UnitRow {
        quantity: Quantity::Length,
        text: "30deg",
        want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "deg" }),
    },
    UnitRow {
        quantity: Quantity::Angle,
        text: "1in",
        want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "in" }),
    },
    UnitRow {
        quantity: Quantity::Angle,
        text: "10 + 2\u{b0} + 1 mm",
        want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "mm" }),
    },
    UnitRow { quantity: Quantity::Count, text: "2m", want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "m" }) },
    UnitRow {
        quantity: Quantity::Length,
        text: "sin(1mm)",
        want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "mm" }),
    },
    UnitRow {
        quantity: Quantity::Angle,
        text: "atan(1cm)",
        want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "cm" }),
    },
    UnitRow {
        quantity: Quantity::Length,
        text: "2^1in",
        want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "in" }),
    },
    UnitRow {
        quantity: Quantity::Scale,
        text: "1\u{b0}",
        want: Want::Refused(Refusal::UnitOfOtherQuantity { text: "\u{b0}" }),
    },
];

/// The outcome of a formula typed for a value of `quantity`: parsed, its units judged, then evaluated.
fn unit_outcome(row: &UnitRow) -> Result<f64, ExprError> {
    let formula = Formula::parse(row.text)?;
    formula.units_fit(row.quantity)?;
    formula.eval(&BTreeMap::new())
}

/// The scope a row names.
fn scope_of(names: &[Named]) -> Result<BTreeMap<Ident, f64>, IdentError> {
    let mut scope = BTreeMap::new();
    for named in names {
        scope.insert(Ident::new(named.name)?, named.value);
    }
    Ok(scope)
}

/// The outcome of a formula: parsed, then evaluated.
fn outcome(text: &str, scope: &BTreeMap<Ident, f64>) -> Result<f64, ExprError> {
    Formula::parse(text)?.eval(scope)
}

/// The canonical text of a number.
fn canonical(value: f64) -> Option<String> {
    Formula::literal(value).map(|formula| formula.text().to_owned())
}

/// Whether `got` is the refusal a row writes.
fn is(want: &Refusal, got: &ExprError) -> bool {
    match got {
        ExprError::UnknownChar { found } => matches!(want, Refusal::UnknownChar { found: f } if f == found),
        ExprError::BadNumber { text } => matches!(want, Refusal::BadNumber { text: t } if *t == text.as_str()),
        ExprError::UnknownFn { name } => matches!(want, Refusal::UnknownFn { name: n } if *n == name.as_str()),
        ExprError::UnknownName { name } => matches!(want, Refusal::UnknownName { name: n } if *n == name.as_str()),
        ExprError::NeedsOneArg { func } => matches!(want, Refusal::NeedsOneArg { func: f } if *f == func.as_str()),
        ExprError::NeedsTwoArgs { func } => matches!(want, Refusal::NeedsTwoArgs { func: f } if *f == func.as_str()),
        ExprError::ExpectedParen => matches!(want, Refusal::ExpectedParen),
        ExprError::ExpectedParenAfterArgs => matches!(want, Refusal::ExpectedParenAfterArgs),
        ExprError::UnexpectedToken { text } => {
            matches!(want, Refusal::UnexpectedToken { text: t } if *t == text.as_str())
        }
        ExprError::UnexpectedEnd => matches!(want, Refusal::UnexpectedEnd),
        ExprError::TrailingInput { text } => matches!(want, Refusal::TrailingInput { text: t } if *t == text.as_str()),
        ExprError::NotANumber => matches!(want, Refusal::NotANumber),
        ExprError::TooDeep { limit } => matches!(want, Refusal::TooDeep { limit: l } if l == limit),
        ExprError::UnitOfOtherQuantity { text } => {
            matches!(want, Refusal::UnitOfOtherQuantity { text: t } if *t == text.as_str())
        }
        ExprError::Comma => matches!(want, Refusal::Comma),
    }
}

/// The name of a variant; the match lists every variant, so a new one does not compile until a row reaches it.
fn variant(error: &ExprError) -> &'static str {
    match error {
        ExprError::UnknownChar { .. } => "UnknownChar",
        ExprError::BadNumber { .. } => "BadNumber",
        ExprError::UnknownFn { .. } => "UnknownFn",
        ExprError::UnknownName { .. } => "UnknownName",
        ExprError::NeedsOneArg { .. } => "NeedsOneArg",
        ExprError::NeedsTwoArgs { .. } => "NeedsTwoArgs",
        ExprError::ExpectedParen => "ExpectedParen",
        ExprError::ExpectedParenAfterArgs => "ExpectedParenAfterArgs",
        ExprError::UnexpectedToken { .. } => "UnexpectedToken",
        ExprError::UnexpectedEnd => "UnexpectedEnd",
        ExprError::TrailingInput { .. } => "TrailingInput",
        ExprError::NotANumber => "NotANumber",
        ExprError::TooDeep { .. } => "TooDeep",
        ExprError::UnitOfOtherQuantity { .. } => "UnitOfOtherQuantity",
        ExprError::Comma => "Comma",
    }
}

const ALL_VARIANTS: [&str; 15] = [
    "UnknownChar",
    "BadNumber",
    "UnknownFn",
    "UnknownName",
    "NeedsOneArg",
    "NeedsTwoArgs",
    "ExpectedParen",
    "ExpectedParenAfterArgs",
    "UnexpectedToken",
    "UnexpectedEnd",
    "TrailingInput",
    "NotANumber",
    "TooDeep",
    "UnitOfOtherQuantity",
    "Comma",
];

/// A formula nested `levels` deep in one way.
struct Deep {
    text: String,
    want: Want,
}

/// Formulas at the nesting limit and one past it, for every way of nesting.
fn deep_rows() -> Vec<Deep> {
    let limit = Limits::MAX_FORMULA_DEPTH;
    let parens = |levels: usize| format!("{}1{}", "(".repeat(levels), ")".repeat(levels));
    let signs = |levels: usize| format!("{}1", "-".repeat(levels));
    let calls = |levels: usize| format!("{}1{}", "abs(".repeat(levels), ")".repeat(levels));
    let powers = |levels: usize| format!("1{}", "^1".repeat(levels));
    vec![
        Deep { text: parens(limit), want: Want::Value(1.0) },
        Deep { text: parens(limit + 1), want: Want::Refused(Refusal::TooDeep { limit }) },
        Deep { text: signs(limit), want: Want::Value(1.0) },
        Deep { text: signs(limit + 1), want: Want::Refused(Refusal::TooDeep { limit }) },
        Deep { text: calls(limit), want: Want::Value(1.0) },
        Deep { text: calls(limit + 1), want: Want::Refused(Refusal::TooDeep { limit }) },
        Deep { text: powers(limit), want: Want::Value(1.0) },
        Deep { text: powers(limit + 1), want: Want::Refused(Refusal::TooDeep { limit }) },
        // a long sum is flat: it adds no depth
        Deep { text: vec!["1"; 10_000].join("+"), want: Want::Value(10_000.0) },
    ]
}

/// Whether an outcome is what a row wants; the reason when it is not.
fn verdict(text: &str, want: &Want, got: &Result<f64, ExprError>) -> Option<String> {
    let ok = match want {
        Want::Value(value) => got.as_ref().is_ok_and(|found| canonical(*value) == canonical(*found)),
        Want::Refused(refusal) => got.as_ref().is_err_and(|error| is(refusal, error)),
    };
    (!ok).then(|| format!("{text:?} -> {got:?}"))
}

#[test]
fn every_row_of_the_language_table_gives_its_outcome() {
    let mut wrong = Vec::new();
    for row in ROWS {
        let scope = scope_of(row.names).unwrap();
        wrong.extend(verdict(row.text, &row.want, &outcome(row.text, &scope)));
    }
    for row in deep_rows() {
        let shown: String = row.text.chars().take(16).collect();
        wrong.extend(verdict(&shown, &row.want, &outcome(&row.text, &BTreeMap::new())));
    }
    for row in UNIT_ROWS {
        wrong.extend(verdict(&format!("{} as {:?}", row.text, row.quantity), &row.want, &unit_outcome(row)));
    }
    assert!(wrong.is_empty(), "rows with another outcome:\n{}", wrong.join("\n"));
}

#[test]
fn every_expr_error_variant_is_reachable() {
    let mut reached = BTreeSet::new();
    for row in ROWS {
        let scope = scope_of(row.names).unwrap();
        if let Err(error) = outcome(row.text, &scope) {
            reached.insert(variant(&error));
        }
    }
    for row in deep_rows() {
        if let Err(error) = outcome(&row.text, &BTreeMap::new()) {
            reached.insert(variant(&error));
        }
    }
    for row in UNIT_ROWS {
        if let Err(error) = unit_outcome(row) {
            reached.insert(variant(&error));
        }
    }
    let all: BTreeSet<&str> = ALL_VARIANTS.into_iter().collect();
    assert_eq!(reached, all);
}

#[test]
fn every_expr_error_is_said_as_a_refusal_with_its_own_key() {
    let mut errors: Vec<ExprError> = Vec::new();
    for row in ROWS {
        let scope = scope_of(row.names).unwrap();
        errors.extend(outcome(row.text, &scope).err());
    }
    for row in deep_rows() {
        errors.extend(outcome(&row.text, &BTreeMap::new()).err());
    }
    for row in UNIT_ROWS {
        errors.extend(unit_outcome(row).err());
    }
    let mut key_of_variant = BTreeMap::new();
    for error in &errors {
        assert_eq!(error.tone(), Tone::Refusal, "{error:?}");
        assert_eq!(error.phrase().key, MessageKey::Builtin(error.key()), "{error:?}");
        assert!(error.key().as_str().starts_with("error-expr-"), "{error:?}");
        key_of_variant.insert(variant(error), error.key().as_str());
    }
    let keys: BTreeSet<&str> = key_of_variant.values().copied().collect();
    assert_eq!(keys.len(), ALL_VARIANTS.len(), "two variants share a key: {key_of_variant:?}");
}

#[test]
fn a_refusal_shows_the_text_as_typed() {
    let error = outcome("2 \u{2212} \u{2212}*", &BTreeMap::new()).unwrap_err();
    assert_eq!(error, ExprError::UnexpectedToken { text: "*".to_owned() });
    let said = error.phrase();
    assert_eq!(said.args.len(), 1);
    assert_eq!(said.args[0].value, Arg::Text("*".to_owned()));
}

/// A plain-number row: the text and the number it is, none for a formula.
struct Literal {
    text: &'static str,
    number: Option<f64>,
}

const LITERALS: &[Literal] = &[
    Literal { text: "5", number: Some(5.0) },
    Literal { text: " 12.5 ", number: Some(12.5) },
    Literal { text: "-3", number: Some(-3.0) },
    Literal { text: "\u{2212}3", number: Some(-3.0) },
    Literal { text: "+3", number: Some(3.0) },
    Literal { text: "1e3", number: Some(1000.0) },
    Literal { text: "(5)", number: Some(5.0) },
    Literal { text: "--3", number: None },
    Literal { text: "2+3", number: None },
    Literal { text: "w", number: None },
    Literal { text: "pi", number: None },
    Literal { text: "inf", number: None },
    Literal { text: "abs(3)", number: None },
];

#[test]
fn as_literal_answers_whether_the_text_is_a_plain_number() {
    for row in LITERALS {
        let formula = Formula::parse(row.text).unwrap();
        let got = formula.as_literal().and_then(canonical);
        assert_eq!(got, row.number.and_then(canonical), "{:?}", row.text);
    }
}

/// A number and the canonical text the program writes for it.
struct Canonical {
    number: f64,
    text: Option<&'static str>,
}

const CANONICAL: &[Canonical] = &[
    Canonical { number: 12.750_000_000_000_002, text: Some("12.75") },
    Canonical { number: 100.0, text: Some("100") },
    Canonical { number: -2.5, text: Some("-2.5") },
    Canonical { number: 1.0 / 3.0, text: Some("0.3333") },
    Canonical { number: 0.000_05, text: Some("0.0001") },
    Canonical { number: -0.000_01, text: Some("0") },
    Canonical { number: -0.0, text: Some("0") },
    Canonical { number: 1e20, text: Some("100000000000000000000") },
    Canonical { number: f64::NAN, text: None },
    Canonical { number: f64::INFINITY, text: None },
    Canonical { number: f64::NEG_INFINITY, text: None },
];

#[test]
fn literal_writes_the_canonical_text_and_reads_back_as_that_number() {
    for row in CANONICAL {
        let formula = Formula::literal(row.number);
        assert_eq!(formula.as_ref().map(Formula::text), row.text, "{}", row.number);
        if let Some(formula) = formula {
            let again = Formula::parse(formula.text()).unwrap();
            assert_eq!(again, formula, "{}", row.number);
            assert!(formula.as_literal().is_some(), "{}", row.number);
        }
    }
}

/// A formula typed and the text it is turned to.
struct Turned {
    typed: &'static str,
    wanted: &'static str,
}

/// A formula turned to the other side keeps the names it reads and comes to the number negated: `w` -> `-(w)`,
/// `2 + 3` -> `-(2 + 3)`, `-w` -> `-(-w)`.
#[test]
fn a_formula_negated_is_its_own_term_with_its_names() {
    let scope = scope_of(&[Named { name: "w", value: 4.0 }]).expect("a scope");
    let mut faults = Vec::new();
    let rows = [
        Turned { typed: "w", wanted: "-(w)" },
        Turned { typed: "2 + 3", wanted: "-(2 + 3)" },
        Turned { typed: "-w", wanted: "-(-w)" },
        // a decimal comma reads the same once the program wraps the formula in a parenthesis
        Turned { typed: "40,5 + w", wanted: "-(40,5 + w)" },
    ];
    for Turned { typed, wanted } in rows {
        let formula = Formula::parse(typed).expect("the formula reads");
        let Some(turned) = formula.negated() else {
            faults.push(format!("{typed}: not negated"));
            continue;
        };
        let (was, now) = (formula.eval(&scope), turned.eval(&scope));
        let same = matches!((was, now), (Ok(a), Ok(b)) if (a + b).abs() < 1e-12);
        if turned.text() != wanted || !same {
            faults.push(format!("{typed}: {} reading {:?}", turned.text(), turned.eval(&scope)));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A formula moved by a number keeps its names and comes to its number plus the move, a decimal comma in it too: the
/// wrapped text `(40,5 + w) + 5` reads 49.5 with `w` = 4.
#[test]
fn a_formula_moved_by_a_number_reads_as_typed_with_a_decimal_comma() {
    let scope = scope_of(&[Named { name: "w", value: 4.0 }]).expect("a scope");
    let formula = Formula::parse("40,5 + w").expect("the formula reads");
    let moved = formula.plus_literal(5.0).expect("the formula moves");
    assert_eq!(moved.text(), "(40,5 + w) + 5");
    assert_eq!(moved.eval(&scope), Ok(49.5));
}

/// The rows the released probes of arithmetic, functions, constants and parameters held that the table above lacks.
mod arithmetic_and_parameters {
    use super::{NONE, Named, Refusal, Row, Want, outcome, row, scope_of, verdict};

    /// A width and a height, as the released probe of parameters named them.
    const W50_H20: &[Named] = &[Named { name: "w", value: 50.0 }, Named { name: "h", value: 20.0 }];

    const ROWS: &[Row] = &[
        // a unary minus binds before the sum: -5 + 2 is -3, not -7
        row("-5 + 2", NONE, Want::Value(-3.0)),
        row("max(3, 7)", NONE, Want::Value(7.0)),
        // a constant read in any case when no value holds that spelling
        row("2 * PI", NONE, Want::Value(core::f64::consts::TAU)),
        row("w / 2", W50_H20, Want::Value(25.0)),
        row("w + h", W50_H20, Want::Value(70.0)),
        // `W` is not the parameter `w`
        row("W*2", W50_H20, Want::Refused(Refusal::UnknownName { name: "W" })),
        row("(2", NONE, Want::Refused(Refusal::ExpectedParen)),
        // a division by zero is no number: the field is refused, never filled with infinity
        row("1/0", W50_H20, Want::Refused(Refusal::NotANumber)),
        row("w / (h - 20)", W50_H20, Want::Refused(Refusal::NotANumber)),
    ];

    #[test]
    fn the_released_rows_of_arithmetic_and_parameters_give_their_outcome() {
        let mut wrong = Vec::new();
        for row in ROWS {
            let scope = scope_of(row.names).expect("the names of a row are names");
            wrong.extend(verdict(row.text, &row.want, &outcome(row.text, &scope)));
        }
        assert!(wrong.is_empty(), "rows with another outcome:\n{}", wrong.join("\n"));
    }
}
