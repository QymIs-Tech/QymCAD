//! THE WINDOW "PROGRAMS", from the click: "Write programs" on the bar opens it on the program of the active setup;
//! with no folder the program says so, "Choose folder" puts up the chooser of a folder beside the saved project and
//! keeps it as one step; the files are then not written yet, "Write" writes one for each operation and they stand
//! written; an operation changed makes its file out of date, "Write all" writes it again and leaves the other as it
//! was; the folder is kept in the project, saved and opened again. A file changed outside the program, or one it never
//! wrote, is said so and replaced only after a question that names it - kept by "Keep them, write the rest"; a list of
//! the files written that cannot be saved is said. A program whose path strikes a clamp is not written, said as a
//! refusal; "Write with clashes" beside it writes it.

use std::path::{Path, PathBuf};

use qymcad_harness::{Driver, Fixture, ProgramsInto, plan_row_words};
use qymcad_home::Chooser;
use qymcad_math::work::{WorkKind, done_here};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::{FieldKey, code};

use crate::machining::{cam_section, enter, reopened};

/// The name of the folder of programs beside the project.
pub(crate) const NC: &str = "NC";

/// THE BLOCK ON ITS SETUP WITH TWO CONTOURS ROUND ITS TOP, saved as a project of its own folder: the folder of the
/// project, where the programs are kept beside.
pub(crate) fn two_contours_saved(driver: &mut Driver) -> PathBuf {
    Fixture::BlockOnSetup.build(driver).expect("the block on its setup");
    crate::applied_on_top(driver, code!("contour"));
    crate::applied_on_top(driver, code!("contour"));
    project_saved(driver)
}

/// The rows of the plan walked by the frames of the window "Programs" of a plan of `count` contours, at rest.
fn rows_walked_open(name: &str, count: usize) -> u64 {
    let mut driver = crate::start(name);
    let _folder = two_contours_saved(&mut driver);
    for _ in 2..count {
        crate::applied_on_top(&mut driver, code!("contour"));
    }
    driver.put_down().expect("nothing in hand");
    let held = cam_section(&driver).operations().count();
    programs_opened(&mut driver);
    let before = done_here();
    driver.frames_seen(FRAMES_OPEN, |_| {});
    let walked = done_here().since(before).of(WorkKind::PlanRowWalked);
    driver.quit();
    assert_eq!(held, count, "GUARD: the contours of the plan");
    walked
}

/// How many frames of the window are counted.
const FRAMES_OPEN: u32 = 5;

/// THE FRAMES OF THE WINDOW OF PROGRAMS WALK THE PLAN SO MANY TIMES, NOT ONCE FOR EACH OPERATION: eight contours take
/// no more than four times the rows two take.
#[test]
fn a_frame_of_the_window_walks_the_plan_as_many_times_whatever_its_length() {
    let two = rows_walked_open("machining-programs-walk-2", 2);
    let eight = rows_walked_open("machining-programs-walk-8", 8);
    assert!(two > 0, "GUARD: no row of the plan is counted");
    assert!(eight <= 4 * two, "two contours walk {two} rows, eight walk {eight}");
}

/// THE PROJECT SAVED as `block.qcad` in a folder of its own, an empty folder of programs [`NC`] made beside it: the
/// folder of the project.
pub(crate) fn project_saved(driver: &mut Driver) -> PathBuf {
    let project = driver.home().file("project/block.qcad");
    let folder = project.parent().expect("the folder of the project").to_path_buf();
    std::fs::create_dir_all(folder.join(NC)).expect("the folders of the project");
    driver.save_as(&project).expect("saved");
    folder
}

/// THE PROGRAMS OF THE SETUP STANDING `place`-th IN THE PLAN WRITTEN AS A PERSON WRITES THEM: the project saved beside
/// its folder of programs ([`project_saved`]), then "Write the program" of the setup's row and "Write" in the window
/// ([`qymcad_harness::programs_written`]). The files written, in order.
pub(crate) fn setup_written(driver: &mut Driver, place: u32) -> Vec<PathBuf> {
    let folder = project_saved(driver).join(NC);
    let into = ProgramsInto { setup: place, folder: &folder };
    let names = qymcad_harness::programs_written(driver, into).expect("the programs of the setup written");
    names.iter().map(|name| folder.join(name)).collect()
}

