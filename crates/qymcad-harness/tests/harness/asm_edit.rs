//! A JOINT AND A CONNECTOR REOPENED from their rows and changed by hand, read against the released program: the kind,
//! the roles and the flip of the main axis of a joint each reach the document at Enter; every step
//! of the Assembly says what it made in the released words, a connector made stands selected, and a connector
//! reopened offers the released handles of a connector; the pattern of components opens at the released counts and
//! refuses one instance, the mirror of a part waits for its part and is put down by its command again.

use qymcad_doc::{AnyId, ItemRef, JointKind, JointRec};
use qymcad_harness::Fixture;
use qymcad_harness::{Against, Driver};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_tool::{Aim, ChoiceKey, Code, ModeIs, ModeKey, code};

use crate::asm_rules::{grounded_words, joint, row_in_panel, the_joint};
use crate::assembly::{FIRST_TOP, SECOND_TOP};
use crate::start;

/// A change of a reopened joint a person makes on its bar.
#[derive(Clone, Copy, Debug)]
enum Change {
    /// The kind set to a revolute.
    Kind,
    /// The roles swapped.
    Swap,
    /// The main axis flipped.
    Flip,
}

/// What is wrong with the joint after `change` (the joint before it wanted, after it got), `None` when the change
/// reached it as the released edit did.
fn judged(change: Change, joint: Against<&JointRec>) -> Option<String> {
    let Against { want: before, got: after } = joint;
    match change {
        Change::Kind => (after.kind != JointKind::Revolute).then(|| format!("kind {:?}", after.kind)),
        Change::Swap => ((after.first, after.second) != (before.second, before.first))
            .then(|| format!("ends {:?} -> {:?}", (before.first, before.second), (after.first, after.second))),
        Change::Flip => (after.side == before.side).then(|| format!("side kept {:?}", after.side)),
    }
}

