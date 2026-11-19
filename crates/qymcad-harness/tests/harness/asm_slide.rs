//! THE AXIS A SLIDER SLIDES ALONG is chosen on the bar of the joint:
//! the choice stands beside the kind while the kind is a slider, and the joint made keeps the axis chosen.

use qymcad_doc::Axis3;
use qymcad_harness::{Fixture, ToolUse};
use qymcad_phrase::key;
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use crate::assembly::{FIRST_TOP, SECOND_TOP};
use crate::{ToolBar, start};

/// A SLIDER TAKES THE AXIS IT SLIDES ALONG ON ITS BAR: the joint taken on the two blocks, the rigid kind it opens on
/// shows no axis to slide along; the slider chosen shows "Slide" on the bar; the two tops clicked with "along X"
/// chosen, the joint made slides along X.
#[test]
fn a_slider_takes_the_axis_it_slides_along_on_its_bar() {
    let mut driver = start("asm-slide-axis");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("assembly", code!("joint")).expect("the joint");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    let bar = ToolBar { head: driver.say(key!("jt-joint-btn")) };
    let slide = driver.say(key!("j-slide"));
    let on_rigid = bar.shows(&driver, &slide);
    let kind = |choice| ModeIs { group: ModeKey::of(code!("kind")), choice };
    driver.set_mode(&kind(ChoiceKey::of(code!("slider")))).expect("the slider");
    driver.settle().expect("settled");
    let on_slider = bar.shows(&driver, &slide);
    driver.put_down().expect("put down");
    let using = ToolUse {
        modes: vec![
            kind(ChoiceKey::of(code!("slider"))),
            ModeIs { group: ModeKey::of(code!("slide")), choice: ChoiceKey::of(code!("x")) },
        ],
        ..ToolUse::of(tool, vec![Aim::Face(FIRST_TOP), Aim::Face(SECOND_TOP)], Vec::new())
    };
    driver.use_tool(&using).expect("the slider is made");
    driver.put_down().expect("the slider is put down");
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|j| j.slide)).flatten();
    driver.quit();
    assert!(!on_rigid, "a rigid joint shows an axis to slide along: {slide:?}");
    assert!(on_slider, "the slider shows no axis to slide along: {slide:?}");
    assert_eq!(made, Some(Axis3::X), "the slider made along X slides along {made:?}");
}