/// The window "Programs" opened by "Write programs" on the bar.
pub(crate) fn programs_opened(driver: &mut Driver) {
    driver.run_named(qymcad::harness::MACHINING, code!("write")).expect("Write programs");
    driver.settle().expect("the program comes to rest");
    let title = driver.say(key!("cam-programs-title"));
    assert!(driver.window(&title).is_some(), "\"Write programs\" does not open the window of the programs");
}

/// Whether the warning of the Machining is read whole inside the window titled `title`: every line of it within the
/// window, marked by the icon of a warning.
fn warned_in(driver: &Driver, title: Key) -> Result<(), String> {
    let title = driver.say(title);
    let caution = format!("{}{}", egui_phosphor::regular::WARNING, driver.say(key!("cam-caution")));
    let window = driver.window(&title).ok_or_else(|| format!("{title}: not open"))?;
    let seen = &driver.harness().seen().nodes;
    let said = seen.iter().filter(|node| qymcad_harness::words_of(node).is_some_and(|words| words.contains(&caution)));
    let places: Vec<egui::Rect> = said.filter_map(|node| node.bounds).collect();
    match places.iter().find(|place| window.contains(place.center())) {
        None => Err(format!("{title}: the warning is not there, it stands at {places:?}")),
        Some(place) if !window.contains_rect(*place) => Err(format!("{title}: {place:?} runs out of {window:?}")),
        Some(_) => Ok(()),
    }
}

/// THE PERSON IS WARNED THAT THE MACHINING IS IN DEVELOPMENT wherever they come to it: in the window about the program
/// with the add-on off and on, on its page of the settings and over the programs, the whole warning inside each window.
#[test]
fn the_warning_of_the_machining_stands_in_every_window_that_leads_to_a_program() {
    let mut driver = crate::start("machining-caution");
    let mut found = Vec::new();
    let about = [key!("menu-help"), key!("help-about")];
    driver.menu(&about).expect("Help, About");
    driver.settle().expect("the program comes to rest");
    found.push(warned_in(&driver, key!("win-about")));
    let title = driver.say(key!("win-about"));
    crate::windows::close_window(&mut driver, &title);
    let _folder = two_contours_saved(&mut driver);
    driver.put_down().expect("nothing in hand");
    programs_opened(&mut driver);
    found.push(warned_in(&driver, key!("cam-programs-title")));
    programs_closed(&mut driver);
    driver.menu(&about).expect("Help, About");
    driver.settle().expect("the program comes to rest");
    found.push(warned_in(&driver, key!("win-about")));
    crate::windows::close_window(&mut driver, &title);
    driver.settings_page(key!("settings-sec-addons")).expect("the page of the add-ons");
    let name = driver.say(key!("wb-machining"));
    let entry = crate::settings_pages::add_on_page_entry(&driver, &name).expect("the page of the Machining");
    driver.click(entry.center()).expect("the page of the Machining is opened");
    driver.settle().expect("the program comes to rest");
    found.push(warned_in(&driver, key!("win-settings")));
    driver.quit();
    let faults: Vec<String> = found.into_iter().filter_map(Result::err).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The window "Programs" closed by its cross.
pub(crate) fn programs_closed(driver: &mut Driver) {
    let title = driver.say(key!("cam-programs-title"));
    crate::windows::close_window(driver, &title);
}

/// THE WORDS OF THE ROW OF THE FIRST PROGRAM in the tree: its setup and the O-number of its first file, as the plan
/// numbers a setup written whole.
fn program_row(driver: &Driver) -> String {
    let plans = cam_section(driver).program_plans();
    let first = plans.first().and_then(|plan| plan.files.first()).and_then(|file| file.number);
    let setup = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    let row = Phrase::new(key!("cam-program-row"))
        .with("setup", Arg::Text(setup))
        .with("number", Arg::count(first.expect("the O-number of the first file")));
    driver.harness().say(&row)
}

/// A row of the window by the words it shows, and what its mark of the state should say.
#[derive(Clone, Copy)]
struct RowLine<'a> {
    row: &'a str,
    says: &'a str,
}

