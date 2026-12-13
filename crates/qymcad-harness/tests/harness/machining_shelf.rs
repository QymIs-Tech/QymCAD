//! THE PERSON'S OWN CONTROLLER, from the click: a controller put in the folder of the controllers before the start is
//! listed on the bar of "Set up" by the name its author gave it, beside the built-in ones; chosen there and applied,
//! the setup is written for it, and the program of a contour of that setup is offered with its extension.

use std::path::Path;

use qymcad_harness::{CheckHome, Driver, Fixture, Machine, RunEnds, RunOn};
use qymcad_home::ResourceKind;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use crate::machining::cam_section;

/// The person's own controller: the built-in GRBL written again under the id `my-router`, named "My router", its
/// programs written with the extension `tap`.
fn own_controller() -> String {
    include_str!("../../../qymcad-post/controllers/grbl.ron")
        .replacen("id: \"grbl\"", "id: \"my-router\"", 1)
        .replacen("name: \"GRBL 1.1\"", "name: \"My router\"", 1)
        .replacen("extension: \"nc\"", "extension: \"tap\"", 1)
}

/// The chooser of the file of the program of the row `row` of the plan, opened by the button of the row: the name it
/// offered.
fn offered_for(driver: &mut Driver, row: &str) -> String {
    let at = driver.widgets(row).into_iter().find_map(|node| node.bounds).expect("the row").center();
    let write =
        crate::button_on_row(driver, at, egui_phosphor::regular::FILE_ARROW_DOWN).expect("the button of the row");
    driver.click(write).expect("the button pressed");
    driver.settle().expect("the program comes to rest");
    driver.harness().os().asked().last().and_then(|ask| ask.file_name.clone()).expect("the chooser offered no name")
}

#[test]
fn a_controller_of_the_persons_folder_is_chosen_on_the_bar_of_set_up_and_its_program_takes_its_extension() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-own-controller").expect("a home");
    let text = own_controller();
    crate::put_resource(
        &home,
        &crate::ResourceFile { kind: ResourceKind::Controller, name: "my-router.ron", text: &text },
    );
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let setup = driver.harness().say(&Phrase::new(key!("cam-plan-setup-row")).with("number", Arg::count(1_u32)));
    driver.double_click_words(&setup).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let own = ModeIs { group: ModeKey::of(code!("controller")), choice: ChoiceKey::of(code!("my-router")) };
    driver.set_mode(&own).expect("\"My router\" chosen on the bar");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let written_for =
        cam_section(&driver).setups().next().map(|entry| entry.setup.kit.controller().as_str().to_owned());
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the contour of the top made");
    let contour = driver.harness().say(&Phrase::new(key!("cam-plan-contour-row")).with("number", Arg::count(1_u32)));
    let offered = offered_for(&mut driver, &contour);
    driver.quit();
    assert_eq!(written_for.as_deref(), Some("my-router"), "the setup is not written for the controller chosen");
    let extension = Path::new(&offered).extension().and_then(|extension| extension.to_str());
    assert_eq!(extension, Some("tap"), "the program is offered as {offered}, not with the extension of My router");
}

