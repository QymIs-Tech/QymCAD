//! The Assembly driven by hand, in real frames, as the released program's window scenarios drove it: the panel of
//! joints (the start of a joint, the grounding, one list of the joints and mates), every tool of the Assembly taken,
//! heard and dropped by Esc, a joint made by two clicks on faces of two parts and reopened from its row, a free part
//! dragged by the mouse, the clash count switched on the path bar, and no raw key of the catalogue on any of these
//! screens.

use qymcad_doc::{AnyId, ComponentKind, ComponentRec, Grounding, Id, ItemRef};
use qymcad_harness::{Button, DragPath, Driver, End, Fixture, SCREEN, ToolUse};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, ChoiceKey, Code, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

use crate::start;

mod previews;

/// The left edge of the right panel, points: the panel of joints stands right of the view.
pub(crate) const PANEL_LEFT: f32 = 900.0;

/// The top of the first block of the fixtures (40 x 30 x 10 at the origin).
pub(crate) const FIRST_TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };
/// The top of the second block, 60 along X.
pub(crate) const SECOND_TOP: Point3 = Point3 { x: 80.0, y: 15.0, z: 10.0 };

/// The parts of the root assembly, in their order.
pub(crate) fn parts(driver: &Driver) -> Vec<Id<ComponentRec>> {
    driver.root_parts().expect("the program runs")
}

/// The joints of the document.
pub(crate) fn joint_count(driver: &Driver) -> usize {
    driver.harness().read(|read| read.doc().joints().iter().count()).unwrap_or_default()
}

/// The grounding of a part.
pub(crate) fn grounding(driver: &Driver, part: Id<ComponentRec>) -> Option<Grounding> {
    driver.harness().read(|read| read.doc().component(part).map(|c| c.grounding)).flatten()
}

/// The placement of a part, as its debug words: compared before and after a drag.
pub(crate) fn placement(driver: &Driver, part: Id<ComponentRec>) -> String {
    driver.harness().read(|read| format!("{:?}", read.doc().component(part).map(|c| c.placement))).unwrap_or_default()
}

/// The centre of the widget in the right panel whose words are `words`.
pub(crate) fn in_panel(driver: &Driver, words: &str) -> Option<egui::Pos2> {
    driver
        .widgets(words)
        .into_iter()
        .filter_map(|node| node.bounds)
        .filter(|rect| rect.left() >= PANEL_LEFT)
        .map(|rect| rect.center())
        .next()
}

/// The switch held for a joint laid as it stands.
const AS_BUILT: &[Code] = &[code!("as-built")];
/// The switch held for a joint laid by the origins of the parts.
const BY_ORIGIN: &[Code] = &[code!("by-origin")];

/// The words of a part's row in the grounding list.
pub(crate) fn part_row(driver: &Driver, part: Id<ComponentRec>) -> String {
    let name = driver.row_words(AnyId::Component(part)).expect("the part has a row");
    driver.harness().say(&Phrase::new(key!("jp-part-row")).with("name", Arg::Text(name)))
}

/// Every label on screen that is a raw key of the catalogue (`jp-title`, `j-kind`): words never translated.
pub(crate) fn raw_keys(driver: &Driver) -> Vec<String> {
    let raw = |text: &str| {
        let parts: Vec<&str> = text.split('-').collect();
        parts.len() >= 2
            && parts
                .iter()
                .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
    };
    driver.harness().seen().nodes.iter().filter_map(|node| node.label.clone()).filter(|label| raw(label)).collect()
}

