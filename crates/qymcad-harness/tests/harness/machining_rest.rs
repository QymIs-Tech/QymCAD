//! THE REST AND THE COLOURS OF WHAT IS LEFT, from the click: the top of the block cleared by a mill of 6 mm, then by one
//! of 3 mm that takes only the corners, chosen in the drop-down "What is cut"; the path of the rest follows the
//! operation above it when that one is left out of the work; "Simulate" colours the stock by what is left on the part,
//! with the words of its colours.

use qymcad_cam::CutsWhat;
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, laid_volume, plan_row_words};
use qymcad_math::work::{WorkKind, done_here};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, Code, code};

use crate::machining::{cut_pixels, pockets};
use crate::machining_entry::{Chosen, choose, put};

/// What of the pocket the second mill cuts.
fn cuts(choice: Code) -> Chosen {
    Chosen { group: code!("cuts-what"), choice }
}

/// "Clear pocket" in hand on the top of the block, down to it by a mill of `diameter`: over the part, where the path is
/// seen whole.
fn pocket_in_hand(driver: &mut Driver, diameter: &str) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    let run = RunOn { aim: &top, command: code!("pocket"), ends: RunEnds::InHand };
    qymcad_harness::run_on(driver, run).expect("Clear pocket on the top");
    put(driver, &code!("diameter"), diameter);
}

/// The block with its top cleared by a mill of 6 mm.
fn cleared(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    pocket_in_hand(&mut driver, "6");
    crate::entered(&mut driver);
    driver
}

#[test]
fn a_smaller_mill_by_the_rest_draws_the_corners_alone_is_kept_and_follows_the_plan() {
    let mut driver = cleared("machining-rest");
    let first_alone = cut_pixels(&mut driver);
    pocket_in_hand(&mut driver, "3");
    let whole = cut_pixels(&mut driver);
    assert!(whole > first_alone, "GUARD: the pocket in hand is not seen: {whole} pixels, {first_alone} before");
    choose(&mut driver, cuts(code!("rest")));
    driver.settle().expect("the path of the rest is computed");
    let rest = cut_pixels(&mut driver);
    assert!(rest < whole, "the rest is drawn as the whole pocket: {rest} pixels of {whole}");
    crate::entered(&mut driver);
    let kept: Vec<CutsWhat> = pockets(&driver).iter().map(|one| one.cuts).collect();
    assert_eq!(kept, [CutsWhat::Whole, CutsWhat::Rest]);

    // the operation above left out of the work: the rest is the whole pocket, its path computed again
    let both = cut_pixels(&mut driver);
    let first = plan_row_words(&driver, key!("cam-plan-pocket-row"), 1);
    crate::of_the_row(&mut driver, &first, key!("act-suppress"));
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("the program comes to rest");
    let alone = cut_pixels(&mut driver);
    assert!(alone > rest, "the rest does not follow the operation left out: {alone} pixels, {rest} after it");
    let before = done_here();
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let work = done_here().since(before);
    assert_eq!(work.of(WorkKind::PathComputed), 0, "a path held is computed again, or waits for its stock");
    let back = cut_pixels(&mut driver);
    assert!(back.abs_diff(both) < 20, "taken back into the work the paths are others: {back} pixels, {both} before");
    driver.quit();
}

#[test]
fn a_rest_with_nothing_left_says_so_and_makes_no_operation() {
    let mut driver = cleared("machining-rest-nothing");
    pocket_in_hand(&mut driver, "6");
    choose(&mut driver, cuts(code!("rest")));
    driver.settle().expect("the program comes to rest");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let wrong = driver.say(key!("toolpath-rest-nothing-left"));
    assert!(driver.widget(&wrong).is_some(), "nothing is said");
    assert_eq!(pockets(&driver).len(), 1, "an operation that cuts nothing is made");
    driver.quit();
}

#[test]
fn the_simulation_colours_what_is_left_what_is_within_and_what_is_cut_into_with_their_words() {
    let mut driver = crate::start("machining-colours");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    pocket_in_hand(&mut driver, "6");
    put(&mut driver, &code!("depth"), "3");
    crate::entered(&mut driver);
    driver.run_named(qymcad::harness::MACHINING, code!("simulate")).expect("the command pressed");
    driver.settle().expect("the program comes to rest");
    let volume = |driver: &mut Driver, tag| laid_volume(driver, tag).expect("what is laid measured");
    let legend = |driver: &Driver, by: f64| {
        let row = |says| driver.harness().say(&Phrase::new(says).with("within", Arg::length(by)));
        [key!("cam-sim-legend-left"), key!("cam-sim-legend-within"), key!("cam-sim-legend-gouged")].map(row)
    };
    assert!(volume(&mut driver, "machining-stock-left").abs() < 1e-9, "coloured before it is asked");
    assert!(legend(&driver, 0.1).iter().all(|row| driver.widget(row).is_none()), "a legend with no colours");

    let before = done_here();
    choose(&mut driver, Chosen { group: code!("colours"), choice: code!("parts") });
    driver.settle().expect("the comparison worked out");
    assert!(done_here().since(before).of(WorkKind::SquareOpened) > 0, "GUARD: the search is not counted");
    assert!(volume(&mut driver, "machining-stock-left") > 0.0, "the whole stock is not material left");
    for row in legend(&driver, 0.1) {
        assert!(driver.widget(&row).is_some(), "\"{row}\" is not said");
    }
    let to_end = driver.say(key!("cam-sim-to-end"));
    driver.press_words(&to_end).expect("To end pressed");
    driver.settle().expect("the program comes to rest");
    assert!(volume(&mut driver, "machining-gouge") > 0.0, "3 mm into the part is not red");

    let before = done_here();
    put(&mut driver, &code!("within"), "0.5");
    driver.settle().expect("the comparison worked out again");
    let opened = done_here().since(before).of(WorkKind::SquareOpened);
    assert_eq!(opened, 0, "the worst places are searched again for another tolerance");
    for row in legend(&driver, 0.5) {
        assert!(driver.widget(&row).is_some(), "\"{row}\" is not said");
    }
    choose(&mut driver, Chosen { group: code!("colours"), choice: code!("material") });
    driver.settle().expect("the program comes to rest");
    assert!(volume(&mut driver, "machining-stock-left").abs() < 1e-9, "the colours stay on the material");
    driver.quit();
}
