//! WHAT IS DONE WITH THE ROWS OF THE PLAN, from the click: the menu of the right button on a setup, an operation, a
//! manual step and a part, the keys of a delete, a rename and a copy on what is selected - each one step that undo
//! takes back whole, and nothing of the CAD touched.

use qymcad_cam::{CamSection, RowUse};
use qymcad_harness::{Driver, Fixture, active_setup_place, manual_step, plan_row_words, press_machining};
use qymcad_math::work::{WorkKind, done_here};
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, code};

use crate::machining::{cam_section, cut_pixels, press_part_entry, setups_of_rows};

/// The block on two setups, two contours and a manual step in the first; the second, made last, is the active one.
fn two_setups(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    for _ in 0..2 {
        crate::applied_on_top(&mut driver, code!("contour"));
    }
    manual_step(&mut driver, "Turn the clamp").expect("the step typed");
    driver.put_down().expect("nothing in hand");
    crate::applied_on_top(&mut driver, code!("setup"));
    driver.put_down().expect("nothing in hand");
    driver
}

/// The words of the rows of the plan the checks work on.
struct Rows {
    first: String,
    second: String,
    setup: String,
    other: String,
}

impl Rows {
    fn of(driver: &Driver) -> Rows {
        let contour = |place| plan_row_words(driver, key!("cam-plan-contour-row"), place);
        let setup = |place| plan_row_words(driver, key!("cam-plan-setup-row"), place);
        Rows { first: contour(1), second: contour(2), setup: setup(1), other: setup(2) }
    }
}

/// How many rows of `section` are worked.
fn worked(section: &CamSection) -> usize {
    section.rows().filter(|entry| entry.used == RowUse::Worked).count()
}

/// An entry of the menu of a row, and whether the section after it is the one before with its job done.
struct EntryCase<'a> {
    row: &'a str,
    entry: Key,
    /// The setup picked in the submenu the entry opens.
    then: Option<&'a str>,
    done: fn(&CamSection) -> bool,
}

