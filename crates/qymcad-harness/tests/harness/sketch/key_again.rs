//! THE KEY OF A DRAWING TOOL PRESSED AGAIN, as Settings -> Keyboard chooses: the tool put down, the factory choice, or
//! the tool's next way of drawing - the circle by its centre, by two points, touching two curves, by three points, and
//! round again; the rectangle, the arc and the polygon the same way through their own. The way taken is named on the
//! status line; a way picked on the bar is where the next press goes on from and what the next take keeps, a way taken
//! by the key is not kept; a drawing tool pressed again stays in hand by any door (by its key with one way, by its lit
//! button), a command of the Part is put down under either choice.

use qymcad_harness::{Driver, Fixture};
use qymcad_phrase::key;
use qymcad_tool::{ChoiceKey, Code, EntryDoor, ModeIs, ModeKey, ToolId};

use crate::start;

/// A drawing tool and the group of its ways, the ways in the order of its bar.
struct Ways {
    /// The code of the tool.
    tool: &'static str,
    /// The group of its ways on the bar.
    group: &'static str,
    /// Its ways in order, the first the one it is taken with.
    order: &'static [&'static str],
}

/// The tools whose key pressed again takes the next way.
const WAYS: [Ways; 4] = [
    Ways { tool: "circle", group: "mode", order: &["centre", "two-points", "touching", "three-points"] },
    Ways { tool: "rect", group: "mode", order: &["corners", "centre", "three-points"] },
    Ways { tool: "arc", group: "mode", order: &["centre", "three-points", "tangent"] },
    Ways { tool: "polygon", group: "fit", order: &["inscribed", "circumscribed", "edge"] },
];

/// The sketch tool `code`.
fn sketch_tool(driver: &Driver, code: &str) -> ToolId {
    driver.tool("sketch", Code::new(code).expect("a code")).expect("the tool")
}

/// "Cycles through its modes" chosen on the page of the keyboard, as a person chooses it, and the settings closed.
fn cycling(driver: &mut Driver) {
    driver.settings_page(key!("settings-sec-keyboard")).expect("the page of the keyboard");
    let choice = driver.say(key!("settings-again-next-way"));
    driver.press_words(&choice).expect("the choice made");
    driver.close_settings_if_open().expect("the settings closed");
    driver.settle().expect("settled");
}

/// The way of `group` in force for the tool in hand: the one chosen, else the group's first; none with no tool.
fn way_in_force(driver: &Driver, group: &ModeKey) -> Option<String> {
    driver
        .harness()
        .held(|view| {
            view.state.choice(group).cloned().or_else(|| view.spec.mode(group).map(|modes| modes.default.clone()))
        })
        .flatten()
        .map(|choice| choice.as_str().to_owned())
}

/// The words of the way `choice` of `group` of the tool in hand, as its bar shows them.
fn way_words(driver: &Driver, group: &ModeKey, choice: &str) -> Option<String> {
    let word = driver
        .harness()
        .held(|view| {
            let modes = view.spec.mode(group)?;
            modes.choices.iter().find(|way| way.key.as_str() == choice).map(|way| way.word.clone())
        })
        .flatten()?;
    Some(driver.say_message(&word))
}

/// The key of `tool` pressed, whatever comes of it.
fn press_key(driver: &mut Driver, tool: &ToolId) {
    let _given = driver.press_key_of(tool).expect("the key of the tool");
    driver.settle().expect("settled");
}