/// WHETHER THE MARK OF THE STATE ON THE LINE OF THE ROW SHOWING `row` - right of its words - says `says` under the
/// pointer resting on it. The rows of the window stand over the view, so the marks of the plan's rows
/// ([`crate::machining_engrave::row_marked`], left of the view) are not looked at.
fn window_row_says(driver: &mut Driver, line: RowLine<'_>) -> bool {
    let RowLine { row, says } = line;
    let nodes = driver.harness().seen().nodes.clone();
    let Some(at) = nodes.iter().find(|node| node.label.as_deref() == Some(row)).and_then(|node| node.bounds) else {
        return false;
    };
    let on_line: Vec<egui::Rect> = nodes
        .iter()
        .filter_map(|node| node.bounds)
        .filter(|bounds| bounds.min.x >= at.max.x - 1.0 && (at.min.y..=at.max.y).contains(&bounds.center().y))
        .collect();
    for bounds in on_line {
        driver.rest_over(bounds.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        if !driver.widgets(says).is_empty() {
            return true;
        }
    }
    false
}

/// The bytes of `file`.
fn bytes(file: &Path) -> Vec<u8> {
    std::fs::read(file).expect("a program written")
}

/// THE PROGRAMS OF A SETUP KEPT IN THE FOLDER THE WINDOW CHOSE, EACH FILE SAID AS IT STANDS THERE: no folder - the
/// program says so; the folder chosen beside the project - one step, both files not written yet; "Write" - two files,
/// each said written; the step-down of the first contour changed - its file out of date, the other written; "Write
/// all" - the first file written again with other bytes, the second the same; both written. The project saved and
/// opened again holds the folder.
#[test]
fn the_window_of_the_programs_writes_each_file_into_its_folder_and_says_how_each_stands() {
    let mut driver = crate::start("machining-programs-window");
    let beside = two_contours_saved(&mut driver);
    let folder = beside.join(NC);
    programs_opened(&mut driver);
    let program = program_row(&driver);
    let none = driver.say(key!("cam-programs-folder-none"));
    assert!(
        window_row_says(&mut driver, RowLine { row: &program, says: &none }),
        "the program does not say it has no folder"
    );

    let steps = crate::undo_steps(&driver);
    driver.press(key!("cam-programs-choose-folder")).expect("Choose folder");
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    assert_eq!(asked, Some(Chooser::Folder), "\"Choose folder\" does not ask for a folder");
    driver.answer_file(&folder).expect("the folder chosen");
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the folder chosen is not one step");
    assert!(cam_section(&driver).programs_folder().is_some(), "the section keeps no folder of programs");
    let not_yet = driver.say(key!("cam-program-not-written"));
    assert!(
        window_row_says(&mut driver, RowLine { row: &program, says: &not_yet }),
        "the program does not say it is not written yet"
    );

    driver.press(key!("cam-program-write")).expect("Write");
    driver.settle().expect("the files are written");
    let files = qymcad_harness::files_in(&folder);
    assert_eq!(files.len(), 2, "one file for each contour: {files:?}");
    let written = driver.say(key!("cam-program-written"));
    for file in &files {
        assert!(window_row_says(&mut driver, RowLine { row: file, says: &written }), "`{file}` is not said written");
    }
    let first = bytes(&folder.join(&files[0]));
    let second = bytes(&folder.join(&files[1]));

    programs_closed(&mut driver);
    reopened(&mut driver, key!("cam-plan-contour-row"));
    driver.type_field(&FieldKey::of(code!("step-down")), "0.7").expect("the step-down typed");
    enter(&mut driver);
    programs_opened(&mut driver);
    let out_of_date = driver.say(key!("cam-program-out-of-date"));
    let stale = window_row_says(&mut driver, RowLine { row: &files[0], says: &out_of_date });
    assert!(stale, "the file of the contour changed is not said out of date");
    assert!(
        window_row_says(&mut driver, RowLine { row: &files[1], says: &written }),
        "the file of the other contour is not said written"
    );
    driver.press(key!("cam-programs-write-all")).expect("Write all");
    driver.settle().expect("the files are written");
    assert_eq!(qymcad_harness::files_in(&folder), files, "\"Write all\" wrote other files");
    assert_ne!(bytes(&folder.join(&files[0])), first, "the file out of date is not written again");
    assert_eq!(bytes(&folder.join(&files[1])), second, "the file written is changed");
    for file in &files {
        assert!(
            window_row_says(&mut driver, RowLine { row: file, says: &written }),
            "`{file}` is not said written after \"Write all\""
        );
    }
    programs_closed(&mut driver);

    let saved = beside.join("block.qcad");
    driver.save_as(&saved).expect("saved");
    driver.open(&saved).expect("opened");
    driver.settle().expect("the program comes to rest");
    let kept = cam_section(&driver).programs_folder().cloned();
    assert!(kept.is_some(), "the folder of programs is not kept in the project");
    driver.quit();
}

/// THE FOLDER OF PROGRAMS IS ONE STEP OF ITS OWN: chosen, undone - no folder - and redone - the same folder.
#[test]
fn the_folder_of_programs_chosen_is_undone_and_redone_as_one_step() {
    let mut driver = crate::start("machining-programs-folder-undo");
    let beside = two_contours_saved(&mut driver);
    programs_opened(&mut driver);
    driver.press(key!("cam-programs-choose-folder")).expect("Choose folder");
    driver.answer_file(&beside.join(NC)).expect("the folder chosen");
    let chosen = cam_section(&driver).programs_folder().cloned();
    assert!(chosen.is_some(), "GUARD: the folder is kept");
    programs_closed(&mut driver);
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).programs_folder(), None, "undo leaves the folder chosen");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(cam_section(&driver).programs_folder().cloned(), chosen, "redo does not choose the same folder");
    driver.quit();
}

