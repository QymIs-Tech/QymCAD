//! THE FACES AND EDGES OF A COPY ARE PICKED ONE BY ONE in the Machining, as those of a body of the CAD are: with
//! nothing in hand, a click on the top of the copy of the block selects that face of the copy - by the very name the
//! face of the block has in the CAD, which the copy carries - and lights it; a click on an edge selects the edge of the
//! copy; a click on the table takes the table whole. An element of a copy brought in again that the new copy no longer
//! has is let go of.

use qymcad_doc::{ElementOf, ItemRef, TopoKind};
use qymcad_harness::{Against, Driver, Fixture};
use qymcad_math::Point3;
use qymcad_select::Picked;
use qymcad_tool::Aim;

use crate::machining::{cam_section, copy_item, press_part_entry};

/// The things the selection holds now.
fn picked(driver: &Driver) -> Vec<Picked> {
    driver.harness().read(|read| read.selection().items().to_vec()).expect("the program runs")
}

/// The block built, its top clicked in the CAD - the face name it has there - then brought into the Machining.
struct BroughtIn {
    driver: Driver,
    top_in_cad: Picked,
}

/// The block built and brought into the Machining, the name of its top in the CAD kept.
fn block_brought_in(name: &str) -> BroughtIn {
    let mut driver = crate::start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    driver.click_aim(&top).expect("the top of the block clicked in the CAD");
    driver.settle().expect("the program comes to rest");
    let top_in_cad = picked(&driver).first().copied().expect("GUARD: the top of the block is selected in the CAD");
    assert!(top_in_cad.sub.is_some(), "GUARD: a face is selected in the CAD, not the body");
    qymcad_harness::machining_on(&mut driver).expect("the Machining is ticked on");
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the block is brought in");
    assert_eq!(cam_section(&driver).parts().count(), 1, "GUARD: the block came in");
    BroughtIn { driver, top_in_cad }
}

#[test]
fn a_click_on_the_top_of_a_copy_selects_its_face_by_the_name_of_the_face_of_the_block_and_lights_it() {
    let BroughtIn { mut driver, top_in_cad } = block_brought_in("machining-pick-face");
    let copy = copy_item(cam_section(&driver).parts().next().expect("the part").id);
    let before = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the top of the copy clicked");
    driver.settle().expect("the program comes to rest");
    let now = picked(&driver);
    assert_eq!(now.len(), 1, "one thing is selected: {now:?}");
    let face = now[0];
    assert_eq!(face.item, copy, "the click selected another thing than the copy");
    let sub = face.sub.expect("the click selected the copy whole, not its face");
    assert_eq!(sub.kind(), TopoKind::Face);
    let ItemRef::Laid(laid) = copy else { panic!("a copy is laid") };
    assert_eq!(sub.of(), ElementOf::Laid(laid), "the face is not of the copy");
    let cad_name = top_in_cad.sub.expect("a face").name();
    assert_eq!(sub.name(), cad_name, "the face of the copy is not named as the face of the block");
    // the face selected is lit: the picture moves away from the one with nothing selected
    let after = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    let apart = crate::pictures_apart(Against { want: &before, got: &after });
    assert!(apart > crate::SAME_SHARE, "the face selected is not lit: the picture differs in {apart}");
}

