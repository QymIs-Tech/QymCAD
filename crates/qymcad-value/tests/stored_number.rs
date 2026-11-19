//! A number the program puts into a field is short: at most four decimals, no trailing zeros, no minus on a zero.
//! The rows of the released probe that the table of `tests/language.rs` lacks; `tests/generated/numbers.rs` holds
//! any float read back within half of the last decimal.

use qymcad_value::Formula;

/// A number and the text the program writes for it.
struct Written {
    number: f64,
    text: &'static str,
}

const WRITTEN: &[Written] = &[
    Written { number: 40.0, text: "40" },
    // the whole truth of an f64 (0.30000000000000004) is not what the reader needs
    Written { number: 0.1 + 0.2, text: "0.3" },
    Written { number: 0.000_01, text: "0" },
    Written { number: 123_456.789, text: "123456.789" },
];

#[test]
fn the_released_rows_of_a_number_put_into_a_field_are_written_short() {
    let mut wrong = Vec::new();
    for row in WRITTEN {
        let got = Formula::literal(row.number);
        if got.as_ref().map(Formula::text) != Some(row.text) {
            wrong.push(format!("{}: {:?}", row.number, got.as_ref().map(Formula::text)));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