#[test]
fn the_panel_of_joints_starts_a_joint_grounds_a_part_and_lists_one_row_per_joint() {
    let mut driver = start("assembly-panel");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("the hinges are built");
    let mut faults: Vec<String> = Vec::new();
    let start_joint = driver.say(key!("jp-start-joint"));
    if in_panel(&driver, &start_joint).is_none() {
        faults.push(format!("the panel offers {start_joint:?}"));
    }
    let heading = driver.say(key!("jp-grounding"));
    if in_panel(&driver, &heading).is_none() {
        faults.push(format!("the panel heads the grounding with {heading:?}"));
    }
    if joint_count(&driver) != 2 {
        let told: Vec<String> = driver.harness().told().into_iter().rev().take(4).map(|told| told.words).collect();
        faults.push(format!("two joints stand, {} found; told {told:?}", joint_count(&driver)));
    }
    let all = parts(&driver);
    let first = *all.first().expect("the fixture holds parts");
    let row = part_row(&driver, first);
    // the first joint grounded the part of its first end, nothing being grounded before it: a click frees it, the next
    // grounds it again
    for (click, wanted) in [(1, Grounding::Free), (2, Grounding::Grounded)] {
        if let Some(at) = in_panel(&driver, &row) {
            driver.click(at).expect("the click lands");
        } else {
            faults.push(format!("the grounding list shows {row:?}"));
            break;
        }
        driver.settle().expect("the program settles");
        if grounding(&driver, first) != Some(wanted) {
            faults.push(format!("click {click} on the grounding row leaves {:?}", grounding(&driver, first)));
        }
    }
    let raw = raw_keys(&driver);
    if !raw.is_empty() {
        faults.push(format!("raw keys on the assembly screen: {raw:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "the panel of joints: {faults:#?}");
}

#[test]
fn every_assembly_tool_is_taken_speaks_and_is_dropped_by_escape() {
    let mut driver = start("assembly-tools");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let bench = driver.harness().bench();
    // every tool a command of the Assembly takes; the connector is taken from the panel, the drag and the gizmo by the
    // mouse on a part, each checked where it is taken
    let commanded: Vec<_> = driver
        .harness()
        .commands()
        .into_iter()
        .filter_map(|row| match row.runs {
            qymcad_tool::Runs::Tool(run) => Some(run.tool),
            qymcad_tool::Runs::Action(_) | qymcad_tool::Runs::Press(_) => None,
        })
        .collect();
    let tools: Vec<_> = driver
        .harness()
        .contracts()
        .into_iter()
        .map(|contract| contract.tool)
        .filter(|id| Some(&id.bench) == bench.as_ref() && commanded.contains(id))
        .collect();
    assert!(!tools.is_empty(), "the Assembly registers its tools");
    let mut faults: Vec<String> = Vec::new();
    for tool in tools {
        if let Err(error) = driver.take(&tool) {
            faults.push(format!("{}: not taken: {error}", tool.tool.as_str()));
            continue;
        }
        driver.settle().expect("the program settles");
        if driver.tool_in_hand().as_ref() != Some(&tool) {
            faults.push(format!("{}: not in hand", tool.tool.as_str()));
        }
        let raw = raw_keys(&driver);
        if !raw.is_empty() {
            faults.push(format!("{}: raw keys on its bar: {raw:?}", tool.tool.as_str()));
        }
        driver.escape().expect("Esc");
        driver.settle().expect("the program settles");
        if driver.tool_in_hand().is_some() {
            faults.push(format!("{}: Esc leaves it in hand", tool.tool.as_str()));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "the tools of the Assembly: {faults:#?}");
}

/// A JOINT IS MADE BY A CLICK ON EACH PART AND ENTER; one click on its row of the list selects it and reopens nothing, a
/// double click reopens it in its tool, as the released list held a joint clicked once (`hold_joint`) and opened it on
/// a double click (`PropsAsk::EditJoint`); Esc on the joint reopened keeps it.
#[test]
fn a_joint_is_made_by_a_click_on_each_part_and_reopened_by_a_double_click_on_its_row() {
    let mut driver = start("assembly-joint");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let tool = driver
        .harness()
        .contracts()
        .into_iter()
        .map(|contract| contract.tool)
        .find(|id| id.tool.as_str() == "joint")
        .expect("the joint tool");
    driver.take(&tool).expect("the joint is taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first anchor");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second anchor");
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    assert_eq!(joint_count(&driver), 1, "two clicks and Enter make one joint");
    let id = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).next()).flatten().expect("a joint");
    let words = driver.row_words(AnyId::Joint(id)).expect("the joint has a name");
    let row = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|n| n.label.as_deref().is_some_and(|l| l.starts_with(&words)))
        .filter_map(|node| node.bounds)
        .find(|rect| rect.left() >= PANEL_LEFT)
        .map(|rect| rect.center())
        .expect("the joint has its row in the list of the panel");
    driver.click(row).expect("the row is picked");
    driver.settle().expect("the program settles");
    let selected = driver
        .harness()
        .read(|read| read.selection().items().iter().any(|picked| picked.item == ItemRef::Record(AnyId::Joint(id))))
        .unwrap_or(false);
    assert!(
        selected && driver.tool_in_hand().is_none(),
        "one click on the row selects the joint ({selected}) and reopens nothing ({:?})",
        driver.tool_in_hand()
    );
    driver.double_click(row).expect("the row is double-clicked");
    driver.settle().expect("the program settles");
    assert_eq!(driver.tool_in_hand().as_ref(), Some(&tool), "a double click on the row reopens the joint in its tool");
    driver.escape().expect("Esc");
    driver.settle().expect("the program settles");
    assert_eq!(joint_count(&driver), 1, "Esc on a reopened joint keeps it");
    driver.quit();
}

#[test]
fn a_part_is_led_by_shift_and_the_left_button_and_every_bare_button_over_it_moves_the_view() {
    let mut driver = start("assembly-drag");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let all = parts(&driver);
    let second = *all.get(1).expect("two parts");
    let camera = |driver: &mut Driver| format!("{:?}", driver.view().expect("the view").camera);
    let mut faults: Vec<String> = Vec::new();
    // every bare button led across a part moves the view and leaves the part
    for button in [Button::Primary, Button::Middle, Button::Secondary] {
        let from = driver.aim(&Aim::Face(SECOND_TOP)).expect("the second block is on screen");
        let to = egui::pos2((from.x + 60.0).min(SCREEN.width - 400.0), from.y + 30.0);
        let (was, seen) = (placement(&driver, second), camera(&mut driver));
        driver.drag(&DragPath { from, to, button, steps: None }).expect("the drag");
        if placement(&driver, second) != was {
            faults.push(format!("{button:?} led across the part carried it"));
        }
        if camera(&mut driver) == seen {
            faults.push(format!("{button:?} led across the part left the view as it stood"));
        }
    }
    // Shift and the left button lead the part, and let go the view is free again
    let from = driver.aim(&Aim::Face(SECOND_TOP)).expect("the second block is on screen");
    let to = egui::pos2((from.x + 80.0).min(SCREEN.width - 400.0), from.y + 40.0);
    let was = placement(&driver, second);
    driver
        .drag_holding(&DragPath { from, to, button: Button::Primary, steps: None }, egui::Modifiers::SHIFT)
        .expect("the drag");
    if placement(&driver, second) == was {
        faults.push("Shift and the left button led the part and it stayed".to_owned());
    }
    // the point grabbed follows the hand: the top of the block stands under where the button was let go, the pull of
    // each frame measured from where the drag began (a free part pulled 80 points flew 316 mm off)
    let top = crate::asm_rules::solved(&driver, second).map_or(SECOND_TOP, |placed| placed.point(SECOND_TOP));
    match driver.on_screen(top) {
        Some(under) if under.distance(to) <= 12.0 => {}
        under => faults.push(format!("the point grabbed stands at {under:?}, the hand let go at {to:?}")),
    }
    // the top of the second block where the part now stands: the press of the next drag is made on the part
    let top = crate::asm_rules::solved(&driver, second).map_or(SECOND_TOP, |placed| placed.point(SECOND_TOP));
    let from = driver.aim(&Aim::Face(top)).expect("the second block is on screen");
    let (was, seen) = (placement(&driver, second), camera(&mut driver));
    let to = egui::pos2(from.x - 60.0, from.y);
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: None }).expect("the drag");
    if placement(&driver, second) != was {
        faults.push("after the part was let go, the next bare drag carries it".to_owned());
    }
    if camera(&mut driver) == seen {
        faults.push(format!(
            "after the part was let go, the next bare drag leaves the view as it stood, {:?} in hand",
            driver.tool_in_hand()
        ));
    }
    driver.quit();
    assert!(faults.is_empty(), "a part led by the mouse: {faults:#?}");
}

