//! The window laid as the released one, through real frames: the box of a text with its note ticked in it and the
//! "ref." of its height, construction with nothing selected switching what is drawn next and with curves selected
//! turning them, the bars that never fold, and the starts of a thread under its roundings.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_settings::Switched;
use qymcad_tool::{Aim, code};

use crate::start;

/// THE BOX OF A TEXT HOLDS ITS NOTE AND THE "REF." OF ITS HEIGHT, as the released box of a text laid them: the text tool
/// taken and a click on the sheet - the box shows the tick "Note" and the tick "ref." beside the height.
#[test]
fn the_box_of_a_text_holds_its_note_and_the_ref_of_its_height() {
    let mut driver = start("text-box-note");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 30.0 })).expect("the place");
    driver.settle().expect("settled");
    let note = driver.say(key!("opt-note"));
    let reference = driver.say(key!("sk-ref-short"));
    let has_note = driver.widget(&note).is_some();
    let has_ref = driver.widget(&reference).is_some();
    driver.quit();
    assert!(has_note && has_ref, "the box of a text: the note {has_note}, the ref. {has_ref}");
}

/// CONSTRUCTION WITH NOTHING SELECTED SWITCHES WHAT IS DRAWN NEXT, as the released button and its key X did: in a
/// sketch with nothing selected X is pressed - no tool comes into hand, the button of construction stands pressed in,
/// and the next line drawn is a construction aid. Reported behaviour: the mode switched, the button stood unlit.
#[test]
fn construction_with_nothing_selected_switches_what_is_drawn_next() {
    let mut driver = start("construction-mode");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let sketch = crate::sketch::open_sketch(&mut driver);
    driver.key(egui::Key::X).expect("X pressed");
    driver.settle().expect("settled");
    driver.calm_frames();
    let in_hand = driver.tool_in_hand();
    // the button of construction stands pressed in while what is drawn next is construction
    let name = driver.say(key!("tool-construction"));
    let lit = driver.bar_button(&name).is_some_and(|node| node.ticked == Some(Switched::On));
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    driver.take(&line).expect("taken");
    for at in [Point2 { x: 60.0, y: 40.0 }, Point2 { x: 90.0, y: 40.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a node");
    }
    driver.put_down().expect("put down");
    let last = driver
        .harness()
        .read(|read| read.doc().sketch(sketch).and_then(|held| held.entities.iter().last().map(|e| e.usage)))
        .flatten();
    driver.quit();
    assert!(
        in_hand.is_none() && lit && last == Some(qymcad_doc::EntityUse::Construction),
        "construction pressed with nothing selected: in hand {in_hand:?}, the button lit {lit}, the next line {last:?}"
    );
}

/// THE BARS NEVER FOLD: the bar of the path and the bar of the tools of the workbench carry no button that folds them;
/// the tree and the properties do - two buttons, not four.
#[test]
fn the_bars_never_fold() {
    let mut driver = start("bars-never-fold");
    Fixture::Block.build(&mut driver).expect("a block");
    let folds: Vec<egui::Rect> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref() == Some(egui_phosphor::regular::ARROWS_IN_SIMPLE))
        .filter_map(|node| node.bounds)
        .collect();
    driver.quit();
    assert!(folds.len() <= 2, "the panels that fold: {folds:?}");
}

/// THE STARTS OF A THREAD STAND LAST, under its roundings, as the released box laid them.
#[test]
fn the_starts_of_a_thread_stand_last() {
    let mut driver = start("thread-starts-last");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("taken");
    driver.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).expect("the side of the cylinder");
    driver.settle().expect("settled");
    let at = |driver: &Driver, words: &str| driver.widget(words).and_then(|node| node.bounds).map(|rect| rect.top());
    let starts = at(&driver, &driver.say(key!("cmd-starts")));
    let roundings = driver.say(key!("box-fillets"));
    let rounded = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .find(|node| node.label.as_deref().is_some_and(|label| label.ends_with(&roundings)))
        .and_then(|node| node.bounds)
        .map(|rect| rect.top());
    driver.quit();
    assert!(
        matches!((starts, rounded), (Some(s), Some(r)) if s > r),
        "the starts at {starts:?}, the roundings at {rounded:?}"
    );
}

/// CONSTRUCTION WITH CURVES SELECTED TURNS THEM, and only them: the line of the sketch selected and X pressed - the line
/// is a construction aid at once, nothing is left in hand, and the mode of what is drawn next stays as it was.
#[test]
fn construction_with_curves_selected_turns_them() {
    let mut driver = start("construction-selected");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let sketch = crate::sketch::open_sketch(&mut driver);
    let usage = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.doc().sketch(sketch).and_then(|held| held.entities.iter().next().map(|e| e.usage)))
            .flatten()
    };
    driver.select(&[Aim::OnCurve(Point2 { x: 5.0, y: 0.0 })]).expect("the line selected");
    driver.key(egui::Key::X).expect("X pressed");
    driver.settle().expect("settled");
    let turned = usage(&driver);
    let in_hand = driver.tool_in_hand();
    let name = driver.say(key!("tool-construction"));
    let lit = driver.bar_button(&name).is_some_and(|node| node.ticked == Some(Switched::On));
    driver.quit();
    assert!(
        turned == Some(qymcad_doc::EntityUse::Construction) && in_hand.is_none() && !lit,
        "the line selected and X: it is {turned:?}, in hand {in_hand:?}, the mode lit {lit}"
    );
}
