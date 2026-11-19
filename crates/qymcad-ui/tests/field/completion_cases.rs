//! The completion of value names in the value field, more of it: the word under the caret after an operator, inside
//! a name and at its start; names in another alphabet finished at the end and in the middle of a formula; a number
//! ending a formula taken for no name; every caret position of a formula in another alphabet completed without a
//! panic.
//!
//! A module of `tests/field.rs`: it drives the field of that
//! target ([`Bench`]) by its steps ([`Step`]) and reads the end a row meets ([`End`], [`Met`]).

use super::*;

/// A length named `name` of `value`, living at `path`: a [`Driver`] of `tests/field.rs`.
fn length(name: &str, value: f64, path: DriverPath) -> Driver {
    Driver { name: name.to_owned(), value, quantity: Quantity::Length, path }
}

/// The path of a value living in the record typed `Sketch 2`: a name holding a digit a typed `2` could match.
fn in_sketch_2() -> DriverPath {
    DriverPath { steps: vec![DriverStep { item: AnyId::Component(top()), name: Name::Given("Sketch 2".to_owned()) }] }
}

/// The rows of the completion list for `drivers`, in their order, as `drivers_of` of `tests/field.rs` makes them.
fn rows_of(drivers: Vec<Driver>) -> Vec<DriverRow> {
    let mut ids = IdAlloc::past(1, None);
    drivers
        .into_iter()
        .map(|driver| DriverRow {
            name: Ident::new(&driver.name).expect("a name"),
            key: ValueKey::Param(ids.fresh()),
            path: driver.path,
            value: Ok(driver.value),
            quantity: driver.quantity,
        })
        .collect()
}

/// A name of six Cyrillic letters standing at 4 and one of five at 12: names in another alphabet, every letter two
/// bytes.
fn cyrillic() -> Vec<DriverRow> {
    rows_of(vec![length("ширина", 4.0, DriverPath::default()), length("длина", 12.0, DriverPath::default())])
}

/// `a_len` 40 and `b_len` 20 of a sketch named `Sketch 2`.
fn of_a_sketch() -> Vec<DriverRow> {
    rows_of(vec![length("a_len", 40.0, in_sketch_2()), length("b_len", 20.0, in_sketch_2())])
}

/// The rows of the field the checks start with.
#[derive(Clone, Copy)]
enum Offered {
    /// `len`, `length`, `width` ([`Named::Few`]).
    Few,
    /// [`cyrillic`].
    Cyrillic,
    /// [`of_a_sketch`].
    OfASketch,
}

/// A row of the table: what the field holds, the names it offers, what the person does, what they meet.
struct CaretRow {
    why: &'static str,
    offered: Offered,
    steps: &'static [Step],
    end: End,
}

/// The arrow to the left pressed `times` times in one frame.
const fn left(times: usize) -> Step {
    Step::Repeat(Repeated { key: Key::ArrowLeft, times })
}

const CARET_ROWS: &[CaretRow] = &[
    CaretRow {
        why: "after an operator the word has not started: the list is shut",
        offered: Offered::Few,
        steps: &[Step::Open, Step::Type("w*2+")],
        end: editing("w*2+", Listed::Closed),
    },
    CaretRow {
        why: "the caret inside a name takes the whole of it: choosing `len` in `10+le|n*2` keeps one `n`",
        offered: Offered::Few,
        steps: &[Step::Open, Step::Type("10+len*2"), left(3), CTRL_SPACE, Step::Press(Key::Enter), Step::Type("0")],
        end: editing("10+len0*2", Listed::Closed),
    },
    CaretRow {
        why: "the caret at the start of a name: the name chosen stands in place of it, not before it",
        offered: Offered::Few,
        steps: &[Step::Open, Step::Type("10+len*2"), left(5), CTRL_SPACE, Step::Press(Key::Enter), Step::Type("0")],
        end: editing("10+len0*2", Listed::Closed),
    },
    CaretRow {
        why: "a name in another alphabet is finished at the end of a formula",
        offered: Offered::Cyrillic,
        steps: &[Step::Open, Step::Type("2*ши"), Step::Press(Key::Enter)],
        end: editing("2*ширина", Listed::Closed),
    },
    CaretRow {
        why: "a name in another alphabet is finished in the middle, the tail in that alphabet kept",
        offered: Offered::Cyrillic,
        steps: &[Step::Open, Step::Type("2*ши+длина"), left(6), CTRL_SPACE, Step::Press(Key::Enter)],
        end: editing("2*ширина+длина", Listed::Closed),
    },
    CaretRow {
        why: "a number ending a formula is no name: Enter after `a_len*2` applies it",
        offered: Offered::OfASketch,
        steps: &[Step::Open, Step::Type("a_len*"), Step::Type("2"), Step::Press(Key::Enter)],
        end: answered(Answer::Commit("a_len*2")),
    },
];