/// THE CLASH COUNT IS SAID ONLY WHERE PARTS CROSS, as the released line under the switch: two blocks 20 apart, the
/// switch on and the measure landed, say no count (the released panel said none at 0).
#[test]
fn the_clash_count_is_said_only_where_parts_cross() {
    let mut driver = start("assembly-clash");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let switch = driver.say(key!("tree-interference"));
    driver.press_words(&switch).expect("the switch of the path bar");
    for _ in 0..50 {
        driver.settle().expect("the program settles");
    }
    let none = driver.harness().say(&Phrase::new(key!("tree-interference-n")).with("n", Arg::Count(0)));
    let measuring = driver.say(key!("asm-interference-measuring"));
    let said = |words: &str| {
        driver
            .harness()
            .seen()
            .nodes
            .iter()
            .any(|node| [&node.label, &node.value].into_iter().flatten().any(|shown| shown.contains(words)))
    };
    let counted = said(&none);
    let still = said(&measuring);
    driver.quit();
    assert!(!counted && !still, "two blocks 20 apart say no count: said {none:?} {counted}, measuring {still}");
}

/// The face of the first block that looks along +X, at the second block.
pub(crate) const FIRST_RIGHT: Point3 = Point3 { x: 40.0, y: 15.0, z: 5.0 };
/// The right of the second block, facing +X as the right of the first does: the left of the second faces away from the
/// view, and a click there lands on the top of the second block in front of it.
pub(crate) const SECOND_RIGHT: Point3 = Point3 { x: 100.0, y: 15.0, z: 5.0 };
/// The front of the second block, looking along -Y.
pub(crate) const SECOND_FRONT: Point3 = Point3 { x: 80.0, y: 0.0, z: 5.0 };
/// The front of the third block.
pub(crate) const THIRD_FRONT: Point3 = Point3 { x: 140.0, y: 0.0, z: 5.0 };
/// The face of the second block that looks along -X, at the first block.
pub(crate) const SECOND_LEFT: Point3 = Point3 { x: 60.0, y: 15.0, z: 5.0 };

