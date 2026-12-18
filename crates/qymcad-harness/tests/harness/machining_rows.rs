//! WHAT THE ROWS OF THE PLAN SAY OF THEIR RECORDS, from the click: a part changed in the CAD after its operation was
//! made marks the row of the operation and of its setup, and the program of the old copy is written only by the
//! button of the window "Programs" that says so; a contour of a part brought in again is carried onto the new copy and
//! writes; a contour of the rim of a hole deleted stays on the old copy, both rows and "Write" say its pick is gone,
//! until it is opened and picked again.

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, plan_row_words, press_machining};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, code};

use crate::machining::{cam_section, delete_the_hole, press_part_entry, said_of_the_part};
use crate::machining_engrave::{MarkAsked, row_marked};

/// The choosers the program put up so far.
fn choosers(driver: &Driver) -> usize {
    driver.harness().os().asked().len()
}

/// The rows of the one contour and of its setup.
struct PlanRows {
    contour: String,
    setup: String,
}

impl PlanRows {
    /// As the plan shows them now.
    fn of(driver: &Driver) -> PlanRows {
        PlanRows {
            contour: plan_row_words(driver, key!("cam-plan-contour-row"), 1),
            setup: plan_row_words(driver, key!("cam-plan-setup-row"), 1),
        }
    }

    /// What both rows say where that of the contour says `why`.
    fn say(&self, driver: &Driver, why: &str) -> RowsSaid {
        let said = Phrase::new(key!("cam-operation-said"))
            .with("operation", Arg::Text(self.contour.clone()))
            .with("why", Arg::Text(why.to_owned()));
        RowsSaid { contour: why.to_owned(), setup: driver.harness().say(&said) }
    }

    /// The marks of both rows saying `said`.
    fn marks<'a>(&'a self, said: &'a RowsSaid) -> [MarkAsked<'a>; 2] {
        [MarkAsked { row: &self.contour, says: &said.contour }, MarkAsked { row: &self.setup, says: &said.setup }]
    }
}

/// The words of the marks of both rows.
struct RowsSaid {
    contour: String,
    setup: String,
}

/// The top of the block clear of its hole.
const TOP: Aim = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });

/// The rim of the hole of the block on its top: gone when the hole is deleted.
const RIM: Aim = Aim::Edge(Point3 { x: 20.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });

