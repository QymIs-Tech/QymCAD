//! THE SKETCHES OF A PART IN THE MACHINING, from the click: they stand on the copy of their part while the CAD stands
//! aside, and on rows of the plan under it. A contour, a pocket and an engraving each take a face, a curve, a region, a
//! text and a whole sketch by its row; a pocket clicked inside a region goes round what stands in it. The tick of a row
//! hides its sketch and shows it again. A sketch changed in the CAD marks its operation, and taking its curves again
//! clears the mark. A part moved in the CAD leaves its copy where it was, and its sketches stand on the copy.

use qymcad_cam::OperationKind;
use qymcad_doc::{AnyId, ItemRef};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, press_machining};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, Code, FieldKey, code};

use crate::machining::{cam_operations, cam_section, choose_typed};
use crate::machining_engrave::{MarkAsked, last_sketch, row_marked};

/// The place (x, y) of the top of the block.
fn on_top(at: Point2) -> Point3 {
    qymcad_tool::kit::BLOCK.on_top(at)
}

/// THE BLOCK WITH A DRAWN TOP ON ITS SETUP: a sketch on the top of the block holding a rectangle from (3, 5) to (19,
/// 25) with a circle of radius 4 about (11, 15) in it, and the text "OI" at (24, 8); the part brought in and set up by
/// its top, the Machining worked in with nothing selected.
fn drawn_block(driver: &mut Driver) {
    drawn_block_of(driver, |driver| {
        let corners = qymcad_harness::Corners { from: Point2 { x: 3.0, y: 5.0 }, to: Point2 { x: 19.0, y: 25.0 } };
        qymcad_harness::rectangle(driver, corners).expect("the rectangle");
        qymcad_harness::circle(driver, Point2 { x: 11.0, y: 15.0 }, 4.0).expect("the circle");
        crate::sketch::lay_letters(driver, Point2 { x: 24.0, y: 8.0 });
    });
}

/// THE BLOCK WITH WHAT `draw` DRAWS ON ITS TOP, ON ITS SETUP: the part brought in and set up by its top, the Machining
/// worked in with nothing selected.
fn drawn_block_of(driver: &mut Driver, draw: impl FnOnce(&mut Driver)) {
    Fixture::Block.build(driver).expect("the block");
    qymcad_harness::sketch_on(driver, Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("a sketch on its top");
    draw(driver);
    driver.finish_open().expect("the sketch finished");
    qymcad_harness::machining_on(driver).expect("the Machining on");
    let clear = Aim::Face(on_top(Point2 { x: 37.0, y: 27.0 }));
    qymcad_harness::bring_in_at(driver, &clear).expect("the part brought in");
    // over the region drawn: a tool that takes a part takes the part under it
    driver.run_named(qymcad::harness::MACHINING, code!("setup")).expect("the command run");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(on_top(Point2 { x: 5.0, y: 8.0 }))).expect("the top clicked over the region");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
}

/// The words of the row of the last sketch of the document: the one drawn on the top, after that of the block.
pub(crate) fn sketch_row(driver: &Driver) -> String {
    let sketch = AnyId::Sketch(last_sketch(driver));
    let name = driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), sketch)).expect("the program runs");
    let row = qymcad_phrase::Phrase::new(key!("cam-plan-sketch-row")).with("name", qymcad_phrase::Arg::from(name));
    driver.harness().say(&row)
}

/// The row of the part brought in opened by the arrow before it: the rows of its sketches shown. The path bar over the
/// plan names the part too, an arrow before it.
pub(crate) fn part_row_opened(driver: &mut Driver) {
    let arrows = driver.widgets(egui_phosphor::regular::CARET_RIGHT).into_iter().filter_map(|node| node.bounds);
    let arrow = arrows.max_by(|a, b| a.top().total_cmp(&b.top())).expect("the arrow of the row of the part");
    driver.click(arrow.center()).expect("the arrow pressed");
    driver.settle().expect("settled");
}

/// Where a pick is made.
#[derive(Clone, Copy, Debug)]
enum Picked {
    /// On the top of the copy.
    At(Point3),
    /// On a line drawn.
    On(Point3),
    /// On the row of the sketch.
    Row,
}

/// What an operation takes of one pick: the loops, as many for each of "Cut contour", "Clear pocket" and "Engrave".
struct TakenRow {
    what: &'static str,
    picked: Picked,
    contour: usize,
    pocket: usize,
    /// Of an engraving and of a slot alike: both run along the curves.
    along: usize,
}