/// A way a joint is made between the two blocks: its kind, its two faces, the switches set on its bar.
struct JointCase {
    /// What it is checked for.
    name: &'static str,
    /// The kind.
    kind: Code,
    /// The first face clicked.
    first: Point3,
    /// The second face clicked.
    second: Point3,
    /// The switches set on.
    on: &'static [Code],
    /// Whether the parts stand where they stood after it.
    stays: Stays,
    /// The side the view looks from as the second face is clicked, the first clicked from the home view: a face
    /// turned away from it is clicked from a side that shows it, as a person turns the view to it between the clicks.
    second_from: qymcad_view::StandardView,
}

/// Whether a joint leaves the parts where they stood.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stays {
    /// The joint holds the arrangement as it stands.
    Yes,
    /// The joint lines its anchors up and may move a part.
    Maybe,
}

/// The connectors of the document whose anchor is a part's origin.
fn origin_connectors(driver: &Driver) -> usize {
    driver
        .harness()
        .read(|read| read.doc().connectors().iter().filter(|c| c.anchor == qymcad_doc::ConnectorAnchor::Origin).count())
        .unwrap_or_default()
}

#[test]
fn a_joint_is_made_by_hand_in_every_way_its_bar_offers() {
    let cases = [
        JointCase {
            name: "a slider between faces that look at each other",
            kind: code!("slider"),
            first: FIRST_RIGHT,
            second: SECOND_LEFT,
            on: &[],
            stays: Stays::Maybe,
            second_from: qymcad_view::StandardView::Corner(qymcad_view::Octant::FrontLeftTop),
        },
        JointCase {
            name: "a rigid joint held as it stands",
            kind: code!("rigid"),
            first: FIRST_TOP,
            second: SECOND_TOP,
            on: AS_BUILT,
            stays: Stays::Yes,
            second_from: qymcad_view::StandardView::Home,
        },
        JointCase {
            name: "a revolute joint by the origins of the parts",
            kind: code!("revolute"),
            first: FIRST_TOP,
            second: SECOND_TOP,
            on: BY_ORIGIN,
            stays: Stays::Maybe,
            second_from: qymcad_view::StandardView::Home,
        },
    ];
    let mut faults: Vec<String> = Vec::new();
    for case in &cases {
        let mut driver = start("assembly-joint-ways");
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
        let all = parts(&driver);
        let before: Vec<String> = all.iter().map(|part| placement(&driver, *part)).collect();
        let tool = driver
            .harness()
            .contracts()
            .into_iter()
            .map(|contract| contract.tool)
            .find(|id| id.tool.as_str() == "joint")
            .expect("the joint tool");
        let using = ToolUse {
            modes: vec![ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(case.kind.clone()) }],
            switches: case.on.iter().map(|on| SwitchIs { key: SwitchKey::of(on.clone()), is: Lit::On }).collect(),
            end: End::InHand,
            ..ToolUse::of(tool, vec![Aim::Face(case.first)], Vec::new())
        };
        let second = driver
            .use_tool(&using)
            .and_then(|()| driver.look_from(case.second_from))
            .and_then(|()| driver.click_aim(&Aim::Face(case.second)))
            .and_then(|()| driver.enter());
        if let Err(error) = second {
            faults.push(format!("{}: {error}", case.name));
            driver.quit();
            continue;
        }
        if joint_count(&driver) != 1 {
            faults.push(format!("{}: {} joints made", case.name, joint_count(&driver)));
        }
        let errors: Vec<String> = driver
            .harness()
            .told()
            .into_iter()
            .filter(|told| told.tone == qymcad_phrase::Tone::Error)
            .map(|told| told.words)
            .collect();
        if !errors.is_empty() {
            faults.push(format!("{}: said {errors:?}", case.name));
        }
        let after: Vec<String> = all.iter().map(|part| placement(&driver, *part)).collect();
        if case.stays == Stays::Yes && before != after {
            faults.push(format!("{}: the parts moved", case.name));
        }
        if case.on.contains(&code!("by-origin")) && origin_connectors(&driver) != 2 {
            faults.push(format!("{}: {} ends at an origin", case.name, origin_connectors(&driver)));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "joints made by hand: {faults:#?}");
}

