//! What the ported checks of the Sketch share beyond the harness checks: an open sketch with nothing drawn in it, the
//! sketch read back as the document holds it, and the words said since a count.
//!

use qymcad_doc::SketchRec;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::{Phrase, Tone};
use qymcad_tool::Aim;

/// AN OPEN SKETCH ON XY WITH NOTHING DRAWN: the sketch of the line fixture, its line from (-20, 0) to (20, 0) clicked
/// at (10, 0) and deleted by the key, so a scene drawn on the X axis is tied to nothing it did not draw.
pub(crate) fn empty_sketch(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the line of the fixture clicked");
    driver.key(egui::Key::Delete).expect("the line of the fixture deleted");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
    driver
}

/// The open sketch as the document holds it now.
pub(crate) fn held_sketch(driver: &mut Driver) -> SketchRec {
    let sketch = super::open_sketch(driver);
    driver.harness().read(|read| read.doc().sketch(sketch).cloned()).flatten().expect("the sketch held")
}

/// How many times `phrase` was told in `tone` since the program had told `before` notices: its words alone, or after
/// the caption of the field a refusal stands at ("Font: ...").
pub(crate) fn told_times(driver: &Driver, before: u64, phrase: &Phrase, tone: Tone) -> usize {
    let words = driver.harness().say(phrase);
    let at_field = format!(": {words}");
    driver
        .harness()
        .told_since(before)
        .iter()
        .filter(|told| told.tone == tone && (told.words == words || told.words.ends_with(&at_field)))
        .count()
}

/// THE CORNER TOOL `tool` TAKEN WITH "ALL CORNERS" TICKED: a click on a shape then takes every corner of it.
pub(crate) fn every_corner(driver: &mut Driver, tool: qymcad_tool::Code) {
    let id = driver.tool("sketch", tool).expect("the corner tool");
    driver.take(&id).expect("taken");
    tick_all_corners(driver);
}

/// "All corners" ticked in the corner tool in hand.
pub(crate) fn tick_all_corners(driver: &mut Driver) {
    let all = qymcad_tool::SwitchIs {
        key: qymcad_tool::SwitchKey::of(qymcad_tool::code!("all-corners")),
        is: qymcad_tool::Lit::On,
    };
    driver.set_switch(&all).expect("All corners ticked");
}
