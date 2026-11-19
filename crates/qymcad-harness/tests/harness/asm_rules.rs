//! What holds an assembly together, worked by hand in real frames: a joint whose anchor is gone says so under the list
//! and comes back to life when its anchor is picked again; joints that cannot hold together say so and leave the part
//! where it stood; a group is made by a click on each part, refused in words for one part and deleted by its cross; a
//! connector made on its own stands in its list, the connectors a joint makes do not, and one a joint stands on is not
//! deleted while the joint holds it.

use qymcad_doc::{AnyId, ComponentRec, ConnectorLife, FeatureCode, Id};
use qymcad_harness::{Driver, Fixture, ToolUse};
use qymcad_math::{Placement, Point3};
use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};
use qymcad_tool::{Aim, ChoiceKey, Code, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, ToolId, code};

use crate::assembly::{FIRST_TOP, PANEL_LEFT, SECOND_TOP, in_panel, part_row, parts};
use crate::start;

/// The top of the third block of the fixtures, 120 along X.
pub(crate) const THIRD_TOP: Point3 = Point3 { x: 140.0, y: 15.0, z: 10.0 };

/// The lower edge of the bar of the tool in hand, points: under the menu and the bar of the path.
const BAR_BOTTOM: f32 = 70.0;

/// The workbench of the Assembly, as the fixtures name it.
const ASSEMBLY: &str = "assembly";

/// Every label of the right panel.
pub(crate) fn panel_words(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.bounds.is_some_and(|rect| rect.left() >= PANEL_LEFT))
        .flat_map(|node| [node.label.clone(), node.value.clone()])
        .flatten()
        .collect()
}

/// Whether a label of the right panel holds `words`.
pub(crate) fn panel_says(driver: &Driver, words: &str) -> bool {
    panel_words(driver).iter().any(|label| label.contains(words))
}

/// Where the row of `item` in the right panel says `words` on its own line, after its name: a label holding them at
/// the height of the row.
pub(crate) fn said_on_row(driver: &Driver, item: AnyId, words: &str) -> Option<egui::Rect> {
    let row_at = row_in_panel(driver, item)?;
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| [&node.label, &node.value].into_iter().flatten().any(|said| said.contains(words)))
        .filter_map(|node| node.bounds)
        .find(|rect| rect.left() >= PANEL_LEFT && (rect.center().y - row_at.y).abs() < 4.0)
}

/// The placement of a part as the last solve left it.
pub(crate) fn solved(driver: &Driver, part: Id<ComponentRec>) -> Option<Placement> {
    driver.harness().read(|read| read.derived().assembly().poses.get(&part).copied()).flatten()
}

/// How far apart two placements stand, mm.
pub(crate) fn apart(places: qymcad_harness::Against<Option<Placement>>) -> f64 {
    match (places.want, places.got) {
        (Some(first), Some(second)) => first.point(Point3::ORIGIN).distance(second.point(Point3::ORIGIN)),
        _ => f64::INFINITY,
    }
}

/// The words the panel says of the faults of the assembly's records: each fault said by its record's name.
fn fault_words(driver: &Driver) -> Vec<String> {
    let faults = driver.harness().read(|read| read.derived().assembly().faults.clone()).unwrap_or_default();
    faults
        .iter()
        .filter(|fault| matches!(fault.at, AnyId::Joint(_) | AnyId::Mate(_)))
        .filter_map(|fault| {
            let name = driver.row_words(fault.at).ok()?;
            let said = driver.harness().say(&fault.refusal.phrase());
            Some(
                driver.harness().say(
                    &Phrase::new(key!("jp-rule-said")).with("name", Arg::Text(name)).with("said", Arg::Text(said)),
                ),
            )
        })
        .collect()
}

/// The words the tool in hand last told, by their keys' words.
pub(crate) fn tool_told(driver: &Driver) -> Vec<String> {
    let told = driver.harness().held(|tool| tool.told.to_vec()).unwrap_or_default();
    told.iter().map(|notice| driver.harness().say(&notice.phrase)).collect()
}

/// The tool of the Assembly by its code.
pub(crate) fn tool(driver: &Driver, code: Code) -> ToolId {
    driver.tool(ASSEMBLY, code).expect("the Assembly offers the tool")
}

