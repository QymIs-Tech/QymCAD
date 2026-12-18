//! THE ACTIVE SETUP, from the click: the button of the row of a setup makes it the one new work goes into - every
//! operation, the holes found and a manual step alike - as one step that undo, redo and a saved file keep; a part it
//! does not hold goes into the only setup with it, said before Enter, and is refused in words where several hold it.

use qymcad_harness::{Driver, Fixture, RowButton, RunEnds, RunOn, active_setup_place, plan_row_words, run_on};
use qymcad_math::Point3;
use qymcad_math::work::{self, WorkKind};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, Code, code};

use crate::machining::{cam_section, setups_of_rows};

/// The button of the row of the setup standing `place`-th from 1 pressed, which makes it the active one.
fn activate(driver: &mut Driver, place: u32) {
    let row = plan_row_words(driver, key!("cam-plan-setup-row"), place);
    let button = RowButton { words: &row, glyph: egui_phosphor::regular::CIRCLE };
    driver.press_row_button(button).expect("the button of the setup pressed");
}

fn top() -> Aim {
    Aim::Face(Point3 { x: 36.0, y: 26.0, z: qymcad_tool::kit::BLOCK.height })
}

/// `command` run on what `aim` clicks and applied as it offers itself.
fn applied(driver: &mut Driver, aim: &Aim, command: Code) {
    run_on(driver, RunOn { aim, command, ends: RunEnds::Applied }).expect("the command run and applied");
}

