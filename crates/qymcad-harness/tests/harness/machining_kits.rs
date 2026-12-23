//! THE TABS OF THE MACHINES AND OF THE CONTROLLERS OF THE WINDOW OF THE LIBRARIES, from the click: a built-in
//! controller copied as the person's own, edited with the program of an operation beside it, written, offered by
//! "Choose machine" with no restart, deleted after one question; a text that does not read said and not written; what
//! is not written kept while the window is closed.

use qymcad_harness::Driver;
use qymcad_home::{Folder, Home, ResourceKind};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ChoiceKey, ModeIs, ModeKey, code};

use crate::machining::cam_section;

/// The text of the file `name` of `kind` in the person's folder.
fn text_in(driver: &Driver, kind: ResourceKind, name: &str) -> String {
    crate::resource_bytes(driver, kind, name).and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default()
}

/// The program with a contour of the block, the window of the libraries open over it on the tab of the controllers.
fn window_over_a_contour(name: &str) -> Driver {
    let mut driver = crate::contour_on_the_block(name);
    open(&mut driver);
    driver
}

/// The window opened by its command, on the tab of the controllers.
fn open(driver: &mut Driver) {
    driver.run_named(qymcad::harness::MACHINING, code!("kits")).expect("the command of the window");
    driver.settle().expect("the program comes to rest");
    assert!(driver.harness().dialog_open("machining-kits"), "the window did not open");
    driver.press(key!("cam-kits-controllers")).expect("the tab of the controllers");
    driver.settle().expect("the program comes to rest");
}

/// The text of the file being edited, a controller or a machine: its field and what it holds. Where the card of the
/// file stands in its place, the switch over the card is pressed first; it stays for the files opened after.
fn edited(driver: &mut Driver) -> qymcad::harness::SeenNode {
    let text = |driver: &Driver| {
        let is = |text: &str| text.contains("Controller(") || text.contains("Machine(");
        let nodes = driver.harness().seen().nodes.clone();
        nodes.into_iter().find(|node| node.value.as_deref().is_some_and(is))
    };
    if text(driver).is_none() {
        driver.press(key!("cam-machine-card-text")).expect("the switch to the text of the file");
        driver.settle().expect("the program comes to rest");
    }
    text(driver).expect("no text is edited")
}

/// Whether the window shows words holding every one of `pieces`.
fn says(driver: &Driver, pieces: &[&str]) -> bool {
    driver.harness().seen().nodes.iter().any(|node| {
        let words = node.label.as_deref().or(node.value.as_deref()).unwrap_or_default();
        words.len() < 200 && pieces.iter().all(|piece| words.contains(piece))
    })
}

/// The text edited put in full as `text`, as a paste over all of it.
fn put(driver: &mut Driver, text: &str) {
    let place = edited(driver).bounds.expect("the text stands on the screen");
    // the visible beginning of the text: its field runs far below the window
    driver.click(place.min + egui::vec2(60.0, 40.0)).expect("the text clicked");
    driver.replace_text(text).expect("the text typed");
    driver.settle().expect("the program comes to rest");
}