#[test]
fn a_connector_is_made_on_its_own_and_listed_in_the_panel() {
    let mut driver = start("assembly-connector");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let button = driver.say(key!("j-conn-new"));
    let at = in_panel(&driver, &button).expect("the panel offers a connector");
    driver.click(at).expect("the button");
    driver.settle().expect("the program settles");
    assert!(driver.tool_in_hand().is_some(), "the button takes the connector tool");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the anchor");
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    let standalone = driver
        .harness()
        .read(|read| read.doc().connectors().iter().filter(|c| c.life == qymcad_doc::ConnectorLife::Standalone).count())
        .unwrap_or_default();
    assert_eq!(standalone, 1, "one connector stands on its own");
    let id = driver.harness().read(|read| read.doc().connectors().iter().map(|c| c.id).next()).flatten().expect("it");
    let name = driver.row_words(AnyId::Connector(id)).expect("its name");
    let listed = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .any(|node| node.label.as_deref().is_some_and(|label| label.starts_with(&name)));
    driver.quit();
    assert!(listed, "the panel lists {name:?}");
}

/// THE INSERT COMMAND BRINGS A FILE IN, ITS REPEATED PRODUCT AS A COPY WHERE THE FILE PLACES IT: in an empty assembly,
/// Insert puts up the chooser; the STEP file of two plates (one product placed at the origin and 30 along X) and a
/// group holding a pin, chosen, comes in as its own assembly holding both plates, the second a part copying the first,
/// standing 30 along X, as the released Insert brought a file (a repeat of a product as a clone of its part).
/// Reported behaviour: the second plate never came in - the reading named the repeat's solid where the node of the
/// first plate was meant.
#[test]
fn the_insert_command_brings_a_file_with_its_repeated_product_as_a_copy_where_the_file_places_it() {
    let mut driver = start("asm-insert-step");
    Fixture::EmptyAssembly.build(&mut driver).expect("an empty assembly");
    let path = driver.home().file("two-plates.step");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
    std::fs::write(&path, include_bytes!("../data/assembly.step")).expect("the file");
    driver.run_named("assembly", code!("insert")).expect("Insert puts up the chooser");
    driver.answer_file(&path).expect("the file is chosen");
    let asked = driver.harness().read(|read| read.pending().is_some() || !read.dialogs().is_empty()).unwrap_or(false);
    if asked {
        driver.enter().expect("the landing is taken");
        driver.settle().expect("the file lands");
    }
    let parts = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components()
                .store()
                .ids()
                .filter_map(|id| doc.component(id))
                .filter(|c| c.kind == ComponentKind::Part)
                .count()
        })
        .unwrap_or(0);
    // where each copy stands in its assembly, along X
    let copies: Vec<f64> = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.timeline()
                .in_order()
                .filter(|node| matches!(node.kind, qymcad_doc::FeatureKind::Instance(_)))
                .filter_map(|node| doc.component(node.part))
                .map(|part| part.placement.shift.x)
                .collect()
        })
        .unwrap_or_default();
    driver.quit();
    assert_eq!(parts, 3, "two plates and the pin");
    assert!(copies.len() == 1 && (copies[0] - 30.0).abs() < 1e-6, "one copy standing 30 along X: {copies:?}");
}