/// How a file of a program comes to hold bytes the program did not write there last.
#[derive(Clone, Copy, Debug)]
enum Outside {
    /// A line added to it by hand.
    ChangedByHand,
    /// Another's file of its name: the ledger of the folder gone, the bytes another's.
    NeverWritten,
}

/// A FILE CHANGED OUTSIDE THE PROGRAM IS REPLACED ONLY AFTER A QUESTION THAT NAMES IT, for a file changed by hand and
/// for one the program never wrote: written, then the first file changed outside - its row says so; "Write all" asks,
/// naming the file; No - the bytes of the person stay; "Keep them, write the rest" - they stay still; Yes - the bytes
/// of the program, the row says written.
#[test]
fn a_file_changed_outside_the_program_is_replaced_only_after_a_question_that_names_it() {
    let mut driver = crate::start("machining-programs-outside");
    let folder = two_contours_saved(&mut driver).join(NC);
    programs_opened(&mut driver);
    driver.press(key!("cam-programs-choose-folder")).expect("Choose folder");
    driver.answer_file(&folder).expect("the folder chosen");
    driver.press(key!("cam-program-write")).expect("Write");
    driver.settle().expect("the files are written");
    let files = qymcad_harness::files_in(&folder);
    let first = folder.join(&files[0]);
    let written = bytes(&first);
    let said_written = driver.say(key!("cam-program-written"));
    let changed = driver.say(key!("cam-program-changed-outside"));
    let asked = Phrase::new(key!("replace-files-changed"))
        .with("names", Arg::List(vec![Arg::Text(files[0].clone())]))
        .with("folder", Arg::path(&folder));
    let question = driver.harness().say(&asked);
    for outside in [Outside::ChangedByHand, Outside::NeverWritten] {
        let mine = match outside {
            Outside::ChangedByHand => [written.as_slice(), b"(a line of mine)\n"].concat(),
            Outside::NeverWritten => {
                std::fs::remove_file(qymcad_home::WrittenLedger::path_in(&folder)).expect("the ledger taken away");
                b"%\nO9999 (another's)\nM30\n%\n".to_vec()
            }
        };
        std::fs::write(&first, &mine).expect("the file changed outside the program");
        programs_closed(&mut driver);
        programs_opened(&mut driver);
        let row = RowLine { row: &files[0], says: &changed };
        assert!(window_row_says(&mut driver, row), "{outside:?}: the file is not said changed outside the program");
        for answer in [key!("confirm-no"), key!("replace-keep-changed")] {
            driver.press(key!("cam-programs-write-all")).expect("Write all");
            driver.settle().expect("the question stands");
            assert!(!driver.widgets(&question).is_empty(), "{outside:?}: no question naming the file");
            driver.press(answer).expect("the answer pressed");
            driver.settle().expect("the program comes to rest");
            assert_eq!(bytes(&first), mine, "{outside:?}: {answer:?} replaced the file changed outside");
        }
        driver.press(key!("cam-programs-write-all")).expect("Write all");
        driver.settle().expect("the question stands");
        driver.press(key!("confirm-yes")).expect("Yes");
        driver.settle().expect("the files are written");
        assert_eq!(bytes(&first), written, "{outside:?}: Yes did not write the program over the file");
        let row = RowLine { row: &files[0], says: &said_written };
        assert!(window_row_says(&mut driver, row), "{outside:?}: the file is not said written after Yes");
    }
    driver.quit();
}

