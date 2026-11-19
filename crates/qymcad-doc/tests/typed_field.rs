//! Every number field takes an expression, and a refused text gives no number: the texts the released contract typed
//! into every field of every tool, and the texts the released sketch size boxes were checked with, judged the whole
//! way from the text to the number the field takes: the input the text stands for, then [`ValueInput::judged`].
//!
//! The fields are three of the released kinds: a length (0.1 .. 1e5 mm, zero refused), a count (3 .. 64, whole, as
//! the sides of a prism) and an angle (-60 .. 60 deg, zero taken, as a draft). The two habits of a person - a comma for
//! the point and a unit after the number - give the right number or a refusal, never another number: a decimal comma
//! is read as the point, as the released box of a sketch dimension read it.
//!
//! The words under the field, the field keeping its text and the document left untouched are the tool frame's and the
//! window's.

use std::collections::BTreeMap;

use qymcad_doc::{ValueInput, ValueRefusal};
use qymcad_value::{ExprError, Formula, Ident, LimitError, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// A name in scope and its value.
struct Named {
    name: &'static str,
    value: f64,
}

/// The scope the names of a field make.
fn scope_of(names: &[Named]) -> BTreeMap<Ident, f64> {
    names.iter().map(|named| (Ident::new(named.name).expect("a name"), named.value)).collect()
}

/// The number `text` gives a field of `spec` over `scope`, or why it gives none.
fn typed_value(text: &str, spec: &ValueSpec, scope: &BTreeMap<Ident, f64>) -> Result<f64, ValueRefusal> {
    ValueInput::of_text(text).map_err(ValueRefusal::Expr).and_then(|input| input.judged(spec, scope))
}

/// What a row wants of a typed text.
enum Want {
    /// The field takes this number.
    Taken(f64),
    /// The field refuses the text for this reason.
    Refused(ValueRefusal),
    /// The field takes this number or refuses the text; any other number is a fault.
    RightOrRefused(f64),
}

/// A text typed into a field, and what the field does with it.
struct Case {
    text: String,
    want: Want,
}

/// A field of one kind, the cases typed into it and the names in scope.
struct Field {
    what: &'static str,
    spec: ValueSpec,
    names: &'static [Named],
    cases: Vec<Case>,
}

/// The text the program writes for `number`, as a person types it.
fn text_of(number: f64) -> String {
    Formula::literal(number).map(|formula| formula.text().to_owned()).expect("a finite number")
}

/// A case of a text given as it is typed.
fn typed(text: &str, want: Want) -> Case {
    Case { text: text.to_owned(), want }
}

/// A case of a number given as the program writes it.
fn number(value: f64, want: Want) -> Case {
    Case { text: text_of(value), want }
}

/// The refusal of a name no scope holds.
fn unknown(name: &str) -> Want {
    Want::Refused(ValueRefusal::Expr(ExprError::UnknownName { name: Ident::new(name).expect("a name") }))
}

/// The refusal of a formula.
fn expr(error: ExprError) -> Want {
    Want::Refused(ValueRefusal::Expr(error))
}

/// The refusal of a number.
fn limit(error: LimitError) -> Want {
    Want::Refused(ValueRefusal::Limit(error))
}

/// The texts every field refuses whatever it takes: blank, a word, a broken number, the words of a float that is
/// no number, a name no scope holds, a division by zero.
fn refused_by_every_field() -> Vec<Case> {
    vec![
        typed("", expr(ExprError::UnexpectedEnd)),
        typed("abc", unknown("abc")),
        typed("1..2", expr(ExprError::BadNumber { text: "1..2".to_owned() })),
        typed("NaN", unknown("NaN")),
        typed("inf", unknown("inf")),
        typed("nosuchname", unknown("nosuchname")),
        typed("1/0", expr(ExprError::NotANumber)),
    ]
}

const PA_10: &[Named] = &[Named { name: "pa", value: 10.0 }];
const PA_6: &[Named] = &[Named { name: "pa", value: 6.0 }];
const PA_5: &[Named] = &[Named { name: "pa", value: 5.0 }];
const BOX: &[Named] = &[Named { name: "korpus", value: 60.0 }, Named { name: "stenka", value: 2.5 }];

/// A spec of `quantity` over `ends`.
fn spec(quantity: Quantity, ends: std::ops::RangeInclusive<f64>, number: NumberKind, zero: ZeroRule) -> ValueSpec {
    ValueSpec { quantity, range: Range::new(ends).expect("ordered ends"), number, zero }
}

/// A length field: typical 10, 0.1 .. 1e5, zero refused, no negative.
fn length() -> Field {
    let spec = spec(Quantity::Length, 0.1..=1e5, NumberKind::Real, ZeroRule::Refused);
    let mut cases = vec![
        number(10.0, Want::Taken(10.0)),
        number(0.1, Want::Taken(0.1)),
        number(1e5, Want::Taken(1e5)),
        number(10.5, Want::Taken(10.5)),
        typed("10*2/2", Want::Taken(10.0)),
        typed("pa", Want::Taken(10.0)),
        number(1e5 * 10.0 + 1.0, limit(LimitError::Above(spec.range))),
        typed("0", limit(LimitError::Zero)),
        number(-10.0, limit(LimitError::Below(spec.range))),
        // the habits: a comma for the point, a unit after the number, the unit typed on a Cyrillic keyboard
        typed("10,5", Want::Taken(10.5)),
        typed("10.5mm", Want::Taken(10.5)),
        typed("10.5 \u{43c}\u{43c}", Want::RightOrRefused(10.5)),
    ];
    cases.extend(refused_by_every_field());
    Field { what: "length", spec, names: PA_10, cases }
}

/// A count field: typical 6, 3 .. 64, whole.
fn count() -> Field {
    let spec = spec(Quantity::Count, 3.0..=64.0, NumberKind::Whole, ZeroRule::Takes);
    let mut cases = vec![
        number(6.0, Want::Taken(6.0)),
        number(3.0, Want::Taken(3.0)),
        number(64.0, Want::Taken(64.0)),
        typed("6*2/2", Want::Taken(6.0)),
        typed("pa", Want::Taken(6.0)),
        number(64.0 * 10.0 + 1.0, limit(LimitError::Above(spec.range))),
        typed("0", limit(LimitError::Below(spec.range))),
        number(-6.0, limit(LimitError::Below(spec.range))),
        number(6.5, limit(LimitError::NotWhole)),
        typed("6,5", limit(LimitError::NotWhole)),
        typed("6.5mm", expr(ExprError::UnitOfOtherQuantity { text: "mm".to_owned() })),
        typed("6.5 \u{43c}\u{43c}", Want::RightOrRefused(6.5)),
    ];
    cases.extend(refused_by_every_field());
    Field { what: "count", spec, names: PA_6, cases }
}

/// An angle field: typical 5, -60 .. 60 deg, zero and negatives taken.
fn angle() -> Field {
    let spec = spec(Quantity::Angle, -60.0..=60.0, NumberKind::Real, ZeroRule::Takes);
    let mut cases = vec![
        number(5.0, Want::Taken(5.0)),
        number(-60.0, Want::Taken(-60.0)),
        number(60.0, Want::Taken(60.0)),
        number(5.5, Want::Taken(5.5)),
        typed("5*2/2", Want::Taken(5.0)),
        typed("pa", Want::Taken(5.0)),
        number(60.0 * 10.0 + 1.0, limit(LimitError::Above(spec.range))),
        typed("5,5", Want::Taken(5.5)),
        typed("5.5mm", expr(ExprError::UnitOfOtherQuantity { text: "mm".to_owned() })),
        typed("5.5deg", Want::Taken(5.5)),
        typed("5.5 \u{43c}\u{43c}", Want::RightOrRefused(5.5)),
    ];
    cases.extend(refused_by_every_field());
    Field { what: "angle", spec, names: PA_5, cases }
}

/// The released sketch size box: a length over the parameters `korpus` and `stenka`.
fn sketch_box() -> Field {
    let spec = spec(Quantity::Length, 0.1..=1e5, NumberKind::Real, ZeroRule::Refused);
    let cases = vec![
        typed("40", Want::Taken(40.0)),
        // the released box read a decimal comma as the point
        typed(" 40,5 ", Want::Taken(40.5)),
        typed("korpus - 2*stenka", Want::Taken(55.0)),
        typed("", expr(ExprError::UnexpectedEnd)),
        typed("1/0", expr(ExprError::NotANumber)),
        typed("no_such_name", unknown("no_such_name")),
    ];
    Field { what: "sketch size box", spec, names: BOX, cases }
}

/// Whether `got` is what `want` asks; numbers compared by the text the program writes for them.
fn holds(want: &Want, got: &Result<f64, ValueRefusal>) -> bool {
    let same = |wanted: f64, found: f64| Formula::literal(wanted) == Formula::literal(found);
    match want {
        Want::Taken(value) => got.as_ref().is_ok_and(|found| same(*value, *found)),
        Want::Refused(refusal) => got.as_ref().err() == Some(refusal),
        Want::RightOrRefused(value) => got.as_ref().is_err() || got.as_ref().is_ok_and(|found| same(*value, *found)),
    }
}

#[test]
fn every_text_typed_into_a_field_gives_its_number_or_its_refusal_and_never_another_number() {
    let mut wrong = Vec::new();
    for field in [length(), count(), angle(), sketch_box()] {
        let scope = scope_of(field.names);
        for case in &field.cases {
            let got = typed_value(&case.text, &field.spec, &scope);
            if !holds(&case.want, &got) {
                wrong.push(format!("{}: {:?} -> {got:?}", field.what, case.text));
            }
        }
    }
    assert!(wrong.is_empty(), "texts with another outcome:\n{}", wrong.join("\n"));
}
