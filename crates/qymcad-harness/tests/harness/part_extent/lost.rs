//! A feature whose sketch lost a contour since, reopened by its row: it takes back the contours still found, the lost
//! one left out, a new one is picked with a click, and it applies with Enter; the project saved opens again.

use qymcad_doc::{AnyId, ContourAsked, ContourUse, FeatureKind, SweepPath};
use qymcad_rebuild::NodeOutcome;

use super::{Aim, FeatureCode, Point2, Point3, ToolUse, Typed, code, profiles, refusals, sketch, sketches, start};

/// How the second square of the sketch is lost.
#[derive(Clone, Copy, Debug)]
enum Lost {
    /// A line of it deleted with the key Delete.
    Deleted,
    /// A line of it turned into construction with the key X.
    Construction,
    /// A line of it deleted and drawn again over its place: the square closes again where it stood.
    DrawnOver,
}

/// The block with two squares 5 x 5 drawn on its top, from (5, 5) and from (15, 5) of the sheet.
pub(super) fn block_with_two_squares_on_top(name: &str) -> qymcad_harness::Driver {
    let mut driver = start(name);
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let top = Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 });
    sketch(&mut driver, top, |driver| {
        for from in [5.0, 15.0] {
            square(driver, from);
        }
    });
    driver
}

/// A square 5 x 5 drawn from (`from`, 5) of the sheet of the sketch open.
fn square(driver: &mut qymcad_harness::Driver, from: f64) {
    let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
    let corners = vec![Aim::Sheet(Point2 { x: from, y: 5.0 }), Aim::Sheet(Point2 { x: from + 5.0, y: 10.0 })];
    driver.use_tool(&ToolUse::drawn(rect, corners)).expect("a square");
}

