//! A SETUP OF THE MACHINING, made through the window as a person makes it: the copy of the block selected before
//! "Set up" is taken at once, Enter makes one setup of it as one step whose stock is the box of the copy grown by the
//! margins offered; then the stock and the zero stand in the view at rest, and a click on the stock reaches the copy
//! inside it. Esc with the tool in hand leaves the section as it was.

use qymcad_cam::{Along, Margins};

use crate::machining::{cam_section, copy_item, same_span};
use crate::selected;
use qymcad_harness::{Against, Driver, Fixture};
use qymcad_math::{Point2, Point3, Span3, tol};
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

/// The block brought into the Machining, its copy on the table, nothing selected.
fn block_in_machining(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought into the Machining");
    assert_eq!(cam_section(&driver).parts().count(), 1, "GUARD: the block came in");
    driver
}

/// The copy of the block clicked on its top - that face of the copy selected - and "Set up" run: the setup takes the
/// copy the face is of.
fn setup_on_the_copy(driver: &mut Driver) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = qymcad_harness::RunOn { aim: &top, command: code!("setup"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("the command run on the top of the copy");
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
    let margins = setup.stock.margins().expect("a stock grown by margins");
    assert_eq!(margins, Margins::DEFAULT, "the margins offered on a first setup");
    let extent = part.part.extent;
    let laid = section.measured(setup).expect("the setup measures");
    let side = Margins::DEFAULT.side().mm;
    let wanted = Span3 {
        min: Point3 { x: extent.min.x - side, y: extent.min.y - side, z: extent.min.z },
        max: Point3 { x: extent.max.x + side, y: extent.max.y + side, z: extent.max.z + Margins::DEFAULT.top().mm },
    };
    assert!(
        same_span(Against { want: wanted, got: crate::machining::stock_of(laid) }),
        "the stock {:?} is not the box of the copy grown: {wanted:?}",
        crate::machining::stock_of(laid)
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

/// How far the box of a tool stands from what it holds at most, points: beside it, never in a corner of the view.
const BOX_BESIDE: f32 = 250.0;

/// THE BOX OF "SET UP" STANDS BY THE COPY IT HOLDS WHOLE, clicked on its top face in the view, as the box of a tool of
/// the CAD stands by the body it holds.
/// Reported behaviour: the box of the setup went to the corner of the view, far from the cylinder it was set up on.
#[test]
fn the_box_of_set_up_stands_beside_the_copy_it_holds() {
    let mut driver = block_in_machining("machining-setup-box-beside");
    let section = cam_section(&driver);
    let part = section.parts().next().expect("the part brought in");
    setup_on_the_copy(&mut driver);
    let extent = part.part.extent;
    let camera = driver.view().expect("the view").camera;
    let corners: Vec<egui::Pos2> =
        extent.corners().iter().map(|corner| qymcad_ui::pos_of(camera.project(*corner).screen)).collect();
    let copy = egui::Rect::from_points(&corners);
    let caption = driver.say(qymcad_phrase::key!("cam-setup-side"));
    let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds).expect("the field of the margin");
    driver.quit();
    assert!(
        copy.expand(BOX_BESIDE).intersects(field),
        "the box stands at {field:?}, away from the copy on the screen at {copy:?}"
    );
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
/// Machining, worked in at the assembly, a click on the top of its copy selects that face of the copy, as it does for a
/// part alone, so a setup takes the copy.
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
/// assembly, 60 mm along X, brought into the Machining; a click on its top where it stood in the CAD selects a face of
/// its copy, and its copy measures where the block stood.
#[test]
fn the_copy_of_a_part_placed_along_an_assembly_stands_where_the_part_stood() {
    let mut driver = crate::start("machining-setup-placed");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    qymcad_harness::machining_on(&mut driver).expect("the Machining is ticked on");
    let second = Aim::Face(Point3 { x: 80.0, y: 15.0, z: 10.0 });
    qymcad_harness::bring_in_at(&mut driver, &second).expect("the second block is brought in");
    let section = cam_section(&driver);
    let part = section.parts().next().expect("GUARD: the second block came in");
    let extent = part.part.extent;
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
/// margin 3, the ball of the middle of the top of the stock clicked, Enter - the setup keeps those margins and that
/// zero, and its stock is the box of the copy grown by them. What the contract measures by records alone is measured
/// here by values.
#[test]
fn the_margins_typed_and_the_zero_chosen_make_the_setup() {
    let mut driver = block_in_machining("machining-setup-typed");
    setup_on_the_copy(&mut driver);
    let side = qymcad_tool::FieldKey::new("side").expect("a code");
    let top = qymcad_tool::FieldKey::new("top").expect("a code");
    driver.type_field(&side, "5").expect("the side margin typed");
    driver.type_field(&top, "3").expect("the top margin typed");
    let ball = Aim::Handle {
        handle: qymcad_tool::HandleKey::new("zero-middle-middle-most").expect("a code"),
        near: Point3 { x: 20.0, y: 15.0, z: 13.0 },
    };
    driver.click_aim(&ball).expect("the ball of the middle of the top clicked");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    let setup = section.setups().next().expect("one setup is made").setup;
    let margins = setup.stock.margins().expect("a stock grown by margins");
    assert!((margins.side().mm - 5.0).abs() <= tol::SAME_POINT.mm, "the side margin typed: {margins:?}");
    assert!((margins.top().mm - 3.0).abs() <= tol::SAME_POINT.mm, "the top margin typed: {margins:?}");
    let middle_of_top = qymcad_cam::BoxPoint { x: Along::Middle, y: Along::Middle, z: Along::Most };
    assert_eq!(setup.zero, qymcad_cam::ZeroAt::Stock(middle_of_top), "the zero chosen");
    let part = section.parts().next().expect("the part");
    let extent = part.part.extent;
    let laid = section.measured(setup).expect("the setup measures");
    let wanted = Span3 {
        min: Point3 { x: extent.min.x - 5.0, y: extent.min.y - 5.0, z: extent.min.z },
        max: Point3 { x: extent.max.x + 5.0, y: extent.max.y + 5.0, z: extent.max.z + 3.0 },
    };
    assert!(
        same_span(Against { want: wanted, got: crate::machining::stock_of(laid) }),
        "the stock {:?}, wanted {wanted:?}",
        crate::machining::stock_of(laid)
    );
    let middle_top = Point3 { z: wanted.max.z, ..wanted.centre() };
    assert!(
        laid.zero.distance(middle_top) <= tol::SAME_POINT.mm,
        "the zero {:?} is off the middle of the top",
        laid.zero
    );
}

/// Where the row of the plan showing `words` stands.
fn plan_row(driver: &Driver, words: &str) -> egui::Pos2 {
    let row = driver.widget(words).and_then(|node| node.bounds);
    row.unwrap_or_else(|| panic!("the plan shows a row {words}")).center()
}

/// A SETUP IS REOPENED FROM ITS ROW OF THE PLAN AND CHANGED AS ONE STEP, AND ITS MENU TAKES IT OUT: the setup of the
/// block made, its row double-clicked - "Set up" in hand on it, its side margin of 2 in its field; 7 typed and Enter -
/// the one setup has the side margin 7, one step, which undo takes back to 2; "Delete" of its row takes it out, the
/// part stays, and undo brings it back.
#[test]
fn a_setup_is_reopened_from_its_row_changed_in_one_step_and_taken_out_by_its_menu() {
    let mut driver = block_in_machining("machining-setup-reopened");
    setup_on_the_copy(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let setup = cam_section(&driver).setups().next().expect("GUARD: the setup is made").id;
    let side_of = |driver: &Driver| {
        let section = cam_section(driver);
        let stock = section.setup(setup).expect("the setup stands").stock;
        stock.margins().expect("a stock grown by margins").side().mm
    };
    let words = qymcad_harness::plan_row_words(&driver, qymcad_phrase::key!("cam-plan-setup-row"), 1);
    let row = plan_row(&driver, &words);
    driver.double_click(row).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let held = driver.harness().held(|tool| tool.spec.id.tool.as_str().to_owned()).expect("a tool in hand");
    assert_eq!(held, "setup", "the double click did not reopen the setup");
    let side = qymcad_tool::FieldKey::new("side").expect("a code");
    driver.type_field(&side, "7").expect("the side margin typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).setups().count(), 1, "the setup reopened was made again, not changed");
    assert!((side_of(&driver) - 7.0).abs() <= tol::SAME_POINT.mm, "the side margin is not changed");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!((side_of(&driver) - 2.0).abs() <= tol::SAME_POINT.mm, "undo did not take the change back in one step");
    crate::row_deleted(&mut driver, &words);
    assert_eq!(cam_section(&driver).setups().count(), 0, "the menu left the setup");
    assert_eq!(cam_section(&driver).parts().count(), 1, "the menu took the part out with the setup");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).setups().count(), 1, "undo did not bring the setup back");
}

/// A SETUP TAKEN OUT WHILE "SET UP" IS OPEN ON IT PUTS THE TOOL DOWN: the setup reopened by its row, then deleted by
/// its menu - the tool is in hand no more, as a tool open on a record of the document is put down when the record
/// goes.
#[test]
fn a_setup_taken_out_while_set_up_is_open_on_it_puts_the_tool_down() {
    let mut driver = block_in_machining("machining-setup-gone");
    setup_on_the_copy(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let words = qymcad_harness::plan_row_words(&driver, qymcad_phrase::key!("cam-plan-setup-row"), 1);
    driver.double_click(plan_row(&driver, &words)).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    assert!(driver.harness().held(|_| ()).is_some(), "GUARD: the setup is reopened");
    crate::row_deleted(&mut driver, &words);
    assert_eq!(cam_section(&driver).setups().count(), 0, "GUARD: the menu took the setup out");
    assert!(driver.harness().held(|_| ()).is_none(), "the tool stays open on a setup taken out");
}

/// TWO FACES OF ONE COPY SELECTED BEFORE "SET UP" ARE ONE PART: the top and the front of the copy of the block
/// selected, "Set up" run - its bar counts one thing taken, the copy, not two faces of it.
#[test]
fn two_faces_of_one_copy_selected_before_setup_are_taken_as_the_one_copy() {
    let mut driver = block_in_machining("machining-setup-two-faces");
    let block = qymcad_tool::kit::BLOCK;
    let front = Aim::Face(Point3 { x: block.width / 2.0, y: 0.0, z: block.height / 2.0 });
    driver.select(&[Aim::Face(block.top()), front]).expect("the top and the front of the copy selected");
    driver.settle().expect("the program comes to rest");
    let held = driver.harness().read(|read| read.selection().items().len()).expect("the program runs");
    assert_eq!(held, 2, "GUARD: two faces of the copy are selected");
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("Set up");
    driver.settle().expect("the program comes to rest");
    let count = |n: usize| {
        let phrase =
            qymcad_phrase::Phrase::new(qymcad_phrase::key!("opt-selected-n")).with("n", qymcad_phrase::Arg::count(n));
        driver.harness().say(&phrase)
    };
    assert!(!driver.widgets(&count(1)).is_empty(), "the bar does not count the one copy taken");
    assert!(driver.widgets(&count(2)).is_empty(), "the bar counts two faces of one copy as two things taken");
    driver.quit();
}

/// The first setup reopened from its row and turned over, "Turned over" chosen, Enter; the words of the row.
pub(crate) fn turned_over(driver: &mut Driver) -> String {
    let row = turned_in_hand(driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    row
}

/// The first setup reopened from its row, "Turned over" chosen for its part and not applied; the words of the row.
fn turned_in_hand(driver: &mut Driver) -> String {
    let row = qymcad_harness::plan_row_words(driver, qymcad_phrase::key!("cam-plan-setup-row"), 1);
    driver.double_click_words(&row).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let from = ModeKey::of(code!("from"));
    let bottom = ModeIs { group: from, choice: ChoiceKey::of(code!("bottom")) };
    driver.set_mode(&bottom).expect("the bottom chosen on the bar");
    driver.settle().expect("the program comes to rest");
    row
}

/// A SETUP TURNED OVER CUTS FROM THE BOTTOM, from the click: the setup of the block reopened from its row, "Turned
/// over" chosen for its part, Enter - the setup cuts from the bottom, its zero on the bottom of the stock; reopened
/// again it stands on the bottom.
#[test]
fn a_setup_turned_over_cuts_from_the_bottom_its_zero_on_the_bottom_of_the_stock() {
    let mut driver = crate::start("machining-setup-turned-over");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let row = turned_over(&mut driver);
    let from = ModeKey::of(code!("from"));
    let section = cam_section(&driver);
    let setup = section.setups().next().map(|entry| entry.setup.clone()).expect("the setup");
    let laid = section.measured(&setup).expect("it measures");
    driver.double_click_words(&row).expect("the row of the setup double-clicked again");
    driver.settle().expect("the program comes to rest");
    let stands = driver.harness().held(|tool| tool.state.choice(&from).cloned()).flatten();
    driver.quit();
    assert_eq!(setup.side, qymcad_cam::SetupSide::Bottom, "the setup does not cut from the bottom");
    assert!(
        (laid.zero.z - crate::machining::stock_of(laid).min.z).abs() <= tol::SAME_POINT.mm,
        "the zero is not on the bottom: {laid:?}"
    );
    assert_eq!(stands, Some(ChoiceKey::of(code!("bottom"))), "the setup reopened does not stand on it");
}

/// How the part lies in the view: which of its faces is the upper one on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lies {
    /// As in the CAD, its top up.
    TopUp,
    /// Turned over, its bottom up.
    BottomUp,
}

/// How the block lies in the view.
fn lies(driver: &mut Driver) -> Lies {
    let camera = driver.view().expect("the view").camera;
    let seen = |z: f64| camera.project(Point3 { x: 20.0, y: 15.0, z }).screen.y;
    if seen(qymcad_tool::kit::BLOCK.height) < seen(0.0) { Lies::TopUp } else { Lies::BottomUp }
}

/// Whether the one table laid stands against the top of the block, where parts turned over lie on it.
fn table_on_top(driver: &mut Driver) -> bool {
    let spans: Vec<_> = crate::machining::laid(driver).laid.iter().map(|one| one.whole).collect();
    spans.len() == 2 && spans.iter().any(|span| span.min.z >= qymcad_tool::kit::BLOCK.height - tol::SAME_POINT.mm)
}

/// A SETUP TURNED OVER LAYS ITS PART ON THE TABLE BOTTOM UP. Reported behaviour: parts cut from the bottom stood as
/// in the CAD, with no table, and the cutter came through where the table stands. The block set up, its setup turned
/// over, before Enter and after it: the bottom of the block is the upper face on the screen, the table against its
/// top; a contour is cut by a click on that face with the view never turned; the CAD shows the block as it is drawn
/// and the Machining entered again lays it turned over; the steps undone, it lies top up on the table under it.
#[test]
fn a_setup_turned_over_lays_its_part_on_the_table_bottom_up_and_undone_lays_it_back() {
    let mut driver = crate::start("machining-setup-lies");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let height = qymcad_tool::kit::BLOCK.height;
    assert_eq!(lies(&mut driver), Lies::TopUp, "GUARD: cut from the top, the block lies top up");
    let middle = Point3 { x: 20.0, y: 15.0, z: height / 2.0 };
    let stood = driver.view().expect("the view").camera.project(middle).screen;
    turned_in_hand(&mut driver);
    assert_eq!(lies(&mut driver), Lies::BottomUp, "turned over and not applied, the block still lies top up");
    assert!(table_on_top(&mut driver), "before Enter the table stands between the block and the eye");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    assert_eq!(lies(&mut driver), Lies::BottomUp, "the setup turned over, the block is not");
    let stands = driver.view().expect("the view").camera.project(middle).screen;
    assert!(stood.distance(stands) < 30.0, "turned over, the block went from {stood:?} to {stands:?}");
    assert!(table_on_top(&mut driver), "the table does not stand against the top of the block");
    let before = driver.view().expect("the view").camera;
    let bottom = Aim::Face(Point3 { x: 20.0, y: 15.0, z: 0.0 });
    let run = qymcad_harness::RunOn { aim: &bottom, command: code!("contour"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("the contour of the bottom");
    assert_eq!(driver.view().expect("the view").camera, before, "the view was turned to reach the bottom");
    assert_eq!(cam_section(&driver).operations().count(), 1, "no contour was made");
    crate::machining::press_machining(&mut driver);
    driver.settle().expect("settled");
    assert_eq!(lies(&mut driver), Lies::TopUp, "the CAD shows the block turned over");
    crate::machining::press_machining(&mut driver);
    driver.settle().expect("settled");
    assert_eq!(lies(&mut driver), Lies::BottomUp, "the Machining entered again, the block lies top up");
    for _ in 0..2 {
        driver.undo().expect("undo");
        driver.settle().expect("settled");
    }
    assert_eq!(lies(&mut driver), Lies::TopUp, "the turn undone, the block still lies bottom up");
    driver.quit();
}

/// A DOCUMENT OPENED IN THE MACHINING LAYS ITS PART AS ITS SETUP DOES: the block turned over, saved and opened again
/// with the Machining worked in, lies bottom up with the table against its top - the view put aside for the new
/// document is seated at once, though the frame asked is the one asked before.
#[test]
fn a_part_turned_over_lies_bottom_up_in_the_document_opened_again() {
    let mut driver = crate::start("machining-setup-lies-opened");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    turned_over(&mut driver);
    let saved = driver.home().file("turned-over.qcad");
    driver.save_as(&saved).expect("saved");
    driver.open(&saved).expect("opened");
    driver.settle().expect("the program comes to rest");
    let bench = driver.harness().bench().map(|bench| bench.as_str().to_owned());
    assert_eq!(bench.as_deref(), Some("machining"), "GUARD: the document is opened in the Machining");
    assert_eq!(lies(&mut driver), Lies::BottomUp, "opened again, the block lies top up");
    assert!(table_on_top(&mut driver), "opened again, the table does not stand against the top of the block");
    driver.quit();
}

/// A CORNER OF A COPY CLICKED WITH NOTHING IN HAND STAYS SELECTED AS THAT VERTEX OF THE COPY: in the Machining, the
/// front right corner of the top of the copy clicked - the selection holds the copy with a vertex of it, after the
/// program came to rest, as a corner of a body of the CAD stays.
#[test]
fn a_corner_of_a_copy_clicked_with_nothing_in_hand_stays_selected_as_that_vertex() {
    let mut driver = block_in_machining("machining-copy-vertex");
    let block = qymcad_tool::kit::BLOCK;
    driver.click_aim(&Aim::Vertex(Point3 { x: block.width, y: 0.0, z: block.height })).expect("the corner clicked");
    driver.settle().expect("the program comes to rest");
    let copy = copy_item(cam_section(&driver).parts().next().expect("the part").id);
    let picks = driver.harness().read(|read| read.selection().items().to_vec()).unwrap_or_default();
    driver.quit();
    let on_vertex = picks
        .iter()
        .any(|picked| picked.item == copy && picked.sub.is_some_and(|sub| sub.kind() == qymcad_doc::TopoKind::Vertex));
    assert!(on_vertex, "the corner clicked is not held as a vertex of the copy: {picks:?}");
}

/// THE ZERO PUT ON A VERTEX OF THE PART STANDS ON THAT VERTEX, for every corner of the block the view shows clear of
/// the bar of the command - the far corner of the top stands under the bar, the far ones of the bottom behind the
/// block: "Set up" on the copy, the zero "on the part", the corner clicked, Enter - the zero of the setup measured is
/// that corner, picked as the vertex of the copy; undone between, the section back with no setup.
#[test]
fn the_zero_put_on_a_vertex_of_the_part_stands_on_that_vertex() {
    let mut driver = block_in_machining("machining-setup-zero-vertex");
    let block = qymcad_tool::kit::BLOCK;
    let on_part =
        ModeIs { group: ModeKey::new("zero").expect("a code"), choice: ChoiceKey::new("on-part").expect("a code") };
    let near =
        [Point2 { x: 0.0, y: 0.0 }, Point2 { x: block.width, y: 0.0 }, Point2 { x: block.width, y: block.depth }];
    let corners = near.iter().flat_map(|at| [Point3::at(*at, block.height), Point3::at(*at, 0.0)]);
    let mut off = Vec::new();
    for corner in corners {
        setup_on_the_copy(&mut driver);
        driver.set_mode(&on_part).expect("the zero on the part");
        driver.click_aim(&Aim::Vertex(corner)).expect("the corner clicked");
        driver.settle().expect("the program comes to rest");
        let picked =
            driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("zero-point"))).to_vec());
        let on_vertex = picked.iter().flatten().any(|value| {
            matches!(value, qymcad_tool::SlotValue::Space(point)
                if point.on.and_then(|on| on.sub).is_some_and(|sub| sub.kind() == qymcad_doc::TopoKind::Vertex))
        });
        if !on_vertex {
            off.push(format!("{corner:?}: no vertex picked, {picked:?}"));
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let section = cam_section(&driver);
        let setup = section.setups().next().expect("one setup is made").setup;
        let laid = section.measured(setup).expect("the setup measures");
        if laid.zero.distance(corner) > tol::SAME_POINT.mm {
            off.push(format!("{corner:?} -> {:?} ({:?})", laid.zero, setup.zero));
        }
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        assert_eq!(cam_section(&driver).setups().count(), 0, "GUARD: undo takes the setup back");
    }
    driver.quit();
    assert!(off.is_empty(), "the zero stands off the corner clicked: {off:?}");
}

/// EVERY BALL OF THE BOX OF THE STOCK CLICKED PUTS THE ZERO ON ITS POINT: "Set up" on the copy of the block, the ball
/// of one of the 27 points of the box of the stock clicked, Enter - the setup holds the zero at that point, and
/// measured the zero stands on that point of its stock; undone between, the section back with no setup.
#[test]
fn every_ball_of_the_box_of_the_stock_clicked_puts_the_zero_on_its_point() {
    let mut driver = block_in_machining("machining-setup-zero-balls");
    // the stock the margins of a fresh setup grow round the block
    let block = qymcad_tool::kit::BLOCK;
    let side = Margins::DEFAULT.side().mm;
    let offered = Span3 {
        min: Point3 { x: -side, y: -side, z: -Margins::DEFAULT.bottom().mm },
        max: Point3 { x: block.width + side, y: block.depth + side, z: block.height + Margins::DEFAULT.top().mm },
    };
    // the keys of the balls as the view lays them: the place of the point along X, Y and Z
    let along = |place: Along| match place {
        Along::Least => "least",
        Along::Middle => "middle",
        Along::Most => "most",
    };
    let mut off = Vec::new();
    for point in qymcad_cam::BoxPoint::all() {
        setup_on_the_copy(&mut driver);
        let code = format!("zero-{}-{}-{}", along(point.x), along(point.y), along(point.z));
        let ball = Aim::Handle { handle: qymcad_tool::HandleKey::new(&code).expect("a code"), near: point.on(offered) };
        if let Err(fault) = driver.click_aim(&ball) {
            off.push(format!("{code}: the ball is not clicked, {fault:?}"));
            driver.escape().expect("Esc");
            driver.settle().expect("the program comes to rest");
            continue;
        }
        driver.settle().expect("the program comes to rest");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let section = cam_section(&driver);
        let setup = section.setups().next().expect("one setup is made").setup;
        let laid = section.measured(setup).expect("the setup measures");
        let wanted = point.on(crate::machining::stock_of(laid));
        if setup.zero != qymcad_cam::ZeroAt::Stock(point) || laid.zero.distance(wanted) > tol::SAME_POINT.mm {
            off.push(format!("{code}: {:?} at {:?}, wanted {wanted:?}", setup.zero, laid.zero));
        }
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        assert_eq!(cam_section(&driver).setups().count(), 0, "GUARD: undo takes the setup back");
    }
    driver.quit();
    assert!(off.is_empty(), "the zero stands off the ball clicked: {off:?}");
}

/// A CLICK UNDER THE BOX OF A TOOL IS NO CLICK IN THE VIEW: "Set up" on the copy, a point of space behind the margin
/// field of its box - the driver refuses the click in words, and with the tool put down the same point is clicked.
#[test]
fn a_click_of_the_view_under_the_box_of_the_tool_is_refused_and_not_given_to_the_box() {
    let mut driver = block_in_machining("machining-setup-click-under-box");
    setup_on_the_copy(&mut driver);
    let caption = driver.say(qymcad_phrase::key!("cam-setup-side"));
    let field = driver.field_at_geometry(&caption).and_then(|node| node.bounds).expect("the field of the margin");
    let camera = driver.view().expect("the view").camera;
    let screen = qymcad_ui::screen_of(field.center());
    let behind = camera.on_ray_at_depth(screen, camera.project(Point3::ORIGIN).depth);
    let under = driver.click_aim(&Aim::Space(behind));
    driver.escape().expect("the tool put down");
    driver.put_down().expect("nothing in hand");
    driver.settle().expect("the program comes to rest");
    let open = driver.click_aim(&Aim::Space(behind));
    driver.quit();
    let covered = matches!(under, Err(qymcad_harness::DriverError::Covered { .. }));
    assert!(covered, "a click under the box of the tool: {under:?}");
    assert!(open.is_ok(), "the same point with nothing in hand: {open:?}");
}

/// THE X OF A SETUP SET DOWN BY A FACE FOLLOWS THE EDGE PICKED: "Set up" on the copy of the block, "On a face", its
/// front face clicked, X "Along an edge" and an edge of the front face clicked, Enter - the setup stands on the front
/// face, the spindle over the back, its X along that edge; "Against an edge" on the same edge turns X round and keeps
/// Z. Each edge: the top one along the world's X, the one at the left along the world's Z.
#[test]
fn a_part_set_down_on_its_front_face_takes_its_x_along_the_edge_picked_and_flipped_the_other_way() {
    let mut driver = block_in_machining("machining-setup-x-edge");
    let block = qymcad_tool::kit::BLOCK;
    let edges =
        [Point3 { x: block.width / 2.0, y: 0.0, z: block.height }, Point3 { x: 0.0, y: 0.0, z: block.height / 2.0 }];
    let mut off = Vec::new();
    for edge in edges {
        let mut made = Vec::new();
        for way in [code!("x-along"), code!("x-against")] {
            setup_on_the_copy(&mut driver);
            let on_face = ModeIs { group: ModeKey::of(code!("from")), choice: ChoiceKey::of(code!("face")) };
            driver.set_mode(&on_face).expect("On a face");
            driver.click_aim(&Aim::Face(block.front())).expect("the front face clicked");
            driver.settle().expect("the program comes to rest");
            driver
                .set_mode(&ModeIs { group: ModeKey::of(code!("x-way")), choice: ChoiceKey::of(way.clone()) })
                .expect("X by an edge");
            driver.click_aim(&Aim::Edge(edge)).expect("the edge clicked");
            driver.settle().expect("the program comes to rest");
            driver.enter().expect("Enter");
            driver.settle().expect("the program comes to rest");
            let section = cam_section(&driver);
            let side = section.setups().next().map(|entry| entry.setup.side);
            driver.undo().expect("undo");
            driver.settle().expect("the program comes to rest");
            assert_eq!(cam_section(&driver).setups().count(), 0, "GUARD: undo takes the setup back");
            let Some(qymcad_cam::SetupSide::OnFace(face)) = side else {
                off.push(format!("{edge:?} {way:?}: no setup on a face, {side:?}"));
                continue;
            };
            let turn = qymcad_cam::SetupSide::OnFace(face).turn();
            made.push(turn);
            let up = turn.apply_unit(qymcad_math::Unit3::Z).get();
            if (up - qymcad_math::Unit3::Y.get()).length() > tol::SAME_WAY {
                off.push(format!("{edge:?} {way:?}: the spindle stands along {up:?}, not over the back"));
            }
            let x = turn.apply_unit(qymcad_math::Unit3::X).get();
            let lying = if edge.z < block.height { qymcad_math::Unit3::Z } else { qymcad_math::Unit3::X };
            if x.cross(lying.get()).length() > tol::SAME_WAY {
                off.push(format!("{edge:?} {way:?}: X runs along {x:?}, not along the edge"));
            }
        }
        if let [along, against] = made.as_slice() {
            let sum = along.apply_unit(qymcad_math::Unit3::X).get() + against.apply_unit(qymcad_math::Unit3::X).get();
            if sum.length() > tol::SAME_WAY {
                off.push(format!("{edge:?}: X against the edge is not X along it turned round"));
            }
        }
    }
    driver.quit();
    assert!(off.is_empty(), "the X of the setup does not follow the edge picked: {off:?}");
}

/// EVERY FIELD OF "Set up" STANDS IN ITS ONE BOX, from the click: the copy of the block clicked with the tool taken, the
/// margins, the sizes of a stock of its own, the place and the turn on the table and the material are all numbers of
/// the one box at the stock; the arrows in the view still drive them. Reported behaviour: the margin over the top, at
/// the side and under the bottom stood as windows of their own scattered over the view, beside the box of the place.
#[test]
fn every_field_of_set_up_stands_in_its_one_box() {
    let mut driver = crate::start("machining-setup-one-box");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    driver.clear_selection().expect("nothing selected");
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("Set up");
    driver.settle().expect("the program comes to rest");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    driver.click_aim(&top).expect("the copy clicked");
    driver.settle().expect("the program comes to rest");
    let apart: Vec<String> = driver
        .harness()
        .held(|tool| {
            tool.shown_fields()
                .iter()
                .filter(|spec| spec.anchor != qymcad_tool::FieldAnchor::InBox)
                .map(|spec| spec.key.as_str().to_owned())
                .collect()
        })
        .unwrap_or_default();
    let shown = driver.harness().held(|tool| tool.shown_fields().len()).unwrap_or_default();
    driver.quit();
    assert!(shown > 2, "GUARD: the fields of the setup are shown: {shown}");
    assert!(apart.is_empty(), "fields of Set up stand apart of its box: {apart:?}");
}

/// How low and how high the points of the paths shown stand.
#[derive(Clone, Copy, Debug)]
struct Reach {
    lowest: f64,
    highest: f64,
}

/// A STOCK TURNED OVER UNDER A ZERO THAT STAYS DRAWS ITS PATH AGAIN: the zero in the middle of the stock and no margin
/// over the top, the setup turned over keeps its zero and its box - its axes alone turn - and the path of its contour
/// comes from under the block, no more from over it.
#[test]
fn a_stock_turned_over_with_the_same_zero_draws_its_path_from_the_other_side() {
    let mut driver = block_in_machining("machining-setup-turned-same-zero");
    let block = qymcad_tool::kit::BLOCK;
    let size = Point3 { x: block.width, y: block.depth, z: block.height };
    setup_on_the_copy(&mut driver);
    driver.type_field(&qymcad_tool::FieldKey::of(code!("top")), "0").expect("no margin over the top");
    let middle = Aim::Handle {
        handle: qymcad_tool::HandleKey::new("zero-middle-middle-middle").expect("a code"),
        near: Span3 { min: Point3::ORIGIN, max: size }.centre(),
    };
    driver.click_aim(&middle).expect("the ball of the middle of the stock clicked");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    // with no stock over the top the contour is cut to a depth of its own
    let top = Aim::Face(block.top());
    let taken = qymcad_harness::RunOn { aim: &top, command: code!("contour"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, taken).expect("the contour taken on the top");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("depth")), "5").expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.put_down().expect("nothing in hand");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let laid = |driver: &Driver| {
        let section = cam_section(driver);
        let setup = section.setups().next().expect("the setup").setup;
        section.measured(setup).expect("it measures")
    };
    let heights = |driver: &Driver| {
        let runs = crate::machining_tree::path_points(driver);
        let heights: Vec<f64> = runs.iter().flat_map(|run| run.iter()).map(|at| at.z).collect();
        Reach {
            lowest: heights.iter().copied().fold(f64::INFINITY, f64::min),
            highest: heights.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        }
    };
    let upright = laid(&driver);
    let from_over = heights(&driver);
    turned_over(&mut driver);
    driver.put_down().expect("nothing in hand");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let over = laid(&driver);
    let from_under = heights(&driver);
    driver.quit();
    assert!(upright.zero.distance(over.zero) <= tol::SAME_POINT.mm, "GUARD: the zero moved: {:?}", over.zero);
    assert!(same_span(Against { want: upright.block, got: over.block }), "GUARD: the box changed: {:?}", over.block);
    let over_alone = from_over.highest > block.height + 1.0 && from_over.lowest > 0.0;
    assert!(over_alone, "GUARD: the path does not come from over the block alone: {from_over:?}");
    assert!(from_under.lowest < -1.0, "the path of the turned stock does not come from under it: {from_under:?}");
}
