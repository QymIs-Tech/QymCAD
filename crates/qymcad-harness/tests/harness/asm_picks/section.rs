//! THE SECTION OF THE VIEW of the Assembly and of the Part, driven through the window: pressed again it is put away
//! in either workbench, left on after Enter it keeps its bar and box until closed, and one of another workbench left
//! on gives way to this one's at one press.

use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::{Key, Tone, key};
use qymcad_tool::{Aim, code};

use super::click_top;
use crate::start;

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
