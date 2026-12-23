//! The pictures of the help of the Machining: its tools at work, reached through the window as a person reaches them.

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_tool::{FieldKey, code};

use super::said;

/// THE WINDOW THE PARTS ARE BROUGHT IN FROM over an assembly of three blocks: the second brought in by a double click
/// and marked, the first ticked and the third shown beside the tree with its picture and its size.
pub(super) fn parts_chosen_to_bring_in(driver: &mut Driver) -> Result<(), String> {
    Fixture::ThreeBlocksInAssembly.build(driver).map_err(said)?;
    qymcad_harness::machining_on(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    qymcad_harness::press_machining(driver).map_err(said)?;
    driver.run_named(qymcad::harness::MACHINING, code!("bring-in")).map_err(said)?;
    driver.settle().map_err(said)?;
    let parts: Vec<_> = driver
        .harness()
        .read(|read| read.doc().components().store().ids().filter(|id| *id != read.doc().root()).collect())
        .ok_or("the program has quit")?;
    let mut rows = Vec::new();
    for part in parts {
        let name = driver.row_words(qymcad_doc::AnyId::Component(part)).map_err(said)?;
        rows.push(driver.widget(&name).and_then(|node| node.bounds).ok_or("the row of a part")?);
    }
    let [first, second, third] = rows.as_slice() else { return Err("the fixture has three parts".to_owned()) };
    driver.double_click(second.center()).map_err(said)?;
    driver.press_tick_on(*first).map_err(said)?;
    driver.click(third.center()).map_err(said)?;
    driver.settle().map_err(said)
}

/// THE MACHINE IN HAND OVER THE BLOCK BROUGHT IN: "Choose machine" taken and a small router chosen, its table under the
/// block, the machine and its controller on the bar.
pub(super) fn machine_in_hand(driver: &mut Driver) -> Result<(), String> {
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    Fixture::BlockInMachining.build(driver).map_err(said)?;
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).map_err(said)?;
    driver.settle().map_err(said)?;
    let chosen = ModeIs { group: ModeKey::of(code!("machine")), choice: ChoiceKey::of(code!("typical-hobby")) };
    driver.set_mode(&chosen).map_err(said)?;
    driver.settle().map_err(said)
}

/// THE SETUP IN HAND ON THE BLOCK BROUGHT IN: the copy of the block on its table clicked, "Set up" taken - the stock
/// stands around the copy as a veil, the arrows of its two margins with their fields, the axes of the zero on the front
/// left corner of its top.
pub(super) fn setup_in_hand(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockInMachining.build(driver).map_err(said)?;
    top_taken(driver, code!("setup"), RunEnds::InHand)
}

/// The top of the copy of the block clicked and `command` taken on it, ending as `ends` says.
fn top_taken(driver: &mut Driver, command: qymcad_value::Code, ends: RunEnds) -> Result<(), String> {
    let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command, ends }).map_err(said)
}

/// The block on its setup, the top of its copy selected and "Cut contour" taken: the path drawn round the block, the
/// arrow of the depth down at it with its field.
pub(super) fn contour_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_top(driver, code!("contour"), RunEnds::InHand)
}

/// The same contour with the section "Entry and exit" open: a lead-in by an arc, the place it begins at picked on the
/// right edge, clear of the box, and marked.
pub(super) fn contour_entered(driver: &mut Driver) -> Result<(), String> {
    use qymcad_tool::{ChoiceKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey};
    on_the_top(driver, code!("contour"), RunEnds::InHand)?;
    let arc = ModeIs { group: ModeKey::of(code!("lead-in")), choice: ChoiceKey::of(code!("arc")) };
    driver.set_mode(&arc).map_err(said)?;
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("start-placed")), is: Lit::On }).map_err(said)?;
    driver.settle().map_err(said)?;
    let place = qymcad_math::Point3 { x: 40.0, y: 25.0, z: qymcad_tool::kit::BLOCK.height };
    driver.click_aim(&qymcad_tool::Aim::Edge(place)).map_err(said)?;
    driver.settle().map_err(said)
}

