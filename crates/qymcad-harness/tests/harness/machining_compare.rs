//! COMPARE WITH THE CAD AND BRING THE PART IN AGAIN, from the click: the block on its setup, a contour round its top,
//! the block made taller in the CAD - the row of the contour is marked by the change; "Compare with the CAD" taken on
//! the copy selected says the faces moved, the volumes, the sides and that the contour is carried; Enter brings the
//! part in again as one step and the contour lies on the top of the new copy, its mark gone; undo puts the old copy and
//! the contour on it back, redo carries it again alike. A part not changed is said unchanged and Enter changes nothing.

use qymcad_harness::{Driver, RunEnds, RunOn, plan_row_words};
use qymcad_math::tol;
use qymcad_phrase::{Arg, LengthArg, Measure, Phrase, Precision, UnitWritten, key};
use qymcad_tool::{Aim, code};

use crate::machining::{cam_section, contours, enter, said_of_the_part, the_one};
use crate::machining_engrave::{MarkAsked, row_marked};

/// The faces of a block: no more of them can be moved by making it taller.
const BLOCK_FACES: usize = 6;

/// HOW THE ONE CONTOUR STANDS AGAINST THE COPY OF ITS PART: the bringing in it was taken from, the bringing in the part
/// holds now, and the height of the plane its curves lie in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Standing {
    taken_from: Option<u32>,
    part_holds: u32,
    plane_z: f64,
}

impl Standing {
    /// As the section holds it now.
    fn of(driver: &Driver) -> Standing {
        let section = cam_section(driver);
        let op = section.operations().next().expect("the contour").op;
        let taken = the_one(op.taken());
        let part_holds = section.part(taken.part).expect("the part of the contour").imports;
        let contour = the_one(contours(driver));
        let plane_z = contour.curves.first().expect("the curves of the contour").plane.origin.z;
        Standing { taken_from: taken.imports, part_holds, plane_z }
    }

    /// Whether the plane of its curves stands at `z`.
    fn lies_at(self, z: f64) -> bool {
        (self.plane_z - z).abs() <= tol::WELD.mm
    }
}

/// "Compare with the CAD" taken with the copy of the block selected by a click on its top.
fn compare_taken(driver: &mut Driver) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("compare"), ends: RunEnds::InHand })
        .expect("Compare with the CAD taken on the copy");
    let held = driver.tool_in_hand().map(|tool| tool.tool.as_str().to_owned());
    assert_eq!(held.as_deref(), Some("compare"), "GUARD: the tool is in hand");
}

/// Whether the window shows the words of `phrase`.
fn shows(driver: &Driver, phrase: &Phrase) -> bool {
    !driver.widgets(&driver.harness().say(phrase)).is_empty()
}

/// The words of a volume as the bar says it.
fn volume(mm3: f64) -> Arg {
    Arg::Number(Measure { value: mm3, precision: Precision::Whole })
}

/// The words of the sides of the block as tall as `height`.
fn sides(height: f64) -> Arg {
    let block = qymcad_tool::kit::BLOCK;
    let side = |mm: f64, unit| Arg::Length(LengthArg { mm, unit });
    let said = Phrase::new(key!("cam-size-sides"))
        .with("x", side(block.width, UnitWritten::Left))
        .with("y", side(block.depth, UnitWritten::Left))
        .with("z", side(height, UnitWritten::After));
    Arg::Phrase(Box::new(said))
}

