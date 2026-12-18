//! THE TOOL OF AN OPERATION CHOSEN ON ITS BAR, from the click: a contour of the top made with the fresh end mill puts
//! T1 in the table of tools; a second contour with a cutter of the built-in library chosen on its bar copies it into
//! the table as T2, where it came from kept; a third with T1 chosen cuts with T1 and puts nothing in the table. THE
//! PANEL "TOOLS": the cross of a tool no operation cuts with takes it out, the button of a tool copied from the
//! person's library copies its cutter again as the library holds it after a restart.

use std::path::Path;

use qymcad_cam::{CamSection, CamTool, LibraryRecord, ToolOrigin};
use qymcad_harness::{CheckHome, Driver, Fixture, Machine, RunEnds, RunOn, number_tool};
use qymcad_home::{Folder, Home, ResourceKind};
use qymcad_phrase::key;
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use crate::machining::cam_section;

/// The choice of the tool in hand of the cutter whose words hold `words`, or of the key `words` is.
pub(crate) fn tool_named(driver: &Driver, words: &str) -> ModeIs {
    let group = ModeKey::of(code!("tool"));
    let keyed = qymcad_value::Code::new(words).ok();
    let keyed = keyed.map(|key| ModeIs { group: group.clone(), choice: ChoiceKey::of(key) });
    keyed.or_else(|| driver.mode_named(&group, words)).unwrap_or_else(|| panic!("no cutter {words} in the list"))
}

/// "Cut contour" run on the top of the copy of the block, the tool `choice` chosen on its bar - by its key, or by the
/// words of its name - Enter.
fn contour_with(driver: &mut Driver, choice: &str) {
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour on the top");
    let mode = tool_named(driver, choice);
    driver.set_mode(&mode).unwrap_or_else(|why| panic!("the tool {choice} chosen on the bar: {why:?}"));
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
}

/// The number of the tool each operation of `section` names, in the order of the plan.
fn numbers(section: &CamSection) -> Vec<u32> {
    section.operations().filter_map(|entry| section.tool(entry.op.tool).map(|tool| tool.number)).collect()
}

#[test]
fn a_cutter_of_a_library_chosen_on_the_bar_is_copied_into_the_table_and_a_tool_of_the_table_is_cut_with_as_it_is() {
    let mut driver = crate::start("machining-tool-chosen");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("a contour with the fresh end mill");
    let first = cam_section(&driver);
    let t1 = first.tools().next().map(|entry| entry.id).expect("the fresh end mill in the table");
    contour_with(&mut driver, "Flat end mill 6 mm, 3 flutes");
    let second = cam_section(&driver);
    contour_with(&mut driver, &format!("tool-{}", t1.raw()));
    let third = cam_section(&driver);
    driver.quit();
    assert_eq!(numbers(&second), vec![1, 2], "the cutter of the library is not T2");
    let copied = second.operations().nth(1).and_then(|entry| second.tool(entry.op.tool)).expect("the copy");
    let from =
        LibraryRecord { library: qymcad_home::ResourceId::declared("router-start"), key: "flat-6-3f".to_owned() };
    assert_eq!(copied.origin, ToolOrigin::Library(from), "where the copy came from is lost");
    assert_eq!(copied.record.shape.flutes(), 3, "not the cutter of three flutes");
    assert_eq!(numbers(&third), vec![1, 2, 1], "the third contour does not cut with T1");
    assert_eq!(third.tools().count(), 2, "choosing T1 put another tool in the table");
}