/// A LIST OF THE FILES WRITTEN THAT CANNOT BE SAVED IS SAID: a folder in the place of the list of the folder of
/// programs, "Write" - the files are written, and a warning names the folder.
#[test]
fn a_list_of_the_files_written_that_cannot_be_saved_is_said_and_the_files_still_written() {
    let mut driver = crate::start("machining-programs-ledger-unwritten");
    let folder = two_contours_saved(&mut driver).join(NC);
    std::fs::create_dir_all(qymcad_home::WrittenLedger::path_in(&folder)).expect("a folder in the list's place");
    programs_opened(&mut driver);
    driver.press(key!("cam-programs-choose-folder")).expect("Choose folder");
    driver.answer_file(&folder).expect("the folder chosen");
    driver.press(key!("cam-program-write")).expect("Write");
    driver.settle().expect("the files are written");
    let warned =
        driver.harness().say(&Phrase::new(key!("session-ledger-unwritten")).with("folder", Arg::path(&folder)));
    let told = driver.harness().told().iter().any(|told| told.words == warned);
    let files = qymcad_harness::files_in(&folder);
    driver.quit();
    assert_eq!(files.len(), 2, "the files are not written: {files:?}");
    assert!(told, "the list of the files written that cannot be saved is not said");
}

/// A PROGRAM THAT STRIKES A CLAMP IS WRITTEN ONLY WHEN ASKED WITH THE CLASHES: a strap put across the contours,
/// "Write" - no file, a refusal said; "Write with clashes" beside the program - both files written.
#[test]
fn a_program_that_strikes_a_clamp_is_refused_and_written_only_by_write_with_clashes() {
    let mut driver = crate::start("machining-programs-clashed");
    let folder = two_contours_saved(&mut driver).join(NC);
    crate::machining_clamps::strap_over_the_contour(&mut driver);
    let struck = crate::machining_clamps::strikes_on_the_plate(&mut driver);
    assert_eq!(struck.phrase.key.text(), "cam-fixture-strikes", "GUARD: the strap strikes the contours: {struck:?}");
    enter(&mut driver);
    driver.put_down().expect("the clamp tool put down");
    programs_opened(&mut driver);
    driver.press(key!("cam-programs-choose-folder")).expect("Choose folder");
    driver.answer_file(&folder).expect("the folder chosen");
    driver.settle().expect("the program comes to rest");
    let told = driver.harness().told().len();
    let refused =
        |driver: &Driver| driver.harness().told().iter().skip(told).any(|one| one.tone == qymcad_phrase::Tone::Refusal);
    for _ in 0..60 {
        driver.press(key!("cam-program-write")).expect("Write");
        driver.settle().expect("the program comes to rest");
        if refused(&driver) {
            break;
        }
    }
    let refused_now = refused(&driver);
    let unwritten = qymcad_harness::files_in(&folder);
    // the window offers the button once its own check of the paths against the clamp is done, frames after the refusal
    let button = driver.harness().say(&Phrase::new(key!("cam-write-clashed")));
    for _ in 0..60 {
        if !driver.widgets(&button).is_empty() {
            break;
        }
        driver.settle().expect("the program comes to rest");
    }
    driver.press(key!("cam-write-clashed")).expect("Write with clashes");
    driver.settle().expect("the files are written");
    let written = qymcad_harness::files_in(&folder);
    driver.quit();
    assert!(refused_now, "a program that strikes a clamp is not refused");
    assert!(unwritten.is_empty(), "files written past the clash: {unwritten:?}");
    assert_eq!(written.len(), 2, "\"Write with clashes\" does not write the program: {written:?}");
}