/// A FEATURE WHOSE SKETCH LOST A CONTOUR, REOPENED, DROPS IT, TAKES A NEW ONE BY A CLICK AND APPLIES, for every way a
/// contour is lost: the two squares on the top of the block extruded 3 together; then in the sketch a line of the
/// second square deleted, turned into construction, or deleted and drawn again over its place, and a third square drawn
/// beside; the extrusion reopened by its row, the third square clicked, Enter - nothing refused, the tool put down, the
/// extrusion of the squares still found and the new one; the project saved and opened again. Reported behaviour: after
/// the sketch changed and contours vanished, the feature reopened kept the lost ones taken, said its contours did not
/// close, a new contour could not be picked and Apply never came.
#[test]
fn a_feature_whose_sketch_lost_a_contour_reopened_takes_a_new_one_by_a_click_and_applies() {
    let mut faults = Vec::new();
    for lost in [Lost::Deleted, Lost::Construction, Lost::DrawnOver] {
        let mut driver = block_with_two_squares_on_top(&format!("reopen-lost-{lost:?}"));
        let squares = *sketches(&driver).last().expect("the sketch on the top");
        driver.clear_selection().expect("nothing selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        // the sheet of the sketch on the top lies over the world's XY at the height of the top
        for x in [7.5, 17.5] {
            driver.click_aim(&Aim::Face(Point3 { x, y: 7.5, z: 10.0 })).expect("a square taken");
            driver.settle().expect("settled");
        }
        let length = qymcad_tool::FieldKey::new("length").expect("a field key");
        driver.type_field(&length, "3").expect("the length typed");
        driver.settle().expect("settled");
        driver.enter().expect("applied");
        driver.settle().expect("settled");
        if profiles(&driver) != Some(2) {
            faults.push(format!("{lost:?}: GUARD both squares are extruded: {:?}", profiles(&driver)));
            driver.quit();
            continue;
        }
        driver.open_row(squares).expect("the sketch opened");
        driver.settle().expect("settled");
        driver.click_aim(&Aim::Sheet(Point2 { x: 17.5, y: 5.0 })).expect("a line of the second square selected");
        let key = match lost {
            Lost::Deleted | Lost::DrawnOver => egui::Key::Delete,
            Lost::Construction => egui::Key::X,
        };
        driver.key(key).expect("the line lost");
        driver.settle().expect("settled");
        if let Lost::DrawnOver = lost {
            let line = driver.tool("sketch", code!("line")).expect("the line tool");
            let ends = vec![Aim::Sheet(Point2 { x: 15.0, y: 5.0 }), Aim::Sheet(Point2 { x: 20.0, y: 5.0 })];
            driver.use_tool(&ToolUse::drawn(line, ends)).expect("the line drawn again");
            driver.settle().expect("settled");
        }
        square(&mut driver, 25.0);
        driver.finish_open().expect("the sketch left");
        driver.settle().expect("settled");
        let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
        driver.open_row(node).expect("the extrusion reopened");
        driver.settle().expect("settled");
        let before = refusals(&driver).len();
        driver.click_aim(&Aim::Face(Point3 { x: 27.5, y: 7.5, z: 10.0 })).expect("the new square taken");
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let held = driver.harness().held(|_| ()).is_some();
        let refused: Vec<String> = refusals(&driver).into_iter().skip(before).collect();
        // the first square and the new one; the second besides when it was drawn again in its place
        let wanted = match lost {
            Lost::Deleted | Lost::Construction => 2,
            Lost::DrawnOver => 3,
        };
        let taken = profiles(&driver);
        let saved = driver.home().file(&format!("reopen-lost-{lost:?}.qcad"));
        if let Some(folder) = saved.parent() {
            std::fs::create_dir_all(folder).expect("a folder for the file");
        }
        driver.save_as(&saved).expect("saved");
        let opened = driver.open(&saved);
        if held || !refused.is_empty() || taken != Some(wanted) || opened.is_err() {
            faults.push(format!(
                "{lost:?}: held {held}, refused {refused:?}, profiles {taken:?} of {wanted}, opened {opened:?}"
            ));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SWEEP WHOSE PATH WAS DRAWN AGAIN, REOPENED, TAKES THE NEW PATH BY A CLICK AND APPLIES: the square on XY swept along
/// the line of 40 up the sketch on XZ; in that sketch the line deleted and a line of 30 drawn 2 beside it; the sweep
/// reopened by its row - the lost path is not kept taken - the new line clicked where the path is wanted, Enter:
/// nothing refused, the tool put down, the sweep built along a path its sketch still draws. Reported behaviour: a
/// feature whose sketch was drawn again kept the lost part taken and a new one could not be picked.
#[test]
fn a_sweep_whose_path_was_drawn_again_reopened_takes_the_new_path_by_a_click_and_applies() {
    let mut driver = start("reopen-lost-path");
    qymcad_harness::Fixture::SweepStraight.build(&mut driver).expect("the square and the line");
    let path_sketch = *sketches(&driver).last().expect("the sketch of the path");
    let sweep = driver.tool("part", code!("sweep")).expect("the sweep");
    driver.take(&sweep).expect("the sweep taken");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let node = driver.last_node(Some(FeatureCode::Sweep)).expect("GUARD: the sweep laid");
    driver.open_row(path_sketch).expect("the sketch of the path opened");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 20.0 })).expect("the path selected");
    driver.key(egui::Key::Delete).expect("the path deleted");
    driver.settle().expect("settled");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let ends = vec![Aim::Sheet(Point2 { x: 2.0, y: 0.0 }), Aim::Sheet(Point2 { x: 2.0, y: 30.0 })];
    driver.use_tool(&ToolUse::drawn(line, ends)).expect("a new path drawn");
    driver.finish_open().expect("the sketch left");
    driver.settle().expect("settled");
    driver.open_row(node).expect("the sweep reopened");
    driver.settle().expect("settled");
    let before = refusals(&driver).len();
    let path = qymcad_tool::SlotKey::of(code!("path"));
    let kept = driver.harness().held(|tool| tool.state.values(&path).to_vec()).unwrap_or_default();
    if kept.is_empty() {
        // the sheet of XZ: its x along the world's X, its y along the world's Z
        driver.click_aim(&Aim::Space(Point3 { x: 2.0, y: 0.0, z: 15.0 })).expect("the new path clicked");
        driver.settle().expect("settled");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let held = driver.harness().held(|_| ()).is_some();
    let refused: Vec<String> = refusals(&driver).into_iter().skip(before).collect();
    let AnyId::Node(id) = node else { panic!("the sweep is a node") };
    let state = driver.harness().read(|read| read.derived().node(id).map(|n| n.outcome.clone())).flatten();
    let usable = driver
        .harness()
        .read(|read| {
            let Some(FeatureKind::Sweep(sweep)) = read.doc().timeline().node(id).map(|n| n.kind.clone()) else {
                return false;
            };
            let SweepPath::Contour(contour) = sweep.path else { return false };
            read.doc().contour_use(contour, ContourAsked::Run) == ContourUse::Usable
        })
        .unwrap_or(false);
    driver.quit();
    assert!(
        !held && refused.is_empty() && state == Some(NodeOutcome::Built) && usable,
        "held {held}, refused {refused:?}, the sweep {state:?}, along a path still drawn {usable}, the lost path kept {}",
        !kept.is_empty()
    );
}

/// A LOFT WHOSE SECTION WAS LOST, REOPENED, TAKES A NEW SECTION BY A CLICK AND APPLIES: the square of 10 on XY lofted
/// to the square of 20 thirty above; in the upper sketch a side of the square deleted and a square 10 x 10 drawn beside
/// it; the loft reopened by its row - the lost section is not kept taken - the new square clicked, Enter: nothing
/// refused, the tool put down, the loft built through two sections its sketches still draw; the project saved opens
/// again. Reported behaviour: a feature whose sketch was drawn again kept the lost part taken and a new one could not
/// be picked.
#[test]
fn a_loft_whose_section_was_lost_reopened_takes_a_new_section_by_a_click_and_applies() {
    let mut driver = start("reopen-lost-section");
    qymcad_harness::Fixture::LoftSquares.build(&mut driver).expect("the two squares");
    let upper = *sketches(&driver).last().expect("the upper sketch");
    let loft = driver.tool("part", code!("loft")).expect("the loft");
    driver.take(&loft).expect("the loft taken");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let node = driver.last_node(Some(FeatureCode::Loft)).expect("GUARD: the loft laid");
    driver.open_row(upper).expect("the upper sketch opened");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Sheet(Point2 { x: 5.0, y: -5.0 })).expect("the lower side of the upper square selected");
    driver.key(egui::Key::Delete).expect("the side deleted");
    driver.settle().expect("settled");
    let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
    let corners = vec![Aim::Sheet(Point2 { x: 25.0, y: 0.0 }), Aim::Sheet(Point2 { x: 35.0, y: 10.0 })];
    driver.use_tool(&ToolUse::drawn(rect, corners)).expect("a new square");
    driver.finish_open().expect("the sketch left");
    driver.settle().expect("settled");
    driver.open_row(node).expect("the loft reopened");
    driver.settle().expect("settled");
    let before = refusals(&driver).len();
    let sections = qymcad_tool::SlotKey::of(code!("sections"));
    let kept = driver.harness().held(|tool| tool.state.values(&sections).len()).unwrap_or_default();
    // the sheet of the plane thirty above lies over the world's XY
    driver.click_aim(&Aim::Face(Point3 { x: 30.0, y: 5.0, z: 30.0 })).expect("the new square clicked");
    driver.settle().expect("settled");
    let taken = driver.harness().held(|tool| tool.state.values(&sections).len()).unwrap_or_default();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let held = driver.harness().held(|_| ()).is_some();
    let refused: Vec<String> = refusals(&driver).into_iter().skip(before).collect();
    let AnyId::Node(id) = node else { panic!("the loft is a node") };
    let state = driver.harness().read(|read| read.derived().node(id).map(|n| n.outcome.clone())).flatten();
    let saved = driver.home().file("reopen-lost-section.qcad");
    if let Some(folder) = saved.parent() {
        std::fs::create_dir_all(folder).expect("a folder for the file");
    }
    driver.save_as(&saved).expect("saved");
    let opened = driver.open(&saved);
    driver.quit();
    assert!(
        kept == 1 && taken == 2 && !held && refused.is_empty() && state == Some(NodeOutcome::Built) && opened.is_ok(),
        "reopened {kept} sections, {taken} after the click; held {held}, refused {refused:?}, the loft {state:?}, \
         opened {opened:?}"
    );
}

/// A CIRCULAR PATTERN WHOSE AXIS LINE WAS DRAWN AGAIN, REOPENED, TAKES THE NEW LINE BY A CLICK AND APPLIES: the block
/// repeated twice over 30 deg about an upright line of a sketch on XZ at x = 50; in that sketch the line deleted and
/// one drawn at x = 60; the pattern reopened by its row - the lost line is not kept as its axis - the new line clicked,
/// Enter: nothing refused, the tool put down, the pattern built about a line its sketch still draws. Reported
/// behaviour: a feature whose sketch was drawn again kept the lost part taken and a new one could not be picked.
#[test]
fn a_circular_pattern_whose_axis_line_was_drawn_again_reopened_takes_the_new_line_by_a_click_and_applies() {
    let mut driver = start("reopen-lost-axis");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    sketch(&mut driver, crate::part_profile::PLANE_XZ, |driver| {
        let line = driver.tool("sketch", code!("line")).expect("the line tool");
        // the sheet of XZ: its x along the world's X, its y along the world's Z
        let ends = vec![Aim::Sheet(Point2 { x: 50.0, y: 0.0 }), Aim::Sheet(Point2 { x: 50.0, y: 20.0 })];
        driver.use_tool(&ToolUse::drawn(line, ends)).expect("the axis line");
    });
    let axis_sketch = *sketches(&driver).last().expect("the sketch of the axis");
    driver.clear_selection().expect("nothing selected");
    let pattern = driver.tool("part", code!("array-circular")).expect("the circular pattern");
    let pick = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("about")),
        choice: qymcad_tool::ChoiceKey::of(code!("pick")),
    };
    let picks = vec![Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), Aim::Space(Point3 { x: 50.0, y: 0.0, z: 10.0 })];
    let values = vec![Typed::number(code!("copies"), 2.0), Typed::number(code!("angle"), 30.0)];
    driver.use_tool(&ToolUse { modes: vec![pick], ..ToolUse::of(pattern, picks, values) }).expect("the pattern");
    let node = driver.last_node(Some(FeatureCode::CircularArray)).expect("GUARD: the pattern laid");
    driver.open_row(axis_sketch).expect("the sketch of the axis opened");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Sheet(Point2 { x: 50.0, y: 10.0 })).expect("the line selected");
    driver.key(egui::Key::Delete).expect("the line deleted");
    driver.settle().expect("settled");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let ends = vec![Aim::Sheet(Point2 { x: 60.0, y: 0.0 }), Aim::Sheet(Point2 { x: 60.0, y: 20.0 })];
    driver.use_tool(&ToolUse::drawn(line, ends)).expect("a new line drawn");
    driver.finish_open().expect("the sketch left");
    driver.settle().expect("settled");
    driver.open_row(node).expect("the pattern reopened");
    driver.settle().expect("settled");
    let before = refusals(&driver).len();
    let axis = qymcad_tool::SlotKey::of(code!("axis"));
    let kept = driver.harness().held(|tool| tool.state.values(&axis).len()).unwrap_or_default();
    driver.click_aim(&Aim::Space(Point3 { x: 60.0, y: 0.0, z: 10.0 })).expect("the new line clicked");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let held = driver.harness().held(|_| ()).is_some();
    let refused: Vec<String> = refusals(&driver).into_iter().skip(before).collect();
    let AnyId::Node(id) = node else { panic!("the pattern is a node") };
    let state = driver.harness().read(|read| read.derived().node(id).map(|n| n.outcome.clone())).flatten();
    driver.quit();
    assert!(
        kept == 0 && !held && refused.is_empty() && state == Some(NodeOutcome::Built),
        "reopened with {kept} axes kept; held {held}, refused {refused:?}, the pattern {state:?}"
    );
}