/// The block on its setup with the contour of its top made: its row "Contour 1" in the plan with the button that writes
/// its program, its path standing in the view.
pub(super) fn contour_made(driver: &mut Driver) -> Result<(), String> {
    on_the_top(driver, code!("contour"), RunEnds::Applied)
}

/// The block on two setups: two contours and a manual step in the first, the second contour left out of the work, and
/// the menu of the first contour open over the plan.
pub(super) fn plan_with_its_menu(driver: &mut Driver) -> Result<(), String> {
    on_the_top(driver, code!("contour"), RunEnds::Applied)?;
    for command in [code!("contour"), code!("setup")] {
        if command == code!("setup") {
            qymcad_harness::manual_step(driver, "Turn the clamp").map_err(said)?;
        }
        top_taken(driver, command, RunEnds::Applied)?;
    }
    let contour = |driver: &Driver, place| {
        qymcad_harness::plan_row_words(driver, qymcad_phrase::key!("cam-plan-contour-row"), place)
    };
    let second = contour(driver, 2);
    let suppress = qymcad_harness::RowEntry { words: &second, entry: qymcad_phrase::key!("act-suppress") };
    driver.row_menu(suppress).map_err(said)?;
    let first = driver.place_of(&contour(driver, 1)).map_err(said)?;
    driver.click_with(first, qymcad_harness::Button::Secondary).map_err(said)?;
    driver.settle().map_err(said)
}

/// The block on its setup with two contours made, the manual step between them reopened by a double click on its row:
/// its words in the field, its setup on the bar.
pub(super) fn manual_step_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_top(driver, code!("contour"), RunEnds::Applied)?;
    top_taken(driver, code!("contour"), RunEnds::Applied)?;
    let words = "Turn the clamp";
    qymcad_harness::manual_step(driver, words).map_err(said)?;
    let second = qymcad_harness::plan_row_words(driver, qymcad_phrase::key!("cam-plan-contour-row"), 2);
    let carried = qymcad_harness::RowCarried { row: words, above: &second };
    qymcad_harness::carry_plan_row(driver, carried).map_err(said)?;
    driver.double_click_words(words).map_err(said)?;
    driver.settle().map_err(said)
}

/// The block on its setup with a contour round its top, "Simulate" in hand and the time typed halfway: the stock half
/// cut, the cutter on it, the time on the bar over the track.
pub(super) fn setup_simulated(driver: &mut Driver) -> Result<(), String> {
    on_the_top(driver, code!("contour"), RunEnds::Applied)?;
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).map_err(said)?;
    driver.settle().map_err(said)?;
    driver.type_field(&FieldKey::of(code!("time")), "30").map_err(said)?;
    driver.settle().map_err(said)
}

/// The block on its setup with a contour round its top, the window of the libraries open on the tab of the
/// controllers: GRBL copied as the person's own, the text of the copy, the program of the contour beside it.
pub(super) fn controller_edited(driver: &mut Driver) -> Result<(), String> {
    copied_in_library(driver, &Copied { tab: Some(qymcad_phrase::key!("cam-kits-controllers")), row: "GRBL 1.1" })
}

/// The block on its setup with a contour round its top, the window of the libraries open on the tab of the machines:
/// the router copied as the person's own, the card of its fields over the text of its file.
pub(super) fn machine_edited(driver: &mut Driver) -> Result<(), String> {
    copied_in_library(driver, &Copied { tab: Some(qymcad_phrase::key!("cam-kits-machines")), row: "Router (any size)" })
}

/// The block on its setup with a contour round its top, the window of the libraries open on its cutters: a cutter
/// copied as the person's own, its card beside the table, the tool of the project it may be put in place of.
pub(super) fn cutter_copied(driver: &mut Driver) -> Result<(), String> {
    copied_in_library(driver, &Copied { tab: None, row: "Flat end mill 8 mm, 2 flutes" })
}

/// What is copied in the window of the libraries: the tab it is on, none for the first, and the row of its table.
struct Copied<'a> {
    tab: Option<qymcad_phrase::Key>,
    row: &'a str,
}

