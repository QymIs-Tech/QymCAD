//! THE PROJECTION BY HAND: what a click of the projection tool lays in the sketch.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use super::open_sketch;
use crate::start;

/// The number of curves of the open sketch.
fn curves(driver: &mut Driver) -> usize {
    let sketch = open_sketch(driver);
    driver.harness().read(|read| read.doc().sketch(sketch).map_or(0, |held| held.entities.iter().count())).unwrap_or(0)
}

/// "FACE CONTOUR" PROJECTS THE FACE THE SKETCH STANDS ON AT A CLICK: a sketch on the top of a block, the projection
/// tool in "face contour", one click on the face - the four sides of the top stand in the sketch. The released tool
/// projected the contour on the click (`project_clicked_edge`). Reported behaviour: every click was refused with "face
/// contour is for a sketch on a face", the sketch standing on a face.
#[test]
fn face_contour_projects_the_face_the_sketch_stands_on_at_a_click() {
    let mut driver = start("project-face-contour");
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the top of a block");
    let before = curves(&mut driver);
    let tool = driver.tool("sketch", code!("project")).expect("the projection");
    driver.take(&tool).expect("taken");
    let outline =
        ModeIs { group: ModeKey::of(code!("source")), choice: ChoiceKey::new("face-outline").expect("a choice") };
    driver.set_mode(&outline).expect("face contour");
    driver.click_aim(&Aim::Sheet(Point2 { x: 5.0, y: 5.0 })).expect("the face clicked");
    driver.settle().expect("settled");
    // the tool put down: what stays is what the click laid, not the preview of the pending revision
    driver.put_down().expect("put down");
    let after = curves(&mut driver);
    driver.quit();
    assert_eq!(after, before + 4, "the top of the block projected by the click");
}