/// GRBL copied as the person's own, the copy open.
fn copied(driver: &mut Driver) -> String {
    driver.press_words("GRBL 1.1").expect("GRBL in the list");
    driver.press(key!("cam-kit-copy")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    edited(driver).value.expect("the text of the copy")
}

#[test]
fn a_built_in_controller_is_copied_edited_written_and_offered_for_the_project_with_no_restart() {
    let mut driver = window_over_a_contour("machining-kits-own");
    let text = copied(&mut driver);
    assert_eq!(
        crate::resource_files(&driver, ResourceKind::Controller),
        vec!["grbl-copy.ron".to_owned()],
        "the copy is written"
    );
    assert!(text.contains("GRBL 1.1 (copy)"), "the copy is named after what it copies");
    assert!(text.contains("// "), "the comments of the file are lost in the copy");
    put(&mut driver, &text.replace("extension: \"nc\"", "extension: \"own\"").replace("\"G21\"", "\"G21.7\""));
    assert!(says(&driver, &["G21.7"]), "the program beside the text does not follow it");
    assert!(!text_in(&driver, ResourceKind::Controller, "grbl-copy.ron").contains("G21.7"), "written before Write");
    driver.press(key!("cam-kit-save")).expect("Write");
    driver.settle().expect("the program comes to rest");
    assert!(text_in(&driver, ResourceKind::Controller, "grbl-copy.ron").contains("G21.7"), "Write wrote nothing");
    crate::windows::close_libraries(&mut driver);

    let own = ModeIs { group: ModeKey::of(code!("controller")), choice: ChoiceKey::of(code!("grbl-copy")) };
    qymcad_harness::choose_machine(&mut driver, &own).expect("the copy chosen on the bar of the machine");
    let written_for = cam_section(&driver).project_kit().kit.controller().as_str().to_owned();
    assert_eq!(written_for, "grbl-copy", "the project is not written for the copy");
    let files = crate::machining_programs::setup_written(&mut driver, 1);
    driver.quit();
    let [file] = files.as_slice() else { panic!("one file for the one contour: {files:?}") };
    assert_eq!(file.extension().and_then(|end| end.to_str()), Some("own"), "written as {}", file.display());
}

#[test]
fn a_text_that_does_not_read_is_said_with_its_place_and_not_written() {
    let mut driver = window_over_a_contour("machining-kits-fault");
    let text = copied(&mut driver);
    let spoilt = text.replace("extension:", "extention:");
    put(&mut driver, &spoilt);
    let wrong = spoilt.lines().position(|line| line.contains("extention:")).expect("the line at fault") + 1;
    let said = says(&driver, &[&format!("line {wrong},"), "extention"]);
    assert!(said, "the fault of line {wrong} is not said in the window");
    assert!(says(&driver, &["G21"]), "the program before the edits is gone while the text does not read");
    driver.press(key!("cam-kit-save")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let written = text_in(&driver, ResourceKind::Controller, "grbl-copy.ron");
    driver.quit();
    assert_eq!(written, text, "a text that does not read was written");
}

/// An id typed over the one the file is known by would make a second file, or write over another: refused in words.
#[test]
fn a_file_whose_id_was_changed_is_not_written() {
    let mut driver = window_over_a_contour("machining-kits-id");
    let text = copied(&mut driver);
    put(&mut driver, &text.replacen("id: \"grbl-copy\"", "id: \"fanuc-0i\"", 1));
    driver.press(key!("cam-kit-save")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let why = Phrase::new(key!("cam-kit-id-changed")).with("id", Arg::Text("grbl-copy".to_owned()));
    let words = driver.harness().say(&why);
    let told = driver.harness().told().iter().any(|told| told.words == words);
    let files = crate::resource_files(&driver, ResourceKind::Controller);
    driver.quit();
    assert!(told, "why the file is not written is not said");
    assert_eq!(files, vec!["grbl-copy.ron".to_owned()], "a second file was written");
}

#[test]
fn what_is_not_written_stays_while_another_file_is_looked_at_and_the_window_is_closed() {
    let mut driver = window_over_a_contour("machining-kits-draft");
    let text = copied(&mut driver);
    let typed = text.replace("extension: \"nc\"", "extension: \"own\"");
    put(&mut driver, &typed);
    let undo = driver.harness().document().map(|doc| doc.key);
    driver.press_words("Fanuc 0i").expect("another controller in the list");
    driver.settle().expect("the program comes to rest");
    crate::windows::close_libraries(&mut driver);
    open(&mut driver);
    driver.press_words("GRBL 1.1 (copy)").expect("the copy in the list");
    driver.settle().expect("the program comes to rest");
    assert_eq!(edited(&mut driver).value.as_deref(), Some(typed.as_str()), "the text typed is lost");
    driver.press(key!("cam-kit-revert")).expect("Undo all edits");
    driver.settle().expect("the program comes to rest");
    let reverted = edited(&mut driver).value;
    let after = driver.harness().document().map(|doc| doc.key);
    driver.quit();
    assert_eq!(reverted.as_deref(), Some(text.as_str()), "the text is not the text of the file");
    assert_eq!(undo, after, "the edits of a file changed the document");
}

#[test]
fn a_file_of_the_persons_is_deleted_only_after_the_question() {
    let mut driver = window_over_a_contour("machining-kits-delete");
    let _text = copied(&mut driver);
    driver.press(key!("cam-kit-delete")).expect("Delete");
    driver.press(key!("confirm-no")).expect("No");
    driver.settle().expect("the program comes to rest");
    let kept = crate::resource_files(&driver, ResourceKind::Controller);
    driver.press(key!("cam-kit-delete")).expect("Delete");
    driver.press(key!("confirm-yes")).expect("Yes");
    driver.settle().expect("the program comes to rest");
    let left = crate::resource_files(&driver, ResourceKind::Controller);
    let listed = driver.widgets("GRBL 1.1 (copy)").len();
    driver.quit();
    assert_eq!(kept, vec!["grbl-copy.ron".to_owned()], "No deleted the file");
    assert!(left.is_empty(), "Yes left {left:?}");
    assert_eq!(listed, 0, "the deleted file is still listed");
}

/// A machine copied as the person's own, its travel cut to ten millimetres: the program of the contour is refused in
/// the window by the words its writing would be refused by.
#[test]
fn a_machine_too_small_for_the_path_is_said_beside_its_text() {
    let mut driver = window_over_a_contour("machining-kits-machine");
    driver.press(key!("cam-kits-machines")).expect("the tab of the machines");
    driver.settle().expect("the program comes to rest");
    driver.press_words(&driver.say(key!("cam-machine-generic-router"))).expect("the router in the list");
    driver.press(key!("cam-kit-copy")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    // the travels of the router are not told: a number typed into one gives it to all three
    crate::machining_library::typed(&mut driver, key!("cam-machine-field-x"), "10");
    let refused = says(&driver, &["past the 10"]);
    driver.press(key!("cam-kit-save")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let files = crate::resource_files(&driver, ResourceKind::Machine);
    let written = files.first().map(|file| text_in(&driver, ResourceKind::Machine, file)).unwrap_or_default();
    driver.quit();
    assert!(refused, "the machine too small is not said in the window");
    assert_eq!(files.len(), 1, "one machine of the person's: {files:?}");
    assert!(written.contains("x_mm: 10.0"), "the machine edited is not written");
}

#[test]
fn a_machine_is_edited_by_the_fields_of_its_card_and_its_file_keeps_its_comments() {
    let mut driver = window_over_a_contour("machining-kits-machine-card");
    driver.press(key!("cam-kits-machines")).expect("the tab of the machines");
    driver.settle().expect("the program comes to rest");
    driver.press_words(&driver.say(key!("cam-machine-generic-router"))).expect("the router in the list");
    driver.press(key!("cam-kit-copy")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    let typed = crate::machining_library::typed;
    typed(&mut driver, key!("cam-machine-field-x"), "600");
    typed(&mut driver, key!("cam-machine-field-y"), "400");
    driver.press(key!("cam-kit-save")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let file = crate::resource_files(&driver, ResourceKind::Machine).into_iter().next().expect("the copy written");
    let known = text_in(&driver, ResourceKind::Machine, &file);
    typed(&mut driver, key!("cam-machine-field-z"), "");
    driver.press(key!("cam-kit-save")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let unknown = text_in(&driver, ResourceKind::Machine, &file);
    driver.quit();
    let original = include_str!("../../../qymcad-post/machines/generic-router.ron");
    assert!(known.contains("travels: Known(x_mm: 600.0, y_mm: 400.0, z_mm: 600.0)"), "{known}");
    assert_eq!(crate::comments(&known), crate::comments(original), "the comments of the file are lost");
    assert!(unknown.contains("travels: Unknown"), "a travel emptied leaves the travels known: {unknown}");
}

/// THE EVERYDAY FIELDS OF A CONTROLLER TYPED ON ITS CARD, with no text of the file in sight: the program beside the
/// card follows each, Write puts them into the file, and the comments of the file stay. A value the controller cannot
/// have is said and changes nothing; the text of the file is one press away.
#[test]
fn a_controller_is_edited_by_the_fields_of_its_card_and_its_file_keeps_its_comments() {
    let mut driver = window_over_a_contour("machining-kits-controller-card");
    driver.press_words("GRBL 1.1").expect("GRBL in the list");
    driver.press(key!("cam-kit-copy")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    let nodes = driver.harness().seen().nodes.clone();
    let text_shown = nodes.iter().any(|node| node.value.as_deref().is_some_and(|text| text.contains("Controller(")));
    let typed = crate::machining_library::typed;
    typed(&mut driver, key!("cam-controller-field-extension"), "own");
    typed(&mut driver, key!("cam-controller-field-flood"), "M8.7");
    typed(&mut driver, key!("cam-controller-field-extension"), "o.n");
    let why = driver.say(key!("post-controller-bad-extension"));
    let refused = driver.harness().told().iter().any(|told| told.words == why);
    driver.press(key!("cam-kit-save")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let written = text_in(&driver, ResourceKind::Controller, "grbl-copy.ron");
    let shown = edited(&mut driver).value;
    driver.quit();
    let original = include_str!("../../../qymcad-post/controllers/grbl.ron");
    assert!(!text_shown, "the tab opens on the text of the file, not on its card");
    assert!(written.contains("extension: \"own\"") && written.contains("Some(\"M8.7\")"), "{written}");
    assert!(refused, "an extension with a point is not refused in words");
    assert_eq!(crate::comments(&written), crate::comments(original), "the comments of the file are lost");
    assert_eq!(shown.as_deref(), Some(written.as_str()), "the switch shows another text than the file holds");
}

/// A field of the card of a machine left by a click on another machine, or on another tab, writes into the machine it
/// was typed for: the number typed is the draft of that file, never of the one shown after the click.
#[test]
fn a_field_of_a_machine_left_by_a_click_elsewhere_lands_in_the_machine_it_was_typed_for() {
    let mut driver = window_over_a_contour("machining-kits-machine-left");
    driver.press(key!("cam-kits-machines")).expect("the tab of the machines");
    driver.settle().expect("the program comes to rest");
    let router = driver.say(key!("cam-machine-generic-router"));
    for _twice in 0..2 {
        driver.press_words(&router).expect("the router in the list");
        driver.press(key!("cam-kit-copy")).expect("Make my own copy");
        driver.settle().expect("the program comes to rest");
    }
    let first = Phrase::new(key!("copy-of")).with("name", Arg::Text(router.clone()));
    let second = Phrase::new(key!("copy-of-n")).with("name", Arg::Text(router)).with("n", Arg::Count(2));
    let [first, second] = [first, second].map(|name| driver.harness().say(&name));
    driver.press_words(&first).expect("the first copy in the list");
    driver.settle().expect("the program comes to rest");
    crate::machining_library::typed_in(&mut driver, key!("cam-machine-field-x"), "600");
    driver.press_words(&second).expect("the second copy in the list");
    driver.settle().expect("the program comes to rest");
    crate::machining_library::typed_in(&mut driver, key!("cam-machine-field-y"), "400");
    driver.press(key!("cam-kits-controllers")).expect("the tab of the controllers");
    driver.settle().expect("the program comes to rest");
    driver.press(key!("cam-kits-machines")).expect("the tab of the machines");
    driver.settle().expect("the program comes to rest");
    for name in [&first, &second] {
        driver.press_words(name).expect("a copy in the list");
        driver.press(key!("cam-kit-save")).expect("Write");
        driver.settle().expect("the program comes to rest");
    }
    let [one, two] = ["generic-router-copy.ron", "generic-router-copy-2.ron"]
        .map(|file| text_in(&driver, ResourceKind::Machine, file));
    driver.quit();
    assert!(one.contains("x_mm: 600.0") && !one.contains("y_mm: 400.0"), "the first copy: {one}");
    assert!(two.contains("y_mm: 400.0") && !two.contains("x_mm: 600.0"), "the second copy: {two}");
}

/// A copy copied again is a third file with a name of its own; a step back taken in the text takes back its edit and no
/// step of the document.
#[test]
fn a_second_copy_is_a_file_of_its_own_and_undo_in_the_text_leaves_the_document_alone() {
    let mut driver = window_over_a_contour("machining-kits-twice");
    let text = copied(&mut driver);
    driver.press_words("GRBL 1.1").expect("the built-in one in the list");
    driver.press(key!("cam-kit-copy")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    let second = edited(&mut driver).value.expect("the text of the second copy");
    let files = crate::resource_files(&driver, ResourceKind::Controller);
    let before = driver.harness().document().map(|doc| doc.key);
    put(&mut driver, &second.replace("extension: \"nc\"", "extension: \"own\""));
    driver.undo().expect("Ctrl+Z");
    driver.settle().expect("the program comes to rest");
    let back = edited(&mut driver).value;
    let after = driver.harness().document().map(|doc| doc.key);
    driver.quit();
    assert_eq!(files, vec!["grbl-copy-2.ron".to_owned(), "grbl-copy.ron".to_owned()]);
    assert!(text != second && second.contains("GRBL 1.1 (copy 2)"), "the second copy has the name of the first");
    assert_ne!(back.as_deref(), Some(second.replace("\"nc\"", "\"own\"").as_str()), "Ctrl+Z took nothing back");
    assert_eq!(before, after, "Ctrl+Z in the text took back a step of the document");
}

/// An add-on switched builds the workbenches again; a text typed and not written outlives it.
#[test]
fn what_is_not_written_outlives_the_workbenches_built_again() {
    let mut driver = window_over_a_contour("machining-kits-addons");
    let text = copied(&mut driver);
    let typed = text.replace("extension: \"nc\"", "extension: \"own\"");
    put(&mut driver, &typed);
    crate::windows::close_libraries(&mut driver);
    let machining = driver.say(key!("wb-machining"));
    driver.settings_page(key!("settings-sec-addons")).expect("the page of the add-ons");
    for _twice in 0..2 {
        // the tick on the page, not the button of the Machining on the path bar behind the settings
        let tick = crate::settings_pages::page_button(&mut driver, &machining);
        driver.click(tick.center()).expect("the tick of the Machining");
        driver.settle().expect("the program comes to rest");
    }
    driver.close_settings_if_open().expect("the settings closed");
    // the add-on switched off is left, and switched on again it is not worked in until chosen
    let left = driver.harness().bench().is_none_or(|bench| bench.as_str() != qymcad::harness::MACHINING);
    assert!(left, "the Machining switched off and on is still worked in");
    qymcad_harness::press_machining(&mut driver).expect("the Machining chosen again");
    open(&mut driver);
    driver.press_words("GRBL 1.1 (copy)").expect("the copy in the list");
    driver.settle().expect("the program comes to rest");
    let held = edited(&mut driver).value;
    driver.quit();
    assert_eq!(held.as_deref(), Some(typed.as_str()), "the text typed is lost");
}

/// A file of the person's broken outside the program is said when the folder is read again, and what was typed into it
/// is there once it reads.
#[test]
fn a_file_broken_outside_is_said_and_keeps_what_was_typed_into_it() {
    let mut driver = window_over_a_contour("machining-kits-broken");
    let text = copied(&mut driver);
    let typed = text.replace("extension: \"nc\"", "extension: \"own\"");
    put(&mut driver, &typed);
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::Controller));
    std::fs::write(folder.join("grbl-copy.ron"), "Controller(").expect("the file broken");
    for copied in ["Fanuc 0i", "GRBL 1.1"] {
        driver.press_words(copied).expect("a controller in the list");
        driver.press(key!("cam-kit-copy")).expect("Make my own copy");
        driver.settle().expect("the program comes to rest");
    }
    let told = driver.harness().told().iter().filter(|told| told.words.contains("grbl-copy.ron, ")).count();
    let files = crate::resource_files(&driver, ResourceKind::Controller);
    let second = text_in(&driver, ResourceKind::Controller, "grbl-copy-2.ron");
    std::fs::write(folder.join("grbl-copy.ron"), &text).expect("the file mended");
    driver.press_words("Mach3").expect("a controller in the list");
    driver.press(key!("cam-kit-copy")).expect("Make my own copy");
    driver.settle().expect("the program comes to rest");
    // two copies of one name stand in the list: the one made while the other did not read
    let rows = driver.widgets("GRBL 1.1 (copy)");
    let mut held = None;
    for row in rows.iter().filter_map(|row| row.bounds) {
        driver.click(row.center()).expect("a copy in the list again");
        driver.settle().expect("the program comes to rest");
        held = edited(&mut driver).value.filter(|text| text.contains("id: \"grbl-copy\"")).or(held);
    }
    driver.quit();
    assert!(files.contains(&"grbl-copy-2.ron".to_owned()), "the id of the broken file is taken: {files:?}");
    assert!(second.contains("id: \"grbl-copy-2\""), "two files hold one id");
    assert_eq!(told, 1, "the file that stopped reading is said once");
    assert_eq!(held.as_deref(), Some(typed.as_str()), "the text typed is lost");
}
