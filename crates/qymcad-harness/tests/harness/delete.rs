//! One question before a delete, whichever door it was pressed from: the key of a delete (Delete, or Backspace as the
//! released window took it), the menu of a row of the tree and the button of the properties card each open the same
//! question, which names what is built on what goes and
//! changes nothing until it is answered; No leaves the document as it was, Yes deletes in one step.

use qymcad_doc::AnyId;
use qymcad_harness::{Button, Driver, Fixture};
use qymcad_phrase::{Arg, Phrase, key};

use crate::{body_words, start};

/// A door a delete is pressed from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    /// The key of a delete, the row selected.
    Key,
    /// Its second key, Backspace, the row selected.
    BackKey,
    /// The menu of the row of the tree.
    RowMenu,
    /// The button of the properties card of the record selected.
    Card,
}

/// The middle of the row of the tree showing `id`.
fn row_of(driver: &Driver, id: AnyId) -> egui::Pos2 {
    crate::row_rect(driver, id).center()
}

/// What the document holds that a delete may change: its sketch, and the steps the history can undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stands {
    sketch: Option<AnyId>,
    steps: usize,
}

/// What the document holds now.
fn stands(driver: &Driver) -> Stands {
    driver
        .harness()
        .read(|read| read.doc().sketches().ids().max().map(AnyId::Sketch))
        .map(|sketch| Stands { sketch, steps: crate::undo_steps(driver) })
        .expect("the program runs")
}

/// Whether the question before a delete stands open: its title on screen. The question is a modal of the shell, its
/// title the first line of the modal, not the title bar of a window.
fn asked(driver: &Driver) -> bool {
    let title = driver.say(key!("win-delete-q"));
    driver.widgets(&title).iter().any(|node| node.bounds.is_some())
}

/// The delete of the block's sketch pressed from `door`.
fn press_delete(driver: &mut Driver, door: Door, sketch: AnyId) {
    let row = row_of(driver, sketch);
    driver.click(row).expect("the row is selected");
    match door {
        Door::Key => driver.key(egui::Key::Delete).expect("the key is given"),
        Door::BackKey => driver.key(egui::Key::Backspace).expect("the key is given"),
        Door::RowMenu => {
            driver.click_with(row, Button::Secondary).expect("the menu of the row opens");
            // the released menu of a sketch's row says what goes: "Delete the sketch"
            driver.press(key!("act-delete-sketch")).expect("the menu of the row offers a delete");
        }
        Door::Card => driver.press(key!("act-delete-sketch")).expect("the card offers a delete"),
    }
    driver.settle().expect("the program comes to rest");
}

/// EVERY DOOR OF A DELETE ASKS FIRST, the same question naming what is built on what goes, and nothing is deleted until
/// the answer: No leaves the document as it was, Yes from the last door deletes in one step.
#[test]
fn every_door_of_a_delete_asks_one_question_and_changes_nothing_until_the_answer() {
    let mut driver = start("delete-asks-once");
    Fixture::Block.build(&mut driver).expect("the block is built");
    let before = stands(&driver);
    let sketch = before.sketch.expect("the block stands on a sketch");
    let doors = [Door::Key, Door::BackKey, Door::RowMenu, Door::Card];
    for door in doors {
        press_delete(&mut driver, door, sketch);
        assert!(asked(&driver), "{door:?}: the delete did not ask");
        // what goes is named as the released question named it: "the sketch «...»", not the bare name
        let name = driver.row_words(sketch).expect("the program runs");
        let goes = Phrase::new(key!("del-sketch-named")).with("name", Arg::Text(name));
        let said = driver
            .harness()
            .say(&Phrase::new(key!("confirm-delete-what")).with("what", Arg::List(vec![Arg::Phrase(Box::new(goes))])));
        assert!(!driver.widgets(&said).is_empty(), "{door:?}: the question does not say {said:?}");
        assert_eq!(stands(&driver), before, "{door:?}: the question changed the document");
        let cascade = driver.say(key!("confirm-with-dependents"));
        assert!(
            !driver.widgets(&cascade).is_empty(),
            "{door:?}: the question does not offer what is built on the sketch"
        );
        if door == Door::Card {
            driver.enter().expect("Enter answers yes");
            let after = Stands { sketch: None, steps: before.steps + 1 };
            assert_eq!(stands(&driver), after, "{door:?}: yes deletes the sketch in one step");
        } else {
            driver.press(key!("confirm-no")).expect("the question has No");
            assert!(!asked(&driver), "{door:?}: No closes the question");
            assert_eq!(stands(&driver), before, "{door:?}: No changed the document");
        }
    }
    driver.quit();
}

