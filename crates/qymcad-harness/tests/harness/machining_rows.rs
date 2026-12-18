//! WHAT THE ROWS OF THE PLAN SAY OF THEIR RECORDS, from the click: a part changed in the CAD after its operation was
//! made marks the row of the operation and of its setup, and the program of the old copy is written only by the
//! button of the window "Programs" that says so; a contour of a part brought in again is carried onto the new copy and
//! writes.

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

/// "Cut contour" applied on the top of the block clear of its hole.
fn contour_of_the_top(driver: &mut Driver) {
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the contour of the top");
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
    contour_of_the_top(&mut driver);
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
    contour_of_the_top(&mut driver);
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
