//! THE PERSON'S OWN CONTROLLER, from the click: a controller put in the folder of the controllers before the start is
//! listed on the bar of "Choose machine" by the name its author gave it, beside the built-in ones; chosen there and
//! applied, the project is written for it, and the program of a contour of that setup is written with its extension.

use std::path::Path;

use qymcad_harness::{CheckHome, Driver, Fixture, Machine};
use qymcad_home::ResourceKind;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ChoiceKey, ModeIs, ModeKey, code};

use crate::machining::cam_section;

/// The person's own controller: the built-in GRBL written again under the id `my-router`, named "My router", its
/// programs written with the extension `tap`, its first work offset called `G57`.
fn own_controller() -> String {
    include_str!("../../../qymcad-post/controllers/grbl.ron")
        .replacen("id: \"grbl\"", "id: \"my-router\"", 1)
        .replacen("name: \"GRBL 1.1\"", "name: \"My router\"", 1)
        .replacen("extension: \"nc\"", "extension: \"tap\"", 1)
        .replacen("standard: [\"G54\", \"G55\", \"G56\", ", "standard: [", 1)
}

/// THE NAME OF THE ONE FILE THE PROGRAMS OF THE FIRST SETUP ARE WRITTEN AS, the folder of programs emptied first so
/// the file of a controller chosen before is not taken for it.
fn written_name(driver: &mut Driver) -> String {
    let folder = driver.home().file("project").join(crate::machining_programs::NC);
    std::fs::remove_dir_all(&folder).ok();
    let files = crate::machining_programs::setup_written(driver, 1);
    let [file] = files.as_slice() else { panic!("one file for the one contour: {files:?}") };
    file.file_name().and_then(|name| name.to_str()).expect("the name of the file").to_owned()
}

#[test]
fn a_controller_of_the_persons_folder_is_chosen_for_the_project_and_its_program_takes_its_extension() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-own-controller").expect("a home");
    let text = own_controller();
    crate::put_resource(
        &home,
        &crate::ResourceFile { kind: ResourceKind::Controller, name: "my-router.ron", text: &text },
    );
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let laid = |driver: &Driver, word: &str| driver.harness().words_laid_over().iter().any(|words| words == word);
    let built_in = laid(&driver, "G54");
    let own = ModeIs { group: ModeKey::of(code!("controller")), choice: ChoiceKey::of(code!("my-router")) };
    qymcad_harness::choose_machine(&mut driver, &own).expect("\"My router\" chosen on the bar");
    let written_for = cam_section(&driver).project_kit().kit.controller().as_str().to_owned();
    let own_word = laid(&driver, "G57") && !laid(&driver, "G54");
    crate::applied_on_top(&mut driver, code!("contour"));
    let name = written_name(&mut driver);
    driver.quit();
    assert!(built_in, "the zero of a setup for GRBL is not labelled G54");
    assert!(own_word, "the zero is not labelled by the word of the controller chosen");
    assert_eq!(written_for, "my-router", "the project is not written for the controller chosen");
    let extension = Path::new(&name).extension().and_then(|extension| extension.to_str());
    assert_eq!(extension, Some("tap"), "the program is written as {name}, not with the extension of My router");
}