#[test]
fn every_operation_takes_a_face_a_curve_a_region_a_text_and_a_whole_sketch() {
    let mut driver = crate::start("machining-sketch-taken");
    drawn_block(&mut driver);
    part_row_opened(&mut driver);
    let row = sketch_row(&driver);
    let rows = [
        TakenRow {
            what: "the face",
            picked: Picked::At(on_top(Point2 { x: 37.0, y: 27.0 })),
            contour: 1,
            pocket: 1,
            along: 1,
        },
        TakenRow {
            what: "a side",
            picked: Picked::On(on_top(Point2 { x: 3.0, y: 10.0 })),
            contour: 1,
            pocket: 1,
            along: 1,
        },
        TakenRow {
            what: "the region",
            picked: Picked::At(on_top(Point2 { x: 5.0, y: 8.0 })),
            contour: 1,
            pocket: 2,
            along: 1,
        },
        TakenRow {
            what: "the text",
            picked: Picked::At(on_top(Point2 { x: 28.0, y: 13.0 })),
            contour: 3,
            pocket: 3,
            along: 3,
        },
        TakenRow { what: "the sketch", picked: Picked::Row, contour: 5, pocket: 5, along: 5 },
    ];
    let mut faults = Vec::new();
    for TakenRow { what, picked, contour, pocket, along } in rows {
        for (command, wanted) in [("contour", contour), ("pocket", pocket), ("engrave", along), ("slot", along)] {
            let tool = Code::new(command).expect("a code");
            driver.run_named(qymcad::harness::MACHINING, tool).expect("the command run");
            driver.settle().expect("settled");
            match picked {
                Picked::At(at) => driver.click_aim(&Aim::Face(at)).expect("the top clicked"),
                Picked::On(at) => driver.click_aim(&Aim::Edge(at)).expect("the line clicked"),
                Picked::Row => driver.press_words(&row).expect("the row clicked"),
            }
            driver.settle().expect("settled");
            choose_typed(&mut driver);
            driver.type_field(&FieldKey::of(code!("diameter")), "0.4").expect("a fine cutter typed");
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            let runs = |kind: &OperationKind| Some(kind.curves().iter().map(|curves| curves.runs.len()).sum::<usize>());
            let made = cam_operations(&driver, runs);
            if made != [wanted] {
                faults.push(format!("{command} on {what}: loops {made:?}, not {wanted}"));
            }
            while driver.tool_in_hand().is_some() {
                driver.escape().expect("Esc");
                driver.settle().expect("settled");
            }
            driver.clear_selection().expect("the selection let go");
            if !made.is_empty() {
                driver.undo().expect("undo");
                driver.settle().expect("settled");
            }
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE TICK OF THE ROW OF A SKETCH hides it in the view and shows it again: hidden, a click where a side of its
/// rectangle runs takes nothing of it - the tick is view state, no step of the document.
#[test]
fn the_tick_of_the_row_of_a_sketch_hides_it_and_shows_it_again() {
    let mut driver = crate::start("machining-sketch-tick");
    drawn_block(&mut driver);
    part_row_opened(&mut driver);
    let row = sketch_row(&driver);
    let steps = driver.undo_steps().expect("the steps");
    // what "Engrave" takes where the side of the rectangle runs: the sketch, or the face of the copy under it
    let taken = |driver: &mut Driver| {
        qymcad_harness::run_on_line(driver, code!("engrave"), on_top(Point2 { x: 3.0, y: 10.0 }))
            .expect("Engrave taken, the side clicked");
        let of_sketch = |tool: &qymcad_tool::ToolView<'_>| {
            let curves = qymcad_tool::SlotKey::of(code!("curves"));
            let held = tool.state.values(&curves).iter();
            let records = held.filter(|value| {
                matches!(value, qymcad_tool::SlotValue::Item(picked) if matches!(picked.item, ItemRef::Record(_)))
            });
            records.count()
        };
        let count = driver.harness().held(of_sketch);
        while driver.tool_in_hand().is_some() {
            driver.escape().expect("Esc");
            driver.settle().expect("settled");
        }
        driver.clear_selection().expect("the selection let go");
        driver.settle().expect("settled");
        count
    };
    let press = |driver: &mut Driver| {
        let line = driver.widget(&row).and_then(|node| node.bounds).expect("the row of the sketch");
        driver.press_tick_on(line).expect("its tick pressed");
    };
    let before = taken(&mut driver);
    press(&mut driver);
    let hidden = taken(&mut driver);
    press(&mut driver);
    let again = taken(&mut driver);
    let after = driver.undo_steps().expect("the steps");
    driver.quit();
    assert_eq!([before, hidden, again], [Some(1), Some(0), Some(1)], "the curves of the sketch taken by a click on it");
    assert_eq!(after, steps, "the tick is a step of the document");
}

/// A SKETCH CHANGED MARKS ITS OPERATION AND TAKING AGAIN CLEARS IT: the line engraved, a second one drawn on from its
/// end in the CAD; the row marked, "Take the contour again" of its menu pressed - the engraving runs along both as one
/// step, and its row says nothing.
#[test]
fn a_changed_sketch_marks_its_operation_and_taking_again_clears_the_mark() {
    let mut driver = crate::start("machining-sketch-again");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), on_top(Point2 { x: 15.0, y: 5.0 }))
        .expect("the line clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the CAD worked in");
    driver.open_row(AnyId::Sketch(last_sketch(&driver))).expect("the sketch opened");
    driver.settle().expect("settled");
    qymcad_harness::lines(&mut driver, &[Point2 { x: 25.0, y: 5.0 }, Point2 { x: 25.0, y: 15.0 }]).expect("drawn");
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver).expect("the Machining worked in");
    let curves = |driver: &Driver| {
        let of = |kind: &OperationKind| Some(kind.curves().first()?.runs.iter().map(|run| run.curves.len()).sum());
        cam_operations::<usize>(driver, of)
    };
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-engrave-row"), 1);
    let says = driver.say(key!("cam-curves-changed"));
    let marked = row_marked(&mut driver, &MarkAsked { row: &row, says: &says });
    let before = curves(&driver);
    let steps = driver.undo_steps().expect("the steps");
    assert!(marked, "the row of the engraving is not marked");
    crate::of_the_row(&mut driver, &row, key!("cam-take-again"));
    let after = curves(&driver);
    let taken = driver.undo_steps().expect("the steps");
    let still = row_marked(&mut driver, &MarkAsked { row: &row, says: &says });
    driver.quit();
    assert_eq!((before, after), (vec![1], vec![2]), "the curves of the engraving before and after");
    assert_eq!(taken, steps + 1, "taking again is not one step");
    assert!(!still, "the mark stays after the curves were taken again");
}