/// EVERY BUILT-IN CONTROLLER IS CHOSEN ON THE BAR OF "SET UP" AND WRITES THE CONTOUR, from the click: the setup of
/// the block reopened from its row, the controller chosen, Enter; the program of the contour of that setup offered
/// with the extension of the controller. The one the setup is made with, GRBL, is chosen last.
#[test]
fn every_built_in_controller_is_chosen_on_the_bar_of_set_up_and_its_program_takes_its_extension() {
    struct Case {
        id: &'static str,
        extension: &'static str,
    }
    let case = |id, extension| Case { id, extension };
    let cases = [
        case("linuxcnc", "ngc"),
        case("fanuc-0i", "nc"),
        case("mach3", "tap"),
        case("mach4", "tap"),
        case("haas-ngc", "nc"),
        case("sinumerik-iso", "mpf"),
        case("sinumerik", "mpf"),
        case("grbl", "nc"),
    ];
    let mut driver = crate::start("machining-built-in-controllers");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the contour of the top made");
    let setup = driver.harness().say(&Phrase::new(key!("cam-plan-setup-row")).with("number", Arg::count(1_u32)));
    let contour = driver.harness().say(&Phrase::new(key!("cam-plan-contour-row")).with("number", Arg::count(1_u32)));
    let mut faults = Vec::new();
    for case in cases {
        driver.double_click_words(&setup).expect("the row of the setup double-clicked");
        driver.settle().expect("the program comes to rest");
        let code = qymcad_value::Code::new(case.id).expect("an id is a code");
        let chosen = ModeIs { group: ModeKey::of(code!("controller")), choice: ChoiceKey::of(code) };
        driver.set_mode(&chosen).unwrap_or_else(|why| panic!("{} chosen on the bar: {why:?}", case.id));
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        let written_for =
            cam_section(&driver).setups().next().map(|entry| entry.setup.kit.controller().as_str().to_owned());
        let offered = offered_for(&mut driver, &contour);
        // the chooser answered, so the next click reaches the plan
        let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(&offered);
        driver.answer_file(&file).expect("the chooser answered");
        let extension = Path::new(&offered).extension().and_then(|extension| extension.to_str()).map(str::to_owned);
        if written_for.as_deref() != Some(case.id) || extension.as_deref() != Some(case.extension) {
            faults.push(format!(
                "{}: the setup is written for {written_for:?}, the program offered as {offered}",
                case.id
            ));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A MACHINE OF THE PERSON'S FOLDER THAT DOES NOT READ IS SAID AT THE START: a profile whose travel of X is zero, put
/// in the folder of the machines before the start, is said as an error with its file and why, and left off the shelf.
#[test]
fn a_machine_of_the_persons_folder_that_does_not_read_is_said_at_the_start() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-machine-not-read").expect("a home");
    let text = concat!(
        "Machine(format: 1, id: \"my-router\", name: Typed(\"My router\"), controller: \"grbl\", ",
        "travels: Known(x_mm: 0.0, y_mm: 100.0, z_mm: 50.0), table: AroundParts, spindle: Unknown, ",
        "rapid: Unknown, feed_most: Unknown, tool_change: ByHand)",
    );
    crate::put_resource(&home, &crate::ResourceFile { kind: ResourceKind::Machine, name: "my-router.ron", text });
    let driver = Driver::start(Machine::of(home)).expect("the program starts");
    let told = driver.harness().told();
    let why = driver.harness().say(&Phrase::new(key!("machine-problem-travel-not-positive")));
    driver.quit();
    assert!(
        told.iter().any(|told| told.tone == qymcad_phrase::Tone::Error
            && told.words.contains("my-router.ron")
            && told.words.contains(&why)),
        "the machine not read is not said with its file and why: {told:#?}"
    );
}

/// The person's own machine `my-router`, driven by their own controller `my-router` (GRBL writing `.mrt`, an extension
/// no built-in controller writes), its axes travelling `x_mm` along X and a metre along Y and Z.
fn own_machine(x_mm: f64) -> String {
    format!(
        "Machine(format: 1, id: \"my-router\", name: Typed(\"My router\"), controller: \"my-router\", \
         travels: Known(x_mm: {x_mm:?}, y_mm: 1000.0, z_mm: 1000.0), table: AroundParts, spindle: Unknown, \
         rapid: Unknown, feed_most: Unknown, tool_change: ByHand)"
    )
}

/// A program of the block with the person's machine of the text `machine` chosen on the bar of "Set up": the machine
/// and its controller put in the folders of `home`, the setup of the block reopened, the machine chosen, Enter, and a
/// contour of the top made.
fn block_on_own_machine(home: CheckHome, machine: &str) -> Driver {
    crate::put_resource(
        &home,
        &crate::ResourceFile {
            kind: ResourceKind::Controller,
            name: "my-router.ron",
            text: &own_controller().replacen("extension: \"tap\"", "extension: \"mrt\"", 1),
        },
    );
    crate::put_resource(
        &home,
        &crate::ResourceFile { kind: ResourceKind::Machine, name: "my-router.ron", text: machine },
    );
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let setup = driver.harness().say(&Phrase::new(key!("cam-plan-setup-row")).with("number", Arg::count(1_u32)));
    driver.double_click_words(&setup).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let mine = ModeIs { group: ModeKey::of(code!("machine")), choice: ChoiceKey::of(code!("my-router")) };
    driver.set_mode(&mine).expect("\"My router\" chosen on the bar");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the contour of the top made");
    driver
}

/// THE MACHINE CHOSEN ON THE BAR OF "SET UP" IS KEPT IN THE PROJECT AND WRITES AFTER ITS FILES ARE GONE, from the
/// click: the person's machine and its controller chosen for the setup of the block - undo takes the copy and its two
/// files back, redo brings them - the document saved; started again with both files taken away, the document opened,
/// the setup reopened stands on its machine, and the program of its contour is offered with the extension of the
/// controller the copy keeps.
#[test]
fn the_machine_chosen_on_the_bar_of_set_up_is_kept_in_the_project_and_writes_after_its_files_are_gone() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-machine-kept").expect("a home");
    let mut driver = block_on_own_machine(home, &own_machine(1000.0));
    let kit = cam_section(&driver).setups().next().map(|entry| entry.setup.kit.clone());
    let sides = |driver: &Driver| {
        let code = qymcad_value::Code::new("machining").expect("a code");
        driver.harness().read(|read| read.doc().section(&code).map(|held| held.sides().count())).flatten()
    };
    let chosen_sides = sides(&driver);
    // the contour is undone first, then the machine chosen
    driver.undo().expect("the contour undone");
    driver.undo().expect("the machine undone");
    let undone = cam_section(&driver).setups().next().map(|entry| entry.setup.kit.clone());
    let undone_sides = sides(&driver);
    driver.redo().expect("the machine redone");
    driver.redo().expect("the contour redone");
    let redone = cam_section(&driver).setups().next().map(|entry| entry.setup.kit.clone());
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("machining-machine-kept.qcad");
    driver.save_as(&file).expect("saved");
    let home = driver.quit_keeping_home();
    for kind in [ResourceKind::Machine, ResourceKind::Controller] {
        let folder = qymcad_home::Home::under(home.path().to_path_buf()).folder(qymcad_home::Folder::Resource(kind));
        std::fs::remove_file(folder.join("my-router.ron")).expect("the file taken away");
    }
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts again");
    driver.open(&file).expect("the document opened again");
    driver.settle().expect("the program comes to rest");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    qymcad_harness::press_machining(&mut driver).expect("the Machining chosen");
    let setup = driver.harness().say(&Phrase::new(key!("cam-plan-setup-row")).with("number", Arg::count(1_u32)));
    driver.double_click_words(&setup).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let machine = ModeKey::of(code!("machine"));
    let stands = driver.harness().held(|tool| tool.state.choice(&machine).cloned()).flatten();
    driver.escape().expect("the setup let be");
    driver.settle().expect("the program comes to rest");
    let contour = driver.harness().say(&Phrase::new(key!("cam-plan-contour-row")).with("number", Arg::count(1_u32)));
    let offered = offered_for(&mut driver, &contour);
    driver.quit();
    assert!(
        matches!(&kit, Some(qymcad_cam::SetupKit::Copied(copy)) if copy.machine.as_str() == "my-router"),
        "the setup keeps no copy of the machine chosen: {kit:?}"
    );
    assert_eq!(chosen_sides, Some(3), "the copy of the part and the two files of the copy of the machine");
    assert!(
        matches!(&undone, Some(qymcad_cam::SetupKit::Unbound { .. })) && undone_sides == Some(1),
        "undo did not take the copy and its files back: {undone:?}, {undone_sides:?} files"
    );
    assert_eq!(redone, kit, "redo did not bring the copy back");
    assert_eq!(stands, Some(ChoiceKey::of(code!("my-router"))), "the setup reopened does not stand on its machine");
    let extension = Path::new(&offered).extension().and_then(|extension| extension.to_str());
    assert_eq!(extension, Some("mrt"), "the program is offered as {offered}, not by the copy of the controller");
}

/// A PATH LONGER THAN THE TRAVEL OF THE MACHINE IS REFUSED IN WORDS AND NO FILE IS OFFERED, from the click: the
/// person's machine travelling 20 mm along X chosen for the setup of the block, the button of the row of its contour
/// pressed - the refusal of the travel said, no chooser put up.
#[test]
fn a_path_longer_than_the_travel_of_the_machine_is_refused_in_words_and_no_file_is_offered() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-past-travel").expect("a home");
    let mut driver = block_on_own_machine(home, &own_machine(20.0));
    let asked = driver.harness().os().asked().len();
    let contour = driver.harness().say(&Phrase::new(key!("cam-plan-contour-row")).with("number", Arg::count(1_u32)));
    let write = crate::button_of_row(
        &driver,
        &crate::RowButton { words: &contour, glyph: egui_phosphor::regular::FILE_ARROW_DOWN },
    );
    driver.click(write).expect("the button pressed");
    driver.settle().expect("the program comes to rest");
    let told = driver.harness().told();
    let asked_after = driver.harness().os().asked().len();
    driver.quit();
    let refusal =
        told.iter().rev().find(|told| told.tone == qymcad_phrase::Tone::Refusal).map(|told| told.words.clone());
    assert!(
        refusal.as_deref().is_some_and(|words| words.contains("20 mm") && words.contains('X')),
        "the travel is not said: {refusal:?}"
    );
    assert_eq!(asked_after, asked, "a chooser was put up for a program the machine cannot run");
}