#[test]
fn a_setup_made_active_in_the_plan_takes_every_new_row_and_undo_redo_and_a_file_keep_it() {
    let mut driver = crate::start("machining-active");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    applied(&mut driver, &top(), code!("setup"));
    assert_eq!(active_setup_place(&driver), Some(1), "the setup just made is not the active one");
    activate(&mut driver, 1);
    assert_eq!(active_setup_place(&driver), Some(0), "the button of its row does not make a setup active");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(active_setup_place(&driver), Some(1), "undo leaves the setup active");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(active_setup_place(&driver), Some(0), "redo does not make it active again");
    applied(&mut driver, &top(), code!("contour"));
    applied(&mut driver, &top(), code!("pocket"));
    applied(&mut driver, &Aim::Edge(Point3 { x: 8.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height }), code!("drill"));
    applied(&mut driver, &top(), code!("find-holes"));
    driver.run_named(qymcad::harness::MACHINING, code!("manual")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    driver.type_text("Turn the clamp").expect("the words typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.put_down().expect("nothing in hand");
    let rows = setups_of_rows(&driver, |_| true);
    assert!(rows.len() >= 5, "GUARD: the rows are made: {rows:?}");
    assert!(rows.iter().all(|setup| *setup == 0), "a row is not in the active setup: {rows:?}");
    let path = driver.home().file("active.qcad");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder of the file");
    driver.save_as(&path).expect("saved");
    driver.open(&path).expect("opened");
    driver.settle().expect("the program comes to rest");
    assert_eq!(active_setup_place(&driver), Some(0), "the file opened has another active setup");
    driver.quit();
}

/// Two blocks, the second in one setup and then the first in `firsts` setups, the setup of the second made active: the
/// active setup is another part's when the first is cut.
fn blocks_set_up(driver: &mut Driver, firsts: usize) -> Aim {
    let tops = crate::machining::two_blocks_brought_in(driver);
    for _ in 0..firsts {
        applied(driver, &tops[0], code!("setup"));
    }
    applied(driver, &tops[1], code!("setup"));
    tops.into_iter().next().expect("the top of the first block")
}

#[test]
fn a_part_the_active_setup_lacks_goes_into_its_only_setup_and_the_tool_says_so_before_enter() {
    let mut driver = crate::start("machining-active-only");
    let first = blocks_set_up(&mut driver, 1);
    run_on(&mut driver, RunOn { aim: &first, command: code!("contour"), ends: RunEnds::InHand }).expect("in hand");
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let said = Phrase::new(key!("cam-op-setup-elsewhere")).with("setup", Arg::Text(setup));
    let shown = driver.widget(&driver.harness().say(&said)).is_some();
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let rows = setups_of_rows(&driver, |_| true);
    driver.quit();
    assert!(shown, "the setup it goes into is not said");
    assert_eq!(rows, vec![0]);
}

#[test]
fn a_part_of_several_setups_without_the_active_one_is_refused_in_words() {
    let mut driver = crate::start("machining-active-several");
    let first = blocks_set_up(&mut driver, 2);
    run_on(&mut driver, RunOn { aim: &first, command: code!("contour"), ends: RunEnds::InHand }).expect("in hand");
    let shown = driver.widget(&driver.say(key!("cam-op-setup-several"))).is_some();
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let refused = setups_of_rows(&driver, |_| true);
    qymcad_harness::choose_setup(&mut driver, 2).expect("the second setup chosen");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let chosen = setups_of_rows(&driver, |_| true);
    driver.quit();
    assert!(shown, "the several setups are not said");
    assert_eq!(refused, Vec::<usize>::new(), "a contour is made in a setup nobody chose");
    assert_eq!(chosen, vec![1], "the setup chosen on the bar does not take it");
}

#[test]
fn the_bytes_of_the_machining_are_read_once_however_many_frames_panels_and_steps_ask() {
    let mut driver = crate::start("machining-read-once");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    applied(&mut driver, &top(), code!("contour"));
    let start = work::done_here();
    run_on(&mut driver, RunOn { aim: &top(), command: code!("pocket"), ends: RunEnds::InHand }).expect("in hand");
    driver.frames_seen(20, |_| {});
    let asked = work::done_here();
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = work::done_here();
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let undone = work::done_here();
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    let redone = work::done_here();
    driver.undo().expect("undo");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let further = work::done_here();
    let rows = setups_of_rows(&driver, |_| true);
    driver.quit();
    assert_eq!(rows.len(), 0, "GUARD: the pocket and the contour are undone");
    assert_eq!(further.since(redone).of(WorkKind::SectionRead), 1, "GUARD: bytes not remembered are read, and counted");
    assert_eq!(asked.since(start).of(WorkKind::SectionRead), 0, "bytes read before are read again for a frame");
    assert_eq!(made.since(asked).of(WorkKind::SectionRead), 0, "the bytes an operation wrote are read back");
    assert_eq!(undone.since(made).of(WorkKind::SectionRead), 0, "the bytes of the step before are read again");
    assert_eq!(redone.since(undone).of(WorkKind::SectionRead), 0, "the bytes brought back are read again");
}

#[test]
fn a_click_and_a_double_click_on_a_setup_leave_the_active_one_as_it_was() {
    let mut driver = crate::start("machining-active-opened");
    Fixture::HolesBlockOnSetup.build(&mut driver).expect("the block with holes on its setup");
    applied(&mut driver, &top(), code!("setup"));
    let row = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    driver.press_words(&row).expect("the row of the setup clicked");
    driver.settle().expect("the program comes to rest");
    let clicked = active_setup_place(&driver);
    driver.double_click_words(&row).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let opened = driver.tool_in_hand().map(|tool| tool.tool.as_str().to_owned());
    driver.put_down().expect("nothing in hand");
    let place = active_setup_place(&driver);
    driver.quit();
    assert_eq!(opened.as_deref(), Some("setup"), "the setup is not opened");
    assert_eq!(clicked, Some(1), "a click makes a setup active");
    assert_eq!(place, Some(1), "a setup opened becomes the active one");
}

#[test]
fn a_part_of_several_setups_without_the_active_one_is_simulated_in_its_first() {
    let mut driver = crate::start("machining-active-simulated");
    let first = blocks_set_up(&mut driver, 2);
    run_on(&mut driver, RunOn { aim: &first, command: code!("simulate"), ends: RunEnds::InHand }).expect("in hand");
    // the row of the plan is not lit: the active setup is the third, so a lit "Setup 1" is the choice of the box
    let words = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let lit = driver.widgets(&words).iter().any(|node| node.ticked == Some(qymcad_settings::Switched::On));
    let place = active_setup_place(&driver);
    driver.quit();
    assert_eq!(place, Some(2), "GUARD: the active setup is the one of the other part");
    assert!(lit, "the simulation stands on a setup without the part");
}

#[test]
fn a_tool_in_hand_is_put_down_by_its_button_whatever_it_lacks_by_then() {
    let mut driver = crate::start("machining-active-lit");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    driver.run_named(qymcad::harness::MACHINING, code!("manual")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let row = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    crate::row_deleted(&mut driver, &row);
    driver.settle().expect("the program comes to rest");
    assert_eq!(active_setup_place(&driver), None, "GUARD: the setup is removed");
    let held = driver.tool_in_hand().is_some();
    let told = driver.harness().told_count();
    driver.run_named(qymcad::harness::MACHINING, code!("manual")).expect("the command pressed again");
    driver.settle().expect("the program comes to rest");
    let said = driver.harness().words_since(told);
    let after = driver.tool_in_hand();
    driver.quit();
    assert!(held, "GUARD: the tool stays in hand with no setup left");
    assert_eq!(after, None, "the tool is not put down: {said:?}");
}

/// AN ENGRAVING GOES ONTO THE BODY OF THE ACTIVE SETUP: the block split 5 under its top, a line drawn on it, both
/// pieces brought in, the upper one in two setups and the lower one in the active one - the line is of the part of
/// both.
#[test]
fn an_engraving_of_a_part_of_two_bodies_goes_onto_the_body_the_active_setup_holds() {
    let mut driver = crate::start("machining-active-two-bodies");
    Fixture::Block.build(&mut driver).expect("the block");
    let split = driver.tool("part", code!("split-body")).expect("the tool");
    let below = qymcad_harness::Typed::number(code!("offset"), -5.0);
    driver.use_tool(&qymcad_harness::ToolUse::of(split, vec![top()], vec![below])).expect("the block split");
    qymcad_harness::sketch_on(&mut driver, top()).expect("a sketch on the top");
    let ends = [qymcad_math::Point2 { x: 5.0, y: 5.0 }, qymcad_math::Point2 { x: 25.0, y: 5.0 }];
    qymcad_harness::lines(&mut driver, &ends).expect("the line drawn");
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the program comes to rest");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    let lower = Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 });
    for piece in [&top(), &lower] {
        qymcad_harness::bring_in_at(&mut driver, piece).expect("a piece brought in");
    }
    // the lower piece, brought in over the place of the upper one, is laid beside it on the table
    let aside = cam_section(&driver).parts().last().expect("the lower piece").part.laid_by;
    assert!(aside.x >= 40.0, "the lower piece is not laid beside the upper one: {aside:?}");
    let laid = Aim::Face(Point3 { x: 20.0, y: 0.0, z: 2.5 } + aside);
    for piece in [&top(), &laid, &top()] {
        applied(&mut driver, piece, code!("setup"));
    }
    activate(&mut driver, 2);
    assert_eq!(active_setup_place(&driver), Some(1), "GUARD: the setup of the lower piece is active");
    // the sketch is seen on the part of the active setup, the lower piece laid aside
    let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height } + aside;
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), line).expect("the line clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let rows = setups_of_rows(&driver, |_| true);
    driver.quit();
    assert_eq!(rows, vec![1], "the engraving is not in the active setup");
}
