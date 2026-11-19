use qymcad_doc::ValueInput;
use qymcad_tool::FieldInput;
use qymcad_value::Formula;

use super::quarter_of;

/// A QUARTER TURN PRESSED ON A FORMULA AS DEEP AS A FORMULA MAY BE is written as typed with the quarter on top, and
/// the field refuses it in words. Measured before: the press kept the formula as it was and said nothing.
#[test]
fn a_quarter_turn_on_a_formula_too_deep_to_wrap_is_written_and_refused() {
    let deepest = (1..=512)
        .rev()
        .map(|depth| format!("{}w{}", "(".repeat(depth), ")".repeat(depth)))
        .find_map(|text| Formula::parse(&text).ok())
        .expect("a formula of the deepest nesting");
    let entry = quarter_of(Some(&ValueInput::Formula(deepest.clone())));
    assert!(entry.text.ends_with("+ 90"), "the quarter is not written on top: {}", entry.text);
    assert!(!matches!(entry.input, FieldInput::Parsed(_)), "a formula past the depth read as a value");
    assert_ne!(entry.text, deepest.text(), "the press left the field as it was");
}