/// Whether the node `id` stands in the timeline.
fn stands_in_timeline(driver: &Driver, id: AnyId) -> bool {
    let AnyId::Node(node) = id else { return false };
    driver.harness().read(|read| read.doc().node(node).is_some()).expect("the program runs")
}

/// A BODY IS DELETED AS THE RELEASED PROGRAM DELETED IT, after the one question: the body of the block a hole was
/// drilled through, its row selected, asked from the key of a delete and from the button of its card, is named as the
/// released question named it ("the body ..."); No changes nothing; Yes takes the extrude that first made the body in
/// one step, the hole built on it staying, red with its reason; one Ctrl+Z brings it back, and with what is built on
/// it ticked the hole goes in the same step.
#[test]
fn a_body_is_deleted_by_the_earliest_node_that_made_it_after_one_question() {
    let mut driver = start("delete-body");
    Fixture::BlockWithHole.build(&mut driver).expect("the block with its hole");
    let prism = driver.last_node(Some(qymcad_doc::FeatureCode::Prism)).expect("the block's extrude");
    let hole = driver.last_node(Some(qymcad_doc::FeatureCode::Hole)).expect("the hole");
    let before = stands(&driver);
    let body = body_words(&driver, 1);
    let goes = Phrase::new(key!("del-body-named")).with("name", Arg::Text(body.clone()));
    let said = driver
        .harness()
        .say(&Phrase::new(key!("confirm-delete-what")).with("what", Arg::List(vec![Arg::Phrase(Box::new(goes))])));
    for door in [Door::Key, Door::BackKey, Door::Card] {
        let row = driver
            .tree_row_showing(&body)
            .map_or_else(|error| panic!("the row of {body:?}: {error:?}"), |rect| rect.center());
        driver.click(row).expect("the body's row is selected");
        match door {
            Door::Key => driver.key(egui::Key::Delete).expect("the key is given"),
            Door::BackKey => driver.key(egui::Key::Backspace).expect("the key is given"),
            Door::Card | Door::RowMenu => driver.press(key!("mesh-delete")).expect("the card offers a delete"),
        }
        driver.settle().expect("the program comes to rest");
        assert!(asked(&driver), "{door:?}: the delete of the body did not ask");
        assert!(!driver.widgets(&said).is_empty(), "{door:?}: the question does not say {said:?}");
        assert_eq!(stands(&driver), before, "{door:?}: the question changed the document");
        if door == Door::Card {
            driver.enter().expect("Enter answers yes");
            assert!(!stands_in_timeline(&driver, prism), "{door:?}: the extrude that made the body stands");
            assert!(stands_in_timeline(&driver, hole), "{door:?}: the hole built on it went though left alone");
            assert_eq!(stands(&driver).steps, before.steps + 1, "{door:?}: yes deletes in one step");
            driver.undo().expect("Ctrl+Z");
            assert!(stands_in_timeline(&driver, prism), "one Ctrl+Z brings the extrude back");
            // with what is built on it ticked, the hole goes in the same step
            let row = driver.tree_row_showing(&body).map(|rect| rect.center()).expect("the row of the body");
            driver.click(row).expect("the body's row is selected");
            driver.key(egui::Key::Delete).expect("the key is given");
            driver.press(key!("confirm-with-dependents")).expect("the tick of what is built on it");
            driver.enter().expect("Enter answers yes");
            assert!(
                !stands_in_timeline(&driver, prism) && !stands_in_timeline(&driver, hole),
                "the tick takes the hole too"
            );
            assert_eq!(stands(&driver).steps, before.steps + 1, "the delete with its dependents is one step");
        } else {
            driver.press(key!("confirm-no")).expect("the question has No");
            assert!(!asked(&driver), "{door:?}: No closes the question");
            assert_eq!(stands(&driver), before, "{door:?}: No changed the document");
        }
    }
    driver.quit();
}

