//! The axis of a circular pattern of components on its bar, from the click: the kind of the pattern is its command's,
//! no list of layouts stands on the bar; the list of the axis offers X, Y, Z and "Pick an axis", and an edge of a part
//! picked is the axis the copies turn about.

use qymcad_doc::{BodyAxis, CompPatternAxis, CompPatternLayout};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use super::TOP;
use crate::start;

/// The upright edge of the block at its corner (40, 0), at its middle.
const UPRIGHT: Point3 = Point3 { x: 40.0, y: 0.0, z: 5.0 };

/// The axes of the circular patterns of components the document holds, as read.
fn axes(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .read(|read| {
            read.doc()
                .comp_patterns()
                .iter()
                .filter_map(|pattern| match &pattern.layout {
                    CompPatternLayout::Circular { axis, .. } => {
                        let on_edge = matches!(axis, CompPatternAxis::Body(on) if matches!(on.axis, BodyAxis::Edge(_)));
                        Some(if on_edge { "edge".to_owned() } else { format!("{axis:?}") })
                    }
                    CompPatternLayout::Linear(_) => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// THE CIRCULAR PATTERN OF COMPONENTS SHOWS NO LIST OF LAYOUTS AND TURNS ABOUT AN EDGE PICKED BY ITS LIST OF THE AXIS:
/// the circular pattern pressed and the block clicked - no list on the bar shows "Linear pattern" or "Circular
/// pattern"; "Pick an axis" chosen in the list of the axis, Enter makes nothing while no axis is picked; the upright
/// edge of the block clicked and Enter - one pattern, turning about that edge. Reported behaviour: the bar of the
/// pattern of components showed a list "Linear / Circular pattern" and its axis could be X, Y or Z alone.
#[test]
fn the_circular_pattern_of_components_shows_no_layout_list_and_turns_about_an_edge_picked_by_its_axis_list() {
    let mut driver = start("asm-pattern-axis-picked");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let command = crate::command_coded(&driver, &crate::CIRCULAR_PATTERN);
    driver.run_command(&command).expect("the circular pattern pressed");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(TOP)).expect("the block clicked");
    driver.settle().expect("settled");
    let lists: Vec<String> = [key!("cmdname-comp-pattern-linear"), key!("cmdname-comp-pattern-circular")]
        .into_iter()
        .map(|words| driver.say(words))
        .filter(|words| driver.list_showing(words).is_some())
        .collect();
    let pick = ModeIs { group: ModeKey::of(code!("about")), choice: ChoiceKey::of(code!("pick")) };
    driver.set_mode(&pick).expect("\"Pick an axis\" chosen in the list of the axis");
    driver.settle().expect("settled");
    driver.enter().expect("Enter with no axis");
    driver.settle().expect("settled");
    let unpicked = axes(&driver);
    let in_hand = format!("{:?}", driver.tool_in_hand());
    driver.click_aim(&Aim::Edge(UPRIGHT)).expect("the upright edge clicked");
    driver.settle().expect("settled");
    let held = driver.harness().held(|held| format!("{:?}", held.state.slots)).unwrap_or_default();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let picked = axes(&driver);
    let told: Vec<String> = driver.harness().told().into_iter().map(|told| told.words).collect();
    driver.quit();
    assert!(lists.is_empty(), "the lists of layouts on the bar: {lists:?}");
    assert!(unpicked.is_empty(), "a pattern made with no axis picked: {unpicked:?}");
    assert_eq!(
        picked,
        vec!["edge".to_owned()],
        "the axes of the patterns made; in hand {in_hand}, held {held}, told {told:?}"
    );
}
