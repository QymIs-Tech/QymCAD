//! THE MANUAL STEPS OF THE PLAN, from the click: words typed on "Manual step" stand in the plan among the operations,
//! are dragged to their place, and are said in the program of the operation they stand by.

use qymcad_harness::{Driver, Fixture, RowCarried, carry_plan_row, machining_section, manual_step, plan_row_words};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ChoiceKey, FieldKey, ModeIs, ModeKey, code};

/// What the rows of the plan show, by the data of the section: an operation as a dash, a step by its words.
fn plan(driver: &Driver) -> Vec<String> {
    let section = machining_section(driver).expect("the section of the Machining");
    section.rows().map(|entry| entry.row.manual().map_or("-", |step| step.words.as_str()).to_owned()).collect()
}

/// The programs of the setup written into an empty folder, in the order of their names.
fn programs(driver: &mut Driver, folder: &str) -> Vec<String> {
    crate::write_the_setup(driver, 1);
    let folder = driver.home().file(folder);
    driver.answer_file(&folder).expect("the folder chosen");
    let read = |name: &String| std::fs::read_to_string(folder.join(name)).expect("a program");
    crate::names_in(&folder).iter().map(read).collect()
}

/// The setups the steps of the plan stand in, by their places among the setups.
fn setups_of_steps(driver: &Driver) -> Vec<usize> {
    let section = machining_section(driver).expect("the section of the Machining");
    let steps = section.rows().filter_map(|entry| entry.row.manual());
    steps.filter_map(|step| section.setups().position(|setup| setup.id == step.setup)).collect()
}

/// The setup standing `place`-th from 0 chosen on the bar of the tool in hand.
fn choose_setup(driver: &mut Driver, place: usize) {
    let section = machining_section(driver).expect("the section of the Machining");
    let id = section.setups().nth(place).expect("a setup of that place").id;
    let choice = ChoiceKey::new(&format!("setup-{}", id.raw())).expect("a choice");
    let mode = ModeIs { group: ModeKey::of(code!("setup")), choice };
    driver.set_mode(&mode).expect("the setup chosen on the bar");
}

/// A STEP STANDS LAST IN THE PLAN, IS DRAGGED BETWEEN THE OPERATIONS AND IS SAID WHERE IT STANDS: after the second
/// contour the second program says it at its end; dragged above the second contour, at its beginning, in letters the
/// controller reads; the contours keep their names and their count of files. Each is one step undo takes back.
#[test]
fn a_manual_step_is_dragged_among_the_operations_and_said_in_the_program_it_stands_by() {
    // "Perestavit prizhim": move the clamp
    let typed = "\u{41f}\u{435}\u{440}\u{435}\u{441}\u{442}\u{430}\u{432}\u{438}\u{442}\u{44c} \
                 \u{43f}\u{440}\u{438}\u{436}\u{438}\u{43c}";
    let read = "Perestavit prizhim";
    let mut driver = crate::start("machining-manual-step");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    crate::applied_on_top(&mut driver, code!("contour"));
    let steps = driver.undo_steps().expect("the steps");
    manual_step(&mut driver, typed).expect("the step typed");
    assert_eq!(plan(&driver), vec!["-", "-", typed], "the step does not stand last");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the step is not one step of the document");
    let said = |key| driver.harness().say(&Phrase::new(key).with("words", Arg::Text(read.to_owned())));
    let (before, after) = (said(key!("cam-before-this")), said(key!("cam-after-this")));

    let written = programs(&mut driver, "last");
    assert_eq!(written.len(), 2, "a step writes no file of its own");
    assert!(!written[0].contains(read), "the first program says a step after the second:\n{}", written[0]);
    assert!(written[1].contains(&after), "`{after}` is not in\n{}", written[1]);

    let second = plan_row_words(&driver, key!("cam-plan-contour-row"), 2);
    carry_plan_row(&mut driver, RowCarried { row: typed, above: &second }).expect("the step dragged");
    assert_eq!(plan(&driver), vec!["-", typed, "-"], "the step is not between the contours");
    assert!(driver.widget(&second).is_some(), "the step took the number of an operation");
    let written = programs(&mut driver, "between");
    assert!(!written[0].contains(read), "the first program says a step after it:\n{}", written[0]);
    let note = written[1].find(&before).unwrap_or_else(|| panic!("`{before}` is not in\n{}", written[1]));
    let cut = written[1].find("\nG1 ").expect("a cut");
    assert!(note < cut && !written[1].contains(&after), "the step is not said before the cuts:\n{}", written[1]);

    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(plan(&driver), vec!["-", "-", typed], "undo does not take the order back");
    driver.quit();
}