/// A joint of `kind` made by a click on each face, the switches `on` set.
pub(crate) fn joint(driver: &mut Driver, kind: Code, faces: [Point3; 2], on: &[Code]) {
    let using = ToolUse {
        modes: vec![ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(kind) }],
        switches: on.iter().map(|on| SwitchIs { key: SwitchKey::of(on.clone()), is: Lit::On }).collect(),
        ..ToolUse::of(tool(driver, code!("joint")), faces.iter().map(|face| Aim::Face(*face)).collect(), Vec::new())
    };
    driver.use_tool(&using).expect("the joint is made");
    driver.put_down().expect("the joint is put down");
}

/// The released words of a part of the fixture grounded, by its name in the tree.
pub(crate) fn grounded_words(driver: &Driver, key: Key) -> Phrase {
    let part =
        driver.harness().read(|read| read.doc().components().store().iter().find(|c| c.parent.is_some()).map(|c| c.id));
    let name = part.flatten().and_then(|id| driver.row_words(AnyId::Component(id)).ok()).unwrap_or_default();
    Phrase::new(key).with("name", Arg::Text(name))
}

/// A PART GROUNDED BY ITS ROW IS GROUNDED AND SAID AS THE GROUND TOOL DOES IT, one door for both: the second block's row
/// of the grounding clicked - the block stands grounded, the words "Part 2: grounded (click again to release it)" are
/// told as the click of the ground tool tells them, and its row turns from an open lock to a closed one, the first
/// block's staying open. Reported behaviour: the lock on the bar and the list in the properties worked differently:
/// the row said only "Done: Ground" and every row showed the same closed lock.
#[test]
fn a_part_grounded_by_its_row_is_grounded_and_said_as_the_ground_tool_does_it() {
    use egui_phosphor::regular::{LOCK, LOCK_OPEN};
    let mut driver = start("asm-ground-row");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let all = parts(&driver);
    let (first, second) = (all[0], all[1]);
    let mut faults = Vec::new();
    if said_on_row(&driver, AnyId::Component(second), LOCK_OPEN).is_none() {
        faults.push("the free second block has no open lock".to_owned());
    }
    let name = driver.row_words(AnyId::Component(second)).expect("the second block has its row in the tree");
    let words = Phrase::new(key!("jt-grounded")).with("name", Arg::Text(name));
    let row = part_row(&driver, second);
    let before = driver.harness().told_count();
    driver.click(in_panel(&driver, &row).expect("the second block has its grounding row")).expect("its row clicked");
    driver.settle().expect("settled");
    let grounded = driver
        .harness()
        .read(|read| read.doc().component(second).map(|c| c.grounding == qymcad_doc::Grounding::Grounded))
        .flatten();
    if grounded != Some(true) {
        faults.push(format!("the second block grounded: {grounded:?}"));
    }
    let said = driver.harness().say(&words);
    let told: Vec<String> = driver.harness().words_since(before);
    if !told.contains(&said) {
        faults.push(format!("{said:?} not told, told {told:?}"));
    }
    if said_on_row(&driver, AnyId::Component(second), LOCK).is_none() {
        faults.push("the grounded second block has no closed lock".to_owned());
    }
    if said_on_row(&driver, AnyId::Component(first), LOCK_OPEN).is_none() {
        faults.push("the free first block has no open lock".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The first joint of the assembly, as the document holds it.
pub(crate) fn the_joint(driver: &Driver) -> Option<qymcad_doc::JointRec> {
    driver.harness().read(|read| read.doc().joints().iter().next().cloned()).flatten()
}

/// The first joint of the assembly reopened by a double click on its row, settled.
pub(crate) fn reopen_joint(driver: &mut Driver) {
    let id = the_joint(driver).map(|joint| joint.id);
    let row = row_in_panel(driver, AnyId::Joint(id.expect("a joint made")));
    driver.double_click(row.expect("the joint has its row")).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
}

/// The centre of the row of a record in the panel's lists.
pub(crate) fn row_in_panel(driver: &Driver, item: AnyId) -> Option<egui::Pos2> {
    let words = driver.row_words(item).ok()?;
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref().is_some_and(|label| label.starts_with(&words)))
        .filter_map(|node| node.bounds)
        .find(|rect| rect.left() >= PANEL_LEFT)
        .map(|rect| rect.center())
}

/// The cross on the row of a record in the panel.
pub(crate) fn cross_of(driver: &Driver, item: AnyId) -> Option<egui::Pos2> {
    let row = row_in_panel(driver, item)?;
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref() == Some(egui_phosphor::regular::X))
        .filter_map(|node| node.bounds)
        .find(|rect| rect.left() >= PANEL_LEFT && (rect.center().y - row.y).abs() < rect.height())
        .map(|rect| rect.center())
}

/// The extrusion that builds the part `part`.
fn extrusion_of(driver: &Driver, part: Id<ComponentRec>) -> AnyId {
    driver
        .harness()
        .read(|read| {
            read.doc()
                .timeline()
                .in_order()
                .filter(|node| node.kind.code() == FeatureCode::Prism)
                .find(|node| node.part == part)
                .map(|node| AnyId::Node(node.id))
        })
        .flatten()
        .expect("the part is built by an extrusion")
}

/// A PART GROUNDED INSIDE A SUB-ASSEMBLY A JOINT MOVES IS SAID UNDER THE GROUNDING, as the released panel said it in
/// the hint colour with why under the pointer (`jp-grounded-inside-moving`; measured on a machine: a frame part grounded
/// in the X beam travelled 100 mm with it): two blocks gathered into a sub-assembly by a drop in the tree, the first
/// grounded inside it, the third grounded at the root, a rigid joint of the root from the third block to the first
/// moves the sub-assembly.
#[test]
fn a_part_grounded_inside_a_sub_assembly_a_joint_moves_is_said_under_the_grounding() {
    let mut driver = start("asm-grounded-inside-moving");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let all = parts(&driver);
    let first = all[0];
    let gather = crate::tree::Carried { from: AnyId::Component(all[1]), to: AnyId::Component(first), share: 0.5 };
    let path = crate::tree::carry(&mut driver, &gather);
    driver.drag(&path).expect("the second block dropped onto the first");
    driver.settle().expect("the program settles");
    let sub = driver
        .harness()
        .read(|read| read.doc().component(first).and_then(|component| component.parent))
        .flatten()
        .filter(|parent| driver.harness().read(|read| read.doc().root()) != Some(*parent))
        .expect("GUARD: the blocks are gathered into a sub-assembly");
    driver.open_row(AnyId::Component(sub)).expect("the sub-assembly stepped into");
    let row = part_row(&driver, first);
    let at = in_panel(&driver, &row).expect("the first block has its grounding row");
    driver.click(at).expect("the first block grounded inside the sub-assembly");
    driver.settle().expect("the program settles");
    driver.leave_context().expect("back at the root");
    driver.settle().expect("the program settles");
    // the third block grounded at the root, so the joint moves the sub-assembly and grounds nothing of its own
    let row = part_row(&driver, all[2]);
    let at = in_panel(&driver, &row).expect("the third block has its grounding row");
    driver.click(at).expect("the third block grounded");
    driver.settle().expect("the program settles");
    joint(&mut driver, code!("rigid"), [THIRD_TOP, FIRST_TOP], &[code!("as-built")]);
    driver.settle().expect("the program settles");
    let name = driver.row_words(AnyId::Component(first)).unwrap_or_default();
    let lying = driver.harness().say(&Phrase::new(key!("jp-grounded-inside-moving")).with("list", Arg::Text(name)));
    let line = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| [&node.label, &node.value].into_iter().flatten().any(|said| said.contains(&lying)))
        .filter_map(|node| node.bounds)
        .find(|rect| rect.left() >= PANEL_LEFT);
    let words = panel_words(&driver);
    let hint = driver.say(key!("jp-grounded-inside-moving-hint"));
    let hinted = line.is_some_and(|rect| {
        driver.rest_over(rect.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        driver.widget(&hint).is_some()
    });
    driver.quit();
    assert!(
        line.is_some() && hinted,
        "the panel says {lying:?} {line:?}, {hint:?} under the pointer {hinted}: {words:?}"
    );
}

#[test]
fn a_joint_whose_anchor_is_gone_says_so_and_comes_back_when_its_anchor_is_picked_again() {
    let mut driver = start("asm-broken-joint");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let all = parts(&driver);
    let first = all[0];
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let mut faults: Vec<String> = Vec::new();
    if !fault_words(&driver).is_empty() {
        faults.push(format!("a healthy joint is said to be faulty: {:?}", fault_words(&driver)));
    }
    // the anchor's body goes: the extrusion of the first block deleted in the part, its dependents left standing
    let base = extrusion_of(&driver, first);
    driver.open_row(AnyId::Component(first)).expect("the part is stepped into");
    driver.select_row(base).expect("the extrusion is selected");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.enter().expect("the delete is confirmed");
    driver.settle().expect("the program settles");
    driver.leave_context().expect("back to the assembly");
    driver.settle().expect("the program settles");
    let said = fault_words(&driver);
    if said.is_empty() {
        faults.push("a joint whose anchor is gone is not faulty".to_owned());
    }
    let id = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).next()).flatten().expect("a joint");
    // said on the joint's own row, after its kind and parts, with what to do under the pointer, as the released row
    let lost = driver.say(key!("j-fault-anchor-lost"));
    match said_on_row(&driver, AnyId::Joint(id), &lost) {
        Some(rect) => {
            driver.rest_over(rect.center());
            driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
            let hint = driver.say(key!("j-fault-anchor-lost-hint"));
            if driver.widget(&hint).is_none() {
                faults.push(format!("the words {lost:?} on the row do not say {hint:?} under the pointer"));
            }
        }
        None => faults.push(format!("the row of the joint does not say {lost:?}: {:?}", panel_words(&driver))),
    }
    // mended: the joint reopened from its row, its first end picked again on the third block, Enter
    let row = row_in_panel(&driver, AnyId::Joint(id)).expect("the joint has its row");
    // a double click, as the released row opened its joint for editing (`PropsAsk::EditJoint`); one click holds it
    driver.double_click(row).expect("the row reopens the joint");
    // the first anchor's reset on the bar of the joint, then a click on live geometry
    let reset = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref() == Some(egui_phosphor::regular::X))
        .filter_map(|node| node.bounds)
        .filter(|rect| rect.top() < BAR_BOTTOM && rect.left() > PANEL_LEFT / 4.0)
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the first anchor of the joint offers its reset on the bar");
    driver.click(reset.center()).expect("the reset");
    driver.click_aim(&Aim::Face(THIRD_TOP)).expect("the anchor picked again");
    let picked = tool_told(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    let entered = tool_told(&driver);
    driver.put_down().expect("the joint is put down");
    driver.settle().expect("the program settles");
    if !fault_words(&driver).is_empty() {
        let told: Vec<String> = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect();
        faults.push(format!(
            "the joint mended is still faulty: {:?}, told {told:?}, the tool told {picked:?} then {entered:?}",
            fault_words(&driver)
        ));
    }
    if driver.harness().read(|read| read.doc().joint(id).is_some()) != Some(true) {
        faults.push("the joint mended is gone".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "a broken joint: {faults:#?}");
}

#[test]
fn joints_that_cannot_hold_together_say_so_and_leave_the_part_where_it_stood() {
    let mut driver = start("asm-conflict");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let all = parts(&driver);
    let (second, third) = (all[1], all[2]);
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let row = part_row(&driver, third);
    let at = in_panel(&driver, &row).expect("the third part has its grounding row");
    driver.click(at).expect("the third part is grounded");
    driver.settle().expect("the program settles");
    let before = solved(&driver, second);
    joint(&mut driver, code!("rigid"), [THIRD_TOP, SECOND_TOP], &[]);
    driver.settle().expect("the program settles");
    let mut faults: Vec<String> = Vec::new();
    let conflict = driver.say(key!("jp-conflict"));
    if !panel_says(&driver, &conflict) {
        let solved = driver.harness().read(|read| format!("{:?}", read.derived().assembly().groups));
        faults.push(format!("the panel does not say {conflict:?}: {:?}; solved {solved:?}", panel_words(&driver)));
    }
    let moved = apart(qymcad_harness::Against { want: before, got: solved(&driver, second) });
    if moved > 1e-6 {
        faults.push(format!("with no solution the part travelled {moved:.3} mm"));
    }
    driver.quit();
    assert!(faults.is_empty(), "joints in conflict: {faults:#?}");
}

#[test]
fn a_group_is_made_by_a_click_on_each_part_refused_for_one_and_deleted_by_its_cross() {
    let mut driver = start("asm-group");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let group = tool(&driver, code!("group"));
    let mut faults: Vec<String> = Vec::new();
    let picked = |driver: &Driver| {
        driver.harness().held(|tool| tool.spec.slots.first().map(|slot| tool.state.values(&slot.key).len())).flatten()
    };
    // one part: Enter is refused in words and the tool waits for the second
    driver.take(&group).expect("the group is taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first part");
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    let need = driver.say(key!("j-group-need-two"));
    let mates = |driver: &Driver| driver.harness().read(|read| read.doc().mates().iter().count()).unwrap_or_default();
    if mates(&driver) != 0 {
        faults.push("a group of one part was made".to_owned());
    }
    if driver.tool_in_hand().as_ref() != Some(&group) {
        faults.push("Enter on one part dropped the group tool".to_owned());
    }
    // the refusal of an Enter is said on the status line, once
    let told: Vec<String> = driver.harness().told().into_iter().rev().take(3).map(|told| told.words).collect();
    if !told.contains(&need) {
        faults.push(format!("a group of one is not refused with {need:?} on the status line: told {told:?}"));
    }
    // two parts, a click again lets one go
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the second part");
    driver.click_aim(&Aim::Face(THIRD_TOP)).expect("the third part");
    if picked(&driver) != Some(3) {
        faults.push(format!("three parts clicked, {:?} held", picked(&driver)));
    }
    driver.click_aim(&Aim::Face(THIRD_TOP)).expect("the third part again");
    if picked(&driver) != Some(2) {
        faults.push(format!("a second click on a part keeps it: {:?} held", picked(&driver)));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    if driver.tool_in_hand().is_some() {
        faults.push("the group tool stays in hand after its group is made".to_owned());
    }
    let made = driver.harness().read(|read| read.doc().mates().iter().map(|m| m.id).next()).flatten();
    match made {
        None => faults.push("two parts and Enter make no group".to_owned()),
        Some(id) => {
            match cross_of(&driver, AnyId::Mate(id)) {
                Some(at) => driver.click(at).expect("the cross"),
                None => faults.push(format!("the group has no row with a cross: {:?}", panel_words(&driver))),
            }
            driver.settle().expect("the program settles");
            if mates(&driver) != 0 {
                faults.push("the cross does not delete the group".to_owned());
            }
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "a group by hand: {faults:#?}");
}

/// What is wrong with the row of the connector `own` named `name` while one joint stands on it: the released row read
/// "name - part", how many mates it holds weak after it.
fn held_row_fault(driver: &Driver, own: Id<qymcad_doc::ConnectorRec>, name: &str) -> Option<String> {
    let owner = driver.harness().read(|read| read.doc().connector(own).map(|c| c.owner)).flatten();
    let part = owner.and_then(|owner| driver.row_words(AnyId::Component(owner)).ok()).unwrap_or_default();
    let row = driver
        .harness()
        .say(&Phrase::new(key!("jp-conn-row")).with("name", Arg::Text(name.to_owned())).with("part", Arg::Text(part)));
    let holds = driver.harness().say(&Phrase::new(key!("j-conn-users")).with("n", Arg::Count(1)));
    let words = panel_words(driver);
    (!words.contains(&row) || !words.contains(&holds))
        .then(|| format!("the held connector does not read {row:?} with {holds:?} after it: {words:?}"))
}

#[test]
fn a_connector_made_on_its_own_is_listed_and_kept_while_a_joint_stands_on_it() {
    let mut driver = start("asm-connector-own");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let mut faults: Vec<String> = Vec::new();
    // a joint's own connectors are not listed as connectors
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made: Vec<String> = driver
        .harness()
        .read(|read| read.doc().connectors().iter().map(|c| AnyId::Connector(c.id)).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|id| driver.row_words(id).ok())
        .collect();
    for name in &made {
        if panel_words(&driver).iter().any(|label| label.starts_with(name.as_str())) {
            faults.push(format!("the joint's own connector {name:?} is listed as a connector"));
        }
    }
    // a connector on its own, then a joint on it: its cross is refused in words, and it stays
    let button = driver.say(key!("j-conn-new"));
    let at = in_panel(&driver, &button).expect("the panel offers a connector");
    driver.click(at).expect("the button");
    driver.click_aim(&Aim::Face(Point3 { x: 40.0, y: 15.0, z: 5.0 })).expect("the anchor");
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    driver.put_down().expect("put down");
    let own = driver
        .harness()
        .read(|read| read.doc().connectors().iter().find(|c| c.life == ConnectorLife::Standalone).map(|c| c.id))
        .flatten();
    let Some(own) = own else {
        driver.quit();
        panic!("no connector stands on its own");
    };
    let name = driver.row_words(AnyId::Connector(own)).expect("its name");
    if !panel_words(&driver).iter().any(|label| label.starts_with(&name)) {
        faults.push(format!("the panel does not list {name:?}"));
    }
    let joints = |driver: &Driver| driver.harness().read(|read| read.doc().joints().iter().count()).unwrap_or_default();
    if joints(&driver) != 1 {
        faults.push(format!("the connector tool made a joint: {} joints stand", joints(&driver)));
    }
    let joint_tool = tool(&driver, code!("joint"));
    driver.take(&joint_tool).expect("the joint is taken");
    let words = driver.row_words(AnyId::Connector(own)).expect("its name");
    driver.click_aim(&Aim::Named(words)).expect("the connector picked as an end");
    driver.click_aim(&Aim::Face(Point3 { x: 60.0, y: 15.0, z: 5.0 })).expect("the second end");
    driver.enter().expect("Enter");
    driver.settle().expect("the program settles");
    driver.put_down().expect("put down");
    driver.settle().expect("the program settles");
    faults.extend(held_row_fault(&driver, own, &name));
    match cross_of(&driver, AnyId::Connector(own)) {
        Some(at) => driver.click(at).expect("the cross"),
        None => faults.push("the connector has no cross".to_owned()),
    }
    driver.settle().expect("the program settles");
    if driver.harness().read(|read| read.doc().connector(own).is_some()) != Some(true) {
        faults.push("a connector a joint stands on was deleted".to_owned());
    }
    // the released program's words: how many joints hold it and what to do first
    let held = driver.harness().say(&Phrase::new(key!("j-conn-in-use")).with("n", Arg::Count(1)));
    let refused =
        driver.harness().told().into_iter().any(|told| {
            (told.tone == Tone::Refusal || told.tone == Tone::Warning) && told.words.contains(held.as_str())
        });
    if !refused {
        faults
            .push(format!("the delete of a held connector is not refused by {held:?}: {:?}", driver.harness().told()));
    }
    let refusals: Vec<String> =
        driver.harness().told().into_iter().filter(|told| told.tone == Tone::Refusal).map(|told| told.words).collect();
    if refusals.len() > 1 {
        faults.push(format!("one click on the cross is refused {} times: {refusals:?}", refusals.len()));
    }
    // the joints deleted by their crosses, the connector stays listed; free, its own cross deletes it
    while let Some(id) = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).last()).flatten() {
        let Some(at) = cross_of(&driver, AnyId::Joint(id)) else {
            faults.push(format!("the joint has no row with a cross: {:?}", panel_words(&driver)));
            break;
        };
        driver.click(at).expect("the cross of the joint");
        driver.settle().expect("the program settles");
    }
    if driver.harness().read(|read| read.doc().connector(own).is_some()) != Some(true) {
        faults.push("a connector on its own went with the joints deleted".to_owned());
    }
    if !panel_words(&driver).iter().any(|label| label.starts_with(&name)) {
        faults.push(format!("the joints deleted, the panel no longer lists {name:?}"));
    }
    match cross_of(&driver, AnyId::Connector(own)) {
        Some(at) => driver.click(at).expect("the cross"),
        None => faults.push("the free connector has no cross".to_owned()),
    }
    driver.settle().expect("the program settles");
    if driver.harness().read(|read| read.doc().connector(own).is_some()) != Some(false) {
        faults.push("the cross of a free connector does not delete it".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "a connector on its own: {faults:#?}");
}

/// THE PANEL OF JOINTS READS AS THE RELEASED ONE: a joint picked by its row stands lit in the list, as the released row
/// of a joint picked did, and Shift adds a second; the row is its name, the kind and the parts joined by "<->" weak
/// after it; and no
/// line under the grounding names the grounded parts (the released panel had none).
#[test]
fn a_joint_picked_by_its_row_stands_lit_and_no_line_names_the_grounded_parts() {
    let mut driver = start("asm-panel-lit");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let made = driver.harness().read(|read| read.doc().joints().iter().next().map(|joint| joint.id)).flatten();
    let joint_id = made.expect("the joint made");
    let mut faults: Vec<String> = Vec::new();
    driver.pick_list_row(AnyId::Joint(joint_id)).expect("the joint's row clicked");
    driver.settle().expect("the program settles");
    let name = driver.row_words(AnyId::Joint(joint_id)).expect("the joint's name");
    let lit = driver.harness().seen().nodes.iter().any(|node| {
        node.bounds.is_some_and(|rect| rect.left() >= PANEL_LEFT)
            && qymcad_harness::words_of(node).is_some_and(|words| words.starts_with(&name))
            && node.ticked == Some(qymcad_settings::Switched::On)
    });
    if !lit {
        faults.push(format!("the row of {name:?} picked is not lit: {:?}", panel_words(&driver)));
    }
    // Shift held adds a second joint to the one picked, as the released list held joints
    joint(&mut driver, code!("rigid"), [SECOND_TOP, THIRD_TOP], &[code!("as-built")]);
    let second = driver.harness().read(|read| read.doc().joints().iter().map(|joint| joint.id).last()).flatten();
    driver.pick_list_row(AnyId::Joint(joint_id)).expect("the first joint's row clicked");
    if let Some(at) = second.and_then(|second| row_in_panel(&driver, AnyId::Joint(second))) {
        driver.click_holding(at, egui::Modifiers::SHIFT).expect("the second joint's row clicked with Shift");
        driver.settle().expect("the program settles");
    }
    let picked = driver.harness().read(|read| read.selection().items().len()).unwrap_or_default();
    if picked != 2 {
        faults.push(format!("Shift on the second joint's row leaves {picked} picked, not 2"));
    }
    // the row says the name alone and, weak after it, the kind and the parts joined by "<->", as the released row
    let kind = driver.say(key!("joint-kind-rigid"));
    let words = panel_words(&driver);
    let tied = |said: &String| said.starts_with(&format!("{kind}: ")) && said.contains(" <-> ");
    if !words.contains(&name) || !words.iter().any(tied) {
        faults.push(format!("the row is not the name with its kind and parts after it: {words:?}"));
    }
    let grounded = driver.harness().say(&Phrase::new(key!("j-grounded-list")).with("names", Arg::Text(String::new())));
    let head = grounded.trim();
    if panel_words(&driver).iter().any(|words| words.starts_with(head)) {
        faults.push(format!("a line names the grounded parts: {:?}", panel_words(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "the panel of joints: {faults:#?}");
}

/// A JOINT REOPENED WHOSE ANCHOR IS GONE SAYS SO ON ITS PLATE, as the released bar said the reason and what to do in red
/// from the one source its row speaks from (`joint_faults`: `j-fault-anchor-lost` and its hint): a rigid joint of the
/// first two blocks, the extrusion of the first block deleted, the joint reopened by its row - the plate says the
/// anchor is lost and what to do. Reported behaviour: the plate said only the freedoms of the kind.
#[test]
fn a_joint_reopened_whose_anchor_is_gone_says_so_on_its_plate() {
    let mut driver = start("asm-broken-joint-plate");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("the blocks are built");
    let first = parts(&driver)[0];
    joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    let base = extrusion_of(&driver, first);
    driver.open_row(AnyId::Component(first)).expect("the part is stepped into");
    driver.select_row(base).expect("the extrusion is selected");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.enter().expect("the delete is confirmed");
    driver.settle().expect("the program settles");
    driver.leave_context().expect("back to the assembly");
    driver.settle().expect("the program settles");
    let id = driver.harness().read(|read| read.doc().joints().iter().map(|j| j.id).next()).flatten().expect("a joint");
    let row = row_in_panel(&driver, AnyId::Joint(id)).expect("the joint has its row");
    driver.double_click(row).expect("the row reopens the joint");
    driver.settle().expect("settled");
    driver.calm_frames();
    let plate: Vec<String> = driver
        .harness()
        .held(|tool| tool.derived.says.iter().map(|said| driver.harness().say(&said.phrase)).collect())
        .unwrap_or_default();
    let lost = driver.say(key!("j-fault-anchor-lost"));
    let hint = driver.say(key!("j-fault-anchor-lost-hint"));
    driver.quit();
    // the reason and what to do on one line, as the released bar said them
    let line = plate.iter().find(|said| said.starts_with(&lost) && said.ends_with(&hint));
    assert!(line.is_some(), "the plate {plate:?}, wanted {lost:?} then {hint:?} on one line");
}
