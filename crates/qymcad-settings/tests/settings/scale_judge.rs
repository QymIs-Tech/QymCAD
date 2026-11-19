//! AN IMPOSSIBLE SCALE OF THE INTERFACE CANNOT LOCK THE PERSON OUT. The row of the scale takes 0.5 to 3.0 and is
//! stepped by 0.05 with two buttons before its number, never dragged: the scale is applied live, so a drag resizes the
//! field under the pointer and feeds on its own output (measured in the released window: a 20 pt twitch took the scale
//! from 1.00 to 1.70). A value out of the range is refused by the door and, read from a file, takes the factory 1.0.
//!
//! The released program clamped 0 to 0.5 and 99 to 3.0; this one puts the factory 1.0 back, which is in the range as
//! well.

use std::fs;

use proptest::prelude::*;
use qymcad_home::Home;
use qymcad_settings::{Element, FieldId, RowKind, SettingValue, SettingsChange, SettingsStore, own_row};

/// A value pressed into the scale, and whether the door takes it.
struct Press {
    value: f64,
    taken: Taken,
}

/// Whether the door takes a value.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Taken {
    Yes,
    No,
}

/// The presses of the released checks, in order: one + from 1.00, two - after it, the floor and one press under it,
/// the ceiling and one press over it, then what a broken or hand-edited record held.
const PRESSES: [Press; 11] = [
    Press { value: 1.05, taken: Taken::Yes },
    Press { value: 1.0, taken: Taken::Yes },
    Press { value: 0.95, taken: Taken::Yes },
    Press { value: 0.5, taken: Taken::Yes },
    Press { value: 0.45, taken: Taken::No },
    Press { value: 3.0, taken: Taken::Yes },
    Press { value: 3.05, taken: Taken::No },
    Press { value: 0.0, taken: Taken::No },
    Press { value: -3.0, taken: Taken::No },
    Press { value: 99.0, taken: Taken::No },
    Press { value: f64::INFINITY, taken: Taken::No },
];

#[test]
fn the_scale_row_is_stepped_by_five_hundredths_between_a_half_and_three() {
    let row = own_row(&FieldId::UiScale).expect("the scale of the interface has a row");
    assert_eq!(row.element, Element::StepsBefore, "the scale is drawn by a control a drag moves");
    let RowKind::Number(range) = row.kind else { panic!("the scale is not a number row: {:?}", row.kind) };
    assert!((range.step - 0.05).abs() < 1e-12, "one press moves the scale by {}, not 0.05", range.step);
    let mut wrong = Vec::new();
    for edge in [0.5, 1.0, 3.0] {
        if range.spec.judge(edge).is_err() {
            wrong.push(format!("{edge} is refused by the row"));
        }
    }
    for outside in [0.499, 3.001, 0.0, -1.0, f64::NAN] {
        if range.spec.judge(outside).is_ok() {
            wrong.push(format!("{outside} is taken by the row"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_press_out_of_the_range_is_refused_and_the_scale_stays_where_it_was() {
    let mut store = SettingsStore::open(Home::under(crate::scratch("ported-scale-presses"))).store;
    let mut now = 1.0;
    let mut wrong = Vec::new();
    for press in PRESSES {
        let change = SettingsChange { field: FieldId::UiScale, value: SettingValue::Number(press.value) };
        let taken = if store.apply(change).is_ok() { Taken::Yes } else { Taken::No };
        if taken == Taken::Yes {
            now = press.value;
        }
        if taken != press.taken {
            wrong.push(format!("{}: taken {taken:?}, expected {:?}", press.value, press.taken));
        }
        if store.value(&FieldId::UiScale) != SettingValue::Number(now) {
            let reads = store.value(&FieldId::UiScale);
            wrong.push(format!("after {}: the scale reads {reads:?}, expected {now}", press.value));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn an_impossible_scale_in_the_file_takes_the_factory_scale_and_is_said() {
    let mut wrong = Vec::new();
    for stored in ["0.0", "-3.0", "99.0", "0.49"] {
        let home = Home::under(crate::scratch(&format!("ported-scale-file-{stored}")));
        fs::write(home.settings_file(), format!("(appearance: (ui_scale: {stored}))")).unwrap();
        let opened = SettingsStore::open(home);
        let scale = opened.store.settings().appearance.ui_scale.0;
        if (scale - 1.0).abs() > 1e-12 {
            wrong.push(format!("{stored} in the file reads as {scale}, not the factory 1.0"));
        }
        let keys: Vec<&str> = opened.notes.iter().map(|note| crate::key_of(note).as_str()).collect();
        if keys != ["settings-value-reset"] {
            wrong.push(format!("{stored} in the file: the notes are {keys:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Every number of `f64`, NaN and the infinities among them: taken, it is in 0.5..=3.0 and reads back as given;
    /// refused, the scale is as it was.
    #[test]
    fn no_number_takes_the_scale_out_of_its_range(value in any::<f64>()) {
        let mut store = SettingsStore::open(Home::under(crate::scratch("ported-scale-any"))).store;
        let change = SettingsChange { field: FieldId::UiScale, value: SettingValue::Number(value) };
        if store.apply(change).is_ok() {
            prop_assert!((0.5..=3.0).contains(&value), "{} was taken", value);
            prop_assert_eq!(store.value(&FieldId::UiScale), SettingValue::Number(value));
        } else { prop_assert_eq!(store.value(&FieldId::UiScale), SettingValue::Number(1.0)) }
    }
}
