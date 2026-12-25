//! THE TOOL "DRILL HOLES" BY ITS RULES, from the click: the rim of the hole of the block drilled through, selected
//! before the command, is taken at once and the path of the drill drawn before Enter; Enter adds the drilling of that
//! hole as one step, its drill the diameter of the hole, and undo takes it back. Its row "Drill 1" double-clicked
//! reopens "Drill holes" on it: the drill typed changes the drilling as one step.

use qymcad_cam::{DrillRecord, OperationKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::cam_section;

/// The pixels of the picture of the view near the colours a drilling is drawn in: its moves through the air and its
/// strokes down.
fn drill_pixels(driver: &mut Driver) -> usize {
    driver
        .pixels_of(&[qymcad_scheme::Role::ToolpathPlunge, qymcad_scheme::Role::ToolpathRapid])
        .expect("a picture of the view")
}

/// The rim of the hole of the block clicked, and "Drill holes" run, left in hand.
pub(crate) fn drill_on_the_rim(driver: &mut Driver) {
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
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-drill-row"), 1);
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

/// THE PROGRAM OF A DRILLING IS WRITTEN WITH ITS DRILL: the drilling of the hole made and the programs of its setup
/// written through the window "Programs": the one file changes the drill in (T2) and goes down the hole, as the cycle
/// of its controller or spelt out.
#[test]
fn the_program_of_a_drilling_is_written_with_its_drill_and_its_cycle() {
    let mut driver = crate::start("machining-drill-written");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    drill_on_the_rim(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let files = crate::machining_programs::setup_written(&mut driver, 1);
    let [to] = files.as_slice() else { panic!("one file for the one drilling: {files:?}") };
    let program = std::fs::read_to_string(to).expect("the program is written");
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

/// "SAME DIAMETER" STANDS IN THE BOX OF BORING AND OF THREAD MILLING TOO: the rim of one hole of 6 clicked, the command
/// run, "Same diameter" pressed, Enter: one operation round the two holes of 6, none of 10.
#[test]
fn same_diameter_takes_every_hole_of_the_diameter_for_a_boring_and_a_thread_milling() {
    for command in [code!("bore"), code!("thread-mill")] {
        let mut driver = crate::start("machining-helix-same");
        Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
        let rim = Aim::Edge(Point3 { x: 8.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
        let ends = qymcad_harness::RunEnds::InHand;
        qymcad_harness::run_on(&mut driver, qymcad_harness::RunOn { aim: &rim, command: command.clone(), ends })
            .expect("the tool in hand");
        // a cutter that goes into a hole of 6
        crate::machining::choose_typed(&mut driver);
        driver.type_field(&FieldKey::of(code!("diameter")), "4").expect("the diameter typed");
        same_diameter_applied(&mut driver);
        let made = holes_taken(&driver);
        let said = driver.harness().words_since(0);
        driver.quit();
        assert_eq!(made.len(), 1, "{command:?}: not one operation: {said:?}");
        let wide: Vec<f64> = made[0].holes.iter().map(|hole| hole.diameter.mm).collect();
        assert!(wide.len() == 2 && wide.iter().all(|mm| (mm - 6.0).abs() < 1e-6), "{command:?}: holes of {wide:?}");
    }
}

/// "Same diameter" pressed and the operation made.
fn same_diameter_applied(driver: &mut Driver) {
    driver.press(key!("cam-drill-same-diameter")).expect("Same diameter pressed");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
}

/// "SAME DIAMETER" ON A CIRCLE OF A SKETCH TAKES EVERY CIRCLE OF THAT DIAMETER OF THE SKETCH, whether its line or its
/// centre is clicked, and neither a circle of another diameter nor a lone point; on a lone point, every lone point.
#[test]
fn same_diameter_takes_the_circles_of_a_sketch_of_the_diameter_of_the_one_picked() {
    let on_top = |at: qymcad_math::Point2| Point3 { x: at.x, y: at.y, z: qymcad_tool::kit::BLOCK.height };
    let circle = qymcad_harness::SPOT_CIRCLE;
    let on_line = Aim::Edge(on_top(qymcad_math::Point2 { x: circle.x, y: circle.y + qymcad_harness::SPOT_RADIUS }));
    let picks = [(on_line, 2), (Aim::Vertex(on_top(circle)), 2), (Aim::Vertex(on_top(qymcad_harness::LONE_SPOT)), 1)];
    for (pick, wanted) in picks {
        let mut driver = crate::start("machining-sketch-same");
        Fixture::SpottedBlockOnSetup.build(&mut driver).expect("the block with a sketch of a circle and a point");
        qymcad_harness::press_machining(&mut driver).expect("the CAD worked in");
        let sketch =
            driver.harness().read(|read| read.doc().sketches().iter().last().map(|sketch| sketch.id)).flatten();
        driver.open_row(qymcad_doc::AnyId::Sketch(sketch.expect("the sketch"))).expect("the sketch opened");
        driver.settle().expect("settled");
        for (centre, radius) in [((25.0, 8.0), qymcad_harness::SPOT_RADIUS), ((10.0, 22.0), 4.0)] {
            let centre = qymcad_math::Point2 { x: centre.0, y: centre.1 };
            qymcad_harness::circle(&mut driver, centre, radius).expect("a circle more");
        }
        driver.finish_open().expect("the sketch finished");
        driver.settle().expect("the rebuild lands");
        qymcad_harness::press_machining(&mut driver).expect("the Machining worked in");
        driver.run_named(qymcad::harness::MACHINING, code!("drill")).expect("the command taken");
        driver.settle().expect("the program comes to rest");
        driver.click_aim(&pick).expect("the place clicked");
        driver.settle().expect("the program comes to rest");
        same_diameter_applied(&mut driver);
        let made = holes_taken(&driver);
        let said = driver.harness().words_since(0);
        driver.quit();
        let counts: Vec<usize> = made.iter().map(|one| one.holes.len()).collect();
        assert_eq!(counts, [wanted], "{pick:?}: {said:?}");
    }
}

/// "FIND HOLES" FROM A SETUP TURNED OVER DRILLS THE HOLE FROM BELOW, from the click: the setup of the block drilled
/// through reopened from its row, "Turned over" chosen, Enter; "Find holes" run on the copy - its one hole
/// drilled up the world, from the bottom of the block.
#[test]
fn find_holes_from_a_setup_turned_over_drills_the_hole_from_below() {
    let mut driver = crate::start("machining-find-holes-below");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    crate::machining_setup::turned_over(&mut driver);
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    let run = qymcad_harness::RunOn { aim: &top, command: code!("find-holes"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("the holes found");
    let made = drillings(&driver);
    driver.quit();
    assert_eq!(made.len(), 1, "one drilling of the one hole");
    let down = made[0].holes.holes.holes.first().map(|hole| hole.down.get().z);
    assert!(down.is_some_and(|z| z > 0.99), "the hole is not drilled up the world from below: {down:?}");
}

/// THE CIRCLE AND THE LONE POINT OF A SKETCH ON THE TOP OF THE BLOCK ARE DRILLED THROUGH IT: the circle clicked with
/// "Drill holes" in hand and Enter make a drilling of its diameter, 6 mm, through the 10 mm of the block under it; the
/// lone point clicked the same way is drilled as wide as the drill typed, 4 mm; "To a depth" chosen with 3 mm typed
/// stops the tip 3 mm under the top. Each a drilling of a sketch, so no bringing in of the block makes it stale.
#[test]
fn the_circle_and_the_lone_point_of_a_sketch_on_the_block_are_drilled_through_it() {
    let mut driver = crate::start("machining-drill-sketch");
    Fixture::SpottedBlockOnSetup.build(&mut driver).expect("the block with a sketch of a circle and a point");
    let height = qymcad_tool::kit::BLOCK.height;
    // the sketch is shown while a tool that takes it is in hand: the command is taken first, then the click
    let rim = Point3 { x: 10.0, y: 13.0, z: height };
    qymcad_harness::run_on_line(&mut driver, code!("drill"), rim).expect("the circle clicked with the command in hand");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.escape().expect("the tool put down");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    driver.run_named(qymcad::harness::MACHINING, code!("drill")).expect("the command taken");
    driver.settle().expect("the program comes to rest");
    driver.click_aim(&Aim::Vertex(Point3 { x: 30.0, y: 20.0, z: height })).expect("the point clicked");
    driver.settle().expect("the program comes to rest");
    crate::machining::choose_typed(&mut driver);
    driver.type_field(&FieldKey::of(code!("drill-diameter")), "4").expect("the drill typed");
    let depth = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("bottom")),
        choice: qymcad_tool::ChoiceKey::of(code!("depth")),
    };
    crate::part_dress::choose(&mut driver, &depth);
    driver.type_field(&FieldKey::of(code!("depth")), "3").expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = drillings(&driver);
    driver.quit();
    assert_eq!(made.len(), 2, "a drilling of the circle and one of the point");
    for one in &made {
        assert!(one.holes.holes.sketch().is_some(), "a drilling not of the sketch: {:?}", one.holes.holes.from);
        let [hole] = one.holes.holes.holes.as_slice() else { panic!("{:?}", one.holes.holes.holes) };
        assert!((hole.depth.mm - height).abs() <= 1e-6, "the hole runs {} through the block", hole.depth.mm);
        assert!((hole.top.z - height).abs() <= 1e-6, "the hole starts at {} not on the top", hole.top.z);
        assert!(
            (hole.diameter.mm - one.drill).abs() <= 1e-6,
            "a hole of {} by a drill of {}",
            hole.diameter.mm,
            one.drill
        );
    }
    assert!((made[0].drill - 6.0).abs() <= 1e-6, "the circle is drilled by a drill of {}", made[0].drill);
    assert!((made[1].drill - 4.0).abs() <= 1e-6, "the point is drilled by a drill of {}", made[1].drill);
    assert_eq!(made[1].holes.heights.bottom, qymcad_cam::DrillBottom::Depth { depth: qymcad_math::Length::mm(3.0) });
}

/// "FIND HOLES" CUTS A COUNTERBORE BEFORE THE HOLE UNDER IT: the block given a counterbored hole on its top (6 across,
/// its recess 12 across and 4 deep), brought into the Machining and set up, "Find holes" on its top and Enter: the
/// recess by a counterbore of 12 first, then the hole by a drill of 6, from the floor the counterbore left.
#[test]
fn find_holes_cuts_a_counterbore_before_the_hole_under_it() {
    let mut driver = crate::start("machining-find-counterbore");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    driver.take(&hole).expect("taken");
    let height = qymcad_tool::kit::BLOCK.height;
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the top");
    let counterbore = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("shape")),
        choice: qymcad_tool::ChoiceKey::of(code!("counterbore")),
    };
    crate::part_dress::choose(&mut driver, &counterbore);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    let top = Aim::Face(Point3 { x: 3.0, y: 3.0, z: height });
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the block brought in");
    let run = qymcad_harness::RunOn { aim: &top, command: code!("setup"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("the setup");
    let run = qymcad_harness::RunOn { aim: &top, command: code!("find-holes"), ends: qymcad_harness::RunEnds::Applied };
    qymcad_harness::run_on(&mut driver, run).expect("the holes found");
    let made = drillings(&driver);
    let section = cam_section(&driver);
    driver.quit();
    let tools: Vec<String> = section
        .operations()
        .filter_map(|entry| section.tool(entry.op.tool).map(|tool| format!("{:?}", tool.record.shape)))
        .collect();
    assert_eq!(made.len(), 2, "a counterbore and a drilling: {tools:?}");
    assert!((made[0].drill - 12.0).abs() < 1e-6, "the recess is not cut first: {tools:?}");
    assert!(tools[0].starts_with("Counterbore"), "the recess is cut by {}", tools[0]);
    assert!((made[1].drill - 6.0).abs() < 1e-6, "the hole is not drilled after: {tools:?}");
}

/// The holes every operation of holes of the plan goes down or round: a drilling, a boring, a thread milling.
fn holes_taken(driver: &Driver) -> Vec<qymcad_cam::HolesTaken> {
    cam_section(driver).operations().filter_map(|entry| entry.op.kind.holes().cloned()).collect()
}

/// THE HOLES OF TWO PARTS ARE MADE BY ONE TAKE OF EACH COMMAND OF HOLES, from the click: two blocks of an assembly,
/// each with a hole, set up together; the rims of both holes selected, "Drill holes", "Bore" or "Mill a thread" run,
/// Enter - an operation to each part, each of the hole of its own part, as one step undone at once. Reported
/// behaviour: the holes of two parts could not be drilled ("The faces and edges are of two parts").
#[test]
fn the_holes_of_two_parts_selected_before_a_command_of_holes_are_made_each_in_its_part_as_one_step() {
    for command in [code!("drill"), code!("bore"), code!("thread-mill")] {
        let mut driver = crate::start("machining-holes-two-parts");
        Fixture::TwoHoledBlocksOnSetup.build(&mut driver).expect("two holed blocks on one setup");
        let height = qymcad_tool::kit::BLOCK.height;
        // a point of the rim of each hole 20 across at (20, 15) of its block, the second block 60 along X
        let rims = [Aim::Edge(Point3 { x: 20.0, y: 5.0, z: height }), Aim::Edge(Point3 { x: 80.0, y: 5.0, z: height })];
        driver.select(&rims).expect("the rims of both holes selected");
        driver.settle().expect("the program comes to rest");
        let steps = driver.undo_steps().expect("the steps");
        driver.run_named(qymcad::harness::MACHINING, command.clone()).expect("the command of holes");
        driver.settle().expect("the program comes to rest");
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let made = holes_taken(&driver);
        let after = driver.undo_steps().expect("the steps");
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        let undone = holes_taken(&driver).len();
        let said = driver.harness().words_since(0);
        driver.quit();
        assert_eq!(made.len(), 2, "{command:?}: an operation to each part is not made: {said:?}");
        assert_ne!(made[0].part, made[1].part, "{command:?}: the two operations make the holes of one part");
        assert!(made.iter().all(|one| one.holes.len() == 1), "{command:?}: each does not make its one hole");
        assert_eq!(after, steps + 1, "{command:?}: the operations are not one step");
        assert_eq!(undone, 0, "{command:?}: one undo does not take both back");
    }
}

/// A THREAD IS CUT ON A ROD, from the click: the rim of a bar 20 across selected, "Mill a thread" run, "On a rod"
/// chosen of the drop-down, Enter - one thread milling as wide as the bar, on its outside.
#[test]
fn a_thread_on_a_rod_is_milled_as_wide_as_the_rod_once_the_rod_is_chosen() {
    let mut driver = crate::start("machining-thread-on-a-rod");
    Fixture::CylinderBody.build(&mut driver).expect("the bar 20 across, 10 high about (20, 15)");
    qymcad_harness::part_set_up(&mut driver, &Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("set up");
    let rim = Aim::Edge(Point3 { x: 20.0, y: 5.0, z: 10.0 });
    let ends = qymcad_harness::RunEnds::InHand;
    let run = qymcad_harness::RunOn { aim: &rim, command: code!("thread-mill"), ends };
    qymcad_harness::run_on(&mut driver, run).expect("the tool in hand");
    let on_rod = crate::machining_entry::Chosen { group: code!("thread-side"), choice: code!("on-rod") };
    crate::machining_entry::choose(&mut driver, on_rod);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    let threads: Vec<_> = section
        .operations()
        .filter_map(
            |entry| if let OperationKind::Thread(record) = &entry.op.kind { Some(record.clone()) } else { None },
        )
        .collect();
    let said = driver.harness().words_since(0);
    driver.quit();
    assert_eq!(threads.len(), 1, "not one thread milling: {said:?}");
    let thread = &threads[0];
    assert_eq!(thread.thread.side, qymcad_curve2::thread::ThreadSide::External, "the thread is not on the rod");
    assert!((thread.thread.nominal.mm - 20.0).abs() < 1e-6, "a thread of {} on a rod of 20", thread.thread.nominal.mm);
    assert_eq!(thread.holes.holes.len(), 1, "not on the one rod");
}

/// A CONE IS FED TO THE WIDTH TYPED AT THE TOP: the circle 6 across of the sketch on the block spotted by the countersink
/// of 10.4 mm, "Width at the top" chosen for its bottom and 8 typed; the drilling holds that width, and its row
/// reopened shows it.
#[test]
fn a_countersink_is_fed_to_the_width_typed_at_the_top_and_reopens_on_it() {
    let mut driver = crate::start("machining-drill-across");
    Fixture::SpottedBlockOnSetup.build(&mut driver).expect("the block with a sketch of a circle and a point");
    let rim = Point3 { x: 10.0, y: 13.0, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(&mut driver, code!("drill"), rim).expect("the circle clicked with the command in hand");
    let cone = crate::machining_tools::tool_named(&driver, "countersink 10.4 mm");
    crate::part_dress::choose(&mut driver, &cone);
    let across = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("bottom")),
        choice: qymcad_tool::ChoiceKey::of(code!("across")),
    };
    crate::part_dress::choose(&mut driver, &across);
    driver.type_field(&FieldKey::of(code!("across")), "8").expect("the width typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = drillings(&driver);
    driver.put_down().expect("nothing in hand");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-drill-row"), 1);
    driver.double_click_words(&row).expect("the row of the drilling double-clicked");
    driver.settle().expect("the program comes to rest");
    let shown = driver.field_text("across");
    driver.quit();
    let [one] = made.as_slice() else { panic!("one drilling is made, not {}", made.len()) };
    let wanted = qymcad_cam::DrillBottom::AcrossMouth { across: qymcad_math::Length::mm(8.0) };
    assert_eq!(one.holes.heights.bottom, wanted, "the bottom the drilling holds");
    assert_eq!(shown.as_deref(), Some("8"), "the width the drilling reopened shows");
}
