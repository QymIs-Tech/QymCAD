//! A SETUP OF THE MACHINING, made through the window as a person makes it: the copy of the block selected before
//! "Set up" is taken at once, Enter makes one setup of it as one step whose stock is the box of the copy grown by the
//! margins offered; then the stock and the zero stand in the view at rest, and a click on the stock reaches the copy
//! inside it. Esc with the tool in hand leaves the section as it was.

use qymcad_cam::{Margins, Stock};

use crate::machining::{cam_section, copy_item, same_span, selected};
use qymcad_harness::{Against, Driver, Fixture};
use qymcad_math::{Point3, Span3, tol};
use qymcad_tool::{Aim, code};

/// The block brought into the Machining, its copy on the table, nothing selected.
fn block_in_machining(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought into the Machining");
    assert_eq!(cam_section(&driver).parts().count(), 1, "GUARD: the block came in");
    driver
}

/// The copy of the block clicked on its top, and "Set up" run.
fn setup_on_the_copy(driver: &mut Driver) {
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the copy is selected");
    driver.settle().expect("the program comes to rest");
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("Set up");
    driver.settle().expect("the program comes to rest");
}

#[test]
fn the_copy_selected_before_setup_is_taken_at_once_and_enter_makes_one_setup_of_its_box_grown_by_the_margins() {
    let mut driver = block_in_machining("machining-setup-made");
    let before = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    setup_on_the_copy(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    let setups: Vec<_> = section.setups().collect();
    assert_eq!(setups.len(), 1, "one setup is made");
    let setup = setups[0].setup;
    let part = section.parts().next().expect("the part brought in");
    assert_eq!(setup.parts, vec![part.id], "the setup is of the copy selected");
    let Stock::AroundParts(margins) = setup.stock;
    assert_eq!(margins, Margins::DEFAULT, "the margins offered on a first setup");
    let qymcad_cam::PartExtent::Measured(extent) = part.part.extent else { panic!("the part is measured") };
    let laid = section.measured(setup).expect("the setup measures");
    let side = Margins::DEFAULT.side().mm;
    let wanted = Span3 {
        min: Point3 { x: extent.min.x - side, y: extent.min.y - side, z: extent.min.z },
        max: Point3 { x: extent.max.x + side, y: extent.max.y + side, z: extent.max.z + Margins::DEFAULT.top().mm },
    };
    assert!(
        same_span(Against { want: wanted, got: laid.stock }),
        "the stock {:?} is not the box of the copy grown: {wanted:?}",
        laid.stock
    );
    // the block stands with a corner at the origin, as high as it was extruded
    let block = qymcad_tool::kit::BLOCK;
    assert!(extent.min.distance(Point3::ORIGIN) <= tol::SAME_POINT.mm, "the copy stands at the origin: {extent:?}");
    assert!((extent.max.z - block.height).abs() <= tol::SAME_POINT.mm, "the copy is as high as the block: {extent:?}");
    // the stock and the zero stand in the view at rest: seen with nothing selected, as the picture before was taken
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let after = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    let apart = crate::pictures_apart(Against { want: &before, got: &after });
    assert!(apart > crate::SAME_SHARE, "the stock and the zero are not drawn: the picture differs in {apart}");
    // one step: undo takes the setup back, the part stays
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).setups().count(), 0, "undo leaves a setup");
    assert_eq!(cam_section(&driver).parts().count(), 1, "undo took the part out with the setup");
}

#[test]
fn a_click_on_the_stock_of_a_setup_reaches_the_copy_inside_it() {
    let mut driver = block_in_machining("machining-setup-through");
    setup_on_the_copy(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).setups().count(), 1, "GUARD: the setup is made");
    driver.clear_selection().expect("nothing selected");
    // the top of the block lies a millimetre under the top of the stock: a click there meets the stock first
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("a click on the top of the block");
    driver.settle().expect("the program comes to rest");
    let picked = selected(&driver);
    let copy = copy_item(cam_section(&driver).parts().next().expect("the part").id);
    assert_eq!(picked, vec![copy], "the click did not reach the copy through the stock");
}

#[test]
fn esc_with_the_setup_in_hand_leaves_the_section_as_it_was() {
    let mut driver = block_in_machining("machining-setup-esc");
    let was = cam_section(&driver);
    setup_on_the_copy(&mut driver);
    driver.escape().expect("Esc");
    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver), was, "Esc changed the section");
}

