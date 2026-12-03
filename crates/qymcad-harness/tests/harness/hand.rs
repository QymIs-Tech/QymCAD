//! THE TOOL IN HAND driven through the window: taking a tool puts the one held down, in every workbench and for every
//! tool its commands take (two tools at once leave a click to whichever reads it first); and Esc with the list of names
//! open under a field closes the list and keeps the tool, a further Esc still puts it down; Enter with nothing typed
//! applies the values a command of the Part stands with.

use qymcad_harness::{DriverError, Fixture, PARAMETER, Parameter, Place, Setup, words_of};
use qymcad_tool::ToolId;

use crate::start;

/// The workbenches and the fixture each is worked in.
const BENCHES: [Fixture; 3] = [Fixture::RectangleInSketch, Fixture::Block, Fixture::TwoBlocksInAssembly];

#[test]
fn taking_a_tool_puts_the_one_in_hand_down_in_every_workbench() {
    let mut faults = Vec::new();
    for fixture in BENCHES {
        let mut driver = start(&format!("tools-are-exclusive-{}", fixture.code()));
        fixture.build(&mut driver).expect("the fixture");
        let bench = driver.harness().bench();
        let tools: Vec<ToolId> = driver
            .harness()
            .contracts()
            .into_iter()
            .map(|contract| contract.tool)
            .filter(|tool| Some(&tool.bench) == bench.as_ref())
            .collect();
        let mut before: Option<ToolId> = None;
        for tool in tools {
            let taken = driver.take(&tool);
            let held = driver.tool_in_hand();
            match (taken, held) {
                (Ok(()), _) => before = Some(tool),
                (Err(DriverError::NotTaken { .. }), Some(other)) if Some(&other) == before.as_ref() => {
                    let said: Vec<String> =
                        driver.harness().told().into_iter().rev().take(2).map(|told| told.words).collect();
                    faults
                        .push(format!("{:?} was taken and {:?} stayed in hand; said {said:?}", tool.tool, other.tool));
                }
                // a tool with no command of its own (taken by a gesture or a key) has no door to press here
                (Err(_), _) => {}
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn escape_with_the_list_of_names_open_closes_the_list_and_keeps_the_tool() {
    let mut driver = start("escape-with-an-open-list");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    Fixture::RectangleSketch.build_in(&mut driver, setup).expect("a finished sketch and a named value");
    let extrude = driver.tool("part", qymcad_tool::code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    let field = driver
        .harness()
        .held(|tool| tool.shown_fields().first().map(|spec| spec.key.clone()))
        .flatten()
        .expect("a field of the extrusion");
    let typed: String = PARAMETER.chars().take(3).collect();
    driver.type_field(&field, &typed).expect("the start of the name typed");
    // a row of the list shows the name with where it comes from and its value beside it
    let listed = |driver: &qymcad_harness::Driver| {
        driver.harness().seen().nodes.iter().any(|node| {
            node.bounds.is_some()
                && words_of(node).is_some_and(|words| words.split_whitespace().any(|w| w == PARAMETER))
        })
    };
    assert!(listed(&driver), "typing {typed:?} brought up no list naming {PARAMETER:?}");
    driver.escape().expect("Esc");
    assert_eq!(driver.tool_in_hand(), Some(extrude.clone()), "Esc with the list open put the tool down");
    assert!(!listed(&driver), "Esc left the list open");
    for _ in 0..3 {
        if driver.tool_in_hand().is_none() {
            break;
        }
        driver.escape().expect("Esc");
    }
    assert_eq!(driver.tool_in_hand(), None, "with the list closed, Esc no longer puts the tool down");
}

/// A CLICK ON A ROW OF THE LIST OF NAMES PUTS THE NAME IN THE FIELD: the start of the name of the value of the
/// document typed into the length of the extrusion, the row of the list naming it clicked, and the field holds the
/// whole name; the list goes, the tool stays in hand.
#[test]
fn a_click_on_a_row_of_the_list_of_names_puts_the_name_in_the_field() {
    let mut driver = start("click-on-a-listed-name");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    Fixture::RectangleSketch.build_in(&mut driver, setup).expect("a finished sketch and a named value");
    let extrude = driver.tool("part", qymcad_tool::code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    let field = driver
        .harness()
        .held(|tool| tool.shown_fields().first().map(|spec| spec.key.clone()))
        .flatten()
        .expect("a field of the extrusion");
    let typed: String = PARAMETER.chars().take(3).collect();
    driver.type_field(&field, &typed).expect("the start of the name typed");
    // the list stands over the window, last in the tree of what is drawn
    let row = driver.harness().seen().nodes.iter().rev().find_map(|node| {
        let names = words_of(node).is_some_and(|words| words.split_whitespace().any(|w| w == PARAMETER));
        node.bounds.filter(|_| names)
    });
    let row = row.expect("typing the start of the name brought up a row naming it");
    driver.click(row.center()).expect("the row clicked");
    let text = driver
        .harness()
        .held(|tool| tool.state.fields.get(&field).map(|entry| entry.text.clone()))
        .flatten()
        .unwrap_or_default();
    let held = driver.tool_in_hand();
    driver.quit();
    assert_eq!(text.trim(), PARAMETER, "the field holds {text:?} after the row was clicked");
    assert_eq!(held, Some(extrude), "the click on the row put the tool down");
}

/// ENTER WITH NOTHING TYPED APPLIES THE VALUES A COMMAND OF THE PART STANDS WITH: the finished sketch selected, the
/// extrusion taken takes it at once, and Enter builds the extrusion of the length its field shows, said once on the
/// status line, the tool put down. Nothing is refused.
#[test]
fn enter_with_nothing_typed_applies_the_standing_values_of_a_part_command() {
    let mut driver = start("enter-applies-standing-values");
    Fixture::RectangleSketch.build(&mut driver).expect("a finished sketch");
    let extrude = driver.tool("part", qymcad_tool::code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    let held = driver.values_held();
    assert!(held.unwrap_or(0) > 0, "the sketch selected before the command is taken at once: {held:?}");
    let said = driver.harness().told_count();
    driver.enter().expect("Enter");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Prism));
    assert!(made.is_ok(), "Enter with nothing typed built no extrusion: {made:?}");
    let refused: Vec<String> = driver
        .harness()
        .told_since(said)
        .iter()
        .filter(|told| told.tone == qymcad_phrase::Tone::Refusal)
        .map(|told| told.words.clone())
        .collect();
    assert!(refused.is_empty(), "Enter with the standing values was refused: {refused:?}");
    assert_eq!(driver.tool_in_hand(), None, "the extrusion applied is put down");
    driver.quit();
}

/// ENTER WHILE THE TRIAL OF A VALUE RUNS SAYS IT IS BEING CHECKED AND APPLIES NOTHING: a value of a fillet typed and
/// entered in the frames right after, before the body answered whether it builds, lays no node and keeps the tool; the
/// answer in, Enter applies. The released Part held its ten tried commands so; a light preview (an extrusion) applies
/// while it is being worked out, which `enter_with_nothing_typed_applies_the_standing_values_of_a_part_command` holds.
#[test]
fn enter_while_the_trial_of_a_fillet_runs_says_it_checks_and_applies_nothing() {
    let mut driver = start("enter-while-checking");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", qymcad_tool::code!("fillet")).expect("the rounding tool");
    driver.take(&fillet).expect("the rounding taken");
    let edge = qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 };
    driver.click_aim(&qymcad_tool::Aim::Edge(edge)).expect("the top front edge clicked");
    let radius = qymcad_tool::FieldKey::of(qymcad_tool::code!("radius"));
    driver.type_field(&radius, "4").expect("a radius typed and checked");
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("the radius selected");
    driver.type_and_enter_at_once("3");
    let checking = qymcad_phrase::MessageKey::Builtin(qymcad_phrase::key!("cmd-trial-checking"));
    let said = driver.harness().held(|tool| tool.told.iter().map(|n| n.phrase.key.clone()).collect::<Vec<_>>());
    assert!(
        said.iter().flatten().any(|key| *key == checking),
        "Enter while the trial ran did not say the value is being checked: {said:?}"
    );
    driver.settle().expect("the trial answers");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet));
    assert!(made.is_err(), "Enter while the trial of the radius ran laid the fillet: {made:?}");
    assert_eq!(driver.tool_in_hand(), Some(fillet.clone()), "Enter while the trial ran put the tool down");
    driver.enter().expect("Enter once the trial answered");
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet));
    assert!(made.is_ok(), "Enter after the trial answered laid no fillet: {made:?}");
    driver.quit();
}