/// THE BLOCK MADE TALLER IN THE CAD, COMPARED AND BROUGHT IN AGAIN, ITS CONTOUR CARRIED: before, the contour lies on
/// the first copy at the old top and its row is marked by the part changed; the bar of "Compare" says no face new or
/// gone, some moved (at most the six of the block), the volume and the sides before and after, and one operation
/// carried, none to pick again; Enter is one step - the part holds its second copy, the contour is taken from it at
/// the new top and its row is marked no more; undo gives back the old copy, the contour on it and its mark; redo
/// carries it again alike.
#[test]
fn a_part_made_taller_in_the_cad_is_compared_and_brought_in_again_with_its_contour_carried() {
    let mut driver = crate::contour_on_the_block("machining-compare-taller");
    let height = qymcad_tool::kit::BLOCK.height;
    let before = Standing::of(&driver);
    assert_eq!(before.taken_from, Some(1), "GUARD: the contour is taken from the first copy");
    assert!(before.lies_at(height), "GUARD: the contour lies at the top: {before:?}");
    let row = plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.clear_selection().expect("the selection let go");

    qymcad_harness::made_taller(&mut driver).expect("the block made taller in the CAD");
    let changed = said_of_the_part(&driver, key!("cam-part-changed-notice"));
    let mark = MarkAsked { row: &row, says: &changed };
    assert!(row_marked(&mut driver, &mark), "the row of the contour is not marked by the part changed");
    assert_eq!(Standing::of(&driver), before, "the change in the CAD alone changed the section");

    compare_taken(&mut driver);
    let faces = |moved: usize| {
        Phrase::new(key!("cam-compare-faces"))
            .with("added", Arg::count(0_u32))
            .with("removed", Arg::count(0_u32))
            .with("moved", Arg::count(moved))
    };
    let moved: Vec<usize> = (1..=BLOCK_FACES).filter(|moved| shows(&driver, &faces(*moved))).collect();
    assert_eq!(moved.len(), 1, "the bar does not say the faces moved, none new or gone: {moved:?}");
    let block = qymcad_tool::kit::BLOCK;
    let base = block.width * block.depth;
    let volumes = Phrase::new(key!("cam-compare-volume"))
        .with("was", volume(base * height))
        .with("now", volume(base * (height + qymcad_harness::TALLER)));
    assert!(shows(&driver, &volumes), "the bar does not say the volume before and after");
    let sizes = Phrase::new(key!("cam-compare-size"))
        .with("was", sides(height))
        .with("now", sides(height + qymcad_harness::TALLER));
    assert!(shows(&driver, &sizes), "the bar does not say the sides before and after");
    let carried =
        Phrase::new(key!("cam-compare-operations")).with("carried", Arg::count(1_u32)).with("lost", Arg::count(0_u32));
    assert!(shows(&driver, &carried), "the bar does not say the contour is carried");
    assert_eq!(Standing::of(&driver), before, "comparing changed the section");

    let steps = crate::undo_steps(&driver);
    enter(&mut driver);
    assert_eq!(driver.tool_in_hand(), None, "the tool is not put down after Enter");
    assert_eq!(crate::undo_steps(&driver), steps + 1, "bringing in again is not one step");
    let after = Standing::of(&driver);
    assert_eq!(after.part_holds, 2, "the part does not hold its second copy");
    assert_eq!(after.taken_from, Some(2), "the contour is not carried onto the new copy");
    assert!(after.lies_at(height + qymcad_harness::TALLER), "the contour does not lie on the new top: {after:?}");
    let section = cam_section(&driver);
    let old = section.operations().filter(|entry| section.lies_on_old_copy(entry.op)).count();
    assert_eq!(old, 0, "an operation still lies on the old copy");
    assert!(!row_marked(&mut driver, &mark), "the row of the carried contour is still marked as an old copy");

    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(Standing::of(&driver), before, "undo does not give back the old copy and the contour on it");
    assert!(row_marked(&mut driver, &mark), "undo does not give back the mark of the part changed");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(Standing::of(&driver), after, "redo does not carry the contour alike");
    driver.quit();
}

/// A PART NOT CHANGED IN THE CAD IS SAID UNCHANGED AND NOTHING IS BROUGHT IN: "Compare" taken on the copy of the block
/// as it came in says so on its bar; Enter is refused in words, writes no step and the section stays as it was; the
/// first Esc lets the copy go, the second puts the tool down, and the section stays as it was too.
#[test]
fn a_part_not_changed_is_said_unchanged_and_compare_brings_nothing_in() {
    let mut driver = crate::contour_on_the_block("machining-compare-same");
    let before = cam_section(&driver);
    compare_taken(&mut driver);
    assert!(shows(&driver, &Phrase::new(key!("cam-compare-same"))), "the bar does not say the part is unchanged");
    let steps = crate::undo_steps(&driver);
    let said = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let same = driver.say(key!("cam-compare-same"));
    let told = driver.harness().words_since(said);
    assert!(told.contains(&same), "Enter on a part unchanged is not refused in words: {told:?}");
    assert_eq!(crate::undo_steps(&driver), steps, "a refused Enter wrote a step");
    assert_eq!(cam_section(&driver), before, "a refused Enter changed the section");
    for _ in 0..2 {
        driver.escape().expect("Esc");
        driver.settle().expect("the program comes to rest");
    }
    assert_eq!(driver.tool_in_hand(), None, "the second Esc does not put the tool down");
    assert_eq!(cam_section(&driver), before, "Esc changed the section");
    driver.quit();
}
