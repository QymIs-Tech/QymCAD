//! THE ASSEMBLY'S TOOLS OF PICKS driven through the window and read against the released program: a pick clicked
//! again, what Apply asks for; the section of the view, the assembly's and the part's, put away by its command; and a
//! drag over a part with a tool of faces in hand turning the view and moving no part.

use qymcad_harness::{Driver, Fixture, Parameter, Place, Setup};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_tool::{Aim, Code, SlotKey, code};

use crate::assembly::SECOND_TOP;
use crate::start;

mod glyphs;

/// The top of the first block of the fixture, and of the second, 60 along X.
const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// A click on the top of the first block, the frames calmed after it so the next click is no double click.
fn click_top(driver: &mut Driver) {
    driver.click_aim(&Aim::Face(TOP)).expect("the top clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
}

/// An assembly tool and the slot its first pick goes to.
struct Again {
    tool: Code,
    slot: &'static str,
}

/// A FACE OF A PART CLICKED AGAIN IS LET GO BY THE TOOLS OF PICKS, as released: the group takes a part and lets it go
/// (`group_pick_click`), the width and the tangent let go the face picked a second time (`width_pick_click`,
/// `tangent_pick_click`: the same face by its index let go), the joint lets anchor A go (`joint_pick_anchor_click`:
/// the same place again). Red before for the joint: the second click was refused as a pick on the same part and
/// anchor A stayed.
#[test]
fn a_face_of_a_part_clicked_again_is_let_go_by_the_tools_of_picks() {
    let rows = [
        Again { tool: code!("group"), slot: "parts" },
        Again { tool: code!("width"), slot: "walls" },
        Again { tool: code!("tangent"), slot: "first" },
        Again { tool: code!("joint"), slot: "first" },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("asm-again-{}", row.tool));
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        let tool = driver.tool("assembly", row.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        click_top(&mut driver);
        let first = driver.held_count(row.slot);
        click_top(&mut driver);
        let second = driver.held_count(row.slot);
        let said: Vec<String> =
            driver.harness().told().into_iter().filter(|t| t.tone == Tone::Refusal).map(|t| t.words).collect();
        if (first, second) != (1, 0) {
            faults.push(format!("{}: {first} then {second}; refused {said:?}", row.tool));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A GROUP OF ONE PART IS REFUSED, as released (`group_pick_confirm`: "A group needs at least two parts: there is
/// nothing to hold one part to."), the tool kept and nothing made. Coverage of an equal behaviour.
#[test]
fn a_group_of_one_part_is_refused() {
    let mut driver = start("asm-group-one");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let group = driver.tool("assembly", code!("group")).expect("the group");
    driver.take(&group).expect("taken");
    click_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let said = driver.harness().told().into_iter().filter(|t| t.tone == Tone::Refusal).map(|t| t.words).next_back();
    let expected = driver.say(key!("j-group-need-two"));
    let kept = driver.tool_in_hand().is_some();
    driver.quit();
    assert_eq!((said, kept), (Some(expected), true), "a group of one part");
}

/// APPLY IN THE BOX OF A JOINT PUTS THE JOINT DOWN, the joint made: the released Apply in the box of a joint left
/// nothing in hand (`AfterApply::Select`). Reported behaviour: after Enter the joint made stood reopened in hand, and
/// every Enter reopened it again.
#[test]
fn apply_in_the_box_of_a_joint_puts_it_down() {
    let mut driver = start("asm-joint-apply");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let joint = driver.tool("assembly", code!("joint")).expect("the joint");
    driver.take(&joint).expect("taken");
    click_top(&mut driver);
    driver.click_aim(&Aim::Face(Point3 { x: 80.0, y: 15.0, z: 10.0 })).expect("the top of the second block");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = driver.harness().read(|read| read.doc().joints().len()).unwrap_or(0);
    let hand = driver.tool_in_hand();
    // the joint is left selected, its anchors are not: the released Apply left `Sel::Joint`, and a connector of the joint
    // left selected was taken by the next joint tool as its first anchor and refused as one another joint holds
    let joint_ids: Vec<qymcad_doc::ItemRef> = driver
        .harness()
        .read(|read| {
            read.doc().joints().iter().map(|j| qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Joint(j.id))).collect()
        })
        .unwrap_or_default();
    let selected: Vec<qymcad_doc::ItemRef> = driver
        .harness()
        .read(|read| read.selection().items().iter().map(|picked| picked.item).collect())
        .unwrap_or_default();
    driver.quit();
    assert_eq!((made, hand), (1, None), "a joint applied");
    assert_eq!(selected, joint_ids, "what a joint applied leaves selected");
}

/// THE PATTERN OF COMPONENTS AND THE MIRROR OF A PART ARE PUT DOWN BY APPLY, AND THE PATTERN OPENS AGAIN AT ITS
/// DEFAULTS, as the released ones were (`PlaneTools::put_down`: the part and the plane let go;
/// `put_down_comp_array`: the pattern set back to its defaults): the block picked, the pattern taken, its count typed 5
/// and applied, nothing is in hand, and the pattern taken again reads the count it opened with; on a fresh block
/// picked, the mirror taken, the block's front clicked and applied, nothing is in hand and a part is added.
#[test]
fn the_pattern_and_the_mirror_of_parts_are_put_down_by_apply() {
    let mut driver = start("asm-pattern-mirror-down");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block picked");
    let pattern = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    driver.take(&pattern).expect("the pattern taken with the block picked");
    let opened = driver.field_text("count");
    let count = qymcad_tool::FieldKey::new("count").expect("a field key");
    driver.type_field(&count, "5").expect("the count typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after_pattern = driver.tool_in_hand();
    driver.take(&pattern).expect("the pattern taken again");
    let again = driver.field_text("count");
    driver.put_down().expect("put down");
    driver.quit();
    let mut driver = start("asm-mirror-down");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block picked");
    let parts = |driver: &Driver| driver.harness().read(|read| read.doc().components().store().len()).unwrap_or(0);
    let before_mirror = parts(&driver);
    let mirror = driver.tool("assembly", code!("mirror-part")).expect("the mirror of a part");
    driver.take(&mirror).expect("the mirror taken with the block picked");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })).expect("the front of the block: the plane");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after_mirror = driver.tool_in_hand();
    let after_parts = parts(&driver);
    driver.quit();
    assert_eq!(after_pattern, None, "5.2.106: the pattern applied stays in hand");
    assert_eq!(again, opened, "5.2.106: the pattern taken again reads the count {again:?}, it opened with {opened:?}");
    assert_eq!(after_mirror, None, "5.2.105: the mirror applied stays in hand");
    assert!(after_parts > before_mirror, "5.2.105: the mirror made no part: {before_mirror} -> {after_parts}");
}

/// A workbench's section of the view and the block it is tried on.
struct SectionOf {
    bench: &'static str,
    fixture: Fixture,
}

/// What the window shows after a press of the section's command: the tool in hand, the plane of the section shown, how
/// many times "Section is off" was said in the tone of information.
#[derive(Debug, PartialEq)]
struct SectionSeen {
    in_hand: Option<qymcad_tool::ToolId>,
    shown: Option<qymcad_math::Plane>,
    offs: usize,
}

/// The section's command pressed through its button, the frames calmed.
fn press(driver: &mut Driver, command: &qymcad_tool::CommandId) -> SectionSeen {
    driver.run_command(command).expect("the section's command pressed");
    driver.settle().expect("settled");
    driver.calm_frames();
    seen(driver)
}

fn seen(driver: &mut Driver) -> SectionSeen {
    let shown = driver.view().ok().and_then(|view| view.scene.section()).map(|section| section.plane);
    let off = driver.say(key!("tb-section-off"));
    let offs = driver.harness().told().into_iter().filter(|told| told.tone == Tone::Info && told.words == off).count();
    SectionSeen { in_hand: driver.tool_in_hand(), shown, offs }
}

/// THE SECTION'S COMMAND PRESSED AGAIN PUTS THE SECTION AWAY, in the assembly and in the part alike, as the released
/// `toggle_section` did: the first press stands the tool in hand asking "Section: click a plane ..." (5.3.64); pressed
/// again while it picks, while it shows the top of the block, and after Enter left the section on with nothing in
/// hand, the press takes the tool down, gives the view back whole and says "Section is off" (5.3.65); one more press
/// takes the tool again; the top clicked again lets the plane go (`section_pick_click`); picked once more, "Flip" turns
/// the section to face down (`section_flip`); the first Esc lets the plane go (the one Esc ladder), the second puts
/// the tool down saying "Section is off" (`PlaneTools::cancel`).
#[test]
fn the_section_pressed_again_is_put_away_in_either_workbench() {
    let rows = [
        SectionOf { bench: "assembly", fixture: Fixture::BlockInAssembly },
        SectionOf { bench: "part", fixture: Fixture::Block },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("section-again-{}", row.bench));
        row.fixture.build(&mut driver).expect("the fixture");
        let id = driver.tool(row.bench, code!("section")).expect("the section");
        let command = driver
            .harness()
            .commands()
            .into_iter()
            .find(|found| matches!(&found.runs, qymcad_tool::Runs::Tool(run) if run.tool == id))
            .expect("the section's command")
            .command;
        let put_away = |offs: usize| SectionSeen { in_hand: None, shown: None, offs };
        let taken = press(&mut driver, &command);
        let asks = driver.harness().held(|tool| match tool.gate() {
            qymcad_tool::Gate::Waiting(notice) => Some(notice.phrase),
            qymcad_tool::Gate::Open
            | qymcad_tool::Gate::Checking
            | qymcad_tool::Gate::Refused(_)
            | qymcad_tool::Gate::Applying => None,
        });
        let asks = asks.flatten().map(|phrase| driver.harness().say(&phrase));
        if taken.in_hand.is_none() || asks != Some(driver.say(key!("tb-section-pick"))) {
            faults.push(format!("{}: 5.3.64 the first press: {taken:?}, asking {asks:?}", row.bench));
        }
        let picking = press(&mut driver, &command);
        if picking != put_away(1) {
            faults.push(format!("{}: 5.3.65 pressed again while picking: {picking:?}", row.bench));
        }
        let _taken = press(&mut driver, &command);
        click_top(&mut driver);
        let on = seen(&mut driver);
        let showing = press(&mut driver, &command);
        if on.shown.is_none() || showing != put_away(2) {
            faults.push(format!("{}: 5.3.65 on the top {on:?}, pressed again {showing:?}", row.bench));
        }
        let _taken = press(&mut driver, &command);
        click_top(&mut driver);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let left = seen(&mut driver);
        let after_enter = press(&mut driver, &command);
        if left.in_hand.is_some() || left.shown.is_none() || after_enter != put_away(3) {
            faults.push(format!("{}: 5.3.65 after Enter {left:?}, pressed again {after_enter:?}", row.bench));
        }
        let again = press(&mut driver, &command);
        if again.in_hand.is_none() || again.shown.is_some() || again.offs != 3 {
            faults.push(format!("{}: put away and pressed once more: {again:?}", row.bench));
        }
        click_top(&mut driver);
        click_top(&mut driver);
        let let_go = seen(&mut driver);
        if let_go.in_hand.is_none() || let_go.shown.is_some() {
            faults.push(format!("{}: 5.2.98 the top clicked again: {let_go:?}", row.bench));
        }
        click_top(&mut driver);
        driver.click_aim(&Aim::Press(qymcad_tool::PressKey::of(code!("flip")))).expect("Flip pressed");
        driver.settle().expect("settled");
        let facing =
            driver.view().ok().and_then(|view| view.scene.section()).map(|section| section.plane.normal.get().z);
        if !facing.is_some_and(|z| z < -0.99) {
            faults.push(format!("{}: 5.3.64 Flip pressed: the section faces {facing:?} along Z", row.bench));
        }
        let mut escaped = Vec::new();
        for _ in 0..2 {
            driver.escape().expect("Esc");
            driver.settle().expect("settled");
            escaped.push(seen(&mut driver));
        }
        let ladder = [SectionSeen { in_hand: Some(id.clone()), shown: None, offs: 3 }, put_away(4)];
        if escaped != ladder {
            faults.push(format!("{}: Esc twice after Flip: {escaped:?}", row.bench));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the window shows of a section left on, by the keys of the words shown: its Flip, its Close, an Apply with them,
/// the offset of its box.
fn left_on(driver: &mut Driver) -> Vec<&'static str> {
    driver.calm_frames();
    let keys = [key!("sec-flip-btn"), key!("cmd-close-esc"), key!("cmd-apply-enter"), key!("sec-offset")];
    keys.into_iter().filter(|key| !driver.widgets(&driver.say(*key)).is_empty()).map(Key::as_str).collect()
}

/// THE SECTION ENTER LEFT ON KEEPS ITS BAR AND ITS BOX, in either workbench, as the released window did: with nothing in hand the bar holds the
/// section's Flip and "Close (Esc)" alone, the box its offset and tilts ending in "Close (Esc)"; Flip turns the section
/// over; Esc and a click on the model leave it on (a part clicked in an assembly is grabbed); another tool taken shows its own bar and, put down, gives the
/// section's back; a new document leaves it on; Close turns it off saying "Section is off". A section being placed is
/// put down by a new document.
#[test]
fn the_section_left_on_after_enter_keeps_its_bar_and_box_until_closed() {
    let rows = [
        SectionOf { bench: "assembly", fixture: Fixture::BlockInAssembly },
        SectionOf { bench: "part", fixture: Fixture::Block },
    ];
    let mut faults = Vec::new();
    let standing = vec!["sec-flip-btn", "cmd-close-esc", "sec-offset"];
    let gone: Vec<&str> = Vec::new();
    for row in rows {
        let mut driver = start(&format!("section-left-on-{}", row.bench));
        row.fixture.build(&mut driver).expect("the fixture");
        let id = driver.tool(row.bench, code!("section")).expect("the section");
        driver.take(&id).expect("the section taken");
        click_top(&mut driver);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let after = seen(&mut driver);
        let bar = left_on(&mut driver);
        if after.in_hand.is_some() || after.shown.is_none() || bar != standing {
            faults.push(format!("{}: after Enter {after:?}, {bar:?}", row.bench));
        }
        driver.press(key!("sec-flip-btn")).expect("Flip pressed");
        driver.settle().expect("settled");
        let facing = seen(&mut driver).shown.map(|plane| plane.normal.get().z);
        if !facing.is_some_and(|z| z < -0.99) {
            faults.push(format!("{}: Flip pressed after Enter: the section faces {facing:?} along Z", row.bench));
        }
        driver.escape().expect("Esc");
        driver.settle().expect("settled");
        click_top(&mut driver);
        // the part clicked in an assembly, the body in a part, is grabbed by its gizmo, a tool of its own: put down, the
        // section stands
        let grabbed = driver.tool_in_hand();
        driver.put_down().expect("the grab put down");
        driver.settle().expect("settled");
        let clicked = seen(&mut driver);
        let bar = left_on(&mut driver);
        let grab = if row.bench == "assembly" { code!("gizmo") } else { code!("gizmo-step") };
        if grabbed.is_some_and(|tool| tool.tool != grab) || clicked.shown.is_none() || bar != standing {
            faults.push(format!("{}: Esc and a click on the top: {clicked:?}, {bar:?}", row.bench));
        }
        let other = driver.tool(row.bench, code!("ground")).or_else(|_| driver.tool(row.bench, code!("fillet")));
        let other = other.expect("another tool of the workbench");
        driver.take(&other).expect("another tool taken");
        driver.settle().expect("settled");
        let over = left_on(&mut driver);
        driver.put_down().expect("the other tool put down");
        driver.settle().expect("settled");
        let back = left_on(&mut driver);
        if over.contains(&"sec-flip-btn") || back != standing || seen(&mut driver).shown.is_none() {
            faults.push(format!("{}: another tool over it {over:?}, put down {back:?}", row.bench));
        }
        driver.new_document(qymcad_harness::NewDoc::Part).expect("a new document");
        driver.settle().expect("settled");
        let fresh = seen(&mut driver);
        let bar = left_on(&mut driver);
        if fresh.shown.is_none() || bar != standing {
            faults.push(format!("{}: a new document over it: {fresh:?}, {bar:?}", row.bench));
        }
        driver.press(key!("cmd-close-esc")).expect("Close pressed");
        driver.settle().expect("settled");
        let closed = seen(&mut driver);
        let bar = left_on(&mut driver);
        if closed.shown.is_some() || closed.in_hand.is_some() || closed.offs != 1 || bar != gone {
            faults.push(format!("{}: Close pressed: {closed:?}, {bar:?}", row.bench));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The front of the block of the fixture of a block and a shaft, its top, and the round face of the shaft.
const BLOCK_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };
/// The round face of the shaft of that fixture.
const SHAFT_SIDE: Point3 = Point3 { x: 70.0, y: 10.0, z: 5.0 };

/// The values the slot `slot` of the tool in hand holds.
pub(crate) fn values(driver: &Driver, slot: &str) -> Vec<qymcad_tool::SlotValue> {
    let key = SlotKey::new(slot).expect("a slot key");
    driver.harness().held(|tool| tool.state.values(&key).to_vec()).unwrap_or_default()
}

/// A click on `at`, the frames calmed after it.
fn click_face(driver: &mut Driver, at: Point3) {
    driver.click_aim(&Aim::Face(at)).expect("a face clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
}

/// THE TANGENT WITH ITS TWO FACES TAKES NO THIRD: the front of the block and the round face of the shaft picked, a
/// click on the top of the block changes neither pick and says nothing, as the released tangent waited for Apply or Esc
/// and a further click added nothing (`tangent_pick_click`).
#[test]
fn the_tangent_with_its_two_faces_takes_no_third() {
    let mut driver = start("asm-tangent-third");
    Fixture::BlockAndShaftInAssembly.build(&mut driver).expect("the block and the shaft");
    let tool = driver.tool("assembly", code!("tangent")).expect("the tangent");
    driver.take(&tool).expect("taken");
    click_face(&mut driver, BLOCK_FRONT);
    click_face(&mut driver, SHAFT_SIDE);
    let two = (values(&driver, "first"), values(&driver, "second"));
    let said = driver.harness().told_count();
    click_face(&mut driver, TOP);
    let after = (values(&driver, "first"), values(&driver, "second"));
    let told: Vec<String> = driver.harness().words_since(said);
    driver.quit();
    assert_eq!((two.0.len(), two.1.len()), (1, 1), "the two faces picked");
    assert_eq!(after, two, "a third click changed the picks; said {told:?}");
    assert!(told.is_empty(), "a third click said {told:?}");
}

/// The rows of the list of joints of the fixtures of hinges, as the relation's contract names them.
pub(crate) const FIRST_HINGE: &str = "Revolute 1";
/// The second hinge.
pub(crate) const SECOND_HINGE: &str = "Revolute 2";

/// A row of the list of joints clicked by its words, the frames calmed after it.
fn click_row(driver: &mut Driver, row: &str) {
    driver.click_aim(&Aim::Named(row.to_owned())).expect("a row clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
}

/// The last words said in the tone of information.
fn last_info(driver: &Driver) -> Option<String> {
    driver.harness().told().into_iter().filter(|t| t.tone == Tone::Info).map(|t| t.words).next_back()
}

/// THE RELATION TAKES THE JOINT PICKED IN THE LIST BEFORE IT, COUNTS ITS PICKS AND LETS ONE GO CLICKED AGAIN, as the
/// released relation (`start_relation_pick_armed`, `relation_pick_click`): taken with nothing picked it says "Relation
/// tool: click the mates in the list, then press Enter."; the first hinge picked in the list, the relation taken holds it
/// first, a gear at a ratio of 1, and says "Mates picked: 1 of 2"; the second hinge's row clicked is its second ("2 of
/// 2"); the first hinge's row clicked again lets it go and is not taken as the second as well.
#[test]
fn the_relation_takes_the_joint_picked_before_and_lets_one_go_clicked_again() {
    let mut driver = start("asm-relation-before");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.clear_selection().expect("nothing selected");
    driver.take(&tool).expect("taken with nothing picked");
    driver.settle().expect("settled");
    let fresh = last_info(&driver);
    driver.select(&[Aim::Named(FIRST_HINGE.to_owned())]).expect("the first hinge picked in the list");
    driver.settle().expect("settled");
    driver.calm_frames();
    driver.take(&tool).expect("taken with the first hinge picked");
    driver.settle().expect("settled");
    let before = (values(&driver, "first").len(), values(&driver, "second").len());
    let one = last_info(&driver);
    let kind = driver.harness().held(|held| {
        let group = held.spec.modes.iter().find(|group| group.key == qymcad_tool::ModeKey::of(code!("kind")))?;
        Some(held.chosen(group).clone())
    });
    let ratio = driver
        .harness()
        .held(|held| {
            held.state.entry(&qymcad_tool::FieldKey::new("ratio").expect("a field key")).map(|e| e.text.clone())
        })
        .flatten();
    click_row(&mut driver, SECOND_HINGE);
    let two = last_info(&driver);
    let both = (values(&driver, "first"), values(&driver, "second"));
    click_row(&mut driver, FIRST_HINGE);
    let after = (values(&driver, "first"), values(&driver, "second"));
    let words = |driver: &Driver, n: i64| {
        let phrase = Phrase::new(key!("j-relation-picked")).with("n", Arg::Count(n)).with("need", Arg::Count(2));
        driver.harness().say(&phrase)
    };
    let (one_of, two_of) = (words(&driver, 1), words(&driver, 2));
    let pick = driver.say(key!("j-relation-pick"));
    driver.quit();
    assert_eq!(fresh, Some(pick), "a fresh take says");
    assert_eq!(before, (1, 0), "the hinge picked before is the first");
    assert_eq!(kind.flatten(), Some(qymcad_tool::ChoiceKey::of(code!("gear"))), "the kind of a fresh take");
    assert_eq!(ratio.as_deref(), Some("1"), "the ratio of a fresh take");
    assert_eq!(one, Some(one_of), "one picked says");
    assert_eq!(two, Some(two_of), "two picked says");
    assert_eq!((both.0.len(), both.1.len()), (1, 1), "the two hinges held");
    assert_eq!(after, (Vec::new(), both.1), "the first hinge clicked again is let go, the second kept");
}

/// THE RELATION REFUSES AT ITS CLICK A JOINT WITH NO FREEDOM OF THE MOTION ITS PICK TIES, as the released relation
/// (`relation_pick_click`): a linear relation, the hinge's row clicked is refused "This mate has no free travel" and
/// not taken.
#[test]
fn the_relation_refuses_at_its_click_a_joint_with_no_freedom_of_its_motion() {
    let mut driver = start("asm-relation-travel");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.clear_selection().expect("nothing selected");
    driver.take(&tool).expect("taken");
    let linear = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("kind")),
        choice: qymcad_tool::ChoiceKey::of(code!("linear")),
    };
    driver.set_mode(&linear).expect("the linear kind");
    click_row(&mut driver, FIRST_HINGE);
    let held = (values(&driver, "first").len(), values(&driver, "second").len());
    let refused: Vec<String> =
        driver.harness().told().into_iter().filter(|t| t.tone == Tone::Refusal).map(|t| t.words).collect();
    let words = driver.say(key!("j-relation-need-travel"));
    driver.quit();
    assert_eq!(held, (0, 0), "the hinge not taken");
    assert_eq!(refused.last(), Some(&words), "the hinge's click refused; said {refused:?}");
}

/// THE JOINT BY ORIGINS STANDS ITS CONNECTORS AT THE ORIGINS OF THE PARTS CLICKED, as the released "By origins"
/// (`joint_pick_origin_click`: any click on a body is the origin of its part): the switch on, the tops of the two blocks
/// clicked, Enter makes one joint whose two connectors stand at the origins of their parts.
#[test]
fn the_joint_by_origins_stands_its_connectors_at_the_origins_of_the_parts() {
    let mut driver = start("asm-joint-origins");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let tool = driver.tool("assembly", code!("joint")).expect("the joint");
    driver.take(&tool).expect("taken");
    let on = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("by-origin")), is: qymcad_tool::Lit::On };
    driver.set_switch(&on).expect("by origins");
    click_face(&mut driver, TOP);
    click_face(&mut driver, Point3 { x: 80.0, y: 15.0, z: 10.0 });
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let anchors: Vec<qymcad_doc::ConnectorAnchor> = driver
        .harness()
        .read(|read| read.doc().connectors().iter().map(|c| c.anchor.clone()).collect())
        .unwrap_or_default();
    let joints = driver.harness().read(|read| read.doc().joints().iter().count());
    driver.quit();
    assert_eq!(joints, Some(1), "one joint made");
    assert_eq!(anchors, vec![qymcad_doc::ConnectorAnchor::Origin; 2], "the connectors' anchors");
}

/// THE KIND OF A RELATION CHOSEN LETS THE JOINTS PICKED GO, as the released relation (`RelationPick::set`: the joints
/// picked were of the sort the kind before tied): a gear holding the first hinge keeps it with the gear chosen again,
/// and the kind changed to a screw holds no joint; the ratio typed stays. Red before: the hinge stayed picked for the
/// screw.
#[test]
fn the_kind_of_a_relation_chosen_lets_the_joints_picked_go() {
    let mut driver = start("asm-relation-kind");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.clear_selection().expect("nothing selected");
    driver.take(&tool).expect("taken");
    click_row(&mut driver, FIRST_HINGE);
    let ratio = qymcad_tool::FieldKey::new("ratio").expect("a field key");
    driver.type_field(&ratio, "3").expect("the ratio typed");
    let gear = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("kind")),
        choice: qymcad_tool::ChoiceKey::of(code!("gear")),
    };
    driver.set_mode(&gear).expect("the gear chosen again");
    let before = values(&driver, "first").len();
    let screw = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("kind")),
        choice: qymcad_tool::ChoiceKey::of(code!("screw")),
    };
    driver.set_mode(&screw).expect("the screw kind");
    let after = values(&driver, "first").len() + values(&driver, "second").len();
    let typed = driver.harness().held(|held| held.state.entry(&ratio).map(|entry| entry.text.clone())).flatten();
    driver.quit();
    assert_eq!(before, 1, "the gear held the first hinge");
    assert_eq!(after, 0, "the screw holds a joint of the gear");
    assert_eq!(typed.as_deref(), Some("3"), "the ratio typed stays");
}