/// A STEP IS REOPENED BY A DOUBLE CLICK ON ITS ROW WITH ITS WORDS, changed as one step, and taken out by its cross.
#[test]
fn a_manual_step_is_reopened_from_its_row_with_its_words_and_taken_out_by_its_cross() {
    let mut driver = crate::start("machining-manual-reopened");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    manual_step(&mut driver, "Turn the clamp").expect("the step typed");
    driver.double_click_words("Turn the clamp").expect("the row double-clicked");
    driver.settle().expect("the program comes to rest");
    let field = FieldKey::of(code!("words"));
    let held = driver.field_node(&field).expect("the field of the words").value.clone();
    assert_eq!(held.as_deref(), Some("Turn the clamp"), "the words are not in the field");
    // opened to look at it: one Esc lets it go, nothing changed
    driver.escape().expect("Esc");
    assert!(driver.harness().held(|_| ()).is_none(), "one Esc leaves the reopened step in hand");
    assert_eq!(plan(&driver), vec!["Turn the clamp"], "Esc changed the step");
    driver.double_click_words("Turn the clamp").expect("the row double-clicked again");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&field, "Turn both clamps").expect("the words typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(plan(&driver), vec!["Turn both clamps"], "the step is made again or lost, not changed");
    assert!(driver.harness().held(|_| ()).is_none(), "the step changed, the tool still asks for another");
    let cross = qymcad_harness::RowButton { words: "Turn both clamps", glyph: egui_phosphor::regular::X };
    driver.press_row_button(cross).expect("the cross of the row");
    assert!(plan(&driver).is_empty(), "the cross left the step");
    // each back and again: the cross, then the words changed
    for want in ["Turn both clamps", "Turn the clamp"] {
        driver.undo().expect("undo");
        driver.settle().expect("the program comes to rest");
        assert_eq!(plan(&driver), vec![want], "undo of the cross, then of the change");
    }
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(plan(&driver), vec!["Turn both clamps"], "redo of the change");
    driver.quit();
}

/// WITH NO SETUP MADE THE COMMAND SAYS WHAT TO DO FIRST and makes nothing.
#[test]
fn a_manual_step_with_no_setup_is_refused_in_words() {
    let mut driver = crate::start("machining-manual-no-setup");
    Fixture::BlockInMachining.build(&mut driver).expect("the block in the Machining");
    driver.run_named(qymcad::harness::MACHINING, code!("manual")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let wanted = driver.say(key!("cam-manual-no-setup"));
    let told = driver.harness().told().iter().any(|told| told.words == wanted);
    let made = plan(&driver);
    driver.quit();
    assert!(told, "the missing setup is not said");
    assert!(made.is_empty(), "a step is made in no setup: {made:?}");
}

/// A STEP STANDS IN THE SETUP CHOSEN ON THE BAR, the last made when none is; reopened, it is put into another; the
/// setup removed takes its steps and undo brings both back. A click in the view while the words are typed changes
/// nothing.
#[test]
fn a_manual_step_stands_in_the_setup_chosen_and_goes_with_it() {
    let mut driver = crate::start("machining-manual-setups");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("setup"));
    let words = FieldKey::of(code!("words"));
    driver.run_named(qymcad::harness::MACHINING, code!("manual")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    choose_setup(&mut driver, 0);
    driver.type_field(&words, "Turn the clamp").expect("the words typed");
    driver.click_aim(&qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("a click on the part");
    driver.settle().expect("the program comes to rest");
    let held = driver.field_node(&words).expect("the click put the tool down").value.clone();
    assert_eq!(held.as_deref(), Some("Turn the clamp"), "the click changed the words");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(setups_of_steps(&driver), vec![0], "the step is not in the setup chosen");
    // the tool is still in hand, in the same setup, the keyboard in its field: the next step is typed with no click
    driver.type_text("Blow out the chips").expect("the next words typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(setups_of_steps(&driver), vec![0, 0], "the second step is not in the setup chosen");
    // out of the field, then out of the tool
    driver.escape().expect("Esc");
    driver.escape().expect("Esc again");
    driver.settle().expect("the program comes to rest");
    manual_step(&mut driver, "Check the cutter").expect("the step typed");
    assert_eq!(setups_of_steps(&driver), vec![0, 0, 1], "with none chosen it is not in the last setup");

    driver.double_click_words("Turn the clamp").expect("the row double-clicked");
    driver.settle().expect("the program comes to rest");
    choose_setup(&mut driver, 1);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(setups_of_steps(&driver), vec![1, 0, 1], "the step is not put into the other setup");

    let second = plan_row_words(&driver, key!("cam-plan-setup-row"), 2);
    let cross = qymcad_harness::RowButton { words: &second, glyph: egui_phosphor::regular::X };
    driver.press_row_button(cross).expect("the cross of the setup");
    assert_eq!(plan(&driver), vec!["Blow out the chips"], "the setup does not go with its steps alone");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(setups_of_steps(&driver), vec![1, 0, 1], "undo does not bring the steps back");
    driver.quit();
}

/// THE SETUP CHOSEN REMOVED WITH THE TOOL IN HAND: the step is put into no other setup without a word.
#[test]
fn a_manual_step_of_a_setup_removed_meanwhile_is_refused_in_words() {
    let mut driver = crate::start("machining-manual-setup-gone");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("setup"));
    driver.run_named(qymcad::harness::MACHINING, code!("manual")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let words = FieldKey::of(code!("words"));
    driver.type_field(&words, "Turn the clamp").expect("the words typed");
    let second = plan_row_words(&driver, key!("cam-plan-setup-row"), 2);
    let cross = qymcad_harness::RowButton { words: &second, glyph: egui_phosphor::regular::X };
    driver.press_row_button(cross).expect("the cross of the setup");
    driver.settle().expect("the program comes to rest");
    assert!(driver.field_node(&words).is_ok(), "GUARD: the tool is still in hand");
    let raw = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .any(|node| node.label.as_deref().is_some_and(|label| label.starts_with("setup-")));
    assert!(!raw, "the setup gone is shown by its code");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let wanted = driver.say(key!("cam-manual-setup-gone"));
    let told = driver.harness().told().iter().any(|told| told.words == wanted);
    assert!(plan(&driver).is_empty(), "the step is put into another setup: {:?}", setups_of_steps(&driver));
    assert!(told, "the setup gone is not said");
    choose_setup(&mut driver, 0);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert_eq!(setups_of_steps(&driver), vec![0], "another setup chosen makes no step");
    driver.quit();
}