/// The block on its setup with a contour round its top, the window of the libraries open on the tab of `copied`, its
/// row copied as the person's own.
fn copied_in_library(driver: &mut Driver, copied: &Copied<'_>) -> Result<(), String> {
    on_the_top(driver, code!("contour"), RunEnds::Applied)?;
    driver.run_named(qymcad::harness::MACHINING, code!("kits")).map_err(said)?;
    driver.settle().map_err(said)?;
    if let Some(tab) = copied.tab {
        driver.press(tab).map_err(said)?;
        driver.settle().map_err(said)?;
    }
    driver.press_words(copied.row).map_err(said)?;
    driver.press(qymcad_phrase::key!("cam-kit-copy")).map_err(said)?;
    driver.settle().map_err(said)
}

/// `command` run on the top of the copy of the block on its setup, ending as `ends` says.
fn on_the_top(driver: &mut Driver, command: qymcad_value::Code, ends: RunEnds) -> Result<(), String> {
    Fixture::BlockOnSetup.build(driver).map_err(said)?;
    top_taken(driver, command, ends)
}

/// The block with a hole on its setup, the top of its copy clicked at (5, 5) and "Clear pocket" taken: the rings of the
/// pocket drawn over the whole face, the hole passed over, the arrow of the depth down at the top with its field.
pub(super) fn pocket_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_top_of(driver, &HOLED, code!("pocket"))
}

/// The same block and click and "Face" taken: its rows drawn over the whole stock and past its edges.
pub(super) fn face_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_top_of(driver, &HOLED, code!("face"))
}

/// A block with a step along its right side and a recess in its top, on its setup, its top clicked and "Clear flat
/// areas" taken: the path over each of its three levels.
pub(super) fn flats_in_hand(driver: &mut Driver) -> Result<(), String> {
    use qymcad_harness::{Corners, FaceDrawn, extrude_on_face};
    use qymcad_math::{Point2, Point3};
    Fixture::Block.build(driver).map_err(said)?;
    let high = qymcad_tool::kit::BLOCK.height;
    let on = Point3 { x: 2.0, y: 2.0, z: high };
    let step = Corners { from: Point2 { x: 28.0, y: 0.0 }, to: Point2 { x: 40.0, y: 30.0 } };
    let recess = Corners { from: Point2 { x: 6.0, y: 8.0 }, to: Point2 { x: 22.0, y: 24.0 } };
    extrude_on_face(driver, FaceDrawn { on, corners: step, length: "-6", combine: code!("cut") }).map_err(said)?;
    extrude_on_face(driver, FaceDrawn { on, corners: recess, length: "-3", combine: code!("cut") }).map_err(said)?;
    let top = qymcad_tool::Aim::Face(on);
    qymcad_harness::part_set_up(driver, &top).map_err(said)?;
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("flats"), ends: RunEnds::InHand }).map_err(said)
}

/// A block on its setup and a place of its top clear of its holes.
struct Topped {
    fixture: Fixture,
    clear: qymcad_math::Point2,
}

/// The block with a hole of 20.
const HOLED: Topped = Topped { fixture: Fixture::HoleBlockOnSetup, clear: qymcad_math::Point2 { x: 5.0, y: 5.0 } };
/// The block with holes of two diameters.
const HOLES: Topped = Topped { fixture: Fixture::HolesBlockOnSetup, clear: qymcad_math::Point2 { x: 36.0, y: 26.0 } };

/// The block of `on`, the top of its copy clicked clear of its holes and `command` taken, in hand.
fn on_the_top_of(driver: &mut Driver, on: &Topped, command: qymcad_value::Code) -> Result<(), String> {
    on.fixture.build(driver).map_err(said)?;
    let top = qymcad_tool::Aim::Face(qymcad_math::Point3::at(on.clear, qymcad_tool::kit::BLOCK.height));
    qymcad_harness::run_on(driver, RunOn { aim: &top, command, ends: RunEnds::InHand }).map_err(said)
}

/// The block with a hole of 20 on its setup, "Bore" taken and the circle of the rim of the hole clicked: the helix of
/// the fresh end mill drawn down the hole ring by ring, the cutter and the pitch in the box.
pub(super) fn bore_in_hand(driver: &mut Driver) -> Result<(), String> {
    Fixture::HoleBlockOnSetup.build(driver).map_err(said)?;
    let rim = qymcad_tool::Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::run_on(driver, RunOn { aim: &rim, command: code!("bore"), ends: RunEnds::InHand }).map_err(said)
}

