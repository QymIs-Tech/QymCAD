//! THE PROJECTION BY HAND: what a click of the projection tool lays in the sketch.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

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

/// What the open sketch holds of its projections: how many curves they laid, and the use of each.
fn projected(driver: &mut Driver) -> Vec<qymcad_doc::EntityUse> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let curves = held.projections.iter().flat_map(|p| p.curves.iter().map(|c| c.entity));
            Some(curves.filter_map(|id| held.entities.get(id).map(|e| e.usage)).collect())
        })
        .flatten()
        .unwrap_or_default()
}

/// A FACE OF THE BODY PICKED IN 3D HAS ITS OUTLINE PROJECTED: a sketch on XY under a block, the projection tool in
/// "face contour" with "Pick in 3D" ticked, the top of the block clicked in the space shown - its four sides stand in
/// the sketch as construction linked to the block. Reported behaviour: only the face the sketch stood on could be
/// projected, and nothing of a body could be picked turned.
#[test]
fn a_face_of_the_body_picked_in_3d_has_its_outline_projected() {
    let mut driver = start("project-face-in-3d");
    Fixture::Block.build(&mut driver).expect("a block");
    let sketch = driver.tool("part", code!("sketch")).expect("the sketch tool");
    let xy = Aim::Space(qymcad_math::Point3 { x: 15.0, y: -15.0, z: 0.0 });
    // a plane picked opens the sketch at once and puts the tool down, so the tool answers it was not taken to the end:
    // the sketch open is what the step stands on, asserted below
    let _opened = driver.use_tool(&qymcad_harness::ToolUse {
        end: qymcad_harness::End::InHand,
        ..qymcad_harness::ToolUse::of(sketch, vec![xy], Vec::new())
    });
    let _down = driver.put_down();
    assert!(driver.view().expect("the view").sketch.is_some(), "a sketch open on XY");
    let tool = driver.tool("sketch", code!("project")).expect("the projection");
    driver.take(&tool).expect("taken");
    let outline =
        ModeIs { group: ModeKey::of(code!("source")), choice: ChoiceKey::new("face-outline").expect("a choice") };
    driver.set_mode(&outline).expect("face contour");
    let in_space = SwitchIs { key: SwitchKey::new("pick-in-space").expect("a switch code"), is: Lit::On };
    driver.set_switch(&in_space).expect("Pick in 3D");
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the top of the block clicked");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let laid = projected(&mut driver);
    driver.quit();
    assert!(
        laid.len() == 4 && laid.iter().all(|u| *u == qymcad_doc::EntityUse::Construction),
        "the top of the block projected as construction: {laid:?}"
    );
}

/// AN EDGE PROJECTED UNLINKED IS PLAIN GEOMETRY: a sketch on the top of a block, the projection tool with "As
/// construction, linked" unticked, the near edge clicked and Enter - one line of geometry laid once.
#[test]
fn an_edge_projected_unlinked_is_plain_geometry() {
    let mut driver = start("project-plain");
    Fixture::SketchOnBlockTop.build(&mut driver).expect("a sketch on the top of a block");
    let tool = driver.tool("sketch", code!("project")).expect("the projection");
    driver.take(&tool).expect("taken");
    let linked = SwitchIs { key: SwitchKey::new("linked-construction").expect("a switch code"), is: Lit::Off };
    driver.set_switch(&linked).expect("unlinked");
    driver.click_aim(&Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 })).expect("the near edge");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let laid = projected(&mut driver);
    driver.quit();
    assert_eq!(laid, vec![qymcad_doc::EntityUse::Geometry], "the edge laid as plain geometry");
}
