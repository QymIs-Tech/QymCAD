//! Every number field takes an expression and refuses what is no number of its range, by the check the field, Apply
//! and the evaluation share ([`qymcad_doc::check_value`]): each text the released contract typed into every field is
//! refused, or taken as exactly the number it says, never as another number; and the texts a contract of this program
//! types as refused ([`qymcad_tool::bad_texts`]) hold every kind the released contract typed.
//!
//! A module of `tests/bad_texts.rs`: it takes the spec source of that
//! target ([`One`]) and its maker of a spec ([`spec`]).

use qymcad_doc::{
    ComponentKind, ComponentRec, Document, Grounding, History, IdAlloc, Name, OpName, ParamRec, Refusal, UndoCap,
    Value, ValueInput, ValueKey, Visibility, check_value,
};
use qymcad_math::Placement;
use qymcad_phrase::{Phrase, key};
use qymcad_tool::{Naming, bad_texts};
use qymcad_value::{Ident, NumberKind, Quantity, ValueSpec};

use super::{One, spec};

/// What a text typed into a field must come to.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Wanted {
    /// Refused: no step, the field keeps the text.
    Refused,
    /// Taken as exactly this number.
    Taken(f64),
}

/// One text typed into a field and what it must come to.
struct TextCase {
    text: &'static str,
    wanted: Wanted,
}

/// A field of the check: its spec, the typical value held, and the texts typed into it.
struct FieldCase {
    spec: ValueSpec,
    typical: f64,
    texts: Vec<TextCase>,
}

const fn refused(text: &'static str) -> TextCase {
    TextCase { text, wanted: Wanted::Refused }
}

const fn taken(text: &'static str, number: f64) -> TextCase {
    TextCase { text, wanted: Wanted::Taken(number) }
}

/// The fields of the released contract: a length of 0..1000 mm (an extrusion), an angle of -360..360 deg (a turn), a
/// count of 2..100 (the copies of a pattern), with the texts typed into each.
fn fields() -> Vec<FieldCase> {
    let every = || {
        vec![
            refused(""),
            refused("abc"),
            refused("1..2"),
            refused("NaN"),
            refused("inf"),
            refused("nosuchvalue + 1"),
            refused("1/0"),
        ]
    };
    let mut length = every();
    length.extend([
        refused("10001"),
        refused("0"),
        refused("-1"),
        refused("40 deg"),
        taken("40", 40.0),
        taken("40 mm", 40.0),
        taken("20*2", 40.0),
        taken("1.5", 1.5),
        // a decimal comma reads as the point, as the released box of a sketch dimension read it
        taken("1,5", 1.5),
    ]);
    let mut angle = every();
    angle.extend([
        refused("3601"),
        refused("-3601"),
        refused("30 mm"),
        taken("30", 30.0),
        taken("30 deg", 30.0),
        taken("1,5", 1.5),
    ]);
    let mut count = every();
    count.extend([
        refused("1001"),
        refused("0"),
        refused("-1"),
        refused("4.5"),
        refused("4 mm"),
        refused("1,5"),
        taken("4", 4.0),
    ]);
    vec![
        FieldCase { spec: spec(Quantity::Length, 0.0..=1000.0, NumberKind::Real), typical: 40.0, texts: length },
        FieldCase { spec: spec(Quantity::Angle, -360.0..=360.0, NumberKind::Real), typical: 30.0, texts: angle },
        FieldCase { spec: spec(Quantity::Count, 2.0..=100.0, NumberKind::Whole), typical: 4.0, texts: count },
    ]
}

/// What `text` typed into a value of `field` comes to, by the document's own check.
fn judged(field: &FieldCase, text: &str) -> Wanted {
    let one = One { spec: field.spec };
    let root = ComponentRec {
        id: IdAlloc::past(1, None).fresh(),
        name: Name::Given("Top".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    let mut history = History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &one);
    let param = history
        .run(OpName::new(Phrase::new(key!("op-test"))), &one, &mut |edit| {
            let id = edit.new_id::<ParamRec>();
            let value = Value::literal(field.typical);
            let name = Ident::new("held").expect("a name");
            edit.params().insert(ParamRec { id, name, value, comment: String::new() }).map_err(Refusal::from)
        })
        .expect("a parameter")
        .applied;
    let view = history.head().view();
    let Ok(input) = ValueInput::of_text(text) else { return Wanted::Refused };
    check_value(&view, &ValueKey::Param(param), &input, &one).map_or(Wanted::Refused, Wanted::Taken)
}

#[test]
fn every_text_the_released_contract_typed_is_refused_or_taken_as_the_number_it_says() {
    let mut faults = Vec::new();
    let mut typed = 0;
    for field in fields() {
        for case in &field.texts {
            typed += 1;
            let got = judged(&field, case.text);
            let same = match (got, case.wanted) {
                (Wanted::Refused, Wanted::Refused) => true,
                (Wanted::Taken(number), Wanted::Taken(want)) => (number - want).abs() < 1e-12,
                (Wanted::Refused | Wanted::Taken(_), _) => false,
            };
            if !same {
                faults.push(format!("{:?} `{}`: {got:?}, wanted {:?}", field.spec.quantity, case.text, case.wanted));
            }
        }
    }
    assert_eq!(typed, 43, "the table of texts lost a row");
    assert!(faults.is_empty(), "{} of {typed} texts judged otherwise:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn the_texts_a_contract_types_as_refused_hold_every_text_the_released_contract_typed() {
    // the texts every field of the released contract was typed with whatever its range
    let released = ["", "abc", "1..2", "NaN", "inf", "1/0"];
    let mut missing = Vec::new();
    for field in fields() {
        let texts: Vec<String> =
            bad_texts(Some(&field.spec), Naming::Plain, field.typical).into_iter().map(|bad| bad.text).collect();
        for text in released {
            if !texts.iter().any(|typed| typed == text) {
                missing.push(format!("{:?}: `{text}`", field.spec.quantity));
            }
        }
    }
    assert!(missing.is_empty(), "texts the released contract typed and this one does not:\n{}", missing.join("\n"));
}