/// The block with holes of two diameters on its setup, its top clicked and "Find holes" taken: the holes drilled from
/// the top found, one drilling for each diameter drawn, the one into the front passed over.
pub(super) fn holes_found(driver: &mut Driver) -> Result<(), String> {
    on_the_top_of(driver, &HOLES, code!("find-holes"))
}

/// The block with a line of a sketch on its top, on its setup: "Engrave" taken - the sketch shown while it is in hand -
/// and the line clicked, its path drawn half a millimetre under it, the depth in the box at the line.
pub(super) fn engrave_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_line(driver, code!("engrave"))
}

/// The same block and click and "Project" taken: the line laid on the top and cut half a millimetre into it.
pub(super) fn project_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_line(driver, code!("project"))
}

/// The block with holes on its setup, `command` taken with its copy clicked on the top: the path of a cut over the
/// surface of the whole part, its steps in the box.
pub(super) fn surface_in_hand(driver: &mut Driver, command: qymcad_value::Code) -> Result<(), String> {
    on_the_top_of(driver, &HOLES, command)
}

/// The same block and click and "Cut slot" taken: the slot drawn along the line, three millimetres under it.
pub(super) fn slot_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_line(driver, code!("slot"))
}

/// The block with a stroke 4 mm wide in a sketch on its top, on its setup, "V-carve" taken and the stroke clicked: the
/// cone drawn down the middle of the stroke as deep as it is wide there, rising to each corner, the floor past its
/// deepest cleared in rings.
pub(super) fn v_carve_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_sketch(driver, Sketched::Stroke, code!("v-carve"))
}

/// The block on its setup, its top clicked and "Chamfer" taken: the cone drawn round the outline of the top, off it
/// by what cuts a chamfer of 1 mm, its width, the offset of its point and its cutter in the box.
pub(super) fn chamfer_in_hand(driver: &mut Driver) -> Result<(), String> {
    on_the_top(driver, code!("chamfer"), RunEnds::InHand)
}

/// The block with a line of a sketch on its top, on its setup, `command` taken and the line clicked.
fn on_the_line(driver: &mut Driver, command: qymcad_value::Code) -> Result<(), String> {
    on_the_sketch(driver, Sketched::Line, command)
}

/// A CONTOUR BY A SKETCH, the sketches of the part listed in the plan: the ring drawn on the top of the block, "Cut
/// contour" taken and its outer edge clicked, the part opened in the plan - the row of its sketch under it with its
/// tick.
pub(super) fn contour_by_a_sketch(driver: &mut Driver) -> Result<(), String> {
    on_the_ring(driver, code!("contour"))
}

/// A POCKET BY A SKETCH: the same block, "Clear pocket" taken and the ring clicked between its edge and its island.
pub(super) fn pocket_by_a_sketch(driver: &mut Driver) -> Result<(), String> {
    on_the_ring(driver, code!("pocket"))
}

/// The block with a rectangle 30 x 20 round a circle of radius 5 drawn on its top, brought in and set up, its row in
/// the plan opened, `command` taken and the region between the two clicked.
fn on_the_ring(driver: &mut Driver, command: qymcad_value::Code) -> Result<(), String> {
    let at = |x: f64, y: f64| qymcad_math::Point2 { x, y };
    Fixture::Block.build(driver).map_err(said)?;
    qymcad_harness::sketch_on(driver, qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top())).map_err(said)?;
    let corners = qymcad_harness::Corners { from: at(5.0, 5.0), to: at(35.0, 25.0) };
    qymcad_harness::rectangle(driver, corners).map_err(said)?;
    qymcad_harness::circle(driver, at(20.0, 15.0), 5.0).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let clear = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.on_top(at(37.5, 27.5)));
    qymcad_harness::part_set_up(driver, &clear).map_err(said)?;
    let arrows = driver.widgets(egui_phosphor::regular::CARET_RIGHT).into_iter().filter_map(|node| node.bounds);
    let row = arrows.max_by(|a, b| a.top().total_cmp(&b.top())).ok_or("the arrow of the row of the part")?;
    driver.click(row.center()).map_err(said)?;
    driver.settle().map_err(said)?;
    let ring = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.on_top(at(10.0, 15.0)));
    qymcad_harness::run_on(driver, RunOn { aim: &ring, command, ends: RunEnds::InHand }).map_err(said)
}