/// EVERY BUILT-IN CONTROLLER IS CHOSEN ON THE BAR OF "CHOOSE MACHINE" AND WRITES THE CONTOUR, from the click: the
/// controller chosen, Enter; the program of the contour written with the extension of the controller. The one a project
/// is written for with none chosen, GRBL, is chosen last, as the usual one. A Sinumerik takes a name of letters, digits
/// and `_` begun by two letters; the other controllers take the name of the operation as it stands.
#[test]
fn every_built_in_controller_is_chosen_for_the_project_and_its_program_takes_its_extension() {
    struct Case {
        id: &'static str,
        extension: &'static str,
        /// The first characters of the name of the file.
        begins: &'static str,
    }
    let case = |id, extension| Case { id, extension, begins: "01_" };
    let cases = [
        case("linuxcnc", "ngc"),
        case("fanuc-0i", "nc"),
        case("mach3", "tap"),
        case("mach4", "tap"),
        case("haas-ngc", "nc"),
        Case { id: "sinumerik-iso", extension: "mpf", begins: "OP01_" },
        Case { id: "sinumerik", extension: "mpf", begins: "OP01_" },
        case("grbl", "nc"),
    ];
    // with no machine chosen GRBL is the usual controller, listed first as itself and not again by its id
    let choice_of = |id: &str| if id == "grbl" { "usual" } else { id }.to_owned();
    let mut driver = crate::start("machining-built-in-controllers");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    let mut faults = Vec::new();
    for case in cases {
        let code = qymcad_value::Code::new(&choice_of(case.id)).expect("an id is a code");
        let chosen = ModeIs { group: ModeKey::of(code!("controller")), choice: ChoiceKey::of(code) };
        qymcad_harness::choose_machine(&mut driver, &chosen)
            .unwrap_or_else(|why| panic!("{} chosen on the bar: {why:?}", case.id));
        let written_for = cam_section(&driver).project_kit().kit.controller().as_str().to_owned();
        let name = written_name(&mut driver);
        let extension = Path::new(&name).extension().and_then(|extension| extension.to_str()).map(str::to_owned);
        let identifier = name.chars().all(|one| one.is_ascii_alphanumeric() || one == '_' || one == '.');
        let named = name.starts_with(case.begins) && (case.begins == "01_" || identifier);
        if written_for != case.id || extension.as_deref() != Some(case.extension) || !named {
            faults.push(format!(
                "{}: the project is written for {written_for:?}, the program written as {name}",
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
         travels: Known(x_mm: {x_mm:?}, y_mm: 1000.0, z_mm: 1000.0), table: Unknown, spindle: Unknown, \
         rapid: Unknown, feed_most: Unknown, tool_change: ByHand)"
    )
}

/// A program of the block with the person's machine of the text `machine` chosen: the machine and its controller
/// put in the folders of `home`, the block on its setup, the machine chosen, Enter, and a contour of the top made.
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
    let mine = ModeIs { group: ModeKey::of(code!("machine")), choice: ChoiceKey::of(code!("my-router")) };
    qymcad_harness::choose_machine(&mut driver, &mine).expect("\"My router\" chosen on the bar");
    crate::applied_on_top(&mut driver, code!("contour"));
    driver
}

/// THE MACHINE CHOSEN IS KEPT IN THE PROJECT AND WRITES AFTER ITS FILES ARE GONE, from the click: the person's
/// machine and its controller chosen over the setup of the block - undo takes the copy and its two files back, redo
/// brings them - the document saved; started again with both files taken away, the document opened, the row of the
/// machine double-clicked stands on it, and the program of its contour is written with the extension of the
/// controller the copy keeps.
#[test]
fn the_machine_chosen_is_kept_in_the_project_and_writes_after_its_files_are_gone() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-machine-kept").expect("a home");
    let mut driver = block_on_own_machine(home, &own_machine(1000.0));
    let kit = cam_section(&driver).kit().cloned();
    let sides = |driver: &Driver| {
        let code = qymcad_value::Code::new("machining").expect("a code");
        driver.harness().read(|read| read.doc().section(&code).map(|held| held.sides().count())).flatten()
    };
    let chosen_sides = sides(&driver);
    // the contour is undone first, then the machine chosen
    driver.undo().expect("the contour undone");
    driver.undo().expect("the machine undone");
    let undone = cam_section(&driver).kit().cloned();
    let undone_sides = sides(&driver);
    driver.redo().expect("the machine redone");
    driver.redo().expect("the contour redone");
    let redone = cam_section(&driver).kit().cloned();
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
    let named = Phrase::new(key!("cam-plan-machine-row")).with("name", Arg::Text("My router".to_owned()));
    let row = driver.harness().say(&named);
    driver.double_click_words(&row).expect("the row of the machine double-clicked");
    driver.settle().expect("the program comes to rest");
    let machine = ModeKey::of(code!("machine"));
    let stands = driver.harness().held(|tool| tool.state.choice(&machine).cloned()).flatten();
    driver.escape().expect("the machine let be");
    driver.settle().expect("the program comes to rest");
    let name = written_name(&mut driver);
    driver.quit();
    assert!(
        matches!(&kit, Some(qymcad_cam::SetupKit::Copied(copy)) if copy.machine.as_str() == "my-router"),
        "the project keeps no copy of the machine chosen: {kit:?}"
    );
    assert_eq!(chosen_sides, Some(3), "the copy of the part and the two files of the copy of the machine");
    assert!(
        undone.is_none() && undone_sides == Some(1),
        "undo did not take the copy and its files back: {undone:?}, {undone_sides:?} files"
    );
    assert_eq!(redone, kit, "redo did not bring the copy back");
    assert_eq!(
        stands,
        Some(ChoiceKey::of(code!("my-router"))),
        "the tool taken does not stand on the machine of the project"
    );
    let extension = Path::new(&name).extension().and_then(|extension| extension.to_str());
    assert_eq!(extension, Some("mrt"), "the program is written as {name}, not by the copy of the controller");
}

