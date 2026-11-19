//! THE MEASURE SAYS ITS DISTANCE ONCE ON THE STATUS LINE: two clicks of the measure on the sheet and the distance
//! between them, with its runs along X and Y, said as information on the status line - not again while the pointer
//! moves on, and anew when a third and a fourth click measure again (released: `sk-distance-dxdy` set as the status
//! `Notice::info` at the second click, `measure_click`).

use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use crate::start;

/// The words of a distance of 40 along X, as the program says them in English.
const FORTY: &str = "Distance: 40 mm (\u{394}x 40, \u{394}y 0)";

/// Words said on the status line, in their tone.
#[derive(Debug, PartialEq)]
struct Said {
    tone: qymcad_phrase::Tone,
    words: String,
}

#[test]
fn the_measure_says_its_distance_once_on_the_status_line() {
    let mut driver = start("measure-said-once");
    Fixture::LineInSketch.build(&mut driver).expect("the line in a sketch");
    let tool = driver.tool("sketch", code!("measure")).expect("the measure");
    driver.take(&tool).expect("taken");
    let before = driver.harness().told_count();
    driver.click_aim(&Aim::Sheet(Point2 { x: -20.0, y: 0.0 })).expect("the first end");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the second end");
    let past = driver.aim(&Aim::Sheet(Point2 { x: 5.0, y: 25.0 })).expect("on screen");
    driver.move_to(past);
    driver.settle().expect("settled");
    let once: Vec<Said> = driver
        .harness()
        .told_since(before)
        .iter()
        .map(|told| Said { tone: told.tone, words: told.words.clone() })
        .collect();
    driver.click_aim(&Aim::Sheet(Point2 { x: -20.0, y: 0.0 })).expect("a third click");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("a fourth click");
    driver.settle().expect("settled");
    let again = driver.harness().told_since(before).iter().filter(|told| told.words == FORTY).count();
    let in_hand = driver.tool_in_hand().is_some();
    driver.quit();
    let forty = Said { tone: qymcad_phrase::Tone::Info, words: FORTY.to_owned() };
    assert_eq!(once, vec![forty], "two clicks and the pointer moved on");
    assert_eq!(again, 2, "measured again by a third and a fourth click");
    assert!(in_hand, "the measure put down");
}