/// "Cut contour" applied on `aim`.
fn contour_on(driver: &mut Driver, aim: &Aim) {
    qymcad_harness::run_on(driver, RunOn { aim, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the contour applied");
}

/// "Write" pressed in the window "Programs": the words said since.
fn write_in_the_window(driver: &mut Driver, button: qymcad_phrase::Key) -> Vec<String> {
    let said = driver.harness().told_count();
    driver.press(button).expect("the button of the window pressed");
    driver.settle().expect("the program comes to rest");
    driver.harness().words_since(said)
}

/// AN OPERATION ON A PART CHANGED IN THE CAD IS MARKED AND WRITES ITS OLD COPY ONLY BY ITS OWN BUTTON: the program of
/// the contour written before the change; the hole deleted in the CAD marks the rows of the contour and its setup;
/// "Write" in the window "Programs" is refused in words, as the old copy is cut, and asks for nothing; "Write as
/// copied" writes the program of the old copy - the same bytes as before the change.
#[test]
fn an_operation_on_a_part_changed_in_the_cad_is_marked_and_writes_its_old_copy_only_by_its_own_button() {
    let mut driver = crate::start("machining-rows-old-copy");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    contour_on(&mut driver, &TOP);
    let rows = PlanRows::of(&driver);
    let files = crate::machining_programs::setup_written(&mut driver, 1);
    let [file] = files.as_slice() else { panic!("one file for the one contour: {files:?}") };
    let read = |path: &std::path::Path| std::fs::read_to_string(path).expect("a program");
    let fresh = read(file);

    press_machining(&mut driver).expect("the CAD worked in");
    delete_the_hole(&mut driver);
    press_machining(&mut driver).expect("the Machining worked in");
    let changed = said_of_the_part(&driver, key!("cam-part-changed-notice"));
    let marked = rows.say(&driver, &changed);
    for mark in rows.marks(&marked) {
        assert!(row_marked(&mut driver, &mark), "`{}` is not marked by `{}`", mark.row, mark.says);
    }
    std::fs::remove_file(file).expect("the program taken away");
    let asked = choosers(&driver);
    driver.run_named(qymcad::harness::MACHINING, code!("write")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let old_copy = Phrase::new(key!("cam-write-old-copy")).with("why", Arg::Text(marked.contour.clone()));
    let refused = write_in_the_window(&mut driver, key!("cam-program-write"));
    assert_eq!(refused, vec![driver.harness().say(&old_copy)], "\"Write\" over an old copy");
    assert!(!file.exists(), "\"Write\" writes an old copy without a word");
    write_in_the_window(&mut driver, key!("cam-write-as-copied"));
    crate::machining_programs::programs_closed(&mut driver);
    assert_eq!(choosers(&driver), asked, "writing into the folder chosen asks for a file");
    assert_eq!(read(file), fresh, "the program of the old copy is another than before the change");
    driver.quit();
}

/// A CONTOUR OF A PART BROUGHT IN AGAIN IS CARRIED ONTO THE NEW COPY AND WRITES: the hole deleted in the CAD and the
/// part brought in again from its row, the contour lies on the new copy - no operation on an old one - and "Write" in
/// the window "Programs" writes its program.
#[test]
fn a_contour_of_a_part_brought_in_again_is_carried_onto_the_new_copy_and_its_program_is_written() {
    let mut driver = crate::start("machining-rows-again");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    contour_on(&mut driver, &TOP);
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the CAD worked in");
    delete_the_hole(&mut driver);
    press_machining(&mut driver).expect("the Machining worked in");
    press_part_entry(&mut driver, key!("cam-reimport-hint"));
    driver.settle().expect("the part brought in again");

    let section = cam_section(&driver);
    let old = section.operations().filter(|entry| section.lies_on_old_copy(entry.op)).count();
    assert_eq!(old, 0, "the contour is not carried onto the new copy");
    let files = crate::machining_programs::setup_written(&mut driver, 1);
    assert_eq!(files.len(), 1, "the program of the contour carried is not written: {files:?}");
    driver.quit();
}

/// A CONTOUR WHOSE RIM IS GONE FROM THE PART BROUGHT IN AGAIN SAYS ITS PICK IS LOST UNTIL IT IS PICKED AGAIN: the
/// contour of the rim of the hole; the hole deleted in the CAD and the part brought in again - the rim is carried onto
/// nothing, so the contour stays on the old copy; its row and its setup's say what of its picks is gone; "Write" in the
/// window "Programs" is refused in the same words, naming the contour; opened again from its row, its pick let go,
/// the top clicked and Enter - the marks go and the program is written.
#[test]
fn a_contour_whose_rim_is_gone_from_the_part_brought_in_again_says_its_pick_is_lost_until_it_is_picked_again() {
    let mut driver = crate::start("machining-rows-lost");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    contour_on(&mut driver, &RIM);
    let rows = PlanRows::of(&driver);
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the CAD worked in");
    delete_the_hole(&mut driver);
    press_machining(&mut driver).expect("the Machining worked in");
    press_part_entry(&mut driver, key!("cam-reimport-hint"));
    driver.settle().expect("the part brought in again");

    let section = cam_section(&driver);
    let old = section.operations().filter(|entry| section.lies_on_old_copy(entry.op)).count();
    assert_eq!(old, 1, "GUARD: the contour of a rim gone is carried onto the new copy, or lost");
    let lost = Phrase::new(key!("cam-carry-lost")).with("lost", Arg::count(1_u32)).with("all", Arg::count(1_u32));
    let why = driver.harness().say(&lost);
    let marked = rows.say(&driver, &why);
    for mark in rows.marks(&marked) {
        assert!(row_marked(&mut driver, &mark), "`{}` is not marked by `{}`", mark.row, mark.says);
    }
    let asked = choosers(&driver);
    driver.run_named(qymcad::harness::MACHINING, code!("write")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let refused = write_in_the_window(&mut driver, key!("cam-program-write"));
    crate::machining_programs::programs_closed(&mut driver);
    let not_written = Phrase::new(key!("cam-setup-not-written"))
        .with("operation", Arg::Text(rows.contour.clone()))
        .with("why", Arg::Text(why.clone()));
    assert_eq!(refused, vec![driver.harness().say(&not_written)], "\"Write\" of a contour whose pick is lost");
    assert_eq!(choosers(&driver), asked, "a file is asked for a path that cannot be cut");

    driver.double_click_words(&rows.contour).expect("the row of the contour double-clicked");
    driver.settle().expect("the program comes to rest");
    let held = driver.harness().say(&Phrase::new(key!("opt-selected-n")).with("n", Arg::count(1_u32)));
    let cross = driver.slot_reset(&held).expect("the cross of the chain slot");
    driver.click(cross.center()).expect("the rim let go");
    driver.settle().expect("the program comes to rest");
    driver.click_aim(&TOP).expect("the top clicked");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    for mark in rows.marks(&marked) {
        assert!(!row_marked(&mut driver, &mark), "`{}` keeps the mark of a contour picked again", mark.row);
    }
    let section = cam_section(&driver);
    let old = section.operations().filter(|entry| section.lies_on_old_copy(entry.op)).count();
    assert_eq!(old, 0, "the contour picked again still lies on the old copy");
    let files = crate::machining_programs::setup_written(&mut driver, 1);
    assert_eq!(files.len(), 1, "the program of the contour picked again is not written: {files:?}");
    driver.quit();
}