/// A PATH LONGER THAN THE TRAVEL OF THE MACHINE IS REFUSED IN WORDS AND NO FOLDER IS ASKED FOR, from the click: the
/// person's machine travelling 20 mm along X chosen, "Write the program" of the row of its contour opens the window
/// "Programs" on its file; that of the row of the setup opens it on the program, and "Write" there is refused by the
/// travel, naming the operation, before any folder is asked for - no chooser put up either time.
#[test]
fn a_path_longer_than_the_travel_of_the_machine_is_refused_in_words_and_no_folder_is_asked_for() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-past-travel").expect("a home");
    let mut driver = block_on_own_machine(home, &own_machine(20.0));
    let asked = driver.harness().os().asked().len();
    let contour = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    let setup = qymcad_harness::plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let title = driver.say(key!("cam-programs-title"));
    let travel = |words: &str| words.contains("20 mm") && words.contains('X');

    crate::write_pressed(&mut driver, &contour);
    driver.settle().expect("the program comes to rest");
    let opened = driver.window(&title).is_some();
    crate::machining_programs::programs_closed(&mut driver);

    crate::write_pressed(&mut driver, &setup);
    driver.settle().expect("the program comes to rest");
    let before = driver.harness().told_count();
    driver.press(key!("cam-program-write")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let refused = driver.harness().words_since(before).join(" ");
    let asked_after = driver.harness().os().asked().len();
    driver.quit();
    assert!(opened, "\"Write the program\" of the row of the contour opens no window");
    assert!(travel(&refused), "Write does not say the travel: {refused:?}");
    assert!(refused.contains(&contour), "the operation refused is not named: {refused:?}");
    assert_eq!(asked_after, asked, "a chooser was put up for a program the machine cannot run");
}

