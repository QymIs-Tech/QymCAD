//! The texts a contract types as refused ([`qymcad_tool::bad_texts`]) against the document's own check of a value
//! ([`qymcad_doc::check_value`]), the check the field, Apply and the evaluation of a revision share: every bad text of
//! a field of a length, an angle and a count is refused by it, so a contract point that types one into a tool's field
//! and finds it taken has found a fault of the tool, never of its own list.

use qymcad_doc::{
    ComponentKind, ComponentRec, DocView, Document, Edit, Grounding, History, IdAlloc, Name, OpName, ParamRec, Refusal,
    Settle, SpecSource, UndoCap, Value, ValueInput, ValueKey, Visibility, check_value,
};
use qymcad_math::Placement;
use qymcad_phrase::{Phrase, key};
use qymcad_tool::{Naming, bad_texts};
use qymcad_value::{Ident, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

#[path = "bad_texts/field_texts.rs"]
mod field_texts;

/// The spec every value of a check's document is judged by.
struct One {
    spec: ValueSpec,
}

impl SpecSource for One {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        self.spec
    }
}

impl Settle for One {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// A field of the check: its spec and the typical value a contract types into it.
struct Field {
    spec: ValueSpec,
    typical: f64,
}

/// A spec of `quantity` over `ends`.
fn spec(quantity: Quantity, ends: std::ops::RangeInclusive<f64>, number: NumberKind) -> ValueSpec {
    ValueSpec { quantity, range: Range::new(ends).expect("a range"), number, zero: ZeroRule::Refused }
}

#[test]
fn every_bad_text_of_a_field_is_refused_by_the_documents_check() {
    let fields = [
        Field { spec: spec(Quantity::Length, 0.0..=1000.0, NumberKind::Real), typical: 40.0 },
        Field { spec: spec(Quantity::Angle, -360.0..=360.0, NumberKind::Real), typical: 30.0 },
        Field { spec: spec(Quantity::Count, 2.0..=100.0, NumberKind::Whole), typical: 4.0 },
    ];
    let mut taken = Vec::new();
    for field in &fields {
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
        for bad in bad_texts(Some(&field.spec), Naming::Plain, field.typical) {
            let Ok(input) = ValueInput::of_text(&bad.text) else { continue };
            if let Ok(number) = check_value(&view, &ValueKey::Param(param), &input, &one) {
                taken.push(format!("{:?} {:?}: `{}` taken as {number}", field.spec.quantity, bad.kind, bad.text));
            }
        }
    }
    assert!(taken.is_empty(), "bad texts the document takes:\n{}", taken.join("\n"));
}

/// A formula with a unit of another quantity than its field's does not read when it is typed: `1in` for an angle,
/// `30deg` for a length and `2mm` for a count stand refused at the field, so a handle or a preview that reads the
/// field never moves by the number the unit would make (25.4 deg, 30 mm, 2); a unit of the field's own quantity
/// reads, and a field whose spec does not say its quantity leaves the units to the operation's check.
#[test]
fn a_unit_of_another_quantity_typed_into_a_field_does_not_read() {
    use qymcad_tool::{FieldEntry, FieldInput, FieldOrigin};
    use qymcad_value::ExprError;
    struct Typed {
        text: &'static str,
        quantity: Option<Quantity>,
        reads: bool,
    }
    let rows = [
        Typed { text: "1in", quantity: Some(Quantity::Angle), reads: false },
        Typed { text: "30deg", quantity: Some(Quantity::Length), reads: false },
        Typed { text: "2mm", quantity: Some(Quantity::Count), reads: false },
        Typed { text: "1in", quantity: Some(Quantity::Length), reads: true },
        Typed { text: "30deg", quantity: Some(Quantity::Angle), reads: true },
        Typed { text: "1in", quantity: None, reads: true },
    ];
    let mut wrong = Vec::new();
    for row in &rows {
        let entry = FieldEntry::typed(row.text, FieldOrigin::Typed, row.quantity);
        let reads = match &entry.input {
            FieldInput::Parsed(_) => true,
            FieldInput::Unreadable(ExprError::UnitOfOtherQuantity { .. }) => false,
            other @ (FieldInput::Empty | FieldInput::Unreadable(_) | FieldInput::Words) => {
                wrong.push(format!("{} as {:?}: {other:?}", row.text, row.quantity));
                continue;
            }
        };
        if reads != row.reads {
            wrong.push(format!("{} as {:?}: reads {reads}", row.text, row.quantity));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}
