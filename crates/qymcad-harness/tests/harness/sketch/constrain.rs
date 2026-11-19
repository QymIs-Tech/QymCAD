//! THE CONSTRAINT TOOLS ON WHAT WAS SELECTED BEFORE THEM, by hand.

use qymcad_doc::ConstraintKind;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, code};

use super::open_sketch;
use crate::start;

/// The coincidences of the open sketch.
fn coincidences(driver: &mut Driver) -> usize {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map_or(0, |held| {
                held.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Coincident { .. })).count()
            })
        })
        .unwrap_or(0)
}

/// A COINCIDENCE ON THREE POINTS SELECTED TAKES THE FIRST TWO: three points put alone, all three selected, the
/// coincidence taken - one coincidence is laid, as the released tool took the first two picks of a pair. Reported
/// behaviour: with more picks than the constraint ties, the tool waited for ever and said nothing.
#[test]
fn a_coincidence_on_three_points_selected_takes_the_first_two() {
    let mut driver = start("coincident-three");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let before = coincidences(&mut driver);
    let at = [Point2 { x: 0.0, y: 30.0 }, Point2 { x: 10.0, y: 30.0 }, Point2 { x: 20.0, y: 30.0 }];
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    for place in at {
        driver.click_aim(&Aim::Sheet(place)).expect("a point put");
    }
    driver.put_down().expect("put down");
    driver.click_aim(&Aim::Sheet(at[0])).expect("the first selected");
    for place in &at[1..] {
        let pos = driver.aim(&Aim::Sheet(*place)).expect("on screen");
        driver.click_holding(pos, egui::Modifiers::SHIFT).expect("one more selected");
    }
    driver.run_named("sketch", code!("con-coincident")).expect("the coincidence");
    driver.settle().expect("settled");
    let after = coincidences(&mut driver);
    driver.quit();
    assert_eq!(after, before + 1, "three points selected: the coincidence of the first two is laid");
}