/// The share of the pixels of the view that differ from `before`: a rounding deleted changes a sliver of the part, a
/// part gone changes all it covered.
fn changed(driver: &mut Driver, before: &qymcad_raster::Picture) -> f64 {
    let now = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    let differ = now.pixels().iter().zip(before.pixels()).filter(|(a, b)| a != b).count();
    let total = now.pixels().len().max(1);
    f64::from(u32::try_from(differ).unwrap_or(u32::MAX)) / f64::from(u32::try_from(total).unwrap_or(u32::MAX))
}

/// The share of the view a deleted rounding may change: a rounding R2 of one edge is a sliver of the part, the part
/// gone is all of it (TO MEASURE at the first run and write here).
const ROUNDING_SHARE: f64 = 0.1;

/// The roundings of the timeline, in their order.
fn roundings(driver: &Driver) -> Vec<qymcad_doc::Id<qymcad_doc::Node>> {
    driver
        .harness()
        .read(|read| {
            read.doc()
                .timeline()
                .in_order()
                .filter(|node| matches!(node.kind, qymcad_doc::FeatureKind::Fillet(_)))
                .map(|node| node.id)
                .collect()
        })
        .expect("the program runs")
}

/// Whether the delete of a rounding takes what is built on it too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WithBuilt {
    /// The rounding alone.
    Alone,
    /// The tick of what is built on it set.
    Ticked,
}

/// A PART STAYS DRAWN AFTER ANY OF ITS ROUNDINGS IS DELETED: the shipped example of three roundings in a row, each of
/// them deleted from its row of the tree, alone and with what is built on it - the view right after Enter and once the
/// program comes to rest differs from the view before in a sliver of the part, not in the whole of it. Reported
/// behaviour: a rounding deleted, the part vanished and did not come back.
#[test]
fn a_part_stays_drawn_after_any_of_its_roundings_is_deleted() {
    let mut driver = start("delete-rounding");
    let example = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/test_fillet_new.qcad");
    let copy = driver.home().file("test_fillet_new.qcad");
    if let Some(folder) = copy.parent() {
        std::fs::create_dir_all(folder).expect("the folder of the copy");
    }
    std::fs::copy(&example, &copy).expect("the example copied");
    driver.open(&copy).expect("the example opens");
    driver.settle().expect("the program comes to rest");
    let before = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    let mut faults = Vec::new();
    for rounding in roundings(&driver) {
        for with in [WithBuilt::Alone, WithBuilt::Ticked] {
            let row = row_of(&driver, AnyId::Node(rounding));
            driver.click(row).expect("the row of the rounding is selected");
            driver.key(egui::Key::Delete).expect("the key is given");
            if with == WithBuilt::Ticked {
                driver.press(key!("confirm-with-dependents")).expect("the tick of what is built on it");
            }
            driver.enter().expect("Enter answers yes");
            let at_once = changed(&mut driver, &before);
            driver.settle().expect("the program comes to rest");
            let at_rest = changed(&mut driver, &before);
            if at_once > ROUNDING_SHARE || at_rest > ROUNDING_SHARE {
                faults.push(format!("{rounding:?} {with:?}: {at_once:.3} then {at_rest:.3} of the view changed"));
            }
            driver.undo().expect("Ctrl+Z");
            driver.settle().expect("the program comes to rest");
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "the part vanished after a delete: {faults:#?}");
}
