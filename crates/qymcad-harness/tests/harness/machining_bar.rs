//! THE BAR OF THE MACHINING, from the window: its buttons stand under the captions of their groups in the order of the
//! work, each says the name of its command over what it does, one pressed too early stands faded and says why - under
//! the pointer and when pressed, in the same words - and the plan leads from the part to the programs by its own
//! buttons.

use qymcad_harness::{Driver, Fixture, MoreList, press_machining};
use qymcad_home::Chooser;
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, Code, Runs, code};

use crate::machining::cam_section;

/// The captions of the groups in the order of the bar.
const GROUPS: [Key; 6] = [
    key!("cam-group-prepare"),
    key!("cam-group-mill"),
    key!("cam-group-holes"),
    key!("cam-group-check"),
    key!("cam-group-output"),
    key!("cam-group-library"),
];

/// Where the button of the command named `name` stands on the bar.
fn button(driver: &Driver, name: &str) -> egui::Pos2 {
    let node = driver.bar_button(name).unwrap_or_else(|| panic!("`{name}` has no button on the bar"));
    node.bounds.expect("the button has a place").center()
}

/// Words the window shows and where they stand.
#[derive(PartialEq)]
struct Shown {
    words: String,
    at: egui::Rect,
}

/// The words the window shows now with their places, the topmost first.
fn shown_at(driver: &Driver) -> Vec<Shown> {
    let seen = driver.harness().seen();
    let mut shown: Vec<Shown> = seen
        .nodes
        .iter()
        .filter_map(|node| Some(Shown { words: qymcad_harness::words_of(node)?.to_owned(), at: node.bounds? }))
        .collect();
    shown.sort_by(|a, b| a.at.top().total_cmp(&b.at.top()));
    shown
}

/// The words the window shows now, the topmost first.
fn words_shown(driver: &Driver) -> Vec<String> {
    shown_at(driver).into_iter().map(|shown| shown.words).collect()
}

/// The lines of the tip under the pointer resting on the button named `name`: the words that came with it, each told
/// from words alike shown elsewhere by its place.
fn tip_of(driver: &mut Driver, name: &str) -> Vec<String> {
    let at = button(driver, name);
    let before = shown_at(driver);
    driver.rest_over(at);
    driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
    let lines = shown_at(driver)
        .into_iter()
        .filter(|shown| !before.contains(shown))
        // the pointer's own place, told at the foot of the window
        .filter(|shown| !shown.words.starts_with("X "))
        .map(|shown| shown.words)
        .collect();
    driver.move_to(egui::Pos2::ZERO);
    lines
}

#[test]
fn the_bar_of_the_machining_captions_its_groups_in_the_order_of_the_work() {
    let mut driver = crate::start("machining-bar-groups");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    driver.settings_page(key!("settings-sec-panels")).expect("the page of the panels");
    driver.press(key!("settings-bar-group-names")).expect("the names of the groups shown");
    driver.close_settings_if_open().expect("the settings closed");
    driver.settle().expect("the program comes to rest");
    let mut places = Vec::new();
    for group in GROUPS {
        let words = driver.say(group);
        let shown = driver.widgets(&words);
        assert_eq!(shown.len(), 1, "the caption `{words}` stands once on the window");
        places.push(shown[0].bounds.expect("a place").center());
    }
    driver.quit();
    let along = |at: &egui::Pos2| at.x + at.y;
    assert!(places.windows(2).all(|two| along(&two[0]) < along(&two[1])), "the groups stand out of order: {places:?}");
}