#[test]
fn an_operation_reopened_from_its_row_stands_on_its_own_tool_and_a_drill_of_a_library_drills_its_holes() {
    let mut driver = crate::start("machining-tool-reopened");
    Fixture::HoleBlockOnSetup.build(&mut driver).expect("the block with a hole on its setup");
    let rim = Aim::Edge(qymcad_math::Point3 { x: 30.0, y: 15.0, z: qymcad_tool::kit::BLOCK.height });
    qymcad_harness::run_on(&mut driver, RunOn { aim: &rim, command: code!("drill"), ends: RunEnds::InHand })
        .expect("Drill holes on the rim");
    let drill = tool_named(&driver, "Drill 8 mm");
    driver.set_mode(&drill).expect("the drill of the library chosen on the bar");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    let section = cam_section(&driver);
    let held = section.operations().next().expect("the drilling");
    let tool = section.tool(held.op.tool).expect("its drill in the table");
    assert!((tool.diameter().mm - 8.0).abs() < 1e-9, "not the drill of 8: {tool:?}");
    assert!(matches!(tool.origin, ToolOrigin::Library(_)), "where the drill came from is lost");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-drill-row"), 1);
    driver.double_click_words(&row).expect("the row of the drilling double-clicked");
    driver.settle().expect("the program comes to rest");
    let chosen = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("tool"))).cloned()).flatten();
    driver.quit();
    let own = qymcad_value::Code::new(&format!("tool-{}", held.op.tool.raw())).expect("a key");
    assert_eq!(chosen, Some(ChoiceKey::of(own)), "the drilling reopened does not stand on its own drill");
}

/// The person's own library "My cutters": one end mill of 6 mm with `flutes` flutes, under the key `key`.
fn own_library(key: &str, flutes: u32) -> String {
    let shape = format!("FlatEnd((diameter: (mm: 6.0), flutes: {flutes}, flute_length: (mm: 22)))");
    let tool = format!("(name: Described, shape: {shape}, made_of: Carbide)");
    format!(
        "ToolLibrary(format: 1, id: \"my-cutters\", name: Typed(\"My cutters\"), \
         tools: [(key: \"{key}\", tool: {tool})])"
    )
}

/// What the library of the person holds after the restart, against the copy of its cutter in the document.
#[derive(Clone, Copy, Debug)]
enum LibraryAfter {
    /// The cutter as the document holds it.
    Same,
    /// Another cutter in place of it, under another key.
    KeyGone,
    /// The file of the library taken away.
    Gone,
    /// The cutter with three flutes in place of two.
    Changed,
}

impl LibraryAfter {
    /// Every case.
    const ALL: [LibraryAfter; 4] =
        [LibraryAfter::Same, LibraryAfter::KeyGone, LibraryAfter::Gone, LibraryAfter::Changed];

    /// The library put in the folder of `home` for the case.
    fn put(self, home: &CheckHome) {
        let folder = Home::under(home.path().to_path_buf()).folder(Folder::Resource(ResourceKind::ToolLibrary));
        let text = match self {
            LibraryAfter::Same => own_library("my-6", 2),
            LibraryAfter::KeyGone => own_library("my-6b", 3),
            LibraryAfter::Changed => own_library("my-6", 3),
            LibraryAfter::Gone => {
                std::fs::remove_file(folder.join("my-cutters.ron")).expect("the library taken away");
                return;
            }
        };
        crate::put_resource(
            home,
            &crate::ResourceFile { kind: ResourceKind::ToolLibrary, name: "my-cutters.ron", text: &text },
        );
    }

    /// The flutes T2 holds after its button: three only when the library holds the cutter changed.
    fn flutes(self) -> u32 {
        match self {
            LibraryAfter::Same | LibraryAfter::KeyGone | LibraryAfter::Gone => 2,
            LibraryAfter::Changed => 3,
        }
    }
}

/// The tool numbered `number` of `section`.
fn numbered(section: &CamSection, number: u32) -> CamTool {
    section.tools().find(|entry| entry.tool.number == number).map(|entry| entry.tool.clone()).expect("the tool")
}

/// What a restart left: the section as it stands, and the home kept for the next case.
struct AfterRestart {
    /// The section after the button.
    section: CamSection,
    /// The home of the program.
    home: CheckHome,
}

