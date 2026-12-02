//! THE OTHER SKETCHES OF THE PART WHILE A SKETCH IS OPEN: hidden at first, so the sketch is drawn in alone; "Show
//! sketches" on the bar shows them as their own ticks say.

use qymcad_harness::{End, Fixture, ToolUse};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use crate::start;

/// A SKETCH OPEN STANDS ALONE UNTIL "SHOW SKETCHES" IS PRESSED: the rectangle's sketch on XY finished, a new sketch
/// opened on XZ - the view shows the open one alone; "Show sketches" pressed on the bar - the rectangle's sketch stands
/// too. Reported behaviour: in a sketch every other sketch whose tick was on stood in the way.
#[test]
fn a_sketch_open_stands_alone_until_show_sketches_is_pressed() {
    let mut driver = start("sketch-alone");
    Fixture::RectangleSketch.build(&mut driver).expect("the rectangle's sketch");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    let xz = Aim::Space(Point3 { x: 15.0, y: 0.0, z: 15.0 });
    // a plane picked opens the sketch at once and puts the tool down: the sketch open is what the check stands on
    let _opened = driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![xz], Vec::new()) });
    let _down = driver.put_down();
    driver.settle().expect("settled");
    let open = driver.view().expect("the view").sketch.is_some();
    let alone = crate::tree::sketches_shown(&mut driver).len();
    let switch = driver.say(key!("sk-show-sketches"));
    let pressed = driver.press_words(&switch);
    driver.settle().expect("settled");
    let both = crate::tree::sketches_shown(&mut driver).len();
    driver.quit();
    assert!(open, "a sketch open on XZ");
    assert_eq!(alone, 1, "the sketch open stands alone");
    assert!(pressed.is_ok() && both == 2, "\"Show sketches\" pressed ({pressed:?}): {both} sketches shown");
}