/// THE TABLE OF THE MACHINE OF THE SETUP IS DRAWN AT ITS SIZE UNDER THE PARTS, from the click: the person's machine
/// with a table of 600 x 400, 15 deep, chosen for the setup of the block - the table laid is that size, its middle
/// under the middle of the copy, its top the bottom of the copy; undo of the choice gives back the table around the
/// copy, redo the machine's.
#[test]
fn the_table_of_the_machine_of_the_setup_is_drawn_at_its_size_under_the_parts() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-machine-table").expect("a home");
    let machine = own_machine(1000.0).replacen(
        "table: AroundParts",
        "table: Plate(width_mm: 600.0, depth_mm: 400.0, thickness_mm: 15.0)",
        1,
    );
    let mut driver = block_on_own_machine(home, &machine);
    driver.settle().expect("the table is drawn");
    let width = |driver: &mut Driver| {
        let seen = crate::machining::laid(driver);
        let table = crate::machining::copy_and_table(&seen).table.whole;
        table.max.x - table.min.x
    };
    let seen = crate::machining::laid(&mut driver);
    // the contour is undone first, then the machine chosen
    driver.undo().expect("the contour undone");
    driver.undo().expect("the machine undone");
    driver.settle().expect("the table is drawn");
    let undone = width(&mut driver);
    driver.redo().expect("the machine redone");
    driver.settle().expect("the table is drawn");
    let redone = width(&mut driver);
    driver.quit();
    let on = crate::machining::copy_and_table(&seen);
    let copy = on.copy.whole;
    let table = on.table.whole;
    let near = |a: f64, b: f64| (a - b).abs() <= qymcad_math::tol::WELD.mm;
    assert!(!near(undone, 600.0) && near(redone, 600.0), "undo and redo do not move the table: {undone}, {redone}");
    assert!(
        near(table.max.x - table.min.x, 600.0)
            && near(table.max.y - table.min.y, 400.0)
            && near(table.max.z - table.min.z, 15.0),
        "the table is not the machine's: {table:?}"
    );
    assert!(
        near(table.centre().x, copy.centre().x)
            && near(table.centre().y, copy.centre().y)
            && near(table.max.z, copy.min.z),
        "the table does not stand under the middle of the copy: {table:?} under {copy:?}"
    );
}
