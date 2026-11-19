//! A TOOL OF A SKETCH OUTSIDE A SKETCH, AND A SKETCH OUTSIDE A PART: a dimension of a sketch taken from the search of
//! the commands in a part with no sketch open is refused in words, no tool comes into hand and the view stays 3D
//! (Reported behaviour: it turned the view of the part flat and held a tool with no bar that swallowed every click); in
//! an assembly the Part's sketch has no button on the bar and its key takes nothing.

use qymcad_harness::{Driver, Fixture, NewDoc};
use qymcad_phrase::{Tone, key};
use qymcad_tool::Runs;

/// A command of the registry by the code of its workbench and its own.
struct Named {
    bench: &'static str,
    code: &'static str,
}

/// The radius of a sketch.
const RADIUS: Named = Named { bench: "sketch", code: "dim-radius" };

/// The sketch of the Part.
const SKETCH: Named = Named { bench: "part", code: "sketch" };

/// The command of the registry `named` names.
fn command(driver: &Driver, named: &Named) -> qymcad::harness::CommandSeen {
    driver
        .harness()
        .commands()
        .into_iter()
        .find(|row| row.bench.as_str() == named.bench && row.command.command.as_str() == named.code)
        .unwrap_or_else(|| panic!("the registry holds the command {}:{}", named.bench, named.code))
}

#[test]
fn a_dimension_of_a_sketch_from_the_search_in_a_part_is_refused_in_words() {
    let mut driver = crate::start("sketch-tool-outside-a-sketch");
    Fixture::Block.build(&mut driver).expect("the block");
    let row = command(&driver, &RADIUS);
    assert!(matches!(row.runs, Runs::Tool(_)), "GUARD: the radius of a sketch is a tool");
    let said = driver.say(key!("cmd-needs-sketch"));
    let told = driver.harness().told_count();
    driver.search_for(&row.name).expect("the search lists the radius of a sketch");
    driver.settle().expect("the program comes to rest");
    let in_hand = driver.tool_in_hand();
    let flat = driver.view().expect("the view").sketch;
    let refused = driver.harness().told_since(told).into_iter().any(|t| t.tone == Tone::Refusal && t.words == said);
    driver.quit();
    assert_eq!(in_hand, None, "a tool of a sketch came into hand with no sketch open");
    assert_eq!(flat, None, "the view of the part turned to a sketch");
    assert!(refused, "no refusal says {said:?}");
}

#[test]
fn an_assembly_has_no_button_of_the_sketch_and_its_key_takes_nothing() {
    let mut driver = crate::start("no-sketch-in-an-assembly");
    driver.new_document(NewDoc::Assembly).expect("an assembly");
    let row = command(&driver, &SKETCH);
    let shown = driver.command_buttons().into_iter().any(|button| button.words == row.name);
    let _given = driver.binding(&row.key).expect("the key of the sketch pressed");
    driver.settle().expect("the program comes to rest");
    let in_hand = driver.tool_in_hand();
    let opened = driver.view().expect("the view").sketch;
    driver.quit();
    assert!(!shown, "the bar of an assembly shows the button {:?}", row.name);
    assert_eq!(in_hand, None, "the key of the sketch took a tool in an assembly");
    assert_eq!(opened, None, "the key of the sketch opened a sketch in an assembly");
}

#[test]
fn the_bar_of_a_part_shows_the_button_of_the_sketch() {
    let mut driver = crate::start("sketch-button-in-a-part");
    Fixture::Block.build(&mut driver).expect("the block");
    let row = command(&driver, &SKETCH);
    let shown = driver.command_buttons().into_iter().any(|button| button.words == row.name);
    driver.quit();
    assert!(shown, "the bar of a part shows no button {:?}", row.name);
}