/// EACH PRESS OF THE KEY TAKES THE NEXT WAY AND NAMES IT, round to the first, the tool kept in hand: for every tool
/// with ways of drawing, under "Cycles through its modes". Red before: the key pressed again put the tool down, and the
/// settings had no such choice.
#[test]
fn the_key_pressed_again_takes_the_next_way_and_names_it() {
    let mut wrong = Vec::new();
    for row in &WAYS {
        let mut driver = start(&format!("key-again-{}", row.tool));
        Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
        cycling(&mut driver);
        let tool = sketch_tool(&driver, row.tool);
        let group = ModeKey::new(row.group).expect("a group");
        let _taken = driver.take_by(&tool, EntryDoor::Key).expect("taken by its key");
        driver.settle().expect("settled");
        let first = way_in_force(&driver, &group);
        if first.as_deref() != row.order.first().copied() {
            wrong.push(format!("{}: taken in {first:?}", row.tool));
        }
        let round: Vec<&str> = row.order.iter().skip(1).chain(row.order.first()).copied().collect();
        for want in round {
            let words = way_words(&driver, &group, want).unwrap_or_default();
            let before = driver.harness().told_count();
            press_key(&mut driver, &tool);
            let now = way_in_force(&driver, &group);
            if now.as_deref() != Some(want) {
                wrong.push(format!("{}: the key pressed again gives {now:?}, wanted {want}", row.tool));
            }
            let told = driver.harness().words_since(before);
            if words.is_empty() || !told.iter().any(|said| said.contains(&words)) {
                wrong.push(format!("{}: the status line said {told:?} at {want} ({words:?})", row.tool));
            }
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A WAY PICKED ON THE BAR IS WHERE THE KEY GOES ON FROM AND WHAT THE NEXT TAKE KEEPS; A WAY TAKEN BY THE KEY IS NOT
/// KEPT: the circle set to three points on its bar, its key takes the centre and the radius next, then two points; put
/// down and taken again, the circle draws by three points, the way the bar left. With the bar never touched, the circle
/// taken again after its key took two points starts by its centre. Red before: the way the key took was kept.
#[test]
fn a_way_picked_on_the_bar_is_kept_and_a_way_taken_by_the_key_is_not() {
    let mut driver = start("key-again-bar");
    Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
    cycling(&mut driver);
    let tool = sketch_tool(&driver, "circle");
    let group = ModeKey::new("mode").expect("a group");
    let _taken = driver.take_by(&tool, EntryDoor::Key).expect("taken by its key");
    driver.settle().expect("settled");
    press_key(&mut driver, &tool);
    let by_key = way_in_force(&driver, &group);
    driver.put_down().expect("put down");
    let _anew = driver.take_by(&tool, EntryDoor::Key).expect("taken again by its key");
    driver.settle().expect("settled");
    let first = way_in_force(&driver, &group);
    let three = ModeIs { group: group.clone(), choice: ChoiceKey::new("three-points").expect("a choice") };
    driver.set_mode(&three).expect("three points picked on the bar");
    press_key(&mut driver, &tool);
    let after_bar = way_in_force(&driver, &group);
    press_key(&mut driver, &tool);
    let second = way_in_force(&driver, &group);
    driver.put_down().expect("put down");
    let _again = driver.take_by(&tool, EntryDoor::Button).expect("taken again by its button");
    driver.settle().expect("settled");
    let kept = way_in_force(&driver, &group);
    driver.quit();
    assert_eq!(by_key.as_deref(), Some("two-points"), "GUARD: the key pressed again");
    assert_eq!(first.as_deref(), Some("centre"), "the circle taken anew after its key took two points");
    assert_eq!(after_bar.as_deref(), Some("centre"), "the key after three points picked on the bar");
    assert_eq!(second.as_deref(), Some("two-points"), "the key pressed once more");
    assert_eq!(kept.as_deref(), Some("three-points"), "the circle taken anew after three points picked on the bar");
}

/// PRESSED AGAIN, A DRAWING TOOL IS PUT DOWN ONLY UNDER THE FACTORY CHOICE: under "Cycles through its modes" the key of
/// a drawing tool with one way (the spline) leaves it in hand, and the lit button of the circle leaves it in hand in
/// the way it is in; a command of the Part (the extrusion) is put down by its key (Alt+E, from its field). Reported
/// behaviour: the line pressed again was put down while the circle stayed, and the lit button of the circle took its
/// next way as its key does.
#[test]
fn a_drawing_tool_pressed_again_is_put_down_only_under_the_factory_choice() {
    let mut wrong = Vec::new();
    let mut factory = start("key-again-factory");
    Fixture::RectangleInSketch.build(&mut factory).expect("the fixture");
    let circle = sketch_tool(&factory, "circle");
    let _taken = factory.take_by(&circle, EntryDoor::Key).expect("taken by its key");
    press_key(&mut factory, &circle);
    if factory.tool_in_hand().is_some() {
        wrong.push("the factory choice: the circle stays in hand on its key pressed again".to_owned());
    }
    factory.quit();

    let mut driver = start("key-again-one-way");
    Fixture::RectangleInSketch.build(&mut driver).expect("the fixture");
    cycling(&mut driver);
    let spline = sketch_tool(&driver, "spline");
    let _taken = driver.take_by(&spline, EntryDoor::Key).expect("the spline taken by its key");
    press_key(&mut driver, &spline);
    if driver.tool_in_hand().as_ref() != Some(&spline) {
        wrong.push(format!("cycling: the spline's key pressed again leaves {:?} in hand", driver.tool_in_hand()));
    }
    driver.put_down().expect("put down");
    let circle = sketch_tool(&driver, "circle");
    let group = ModeKey::new("mode").expect("a group");
    let _taken = driver.take_by(&circle, EntryDoor::Key).expect("the circle taken by its key");
    press_key(&mut driver, &circle);
    let _pressed = driver.take_by(&circle, EntryDoor::Button);
    driver.settle().expect("settled");
    let way = way_in_force(&driver, &group);
    if driver.tool_in_hand().as_ref() != Some(&circle) || way.as_deref() != Some("two-points") {
        wrong.push(format!("cycling: the lit button of the circle leaves {:?} in {way:?}", driver.tool_in_hand()));
    }
    driver.quit();

    let mut part = start("key-again-part");
    Fixture::Block.build(&mut part).expect("the fixture");
    cycling(&mut part);
    let extrude = part.tool("part", Code::new("extrude").expect("a code")).expect("the tool");
    let _taken = part.take_by(&extrude, EntryDoor::Key).expect("the extrusion taken by its key");
    // its length field holds the keyboard: Alt reaches the key from a field
    part.key_with(egui::Key::E, egui::Modifiers::ALT).expect("Alt+E");
    part.settle().expect("settled");
    if part.tool_in_hand().is_some() {
        wrong.push("cycling: the extrusion stays in hand on its key pressed again".to_owned());
    }
    part.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