/// The centres of the two holes drawn on the top of the block.
const HOLES: [Point2; 2] = [Point2 { x: 10.0, y: 10.0 }, Point2 { x: 30.0, y: 20.0 }];

/// HOLES OF A CHANGED SKETCH TAKEN AGAIN ARE A STEP NAMED BY THE HOLES: a whole sketch drilled by its row, a circle
/// more drawn in it in the CAD, "Take the holes again" of the menu of the drilling pressed - the circle is drilled too,
/// as one step, and the step undo takes back is called by the holes, not by a contour.
#[test]
fn holes_of_a_changed_sketch_are_taken_again_as_a_step_named_by_the_holes() {
    let mut driver = crate::start("machining-holes-again");
    drawn_block_of(&mut driver, |driver| {
        for at in HOLES {
            qymcad_harness::circle(driver, at, qymcad_harness::SPOT_RADIUS).expect("a circle");
        }
    });
    part_row_opened(&mut driver);
    let sketch = sketch_row(&driver);
    driver.run_named(qymcad::harness::MACHINING, code!("drill")).expect("the command run");
    driver.settle().expect("settled");
    driver.press_words(&sketch).expect("the row of the sketch clicked");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the CAD worked in");
    driver.open_row(AnyId::Sketch(last_sketch(&driver))).expect("the sketch opened");
    driver.settle().expect("settled");
    qymcad_harness::circle(&mut driver, Point2 { x: 25.0, y: 8.0 }, qymcad_harness::SPOT_RADIUS).expect("a circle");
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver).expect("the Machining worked in");
    let holes = |driver: &Driver| cam_operations(driver, |kind| Some(kind.holes()?.holes.len()));
    let before = holes(&driver);
    let steps = driver.undo_steps().expect("the steps");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-drill-row"), 1);
    crate::of_the_row(&mut driver, &row, key!("cam-take-holes-again"));
    driver.settle().expect("settled");
    let after = holes(&driver);
    let made = driver.undo_steps().expect("the steps") - steps;
    let called = driver.harness().read(|read| read.names().undo.first().map(|name| name.phrase.clone())).flatten();
    driver.quit();
    assert_eq!((before, after), (vec![2], vec![3]), "the holes of the drilling before and after");
    assert_eq!(made, 1, "taking again is not one step");
    assert_eq!(called, Some(qymcad_phrase::Phrase::new(key!("cam-step-take-holes-again"))), "the name of the step");
}