/// THE TURN OF THE SPINDLE CHOSEN AT A CONTOUR IS THE ONE ITS PROGRAM TURNS ON, from the click: over both buttons, the
/// contour of the block cut with "M3" or "M4" pressed after the spindle speed writes a program that turns the spindle
/// on by that word and never by the other. Reported behaviour: the spindle turned clockwise in every operation.
#[test]
fn the_turn_of_the_spindle_pressed_at_a_contour_is_the_word_its_program_turns_the_spindle_on_by() {
    for turn in
        [Turned { choice: "clockwise", word: "M3", other: "M4" }, Turned { choice: "counter", word: "M4", other: "M3" }]
    {
        let mut driver = crate::machining::block_in_hand("machining-spindle-turn", code!("contour"));
        let mode = qymcad_tool::ModeIs {
            group: qymcad_tool::ModeKey::of(code!("spindle-turn")),
            choice: qymcad_tool::ChoiceKey::new(turn.choice).expect("a code"),
        };
        driver.set_mode(&mode).expect("the turn of the spindle pressed");
        enter(&mut driver);
        let files = setup_written(&mut driver, 1);
        let text: String = files.iter().map(|file| std::fs::read_to_string(file).expect("a program")).collect();
        driver.quit();
        let words: Vec<&str> = text.split_whitespace().collect();
        assert!(
            words.contains(&turn.word),
            "{}: the program does not turn the spindle on by {}",
            turn.choice,
            turn.word
        );
        assert!(!words.contains(&turn.other), "{}: the program turns the spindle by {}", turn.choice, turn.other);
    }
}

/// A turn of the spindle pressed: the code of its choice, the word of the program it writes and the other one.
struct Turned {
    choice: &'static str,
    word: &'static str,
    other: &'static str,
}

/// A PROGRAM FOR A MACHINE THAT CHANGES TOOLS BY HAND TELLS THE OPERATOR TO CHANGE THE TOOL AND TOUCH IT OFF FOR Z,
/// before the change, from the click: over a machine of each kind chosen for the project, the contour of the block at
/// 10000 rpm writes a program that says it for a machine changed by hand, before the first word of the change, and
/// says nothing of it for a machine of a changer. Reported behaviour: a router changed through an ER collet had no word
/// in its program to change the tool and touch it off.
#[test]
fn a_program_for_a_machine_changing_tools_by_hand_says_to_change_the_tool_and_touch_it_off_before_the_change() {
    for case in [
        Changed { machine: "typical-hobby", by_hand: Hand::Said },
        Changed { machine: "haas-vf-2ss", by_hand: Hand::Silent },
    ] {
        let mut driver = crate::start(&format!("machining-change-{}", case.machine));
        let said = driver.harness().say(&Phrase::new(key!("cam-change-by-hand")).with("number", Arg::count(1)));
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        qymcad_harness::choose_machine(&mut driver, &crate::machining::machine(case.machine))
            .expect("a machine chosen");
        let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
        let run = qymcad_harness::RunOn { aim: &top, command: code!("contour"), ends: qymcad_harness::RunEnds::InHand };
        qymcad_harness::run_on(&mut driver, run).expect("the contour in hand");
        // a speed both machines turn: the router no slower than 10000 rpm, the changer no faster than 12000
        driver.type_field(&FieldKey::of(code!("spindle")), "10000").expect("the speed typed");
        enter(&mut driver);
        let files = setup_written(&mut driver, 1);
        let text: String = files.iter().map(|file| std::fs::read_to_string(file).expect("a program")).collect();
        driver.quit();
        let note = text.lines().position(|line| line.contains(said.as_str()));
        let spindle_off =
            text.lines().position(|line| line.split_whitespace().any(|word| word == "M5" || word == "M6"));
        match case.by_hand {
            Hand::Said => {
                let note = note.unwrap_or_else(|| panic!("{}: no word to change the tool in\n{text}", case.machine));
                assert!(
                    spindle_off.is_some_and(|change| note < change),
                    "{}: said after the change\n{text}",
                    case.machine
                );
            }
            Hand::Silent => assert!(note.is_none(), "{}: a changer told to change by hand\n{text}", case.machine),
        }
    }
}

/// A machine chosen and what its program says of a change of the tool.
struct Changed {
    machine: &'static str,
    by_hand: Hand,
}

/// Whether a program tells the operator to change the tool by hand.
#[derive(Clone, Copy)]
enum Hand {
    /// It tells it.
    Said,
    /// It says nothing of it.
    Silent,
}