/// THE TABLE OF THE MACHINE IS DRAWN AT ITS SIZE UNDER THE PARTS, from the click: the person's machine
/// with a table of 600 x 400, 15 deep, chosen over the setup of the block - the table laid is that size, its middle
/// under the middle of the copy, its top the bottom of the copy; undo of the choice gives back the table around the
/// copy, redo the machine's.
#[test]
fn the_table_of_the_machine_is_drawn_at_its_size_under_the_parts() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-machine-table").expect("a home");
    let machine = own_machine(1000.0).replacen(
        "table: Unknown",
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

/// An id of the person's own machine and controller that is no code, and the home of the check of it.
struct NotCode {
    id: &'static str,
    home: &'static str,
}

/// Ids that are no codes, as a person may write one.
const NOT_CODES: [NotCode; 3] = [
    NotCode { id: "My router", home: "machining-not-code-spaced" },
    NotCode { id: "my_router", home: "machining-not-code-underscored" },
    NotCode { id: "Фрезер", home: "machining-not-code-cyrillic" },
];

/// The choice of `group` of the tool in hand whose words hold `words`; `None` for none.
fn listed(driver: &Driver, group: qymcad_value::Code, words: &str) -> Option<ModeIs> {
    driver.mode_named(&ModeKey::of(group), words)
}

/// The machine and the controller of a kit as the bar lists them.
#[derive(Debug)]
struct KitListed {
    machine: Option<ModeIs>,
    controller: Option<ModeIs>,
}

/// "Choose machine" taken, and the machine and the controller whose names end in `id` looked for on its bar.
fn kit_listed(driver: &mut Driver, id: &str) -> KitListed {
    driver.run_named(qymcad::harness::MACHINING, code!("machine")).expect("Choose machine");
    driver.settle().expect("the program comes to rest");
    KitListed {
        machine: listed(driver, code!("machine"), &format!("Machine {id}")),
        controller: listed(driver, code!("controller"), &format!("Controller {id}")),
    }
}

/// What went wrong with the person's machine and controller of the id of `case`, which is no code: listed and chosen on the
/// bar, the project written for them; the controller's file taken away, the project opened again, the bar names it
/// by the copy the project keeps.
fn not_code_faults(case: &NotCode) -> Vec<String> {
    let NotCode { id, home: name } = *case;
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), name).expect("a home");
    let controller = own_controller().replacen("id: \"my-router\"", &format!("id: {id:?}"), 1).replacen(
        "name: \"My router\"",
        &format!("name: \"Controller {id}\""),
        1,
    );
    let machine = own_machine(1000.0)
        .replacen("id: \"my-router\"", &format!("id: {id:?}"), 1)
        .replacen("Typed(\"My router\")", &format!("Typed(\"Machine {id}\")"), 1)
        .replacen("controller: \"my-router\"", "controller: \"grbl\"", 1);
    let files = [
        crate::ResourceFile { kind: ResourceKind::Controller, name: "mine.ron", text: &controller },
        crate::ResourceFile { kind: ResourceKind::Machine, name: "mine.ron", text: &machine },
    ];
    for file in &files {
        crate::put_resource(&home, file);
    }
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let mut faults = Vec::new();
    let chosen = kit_listed(&mut driver, id);
    for mode in chosen.machine.iter().chain(&chosen.controller) {
        driver.set_mode(mode).expect("chosen on the bar");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    if chosen.machine.is_none() || chosen.controller.is_none() {
        faults.push(format!("{id}: not listed on the bar: {chosen:?}"));
    }
    let kit = cam_section(&driver).project_kit().kit.clone();
    if kit.machine().map(qymcad_home::ResourceId::as_str) != Some(id) || kit.controller().as_str() != id {
        faults.push(format!("{id}: the project is written for {kit:?}"));
    }
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.qcad"));
    driver.save_as(&file).expect("saved");
    let home = driver.quit_keeping_home();
    let folder = qymcad_home::Home::under(home.path().to_path_buf())
        .folder(qymcad_home::Folder::Resource(ResourceKind::Controller));
    std::fs::remove_file(folder.join("mine.ron")).expect("the controller taken away");
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts again");
    driver.open(&file).expect("the document opened again");
    driver.settle().expect("the program comes to rest");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    qymcad_harness::press_machining(&mut driver).expect("the Machining chosen");
    let gone = kit_listed(&mut driver, id).controller;
    driver.quit();
    if gone.is_none() {
        faults.push(format!("{id}: the controller gone from the shelf is not named by its copy on the bar"));
    }
    faults
}

#[test]
fn a_machine_and_a_controller_of_mine_whose_ids_are_no_codes_are_chosen_and_the_controller_gone_is_named_by_its_copy() {
    let faults: Vec<String> = NOT_CODES.iter().flat_map(not_code_faults).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}