/// The document `file` opened again in a program started on `home`, the Machining chosen, the button of the row of T2
/// pressed.
fn updated_after_restart(home: CheckHome, file: &Path, t2: &CamTool) -> AfterRestart {
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts again");
    driver.open(file).expect("the document opened again");
    driver.settle().expect("the program comes to rest");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    qymcad_harness::press_machining(&mut driver).expect("the Machining chosen");
    let words = qymcad_harness::tool_row_words(&driver, t2);
    driver
        .press_row_button(qymcad_harness::RowButton { words: &words, glyph: egui_phosphor::regular::SWAP })
        .expect("the button pressed");
    driver.settle().expect("the program comes to rest");
    let section = cam_section(&driver);
    AfterRestart { section, home: driver.quit_keeping_home() }
}

#[test]
fn the_cross_of_a_tool_no_operation_cuts_with_takes_it_out_and_its_button_updates_it_from_the_persons_library() {
    let home = CheckHome::under(Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-tool-panel").expect("a home");
    LibraryAfter::Same.put(&home);
    let mut driver = Driver::start(Machine::of(home)).expect("the program starts");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::Applied })
        .expect("a contour with the fresh end mill");
    // the person's library stands on the shelf after the built-in one
    contour_with(&mut driver, "(My cutters)");
    let contour = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    crate::row_deleted(&mut driver, &contour);
    let before = cam_section(&driver);
    let t1 = qymcad_harness::tool_row_words(&driver, &numbered(&before, 1));
    driver
        .press_row_button(qymcad_harness::RowButton { words: &t1, glyph: egui_phosphor::regular::X })
        .expect("T1 taken out");
    driver.settle().expect("the program comes to rest");
    let taken = cam_section(&driver);
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("machining-tool-panel.qcad");
    driver.save_as(&file).expect("saved");
    let mut home = driver.quit_keeping_home();
    assert_eq!(before.tools().count(), 2, "GUARD: the fresh end mill and the cutter of the library in the table");
    assert_eq!(numbers(&taken), vec![2], "the contour left does not cut with T2");
    assert_eq!(taken.tools().map(|entry| entry.tool.number).collect::<Vec<_>>(), vec![2], "T1 is not taken out");
    let t2 = numbered(&taken, 2);
    let mut faults = Vec::new();
    for case in LibraryAfter::ALL {
        case.put(&home);
        let after = updated_after_restart(home, &file, &t2);
        home = after.home;
        let updated = after.section;
        let tool = numbered(&updated, 2);
        if tool.record.shape.flutes() != case.flutes() || updated.tools().count() != 1 {
            faults.push(format!("{case:?}: T2 after its button: {tool:?}, {} tools", updated.tools().count()));
        }
        if numbers(&updated) != vec![2] {
            faults.push(format!("{case:?}: the contour does not cut with T2"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE NUMBER OF A TOOL TYPED ON ITS CARD IS ITS PLACE IN THE CHANGER: T2 made T7 as one step, its operation and its
/// program after it; the number of another cutter is refused in words and changes nothing.
#[test]
fn the_number_typed_on_the_card_of_a_tool_is_its_own_and_one_held_by_another_is_refused() {
    let mut driver = crate::start("machining-tool-number");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    contour_with(&mut driver, "Flat end mill 6 mm, 3 flutes");
    let before = cam_section(&driver);
    assert_eq!(numbers(&before), vec![1, 2], "GUARD: two contours by two tools");
    let steps = driver.undo_steps().expect("the steps");
    number_tool(&mut driver, &numbered(&before, 2), "7").expect("the number typed");
    let changed = cam_section(&driver);
    assert_eq!(numbers(&changed), vec![1, 7], "the second contour does not cut with T7");
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the number is not one step");
    let said = driver.harness().told_count();
    number_tool(&mut driver, &numbered(&changed, 7), "1").expect("the number typed");
    let refused = driver.harness().words_since(said);
    let held = qymcad_phrase::Phrase::new(key!("cam-tool-number-held")).with("number", qymcad_phrase::Arg::count(1));
    assert_eq!(refused, vec![driver.harness().say(&held)], "the number of T1 is not refused in words");
    assert_eq!(numbers(&cam_section(&driver)), vec![1, 7], "a number refused changed the table");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(numbers(&cam_section(&driver)), vec![1, 2], "undo did not bring the number back");
    driver.quit();
}

/// TWO CUTTERS OF ONE NUMBER ARE NOT WRITTEN: a project kept by an older version may hold them - the file of two
/// contours with the number of T2 written 1 - and the program would cut the second contour with the first cutter. The
/// program of the setup is refused naming the number twice, and no folder is asked for; the number changed on the
/// card, the programs are written.
#[test]
fn a_project_with_two_cutters_of_one_number_writes_nothing_until_one_is_given_another() {
    let mut driver = crate::start("machining-tool-twice");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    contour_with(&mut driver, "Flat end mill 6 mm, 3 flutes");
    let file = driver.home().file("twice.qcad");
    driver.save_as(&file).expect("saved");
    let limits = qymcad_io::ReadLimits::STANDARD;
    let mut bundle =
        qymcad_io::read_bundle(&std::fs::read(&file).expect("the project"), &limits).expect("the project reads");
    let section = bundle.document.sections.get_mut(&code!("machining")).expect("the section of the Machining");
    let text = String::from_utf8(section.main().to_vec()).expect("text");
    assert_eq!(text.matches("number: 2,").count(), 1, "GUARD: the number of T2 stands once in the section");
    let main = text.replace("number: 2,", "number: 1,").into_bytes().into();
    *section = section.changed(&qymcad_doc::SectionChange { main, put: Vec::new(), drop: Vec::new() });
    std::fs::write(&file, qymcad_io::write_bundle(&bundle, None).expect("written")).expect("the older project");
    driver.open(&file).expect("the older project opened");
    driver.settle().expect("the program comes to rest");
    let held = cam_section(&driver);
    assert_eq!(numbers(&held), vec![1, 1], "GUARD: two cutters of T1");

    let setup = qymcad_harness::plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let asked = driver.harness().os().asked().len();
    crate::write_pressed(&mut driver, &setup);
    let said = driver.harness().told_count();
    driver.press(key!("cam-program-write")).expect("Write");
    driver.settle().expect("the program comes to rest");
    let refused = driver.harness().words_since(said);
    crate::machining_programs::programs_closed(&mut driver);
    let twice = qymcad_phrase::Phrase::new(key!("cam-write-number-twice")).with("number", qymcad_phrase::Arg::count(1));
    let twice = driver.harness().say(&twice);
    assert!(refused.iter().any(|words| words.contains(&twice)), "the number twice is not said: {refused:?}");
    assert_eq!(
        driver.harness().os().asked().len(),
        asked,
        "a folder is asked for a program of two cutters of one number"
    );
    let second = held.operations().nth(1).and_then(|entry| held.tool(entry.op.tool)).expect("the second cutter");
    number_tool(&mut driver, second, "2").expect("the number typed");
    let files = crate::machining_programs::setup_written(&mut driver, 1);
    assert_eq!(files.len(), 2, "the programs are not written once the numbers differ: {files:?}");
    driver.quit();
}

/// A LIST IS FOUND WHOLE EVERY TIME IT IS OPENED: one narrowed by its search to a single row is not laid as short as
/// that row the next time, and what is typed goes into its search.
#[test]
fn a_long_list_chosen_from_by_its_search_opens_whole_again_and_takes_what_is_typed() {
    let mut driver = crate::machining::block_in_hand("machining-tool-list-again", code!("contour"));
    let group = ModeKey::of(code!("tool"));
    for name in ["Bull nose 6 mm", "Ball end mill 6 mm", "Flat end mill 10 mm", "Bull nose 6 mm"] {
        let mode = tool_named(&driver, name);
        driver.set_mode(&mode).unwrap_or_else(|why| panic!("{name} chosen on the bar: {why:?}"));
        driver.settle().expect("the program comes to rest");
        let chosen = driver.harness().held(|tool| tool.state.choice(&group).cloned()).flatten();
        assert_eq!(chosen, Some(mode.choice), "{name} was not chosen");
    }
    driver.quit();
}
