//! THE TOOL "ENGRAVE" BY ITS RULES, from the click: on the block with a line of a sketch on its top, on its setup,
//! the sketch is shown while "Engrave" is in hand; the line clicked is taken and its path drawn before Enter in the
//! colour of a cut; Enter adds the engraving as one step, half a millimetre under the line, and undo takes it back.
//! Its row "Engraving 1" double-clicked reopens "Engrave" on it: the depth typed changes it as one step. A sketch
//! changed in the CAD after its engraving is said once and marks its row; the curves of a part moved in its assembly
//! are kept in the frame of the part, where its copy carries them.

use qymcad_cam::{HeightFrom, OperationKind};
use qymcad_doc::{AnyId, ComponentRec, Id};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, press_machining};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::{cam_operations, pixels_of};

/// "Engrave" taken - the sketches of the parts brought in shown while it is in hand - and the line of the sketch
/// clicked, the tool left in hand.
fn engrave_on_the_line(driver: &mut Driver) {
    let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(driver, code!("engrave"), line).expect("Engrave taken and the line clicked");
}

/// The depths of the engravings the section holds, below their curves.
fn engraved(driver: &Driver) -> Vec<f64> {
    cam_operations(driver, |kind| match kind {
        OperationKind::Engrave(engrave) if engrave.heights.bottom.from == HeightFrom::Chain => {
            Some(-engrave.heights.bottom.offset.mm)
        }
        OperationKind::Engrave(_)
        | OperationKind::Contour(_)
        | OperationKind::Pocket(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_) => None,
    })
}

/// The pixels of the colours a path into the part is drawn in: its cuts, under the top of the part and hidden by it,
/// and its moves through the air and down over it.
pub(crate) fn path_pixels(driver: &mut Driver) -> usize {
    let roles =
        [qymcad_scheme::Role::ToolpathCut, qymcad_scheme::Role::ToolpathRapid, qymcad_scheme::Role::ToolpathPlunge];
    pixels_of(driver, &roles)
}

#[test]
fn the_line_of_a_sketch_is_engraved_half_a_millimetre_under_it_as_one_step_and_undo_takes_it_back() {
    let mut driver = crate::start("machining-engrave-enter");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let before = path_pixels(&mut driver);
    engrave_on_the_line(&mut driver);
    let drawn = path_pixels(&mut driver);
    assert!(
        drawn > before + 20,
        "the path of the engraving is not drawn before Enter: {drawn} pixels, {before} before"
    );
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = engraved(&driver);
    assert_eq!(made.len(), 1, "one engraving is made");
    assert!((made[0] - 0.5).abs() < 1e-9, "the engraving is not half a millimetre deep: {}", made[0]);
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "not one step");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(engraved(&driver).is_empty(), "undo left the engraving");
    driver.quit();
}

