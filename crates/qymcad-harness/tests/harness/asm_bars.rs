//! THE BARS OF THE ASSEMBLY'S MATES COUNT WHAT THEY HOLD, as the released bars read it: the parts of a group and the
//! anchors of a width, the joints of a relation, the parts grounded, on the bar and not on the plate; while they hold
//! too few, they ask on the bar for what is missing.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::{Aim, code};

use crate::asm_rules::reopen_joint;
use crate::assembly::{FIRST_TOP, SECOND_TOP};
use crate::{BarHolds, ToolBar, start};

/// A mate taken by its code, the faces clicked for it, its head and the words its bar counts the picks in.
struct Counted {
    tool: &'static str,
    fixture: Fixture,
    clicks: Vec<Point3>,
    head: Key,
    words: Key,
}

/// The words the plate of the tool in hand says.
fn plate(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .held(|held| held.derived.says.iter().map(|said| driver.harness().say(&said.phrase)).collect())
        .unwrap_or_default()
}

/// THE GROUP AND THE WIDTH COUNT THEIR PICKS ON THE BAR, as the released bars read "Parts picked for the group: n"
/// (`j-group-picked`) and "Anchors picked: n of three" (`j-width-picked`): the two blocks picked for the group, the two
/// walls and the tab for the width - the bar says the count, the plate does not. Red before: the plate said it, the bar
/// counted "selected: n" for each slot.
#[test]
fn the_group_and_the_width_count_their_picks_on_the_bar() {
    let cases = [
        Counted {
            tool: "group",
            fixture: Fixture::TwoBlocksInAssembly,
            clicks: vec![FIRST_TOP, SECOND_TOP],
            head: key!("j-group-made"),
            words: key!("j-group-picked"),
        },
        Counted {
            tool: "width",
            fixture: Fixture::TwoWallsAndATab,
            clicks: vec![
                Point3 { x: 10.0, y: 15.0, z: 20.0 },
                Point3 { x: 60.0, y: 15.0, z: 20.0 },
                Point3 { x: 30.0, y: 15.0, z: 10.0 },
            ],
            head: key!("j-width-made"),
            words: key!("j-width-picked"),
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start(&format!("asm-bar-counts-{}", case.tool));
        case.fixture.build(&mut driver).expect("the fixture");
        let tool = driver.tool("assembly", qymcad_tool::Code::new(case.tool).expect("a code")).expect("the mate");
        driver.take(&tool).expect("taken");
        for at in &case.clicks {
            driver.click_aim(&Aim::Face(*at)).expect("a face");
            driver.settle().expect("settled");
            driver.calm_frames();
        }
        let n = i64::try_from(case.clicks.len()).expect("a count");
        let words = driver.harness().say(&Phrase::new(case.words).with("n", Arg::Count(n)));
        let bar = ToolBar { head: driver.say(case.head) };
        let on_bar = bar.shows(&driver, &words);
        let on_plate = plate(&driver).contains(&words);
        driver.quit();
        if !on_bar || on_plate {
            faults.push(format!("{}: {words:?} on the bar {on_bar}, on the plate {on_plate}", case.tool));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A MATE THAT HOLDS TOO FEW ASKS FOR WHAT IS MISSING, AND THE WIDTH COUNTS A TAB PICKED FIRST, as the released bars
/// asked "A group needs at least two parts" (`j-group-need-two`) and "Width needs two walls and the part between them"
/// (`j-width-need-three`) while too few were picked: the group and the width taken - each bar asks so; the width with
/// the top front edge of the tab clicked first - the bar counts "Anchors picked: 1 of three". Red before: the bars asked
/// "pick the parts" and "pick the two walls", and a tab alone was counted nowhere.
#[test]
fn a_mate_that_holds_too_few_asks_for_what_is_missing() {
    let mut faults = Vec::new();
    let mut driver = start("asm-bar-group-asks");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let group = driver.tool("assembly", code!("group")).expect("the group");
    driver.take(&group).expect("taken");
    driver.settle().expect("settled");
    let bar = ToolBar { head: driver.say(key!("j-group-made")) };
    let needs_two = driver.say(key!("j-group-need-two"));
    if !bar.shows(&driver, &needs_two) {
        faults.push(format!("the group taken: no {needs_two:?} on the bar"));
    }
    driver.quit();
    let mut driver = start("asm-bar-width-asks");
    Fixture::TwoWallsAndATab.build(&mut driver).expect("the walls and the tab");
    let width = driver.tool("assembly", code!("width")).expect("the width");
    driver.take(&width).expect("taken");
    driver.settle().expect("settled");
    let bar = ToolBar { head: driver.say(key!("j-width-made")) };
    let needs_three = driver.say(key!("j-width-need-three"));
    if !bar.shows(&driver, &needs_three) {
        faults.push(format!("the width taken: no {needs_three:?} on the bar"));
    }
    driver.click_aim(&Aim::Edge(Point3 { x: 30.0, y: 0.0, z: 10.0 })).expect("the top front edge of the tab");
    driver.settle().expect("settled");
    driver.calm_frames();
    let one = driver.harness().say(&Phrase::new(key!("j-width-picked")).with("n", Arg::Count(1)));
    if !bar.shows(&driver, &one) {
        faults.push(format!("the tab picked first: no {one:?} on {:?}", crate::sketch::words_drawn(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A step of the relation probe: the joints picked after it, the joint it picks by its name (none for the first).
struct RelationStep {
    picked: i64,
    joint: Option<&'static str>,
}

/// THE RELATION COUNTS ITS JOINTS ON THE BAR, as the released bar read "Mates picked: n of need" (`j-relation-picked`)
/// as its ask, then as its readout: the relation taken on two hinges - the bar says 0 of 2; the first hinge picked -
/// 1 of 2; the second - 2 of 2. Red before: the count was said once on the status line, not on the bar.
#[test]
fn the_relation_counts_its_joints_on_the_bar() {
    let mut driver = start("asm-bar-relation");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    let bar = ToolBar { head: driver.say(key!("j-relation-made")) };
    let count = |driver: &Driver, n: i64| {
        driver
            .harness()
            .say(&Phrase::new(key!("j-relation-picked")).with("n", Arg::Count(n)).with("need", Arg::Count(2)))
    };
    let mut faults = Vec::new();
    let steps = [
        RelationStep { picked: 0, joint: None },
        RelationStep { picked: 1, joint: Some("Revolute 1") },
        RelationStep { picked: 2, joint: Some("Revolute 2") },
    ];
    for RelationStep { picked, joint } in steps {
        if let Some(joint) = joint {
            driver.click_aim(&Aim::Named(joint.to_owned())).expect("a joint picked");
            driver.settle().expect("settled");
        }
        let words = count(&driver, picked);
        if !bar.shows(&driver, &words) {
            faults.push(format!("{picked} picked: no {words:?} on {:?}", crate::sketch::words_drawn(&driver)));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE GROUND TOOL LISTS THE PARTS GROUNDED ON ITS BAR, as the released bar read "Grounded: names" (`j-grounded-list`)
/// beside its ask: the ground taken on two blocks and the first block clicked - the bar lists it, the plate does not.
/// Red before: the plate listed it.
#[test]
fn the_ground_tool_lists_the_parts_grounded_on_its_bar() {
    let mut driver = start("asm-bar-grounded");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let tool = driver.tool("assembly", code!("ground")).expect("the ground");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first block");
    driver.settle().expect("settled");
    driver.calm_frames();
    let part = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let grounded = doc
                .components()
                .store()
                .iter()
                .find(|c| c.parent.is_some() && c.grounding == qymcad_doc::Grounding::Grounded)?;
            Some(grounded.id)
        })
        .flatten()
        .expect("a part grounded");
    let name = Arg::Text(driver.row_words(qymcad_doc::AnyId::Component(part)).expect("its row"));
    let words = driver.harness().say(&Phrase::new(key!("j-grounded-list")).with("names", name));
    let bar = ToolBar { head: driver.say(key!("cmdname-ground")) };
    let on_bar = bar.shows(&driver, &words);
    let on_plate = plate(&driver).contains(&words);
    let drawn = crate::sketch::words_drawn(&driver);
    driver.quit();
    assert!(on_bar && !on_plate, "{words:?} on the bar {on_bar}, on the plate {on_plate}: {drawn:?}");
}

/// A PATTERN OF COMPONENTS WAITING FOR ITS PART ENDS WITH CLOSE, as the released pattern taken with nothing picked
/// waited with "first pick a part" and Close: the pattern taken on two blocks with nothing selected - the bar ends with
/// Close, no Apply, and no number of the pattern stands; the first block clicked - Apply stands. Red before: the bar
/// ended with Apply and Cancel while it waited, its numbers standing.
#[test]
fn a_pattern_of_components_waiting_for_its_part_ends_with_close() {
    let mut driver = start("asm-bar-pattern-waits");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    let close = driver.say(key!("cmd-close-esc"));
    let apply = driver.say(key!("cmd-apply-enter"));
    let drawn = |driver: &Driver, words: &str| crate::sketch::words_drawn(driver).iter().any(|w| w.ends_with(words));
    let fields = |driver: &Driver| driver.harness().held(|held| held.shown_fields().len()).unwrap_or_default();
    let mut faults = Vec::new();
    if !drawn(&driver, &close) || drawn(&driver, &apply) || fields(&driver) != 0 {
        faults.push(format!(
            "waiting: close {}, apply {}, fields {}",
            drawn(&driver, &close),
            drawn(&driver, &apply),
            fields(&driver)
        ));
    }
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first block");
    driver.settle().expect("settled");
    if !drawn(&driver, &apply) || fields(&driver) == 0 {
        faults.push(format!("the part taken: apply {}, fields {}", drawn(&driver, &apply), fields(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE NUMBER OF A RELATION IS CAPTIONED BY ITS KIND, as the released bar captioned it: a gear's
/// "Ratio" (`j-relation-ratio`), a rack and pinion's "Distance per revolution, mm" (`j-relation-per-turn`): the
/// relation taken on two hinges - the field of its number stands after "Ratio"; the rack and pinion chosen - after
/// "Distance per revolution, mm". Red before: it stood after "Ratio" for every kind.
#[test]
fn the_number_of_a_relation_is_captioned_by_its_kind() {
    let mut driver = start("asm-relation-caption");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    let ratio = driver.say(key!("j-relation-ratio"));
    let per_turn = driver.say(key!("j-relation-per-turn"));
    let gear = driver.field_at_geometry(&ratio).is_some();
    let rack = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("kind")),
        choice: qymcad_tool::ChoiceKey::of(code!("rack-pinion")),
    };
    driver.set_mode(&rack).expect("the rack and pinion");
    driver.settle().expect("settled");
    let travel = driver.field_at_geometry(&per_turn).is_some();
    driver.quit();
    assert!(gear && travel, "a gear's field after {ratio:?}: {gear}; a rack's after {per_turn:?}: {travel}");
}

/// The words the gate of the tool in hand waits with, when it waits.
fn gate_waits(driver: &Driver) -> Option<String> {
    let phrase = driver
        .harness()
        .held(|held| match held.gate() {
            qymcad_tool::Gate::Waiting(notice) => Some(notice.phrase),
            qymcad_tool::Gate::Open
            | qymcad_tool::Gate::Checking
            | qymcad_tool::Gate::Refused(_)
            | qymcad_tool::Gate::Applying => None,
        })
        .flatten()?;
    Some(driver.harness().say(&phrase))
}

/// A NEW JOINT ASKS FOR ITS ANCHORS ON PART A, THEN ON PART B, as the released bar asked ("Click a place on the part
/// on part A", `jt-click-a`, `jt-click-b`; "a part" by origins): the joint taken on two blocks - the bar and the gate
/// ask for a place on part A; the first top picked - on part B; by origins, taken again - for a part on part A. Red
/// before: they asked "pick an anchor" and "pick an anchor on the other part".
#[test]
fn a_new_joint_asks_for_its_anchors_on_part_a_then_on_part_b() {
    let mut driver = start("asm-joint-asks");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("assembly", code!("joint")).expect("the joint");
    let bar = ToolBar { head: driver.say(key!("jt-joint-btn")) };
    let ask = |driver: &Driver, part: Key, what: Key| {
        let what = Arg::Phrase(Box::new(Phrase::new(what)));
        driver.harness().say(&Phrase::new(part).with("what", what))
    };
    let mut faults = Vec::new();
    let mut check = |driver: &Driver, words: String, when: &str| {
        if !bar.shows(driver, &words) || gate_waits(driver).as_deref() != Some(words.as_str()) {
            faults.push(format!(
                "{when}: {words:?} on the bar {}, the gate {:?}",
                bar.shows(driver, &words),
                gate_waits(driver)
            ));
        }
    };
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    check(&driver, ask(&driver, key!("jt-click-a"), key!("j-place-lower")), "taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first anchor");
    driver.settle().expect("settled");
    driver.calm_frames();
    check(&driver, ask(&driver, key!("jt-click-b"), key!("j-place-lower")), "the first picked");
    driver.put_down().expect("put down");
    driver.take(&tool).expect("taken again");
    let origins =
        qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("by-origin")), is: qymcad_tool::Lit::On };
    driver.set_switch(&origins).expect("by origins");
    driver.settle().expect("settled");
    check(&driver, ask(&driver, key!("jt-click-a"), key!("j-origin-lower")), "by origins");
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BARS OF THE JOINT AND OF THE ANCHOR SAY THE SORT OF ANCHOR IS INFERRED UNDER THE CURSOR, as the released bars
/// read "Anchor: inferred under the cursor" (`anchor_inferred`): the joint and the anchor taken on two blocks - each bar
/// says so (the anchor by its button in the panel of joints). Red before: neither said it.
#[test]
fn the_bars_of_the_joint_and_the_anchor_say_the_anchor_is_inferred() {
    let mut driver = start("asm-anchor-inferred");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.clear_selection().expect("nothing selected");
    let how = Arg::Phrase(Box::new(Phrase::new(key!("j-anchor-inferred"))));
    let words = driver.harness().say(&Phrase::new(key!("j-anchor-is")).with("how", how));
    let mut faults = Vec::new();
    for tool in ["joint", "connector"] {
        if tool == "joint" {
            let id = driver.tool("assembly", code!("joint")).expect("the joint");
            driver.take(&id).expect("taken");
        } else {
            // the anchor is taken by its button in the panel of joints
            let button = driver.say(key!("j-conn-new"));
            let at = driver.place_of(&button).expect("the button of a new anchor");
            driver.click(at).expect("pressed");
        }
        driver.settle().expect("settled");
        let head = driver.harness().held(|held| driver.harness().say(&Phrase::of_key(held.spec.head.name.clone())));
        let bar = ToolBar { head: head.unwrap_or_default() };
        if !bar.shows(&driver, &words) {
            faults.push(format!("{tool}: no {words:?} on {:?}", crate::sketch::words_drawn(&driver)));
        }
        driver.put_down().expect("put down");
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// ANOTHER KIND OF JOINT TAKES THE ANCHORS BY THEIR PLACE AGAIN, as the released joint set the sort of anchor back to a
/// place on the part with a new kind: the joint taken on two blocks, "By origins" switched on, the revolute chosen -
/// the switch is off, and the bar asks for a place on part A; by origins again with the first part picked, the rigid
/// chosen - the switch is off again, and the anchor held stays the part's own, its origin: the sort is held by the
/// pick. Red before: the switch stayed on in the first case.
#[test]
fn another_kind_of_joint_takes_the_anchors_by_their_place_again() {
    let mut driver = start("asm-joint-kind-place");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("assembly", code!("joint")).expect("the joint");
    driver.take(&tool).expect("taken");
    let origins = qymcad_tool::SwitchKey::of(code!("by-origin"));
    driver.set_switch(&qymcad_tool::SwitchIs { key: origins.clone(), is: qymcad_tool::Lit::On }).expect("by origins");
    let revolute = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("kind")),
        choice: qymcad_tool::ChoiceKey::of(code!("revolute")),
    };
    driver.set_mode(&revolute).expect("the revolute");
    driver.settle().expect("settled");
    let lit = driver.harness().held(|held| held.state.lit(&origins));
    let place = Arg::Phrase(Box::new(Phrase::new(key!("j-place-lower"))));
    let words = driver.harness().say(&Phrase::new(key!("jt-click-a")).with("what", place));
    let bar = ToolBar { head: driver.say(key!("jt-joint-btn")) };
    let asks = bar.shows(&driver, &words);
    // by origins again and the first anchor taken by its part: another kind leaves the anchor at the origin
    driver.set_switch(&qymcad_tool::SwitchIs { key: origins.clone(), is: qymcad_tool::Lit::On }).expect("by origins");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the first part");
    driver.settle().expect("settled");
    let rigid = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("kind")),
        choice: qymcad_tool::ChoiceKey::of(code!("rigid")),
    };
    driver.set_mode(&rigid).expect("the rigid");
    driver.settle().expect("settled");
    let after = driver.harness().held(|held| held.state.lit(&origins));
    let first = qymcad_tool::SlotKey::of(code!("first"));
    let held = driver.harness().held(|held| held.state.values(&first).to_vec()).unwrap_or_default();
    driver.quit();
    assert!(lit == Some(qymcad_tool::Lit::Off) && asks, "by origins {lit:?}, the bar asks {words:?}: {asks}");
    assert_eq!(after, Some(qymcad_tool::Lit::Off), "another kind sets the sort back to a place, as released");
    let whole = matches!(
        held.as_slice(),
        [qymcad_tool::SlotValue::Item(qymcad_select::Picked {
            item: qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Component(_)),
            sub: None
        })]
    );
    assert!(whole, "the anchor held by its origin stays the part as a whole: {held:?}");
}

/// A value of the box of a joint and the caption it stands after for a kind.
struct ValueCaption {
    kind: &'static str,
    lock: &'static str,
    caption: Key,
}

/// THE VALUES OF A JOINT ARE CAPTIONED BY WHAT THEY ARE FOR ITS KIND, as the released box named them
/// (`joint_slot_words`): on two blocks with both tops picked, a rigid joint's second value held stands after "Gap", a
/// revolute's first after "Angle". Red before: they stood after the words of their slot's number.
#[test]
fn the_values_of_a_joint_are_captioned_by_what_they_are_for_its_kind() {
    let cases = [
        ValueCaption { kind: "rigid", lock: "lock2", caption: key!("j-row-gap") },
        ValueCaption { kind: "revolute", lock: "lock1", caption: key!("j-row-angle") },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start(&format!("asm-joint-caption-{}", case.kind));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        driver.clear_selection().expect("nothing selected");
        let tool = driver.tool("assembly", code!("joint")).expect("the joint");
        driver.take(&tool).expect("taken");
        let kind = qymcad_tool::ModeIs {
            group: qymcad_tool::ModeKey::of(code!("kind")),
            choice: qymcad_tool::ChoiceKey::new(case.kind).expect("a kind"),
        };
        driver.set_mode(&kind).expect("the kind");
        for at in [FIRST_TOP, SECOND_TOP] {
            driver.click_aim(&Aim::Face(at)).expect("an anchor");
            driver.settle().expect("settled");
            driver.calm_frames();
        }
        let lock = qymcad_tool::SwitchKey::new(case.lock).expect("a lock");
        driver.set_switch(&qymcad_tool::SwitchIs { key: lock, is: qymcad_tool::Lit::On }).expect("the value held");
        driver.settle().expect("settled");
        let caption = driver.say(case.caption);
        let stands = driver.field_at_geometry(&caption).is_some();
        driver.quit();
        if !stands {
            faults.push(format!("{}: no field after {caption:?}", case.kind));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The side the joint of the fixture is switched to on its bar, and where the second block stands.
#[derive(Debug, PartialEq)]
struct SideSeen {
    /// The switch of the side lit on the bar of the joint reopened.
    lit: Option<bool>,
    /// The second block as the last solve placed it, as its debug words.
    second: String,
}

/// What the bar of the joint reopened shows of its side, and where the second block stands.
fn side_seen(driver: &Driver, side: &qymcad_tool::SwitchKey) -> SideSeen {
    let lit = driver.harness().held(|held| held.state.lit(side) == qymcad_tool::Lit::On);
    let second = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let part = doc.components().store().iter().filter(|c| c.parent.is_some()).map(|c| c.id).last()?;
            Some(format!("{:?}", read.derived().assembly().poses.get(&part)))
        })
        .flatten()
        .unwrap_or_default();
    SideSeen { lit, second }
}

/// THE SIDE OF A RIGID JOINT OF TWO FACES IS A SWITCH SHOWING THE SIDE IN EFFECT, as the released box of a rigid joint
/// between two faces showed "flip the side" lit by the side in effect (`joint_side_flipped`) and a click asked the core
/// for the other one (`flip_joint_side`); the box of a revolute had none. The rigid joint on the tops of the two
/// blocks reopened: the switch is drawn; switched over, Enter turns the second block over; reopened, the switch is lit
/// the other way; switched back, the block stands where it stood. The revolute reopened draws no such switch.
/// Reported behaviour: only "Flip the axis" stood, off on every reopen.
#[test]
fn the_side_of_a_rigid_joint_of_two_faces_is_a_switch_showing_the_side_in_effect() {
    let side = qymcad_tool::SwitchKey::of(code!("side"));
    let mut faults = Vec::new();
    for kind in [code!("rigid"), code!("revolute")] {
        let mut driver = start(&format!("asm-joint-side-{kind}"));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        crate::asm_rules::joint(&mut driver, kind.clone(), [FIRST_TOP, SECOND_TOP], &[]);
        reopen_joint(&mut driver);
        let drawn = !driver.widgets(&driver.say(key!("j-flip-side"))).is_empty();
        if kind == code!("revolute") {
            if drawn {
                faults.push("revolute: the side is drawn".to_owned());
            }
            driver.quit();
            continue;
        }
        let first = side_seen(&driver, &side);
        let mut seen = vec![first];
        for _ in 0..2 {
            let over = if seen.last().and_then(|s| s.lit) == Some(true) {
                qymcad_tool::Lit::Off
            } else {
                qymcad_tool::Lit::On
            };
            if let Err(error) = driver.set_switch(&qymcad_tool::SwitchIs { key: side.clone(), is: over }) {
                faults.push(format!("rigid: the side not switched: {error}"));
                break;
            }
            driver.settle().expect("settled");
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            reopen_joint(&mut driver);
            seen.push(side_seen(&driver, &side));
        }
        driver.quit();
        let [before, over, back] = seen.as_slice() else {
            faults.push(format!("rigid: drawn {drawn}, seen {seen:?}"));
            continue;
        };
        let turned = over.lit.is_some() && over.lit != before.lit && over.second != before.second;
        if !drawn || !turned || back != before {
            faults.push(format!("rigid: drawn {drawn}, before {before:?}, switched {over:?}, back {back:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE SIDE A RIGID JOINT SHOWS IS THE SIDE ENTER LEAVES IT ON, whatever else the same Enter decides again. A rigid
/// joint between the tops of the two blocks turned to its other side, then held as the blocks stand by the press at
/// the foot of its box (a joint held so has no side: kept, and the switch of the side is not drawn); reopened, its
/// hold let go by "Line the mate connectors up": the switch is drawn, off.
/// Enter lines the connectors up, which decides the side again from where the blocks stand - turned - and the side the
/// switch showed is laid over it: reopened, the switch is off again.
#[test]
fn the_side_a_rigid_joint_shows_is_the_side_enter_leaves_it_on() {
    let side = qymcad_tool::SwitchKey::of(code!("side"));
    let mut driver = start("asm-joint-side-kept");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    crate::asm_rules::joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[]);
    let words = driver.say(key!("j-flip-side"));
    let mut faults = Vec::new();
    let steps = [None, Some(key!("j-as-built")), Some(key!("j-as-built-off"))];
    let mut shown = Vec::new();
    for step in steps {
        reopen_joint(&mut driver);
        shown.push(!driver.widgets(&words).is_empty());
        let done = match step {
            None => driver.set_switch(&qymcad_tool::SwitchIs { key: side.clone(), is: qymcad_tool::Lit::On }),
            Some(press) => driver.press(press),
        };
        if let Err(error) = done {
            faults.push(format!("{step:?}: {error}"));
        }
        if step.is_some() {
            shown.push(!driver.widgets(&words).is_empty());
        }
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
    }
    reopen_joint(&mut driver);
    let after = side_seen(&driver, &side).lit;
    driver.quit();
    // drawn before the turn; drawn, then hidden by the hold; hidden, then drawn as the hold is let go
    if shown != [true, true, false, false, true] || after != Some(false) {
        faults.push(format!("the switch drawn {shown:?}, lit after the hold let go {after:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE FLIP OF THE AXIS IS NOT LAID OVER A HOLD AS IT STANDS TAKEN IN THE SAME ENTER: a rigid joint between the tops of
/// the two blocks reopened, "Flip the axis" switched on and "Hold as it stands" pressed at the foot, Enter: the joint
/// holds the blocks as they stand, on the side kept - a side laid over the hold turns the body inside out.
#[test]
fn the_flip_of_the_axis_is_not_laid_over_a_hold_taken_in_the_same_enter() {
    let mut driver = start("asm-joint-flip-held");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    crate::asm_rules::joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[]);
    reopen_joint(&mut driver);
    driver.press(key!("jt-flip-axis")).expect("the axis flipped");
    driver.press(key!("j-as-built")).expect("the hold taken at the foot");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let joint = driver.harness().read(|read| read.doc().joints().iter().next().cloned()).flatten().expect("the joint");
    driver.quit();
    let kept = qymcad_doc::JointSide::Decided(qymcad_doc::SideChoice {
        facing: qymcad_doc::SideFacing::Kept,
        roll: qymcad_doc::SideRoll::Kept,
    });
    assert!(
        matches!(joint.hold, qymcad_doc::JointHold::AsBuilt { .. }) && joint.side == kept,
        "the hold {:?}, the side {:?}",
        joint.hold,
        joint.side
    );
}

/// The view turned by the wheel over the scene right of the blocks, as a person makes room beside the box of a joint
/// reopened before clicking the parts: the box of a joint stands over both blocks in a view of 1280 x 800, and the
/// first block comes out from under it.
fn clear_the_first_block(driver: &mut Driver) {
    // over the empty scene right of the blocks, not over the box, which would take the wheel itself; the view drawn
    // nearer there sends the first block up and left, out from under the box
    let at = driver.aim(&Aim::Space(Point3 { x: 140.0, y: 0.0, z: 0.0 })).expect("the scene right of the blocks");
    driver.wheel(at, 6.0).expect("the view turned by the wheel");
}

/// The end of the joint in hand let go by the cross after its words on the bar.
fn let_go(driver: &mut Driver, words: &str) {
    let cross = driver.slot_reset(words).unwrap_or_else(|| panic!("the cross of {words:?}"));
    driver.click(cross.center()).expect("an end let go");
    driver.settle().expect("settled");
}

/// The words of an end of the joint reopened on the bar: its letter, and the face of the part it stands on.
fn end_words(driver: &Driver, tag: Key, part: &str) -> String {
    let face = Phrase::new(key!("anchor-face")).with("what", Arg::Text(part.to_owned()));
    let words = Phrase::new(key!("j-anchor-tagged"))
        .with("tag", Arg::Phrase(Box::new(Phrase::new(tag))))
        .with("what", Arg::Phrase(Box::new(face)));
    driver.harness().say(&words)
}

/// The names of the two parts of the fixture, as their rows read.
fn part_names(driver: &Driver) -> Vec<String> {
    let parts = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components().store().iter().filter(|c| c.parent.is_some()).map(|c| c.id).collect::<Vec<_>>()
        })
        .unwrap_or_default();
    parts.into_iter().filter_map(|part| driver.row_words(qymcad_doc::AnyId::Component(part)).ok()).collect()
}

/// THE ENDS OF A JOINT REOPENED ARE DESCRIBED ON THE BAR, as the released bar read "A: face - Block" and "B: face -
/// Block 2" (`anchor_desc`): the rigid joint on the tops of the two blocks reopened - each end reads its letter and the
/// face of its part. Reported behaviour: both read "selected: 1".
#[test]
fn the_ends_of_a_joint_reopened_are_described_on_the_bar() {
    let mut driver = start("asm-joint-ends-said");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    crate::asm_rules::joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[]);
    reopen_joint(&mut driver);
    let names = part_names(&driver);
    let [first, second] = names.as_slice() else { panic!("GUARD: two parts, {names:?}") };
    let ends = [end_words(&driver, key!("j-tag-a"), first), end_words(&driver, key!("j-tag-b"), second)];
    let bar = ToolBar { head: driver.say(key!("jt-joint-btn")) };
    let unsaid: Vec<&String> = ends.iter().filter(|words| !bar.shows(&driver, words)).collect();
    driver.quit();
    assert!(unsaid.is_empty(), "the bar does not say {unsaid:?}");
}

/// AN END OF A JOINT REOPENED PICKED ANEW IS SAID, as the released re-pick said "Anchor A is replaced" and the bar read
/// the new anchor (`joint_edit_repick_apply`, `jt-anchor-replaced`, `anchor_desc`), and an end picked on the part of
/// the other is refused "Both anchors would land on the same part" (`j-same-part`): the rigid joint on the tops of the
/// two blocks, held as they stand so the blocks stay where they are, reopened and the view drawn by the wheel so the
/// first block stands clear of the box; the end B let go by the cross of its words and the side of the first block
/// clicked - refused (the box stands over the anchor A left, its top under the box); the end A let go too and the first block clicked - the plate says A is anchored anew and the bar reads it.
#[test]
fn an_end_of_a_joint_reopened_picked_anew_is_said() {
    let mut driver = start("asm-joint-anchor-replaced");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    crate::asm_rules::joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    reopen_joint(&mut driver);
    let names = part_names(&driver);
    let [first, second] = names.as_slice() else { panic!("GUARD: two parts, {names:?}") };
    let a = end_words(&driver, key!("j-tag-a"), first);
    let b = end_words(&driver, key!("j-tag-b"), second);
    clear_the_first_block(&mut driver);
    let on_first = Aim::Face(Point3 { x: 25.0, y: 0.0, z: 5.0 });
    let_go(&mut driver, &b);
    let before = driver.harness().told_count();
    driver.click_aim(&on_first).expect("the first block for B");
    driver.settle().expect("settled");
    let same = driver.say(key!("j-same-part"));
    let refused = driver.harness().told_since(before).into_iter().any(|told| told.words == same);
    let_go(&mut driver, &a);
    driver.click_aim(&on_first).expect("the first block for A");
    driver.settle().expect("settled");
    let said = plate(&driver);
    let side = Arg::Phrase(Box::new(Phrase::new(key!("j-tag-a"))));
    let words = driver.harness().say(&Phrase::new(key!("jt-anchor-replaced")).with("side", side));
    let bar = ToolBar { head: driver.say(key!("jt-joint-btn")) };
    let read = bar.shows(&driver, &a);
    driver.quit();
    assert!(
        refused && said.contains(&words) && read,
        "B refused {refused}, the plate {said:?}, the bar reads {a:?}: {read}"
    );
}

/// THE AXIS OF AN END OF A JOINT REOPENED PICKED IS SAID in the released words of the axis pick: the rigid joint on the
/// tops of the two blocks, held as they stand, reopened with both ends held and the view drawn by the wheel - a click
/// aims at the axis of an end; the top of the first block clicked, the plate says "The anchor axis now follows the
/// geometry you picked" (`j-axis-set`). Reported behaviour: the pick said nothing.
#[test]
fn the_axis_of_an_end_of_a_joint_reopened_picked_is_said() {
    let mut driver = start("asm-joint-axis-said");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    crate::asm_rules::joint(&mut driver, code!("rigid"), [FIRST_TOP, SECOND_TOP], &[code!("as-built")]);
    reopen_joint(&mut driver);
    clear_the_first_block(&mut driver);
    driver.click_aim(&Aim::Face(Point3 { x: 25.0, y: 20.0, z: 10.0 })).expect("the top of the first block");
    driver.settle().expect("settled");
    let set = plate(&driver).contains(&driver.say(key!("j-axis-set")));
    driver.quit();
    assert!(set, "the axis picked is not said");
}

/// The buttons of the Assembly the released bar laid, in its order: "Create" - new part, new subassembly, insert, the
/// linear and the circular pattern, mirror, section; "Joints" - joint, ground, group, width, tangent, relation.
const RELEASED_BUTTONS: [Key; 13] = [
    key!("cmdname-new-part"),
    key!("cmdname-new-subassembly"),
    key!("cmdname-insert-component"),
    key!("cmdname-comp-pattern-linear"),
    key!("cmdname-comp-pattern-circular"),
    key!("cmdname-mirror-part"),
    key!("cmdname-section"),
    key!("jt-joint-btn"),
    key!("cmdname-ground"),
    key!("cmdname-group"),
    key!("cmdname-width"),
    key!("cmdname-tangent"),
    key!("cmdname-relation"),
];

/// THE BAR OF THE ASSEMBLY HOLDS THE RELEASED BUTTONS IN THE RELEASED ORDER: each of
/// them stands on the bar of tools or in its "More" list, and those on the bar stand top to bottom as the released bar
/// laid them, "Create" before "Joints"; the datums next lays in "Create" too are not counted.
#[test]
fn the_bar_of_the_assembly_holds_the_released_buttons_in_the_released_order() {
    let mut driver = start("asm-bar-buttons");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let names: Vec<String> = RELEASED_BUTTONS.iter().map(|key| driver.say(*key)).collect();
    let BarHolds { laid, missing } = crate::bar_holds(&mut driver, &names);
    driver.quit();
    let in_order: Vec<String> = names.iter().filter(|name| laid.contains(name)).cloned().collect();
    assert!(missing.is_empty(), "neither the bar nor its More list holds {missing:?}");
    assert_eq!(laid, in_order, "the bar of the Assembly lays its buttons out of the released order");
}

/// THE KIND OF A RELATION STANDS FIRST ON ITS BAR, before Reverse, as the released bar laid "Kind [Gear] Rack and
/// pinion Screw Linear | Reverse": the relation taken on two hinges - the caption "Kind" stands left of the switch
/// Reverse. Red before: Reverse stood first, the kind after it.
#[test]
fn the_kind_of_a_relation_stands_first_on_its_bar() {
    let mut driver = start("asm-relation-kind-first");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    let at = |driver: &Driver, words: &str| driver.widgets(words).iter().find_map(|node| node.bounds);
    let kind = at(&driver, &driver.say(key!("j-kind")));
    let reverse = at(&driver, &driver.say(key!("j-relation-reverse")));
    driver.quit();
    let first = kind.zip(reverse).is_some_and(|(kind, reverse)| kind.right() <= reverse.left());
    assert!(first, "the kind {kind:?} and Reverse {reverse:?} on the bar");
}

/// THE BAR OF A GROUP AND OF A WIDTH COUNTS WHAT IS PICKED AND SAYS WHAT IS MISSING, as the released bars laid "Parts
/// picked for the group: 0. Enter to make it, Esc to cancel. | A group needs at least two parts" and "Anchors picked:
/// 0 of three. Enter to apply, Esc to cancel. | Width needs two walls and the part between them": each taken on two
/// blocks with nothing selected - both words stand on the bar. Red before: the count stood nowhere.
#[test]
fn the_bar_of_a_group_and_of_a_width_counts_what_is_picked() {
    let cases = [
        ("group", Phrase::new(key!("j-group-picked")).with("n", Arg::count(0)), key!("j-group-need-two")),
        ("width", Phrase::new(key!("j-width-picked")).with("n", Arg::count(0)), key!("j-width-need-three")),
    ];
    let mut faults = Vec::new();
    for (code, count, missing) in cases {
        let mut driver = start("asm-bar-picked-count");
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        driver.clear_selection().expect("nothing selected");
        let tool = driver.tool("assembly", qymcad_tool::Code::new(code).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.settle().expect("settled");
        let drawn = crate::sketch::words_drawn(&driver);
        let said = |phrase: &Phrase| drawn.iter().any(|words| words.contains(&driver.harness().say(phrase)));
        let counted = said(&count);
        let asked = said(&Phrase::new(missing));
        driver.quit();
        if !counted || !asked {
            faults.push(format!("{code}: the count {counted}, what is missing {asked}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
