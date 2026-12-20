//! EVERY NUMBER OF ONE FIELD OF A RON TEXT PUT INTO ANOTHER UNIT under another name: at every depth, and nothing else -
//! the word inside a string or a comment, a field whose name only begins so, a value that is no number, a number the
//! turn gives up on - and a text turned once is turned no more.

use qymcad_home::{NumberTurn, with_numbers_turned};

/// Radians into degrees, as a library writes its angles.
const IN_DEGREES: NumberTurn =
    NumberTurn { from: "radians", to: "degrees", value: |radians| Some(radians.to_degrees()) };

/// A turn that gives up on every number.
const GIVES_UP: NumberTurn = NumberTurn { from: "radians", to: "degrees", value: |_radians| None };

/// A text and what the turn makes of it.
struct Case {
    /// The text.
    text: &'static str,
    /// The text turned.
    turned: &'static str,
}

#[test]
fn every_number_of_the_field_is_turned_at_every_depth_and_nothing_else_is() {
    let cases = [
        Case { text: "(included: (radians: 3.141592653589793))", turned: "(included: (degrees: 180.0))" },
        Case {
            text: "(a: Some((radians: 0.0)), b: [(radians: 0.0)])",
            turned: "(a: Some((degrees: 0.0)), b: [(degrees: 0.0)])",
        },
        Case { text: "(note: \"radians: 1.0\")", turned: "(note: \"radians: 1.0\")" },
        Case {
            text: "// radians: 1.0\n(a: 1.0) /* radians: 2.0 */",
            turned: "// radians: 1.0\n(a: 1.0) /* radians: 2.0 */",
        },
        Case { text: "(radians_x: 1.0, xradians: 1.0)", turned: "(radians_x: 1.0, xradians: 1.0)" },
        Case { text: "(radians: \"one\", radians: None)", turned: "(radians: \"one\", radians: None)" },
        Case { text: "( radians :  3.141592653589793 ) // kept", turned: "( degrees :  180.0 ) // kept" },
    ];
    for case in cases {
        let turned = with_numbers_turned(case.text, &IN_DEGREES);
        assert_eq!(turned, case.turned, "{}", case.text);
        assert_eq!(with_numbers_turned(&turned, &IN_DEGREES), turned, "turned once: {}", case.text);
    }
}

#[test]
fn a_number_the_turn_gives_up_on_leaves_its_field_whole() {
    let text = "(included: (radians: 1.0), tip: (radians: 2.0))";
    assert_eq!(with_numbers_turned(text, &GIVES_UP), text);
}
