//! The text of a field and the number it holds ([`qymcad_tool::FieldEntry`]): a number the tool writes into a field
//! is written in the unit the field is shown in, and that text typed back holds the same number; a plain number typed
//! is in that unit.

use proptest::prelude::*;
use qymcad_doc::ValueInput;
use qymcad_tool::{FieldEntry, FieldInput, FieldOrigin};
use qymcad_value::Quantity;

/// Every quantity a field can be shown in.
const QUANTITIES: [Quantity; 10] = [
    Quantity::Length,
    Quantity::Angle,
    Quantity::Count,
    Quantity::Ratio,
    Quantity::Share,
    Quantity::Scale,
    Quantity::Feed,
    Quantity::Turns,
    Quantity::Time,
    Quantity::Plain,
];

/// The number a field holds, where it holds one as a literal.
fn literal_of(entry: &FieldEntry) -> Option<f64> {
    match &entry.input {
        FieldInput::Parsed(ValueInput::Literal(number)) => Some(*number),
        FieldInput::Parsed(ValueInput::Formula(_))
        | FieldInput::Empty
        | FieldInput::Unreadable(_)
        | FieldInput::Words => None,
    }
}

/// A number a field holds and the number it was written from.
struct Held {
    /// What the field holds.
    held: f64,
    /// What was written into it.
    written: f64,
}

/// Whether the two numbers of `pair` are one to the last few bits of the larger.
fn alike(pair: &Held) -> bool {
    (pair.held - pair.written).abs() <= 1e-12 * pair.held.abs().max(pair.written.abs()).max(1.0)
}

proptest! {
    /// A NUMBER WRITTEN INTO A FIELD OF ANY QUANTITY AND TYPED BACK IS WRITTEN THE SAME AGAIN: the field writes a
    /// number in the unit it is shown in, to the digits it shows (the share 0.37 is written `37`, a length
    /// -428862.52086 is written `-428862.5209`), and the text typed back holds the number those digits say, which the
    /// field writes as the same text; the field holds the number written itself.
    #[test]
    fn a_number_written_into_a_field_and_typed_back_is_written_the_same_again(
        at in 0usize..QUANTITIES.len(),
        number in -1.0e6f64..1.0e6,
    ) {
        let quantity = QUANTITIES[at];
        let written = FieldEntry::of_input_shown(&ValueInput::Literal(number), FieldOrigin::Kept, Some(quantity));
        let typed = FieldEntry::typed(&written.text, FieldOrigin::Typed, Some(quantity));
        let held = literal_of(&typed);
        let again = held.map(|held| {
            FieldEntry::of_input_shown(&ValueInput::Literal(held), FieldOrigin::Kept, Some(quantity)).text
        });
        prop_assert!(
            again.as_deref() == Some(written.text.as_str()),
            "{quantity:?} {number} written {:?} typed back holds {held:?}, written again {again:?}",
            written.text
        );
        prop_assert_eq!(literal_of(&written), Some(number));
    }

    /// A PLAIN NUMBER TYPED INTO A SHARE IS PER CENT: `n` typed into a field of a share holds the share n / 100, as
    /// `n%` does (`qymcad-value`, the reading of the sign).
    #[test]
    fn a_plain_number_typed_into_a_share_is_per_cent(per_cent in 0u32..=100) {
        let bare = FieldEntry::typed(&format!("{per_cent}"), FieldOrigin::Typed, Some(Quantity::Share));
        let share = f64::from(per_cent) / 100.0;
        prop_assert!(
            literal_of(&bare).is_some_and(|held| alike(&Held { held, written: share })),
            "{per_cent} held {:?}",
            bare.input
        );
    }
}