/// A bench whose field offers `offered`, holding nothing.
fn bench_of(offered: Offered) -> Bench {
    let mut bench = Bench::new("", Named::Few);
    match offered {
        Offered::Few => {}
        Offered::Cyrillic => bench.rows = cyrillic(),
        Offered::OfASketch => bench.rows = of_a_sketch(),
    }
    bench
}

/// What a bench met at the end of a row.
fn met_of(bench: &Bench) -> Met {
    Met {
        answered: match bench.answers.last() {
            Some(FieldEvent::Commit(text)) => format!("commit {text}"),
            Some(FieldEvent::Cancel | FieldEvent::Escaped) => "cancel".to_owned(),
            Some(FieldEvent::None | FieldEvent::Typing(_)) | None => "nothing".to_owned(),
        },
        typed: bench.state.editing().map(str::to_owned),
        list: match bench.state.list() {
            ListState::Open(_) => Listed::Open,
            ListState::Closed => Listed::Closed,
        },
        keyboard: if bench.focused() { Keyboard::InField } else { Keyboard::Elsewhere },
    }
}

#[test]
fn the_name_chosen_stands_in_place_of_the_word_under_the_caret_in_any_alphabet() {
    let mut failures = Vec::new();
    for row in CARET_ROWS {
        let mut bench = bench_of(row.offered);
        for step in row.steps {
            bench.run(*step);
        }
        let met = met_of(&bench);
        let want = Met::of(&row.end);
        if met != want {
            failures.push(format!("{}:\n  met  {met:?}\n  want {want:?}", row.why));
        }
    }
    assert!(failures.is_empty(), "{} rows failed:\n{}", failures.len(), failures.join("\n"));
}

/// The formula every caret position is tried in: two names of two-byte letters about an operator.
const SPANNING: &str = "2*ши+длина";

/// AT EVERY CARET POSITION OF A FORMULA IN ANOTHER ALPHABET the list opened by Ctrl+Space and Enter put a name in
/// whole letters: no panic, the field still edited, a name of the list in what it holds, and the text before the
/// caret kept as the head of it (the word at the caret is the start of the name chosen). The caret at the very end
/// stands after the five-letter Cyrillic name typed in full, which Enter commits rather than completes; it is the row "a name typed in full
/// is committed by one Enter" of the field's own table, so the walk starts one letter back.
#[test]
fn at_every_caret_position_of_a_formula_in_another_alphabet_a_name_is_put_in_whole_letters() {
    let names = ["ширина", "длина"];
    let letters = SPANNING.chars().count();
    let mut failures = Vec::new();
    for back in 1..=letters {
        let mut bench = bench_of(Offered::Cyrillic);
        for step in [Step::Open, Step::Type(SPANNING), left(back), CTRL_SPACE, Step::Press(Key::Enter)] {
            bench.run(step);
        }
        let Some(text) = bench.state.editing() else {
            failures.push(format!("{back} back: the field is no longer edited"));
            continue;
        };
        if !names.iter().any(|name| text.contains(name)) {
            failures.push(format!("{back} back: `{text}` holds no name of the list"));
        }
        let head: String = SPANNING.chars().take(letters - back).collect();
        if !text.starts_with(&head) {
            failures.push(format!("{back} back: `{text}` lost `{head}`, the text before the caret"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