/// THE BOX OF A PATTERN LAYS ITS DIRECTIONS IN SECTIONS, as the released program laid them: "Direction 1" open, the
/// second a title folded and off, nothing of them on the bar; its title pressed switches the second direction on, and
/// the third is offered then. The box of a datum point lays its coordinates under one caption, X, Y and Z a line each.
#[test]
fn the_box_lays_a_pattern_in_directions_and_a_point_in_coordinates_a_line_each() {
    use qymcad_phrase::{Arg, Phrase, key};
    let mut driver = start("box-layout");
    Fixture::Block.build(&mut driver).expect("the block");
    let pattern = driver.tool("part", qymcad_tool::code!("array-linear")).expect("the linear pattern");
    driver.take(&pattern).expect("the linear pattern taken");
    driver.settle().expect("the box laid");
    let title = |n| driver.harness().say(&Phrase::new(key!("box-direction-n")).with("n", Arg::Count(n)));
    let (first, second, third) = (title(1), title(2), title(3));
    assert!(driver.widget(&first).is_some(), "the box has no section {first:?}");
    assert!(driver.widget(&third).is_none(), "the third direction is offered before the second is on");
    let on_bar = driver.say(key!("part-array-second"));
    assert!(driver.widgets(&on_bar).is_empty(), "the switch of the second direction still stands on the bar");
    let second_on = qymcad_tool::SwitchKey::of(qymcad_tool::code!("second"));
    driver.press_words(&second).expect("the title of the second direction pressed");
    driver.settle().expect("the box laid again");
    let lit = driver.harness().held(|tool| tool.state.lit(&second_on));
    assert_eq!(lit, Some(qymcad_tool::Lit::On), "the title of the second direction did not switch it on");
    assert!(driver.widget(&third).is_some(), "the third direction is not offered with the second on");
    driver.put_down().expect("the pattern put down");

    let point = driver.tool("part", qymcad_tool::code!("datum-point")).expect("the datum point");
    driver.take(&point).expect("the datum point taken");
    driver.settle().expect("the box laid");
    let caption = driver.say(key!("cmd-coordinates"));
    let heading = driver.place_of(&caption).expect("the caption of the coordinates stands");
    let lines: Vec<f32> = qymcad_doc::Axis3::ALL
        .map(qymcad_doc::Axis3::word)
        .into_iter()
        .map(|tag| {
            let words = driver.say(tag);
            driver.place_of(&words).map_or_else(|_| panic!("the tag {words:?} is not in the box"), |at| at.y)
        })
        .collect();
    assert!(
        heading.y < lines[0] && lines[0] < lines[1] && lines[1] < lines[2],
        "X, Y and Z do not stand a line each under their caption: caption at {}, tags at {lines:?}",
        heading.y
    );
    driver.quit();
}

