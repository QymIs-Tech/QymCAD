//! The chain of real use holds after every step: a sketch on a face of another part, holes, a shell, a second part,
//! an assembly, a dimension edited in the middle, a save and an open; and every registered tool a step of its own, the
//! registry toured in parts so each part runs within the time a check is given (170 s), each on a program of its own.

use qymcad_harness::{TourPart, user_case, user_tour};

use crate::start;

/// How many parts the tour of the registry is run in: about eight tools a part, each tool's fixture built, the tool
/// taken, its clicks made and applied, 5 - 15 s a tool (in nine parts the last, of the surface tools, ran past the
/// 150 s a check is given).
const TOUR_PARTS: usize = 12;

#[test]
fn the_chain_of_real_use_holds_after_every_step() {
    let mut driver = start("user-case");
    let report = user_case(&mut driver).expect("the chain runs");
    driver.quit();
    assert!(report.faults.is_empty(), "steps after which something did not hold: {:#?}", report.faults);
}

/// The `part`-th share of the registry toured, every tool of it a step that holds.
fn toured(part: usize) {
    let mut driver = start("user-tour");
    let report = user_tour(&mut driver, TourPart { part, parts: TOUR_PARTS }).expect("the tour runs");
    driver.quit();
    assert!(report.case.steps > u32::try_from(report.tools).unwrap_or(u32::MAX), "every tool is a step of the tour");
    assert!(report.case.faults.is_empty(), "steps after which something did not hold: {:#?}", report.case.faults);
}

#[test]
fn the_tour_of_the_registry_holds_part_1() {
    toured(0);
}

#[test]
fn the_tour_of_the_registry_holds_part_2() {
    toured(1);
}

#[test]
fn the_tour_of_the_registry_holds_part_3() {
    toured(2);
}

#[test]
fn the_tour_of_the_registry_holds_part_4() {
    toured(3);
}

#[test]
fn the_tour_of_the_registry_holds_part_5() {
    toured(4);
}

#[test]
fn the_tour_of_the_registry_holds_part_6() {
    toured(5);
}

#[test]
fn the_tour_of_the_registry_holds_part_7() {
    toured(6);
}

#[test]
fn the_tour_of_the_registry_holds_part_8() {
    toured(7);
}

#[test]
fn the_tour_of_the_registry_holds_part_9() {
    toured(8);
}

#[test]
fn the_tour_of_the_registry_holds_part_10() {
    toured(9);
}

#[test]
fn the_tour_of_the_registry_holds_part_11() {
    toured(10);
}

#[test]
fn the_tour_of_the_registry_holds_part_12() {
    toured(11);
}