/// The row of the first hinge of `two-hinges-in-assembly` in the list of joints.
const FIRST_HINGE: &str = "Revolute 1";
/// The row of its second hinge.
const SECOND_HINGE: &str = "Revolute 2";

/// A JOINT CLICKED IN THE LIST IS PICKED FOR THE TOOL IN HAND OR SELECTED, AND A DOUBLE CLICK REOPENS IT: the released list
/// gave a joint clicked to the relation in hand (`PropsAsk::RelationPick`), held it with nothing in hand (`hold_joint`)
/// and opened it for editing on a double click (`PropsAsk::EditJoint`). With each click reopening the hinge in the joint
/// tool, the relation taken, two hinges clicked in the list and Enter made no relation.
#[test]
fn a_joint_clicked_in_the_list_goes_to_the_relation_in_hand_or_is_selected_and_a_double_click_reopens_it() {
    let mut driver = start("joint-row-clicked");
    let fixture = Fixture::of(&qymcad_tool::FixtureRef::Builtin(
        qymcad_tool::FixtureCode::new("two-hinges-in-assembly").expect("a fixture code"),
    ))
    .expect("a known fixture");
    fixture.build(&mut driver).expect("two hinges");
    let mut faults = Vec::new();
    let relation = driver.tool("assembly", code!("relation")).expect("the relation tool");
    driver.take(&relation).expect("taken");
    for row in [FIRST_HINGE, SECOND_HINGE] {
        driver.click_aim(&Aim::Named(row.to_owned())).expect("the row clicked");
    }
    if driver.tool_in_hand().as_ref() != Some(&relation) {
        faults.push(format!("a joint clicked in the list put the relation down for {:?}", driver.tool_in_hand()));
    }
    driver.enter().expect("Enter");
    let relations = driver.harness().read(|read| read.doc().relations().len()).unwrap_or(0);
    if relations != 1 {
        faults.push(format!("two hinges clicked in the list and Enter made {relations} relations, not one"));
    }
    driver.put_down().expect("put down");
    driver.click_aim(&Aim::Named(FIRST_HINGE.to_owned())).expect("the row clicked");
    let selected = driver
        .harness()
        .read(|read| {
            read.selection().items().iter().any(|picked| matches!(picked.item, ItemRef::Record(AnyId::Joint(_))))
        })
        .unwrap_or(false);
    if !selected || driver.tool_in_hand().is_some() {
        faults.push(format!(
            "a hinge clicked with nothing in hand: selected {selected}, in hand {:?}",
            driver.tool_in_hand()
        ));
    }
    let at = driver.aim(&Aim::Named(FIRST_HINGE.to_owned())).expect("the row");
    driver.double_click(at).expect("the row double-clicked");
    let joint = driver.tool("assembly", code!("joint")).expect("the joint tool");
    if driver.tool_in_hand().as_ref() != Some(&joint) {
        faults.push(format!("a hinge double-clicked in the list reopened {:?}, not the joint", driver.tool_in_hand()));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PART SELECTED IS LIT WHOLE: of two blocks in an assembly, the second selected by its row, its front face, away
/// from the pointer, is painted otherwise than with nothing selected, as the released view lit every body of a
/// component selected. Reported behaviour: a part selected was not lit whole.
#[test]
fn a_part_selected_is_lit_whole() {
    let mut driver = start("part-lit-whole");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let AnyId::Component(part) = driver.last_component().expect("a part of the assembly") else {
        panic!("the last component is a component")
    };
    let away = driver.on_screen(Point3 { x: 30.0, y: 15.0, z: 40.0 }).expect("a place above the first block");
    let front = driver.on_screen(Point3 { x: 85.0, y: 0.0, z: 5.0 }).expect("the front of the second block");
    let before = crate::sketch::resting_at(&mut driver, away);
    driver.select_row(AnyId::Component(part)).expect("the part's row is selected");
    let after = crate::sketch::resting_at(&mut driver, away);
    let changed = crate::sketch::changed_near(&crate::sketch::Shots { before: &before, after: &after }, front, 6.0);
    driver.quit();
    assert!(changed > 0, "the front of the part selected is painted as with nothing selected");
}

/// A pair measured between the two blocks: its words, the two elements clicked, and the line the readout holds.
struct MeasuredPair {
    what: &'static str,
    clicks: [Aim; 2],
    says: Phrase,
}

/// THE MEASURE STANDS ON THE BAR OF THE ASSEMBLY AND MEASURES BETWEEN PARTS where they stand: two blocks in the
/// assembly, the second 60 along X; "Measure" on the bar of the assembly (on it, not only in the search), then two
/// elements of the two blocks clicked - the front top corner of the first at its right end (40, 0, 10) and of the
/// second at its left end (60, 0, 10) read the run 20 along X; the top right edge of the first and the top left edge
/// of the second, parallel, read the distance 20 between them, which the place of each part makes. Reported
/// behaviour: the assembly had no measure.
#[test]
fn the_measure_stands_on_the_bar_of_the_assembly_and_measures_between_parts() {
    let pairs = [
        MeasuredPair {
            what: "two corners",
            clicks: [
                Aim::Vertex(Point3 { x: 40.0, y: 0.0, z: 10.0 }),
                Aim::Vertex(Point3 { x: 60.0, y: 0.0, z: 10.0 }),
            ],
            says: Phrase::new(key!("m3-delta"))
                .with("dx", Arg::length_digits(20.0))
                .with("dy", Arg::length_digits(0.0))
                .with("dz", Arg::length_digits(0.0)),
        },
        MeasuredPair {
            what: "two parallel edges",
            clicks: [Aim::Edge(Point3 { x: 40.0, y: 15.0, z: 10.0 }), Aim::Edge(Point3 { x: 60.0, y: 15.0, z: 10.0 })],
            says: Phrase::new(key!("m3-distance")).with("v", Arg::length(20.0)),
        },
    ];
    let mut faults = Vec::new();
    for pair in pairs {
        let mut driver = start("assembly-measure");
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        let _root = driver.finish_open();
        let name = driver.say(key!("tool-measure"));
        let on_bar = crate::bar_holds(&mut driver, std::slice::from_ref(&name)).missing.is_empty();
        let tool = driver.tool("part", code!("measure")).expect("the measure");
        let command = driver
            .harness()
            .commands()
            .into_iter()
            .find(|found| matches!(&found.runs, qymcad_tool::Runs::Tool(run) if run.tool == tool))
            .map(|found| found.command);
        let pressed = on_bar
            && command.is_some_and(|command| driver.run_command(&command).and_then(|()| driver.settle()).is_ok());
        for aim in &pair.clicks {
            if pressed {
                driver.click_aim(aim).expect("an element of a block");
                driver.settle().expect("settled");
            }
        }
        let said: Vec<String> = driver
            .harness()
            .held(|tool| tool.derived.says.iter().map(|notice| driver.harness().say(&notice.phrase)).collect())
            .unwrap_or_default();
        let wanted = driver.harness().say(&pair.says);
        driver.quit();
        if !on_bar || !pressed || !said.contains(&wanted) {
            faults
                .push(format!("{}: on the bar {on_bar}, pressed {pressed}, says {said:?}, not {wanted:?}", pair.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
