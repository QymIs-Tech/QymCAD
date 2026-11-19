//! THE BUTTON OF THE TOOL IN HAND IS LIT, AND IT ALONE, ON THE BAR OF EVERY WORKBENCH: each command of the bar of the
//! sketch, the part and the assembly that takes a tool run in its own workbench as a person runs it - its button, else
//! its row of the "More" list - its button stands lit and no other button of a tool does, or "More" stands lit when the
//! bar had no room for it; the tool put down, none of them is, and the arrow of the sketch is lit - the plain pointer
//! picks. The button of construction shows the light of what is drawn next, not of a tool in hand, and is left out.
//! Reported behaviour: the buttons of the constraints were not lit while their tool was in hand, and the arrow was
//! never lit.

use qymcad_harness::{Driver, Fixture};
use qymcad_settings::Switched;
use qymcad_tool::Runs;

use crate::start;

/// Whether the bar shows the button of `words` lit; `None` when the bar shows no such button.
fn lit_on_bar(driver: &Driver, words: &str) -> Option<bool> {
    driver.bar_button(words).map(|node| node.ticked == Some(Switched::On))
}

/// Whether the button "More" of the bar stands lit.
fn more_lit(driver: &Driver) -> bool {
    let more = driver.say(qymcad_phrase::key!("bar-more-hint"));
    driver.widgets(&more).iter().any(|node| node.ticked == Some(Switched::On))
}

/// What is wrong with the lights of the bar of `bench` as each of its commands of a tool is run and put down.
fn faults_of_bench(driver: &mut Driver, bench: &str) -> Vec<String> {
    let rows: Vec<_> =
        crate::bar_rows(driver, bench).into_iter().filter(|row| matches!(row.runs, Runs::Tool(_))).collect();
    let mut faults = Vec::new();
    for row in &rows {
        driver.put_down().expect("nothing in hand");
        driver.run_command(&row.command).expect("the command run");
        driver.settle().expect("settled");
        let others: Vec<&str> = rows
            .iter()
            .filter(|other| other.name != row.name && lit_on_bar(driver, &other.name) == Some(true))
            .map(|other| other.name.as_str())
            .collect();
        let own = lit_on_bar(driver, &row.name).unwrap_or_else(|| more_lit(driver));
        if !own || !others.is_empty() {
            faults.push(format!("{bench}: {:?} run, its light {own}, the others lit {others:?}", row.name));
        }
        driver.put_down().expect("put down");
        driver.settle().expect("settled");
        let after: Vec<&str> = rows
            .iter()
            .filter(|other| lit_on_bar(driver, &other.name) == Some(true))
            .map(|other| other.name.as_str())
            .collect();
        if !after.is_empty() || more_lit(driver) {
            faults.push(format!("{bench}: {:?} put down, still lit {after:?}, More {}", row.name, more_lit(driver)));
        }
    }
    faults
}

#[test]
fn the_button_of_the_tool_in_hand_is_lit_alone_on_the_bar_of_every_workbench() {
    let mut faults = Vec::new();
    let mut driver = start("bar-lit-sketch");
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch open on the block");
    faults.extend(faults_of_bench(&mut driver, "sketch"));
    let arrow = driver.say(qymcad_phrase::key!("tool-select"));
    if lit_on_bar(&driver, &arrow) != Some(true) {
        faults.push(format!("sketch: nothing in hand, the arrow {arrow:?} is not lit"));
    }
    driver.quit();
    let mut driver = start("bar-lit-part");
    Fixture::Block.build(&mut driver).expect("the block");
    faults.extend(faults_of_bench(&mut driver, "part"));
    driver.quit();
    let mut driver = start("bar-lit-assembly");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    faults.extend(faults_of_bench(&mut driver, "assembly"));
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE ARROW IS LIT ONCE A DIMENSION EDITED IS LET GO BY ONE ESC, as the released bar lit Select with nothing armed:
/// a dimension of 40 laid, reopened by a double click on its label, one Esc - nothing in hand and the arrow lit.
/// Reported behaviour: after the tool was dropped the released program lit Select, ours did not.
#[test]
fn the_arrow_is_lit_once_a_dimension_edited_is_let_go_by_one_esc() {
    use qymcad_math::Point2;
    use qymcad_tool::{Aim, code};
    let mut driver = start("arrow-lit-after-edit");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line clicked");
    for step in 1..=10 {
        let pos = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: f64::from(step) })).expect("on screen");
        driver.move_to(pos);
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 10.0 })).expect("the place clicked");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let label = crate::sketch::painted_on_sheet(&mut driver).into_iter().find(|run| run.words == "40").expect("the 40");
    driver.double_click(egui::pos2(label.left + 4.0, label.bottom - 4.0)).expect("the label double-clicked");
    driver.settle().expect("settled");
    driver.escape().expect("one Esc");
    driver.settle().expect("settled");
    let arrow = driver.say(qymcad_phrase::key!("tool-select"));
    let lit = lit_on_bar(&driver, &arrow);
    let in_hand = driver.tool_in_hand().is_some();
    driver.quit();
    assert!(!in_hand && lit == Some(true), "after one Esc: a tool in hand {in_hand}, the arrow lit {lit:?}");
}