/// THE BOX OF A JOINT LAYS A SECTION FOR EACH PART under the part's name, as the released box laid it: "Part A: <the
/// part the first end stands on>", "Part B: <the second's>", the limits of its freedom under a title of their own,
/// folded as the box opens and opened by their title, "hold as it stands" still within reach.
#[test]
fn the_box_of_a_joint_lays_a_section_for_each_part_under_its_name_and_the_limits_folded() {
    use qymcad_doc::{AnyId, display_name};
    use qymcad_phrase::{Arg, Phrase, key};
    let mut driver = start("joint-box-layout");
    Fixture::TwoHingesInAssembly.build(&mut driver).expect("two hinges");
    let ends = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let joint = doc.joints().iter().next()?;
            let name = |connector| {
                let owner = doc.connector(connector)?.owner;
                Some(display_name(&doc, AnyId::Component(owner)))
            };
            Some((joint.id, name(joint.first)?, name(joint.second)?))
        })
        .flatten();
    let Some((joint, first, second)) = ends else { panic!("GUARD: the fixture holds a joint between two parts") };
    driver.put_down().expect("nothing in hand");
    let row = crate::asm_rules::row_in_panel(&driver, AnyId::Joint(joint)).expect("GUARD: the joint has its row");
    driver.double_click(row).expect("the joint reopened by its row");
    driver.settle().expect("the box laid");
    let title = |tag, name| {
        let tag = Phrase::new(tag);
        Phrase::new(key!("box-part-of")).with("tag", Arg::Phrase(Box::new(tag))).with("name", Arg::from(name))
    };
    let mut faults = Vec::new();
    for words in [title(key!("j-tag-a"), first), title(key!("j-tag-b"), second)].map(|t| driver.harness().say(&t)) {
        if driver.widget(&words).is_none() {
            faults.push(format!("no section titled {words:?}"));
        }
    }
    let limits = driver.say(key!("box-limits"));
    // the switch of an upper limit, whose words stand as released; the lower one is captioned by the kind
    let upper = driver.say(key!("j-max"));
    if driver.widget(&limits).is_none() {
        faults.push(format!("no section titled {limits:?}"));
    } else {
        if !driver.widgets(&upper).is_empty() {
            faults.push("the limits stand open as the box opens".to_owned());
        }
        driver.press_words(&limits).expect("the title of the limits pressed");
        driver.settle().expect("the box laid again");
        if driver.widgets(&upper).is_empty() {
            faults.push("the title of the limits did not open them".to_owned());
        }
    }
    // the foot offers the hold by how the joint holds, as the released foot did: "Hold as it stands" while it lines its
    // connectors up, "Recapture" while it holds them as they stand
    let held = driver
        .harness()
        .read(|read| read.doc().joint(joint).map(|record| matches!(record.hold, qymcad_doc::JointHold::AsBuilt { .. })))
        .flatten();
    let keep = driver.say(if held == Some(true) { key!("j-as-built-again") } else { key!("j-as-built") });
    if driver.widgets(&keep).is_empty() {
        faults.push(format!("no {keep:?} on screen"));
    }
    driver.quit();
    assert!(faults.is_empty(), "the box of a joint:\n{}", faults.join("\n"));
}