/// What a second anchor of a new joint came to: the picks held after it, and what was said on the status line in the
/// tone of information and of a refusal.
#[derive(Debug, PartialEq)]
struct SecondAnchor {
    first: usize,
    second: usize,
    informed: Vec<String>,
    refused: Vec<String>,
}

/// A new joint taken, `first` picked, then `second`.
fn second_anchor(driver: &mut Driver, first: &Aim, second: Point3) -> SecondAnchor {
    let tool = driver.tool("assembly", code!("joint")).expect("the joint");
    driver.take(&tool).expect("taken");
    driver.click_aim(first).expect("the first anchor");
    driver.settle().expect("settled");
    driver.calm_frames();
    let said = driver.harness().told_count();
    click_face(driver, second);
    let told = driver.harness().told_since(said);
    let in_tone = |tone: Tone| told.iter().filter(|t| t.tone == tone).map(|t| t.words.clone()).collect();
    SecondAnchor {
        first: driver.held_count("first"),
        second: driver.held_count("second"),
        informed: in_tone(Tone::Info),
        refused: in_tone(Tone::Refusal),
    }
}

/// A SECOND ANCHOR OF A NEW JOINT ON THE PART OF THE FIRST waits for the other part, said once on the status line as
/// information, and anchor A stays, as the released click (`joint_pick_anchor_click`: "Pick an anchor on the other
/// part"). Red before: the words were said as a refusal.
#[test]
fn a_second_anchor_on_the_part_of_the_first_waits_for_the_other_part() {
    let mut driver = start("asm-joint-same-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let same_part = second_anchor(&mut driver, &Aim::Face(TOP), BLOCK_FRONT);
    let other_part = driver.say(key!("j-pick-other-part"));
    driver.quit();
    let waits = SecondAnchor { first: 1, second: 0, informed: vec![other_part], refused: Vec::new() };
    assert_eq!(same_part, waits, "a second anchor on the part of the first");
}

/// A SECOND ANCHOR OF A NEW JOINT ON ANOTHER PART OF THE SUBASSEMBLY OF THE FIRST, the joint made from the assembly
/// above it, is refused in the released words and anchor A stays (`joint_pick_anchor_click`: "Both parts are in the
/// same sub-assembly - step into its context to join them"). Red before: it was refused as a pick on the same part.
#[test]
fn a_second_anchor_in_the_subassembly_of_the_first_is_refused() {
    let mut driver = start("asm-joint-same-subassembly");
    let setup = Setup { place: Place::Subassembly, parameter: Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a subassembly");
    driver.finish_open().expect("back in the assembly above");
    let seen = second_anchor(&mut driver, &Aim::Face(TOP), SECOND_TOP);
    let refused = driver.say(key!("j-same-subassembly"));
    driver.quit();
    let wanted = SecondAnchor { first: 1, second: 0, informed: Vec::new(), refused: vec![refused] };
    assert_eq!(seen, wanted, "a second anchor in the subassembly of the first");
}

/// A SECOND ANCHOR OF A NEW JOINT ON THE PART UNDER A CONNECTOR PICKED BY ITS ROW waits for the other part, as on the
/// part of a first anchor picked on geometry, though the connector, made from the assembly above, is owned by the
/// subassembly holding that part.
#[test]
fn a_second_anchor_on_the_part_under_a_connector_of_a_subassembly_waits_for_the_other_part() {
    let mut driver = start("asm-joint-connector-part");
    let setup = Setup { place: Place::Subassembly, parameter: Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a subassembly");
    driver.finish_open().expect("back in the assembly above");
    driver.press(key!("j-conn-new")).expect("a connector of its own");
    driver.click_aim(&Aim::Face(TOP)).expect("its anchor on the top of the first block");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let connector = driver
        .harness()
        .read(|read| read.doc().connectors().iter().next().map(|c| qymcad_doc::AnyId::Connector(c.id)))
        .flatten()
        .expect("the connector made");
    let row = driver.row_words(connector).expect("its row");
    let seen = second_anchor(&mut driver, &Aim::Named(row), BLOCK_FRONT);
    let other_part = driver.say(key!("j-pick-other-part"));
    driver.quit();
    let waits = SecondAnchor { first: 1, second: 0, informed: vec![other_part], refused: Vec::new() };
    assert_eq!(seen, waits, "a second anchor on the part under the connector");
}

/// Whether the row named `row` stands lit, by the first widget of the window that reports a toggle and whose words
/// are that name, alone or followed by more words.
fn row_lit(driver: &Driver, row: &str) -> Option<qymcad_settings::Switched> {
    let named = |label: &str| label == row || label.starts_with(&format!("{row} "));
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref().is_some_and(named))
        .find_map(|node| node.ticked)
}

/// THE JOINTS THE RELATION TOOK STAND LIT IN THE LIST, as the released list of joints lit the joints the relation had
/// picked (`in_relation`): nothing selected, the relation taken and the first hinge clicked in the list - its row
/// stands lit and the second hinge's does not. Red before: the row of a joint the tool held stood plain.
#[test]
fn the_joints_the_relation_took_stand_lit_in_the_list() {
    let mut driver = start("asm-relation-lit");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    click_row(&mut driver, FIRST_HINGE);
    let held = values(&driver, "first").len();
    let first = row_lit(&driver, FIRST_HINGE);
    let second = row_lit(&driver, SECOND_HINGE);
    driver.quit();
    assert_eq!(held, 1, "the relation took no joint from the list");
    assert_eq!(first, Some(qymcad_settings::Switched::On), "the row of the joint taken");
    assert_eq!(second, Some(qymcad_settings::Switched::Off), "the row of the joint not taken");
}

/// A STEP OF THE GIZMO TO WHERE THE PART STANDS IS REFUSED AT ITS FIELD: the block of an assembly clicked, its gizmo
/// in hand, "Move X" reading where the block stands; Enter with nothing typed waits for a number and writes nothing; 5
/// typed into "Move X" and then the number it read, Enter is refused as standing there already
/// (`cmd-gizmo-stands-there`) and writes nothing. Reported behaviour: the number typed back was asked for again as if
/// nothing had been typed.
#[test]
fn a_step_of_the_gizmo_to_where_the_part_stands_is_refused_at_its_field() {
    let mut driver = start("gizmo-stands");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block");
    click_top(&mut driver);
    let steps = crate::undo_steps(&driver);
    let before = driver.harness().told_count();
    driver.enter().expect("Enter with nothing typed");
    driver.settle().expect("settled");
    let there = driver.say(key!("cmd-gizmo-stands-there"));
    let untyped: Vec<String> = driver.harness().words_since(before);
    let move_x = Arg::Phrase(Box::new(Phrase::new(key!("f-move-x"))));
    let wants = driver.harness().say(&Phrase::new(key!("tool-wants-value")).with("field", move_x));
    let refused_untyped = untyped.iter().any(|words| words.contains(&there)) || !untyped.contains(&wants);
    let caption = driver.say(key!("f-move-x"));
    let node = driver.field_at_geometry(&caption).expect("the field Move X");
    let read = node.value.clone().expect("Move X reads where the block stands");
    let field = node.bounds.expect("the field Move X on screen");
    driver.click(field.center()).expect("the field takes the keyboard");
    driver.replace_text("5").expect("5 typed");
    driver.settle().expect("settled");
    driver.replace_text(&read).expect("the number it read typed back");
    driver.settle().expect("settled");
    let before = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(before);
    let written = crate::undo_steps(&driver) != steps;
    driver.quit();
    assert!(
        !refused_untyped && !written && told.iter().any(|words| words.contains(&there)),
        "nothing typed refused {refused_untyped}, written {written}, told after {read} {told:?}"
    );
}

/// A DRAG OVER A PART WITH A TOOL OF FACES IN HAND TURNS THE VIEW AND MOVES NO PART: with the joint and with the
/// connector in hand, a drag of the left button from the top of the second block turns the camera, leaves the
/// document as it was and the tool in hand.
#[test]
fn a_drag_over_a_part_with_a_tool_of_faces_turns_the_view_and_moves_no_part() {
    let mut faults = Vec::new();
    for tool in [code!("joint"), code!("connector")] {
        let mut driver = start("drag-with-a-tool-of-faces");
        Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
        let taken = driver.tool("assembly", tool.clone()).expect("the tool");
        // taken as its contract says a person takes it: the connector by its button of the panel of joints
        let by = driver.harness().contracts().into_iter().find(|contract| contract.tool == taken).map(|c| c.taken);
        match by {
            Some(qymcad_tool::TakenBy::Panel(words)) => driver.take_by_panel(&taken, &words),
            Some(_) | None => driver.take(&taken),
        }
        .expect("taken");
        let before = driver.harness().read(|read| read.head().key);
        let camera = driver.view().expect("the view").camera;
        let from = driver.aim(&Aim::Face(SECOND_TOP)).expect("the top of the second block is seen");
        let path = qymcad_harness::DragPath {
            from,
            to: from + egui::vec2(120.0, 40.0),
            button: qymcad_harness::Button::Primary,
            steps: None,
        };
        driver.drag(&path).expect("the drag");
        let now = driver.view().expect("the view").camera;
        let turned = now.orbit != camera.orbit || now.target != camera.target;
        let kept = driver.harness().read(|read| read.head().key) == before;
        let held = driver.tool_in_hand() == Some(taken);
        driver.quit();
        if !turned || !kept || !held {
            faults.push(format!("{}: turned {turned}, document kept {kept}, tool in hand {held}", tool.as_str()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The faces of the anchors the tool in hand lights: in the colour of what is added or of a preview.
fn anchors_lit(driver: &mut Driver) -> usize {
    crate::held_overlays(driver)
        .iter()
        .filter(|item| {
            matches!(
                item,
                qymcad_raster::Overlay::Faces {
                    role: qymcad_raster::OverlayRole::Add | qymcad_raster::OverlayRole::Preview,
                    ..
                }
            )
        })
        .count()
}

/// THE RELATION LIGHTS THE ANCHORS OF THE JOINT IT HOLDS: the relation taken with nothing picked lights no face; the
/// first hinge's row clicked, the faces its two ends stand on are lit, A in the green of what is added and B in the
/// blue of a preview, as the joint tool lights them, so the person sees which mate was taken. Reported behaviour: a
/// mate picked for a relation showed nothing in the view.
#[test]
fn the_relation_lights_the_anchors_of_the_joint_it_holds() {
    let mut driver = start("asm-relation-anchors");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let tool = driver.tool("assembly", code!("relation")).expect("the relation");
    driver.clear_selection().expect("nothing selected");
    driver.take(&tool).expect("taken with nothing picked");
    driver.settle().expect("settled");
    driver.calm_frames();
    let fresh = anchors_lit(&mut driver);
    click_row(&mut driver, FIRST_HINGE);
    let held = anchors_lit(&mut driver);
    driver.quit();
    assert_eq!(fresh, 0, "GUARD: nothing held, nothing lit");
    assert_eq!(held, 2, "the two ends of the hinge held are lit");
}

/// A SECTION OF ANOTHER WORKBENCH LEFT ON GIVES WAY TO THIS ONE'S SECTION AT ONE PRESS: the block's section left on in
/// the Part after Enter, then a new assembly holding a block - the Section of the Assembly pressed once is in hand,
/// not taken for the press that puts the Part's section away, and the Part's cut is off the view at once and stays off
/// once the new section is let go with no plane picked. Reported behaviour: the Section of the Assembly pressed after
/// the Part's left on was not taken.
#[test]
fn a_section_of_another_workbench_left_on_gives_way_to_this_ones_section_at_one_press() {
    let mut driver = start("section-of-another-bench");
    Fixture::Block.build(&mut driver).expect("the block");
    let part = driver.tool("part", code!("section")).expect("the section of the part");
    driver.take(&part).expect("the section of the part taken");
    click_top(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    Fixture::BlockInAssembly.build(&mut driver).expect("a block in an assembly");
    let assembly = driver.tool("assembly", code!("section")).expect("the section of the assembly");
    let taken = driver.take(&assembly);
    driver.settle().expect("settled");
    let held = driver.tool_in_hand();
    let cut = |driver: &mut Driver| driver.view().ok().and_then(|view| view.scene.section());
    let at_take = cut(&mut driver);
    for _ in 0..2 {
        if driver.tool_in_hand().is_some() {
            driver.escape().expect("Esc");
        }
    }
    driver.settle().expect("settled");
    let let_go = cut(&mut driver);
    driver.quit();
    assert!(
        taken.is_ok() && held == Some(assembly.clone()) && at_take.is_none() && let_go.is_none(),
        "taken {taken:?}, in hand {held:?}, the Part's cut at the take {at_take:?}, once let go {let_go:?}"
    );
}