#[test]
fn an_engraving_is_reopened_from_its_row_by_its_own_tool_and_its_depth_changed_in_one_step() {
    let mut driver = crate::start("machining-engrave-reopened");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    engrave_on_the_line(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-engrave-row"), 1);
    driver.double_click_words(&row).expect("the row of the engraving double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    driver.type_field(&FieldKey::of(code!("depth")), "0.8").expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = engraved(&driver);
    assert_eq!(made.len(), 1, "the engraving reopened was made again or lost, not changed");
    assert!((made[0] - 0.8).abs() < 1e-9, "the depth typed is not kept: {}", made[0]);
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    driver.quit();
}

/// The last sketch of the document.
pub(crate) fn last_sketch(driver: &Driver) -> Id<qymcad_doc::SketchRec> {
    driver
        .harness()
        .read(|read| read.doc().sketches().iter().last().map(|sketch| sketch.id))
        .flatten()
        .expect("a sketch")
}

/// A mark of a row of a list asked for: the words of the row, the words its mark says.
pub(crate) struct MarkAsked<'a> {
    /// The words of the row.
    pub(crate) row: &'a str,
    /// The words the mark says under the pointer.
    pub(crate) says: &'a str,
}

/// Whether a widget on the line of the row - its mark before its words, the mark of its state at its right end - says
/// what is asked under the pointer resting on it.
pub(crate) fn row_marked(driver: &mut Driver, asked: &MarkAsked<'_>) -> bool {
    let nodes = driver.harness().seen().nodes.clone();
    let row = Some(asked.row);
    let Some(at) = nodes.iter().find(|node| node.label.as_deref() == row).and_then(|node| node.bounds) else {
        return false;
    };
    // the plan stands left of the view
    let panel = driver.view().expect("the view").clear.min.x;
    let on_line = nodes.iter().filter_map(|node| node.bounds).filter(|bounds| {
        let beside = bounds.max.x <= at.min.x + 1.0 || bounds.min.x >= at.max.x - 1.0;
        beside && f64::from(bounds.max.x) <= panel && (at.min.y..=at.max.y).contains(&bounds.center().y)
    });
    for bounds in on_line {
        driver.rest_over(bounds.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        if !driver.widgets(asked.says).is_empty() {
            return true;
        }
    }
    false
}

/// A SKETCH CHANGED IN THE CAD AFTER ITS ENGRAVING IS SAID ONCE AND MARKS ITS ROW: the line engraved, the CAD worked
/// in, the sketch opened and a second line drawn on from the end of the first - their run is longer now - and finished:
/// one warning that the sketch of the engraving changed, said once, and the row of the engraving marked by it.
#[test]
fn a_sketch_changed_in_the_cad_after_its_engraving_is_said_once_and_marks_the_row_of_the_engraving() {
    let mut driver = crate::start("machining-engrave-changed");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    engrave_on_the_line(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the CAD worked in");
    driver.open_row(AnyId::Sketch(last_sketch(&driver))).expect("the sketch opened");
    driver.settle().expect("the program comes to rest");
    let said = driver.harness().told_count();
    qymcad_harness::lines(&mut driver, &[Point2 { x: 25.0, y: 5.0 }, Point2 { x: 25.0, y: 15.0 }]).expect("drawn");
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the rebuild lands");
    let warned = driver.harness().words_since_in(said, qymcad_phrase::Tone::Warning);
    let words = driver.harness().say(&Phrase::new(key!("cam-curves-changed")));
    assert_eq!(warned, vec![words.clone()], "one warning, of the sketch of the engraving changed");
    let settled = driver.harness().told_count();
    driver.settle().expect("frames after the rebuild");
    assert_eq!(driver.harness().words_since(settled), Vec::<String>::new(), "the change is said once");
    press_machining(&mut driver).expect("the Machining worked in");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-engrave-row"), 1);
    let marked = row_marked(&mut driver, &MarkAsked { row: &row, says: &words });
    assert!(marked, "the row of the engraving has no mark that says the change");
    driver.quit();
}

/// The part `part` of the assembly moved to 25 along X by its card, in the CAD.
pub(crate) fn put_at_25(driver: &mut Driver, part: Id<ComponentRec>) {
    driver.select_row(AnyId::Component(part)).expect("the row of the part");
    let x = driver.say(qymcad_doc::Axis3::X.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &x, text: "25" }).expect("X of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
}

/// The part `part` stepped into, a line from (70, 15) to (90, 15) of the sheet drawn on its face at `top`, and the part
/// left.
pub(crate) fn line_drawn_on(driver: &mut Driver, part: Id<ComponentRec>, top: &Aim) {
    driver.open_row(AnyId::Component(part)).expect("the part stepped into");
    driver.settle().expect("settled");
    qymcad_harness::sketch_on(driver, top.clone()).expect("a sketch on its top");
    let ends = [Point2 { x: 70.0, y: 15.0 }, Point2 { x: 90.0, y: 15.0 }];
    qymcad_harness::lines(driver, &ends).expect("the line drawn");
    driver.finish_open().expect("the sketch finished");
    driver.finish_open().expect("the part left");
    driver.settle().expect("settled");
}

/// THE CURVES OF A PART MOVED IN ITS ASSEMBLY ARE KEPT IN THE FRAME OF THE PART: of two blocks in an assembly, the
/// second moved 25 along X by its card, stepped into, a line drawn on its top and the part left; the second block
/// brought into the Machining and set up by its top, its line engraved - the plane the engraving keeps puts the line
/// 25 short of where it stands in the world along X, in the numbers of the part its copy is laid by.
#[test]
fn the_curves_of_a_part_moved_in_its_assembly_are_kept_in_the_frame_of_the_part() {
    use crate::assembly::{SECOND_TOP, parts};
    let mut driver = crate::start("machining-engrave-moved-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    put_at_25(&mut driver, second);
    let top = Aim::Face(Point3 { x: SECOND_TOP.x + 25.0, ..SECOND_TOP });
    line_drawn_on(&mut driver, second, &top);
    let middle = Point2 { x: 80.0, y: 15.0 };
    let world = qymcad_harness::seen_on_last_sketch(&driver, middle).expect("the line seated");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the second block brought in");
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
        .expect("set up");
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), world).expect("Engrave taken and the line clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let kept = cam_operations(&driver, |kind| match kind {
        OperationKind::Engrave(engrave) => Some(engrave.curves.plane.lift(middle)),
        OperationKind::Contour(_)
        | OperationKind::Pocket(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_) => None,
    });
    driver.quit();
    let wanted = Point3 { x: world.x - 25.0, ..world };
    assert!(
        kept.len() == 1 && kept[0].distance(wanted) < 1e-6,
        "the line is kept at {kept:?}, not at {wanted:?} in the frame of the part"
    );
}