/// THE SKETCHES STAND ON THE COPY, NOT ON THE PART: the second block of an assembly with a line on its top brought in,
/// the block moved 25 along X in the CAD - its copy stays, and the line is seen and clicked on the copy.
#[test]
fn the_sketches_of_a_part_stand_on_its_copy_after_the_part_moved_in_the_cad() {
    use crate::assembly::{SECOND_TOP, parts};
    let mut driver = crate::start("machining-sketch-moved");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    let top = Aim::Face(SECOND_TOP);
    crate::machining_engrave::line_drawn_on(&mut driver, second, &top);
    let line = qymcad_harness::seen_on_last_sketch(&driver, Point2 { x: 80.0, y: 15.0 }).expect("the line seated");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the second block brought in");
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
        .expect("set up");
    press_machining(&mut driver).expect("the CAD worked in");
    crate::machining_engrave::put_at_25(&mut driver, second);
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the Machining worked in");
    driver.settle().expect("settled");
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), line).expect("the line clicked where its copy stands");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let placed = cam_section(&driver).parts().next().map(|entry| entry.part.placed).expect("the part");
    let kept = cam_operations(&driver, |kind| {
        let curves = kind.curves().into_iter().next()?;
        Some(placed.point(curves.plane.lift(curves.runs.first()?.curves.first()?.at(0.5))))
    });
    driver.quit();
    assert_eq!(kept.len(), 1, "the line on the copy is not engraved");
    assert!(kept[0].distance(line) < 1e-6, "the engraving runs at {:?}, not on the copy at {line:?}", kept[0]);
}

/// A POCKET TAKES ONE THING OF ONE PART: the top of the part and a region of the sketch drawn on it selected together
/// and "Clear pocket" run - the contours of the two are not weighed against each other, so the pair is refused in words
/// and Enter makes nothing.
#[test]
fn a_pocket_of_a_face_and_of_a_region_drawn_on_it_is_refused_in_words() {
    let mut driver = crate::start("machining-sketch-mixed");
    drawn_block(&mut driver);
    let face = Aim::Face(on_top(Point2 { x: 37.0, y: 27.0 }));
    let region = Aim::Face(on_top(Point2 { x: 5.0, y: 8.0 }));
    crate::machining_contour::select_all(&mut driver, &[face, region]);
    driver.run_named(qymcad::harness::MACHINING, code!("pocket")).expect("Clear pocket");
    driver.settle().expect("settled");
    let said = driver.widget(&driver.say(key!("cam-curves-mixed"))).is_some();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = cam_section(&driver).operations().count();
    driver.quit();
    assert!(said, "the face and the region together are not refused in words");
    assert_eq!(made, 0, "a pocket was made of the two");
}

/// A SKETCH IS CUT FROM ITS ROW IN THE CAD, from the click: the CAD worked in, the right button on the row of the
/// sketch, the Machining and "Cut contour" in its menu - the Machining is worked in with the contour in hand on the
/// curves of that sketch, and Enter makes it, as one step.
#[test]
fn a_sketch_is_cut_from_the_menu_of_its_row_in_the_cad() {
    let mut driver = crate::start("machining-sketch-from-cad");
    // a rectangle and a circle, each wide enough for the cutter offered: the whole sketch is cut
    drawn_block_of(&mut driver, |driver| {
        let corners = qymcad_harness::Corners { from: Point2 { x: 3.0, y: 5.0 }, to: Point2 { x: 19.0, y: 25.0 } };
        qymcad_harness::rectangle(driver, corners).expect("the rectangle");
        qymcad_harness::circle(driver, Point2 { x: 28.0, y: 15.0 }, 4.0).expect("the circle");
    });
    press_machining(&mut driver).expect("the CAD worked in");
    driver.settle().expect("settled");
    let steps = driver.undo_steps().expect("the steps");
    let row = driver.tree_row_of(AnyId::Sketch(last_sketch(&driver))).expect("the row of the sketch").center();
    let machining = driver.say(key!("wb-machining"));
    driver.menu_item_over(row, &machining).expect("the Machining in the menu of the row");
    driver.settle().expect("settled");
    driver.press(key!("cam-contour")).expect("Cut contour pressed");
    driver.settle().expect("settled");
    let bench = driver.harness().bench().map(|bench| bench.code().as_str().to_owned());
    let hand = driver.tool_in_hand();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = cam_section(&driver).operations().count();
    let after = driver.undo_steps().expect("the steps");
    let said = driver.harness().words_since(0);
    driver.quit();
    assert_eq!(bench.as_deref(), Some(qymcad::harness::MACHINING), "the Machining is not worked in");
    assert!(hand.is_some(), "no tool in hand: {said:?}");
    assert_eq!(made, 1, "not one operation: {said:?}");
    assert_eq!(after, steps + 1, "not one step: {said:?}");
}