/// EVERY ENTRY OF THE MENU THAT CHANGES THE PLAN DOES ITS JOB AS ONE STEP, and undo gives the plan back as it was.
#[test]
fn every_entry_of_the_menu_of_a_row_does_its_job_and_one_undo_takes_it_back() {
    let mut driver = two_setups("machining-menu-entries");
    let rows = Rows::of(&driver);
    let case = |row, entry, done| EntryCase { row, entry, then: None, done };
    let step = "Turn the clamp";
    let cases = [
        case(&rows.first, key!("cam-menu-duplicate"), |after| after.operations().count() == 3),
        case(&rows.first, key!("act-suppress"), |after| worked(after) == 2),
        case(&rows.first, key!("props-delete"), |after| after.operations().count() == 1),
        case(step, key!("cam-menu-duplicate"), |after| after.rows().count() == 4),
        case(step, key!("act-suppress"), |after| worked(after) == 2),
        case(step, key!("props-delete"), |after| after.rows().count() == 2),
        case(&rows.setup, key!("cam-menu-duplicate"), |after| after.setups().count() == 3 && worked(after) == 6),
        case(&rows.setup, key!("cam-menu-suppress-all"), |after| worked(after) == 0),
        case(&rows.setup, key!("cam-menu-activate"), |after| {
            after.active_setup().map(|entry| entry.id) == after.setups().next().map(|entry| entry.id)
        }),
        case(&rows.setup, key!("props-delete"), |after| after.setups().count() == 1 && after.rows().count() == 0),
        EntryCase {
            then: Some(&rows.other),
            ..case(&rows.second, key!("cam-menu-to-setup"), |after| {
                let other = after.setups().nth(1).map(|entry| entry.id);
                after.operations().filter(|entry| Some(entry.op.setup) == other).count() == 1
            })
        },
    ];
    let before = cam_section(&driver);
    let steps = driver.undo_steps().expect("the steps");
    let mut faults = Vec::new();
    for EntryCase { row, entry, then, done } in cases {
        crate::of_the_row(&mut driver, row, entry);
        if let Some(setup) = then {
            // the row of the setup shows the same words, and is one that is lit
            let item =
                driver.widgets(setup).into_iter().find(|node| node.ticked.is_none()).and_then(|node| node.bounds);
            driver.click(item.expect("the setup in the submenu").center()).expect("the setup pressed");
            driver.settle().expect("the program comes to rest");
        }
        let words = driver.say(entry);
        if !done(&cam_section(&driver)) {
            faults.push(format!("`{words}` of `{row}` does not do its job"));
        }
        let made = driver.undo_steps().expect("the steps") - steps;
        if made != 1 {
            faults.push(format!("`{words}` of `{row}` is {made} steps"));
        }
        for _ in 0..made {
            driver.undo().expect("undo");
            driver.settle().expect("the program comes to rest");
        }
        if cam_section(&driver) != before {
            faults.push(format!("undo of `{words}` of `{row}` leaves another plan"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PART A SETUP HOLDS IS NOT TAKEN OUT from its menu: it says why, and nothing changes.
#[test]
fn a_part_a_setup_holds_is_not_deleted_and_the_reason_is_said() {
    let mut driver = two_setups("machining-menu-part");
    let before = cam_section(&driver);
    let told = driver.harness().told_count();
    press_part_entry(&mut driver, key!("props-delete"));
    let said = driver.harness().words_since_in(told, qymcad_phrase::Tone::Refusal);
    let after = cam_section(&driver);
    driver.quit();
    assert_eq!(said.len(), 1, "the reason is not said: {said:?}");
    assert_eq!(after, before);
}

/// A PART OUT OF THE VIEW IS SELECTED AND DELETED BY ITS ROW: the block deleted in the CAD and its copy unticked in
/// the plan, the row clicked stays selected through the frames that follow, and Delete takes the part out in one step;
/// undone, the entry of its menu takes it out as well. Reported behaviour: a part deleted in the CAD stayed in the
/// plan, unticked, and could be neither selected nor deleted.
#[test]
fn a_part_deleted_in_the_cad_and_unticked_is_selected_and_deleted_by_its_row() {
    let mut driver = crate::machining::block_brought_in("machining-menu-part-gone");
    press_machining(&mut driver).expect("the CAD worked in");
    let part = driver.harness().read(|read| read.doc().components().store().ids().find(|id| *id != read.doc().root()));
    let part = part.flatten().expect("the part of the block");
    driver.click(crate::row_rect(&driver, qymcad_doc::AnyId::Component(part)).center()).expect("the part's row");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.press(key!("confirm-yes")).expect("the delete confirmed");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver).expect("the Machining worked in");
    let row = crate::machining::part_rows(&driver).first().cloned().expect("the row of the part");
    driver.press_row_tick(&row).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
    row_clicked(&mut driver, &row);
    let held = driver.harness().read(|read| read.selection().items().len());
    let steps = driver.undo_steps().expect("the steps");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("the program comes to rest");
    let by_key = cam_section(&driver).parts().count();
    let made = driver.undo_steps().expect("the steps") - steps;
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let back = cam_section(&driver).parts().count();
    press_part_entry(&mut driver, key!("props-delete"));
    driver.settle().expect("the program comes to rest");
    let by_menu = cam_section(&driver).parts().count();
    driver.quit();
    assert_eq!(held, Some(1), "the row clicked does not stay selected");
    assert_eq!(by_key, 0, "Delete leaves the part in the plan");
    assert_eq!(made, 1, "the part deleted is not one step");
    assert_eq!(back, 1, "GUARD: undo gives the part back");
    assert_eq!(by_menu, 0, "the menu of the row leaves the part in the plan");
}

/// EVERY ROW OF THE PLAN UNTICKED IS SELECTED AND ITS MENU OPENS: a part, a setup and an operation, each with its tick
/// taken off, clicked - the one thing selected through the frames that follow - and Delete out of its menu standing.
/// Reported behaviour: with its tick off, a row could be neither selected nor deleted, and its menu did not open.
#[test]
fn a_row_of_the_plan_unticked_is_selected_and_its_menu_opens() {
    let mut driver = two_setups("machining-menu-unticked");
    let rows = Rows::of(&driver);
    let part = crate::machining::part_rows(&driver).first().cloned().expect("the row of the part");
    let delete = driver.say(key!("props-delete"));
    let mut faults = Vec::new();
    // the tick of a setup not active makes it the active one
    driver.press_row_tick(&rows.setup).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
    for row in [&part, &rows.setup, &rows.first] {
        driver.clear_selection().expect("nothing selected");
        driver.press_row_tick(row).expect("the tick pressed");
        driver.settle().expect("the program comes to rest");
        row_clicked(&mut driver, row);
        let held = driver.harness().read(|read| read.selection().items().len());
        if held != Some(1) {
            faults.push(format!("{row}: {held:?} things selected after the click"));
        }
        let at = driver.lowest_widget(row).expect("the row is shown").center();
        let before = driver.widgets(&delete).len();
        driver.click_with(at, qymcad_harness::Button::Secondary).expect("the right button");
        driver.settle().expect("the program comes to rest");
        if driver.widgets(&delete).len() <= before {
            faults.push(format!("{row}: no menu with {delete:?} opens"));
        }
        driver.escape().expect("Esc");
        driver.press_row_tick(row).expect("the tick pressed back");
        driver.settle().expect("the program comes to rest");
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The row of the plan showing `row` clicked, the lowest of the widgets of those words: the name of a part stands over
/// the plan too.
fn row_clicked(driver: &mut Driver, row: &str) {
    let at = driver.lowest_widget(row).expect("the row is shown").center();
    driver.click(at).expect("the row clicked");
    driver.settle().expect("the program comes to rest");
}

/// A row selected by a click.
fn clicked(driver: &mut Driver, row: &str) {
    driver.press_words(row).expect("the row clicked");
    driver.settle().expect("the program comes to rest");
}

/// THE KEYS WORK ON THE ROWS SELECTED: Ctrl+D copies the one, Delete takes out every one of those Shift took, in one
/// step, and F2 opens the name in its row.
#[test]
fn the_keys_copy_rename_and_delete_the_rows_selected() {
    let mut driver = two_setups("machining-menu-keys");
    let rows = Rows::of(&driver);
    let before = cam_section(&driver);
    clicked(&mut driver, &rows.first);
    driver.key_with(egui::Key::D, egui::Modifiers::COMMAND).expect("Ctrl+D");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).operations().count(), 3, "Ctrl+D does not copy the operation");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");

    clicked(&mut driver, &rows.first);
    let done = done_here();
    driver.key(egui::Key::F2).expect("F2");
    driver.replace_text("Outside").expect("the name typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let derived = done_here().since(done).of(WorkKind::Derived);
    assert!(driver.widget("Outside").is_some(), "the row does not show the name typed");
    assert_eq!(derived, 0, "a name typed computes the path again");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    // given up by Esc, the name stands
    clicked(&mut driver, &rows.first);
    driver.key(egui::Key::F2).expect("F2");
    driver.replace_text("Never").expect("the name typed");
    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver), before, "a name given up by Esc is given");

    let steps = driver.undo_steps().expect("the steps");
    clicked(&mut driver, &rows.first);
    let at = driver.place_of("Turn the clamp").expect("the row of the step");
    driver.click_holding(at, egui::Modifiers::SHIFT).expect("the run taken by Shift");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("the program comes to rest");
    let left = cam_section(&driver).rows().count();
    let made = driver.undo_steps().expect("the steps") - steps;
    driver.quit();
    assert_eq!(left, 0, "Delete leaves a row of those selected");
    assert_eq!(made, 1, "the rows deleted together are not one step");
}

/// DELETE IN THE MACHINING NEVER TOUCHES THE CAD: the block selected in the CAD, the Machining worked in, Delete
/// pressed - no question, the block stands.
#[test]
fn delete_in_the_machining_never_asks_about_a_record_of_the_cad_left_selected() {
    let mut driver = two_setups("machining-menu-cad");
    press_machining(&mut driver).expect("the CAD worked in");
    let node = driver.last_node(None).expect("a node of the block");
    driver.click(crate::row_rect(&driver, node).center()).expect("the row of the node clicked");
    driver.settle().expect("the program comes to rest");
    press_machining(&mut driver).expect("the Machining worked in");
    let steps = driver.undo_steps().expect("the steps");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("the program comes to rest");
    let asked = driver.widget(&driver.say(key!("confirm-yes"))).is_some();
    let after = driver.undo_steps().expect("the steps");
    driver.quit();
    assert!(!asked, "a delete in the Machining asks about the CAD");
    assert_eq!(after, steps);
}

/// A ROW LEFT OUT IS NEITHER DRAWN NOR WRITTEN, its setup says so, and its own command says why it writes nothing.
#[test]
fn a_suppressed_operation_is_neither_drawn_nor_written() {
    let mut driver = crate::start("machining-menu-suppressed");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let bare = cut_pixels(&mut driver);
    crate::applied_on_top(&mut driver, code!("contour"));
    driver.put_down().expect("nothing in hand");
    driver.clear_selection().expect("nothing selected");
    let drawn = cut_pixels(&mut driver);
    let rows = Rows::of(&driver);
    crate::of_the_row(&mut driver, &rows.first, key!("act-suppress"));
    driver.clear_selection().expect("nothing selected");
    let left = cut_pixels(&mut driver);
    let chosen = driver.harness().os().asked().len();
    let told = driver.harness().told_count();
    crate::write_pressed(&mut driver, &rows.first);
    crate::write_pressed(&mut driver, &rows.setup);
    let said = driver.harness().words_since(told);
    let asked = driver.harness().os().asked().len();
    let want = [driver.say(key!("cam-write-left-out")), driver.say(key!("cam-nothing-worked"))];
    driver.quit();
    assert!(drawn > bare + 50, "GUARD: the path is drawn: {drawn} pixels, {bare} with none");
    assert!(left < bare + 20, "the path of a row left out is drawn: {left} pixels, {bare} with none");
    assert_eq!(said, want);
    assert_eq!(asked, chosen, "a file is asked for a row left out");
}

/// "SIMULATE FROM HERE" STANDS AT THE START OF THE OPERATION: the second of two contours after the time of the first,
/// the first at none.
#[test]
fn a_simulation_from_a_row_stands_at_the_start_of_its_operation() {
    let mut driver = two_setups("machining-menu-simulate");
    let rows = Rows::of(&driver);
    let mut times = Vec::new();
    for row in [&rows.second, &rows.first] {
        crate::of_the_row(&mut driver, row, key!("cam-menu-simulate-from"));
        times.push(crate::number_in_hand(&driver, code!("time")).expect("the time of the simulation"));
        driver.put_down().expect("nothing in hand");
    }
    driver.quit();
    assert!(times[0] > 1.0, "the second contour is not played from its start: {times:?}");
    assert!(times[1].abs() < 1e-9, "the first contour is not played from the start: {times:?}");
}

/// A ROW GOES INTO ANOTHER SETUP BY THE SUBMENU ONLY WHERE THE SETUP HOLDS ITS PART: with one setup the entry stands
/// greyed and nothing happens.
#[test]
fn with_one_setup_there_is_nowhere_to_move_a_row_to() {
    let mut driver = crate::start("machining-menu-one-setup");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    driver.run_named(qymcad::harness::MACHINING, code!("contour")).expect("Cut contour");
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the top clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.put_down().expect("nothing in hand");
    let before = cam_section(&driver);
    let rows = Rows::of(&driver);
    crate::of_the_row(&mut driver, &rows.first, key!("cam-menu-to-setup"));
    let after = cam_section(&driver);
    let setups = setups_of_rows(&driver, |_| true);
    let active = active_setup_place(&driver);
    driver.quit();
    assert_eq!(after, before);
    assert_eq!(setups, vec![0]);
    assert_eq!(active, Some(0));
}

/// A SETUP DRAGGED ABOVE ANOTHER IN THE PLAN IS WORKED BEFORE IT, its rows with it, from the click: the second setup
/// dragged by its row onto the top edge of the row of the first; one step, which undo takes back.
#[test]
fn a_setup_dragged_above_another_in_the_plan_is_worked_before_it_with_its_rows() {
    let mut driver = two_setups("machining-setup-carried");
    let ids = |driver: &Driver| cam_section(driver).setups().map(|entry| entry.id).collect::<Vec<_>>();
    // each row by the setup it stands in, whatever the order of the setups
    let rows = |driver: &Driver| {
        let mut stood: Vec<_> = cam_section(driver).rows().map(|entry| (entry.id, entry.row.setup())).collect();
        stood.sort();
        stood
    };
    let start = ids(&driver);
    let stood = rows(&driver);
    let steps = driver.undo_steps().expect("the steps");
    let Rows { setup, other, .. } = Rows::of(&driver);
    let carried = qymcad_harness::RowCarried { row: &other, above: &setup };
    qymcad_harness::carry_plan_row(&mut driver, carried).expect("the second setup dragged above the first");
    let turned = ids(&driver);
    let with_it = rows(&driver);
    let taken = driver.undo_steps().expect("the steps");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let back = ids(&driver);
    driver.quit();
    assert_eq!(start.len(), 2, "two setups");
    assert_eq!(turned, [start[1], start[0]], "the setup dragged does not stand first");
    assert_eq!(with_it, stood, "a row left its setup");
    assert_eq!(taken, steps + 1, "the drag is not one step");
    assert_eq!(back, start, "undo does not give the order back");
}
