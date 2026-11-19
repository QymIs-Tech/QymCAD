//! The one display of a number, over the places that show one: the program started with each style of numbers (the
//! decimals of a length and of an angle) shows the same value the same way in the tree, in a message of a length, in a
//! message of an angle and in a size, every place by [`format_value`] and nothing of its own; a length in millimetres
//! in every style, as the released program showed it.

use std::path::Path;

use qymcad_doc::FeatureCode;
use qymcad_harness::{CheckHome, Driver, Fixture, Machine};
use qymcad_home::Home;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_settings::{FieldId, SettingValue, SettingsChange, SettingsStore};
use qymcad_value::{Decimals, NumberStyle, Quantity, format_value};

/// `count` decimals.
fn decimals(count: u8) -> Decimals {
    Decimals::new(count).expect("decimals")
}

/// The program started on a fresh home whose settings show numbers in `numbers`.
fn start_with(name: &str, numbers: NumberStyle) -> Driver {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home of the check");
    let mut store = SettingsStore::open(Home::under(home.path().to_path_buf())).store;
    let mut settings = store.settings().clone();
    settings.general.numbers = numbers;
    store
        .apply(SettingsChange { field: FieldId::Profile, value: SettingValue::Profile(Box::new(settings)) })
        .expect("the settings are written");
    match Driver::start(Machine::of(home)) {
        Ok(driver) => driver,
        Err(error) => panic!("the program starts: {error}"),
    }
}

/// The digits the one display gives `value` of `quantity` in `numbers`.
fn digits(numbers: NumberStyle, quantity: Quantity, value: f64) -> String {
    format_value(&numbers, quantity, value).expect("a finite value").digits
}

#[test]
fn every_place_shows_a_number_in_millimetres_with_the_decimals_of_the_settings() {
    let styles = [
        NumberStyle { length_decimals: decimals(2), angle_decimals: decimals(2) },
        NumberStyle { length_decimals: decimals(3), angle_decimals: decimals(1) },
        NumberStyle { length_decimals: decimals(1), angle_decimals: decimals(0) },
        NumberStyle { length_decimals: decimals(4), angle_decimals: decimals(3) },
    ];
    // the block is built in millimetres, as its fixture types them, and opened in every style
    let mut maker = start_with("numbers-made", NumberStyle::default());
    Fixture::Block.build(&mut maker).expect("the block");
    let file = maker.home().file("block.qcad");
    maker.save_as(&file).expect("the block is saved");
    maker.settle().expect("the block is written");
    let block = std::fs::read(&file).expect("the block is written");
    maker.quit();
    let mut wrong = Vec::new();
    for (at, numbers) in styles.into_iter().enumerate() {
        let mut driver = start_with(&format!("numbers-{at}"), numbers);
        let file = driver.home().file("block.qcad");
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).expect("the folder of the check");
        }
        std::fs::write(&file, &block).expect("the block is copied");
        driver.open(&file).expect("the block opens");
        driver.settle().expect("the block is read");
        let told: Vec<String> = driver.harness().told().into_iter().map(|told| told.words).collect();
        let unit = driver.say(key!("unit-mm-suffix"));
        let length = digits(numbers, Quantity::Length, 12.345);
        let angle = digits(numbers, Quantity::Angle, 22.567);
        let extrusion =
            driver.last_node(Some(FeatureCode::Prism)).unwrap_or_else(|error| panic!("{error:?}: {told:?}"));
        let places = [
            // the tree names a step by its numbers, digits alone
            (
                "tree row",
                driver.row_words(extrusion).expect("the program runs"),
                format!("h={}", digits(numbers, Quantity::Length, 10.0)),
            ),
            // a measure says a length with its unit
            (
                "measure",
                driver.harness().say(&Phrase::new(key!("m3-distance")).with("v", Arg::length(12.345))),
                format!("{length}{unit}"),
            ),
            // an angle has its decimals and the degree sign of its words
            (
                "angle",
                driver.harness().say(&Phrase::new(key!("sk-rotated-by")).with("a", Arg::Angle(22.567))),
                format!("{angle}\u{b0}"),
            ),
            // a dimension of a sketch shows digits alone
            (
                "dimension",
                driver
                    .harness()
                    .say(&Phrase::new(key!("sk-dim-caption-length")).with("value", Arg::length_digits(12.345))),
                length.clone(),
            ),
        ];
        for (place, shown, wanted) in places {
            if !shown.contains(&wanted) {
                wrong.push(format!("{numbers:?}: the {place} shows {shown:?}, wanted {wanted:?} in it"));
            }
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
