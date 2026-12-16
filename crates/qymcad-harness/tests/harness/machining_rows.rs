//! WHAT THE ROWS OF THE PLAN SAY OF THEIR RECORDS, from the click: a part changed in the CAD after its operation was
//! made marks the row of the operation and of its setup, and the program of the old copy is written only by the entry
//! of the menu that says so; a path that cannot be cut is said on both rows and writes nothing.

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, plan_row_words, press_machining};
use qymcad_home::Chooser;
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, code};

use crate::machining::{delete_the_hole, press_part_entry, said_of_the_part};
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

/// A row whose menu writes, and the chooser it puts up.
struct Written<'a> {
    row: &'a str,
    chooser: Chooser,
}

/// "Cut contour" applied on the top of the block clear of its hole.
fn contour_of_the_top(driver: &mut Driver) {
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("the contour of the top");
}

#[test]
fn an_operation_on_a_part_changed_in_the_cad_is_marked_and_writes_its_old_copy_only_by_the_menu() {
    let mut driver = crate::start("machining-rows-old-copy");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    contour_of_the_top(&mut driver);
    let rows = PlanRows::of(&driver);
    // before the change the menu writes at once
    let before = choosers(&driver);
    crate::write_pressed(&mut driver, &rows.contour);
    assert_eq!(choosers(&driver), before + 1, "GUARD: the menu of a row at rest asks for its file");
    let fresh = driver.home().file("programs/fresh.nc");
    std::fs::create_dir_all(fresh.parent().expect("a folder")).expect("the folder of the programs");
    driver.answer_file(&fresh).expect("the chooser answered");

    press_machining(&mut driver).expect("the CAD worked in");
    delete_the_hole(&mut driver);
    press_machining(&mut driver).expect("the Machining worked in");
    let changed = said_of_the_part(&driver, key!("cam-part-changed-notice"));
    let marked = rows.say(&driver, &changed);
    for mark in rows.marks(&marked) {
        assert!(row_marked(&mut driver, &mark), "`{}` is not marked by `{}`", mark.row, mark.says);
    }
    let pressed = choosers(&driver);
    let said = driver.harness().told_count();
    driver.run_named(qymcad::harness::MACHINING, code!("write")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let old_copy = Phrase::new(key!("cam-write-old-copy")).with("why", Arg::Text(marked.setup.clone()));
    assert_eq!(driver.harness().words_since(said), vec![driver.harness().say(&old_copy)], "\"Write programs\"");
    assert_eq!(choosers(&driver), pressed, "\"Write programs\" writes an old copy without a word");
    let written = [
        Written { row: &rows.contour, chooser: Chooser::Save },
        Written { row: &rows.setup, chooser: Chooser::Folder },
    ];
    for Written { row, chooser } in written {
        let before = choosers(&driver);
        crate::of_the_row(&mut driver, row, key!("cam-write-as-copied"));
        let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
        assert_eq!(choosers(&driver), before + 1, "`{row}`: the entry of the menu writes nothing");
        assert_eq!(asked, Some(chooser), "`{row}`");
        if row == rows.contour {
            let old = driver.home().file("programs/old.nc");
            driver.answer_file(&old).expect("the chooser answered");
            let read = |path: &std::path::Path| std::fs::read_to_string(path).expect("a program");
            assert_eq!(read(&old), read(&fresh), "the program of the old copy is another than before the change");
        }
    }
    // the row stays selected: its plain command writes no old copy either
    driver.answer_file(&driver.home().file("programs of the setup")).expect("the folder chosen");
    let before = choosers(&driver);
    let said = driver.harness().told_count();
    driver.run_named(qymcad::harness::MACHINING, code!("write-picked")).expect("the command run");
    driver.settle().expect("the program comes to rest");
    assert_eq!(driver.harness().words_since(said), vec![driver.harness().say(&old_copy)], "\"Write the program\"");
    assert_eq!(choosers(&driver), before, "\"Write the program\" writes an old copy without a word");
    driver.quit();
}

/// A PATH THAT CANNOT BE CUT IS SAID ON ITS ROW AND ITS SETUP'S AND WRITES NOTHING: the part changed in the CAD and
/// brought in again, the contour still holds the outline of the copy before; opened again and entered, it takes the
/// outline of the new copy, the marks go and the program is offered.
#[test]
fn a_path_refused_after_its_part_is_brought_in_again_is_said_on_both_rows_until_the_operation_is_taken_again() {
    let mut driver = crate::start("machining-rows-refused");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    contour_of_the_top(&mut driver);
    let rows = PlanRows::of(&driver);
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the CAD worked in");
    delete_the_hole(&mut driver);
    press_machining(&mut driver).expect("the Machining worked in");
    press_part_entry(&mut driver, key!("cam-reimport-hint"));
    driver.settle().expect("the part brought in again");

    let asked = choosers(&driver);
    let said = driver.harness().told_count();
    crate::write_pressed(&mut driver, &rows.contour);
    let why = driver.harness().words_since_in(said, qymcad_phrase::Tone::Refusal);
    assert_eq!(why.len(), 1, "the menu of the contour does not say why nothing is written: {why:?}");
    let marked = rows.say(&driver, &why[0]);
    let said = driver.harness().told_count();
    crate::write_pressed(&mut driver, &rows.setup);
    let none_written = Phrase::new(key!("cam-setup-not-written"))
        .with("operation", Arg::Text(rows.contour.clone()))
        .with("why", Arg::Text(why[0].clone()));
    let none_written = driver.harness().say(&none_written);
    assert_eq!(driver.harness().words_since(said), vec![none_written.clone()], "the menu of the setup");
    let said = driver.harness().told_count();
    driver.run_named(qymcad::harness::MACHINING, code!("write")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    assert_eq!(driver.harness().words_since(said), vec![none_written], "\"Write programs\"");
    assert_eq!(choosers(&driver), asked, "a file is asked for a path that cannot be cut");
    for mark in rows.marks(&marked) {
        assert!(row_marked(&mut driver, &mark), "`{}` is not marked by `{}`", mark.row, mark.says);
    }

    driver.double_click_words(&rows.contour).expect("the row of the contour double-clicked");
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    for mark in rows.marks(&marked) {
        assert!(!row_marked(&mut driver, &mark), "`{}` keeps the mark of a path cut again", mark.row);
    }
    crate::write_pressed(&mut driver, &rows.contour);
    assert_eq!(choosers(&driver), asked + 1, "the program of the contour taken again is not offered");
    driver.quit();
}
