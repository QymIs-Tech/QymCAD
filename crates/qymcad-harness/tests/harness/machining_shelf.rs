//! THE PERSON'S OWN CONTROLLER, from the click: a controller put in the folder of the controllers before the start is
//! listed on the bar of "Set up" by the name its author gave it, beside the built-in ones; chosen there and applied,
//! the setup is written for it, and the program of a contour of that setup is offered with its extension.

use std::path::Path;

use qymcad_harness::{CheckHome, Driver, Fixture, Machine, RunEnds, RunOn};
use qymcad_home::{Folder, Home, ResourceKind};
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
    let folder = Home::under(home.path().to_path_buf()).folder(Folder::Resource(ResourceKind::Controller));
    std::fs::create_dir_all(&folder).expect("the folder of the controllers");
    std::fs::write(folder.join("my-router.ron"), own_controller()).expect("the controller put in");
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