#[test]
fn a_click_on_an_edge_of_a_copy_selects_the_edge_and_a_click_on_the_table_takes_it_whole() {
    let BroughtIn { mut driver, .. } = block_brought_in("machining-pick-edge");
    let copy = copy_item(cam_section(&driver).parts().next().expect("the part").id);
    // the front edge of the top of the block, at its middle
    let block = qymcad_tool::kit::BLOCK;
    driver.click_aim(&Aim::Edge(Point3 { x: block.width / 2.0, y: 0.0, z: block.height })).expect("an edge clicked");
    driver.settle().expect("the program comes to rest");
    let now = picked(&driver);
    assert_eq!(now.iter().map(|picked| picked.item).collect::<Vec<_>>(), vec![copy], "the edge is of the copy");
    let sub = now[0].sub.expect("the click selected the copy whole, not its edge");
    assert_eq!(sub.kind(), TopoKind::Edge, "the click selected another element than an edge");
    // the table, 3 mm past the right side of the block: what a workbench lays without elements is taken whole
    driver.clear_selection().expect("nothing selected");
    driver
        .click_aim(&Aim::Face(Point3 { x: block.width + 3.0, y: block.depth / 2.0, z: 0.0 }))
        .expect("the table clicked");
    driver.settle().expect("the program comes to rest");
    let now = picked(&driver);
    assert_eq!(now.len(), 1, "one thing is selected: {now:?}");
    assert!(matches!(now[0].item, ItemRef::Laid(_)) && now[0].item != copy, "the click did not take the table");
    assert_eq!(now[0].sub, None, "the table is taken by a face, not whole");
}

/// AN ELEMENT OF A COPY BROUGHT IN AGAIN STAYS SELECTED WHILE THE NEW COPY HAS IT, AND IS LET GO OF WHEN IT HAS NOT:
/// the block drilled through brought in, then the hole deleted in the CAD - the copy keeps the part as it came in; the
/// part brought in again from its row of the plan and the step taken back; the top of the copy and the rim of its hole
/// selected, and the step made again. The top
/// stays selected, through the frames the new copy is drawn in as well; the rim is let go of, gone with the hole - a
/// pick of it would stand invisible, acted on by nothing.
#[test]
fn an_element_of_a_copy_brought_in_again_stays_selected_while_the_copy_has_it_and_is_let_go_of_when_not() {
    let mut driver = crate::start("machining-pick-let-go");
    Fixture::BlockWithHole.build(&mut driver).expect("the block drilled through");
    let block = qymcad_tool::kit::BLOCK;
    qymcad_harness::machining_on(&mut driver).expect("the Machining is ticked on");
    // the top off the hole: the hole, 20 across, stands at the middle of the top
    let top = Aim::Face(Point3 { x: 4.0, y: 4.0, z: block.height });
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the block is brought in");
    qymcad_harness::press_machining(&mut driver).expect("the CAD worked in");
    let hole = driver.last_node(Some(qymcad_doc::FeatureCode::Hole)).expect("the hole");
    driver.select_row(hole).expect("the row of the hole selected");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.press(qymcad_phrase::key!("confirm-yes")).expect("the question answered yes");
    driver.settle().expect("the program comes to rest");
    assert!(driver.last_node(Some(qymcad_doc::FeatureCode::Hole)).is_err(), "GUARD: the hole is deleted");
    qymcad_harness::press_machining(&mut driver).expect("the Machining worked in");
    // the menu of the row selects the part alone, so the picks are made once the step is taken back and come under it
    // again by the redo
    press_part_entry(&mut driver, qymcad_phrase::key!("cam-reimport-hint"));
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    // the rim of the hole on the top of the copy, at its right
    let rim = Aim::Edge(Point3 { x: block.width / 2.0 + 10.0, y: block.depth / 2.0, z: block.height });
    driver.select(&[top, rim]).expect("the top and the rim of the hole of the copy selected");
    driver.settle().expect("the program comes to rest");
    let held = |driver: &Driver, kind: TopoKind| {
        picked(driver).iter().filter_map(|one| one.sub).filter(|sub| sub.kind() == kind).map(|sub| sub.name()).collect()
    };
    let faces: Vec<_> = held(&driver, TopoKind::Face);
    assert_eq!(faces.len(), 1, "GUARD: the top of the copy is selected: {:?}", picked(&driver));
    assert_eq!(held(&driver, TopoKind::Edge).len(), 1, "GUARD: the rim of the hole is selected: {:?}", picked(&driver));
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(held(&driver, TopoKind::Face), faces, "the top the copy still has is let go of");
    assert_eq!(held(&driver, TopoKind::Edge), Vec::new(), "the rim of a hole the copy no longer has is still selected");
    driver.quit();
}