/// EVERY COMMAND OF THE BAR IS PRESSED BY ITS OWN BUTTON, over a block with an operation: a tool comes into hand, the
/// window opens, the folder is asked for; its tip says its name and what it does and names no lack.
#[test]
fn every_command_of_the_machining_is_pressed_by_its_button_and_says_its_name_over_what_it_does() {
    let mut driver = crate::start("machining-bar-pressed");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    let rows = crate::bar_rows(&driver, qymcad::harness::MACHINING);
    assert!(rows.len() >= 11, "GUARD: the commands of the Machining are on its bar: {}", rows.len());
    let mut faults = Vec::new();
    for row in rows {
        let tip = tip_of(&mut driver, &row.name);
        if tip != [row.name.clone(), row.hint.clone()] {
            faults.push(format!("`{}` says under the pointer {tip:?}, not its name and `{}`", row.name, row.hint));
        }
        let asked = driver.harness().os().asked().len();
        let at = button(&driver, &row.name);
        driver.click(at).expect("the button pressed");
        driver.settle().expect("the program comes to rest");
        match &row.runs {
            Runs::Tool(run) if driver.tool_in_hand().as_ref() != Some(&run.tool) => {
                faults.push(format!("`{}` takes {:?}", row.name, driver.tool_in_hand()));
            }
            Runs::Tool(_) | Runs::Press(_) => {}
            Runs::Action(action) if action.as_str() == "write" => {
                let chooser = driver.harness().os().asked().last().map(|ask| ask.chooser);
                if driver.harness().os().asked().len() != asked + 1 || chooser != Some(Chooser::Folder) {
                    faults.push(format!("`{}` asks for no folder", row.name));
                }
                let folder = driver.home().file("programs");
                std::fs::create_dir_all(&folder).expect("a folder");
                driver.answer_file(&folder).expect("the folder chosen");
                assert_eq!(crate::names_in(&folder).len(), 1, "one program for the one operation");
            }
            Runs::Action(action) => {
                let title = match action.as_str() {
                    "bring-in" => key!("cam-import-title"),
                    _ => key!("cam-kits-title"),
                };
                if driver.window(&driver.say(title)).is_none() {
                    faults.push(format!("`{}` opens no window", row.name));
                }
                driver.escape().expect("the window closed");
            }
        }
        driver.put_down().expect("nothing in hand");
        driver.settle().expect("the program comes to rest");
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A command too early and the words it says.
struct Early {
    command: Code,
    says: Key,
}

/// Each of `early` pressed by its button: the words under the pointer are those the press says, nothing comes into hand
/// and nothing is done to the document.
fn say_why(driver: &mut Driver, early: &[Early]) -> Vec<String> {
    let mut faults = Vec::new();
    for Early { command, says } in early {
        let rows = crate::bar_rows(driver, qymcad::harness::MACHINING);
        let row = rows.into_iter().find(|row| row.command.command == *command).expect("the command is on the bar");
        let why = driver.say(*says);
        if !tip_of(driver, &row.name).iter().any(|words| words.contains(&why)) {
            faults.push(format!("`{}` does not say `{why}` under the pointer", row.name));
        }
        let told = driver.harness().told_count();
        let steps = driver.harness().read(|view| view.names().undo.len());
        let at = button(driver, &row.name);
        driver.click(at).expect("the button pressed");
        driver.settle().expect("the program comes to rest");
        let said = driver.harness().words_since(told);
        if said != [why.clone()] {
            faults.push(format!("`{}` pressed says {said:?}, not `{why}`", row.name));
        }
        if driver.tool_in_hand().is_some() || driver.harness().read(|view| view.names().undo.len()) != steps {
            faults.push(format!("`{}` pressed too early did something", row.name));
        }
    }
    faults
}

#[test]
fn a_command_pressed_too_early_says_why_under_the_pointer_and_when_pressed() {
    let early = |command, says| Early { command, says };
    let mut driver = crate::start("machining-bar-early");
    Fixture::Block.build(&mut driver).expect("the block");
    qymcad_harness::machining_on(&mut driver).expect("the Machining switched on");
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver).expect("the Machining worked in");
    let no_part: Vec<Early> =
        ["setup", "manual", "face", "contour", "pocket", "slot", "engrave", "drill", "find-holes", "simulate"]
            .into_iter()
            .chain(["write"])
            .map(|command| early(Code::new(command).expect("a code"), key!("cam-lack-part")))
            .collect();
    let mut faults = say_why(&mut driver, &no_part);
    press_machining(&mut driver).expect("the CAD worked in");
    qymcad_harness::bring_in_at(&mut driver, &Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the block brought in");
    let no_setup = [
        early(code!("manual"), key!("cam-manual-no-setup")),
        early(code!("contour"), key!("cam-cut-no-setup")),
        early(code!("pocket"), key!("cam-cut-no-setup")),
        early(code!("face"), key!("cam-cut-no-setup")),
        early(code!("slot"), key!("cam-cut-no-setup")),
        early(code!("engrave"), key!("cam-cut-no-setup")),
        early(code!("drill"), key!("cam-cut-no-setup")),
        early(code!("find-holes"), key!("cam-cut-no-setup")),
        early(code!("simulate"), key!("cam-sim-no-setup")),
        early(code!("write"), key!("cam-cut-no-setup")),
    ];
    faults.extend(say_why(&mut driver, &no_setup));
    crate::applied_on_top(&mut driver, code!("setup"));
    let empty = [early(code!("write"), key!("cam-setup-no-operations"))];
    faults.extend(say_why(&mut driver, &empty));
    // an operation in the first setup: the programs written are those of the active one, the second, still empty
    crate::applied_on_top(&mut driver, code!("contour"));
    crate::applied_on_top(&mut driver, code!("setup"));
    faults.extend(say_why(&mut driver, &empty));
    // the plan leads to "Simulate" alone there: "Write programs" stands on the bar only, faded
    let write = driver.say(key!("cam-write"));
    if driver.widgets(&write).len() != 1 {
        faults.push(format!("{write:?} stands in the plan with nothing to write"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A COMMAND PUT INTO "MORE" SAYS WHY IT IS TOO EARLY as its button does: "Set up" in the list with no part brought in.
#[test]
fn a_command_in_more_pressed_too_early_says_why_under_the_pointer_and_when_pressed() {
    let mut driver = crate::start_with_settings("machining-bar-more-early", |settings| {
        let code = qymcad_settings::WorkbenchCode::new(qymcad::harness::MACHINING).expect("a code");
        let set = qymcad_settings::BarSet { in_more: vec!["setup".to_owned()], ..Default::default() };
        settings.layout.bar_sets.insert(code, set);
    });
    Fixture::Block.build(&mut driver).expect("the block");
    qymcad_harness::machining_on(&mut driver).expect("the Machining switched on");
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver).expect("the Machining worked in");
    let why = driver.say(key!("cam-lack-part"));
    let MoreList::Lists(row) = driver.more_lists(&driver.say(key!("cam-setup"))).expect("the list opened") else {
        panic!("the command is not in the list: {:#?}", words_shown(&driver))
    };
    driver.rest_over(row.at);
    driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
    let under = words_shown(&driver).iter().any(|words| words.contains(&why));
    let told = driver.harness().told_count();
    driver.click(row.at).expect("the item pressed");
    driver.settle().expect("the program comes to rest");
    let said = driver.harness().words_since(told);
    driver.quit();
    assert!(under, "the item does not say {why:?} under the pointer");
    assert_eq!(said, vec![why], "the item pressed says another thing");
}

/// THE PLAN LEADS FROM THE PART TO THE PROGRAMS by its own buttons alone: choose the machine, bring in, set up, cut,
/// simulate, write; a step done is marked, and no step is said once an operation stands.
#[test]
fn an_empty_plan_leads_from_the_part_to_the_programs_by_its_own_buttons() {
    let mut driver = crate::start("machining-plan-leads");
    Fixture::Block.build(&mut driver).expect("the block");
    qymcad_harness::machining_on(&mut driver).expect("the Machining switched on");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    driver.click_aim(&top).expect("the block selected");
    press_machining(&mut driver).expect("the Machining worked in");
    // the machine first: its tool on the first button of the plan, Enter choosing what it offers
    press_of_the_plan(&mut driver, key!("cam-machine-tool"));
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    assert!(driver.widget(&driver.say(key!("cam-lead-machine"))).is_none(), "a machine chosen is asked for again");
    let steps = [key!("cam-bring-in"), key!("cam-setup"), key!("cam-contour")];
    let done = [key!("cam-lead-brought"), key!("cam-lead-set-up")];
    for (at, step) in steps.into_iter().enumerate() {
        for (of, mark) in done.iter().enumerate() {
            let shown = driver.widget(&driver.say(*mark)).is_some();
            assert_eq!(shown, of < at, "before step {at} the mark of step {of}");
        }
        if at > 0 {
            driver.clear_selection().expect("nothing selected");
        }
        press_of_the_plan(&mut driver, step);
        if at > 0 {
            driver.click_aim(&top).expect("the copy clicked");
            driver.settle().expect("the program comes to rest");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("the program comes to rest");
        driver.put_down().expect("nothing in hand");
        driver.settle().expect("the program comes to rest");
    }
    assert_eq!(cam_section(&driver).operations().count(), 1, "the contour is not made");
    for mark in done.into_iter().chain([key!("cam-lead-next-check"), key!("cam-lead-next-write")]) {
        assert!(driver.widget(&driver.say(mark)).is_none(), "a step is still said with an operation in the plan");
    }
    press_of_the_plan(&mut driver, key!("cam-simulate"));
    assert_eq!(driver.tool_in_hand().map(|tool| tool.tool.as_str().to_owned()), Some("simulate".to_owned()));
    driver.put_down().expect("nothing in hand");
    press_of_the_plan(&mut driver, key!("cam-write"));
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    driver.quit();
    assert_eq!(asked, Some(Chooser::Folder), "the last button of the plan asks for no folder");
}

/// The button of the plan saying `word` pressed: one wider than the square button of the bar that says the same.
fn press_of_the_plan(driver: &mut Driver, word: Key) {
    let words = driver.say(word);
    let wide =
        driver.widgets(&words).into_iter().filter_map(|node| node.bounds).find(|at| at.width() > at.height() * 1.5);
    let at = wide.unwrap_or_else(|| panic!("the plan has no button `{words}`")).center();
    driver.click(at).expect("the button of the plan pressed");
    driver.settle().expect("the program comes to rest");
}

/// A section of the box of an operation: its title and the captions of its fields.
struct Section {
    title: Key,
    fields: &'static [Key],
}

/// The section of the cutter: an operation that goes along a path.
const MILLED: Section = Section {
    title: key!("cam-tool"),
    fields: &[key!("cam-cutter-diameter"), key!("cam-feed"), key!("cam-plunge-feed"), key!("cam-spindle-speed")],
};

/// The section of the drill.
const DRILLED: Section = Section {
    title: key!("cam-tool"),
    fields: &[key!("cam-drill-diameter"), key!("cam-feed"), key!("cam-spindle-speed")],
};

/// The section of the depth of an engraving: that of a contour and a pocket stands at its arrow.
const HEIGHTS: Section = Section { title: key!("cam-box-heights"), fields: &[key!("cam-cut-depth")] };

/// The section of the passes: of an engraving, of a facing, of a contour, of a pocket, of a slot, of a drilling in
/// pecks.
const STEPPED: Section = Section { title: key!("cam-box-passes"), fields: &[key!("cam-step-down")] };
const CLEARED: Section =
    Section { title: key!("cam-box-passes"), fields: &[key!("cam-step-down"), key!("cam-stepover")] };
const WALLED: Section = Section {
    title: key!("cam-box-passes"),
    fields: &[key!("cam-step-down"), key!("cam-stock-to-leave"), key!("cam-overcut")],
};
const POCKETED: Section = Section {
    title: key!("cam-box-passes"),
    fields: &[key!("cam-step-down"), key!("cam-stepover"), key!("cam-stock-to-leave")],
};
const SLOTTED: Section =
    Section { title: key!("cam-box-passes"), fields: &[key!("cam-step-down"), key!("cam-overcut")] };
/// The section of the way in and out, which stands folded: its title alone.
const IN_AND_OUT: Section = Section { title: key!("cam-box-in-and-out"), fields: &[] };
const PECKED: Section = Section { title: key!("cam-box-passes"), fields: &[key!("cam-drill-peck")] };

/// What is wrong with the box of the operation `name` in hand, its hint `hint` at the foot of the view: a section or a
/// field not shown, one out of its order, one over the words of the hint. The titles and the captions stand one under
/// another, each section over its fields.
fn faults_of_the_box(driver: &Driver, name: &str, sections: &[Section], hint: &str) -> Vec<String> {
    // the titles are buttons that fold their sections, told apart by it from the captions of the bar of the same words
    let title = |key: Key| driver.widgets(&driver.say(key)).into_iter().rev().find(|node| node.role == "Button");
    let caption = |key: Key| driver.widgets(&driver.say(key)).into_iter().rev().find(|node| node.role == "Label");
    let hint = driver.widget(hint).and_then(|node| node.bounds).expect("the hint stands at the foot of the view");
    let mut faults = Vec::new();
    let mut above = f32::NEG_INFINITY;
    for section in sections {
        let rows = std::iter::once((section.title, title(section.title)))
            .chain(section.fields.iter().map(|field| (*field, caption(*field))));
        for (word, node) in rows {
            let Some(at) = node.and_then(|node| node.bounds) else {
                faults.push(format!("{name}: the box shows no {word:?}"));
                continue;
            };
            if at.intersects(hint) {
                faults.push(format!("{name}: {word:?} lies over the hint"));
            }
            if at.min.y <= above {
                faults.push(format!("{name}: {word:?} at {at:?} is out of its order"));
            }
            above = at.min.y;
        }
    }
    faults
}

/// THE BOX OF AN OPERATION STANDS IN SECTIONS CLEAR OF THE HINT of its command at the foot of the view: of every
/// operation in hand, each section under its title with its fields, and nothing of it over the words of the hint.
#[test]
fn the_box_of_every_operation_stands_in_sections_and_off_the_hint_at_the_foot_of_the_view() {
    let mut driver = crate::start("machining-box-sections");
    let up = qymcad_tool::kit::BLOCK.height;
    let top = Aim::Face(qymcad_math::Point3 { x: 5.0, y: 5.0, z: up });
    let rim = Aim::Edge(qymcad_math::Point3 { x: 10.0, y: 15.0, z: up });
    let mut faults = Vec::new();
    let mut boxed = |driver: &Driver, command: &Code, sections: &[Section]| {
        let rows = crate::bar_rows(driver, qymcad::harness::MACHINING);
        let row = rows.into_iter().find(|row| row.command.command == *command).expect("the command is on the bar");
        faults.extend(faults_of_the_box(driver, command.as_str(), sections, &row.hint));
    };
    let in_hand = |driver: &mut Driver, command: &Code, aim: &Aim| {
        Fixture::HoleBlockOnSetup.build(driver).expect("the block with a hole on its setup");
        let ends = qymcad_harness::RunEnds::InHand;
        qymcad_harness::run_on(driver, qymcad_harness::RunOn { aim, command: command.clone(), ends })
            .expect("the tool in hand");
    };

    in_hand(&mut driver, &code!("contour"), &top);
    boxed(&driver, &code!("contour"), &[MILLED, WALLED, IN_AND_OUT]);
    driver.put_down().expect("nothing in hand");

    in_hand(&mut driver, &code!("pocket"), &top);
    boxed(&driver, &code!("pocket"), &[MILLED, POCKETED, IN_AND_OUT]);
    driver.put_down().expect("nothing in hand");

    in_hand(&mut driver, &code!("face"), &top);
    boxed(&driver, &code!("face"), &[MILLED, CLEARED, IN_AND_OUT]);
    driver.put_down().expect("nothing in hand");

    in_hand(&mut driver, &code!("drill"), &rim);
    let showing = driver.say(key!("cam-drill-cycle-by-depth"));
    let choice = driver.say(key!("cam-drill-cycle-peck"));
    driver
        .choose_in_list(qymcad_harness::ListChoice { showing: &showing, choice: &choice })
        .expect("the cycle of pecks chosen");
    driver.settle().expect("the program comes to rest");
    boxed(&driver, &code!("drill"), &[DRILLED, PECKED]);
    driver.put_down().expect("nothing in hand");

    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), qymcad_math::Point3 { x: 15.0, y: 5.0, z: up })
        .expect("Engrave taken and the line clicked");
    boxed(&driver, &code!("engrave"), &[MILLED, HEIGHTS, STEPPED]);
    driver.put_down().expect("nothing in hand");

    qymcad_harness::run_on_line(&mut driver, code!("slot"), qymcad_math::Point3 { x: 15.0, y: 5.0, z: up })
        .expect("Cut slot taken and the line clicked");
    boxed(&driver, &code!("slot"), &[MILLED, SLOTTED, IN_AND_OUT]);
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