/// A REOPENED JOINT TAKES ITS KIND, ROLES AND FLIP AT ONE ENTER: the joint made on the tops of the two blocks held as
/// they stand, reopened by a double click on its row, one change made on its bar, Enter. The released edit wrote each
/// at once as a step of its own (`set_joint_kind`, `swap_joint_roles`, `flip_joint_side`); here the change is one step
/// at Enter, so it is read after it.
#[test]
fn a_reopened_joint_takes_its_kind_roles_and_flip_at_one_enter() {
    let mut faults = Vec::new();
    for change in [Change::Kind, Change::Swap, Change::Flip] {
        let mut driver = start(&format!("asm-joint-edit-{change:?}"));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
        let before = the_joint(&driver).expect("a joint made");
        let row = row_in_panel(&driver, AnyId::Joint(before.id)).expect("the joint has its row");
        driver.double_click(row).expect("the row reopens the joint");
        driver.settle().expect("settled");
        driver.calm_frames();
        let done = match change {
            Change::Kind => {
                driver.set_mode(&ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("revolute")) })
            }
            Change::Swap => driver.press(key!("jt-swap-roles")),
            Change::Flip => driver.press(key!("jt-flip-axis")),
        };
        if let Err(error) = done {
            faults.push(format!("{change:?}: not made on the bar: {error}"));
            driver.quit();
            continue;
        }
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let after = the_joint(&driver).expect("the joint kept");
        if let Some(fault) = judged(change, Against { want: &before, got: &after }) {
            let told: Vec<String> = driver.harness().told().into_iter().rev().take(2).map(|t| t.words).collect();
            faults.push(format!("{change:?}: {fault}; told {told:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a joint reopened: {faults:#?}");
}

/// How a tool of the table is taken.
#[derive(Clone, Copy, Debug)]
enum Taken {
    /// By its command.
    Command,
    /// By the button of the panel of joints showing these words.
    Panel(Key),
}

/// A step of a tool of the Assembly and the released words it says once applied.
struct MadeCase {
    /// The tool, by its code.
    tool: Code,
    /// How it is taken.
    taken: Taken,
    /// The fixture it works on.
    fixture: Fixture,
    /// Its clicks.
    picks: Vec<Aim>,
    /// The words said once it is applied.
    said: Phrase,
}

/// The steps of the table: each tool on its fixture, its clicks and the released words it says once applied.
fn made_cases() -> Vec<MadeCase> {
    let face = |at: Point3| Aim::Face(at);
    vec![
        MadeCase {
            tool: code!("joint"),
            taken: Taken::Command,
            fixture: Fixture::TwoBlocksInAssembly,
            picks: vec![face(FIRST_TOP), face(SECOND_TOP)],
            said: Phrase::new(key!("j-created")),
        },
        MadeCase {
            tool: code!("connector"),
            taken: Taken::Panel(key!("j-conn-new")),
            fixture: Fixture::TwoBlocksInAssembly,
            picks: vec![face(FIRST_TOP)],
            said: Phrase::new(key!("j-conn-made-ok")),
        },
        MadeCase {
            tool: code!("group"),
            taken: Taken::Command,
            fixture: Fixture::TwoBlocksInAssembly,
            picks: vec![face(FIRST_TOP), face(SECOND_TOP)],
            said: Phrase::new(key!("j-group-made-n")).with("n", Arg::Count(2)),
        },
        MadeCase {
            tool: code!("width"),
            taken: Taken::Command,
            fixture: Fixture::TwoWallsAndATab,
            picks: vec![
                face(Point3 { x: 10.0, y: 15.0, z: 20.0 }),
                face(Point3 { x: 60.0, y: 15.0, z: 20.0 }),
                face(Point3 { x: 30.0, y: 15.0, z: 10.0 }),
            ],
            said: Phrase::new(key!("j-width-made-ok")),
        },
        MadeCase {
            tool: code!("tangent"),
            taken: Taken::Command,
            fixture: Fixture::BlockAndShaftInAssembly,
            picks: vec![face(Point3 { x: 20.0, y: 0.0, z: 5.0 }), face(Point3 { x: 70.0, y: 10.0, z: 5.0 })],
            said: Phrase::new(key!("j-tangent-made-ok")),
        },
        MadeCase {
            tool: code!("relation"),
            taken: Taken::Command,
            fixture: Fixture::TwoHingesInAssembly,
            picks: vec![Aim::Named("Revolute 1".to_owned()), Aim::Named("Revolute 2".to_owned())],
            said: Phrase::new(key!("j-relation-made-ok")),
        },
        MadeCase {
            tool: code!("ground"),
            taken: Taken::Command,
            fixture: Fixture::BlockInAssembly,
            picks: vec![face(FIRST_TOP)],
            said: Phrase::new(key!("jt-grounded")),
        },
    ]
}

/// EVERY STEP OF THE ASSEMBLY SAYS WHAT IT MADE ONCE APPLIED, in the released words: a joint "j-created"
/// (`joint_pick_anchor_click`), a connector made by the panel's button "j-conn-made-ok", a group of two
/// "j-group-made-n" (`group_pick_confirm`), a width "j-width-made-ok", a tangent "j-tangent-made-ok", a relation
/// "j-relation-made-ok" (`relation_pick_confirm`), a part grounded
/// "jt-grounded" with its name (`joint_pick_ground_click`); the connector made stands selected and the tool put down,
/// as the released `sel_conn`. The released click made a connector at once; here the click and Enter, one step.
#[test]
fn every_step_of_the_assembly_says_what_it_made_once_applied() {
    let cases = made_cases();
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start(&format!("asm-made-{}", case.tool));
        case.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("assembly", case.tool.clone()).expect("the tool");
        let taken = match case.taken {
            Taken::Command => driver.take(&tool),
            Taken::Panel(words) => driver.take_by_panel(&tool, &qymcad_phrase::MessageKey::Builtin(words)),
        };
        if let Err(error) = taken {
            faults.push(format!("{}: not taken: {error}", case.tool));
            driver.quit();
            continue;
        }
        for pick in &case.picks {
            driver.click_aim(pick).expect("a pick");
            driver.settle().expect("settled");
            driver.calm_frames();
        }
        let said = if case.tool.as_str() == "ground" {
            grounded_words(&driver, key!("jt-grounded"))
        } else {
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            case.said.clone()
        };
        let words = driver.harness().say(&said);
        let told: Vec<String> =
            driver.harness().told().into_iter().filter(|t| t.tone == Tone::Info).map(|t| t.words).collect();
        if !told.contains(&words) {
            faults.push(format!("{}: {words:?} not said; said {told:?}", case.tool));
        }
        if case.tool.as_str() == "connector" {
            let made: Vec<ItemRef> = driver
                .harness()
                .read(|read| read.doc().connectors().iter().map(|c| ItemRef::Record(AnyId::Connector(c.id))).collect())
                .unwrap_or_default();
            let selected: Vec<ItemRef> = driver
                .harness()
                .read(|read| read.selection().items().iter().map(|picked| picked.item).collect())
                .unwrap_or_default();
            if made.len() != 1 || selected != made || driver.tool_in_hand().is_some() {
                faults.push(format!(
                    "connector: made {made:?}, selected {selected:?}, in hand {:?}",
                    driver.tool_in_hand()
                ));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "the words of a step made: {faults:#?}");
}

/// The words a reopened connector must show, each by its key, and which of them are missing on screen.
fn missing_words(driver: &Driver, keys: &[Key]) -> Vec<String> {
    let labels: Vec<String> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .flat_map(|node| [node.label.clone(), node.value.clone()])
        .flatten()
        .collect();
    keys.iter()
        .map(|key| driver.say(*key))
        .filter(|words| !labels.iter().any(|label| label.contains(words.as_str())))
        .collect()
}

/// A CONNECTOR REOPENED OFFERS THE RELEASED HANDLES: where on its anchor it stands (middle, start, end: an anchor with
/// a length along its axis), the quarter turn ("90°"), the turn, the shift along X, Y, Z on one row, as the released
/// handles of one connector (`one_connector_controls`), laid as an end of a joint lays them; the switch back to the
/// derived axis only once an axis is picked, as the released "Auto" was shown only for a connector with an axis picked.
#[test]
fn a_connector_reopened_offers_the_released_handles() {
    let mut driver = start("asm-connector-handles");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let tool = driver.tool("assembly", code!("connector")).expect("the connector");
    driver.take_by_panel(&tool, &qymcad_phrase::MessageKey::Builtin(key!("j-conn-new"))).expect("taken by the panel");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the anchor");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let id = driver.harness().read(|read| read.doc().connectors().iter().next().map(|c| c.id)).flatten().expect("made");
    let row = row_in_panel(&driver, AnyId::Connector(id)).expect("the connector has its row");
    driver.double_click(row).expect("the row reopens the connector");
    driver.settle().expect("settled");
    let handles = [
        key!("conn-middle"),
        key!("conn-start"),
        key!("conn-end"),
        key!("j-roll-90"),
        key!("box-turn"),
        key!("box-offset"),
    ];
    // where on its anchor it stands is a list of choices, one of them shown: every choice is offered by the list
    let mut missing = missing_words(&driver, &handles);
    let auto_absent = !missing_words(&driver, &[key!("j-axis-auto")]).is_empty();
    let hand = driver.tool_in_hand().map(|tool| tool.tool.as_str().to_owned());
    let listed = driver.listed_choices().expect("the lists read");
    missing.retain(|words| !listed.contains(words));
    driver.quit();
    assert_eq!(hand.as_deref(), Some("connector"), "the row reopens the connector");
    assert!(missing.is_empty(), "the reopened connector lacks {missing:?}");
    assert!(auto_absent, "the derived axis is offered before any axis is picked");
}

/// A PATTERN OF COMPONENTS OPENS AT THE RELEASED COUNTS AND REFUSES ONE INSTANCE: taken with the block picked, a row
/// opens at 3 and a turn at 6 (`begin_comp_array`); a count of 1 typed, Enter is refused (`comp_array_gate`), the tool
/// kept and nothing made, in the released words "A pattern of one instance is the part itself: set two copies or more"
/// (`msg-comp-array-one`), said by the document's check of a pattern before Apply. Red before: the check said words of
/// its own.
#[test]
fn a_pattern_of_components_opens_at_the_released_counts_and_refuses_one_instance() {
    let mut driver = start("asm-pattern-one");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block picked");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    let components = |driver: &Driver| driver.harness().read(|read| read.doc().components().store().iter().count());
    let before = components(&driver);
    driver.take(&tool).expect("taken with the block picked");
    let row = driver.field_text("count");
    let count = qymcad_tool::FieldKey::new("count").expect("a field key");
    driver.type_field(&count, "1").expect("the count typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let one = driver.say(key!("msg-comp-array-one"));
    let refused = driver.harness().told().into_iter().any(|t| t.tone == Tone::Refusal && t.words == one);
    let kept = driver.tool_in_hand().as_ref() == Some(&tool);
    driver.put_down().expect("put down");
    let parts = components(&driver);
    let circular = crate::command_coded(&driver, &crate::CIRCULAR_PATTERN);
    driver.run_command(&circular).expect("the circular pattern pressed");
    driver.settle().expect("settled");
    let turn = driver.field_text("round-count");
    let said: Vec<String> = driver.harness().told().into_iter().rev().take(2).map(|t| t.words).collect();
    driver.quit();
    assert_eq!((row.as_deref(), turn.as_deref()), (Some("3"), Some("6")), "the counts a pattern opens at");
    assert!(refused && kept, "a pattern of one: refused {refused}, kept {kept}, said {said:?}");
    assert_eq!(parts, before, "no copy made");
}

/// The command that takes the tool `tool` of the Assembly.
fn command_of(driver: &Driver, tool: &qymcad_tool::ToolId) -> qymcad_tool::CommandId {
    driver
        .harness()
        .commands()
        .into_iter()
        .find(|found| matches!(&found.runs, qymcad_tool::Runs::Tool(run) if run.tool == *tool))
        .expect("the tool's command")
        .command
}

/// THE MIRROR OF A PART TAKEN WITH NOTHING PICKED WAITS FOR A PART, THEN ITS PLANE, AND ITS COMMAND PRESSED AGAIN PUTS
/// IT DOWN, as the released door of the mirror (`mirror_part_door`): pressed again it put the tool down; with no part
/// it waited for a click on a part, then for the plane.
#[test]
fn the_mirror_of_a_part_waits_for_a_part_then_its_plane_and_is_put_down_by_its_command_again() {
    let mut driver = start("asm-mirror-door");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let tool = driver.tool("assembly", code!("mirror-part")).expect("the mirror of a part");
    let command = command_of(&driver, &tool);
    driver.run_command(&command).expect("pressed");
    driver.settle().expect("settled");
    let waits_part = driver.harness().held(|held| held.state.values(&qymcad_tool::SlotKey::of(code!("part"))).len());
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the block clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
    let part_taken = driver.harness().held(|held| held.state.values(&qymcad_tool::SlotKey::of(code!("part"))).len());
    let in_hand = driver.tool_in_hand();
    driver.run_command(&command).expect("pressed again");
    driver.settle().expect("settled");
    let after_again = driver.tool_in_hand();
    driver.quit();
    assert_eq!((waits_part, part_taken), (Some(0), Some(1)), "the part waited for, then taken");
    assert_eq!((in_hand, after_again), (Some(tool), None), "in hand for the plane, put down by the command again");
}

/// THE WIDTH REFUSES FEWER THAN THREE PICKS IN THE RELEASED WORDS AND A FOURTH FACE STARTS ITS SET AGAIN: one wall
/// picked, Enter says "Width needs two walls and the part between them: pick what is missing." (`width_pick_confirm`,
/// "j-width-need-three"), the tool kept; the two walls and the tab picked, a fourth face clicked is the first wall of a
/// set begun again (`width_pick_click`: the three picks cleared).
#[test]
fn the_width_refuses_fewer_than_three_picks_and_a_fourth_face_starts_it_again() {
    let mut driver = start("asm-width-set");
    Fixture::TwoWallsAndATab.build(&mut driver).expect("the walls and the tab");
    let tool = driver.tool("assembly", code!("width")).expect("the width");
    driver.take(&tool).expect("taken");
    let click = |driver: &mut Driver, at: Point3| {
        driver.click_aim(&Aim::Face(at)).expect("a face");
        driver.settle().expect("settled");
        driver.calm_frames();
    };
    click(&mut driver, Point3 { x: 10.0, y: 15.0, z: 20.0 });
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let words = driver.say(key!("j-width-need-three"));
    let refused = driver.harness().told().into_iter().any(|t| t.tone == Tone::Refusal && t.words == words);
    let kept = driver.tool_in_hand().as_ref() == Some(&tool);
    click(&mut driver, Point3 { x: 60.0, y: 15.0, z: 20.0 });
    click(&mut driver, Point3 { x: 30.0, y: 15.0, z: 10.0 });
    let three = (driver.held_count("walls"), driver.held_count("tab"));
    click(&mut driver, Point3 { x: 30.0, y: 0.0, z: 5.0 });
    let again = (driver.held_count("walls"), driver.held_count("tab"));
    let said: Vec<String> = driver.harness().told().into_iter().rev().take(2).map(|t| t.words).collect();
    driver.quit();
    assert!(refused && kept, "one wall and Enter: refused {refused}, kept {kept}, said {said:?}");
    assert_eq!((three, again), ((2, 1), (1, 0)), "the three picks, then the fourth face begins the set; said {said:?}");
}

/// THE KEY J TAKES THE JOINT AS A RIGID ONE, as the released hot key of the Assembly (`assembly_hotkey`:
/// "assembly.rigid-joint", the kind rigid, the pick of faces on).
#[test]
fn the_key_j_takes_the_joint_as_a_rigid_one() {
    let mut driver = start("asm-key-j");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let joint = driver.tool("assembly", code!("joint")).expect("the joint");
    driver.key(egui::Key::J).expect("J");
    driver.settle().expect("settled");
    let hand = driver.tool_in_hand();
    let kind = ModeKey::of(code!("kind"));
    let chosen = driver.harness().held(|tool| {
        let group = tool.spec.modes.iter().find(|group| group.key == kind)?;
        Some(tool.chosen(group).clone())
    });
    driver.quit();
    assert_eq!(hand, Some(joint), "J takes the joint");
    assert_eq!(chosen.flatten(), Some(ChoiceKey::of(code!("rigid"))), "the kind J takes the joint with");
}

/// THE JOINT SAYS WHAT TO CLICK AS IT IS TAKEN, once on the status line, as the released take did: by its button the
/// kind and a place on each part ("Rigid: click a place on the part on part A, then on part B", `start_joint_pick`),
/// by the key J the rigid joint's hint ("Rigid joint: click a face of part A, then a face of part B",
/// `assembly_hotkey`); anchor A picked, "Anchor A is picked - now part B (Esc cancels)" (`joint_pick_anchor_click`).
#[test]
fn the_joint_says_what_to_click_as_it_is_taken() {
    let mut driver = start("asm-joint-taken-words");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let tool = driver.tool("assembly", code!("joint")).expect("the joint");
    let info = |driver: &Driver| -> Vec<String> {
        driver.harness().told().into_iter().filter(|t| t.tone == Tone::Info).map(|t| t.words).collect()
    };
    driver.take(&tool).expect("taken by its button");
    driver.settle().expect("settled");
    let by_button = info(&driver);
    driver.put_down().expect("put down");
    driver.key(egui::Key::J).expect("J");
    driver.settle().expect("settled");
    let by_key = info(&driver);
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("anchor A");
    driver.settle().expect("settled");
    let a_picked = info(&driver);
    let a_words = driver.say(key!("j-anchor-a-picked"));
    let place = Phrase::new(key!("jt-pick-a-then-b"))
        .with("kind", Arg::Phrase(Box::new(Phrase::new(key!("joint-kind-rigid")))))
        .with("what", Arg::Phrase(Box::new(Phrase::new(key!("j-place-lower")))));
    let place = driver.harness().say(&place);
    let rigid = driver.say(key!("g-rigid-joint-hint"));
    driver.quit();
    assert_eq!(by_button.last(), Some(&place), "the button's take says; said {by_button:?}");
    assert_eq!(by_key.last(), Some(&rigid), "the key J's take says; said {by_key:?}");
    assert_eq!(a_picked.last(), Some(&a_words), "anchor A picked says; said {a_picked:?}");
}

/// THE PATTERN OF COMPONENTS TAKEN WITH NOTHING PICKED WAITS FOR A PART in the released words "Pick a part first (click
/// the body or the tree)" (`start_comp_array`, "msg-pick-part-first").
#[test]
fn the_pattern_of_components_waits_for_a_part_in_the_released_words() {
    let mut driver = start("asm-pattern-waits");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    driver.take(&tool).expect("taken with nothing picked");
    driver.settle().expect("settled");
    let waits = driver
        .harness()
        .held(|held| match held.gate() {
            qymcad_tool::Gate::Waiting(notice) => Some(notice.phrase),
            qymcad_tool::Gate::Open
            | qymcad_tool::Gate::Checking
            | qymcad_tool::Gate::Refused(_)
            | qymcad_tool::Gate::Applying => None,
        })
        .flatten()
        .map(|phrase| driver.harness().say(&phrase));
    let words = driver.say(key!("msg-pick-part-first"));
    driver.quit();
    assert_eq!(waits, Some(words), "what the pattern waits for");
}

/// A tool of the Assembly taken and the released words its take says.
struct TakeCase {
    /// The tool, by its code.
    tool: Code,
    /// How it is taken.
    taken: Taken,
    /// The words its take says.
    said: Key,
}

/// EVERY TOOL OF PICKS OF THE ASSEMBLY SAYS WHAT TO CLICK AS IT IS TAKEN, once on the status line, as the released take
/// did: the connector "j-conn-pick" (`start_conn_pick_armed`), the group "j-group-pick", the width "j-width-pick", the
/// tangent "j-tangent-pick", and the tangent holding its first face "j-tangent-second" (`tangent_pick_click`).
#[test]
fn every_tool_of_picks_says_what_to_click_as_it_is_taken() {
    let cases = [
        TakeCase { tool: code!("connector"), taken: Taken::Panel(key!("j-conn-new")), said: key!("j-conn-pick") },
        TakeCase { tool: code!("group"), taken: Taken::Command, said: key!("j-group-pick") },
        TakeCase { tool: code!("width"), taken: Taken::Command, said: key!("j-width-pick") },
        TakeCase { tool: code!("tangent"), taken: Taken::Command, said: key!("j-tangent-pick") },
    ];
    let mut driver = start("asm-take-words");
    Fixture::BlockAndShaftInAssembly.build(&mut driver).expect("the block and the shaft");
    driver.clear_selection().expect("nothing selected");
    let info = |driver: &Driver| -> Option<String> {
        driver.harness().told().into_iter().filter(|t| t.tone == Tone::Info).map(|t| t.words).next_back()
    };
    let mut faults = Vec::new();
    for case in &cases {
        let tool = driver.tool("assembly", case.tool.clone()).expect("the tool");
        let taken = match case.taken {
            Taken::Command => driver.take(&tool),
            Taken::Panel(words) => driver.take_by_panel(&tool, &qymcad_phrase::MessageKey::Builtin(words)),
        };
        if let Err(error) = taken {
            faults.push(format!("{}: not taken: {error}", case.tool));
            continue;
        }
        driver.settle().expect("settled");
        let words = driver.say(case.said);
        if info(&driver).as_ref() != Some(&words) {
            faults.push(format!("{}: {words:?} not said last; said {:?}", case.tool, info(&driver)));
        }
        driver.put_down().expect("put down");
    }
    let tangent = driver.tool("assembly", code!("tangent")).expect("the tangent");
    driver.take(&tangent).expect("the tangent taken");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })).expect("the front of the block");
    driver.settle().expect("settled");
    let second = driver.say(key!("j-tangent-second"));
    if info(&driver).as_ref() != Some(&second) {
        faults.push(format!("tangent: {second:?} not said after the first face; said {:?}", info(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "the words of a take: {faults:#?}");
}

/// THE GROUND TAKEN WITH NOTHING PICKED ASKS IN THE RELEASED WORDS on its plate: "Click a part to fix or release the
/// anchor (clicking again undoes it)" (`j-ground-click`, the released bar's ask). Red before: the ask of the
/// tool bar's search, `tb-ground-pick`.
#[test]
fn the_ground_taken_with_nothing_picked_asks_in_the_released_words() {
    let mut driver = start("asm-ground-ask");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    driver.clear_selection().expect("nothing selected");
    let ground = driver.tool("assembly", code!("ground")).expect("the ground");
    driver.take(&ground).expect("the ground taken");
    driver.settle().expect("settled");
    let asked = driver.say(key!("j-ground-click"));
    let shown = driver.widget(&asked).is_some();
    driver.quit();
    assert!(shown, "the ground does not ask {asked:?}");
}

/// A switch of a bar and the words it says under the pointer.
struct SwitchHint {
    switch: Key,
    hint: Key,
}

/// THE JOINT'S SWITCHES "BY ORIGINS" AND "KEEP AS IT STANDS" SAY THE RELEASED WORDS UNDER THE POINTER (`j-origin-hint`,
/// `jt-as-built-hint`): the pointer rested over each switch of the bar past the toolkit's delay shows its words. Red
/// before: they said nothing.
#[test]
fn the_joints_switches_say_the_released_words_under_the_pointer() {
    let mut driver = start("asm-joint-hints");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    driver.clear_selection().expect("nothing selected");
    let joint = driver.tool("assembly", code!("joint")).expect("the joint");
    driver.take(&joint).expect("the joint taken");
    driver.settle().expect("settled");
    let mut unsaid = Vec::new();
    let switches = [
        SwitchHint { switch: key!("j-origin"), hint: key!("j-origin-hint") },
        SwitchHint { switch: key!("j-as-built"), hint: key!("jt-as-built-hint") },
    ];
    for SwitchHint { switch, hint } in switches {
        let words = driver.say(switch);
        let Some(at) = driver.widget(&words).and_then(|node| node.bounds) else {
            unsaid.push(format!("no switch {words:?} on the bar"));
            continue;
        };
        driver.rest_over(at.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        let hint = driver.say(hint);
        if driver.widget(&hint).is_none() {
            unsaid.push(format!("{words:?} does not say {hint:?}"));
        }
    }
    driver.quit();
    assert!(unsaid.is_empty(), "{unsaid:#?}");
}

/// A tool of the assembly, how it is taken and the words it says when it is put down.
struct PutDownWords {
    tool: Code,
    taken: Taken,
    said: Key,
}

/// EVERY TOOL OF THE ASSEMBLY PUT DOWN SAYS SO, in the words the released `cancel` of each said: the joint, the
/// connector, the group, the width, the tangent, the relation, the grounding and the pattern of components taken on two
/// blocks and put down by Esc, pressed until nothing is in hand - each says its own words once. Red before: the
/// assembly said nothing.
#[test]
fn every_tool_of_the_assembly_put_down_says_so() {
    let row = |tool: Code, taken: Taken, said: Key| PutDownWords { tool, taken, said };
    let rows = [
        row(code!("joint"), Taken::Command, key!("j-cancelled")),
        row(code!("connector"), Taken::Panel(key!("j-conn-new")), key!("j-conn-off")),
        row(code!("group"), Taken::Command, key!("j-group-off")),
        row(code!("width"), Taken::Command, key!("j-width-off")),
        row(code!("tangent"), Taken::Command, key!("j-tangent-off")),
        row(code!("relation"), Taken::Command, key!("j-relation-off")),
        row(code!("ground"), Taken::Command, key!("j-ground-off")),
        row(code!("comp-pattern"), Taken::Command, key!("msg-comp-array-cancelled")),
    ];
    let mut faults = Vec::new();
    for case in rows {
        let mut driver = start(&format!("asm-put-down-{}", case.tool));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        let tool = driver.tool("assembly", case.tool.clone()).expect("the tool");
        let taken = match case.taken {
            Taken::Command => driver.take(&tool),
            Taken::Panel(words) => driver.take_by_panel(&tool, &qymcad_phrase::MessageKey::Builtin(words)),
        };
        let before = driver.harness().told_count();
        let mut presses = 0;
        while driver.tool_in_hand().is_some() && presses < 4 {
            driver.escape().expect("Esc");
            presses += 1;
        }
        let told: Vec<String> = driver.harness().words_since(before);
        let wanted = driver.say(case.said);
        driver.quit();
        if taken.is_err() || told.iter().filter(|words| **words == wanted).count() != 1 {
            faults.push(format!("{}: taken {taken:?}, said {told:?}, wanted {wanted:?} once", case.tool));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A JOINT REOPENED AND PUT DOWN SAYS ITS EDITING IS OVER, as the released `joint_edit_leave` said at every door
/// ("Editing the joint is finished"), not that it was cancelled: a rigid joint of the two blocks, its row
/// double-clicked, Esc pressed until nothing is in hand - the words of the editing finished, once. Red before: it said
/// "Cancelled", as a joint not made yet.
#[test]
fn a_joint_reopened_and_put_down_says_its_editing_is_over() {
    let mut driver = start("asm-joint-edit-left");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made = the_joint(&driver).expect("a joint made");
    let row = row_in_panel(&driver, AnyId::Joint(made.id)).expect("the joint has its row");
    driver.double_click(row).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let before = driver.harness().told_count();
    let mut presses = 0;
    while driver.tool_in_hand().is_some() && presses < 4 {
        driver.escape().expect("Esc");
        presses += 1;
    }
    let told: Vec<String> = driver.harness().words_since(before);
    let wanted = driver.say(key!("g-joint-edit-done"));
    driver.quit();
    assert_eq!(told.iter().filter(|words| **words == wanted).count(), 1, "said {told:?}, wanted {wanted:?} once");
}

/// THE NAME OF THE RATIO OF A NEW RELATION IS GIVEN WITH IT, as the released relation named its ratio as its driver:
/// the relation taken on the two hinges, both joints picked, 2 typed in the ratio and "k" in its name row, Enter - the
/// document names one value "k" and the relation is made, one step. Coverage of an equal outcome.
#[test]
fn the_name_of_the_ratio_of_a_new_relation_is_given_with_it() {
    let mut driver = start("asm-relation-named");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.take(&tool).expect("taken");
    for joint in ["Revolute 1", "Revolute 2"] {
        driver.click_aim(&Aim::Named(joint.to_owned())).expect("a joint picked");
    }
    let ratio = qymcad_tool::FieldKey::of(code!("ratio"));
    driver.type_field(&ratio, "2").expect("the ratio typed");
    let name_row = driver.name_field(&ratio, "k");
    let before = crate::undo_steps(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let steps = crate::undo_steps(&driver);
    let names = crate::value_names(&driver);
    // the name stands on the ratio of the relation made, not on another value
    let on_the_ratio = driver.harness().read(|read| {
        let doc = read.doc();
        let given = doc.names().all().find(|given| given.name.as_str() == "k")?;
        Some(matches!(given.key, qymcad_doc::ValueKey::Relation(_)))
    });
    driver.quit();
    assert!(name_row.is_ok(), "no name row under the ratio: {name_row:?}");
    assert_eq!(names, ["k"], "the names after the relation made, steps {before} -> {steps}");
    assert_eq!(on_the_ratio.flatten(), Some(true), "the name k on another value than the ratio");
    assert_eq!(steps, before + 1, "the relation made in one step");
}

/// A JOINT REOPENED ENDS ITS EDITING BY ESC, as the released step back of the editing did with no pick armed (`back`:
/// nothing left): a rigid joint of the two blocks reopened and Esc - nothing is in hand, and the record keeps its two
/// anchors. Red before: Esc let go of the second anchor the tool was reopened with and kept the tool in hand.
#[test]
fn a_joint_reopened_ends_its_editing_by_esc() {
    let mut driver = start("asm-joint-esc-ends");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made = the_joint(&driver).expect("a joint made");
    let row = row_in_panel(&driver, AnyId::Joint(made.id)).expect("the joint has its row");
    driver.double_click(row).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let reopened = driver.tool_in_hand().is_some();
    driver.escape().expect("Esc");
    driver.settle().expect("settled");
    let after = driver.tool_in_hand().is_some();
    let kept = the_joint(&driver);
    driver.quit();
    assert!(reopened, "the double click reopened nothing");
    assert!(!after, "Esc with nothing picked did not end the editing");
    assert_eq!(kept.map(|joint| [joint.first, joint.second]), Some([made.first, made.second]), "the anchors");
}

/// THE KIND OF A JOINT REOPENED, CHOSEN AGAIN, IS SAID, as the released change of kind said "Joint kind -> ..."
/// (`change_joint_kind`, `g-joint-kind-set`): a rigid joint of the two blocks reopened by its row and made a revolute
/// one on the bar - the words name the revolute joint once. Red before: nothing was said.
#[test]
fn the_kind_of_a_joint_reopened_chosen_again_is_said() {
    let mut driver = start("asm-joint-kind-said");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made = the_joint(&driver).expect("a joint made");
    let row = row_in_panel(&driver, AnyId::Joint(made.id)).expect("the joint has its row");
    driver.double_click(row).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let said = driver.harness().told_count();
    let revolute = ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("revolute")) };
    driver.set_mode(&revolute).expect("the kind chosen");
    driver.settle().expect("settled");
    let kind = qymcad_doc::joint_kind_name(JointKind::Revolute);
    let words = driver.harness().say(&Phrase::new(key!("g-joint-kind-set")).with("kind", Arg::Phrase(Box::new(kind))));
    let told: Vec<String> = driver.harness().words_since(said);
    driver.quit();
    assert_eq!(told.iter().filter(|w| **w == words).count(), 1, "{words:?} not said once: {told:?}");
}

/// A JOINT DELETED WHILE IT IS REOPENED PUTS ITS EDITING DOWN WITHOUT A WORD, as the released editing was left when its
/// joint went (`edit = None`): a rigid joint of the two blocks reopened by its row, then deleted by the cross of the
/// same row - the joint is gone, no tool is in hand, and nothing is said but the step itself. Red before: the joint
/// tool stayed in hand over a joint that no longer stood.
#[test]
fn a_joint_deleted_while_it_is_reopened_puts_its_editing_down() {
    let mut driver = start("asm-joint-deleted-open");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made = the_joint(&driver).expect("a joint made");
    let row = row_in_panel(&driver, AnyId::Joint(made.id)).expect("the joint has its row");
    driver.double_click(row).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let reopened = driver.tool_in_hand().is_some();
    let cross = crate::asm_rules::cross_of(&driver, AnyId::Joint(made.id)).expect("the cross of its row");
    let said = driver.harness().told_count();
    driver.click(cross).expect("the cross");
    driver.settle().expect("settled");
    let gone = driver.harness().read(|read| read.doc().joint(made.id).is_none());
    let after = driver.tool_in_hand();
    let tones: Vec<Tone> = driver.harness().told_since(said).into_iter().map(|told| told.tone).collect();
    driver.quit();
    assert!(reopened, "the double click reopened nothing");
    assert_eq!(gone, Some(true), "the cross did not delete the joint");
    assert_eq!(after, None, "the joint tool stayed in hand over the joint deleted");
    assert_eq!(tones, [Tone::Done], "said other than the words of the step of the deletion");
}