/// What the sketch on the top of the block holds, as its fixture draws it.
#[derive(Clone, Copy)]
enum Sketched {
    /// A line from (5, 5) to (25, 5).
    Line,
    /// A stroke 4 mm wide, from (5, 3) to (25, 7).
    Stroke,
}

/// The block with `sketched` on its top, on its setup, `command` taken and a side of the sketch clicked at x = 15.
fn on_the_sketch(driver: &mut Driver, sketched: Sketched, command: qymcad_value::Code) -> Result<(), String> {
    let fixture = match sketched {
        Sketched::Line => Fixture::LinedBlockOnSetup,
        Sketched::Stroke => Fixture::StrokedBlockOnSetup,
    };
    let y = match sketched {
        Sketched::Line => 5.0,
        Sketched::Stroke => 3.0,
    };
    fixture.build(driver).map_err(said)?;
    let at = qymcad_math::Point3 { x: 15.0, y, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(driver, command, at).map_err(said)
}

/// The lines the wheel is turned to zoom out before a clamp is put: the view the Machining opens on is framed on the
/// block, and a strap over its edge stood past the right edge of the view.
const ZOOMED_OUT: f32 = -6.0;

/// THE CLAMP IN HAND BESIDE THE BLOCK ON ITS SETUP: the view zoomed out, "Clamp" taken with nothing selected, a strap
/// moved 40 mm along X so it lies over the right edge of the stock, its sizes in the box by it, before Enter.
pub(super) fn clamp_in_hand(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockOnSetup.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    let origin = driver.on_screen(qymcad_math::Point3::ORIGIN).ok_or("the origin off the screen")?;
    driver.wheel(origin, ZOOMED_OUT).map_err(said)?;
    driver.run_named(qymcad::harness::MACHINING, code!("fixture")).map_err(said)?;
    driver.settle().map_err(said)?;
    driver.type_field(&FieldKey::of(code!("move-x")), "40").map_err(said)?;
    driver.settle().map_err(said)
}

/// THE TEMPLATE IN HAND ON THE TOP OF THE BLOCK: the contour of the top kept as a template and chosen on the bar of
/// "Apply template", the top clicked - the operations of the template drawn on it before Enter.
pub(super) fn template_in_hand(driver: &mut Driver) -> Result<(), String> {
    Fixture::TemplateChosenOnSetup.build(driver).map_err(said)?;
    // the line of the state says where the template was written, a folder of this machine: the contour undone and
    // done again says its name instead
    driver.undo().map_err(said)?;
    driver.redo().map_err(said)?;
    top_taken(driver, code!("apply-template"), RunEnds::InHand)
}

/// THE CONTOUR OF THE BLOCK IN A ROW OF THREE: its row selected, "Pattern" taken, "In a row" chosen, 3 typed and a step
/// of 45 along X - the path of every copy drawn before Enter.
pub(super) fn pattern_in_hand(driver: &mut Driver) -> Result<(), String> {
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    Fixture::ContourOnSetup.build(driver).map_err(said)?;
    let row = qymcad_harness::plan_row_words(driver, qymcad_phrase::key!("cam-plan-contour-row"), 1);
    driver.press_words(&row).map_err(said)?;
    driver.run_named(qymcad::harness::MACHINING, code!("pattern")).map_err(said)?;
    driver.settle().map_err(said)?;
    let in_a_row = ModeIs { group: ModeKey::of(code!("copies")), choice: ChoiceKey::of(code!("row")) };
    driver.set_mode(&in_a_row).map_err(said)?;
    driver.type_field(&FieldKey::of(code!("count")), "3").map_err(said)?;
    driver.type_field(&FieldKey::of(code!("step-x")), "45").map_err(said)?;
    driver.type_field(&FieldKey::of(code!("step-y")), "0").map_err(said)?;
    driver.settle().map_err(said)
}
