//! THE TOOL "DRILL HOLES" BY ITS RULES, from the click: the rim of the hole of the block drilled through, selected
//! before the command, is taken at once and the path of the drill drawn before Enter; Enter adds the drilling of that
//! hole as one step, its drill the diameter of the hole, and undo takes it back. Its row "Drill 1" double-clicked
//! reopens "Drill holes" on it: the drill typed changes the drilling as one step.

use qymcad_cam::{DrillRecord, OperationKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::{cam_section, pixels_of};

/// The pixels of the picture of the view near the colours a drilling is drawn in: its moves through the air and its
/// strokes down.
fn drill_pixels(driver: &mut Driver) -> usize {
    pixels_of(driver, &[qymcad_scheme::Role::ToolpathPlunge, qymcad_scheme::Role::ToolpathRapid])
}

/// The rim of the hole of the block clicked, and "Drill holes" run, left in hand.
fn drill_on_the_rim(driver: &mut Driver) {
    let rim = Aim::Edge(Point3 { x: 20.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &rim, command: code!("drill"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("the command run on the rim of the hole");
}

/// A drilling the section holds: its record and the diameter of its drill, mm.
struct DrillMade {
    holes: DrillRecord,
    drill: f64,
}

/// The drillings the section holds, each with the diameter of the drill of the table it names.
fn drillings(driver: &Driver) -> Vec<DrillMade> {
    let section = cam_section(driver);
    section
        .operations()
        .filter_map(|entry| {
            let OperationKind::Drill(record) = &entry.op.kind else { return None };
            let drill = section.tool(entry.op.tool)?.diameter().mm;
            Some(DrillMade { holes: record.clone(), drill })
        })
        .collect()
}

#[test]
fn the_rim_of_a_hole_selected_before_drill_holes_is_drilled_by_a_drill_of_its_diameter_as_one_step() {
    let mut driver = crate::start("machining-drill-enter");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let before = drill_pixels(&mut driver);
    drill_on_the_rim(&mut driver);
    let drawn = drill_pixels(&mut driver);
    assert!(drawn > before + 50, "the path of the drill is not drawn before Enter: {drawn} pixels, {before} before");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = drillings(&driver);
    assert_eq!(made.len(), 1, "one drilling is made");
    assert_eq!(made[0].holes.holes.holes.len(), 1, "the hole of the rim is not the one drilled");
    assert!((made[0].drill - 20.0).abs() <= qymcad_math::tol::SAME_POINT.mm, "the drill");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the drilling is not one step");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(drillings(&driver).is_empty(), "undo left the drilling");
    driver.quit();
}

#[test]
fn a_drilling_is_reopened_from_its_row_by_its_own_tool_and_its_drill_changed_in_one_step() {
    let mut driver = crate::start("machining-drill-reopened");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    drill_on_the_rim(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = driver.harness().say(&Phrase::new(key!("cam-plan-drill-row")).with("number", Arg::count(1_u32)));
    driver.double_click_words(&row).expect("the row of the drilling double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    crate::machining::choose_typed(&mut driver);
    // the drill's diameter is a field of "Drill holes" alone
    driver.type_field(&FieldKey::of(code!("drill-diameter")), "12").expect("the drill typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = drillings(&driver);
    assert_eq!(made.len(), 1, "the drilling reopened was made again or lost, not changed");
    assert!((made[0].drill - 12.0).abs() <= qymcad_math::tol::SAME_POINT.mm, "the drill typed");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    driver.quit();
}

/// "FIND HOLES" FINDS THE HOLE OF THE BLOCK AND DRILLS IT AS ONE STEP: the top of the copy of the block drilled through
/// clicked, "Find holes" run, Enter: one drilling of its one hole, one step; undo takes it back.
#[test]
fn find_holes_on_the_block_drills_its_hole_as_one_step_and_undo_takes_it_back() {
    let mut driver = crate::start("machining-find-holes");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &top, command: code!("find-holes"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("the holes found");
    let made = drillings(&driver);
    assert_eq!(made.len(), 1, "one drilling to the one diameter");
    assert_eq!(made[0].holes.holes.holes.len(), 1, "the hole of the block");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "not one step");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(drillings(&driver).is_empty(), "undo left a drilling");
    driver.quit();
}

/// THE PROGRAM OF A DRILLING IS WRITTEN FROM ITS ROW: the drilling of the hole made, the button of its row "Drill 1"
/// pressed and the file chosen answered: the file changes the drill in (T2) and goes down the hole, as the cycle of
/// its controller or spelt out.
#[test]
fn the_program_of_a_drilling_is_written_from_its_row_with_its_drill_and_its_cycle() {
    let mut driver = crate::start("machining-drill-written");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    drill_on_the_rim(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = driver.harness().say(&Phrase::new(key!("cam-plan-drill-row")).with("number", Arg::count(1_u32)));
    let at = driver.widgets(&row).into_iter().find_map(|node| node.bounds).expect("the row of the drilling").center();
    let write =
        crate::button_on_row(&driver, at, egui_phosphor::regular::FILE_ARROW_DOWN).expect("the button of the row");
    driver.click(write).expect("the button pressed");
    driver.settle().expect("the program comes to rest");
    let offered = driver.harness().os().asked().last().and_then(|ask| ask.file_name.clone());
    let offered = offered.expect("the chooser offered no name");
    let to = driver.home().file(&format!("programs/{offered}"));
    std::fs::create_dir_all(to.parent().expect("a folder")).expect("the folder of the programs");
    driver.answer_file(&to).expect("the chooser answered");
    let program = std::fs::read_to_string(&to).expect("the program is written");
    assert!(program.contains("T2"), "the drill is not changed in:\n{program}");
    assert!(program.contains("G81") || program.contains("G1 Z"), "the hole is not drilled:\n{program}");
    driver.quit();
}

/// A drilling made: its drill and how many holes it drills.
#[derive(Debug)]
struct Drilled {
    diameter: f64,
    holes: usize,
}

/// "FIND HOLES" GROUPS THE HOLES BY DIAMETER AND LEAVES OUT ONE IT CANNOT DRILL: on the block with two holes of 6, one
/// of 10 and one into its front, its top clicked and "Find holes" run - each group said with its diameter and count,
/// the hole of the front counted as left out - and Enter: two drillings, of two holes of 6 and one of 10, one step.
#[test]
fn find_holes_makes_a_drilling_of_each_diameter_and_counts_the_hole_it_cannot_drill() {
    let mut driver = crate::start("machining-find-holes-groups");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let top = Aim::Face(Point3 { x: 36.0, y: 26.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &top, command: code!("find-holes"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("the tool in hand");
    let group = |diameter: f64, count: u32| {
        Phrase::new(key!("cam-find-holes-group"))
            .with("diameter", Arg::length_digits(diameter))
            .with("count", Arg::count(count))
    };
    for (said, what) in [(group(6.0, 2), "the group of 6"), (group(10.0, 1), "the group of 10")] {
        let words = driver.harness().say(&said);
        assert!(!driver.widgets(&words).is_empty(), "{what} is not said: {words}");
    }
    let left = driver.harness().say(&Phrase::new(key!("cam-find-holes-left")).with("count", Arg::count(1_u32)));
    assert!(!driver.widgets(&left).is_empty(), "the hole of the front is not counted as left out: {left}");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let mut made: Vec<Drilled> = drillings(&driver)
        .iter()
        .map(|made| Drilled { diameter: made.drill, holes: made.holes.holes.holes.len() })
        .collect();
    made.sort_by(|a, b| a.diameter.total_cmp(&b.diameter));
    assert_eq!(made.len(), 2, "not a drilling to each diameter: {made:?}");
    assert!((made[0].diameter - 6.0).abs() < 1e-6 && made[0].holes == 2, "the drilling of 6: {made:?}");
    assert!((made[1].diameter - 10.0).abs() < 1e-6 && made[1].holes == 1, "the drilling of 10: {made:?}");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "not one step");
    driver.quit();
}

/// "SAME DIAMETER" TAKES EVERY HOLE OF THE DIAMETER PICKED, AND ONLY THOSE: the rim of one hole of 6 clicked, "Drill
/// holes" run, "Same diameter" pressed, Enter: one drilling of the two holes of 6, none of 10.
#[test]
fn same_diameter_takes_every_hole_of_the_diameter_picked_and_no_other() {
    let mut driver = crate::start("machining-drill-same");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    let rim = Aim::Edge(Point3 { x: 8.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &rim, command: code!("drill"), ends: qymcad_harness::RunEnds::InHand };
    qymcad_harness::run_on(&mut driver, run).expect("the tool in hand");
    driver.press(key!("cam-drill-same-diameter")).expect("Same diameter pressed");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = drillings(&driver);
    assert_eq!(made.len(), 1, "one drilling");
    assert_eq!(made[0].holes.holes.holes.len(), 2, "not every hole of 6, or another: {:?}", made[0].holes.holes);
    assert!(
        made[0].holes.holes.holes.iter().all(|hole| (hole.diameter.mm - 6.0).abs() < 1e-6),
        "a hole of another diameter"
    );
    driver.quit();
}

/// "FIND HOLES" FROM A SETUP TURNED OVER DRILLS THE HOLE FROM BELOW, from the click: the setup of the block drilled
/// through reopened from its row, "The bottom (turned over)" chosen, Enter; "Find holes" run on the copy - its one hole
/// drilled up the world, from the bottom of the block.
#[test]
fn find_holes_from_a_setup_turned_over_drills_the_hole_from_below() {
    let mut driver = crate::start("machining-find-holes-below");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let row = driver.harness().say(&Phrase::new(key!("cam-plan-setup-row")).with("number", Arg::count(1_u32)));
    driver.double_click_words(&row).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let from = qymcad_tool::ModeKey::of(code!("from"));
    let bottom = qymcad_tool::ModeIs { group: from, choice: qymcad_tool::ChoiceKey::of(code!("bottom")) };
    driver.set_mode(&bottom).expect("the bottom chosen on the bar");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &top, command: code!("find-holes"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("the holes found");
    let made = drillings(&driver);
    driver.quit();
    assert_eq!(made.len(), 1, "one drilling of the one hole");
    let down = made[0].holes.holes.holes.first().map(|hole| hole.down.get().z);
    assert!(down.is_some_and(|z| z > 0.99), "the hole is not drilled up the world from below: {down:?}");
}
