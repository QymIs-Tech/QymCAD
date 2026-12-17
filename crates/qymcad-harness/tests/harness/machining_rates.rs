//! THE FEEDS AND THE SPEED OF AN OPERATION, from the click: typed in the box of its tool, they stand in the program of
//! the operation and in the fields of the tool reopened on it - for the contour, the pocket, the engraving and the
//! drilling alike.

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_math::Point3;
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, FieldKey, code};
use qymcad_value::Code;

/// An operation whose rates are typed.
struct Rated {
    /// What is selected; a line of a sketch is taken by the tool in hand.
    on: On,
    /// Its row of the plan.
    row: Key,
    /// The rates typed, with the word each is in the program.
    rates: &'static [RateTyped],
}

/// Where an operation is made.
enum On {
    /// On an element of the copy, by the command.
    Copy { fixture: Fixture, aim: Aim, command: Code },
    /// On the line of a sketch, by "Engrave".
    Line,
}

/// A rate typed.
struct RateTyped {
    /// The field.
    field: &'static str,
    /// The number.
    number: f64,
    /// The word of the program it stands in.
    word: &'static str,
}

const CUT: &[RateTyped] = &[
    RateTyped { field: "feed", number: 750.0, word: "F750" },
    RateTyped { field: "plunge-feed", number: 210.0, word: "F210" },
    RateTyped { field: "spindle", number: 12_500.0, word: "S12500" },
];
const DRILLED: &[RateTyped] = &[
    RateTyped { field: "feed", number: 210.0, word: "F210" },
    RateTyped { field: "spindle", number: 4_500.0, word: "S4500" },
];

/// Every operation that has rates.
fn rated() -> Vec<Rated> {
    let height = qymcad_tool::kit::BLOCK.height;
    let on_top = |command| On::Copy {
        fixture: Fixture::HoleBlockOnSetup,
        aim: Aim::Face(Point3 { x: 5.0, y: 5.0, z: height }),
        command,
    };
    let rim = Aim::Edge(Point3 { x: 20.0, y: 5.0, z: height });
    let holes = On::Copy { fixture: Fixture::HoleBlockOnSetup, aim: rim, command: code!("drill") };
    vec![
        Rated { on: on_top(code!("contour")), row: key!("cam-plan-contour-row"), rates: CUT },
        Rated { on: on_top(code!("pocket")), row: key!("cam-plan-pocket-row"), rates: CUT },
        Rated { on: On::Line, row: key!("cam-plan-engrave-row"), rates: CUT },
        Rated { on: holes, row: key!("cam-plan-drill-row"), rates: DRILLED },
    ]
}

/// The tool of `on` in hand on what it is made on.
fn in_hand(driver: &mut Driver, on: &On) {
    match on {
        On::Copy { fixture, aim, command } => {
            fixture.build(driver).expect("the part on its setup");
            qymcad_harness::run_on(driver, RunOn { aim, command: command.clone(), ends: RunEnds::InHand })
                .expect("the tool in hand on the pick");
        }
        On::Line => {
            Fixture::LinedBlockOnSetup.build(driver).expect("the block with a line on its setup");
            let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
            qymcad_harness::run_on_line(driver, code!("engrave"), line).expect("Engrave taken and the line clicked");
        }
    }
}

#[test]
fn the_feeds_and_the_speed_typed_stand_in_the_program_and_in_the_fields_of_the_operation_reopened() {
    for (at, one) in rated().into_iter().enumerate() {
        let mut driver = crate::start(&format!("machining-rates-{at}"));
        in_hand(&mut driver, &one.on);
        for rate in one.rates {
            let field = FieldKey::new(rate.field).expect("a field");
            driver.type_number(&field, rate.number).unwrap_or_else(|why| panic!("{}: {why:?}", rate.field));
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let row = qymcad_harness::plan_row_words(&driver, one.row, 1);
        crate::write_pressed(&mut driver, &row);
        let to = driver.home().file("programs/rates.nc");
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("the folder of the programs");
        driver.answer_file(&to).expect("the chooser answered");
        let program = std::fs::read_to_string(&to).expect("the program is written");
        for rate in one.rates {
            let stands = program.split_whitespace().any(|word| word == rate.word);
            assert!(stands, "{row}: no {} in the program\n{program}", rate.word);
        }
        driver.double_click_words(&row).expect("the row of the operation double-clicked");
        driver.settle().expect("the program comes to rest");
        for rate in one.rates {
            let field = FieldKey::new(rate.field).expect("a field");
            let shown = crate::shown_number(&mut driver, &field);
            assert_eq!(shown, Some(rate.number), "{row}: the field {} reopened", rate.field);
        }
        driver.quit();
    }
}
