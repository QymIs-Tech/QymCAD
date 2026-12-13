//! THE TOOL OF AN OPERATION CHOSEN ON ITS BAR, from the click: a contour of the top made with the fresh end mill puts
//! T1 in the table of tools; a second contour with a cutter of the built-in library chosen on its bar copies it into
//! the table as T2, where it came from kept; a third with T1 chosen cuts with T1 and puts nothing in the table.

use qymcad_cam::{CamSection, LibraryCutter, ToolOrigin};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn};
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use crate::machining::cam_section;

/// "Cut contour" run on the top of the copy of the block, the tool `choice` chosen on its bar, Enter.
fn contour_with(driver: &mut Driver, choice: &str) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour on the top");
    let chosen = qymcad_value::Code::new(choice).expect("a key of a choice");
    let mode = ModeIs { group: ModeKey::of(code!("tool")), choice: ChoiceKey::of(chosen) };
    driver.set_mode(&mode).unwrap_or_else(|why| panic!("the tool {choice} chosen on the bar: {why:?}"));
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
}

/// The number of the tool each operation of `section` names, in the order of the plan.
fn numbers(section: &CamSection) -> Vec<u32> {
    section.operations().filter_map(|entry| section.tool(entry.op.tool).map(|tool| tool.number)).collect()
}

#[test]
fn a_cutter_of_a_library_chosen_on_the_bar_is_copied_into_the_table_and_a_tool_of_the_table_is_cut_with_as_it_is() {
    let mut driver = crate::start("machining-tool-chosen");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("a contour with the fresh end mill");
    let first = cam_section(&driver);
    let t1 = first.tools().next().map(|entry| entry.id).expect("the fresh end mill in the table");
    // the fifth cutter of "Router, starting set": the end mill of 6 mm with three flutes
    contour_with(&mut driver, "lib-0-4");
    let second = cam_section(&driver);
    contour_with(&mut driver, &format!("tool-{}", t1.raw()));
    let third = cam_section(&driver);
    driver.quit();
    assert_eq!(numbers(&second), vec![1, 2], "the cutter of the library is not T2");
    let copied = second.operations().nth(1).and_then(|entry| second.tool(entry.op.tool)).expect("the copy");
    let from =
        LibraryCutter { library: qymcad_home::ResourceId::declared("router-start"), key: "flat-6-3f".to_owned() };
    assert_eq!(copied.origin, ToolOrigin::Library(from), "where the copy came from is lost");
    assert_eq!(copied.record.shape.flutes(), 3, "not the cutter of three flutes");
    assert_eq!(numbers(&third), vec![1, 2, 1], "the third contour does not cut with T1");
    assert_eq!(third.tools().count(), 2, "choosing T1 put another tool in the table");
}

#[test]
fn an_operation_reopened_from_its_row_stands_on_its_own_tool_and_a_drill_of_a_library_drills_its_holes() {
    let mut driver = crate::start("machining-tool-reopened");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let rim = Aim::Edge(qymcad_math::Point3 { x: 30.0, y: 15.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &rim, command: code!("drill"), ends: RunEnds::InHand })
        .expect("Drill holes on the rim");
    // the last cutter of "Router, starting set": the drill of 8 mm
    let drill = ModeIs { group: ModeKey::of(code!("tool")), choice: ChoiceKey::of(code!("lib-0-16")) };
    driver.set_mode(&drill).expect("the drill of the library chosen on the bar");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    let section = cam_section(&driver);
    let held = section.operations().next().expect("the drilling");
    let tool = section.tool(held.op.tool).expect("its drill in the table");
    assert!((tool.diameter().mm - 8.0).abs() < 1e-9, "not the drill of 8: {tool:?}");
    assert!(matches!(tool.origin, ToolOrigin::Library(_)), "where the drill came from is lost");
    let row = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("cam-plan-drill-row"))
            .with("number", qymcad_phrase::Arg::count(1_u32)),
    );
    driver.double_click_words(&row).expect("the row of the drilling double-clicked");
    driver.settle().expect("the program comes to rest");
    let chosen = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("tool"))).cloned()).flatten();
    driver.quit();
    let own = qymcad_value::Code::new(&format!("tool-{}", held.op.tool.raw())).expect("a key");
    assert_eq!(chosen, Some(ChoiceKey::of(own)), "the drilling reopened does not stand on its own drill");
}
