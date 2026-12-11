//! LEAVING A NEW SKETCH: a sketch opened and left with nothing drawn in it is taken back - no empty sketch stays in
//! the tree and no step of it in the history; one drawn in stays, and what was picked inside it is let go on leaving.
//! Each way out is checked: the Finish of the bar, Ctrl+Enter and Esc with no tool in hand.
//!
//! Reported behaviour: a sketch opened by mistake and left at once stayed in the tree, empty, and the lines picked in a
//! sketch stayed picked after it was left.

use qymcad_doc::{AnyId, ItemRef};
use qymcad_harness::{Driver, End, Fixture, ToolUse};
use qymcad_math::{Point2, Point3};
use qymcad_tool::{Aim, code};

use crate::start;

/// What is done in the sketch before it is left.
#[derive(Clone, Copy, Debug)]
enum InTheSketch {
    /// Nothing.
    Untouched,
    /// A line drawn, then picked by a click.
    LineDrawnAndPicked,
}

/// The way out of the sketch.
#[derive(Clone, Copy, Debug)]
enum WayOut {
    /// The Finish of the bar of the path.
    Finish,
    /// Ctrl+Enter.
    CtrlEnter,
    /// Esc, with no tool in hand.
    Esc,
}

/// What is open in the view.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Open {
    /// A sketch.
    Sketch,
    /// No sketch.
    Nothing,
}

/// What stands after the sketch is left.
#[derive(Clone, Debug, PartialEq)]
struct After {
    /// The sketches of the document.
    sketches: usize,
    /// The steps the history can undo.
    steps: usize,
    /// Whether a sketch is still open.
    open: Open,
    /// The records picked that live inside a sketch.
    picked_inside: usize,
}

/// The sketches of the document, the steps of its history and what is picked inside a sketch.
fn after(driver: &mut Driver) -> After {
    let open = if driver.view().expect("the view").sketch.is_some() { Open::Sketch } else { Open::Nothing };
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let picked_inside = read
                .selection()
                .items()
                .iter()
                .filter(|item| match item.item {
                    ItemRef::Record(AnyId::Sketch(_)) | ItemRef::Body(_) | ItemRef::Laid(_) => false,
                    ItemRef::Record(id) => doc.sketch_of(id).is_some(),
                })
                .count();
            After { sketches: doc.sketches().ids().count(), steps: read.names().undo.len(), open, picked_inside }
        })
        .expect("the program runs")
}

/// Leave the sketch open by `way`.
fn leave(driver: &mut Driver, way: WayOut) {
    match way {
        WayOut::Finish => driver.finish_open().expect("Finish pressed"),
        WayOut::CtrlEnter => {
            driver.put_down().expect("the tool put down");
            driver.key_with(egui::Key::Enter, egui::Modifiers::COMMAND).expect("Ctrl+Enter");
        }
        WayOut::Esc => {
            driver.put_down().expect("the tool put down");
            driver.escape().expect("Esc");
        }
    }
    driver.settle().expect("settled");
}

/// THE WAY OUT OF A NEW SKETCH, over what was done in it and each way out: a new part, a sketch opened on XZ, left
/// untouched - the sketch is gone and the history is as before it; a line drawn and picked - the sketch stays, one
/// step more, and nothing inside it is picked any more; Esc there only lets the picks go, the sketch stays open.
#[test]
fn a_new_sketch_left_untouched_is_taken_back_and_one_drawn_in_stays_with_its_picks_let_go() {
    for done in [InTheSketch::Untouched, InTheSketch::LineDrawnAndPicked] {
        for way in [WayOut::Finish, WayOut::CtrlEnter, WayOut::Esc] {
            let mut driver = start("sketch-withdrawn");
            Fixture::FirstPart.build(&mut driver).expect("a new part");
            driver.settle().expect("settled");
            let before = after(&mut driver);
            let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
            let xz = Aim::Space(Point3 { x: 15.0, y: 0.0, z: 15.0 });
            // a plane picked opens the sketch at once and puts the tool down: the sketch open is checked below
            let _opened = driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![xz], Vec::new()) });
            let _down = driver.put_down();
            driver.settle().expect("settled");
            let opened = driver.view().expect("the view").sketch.is_some();
            let mut picked = 0;
            if let InTheSketch::LineDrawnAndPicked = done {
                let line = driver.tool("sketch", code!("line")).expect("the line tool");
                let ends = vec![Aim::Sheet(Point2 { x: -20.0, y: 10.0 }), Aim::Sheet(Point2 { x: 20.0, y: 10.0 })];
                driver.use_tool(&ToolUse::drawn(line, ends)).expect("a line drawn");
                driver.clear_selection().expect("nothing selected");
                driver.click_aim(&Aim::Sheet(Point2 { x: 5.0, y: 10.0 })).expect("the line clicked");
                driver.settle().expect("settled");
                picked = after(&mut driver).picked_inside;
            }
            leave(&mut driver, way);
            let left = after(&mut driver);
            driver.quit();
            assert!(opened, "{done:?} {way:?}: a sketch opened on XZ");
            let expected = match done {
                InTheSketch::Untouched => before.clone(),
                InTheSketch::LineDrawnAndPicked => {
                    assert!(picked > 0, "{way:?}: the line picked in the sketch");
                    // Esc in a sketch drawn in lets the picks go and stays: only a sketch with nothing drawn is left
                    let open = if matches!(way, WayOut::Esc) { Open::Sketch } else { Open::Nothing };
                    After { sketches: before.sketches + 1, steps: before.steps + 1, open, picked_inside: 0 }
                }
            };
            assert_eq!(left, expected, "{done:?} {way:?}: before {before:?}");
        }
    }
}