/// How far over the bottom of the window the words of the status line stand, points: the line is one row of widgets.
const LINE_ROW: f32 = 26.0;

/// Where a label of the window stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    /// On the plate, in the lower left of the view.
    Plate,
    /// On the status line.
    Line,
    /// Anywhere else (the tooltip of a button).
    Elsewhere,
}

/// Where labels show `words` now.
fn spots_of(driver: &qymcad_harness::Driver, words: &str) -> Vec<Spot> {
    let wanted = qymcad_harness::Wanted { words };
    let screen = qymcad_harness::SCREEN;
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| words_of(node).is_some_and(|label| wanted.on(label)))
        .filter_map(|node| node.bounds)
        .map(|bounds| {
            let y = bounds.center().y;
            if y > screen.height - LINE_ROW {
                Spot::Line
            } else if y > screen.height / 2.0 && bounds.min.x < screen.width / 2.0 {
                Spot::Plate
            } else {
                Spot::Elsewhere
            }
        })
        .collect()
}

/// Every tool of the Part and of the Assembly taken by its command holds the hint of that command on its plate, and
/// the status line keeps what was said: the hint stands on the plate of the tool it is for. Red
/// before: the status line showed the hint while the tool was held, and the plate did not.
#[test]
fn every_tool_of_the_part_and_the_assembly_holds_its_hint_on_its_plate_not_on_the_status_line() {
    let mut faults = Vec::new();
    for fixture in &BENCHES[1..] {
        let mut driver = start(&format!("hint-on-plate-{}", fixture.code()));
        fixture.build(&mut driver).expect("the fixture");
        let bench = driver.harness().bench();
        let commands = driver.harness().commands();
        let tools: Vec<ToolId> = driver
            .harness()
            .contracts()
            .into_iter()
            .map(|contract| contract.tool)
            .filter(|tool| Some(&tool.bench) == bench.as_ref())
            .collect();
        for tool in tools {
            let hints: Vec<&str> = commands
                .iter()
                .filter(|row| matches!(&row.runs, qymcad_tool::Runs::Tool(run) if run.tool == tool))
                .map(|row| row.hint.as_str())
                .collect();
            if hints.is_empty() || driver.take(&tool).is_err() {
                continue;
            }
            driver.settle().expect("the program settles");
            // a tool that acts on its take and goes holds no plate
            if driver.tool_in_hand().is_none() {
                continue;
            }
            let shown: Vec<Spot> = hints.iter().flat_map(|hint| spots_of(&driver, hint)).collect();
            if !shown.contains(&Spot::Plate) {
                faults.push(format!("{:?}: no hint of its command on its plate", tool.tool));
            }
            if shown.contains(&Spot::Line) {
                faults.push(format!("{:?}: the hint of its command on the status line", tool.tool));
            }
            driver.put_down().expect("put down");
            driver.settle().expect("the program settles");
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A tool holding more picks than the six Esc a tool was given: the fillet on the block with seven of its edges the
/// home view shows clicked is put down by `put_down` - an Esc for each pick and the tool - or told still in hand, never
/// answered done with the tool up. Red: one pick and the tool were left in hand, and `put_down` answered done.
#[test]
fn a_tool_holding_more_picks_than_six_is_put_down_by_put_down_or_told() {
    let mut driver = start("put-down-seven-picks");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", qymcad_tool::code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("taken");
    let at = |x, y, z| qymcad_math::Point3 { x, y, z };
    let seven = [
        at(20.0, 0.0, 10.0),
        at(20.0, 30.0, 10.0),
        at(0.0, 15.0, 10.0),
        at(40.0, 15.0, 10.0),
        at(20.0, 0.0, 0.0),
        at(40.0, 0.0, 5.0),
        at(0.0, 0.0, 5.0),
    ];
    for edge in seven {
        driver.click_aim(&qymcad_tool::Aim::Edge(edge)).expect("an edge clicked");
    }
    let put = driver.put_down();
    assert!(put.is_ok() && driver.tool_in_hand().is_none(), "put down {put:?}, in hand {:?}", driver.tool_in_hand());
    driver.quit();
}

/// TAB WITH NOTHING PICKED GIVES THE KEYBOARD TO NO FIELD OF THE TOOL: the fillet taken on a block, nothing picked, Tab
/// pressed - its radius waits for an edge and is not drawn - the tool holds the keyboard in no field, and Esc puts the
/// fillet down: the first gives back the widget of the panels the toolkit's own Tab moved its focus to (it does so as
/// the frame begins, before the keys of the tool are read), the next puts the tool down.
///
/// Reported behaviour: Tab in a fillet with no edge picked gives the keyboard to its radius, which is not drawn, and the
/// tool stays in hand through every Esc.
#[test]
fn tab_in_a_fillet_with_no_edge_picked_gives_no_field_the_keyboard_and_esc_puts_it_down() {
    let mut driver = start("hand-tab-nothing-picked");
    Fixture::Block.build(&mut driver).expect("the block");
    let fillet = driver.tool("part", qymcad_tool::code!("fillet")).expect("the fillet");
    driver.take(&fillet).expect("the fillet taken");
    driver.tab().expect("Tab");
    let keyboard = driver.harness().held(|tool| tool.keyboard.clone());
    let down = driver.put_down();
    driver.quit();
    assert_eq!(keyboard, Some(qymcad_tool::Keyboard::Free), "Tab gave the keyboard to a field the box does not draw");
    assert!(down.is_ok(), "the fillet is not put down by Esc after Tab: {down:?}");
}

/// PICKS TAKEN BACK BY CTRL+Z LEAVE EVERY TOOL OF THE SKETCH FREE TO BE PUT DOWN: each tool of the sketch its commands
/// take, taken on a rectangle, its bottom side clicked and the sheet under it, Ctrl+Z, then Esc: the tool is put down -
/// the keyboard stays in no field the box does not draw (a field waiting again for the slot Ctrl+Z emptied).
///
/// Reported behaviour: a dimension picked, then Ctrl+Z, kept the keyboard in its value, no longer drawn, through every
/// Esc, and the tool stayed in hand.
#[test]
fn picks_taken_back_by_ctrl_z_leave_every_tool_of_the_sketch_free_to_be_put_down() {
    let mut driver = start("hand-picks-taken-back");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle in a sketch");
    let bench = driver.harness().bench();
    let tools: Vec<ToolId> = driver
        .harness()
        .contracts()
        .into_iter()
        .map(|contract| contract.tool)
        .filter(|tool| Some(&tool.bench) == bench.as_ref())
        .collect();
    let picks = [
        qymcad_tool::Aim::Sheet(qymcad_math::Point2 { x: 20.0, y: 0.0 }),
        qymcad_tool::Aim::Sheet(qymcad_math::Point2 { x: 20.0, y: -10.0 }),
    ];
    let mut faults = Vec::new();
    let mut tried = 0_usize;
    for tool in tools {
        if driver.take(&tool).is_err() {
            continue;
        }
        tried += 1;
        for pick in &picks {
            if let Err(error) = driver.click_aim(pick) {
                faults.push(format!("{:?}: a click: {error:?}", tool.tool));
            }
        }
        if let Err(error) = driver.undo() {
            faults.push(format!("{:?}: Ctrl+Z: {error:?}", tool.tool));
        }
        if let Err(error) = driver.put_down() {
            faults.push(format!("{:?}: not put down after its picks were taken back: {error:?}", tool.tool));
            break;
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
    assert!(tried > 10, "only {tried} tools of the sketch were taken");
}