/// A COPY IS SELECTED BY A CLICK WHERE THE PART STOOD IN AN ASSEMBLY: the block of an assembly brought into the
/// Machining, worked in at the assembly, a click on its copy selects the copy, as it does for a part alone, so a setup
/// takes it.
#[test]
fn a_click_on_the_copy_of_a_part_of_an_assembly_selects_the_copy() {
    let mut driver = crate::start("machining-setup-assembly");
    Fixture::BlockInAssembly.build(&mut driver).expect("a block in an assembly");
    qymcad_harness::machining_on(&mut driver).expect("the Machining is ticked on");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the block is brought in");
    assert_eq!(cam_section(&driver).parts().count(), 1, "GUARD: the block came in");
    driver.click_aim(&top).expect("a click on the copy");
    driver.settle().expect("the program comes to rest");
    let picked = selected(&driver);
    let copy = copy_item(cam_section(&driver).parts().next().expect("the part").id);
    assert_eq!(picked, vec![copy], "the click did not select the copy");
}

/// THE COPY OF A PART PLACED OFF THE ORIGIN OF AN ASSEMBLY STANDS WHERE THE PART STOOD: the second of two blocks of an
/// assembly, 60 mm along X, brought into the Machining; a click on its top where it stood in the CAD selects its copy,
/// and its copy measures where the block stood.
#[test]
fn the_copy_of_a_part_placed_along_an_assembly_stands_where_the_part_stood() {
    let mut driver = crate::start("machining-setup-placed");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    qymcad_harness::machining_on(&mut driver).expect("the Machining is ticked on");
    let second = Aim::Face(Point3 { x: 80.0, y: 15.0, z: 10.0 });
    qymcad_harness::bring_in_at(&mut driver, &second).expect("the second block is brought in");
    let section = cam_section(&driver);
    let part = section.parts().next().expect("GUARD: the second block came in");
    let qymcad_cam::PartExtent::Measured(extent) = part.part.extent else { panic!("the part is measured") };
    assert!(
        (extent.min.x - 60.0).abs() <= tol::SAME_POINT.mm,
        "the copy is measured where the block stood: {extent:?}"
    );
    let laid =
        driver.view().expect("the view").scene.item(copy_item(part.id)).and_then(qymcad_scene::SceneItem::full_bounds);
    let laid = laid.expect("the copy is laid");
    assert!((laid.min.x - 60.0).abs() <= tol::SAME_POINT.mm, "the copy is drawn where the block stood: {laid:?}");
    driver.click_aim(&second).expect("a click on the copy");
    driver.settle().expect("the program comes to rest");
    let picked = selected(&driver);
    assert_eq!(picked, vec![copy_item(part.id)]);
}

/// THE MARGINS TYPED AND THE ZERO CHOSEN ARE THE SETUP'S: on the copy of the block, the side margin typed 5 and the top
/// margin 3, the zero chosen at the middle of the top, Enter - the setup keeps those margins and that zero, and its
/// stock is the box of the copy grown by them. What the contract measures by records alone is measured here by values.
#[test]
fn the_margins_typed_and_the_zero_chosen_make_the_setup() {
    let mut driver = block_in_machining("machining-setup-typed");
    setup_on_the_copy(&mut driver);
    let side = qymcad_tool::FieldKey::new("side").expect("a code");
    let top = qymcad_tool::FieldKey::new("top").expect("a code");
    driver.type_field(&side, "5").expect("the side margin typed");
    driver.type_field(&top, "3").expect("the top margin typed");
    let middle = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::new("zero").expect("a code"),
        choice: qymcad_tool::ChoiceKey::new("top-centre").expect("a code"),
    };
    driver.set_mode(&middle).expect("the zero at the middle of the top");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    let setup = section.setups().next().expect("one setup is made").setup;
    let Stock::AroundParts(margins) = setup.stock;
    assert!((margins.side().mm - 5.0).abs() <= tol::SAME_POINT.mm, "the side margin typed: {margins:?}");
    assert!((margins.top().mm - 3.0).abs() <= tol::SAME_POINT.mm, "the top margin typed: {margins:?}");
    assert_eq!(setup.zero, qymcad_cam::ZeroAt::TopCentre, "the zero chosen");
    let part = section.parts().next().expect("the part");
    let qymcad_cam::PartExtent::Measured(extent) = part.part.extent else { panic!("the part is measured") };
    let laid = section.measured(setup).expect("the setup measures");
    let wanted = Span3 {
        min: Point3 { x: extent.min.x - 5.0, y: extent.min.y - 5.0, z: extent.min.z },
        max: Point3 { x: extent.max.x + 5.0, y: extent.max.y + 5.0, z: extent.max.z + 3.0 },
    };
    assert!(same_span(Against { want: wanted, got: laid.stock }), "the stock {:?}, wanted {wanted:?}", laid.stock);
    let middle_top = Point3 { z: wanted.max.z, ..wanted.centre() };
    assert!(
        laid.zero.distance(middle_top) <= tol::SAME_POINT.mm,
        "the zero {:?} is off the middle of the top",
        laid.zero
    );
}
