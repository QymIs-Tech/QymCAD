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
    let written_for = cam_section(&driver).setups().next().map(|entry| entry.setup.controller.as_str().to_owned());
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
        let written_for = cam_section(&driver).setups().next().map(|entry| entry.setup.controller.as_str().to_owned());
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
