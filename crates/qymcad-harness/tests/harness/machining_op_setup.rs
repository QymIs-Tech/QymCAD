//! THE SETUP AN OPERATION STANDS IN, from the click: an operation reopened from its row and changed stays in its setup
//! though the part was set up again since - a contour, a pocket, a drilling and an engraving alike - and goes into
//! another only when the person chooses it on the bar; a fresh one goes into the active one until another is chosen,
//! the holes found by "Find holes" too. A setup without the part is refused in words.

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, plan_row_words, run_on};
use qymcad_math::Point3;
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, FieldKey, code};
use qymcad_value::Code;

use crate::machining::{choose_typed, enter, setups_of_rows};

/// An operation reopened: its row and the field typed on it.
struct Reopened {
    row: Key,
    /// Its place in the plan, from 1.
    place: u32,
    field: Code,
    typed: &'static str,
}

/// The row double-clicked and the field typed, the tool left in hand.
fn reopen(driver: &mut Driver, one: &Reopened) {
    let row = plan_row_words(driver, one.row, one.place);
    driver.double_click_words(&row).expect("the row of the operation double-clicked");
    driver.settle().expect("the program comes to rest");
    // the field of the diameter stands while the tool is the one typed, not the one of the table
    choose_typed(driver);
    driver.type_field(&FieldKey::of(one.field.clone()), one.typed).expect("the field typed");
}

/// `command` run on what `aim` clicks and applied as it offers itself.
fn applied(driver: &mut Driver, aim: &Aim, command: Code) {
    run_on(driver, RunOn { aim, command, ends: RunEnds::Applied }).expect("the command run and applied");
}

/// The top of the block clear of its holes.
fn top() -> Aim {
    Aim::Face(Point3 { x: 36.0, y: 26.0, z: qymcad_tool::kit::BLOCK.height })
}

#[test]
fn an_operation_reopened_stays_in_its_setup_until_another_is_chosen_on_the_bar() {
    let mut driver = crate::start("machining-op-setup");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    let rim = Aim::Edge(Point3 { x: 8.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    applied(&mut driver, &top(), code!("contour"));
    applied(&mut driver, &top(), code!("pocket"));
    applied(&mut driver, &rim, code!("drill"));
    applied(&mut driver, &top(), code!("setup"));
    assert_eq!(
        setups_of_rows(&driver, |row| row.operation().is_some()),
        vec![0, 0, 0],
        "the operations do not stand in the first setup"
    );
    let every = [
        Reopened { row: key!("cam-plan-contour-row"), place: 1, field: code!("step-down"), typed: "2" },
        Reopened { row: key!("cam-plan-pocket-row"), place: 2, field: code!("stepover"), typed: "1.5" },
        Reopened { row: key!("cam-plan-drill-row"), place: 3, field: code!("drill-diameter"), typed: "5" },
    ];
    for (at, one) in every.iter().enumerate() {
        reopen(&mut driver, one);
        enter(&mut driver);
        assert_eq!(
            setups_of_rows(&driver, |row| row.operation().is_some()),
            vec![0, 0, 0],
            "operation {at} changed left its setup"
        );
        reopen(&mut driver, &Reopened { row: one.row, place: one.place, field: one.field.clone(), typed: "1" });
        qymcad_harness::choose_setup(&mut driver, 2).expect("the second setup chosen");
        enter(&mut driver);
        assert_eq!(
            setups_of_rows(&driver, |row| row.operation().is_some())[at],
            1,
            "operation {at} is not put into the setup chosen"
        );
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
    }
    // a fresh one: the active one, then the one chosen; the next take opens on the active one again - the second
    // made active, as the rows of the first reopened made the first
    crate::machining_active::activate(&mut driver, 2);
    applied(&mut driver, &top(), code!("contour"));
    run_on(&mut driver, RunOn { aim: &top(), command: code!("contour"), ends: RunEnds::InHand }).expect("the command");
    qymcad_harness::choose_setup(&mut driver, 1).expect("the first setup chosen");
    enter(&mut driver);
    applied(&mut driver, &top(), code!("contour"));
    assert_eq!(
        setups_of_rows(&driver, |row| row.operation().is_some()),
        vec![0, 0, 0, 1, 0, 1],
        "a fresh contour is not where it was put"
    );
    driver.quit();
}

#[test]
fn an_engraving_reopened_stays_in_its_setup() {
    let mut driver = crate::start("machining-op-setup-engrave");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), line).expect("Engrave taken and the line clicked");
    enter(&mut driver);
    applied(&mut driver, &top(), code!("setup"));
    reopen(&mut driver, &Reopened { row: key!("cam-plan-engrave-row"), place: 1, field: code!("depth"), typed: "0.8" });
    enter(&mut driver);
    assert_eq!(
        setups_of_rows(&driver, |row| row.operation().is_some()),
        vec![0],
        "the engraving changed left its setup"
    );
    driver.quit();
}

/// "FIND HOLES" LOOKS FROM THE SETUP CHOSEN and puts its drillings there, not into the active one.
#[test]
fn the_holes_found_go_into_the_setup_chosen_on_the_bar() {
    let mut driver = crate::start("machining-op-setup-found");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    applied(&mut driver, &top(), code!("setup"));
    run_on(&mut driver, RunOn { aim: &top(), command: code!("find-holes"), ends: RunEnds::InHand }).expect("in hand");
    qymcad_harness::choose_setup(&mut driver, 1).expect("the first setup chosen");
    enter(&mut driver);
    assert_eq!(
        setups_of_rows(&driver, |row| row.operation().is_some()),
        vec![0, 0],
        "the drillings are not in the setup chosen"
    );
    driver.quit();
}

/// A SETUP THAT DOES NOT HOLD THE PART IS REFUSED IN WORDS, before Enter and at it: the two blocks of an assembly set
/// up apart, the top of the first cut with the setup of the second chosen.
#[test]
fn a_setup_without_the_part_is_refused_in_words_and_nothing_is_made() {
    let mut driver = crate::start("machining-op-setup-foreign");
    let tops = crate::machining::two_blocks_brought_in(&mut driver);
    for top in &tops {
        applied(&mut driver, top, code!("setup"));
    }
    // the first setup active: the part of a setup not active is hidden and cannot be clicked
    crate::machining_active::activate(&mut driver, 1);
    run_on(&mut driver, RunOn { aim: &tops[0], command: code!("contour"), ends: RunEnds::InHand }).expect("in hand");
    qymcad_harness::choose_setup(&mut driver, 2).expect("the second setup chosen");
    driver.settle().expect("the program comes to rest");
    let said = driver.say(key!("cam-op-setup-not-of-part"));
    let shown = !driver.widgets(&said).is_empty();
    enter(&mut driver);
    let made = setups_of_rows(&driver, |row| row.operation().is_some());
    driver.quit();
    assert!(shown, "the setup of another part is not refused in words: {said}");
    assert_eq!(made, Vec::<usize>::new(), "a contour was made in the setup of another part");
}
