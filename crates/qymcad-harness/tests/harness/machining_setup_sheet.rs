//! THE SETUP SHEET OF A SETUP, from the click: the entry "Write the setup sheet" of the menu of the row of the setup
//! asks for the folder of programs first where the project has none, then writes the page beside the programs, named
//! by the setup: every operation of the setup in the order of the plan, the heading of the tools and the two pictures
//! of the stock on the table, once, by itself, as soon as its paths and pictures are drawn - one press, its bar shown
//! meanwhile; written again over itself after one question it is the same bytes. The changes of the cutter are counted
//! by the time typed on the card of the machine. The pictures mark the zero with its axes, their letters and its
//! offset; the head names the project, the machine, its controller, the offset, the programs and the day. A setup of
//! no operation is refused in words and no page is written.

use std::path::{Path, PathBuf};

use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, Shade, drawn_in, plan_row_words};
use qymcad_home::{Chooser, ResourceKind};
use qymcad_io::data_uri::bytes_of_base64;
use qymcad_phrase::{Arg, DisplayName, Key, Phrase, key};
use qymcad_raster::{Picture, PixelAt};
use qymcad_scheme::Role;
use qymcad_tool::{FieldKey, code};

use crate::machining_programs::{NC, two_contours_saved};

/// The entry "Write the setup sheet" of the menu of the row of the first setup pressed.
pub(crate) fn sheet_pressed(driver: &mut Driver) {
    let setup = plan_row_words(driver, key!("cam-plan-setup-row"), 1);
    crate::of_the_row(driver, &setup, key!("cam-menu-write-sheet"));
    driver.settle().expect("the program comes to rest");
}

/// The pages written into `folder`.
pub(crate) fn pages_in(folder: &Path) -> Vec<String> {
    qymcad_harness::files_in(folder)
        .into_iter()
        .filter(|name| Path::new(name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("html")))
        .collect()
}

/// THE SHEET OF THE FIRST SETUP WRITTEN into `folder` by one press: the page stands once the program came to rest,
/// written by itself as its paths and pictures are drawn, with no second press.
fn sheet_written(driver: &mut Driver, folder: &Path) -> PathBuf {
    sheet_pressed(driver);
    match pages_in(folder).first() {
        Some(page) => folder.join(page),
        None => panic!("the setup sheet is not written by one press: {:?}", driver.harness().words_since(0)),
    }
}

/// THE SHEET OF A SETUP OF TWO CONTOURS: the entry with no folder of programs asks for one first; the page then stands
/// beside the programs, named by the setup; it names both contours in the order of the plan, holds the heading of the
/// tools and two pictures; pressed again, the question before a file is replaced is answered Yes and the page is the
/// same bytes.
#[test]
fn the_setup_sheet_is_written_beside_the_programs_names_the_operations_in_order_and_is_the_same_written_twice() {
    let mut driver = crate::start("machining-setup-sheet");
    let folder = two_contours_saved(&mut driver).join(NC);
    sheet_pressed(&mut driver);
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    assert_eq!(asked, Some(Chooser::Folder), "the sheet with no folder of programs does not ask for one");
    driver.answer_file(&folder).expect("the folder chosen");
    assert!(pages_in(&folder).is_empty(), "the sheet is written before it is asked for again");

    let file = sheet_written(&mut driver, &folder);
    // written once by itself: no question of a file replaced, one page, and the bar of the wait gone
    let question = driver.say(key!("win-replace-q"));
    assert!(driver.widgets(&question).is_empty(), "the sheet written by itself is written twice");
    assert_eq!(pages_in(&folder).len(), 1, "the sheet written by itself makes more than one file");
    assert!(!bar_stands(&driver), "the bar of the sheet stands after it is written");
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let title = driver.harness().say(&Phrase::new(key!("cam-sheet-title")).with("setup", Arg::Text(setup)));
    let name = file.file_name().and_then(|name| name.to_str()).map(str::to_owned);
    assert_eq!(name, Some(format!("{title}.html")), "the sheet is not named by its setup");
    let page = std::fs::read_to_string(&file).expect("the sheet");
    let contours: Vec<String> =
        [1, 2].iter().map(|place| plan_row_words(&driver, key!("cam-plan-contour-row"), *place)).collect();
    let at = |words: &str| page.find(words).unwrap_or_else(|| panic!("`{words}` is not on the sheet"));
    assert!(at(&contours[0]) < at(&contours[1]), "the operations stand out of the order of the plan");
    assert!(page.contains(&driver.say(key!("cam-sheet-tools"))), "the sheet has no table of the tools");
    assert_eq!(page.matches("data:image/png;base64,").count(), 2, "the two pictures of the stock on the table");

    let first = std::fs::read(&file).expect("the sheet");
    // pressed again once: the question stands as soon as the pictures are drawn again
    sheet_pressed(&mut driver);
    assert!(!driver.widgets(&question).is_empty(), "the sheet written again asks nothing before its file is replaced");
    driver.press(key!("confirm-yes")).expect("the question before the file is replaced answered Yes");
    driver.settle().expect("the program comes to rest");
    assert_eq!(pages_in(&folder).len(), 1, "written again the sheet makes another file");
    assert_eq!(std::fs::read(&file).expect("the sheet"), first, "the sheet written twice differs");
    driver.quit();
}

/// The pictures the page `page` holds, in their order.
fn pictures_of(page: &str) -> Vec<Picture> {
    page.split("data:image/png;base64,")
        .skip(1)
        .map(|rest| {
            let text = rest.split('"').next().unwrap_or_default();
            let png = bytes_of_base64(text).expect("the bytes of a picture");
            Picture::from_png(&png).expect("a picture reads")
        })
        .collect()
}

/// How far a channel of a pixel may stand from the colour of an axis: the paths of the picture are drawn in colours as
/// near as 10 to those of X and Y.
const NEAR: u8 = 6;

/// How far the marks of a colour reach over a picture, pixels: the longer side of the box round its pixels of it.
fn reach_of(picture: &Picture, colour: egui::Color32) -> u32 {
    let size = picture.size();
    let shade = Shade { colour, within: NEAR };
    let lit: Vec<PixelAt> = (0..size.height)
        .flat_map(|row| (0..size.width).map(move |column| PixelAt { column, row }))
        .filter(|at| picture.at(*at).is_some_and(|pixel| drawn_in(pixel, shade)))
        .collect();
    let span = |along: fn(&PixelAt) -> u32| {
        let first = lit.iter().map(along).min().unwrap_or(0);
        lit.iter().map(along).max().unwrap_or(0) - first
    };
    span(|at| at.column).max(span(|at| at.row))
}

/// How far an axis lying across the sight reaches at least with its letter, pixels: 48 of its shaft, 9 to the middle of
/// the letter; its tip alone ends 51 from the zero.
const LETTERED_REACH: u32 = 55;

/// How far an axis seen at a slant reaches at least, pixels.
const SLANTED_REACH: u32 = 20;

/// THE PICTURES OF THE SHEET MARK THE ZERO WITH ITS AXES: from above X and Y run their whole length, each with its
/// letter past its tip, and Z points at the eye; from the corner all three are seen.
#[test]
fn the_pictures_of_the_setup_sheet_mark_the_zero_with_its_axes_and_their_letters() {
    let mut driver = crate::start("machining-setup-sheet-zero");
    let folder = two_contours_saved(&mut driver).join(NC);
    sheet_pressed(&mut driver);
    driver.answer_file(&folder).expect("the folder chosen");
    let file = sheet_written(&mut driver, &folder);
    let page = std::fs::read_to_string(&file).expect("the sheet");
    let colour = |role| driver.role_colour(role).expect("the colours of the scheme");
    let axes = [colour(Role::AxisX), colour(Role::AxisY), colour(Role::AxisZ)];
    driver.quit();
    let pictures = pictures_of(&page);
    let [corner, top] = pictures.as_slice() else { panic!("{} pictures on the sheet", pictures.len()) };
    let slanted: Vec<u32> = axes.iter().map(|axis| reach_of(corner, *axis)).collect();
    assert!(slanted.iter().all(|reach| *reach >= SLANTED_REACH), "the axes from the corner reach {slanted:?} px");
    let across: Vec<u32> = axes.iter().take(2).map(|axis| reach_of(top, *axis)).collect();
    assert!(
        across.iter().all(|reach| *reach >= LETTERED_REACH),
        "X and Y with their letters from above reach {across:?} px"
    );
}

/// A built-in machine and what its programs are called by.
struct Head {
    /// Its id.
    machine: &'static str,
    /// Its name as the profile gives it.
    name: DisplayName,
    /// The name of its controller.
    controller: &'static str,
    /// A speed its spindle turns at, a minute.
    spindle: &'static str,
    /// What the operator calls a program by.
    called: Called,
}

/// What an operator calls a program by.
enum Called {
    /// The O-number the file carries.
    Number,
    /// The name of the file, which carries no number.
    File,
}

/// THE HEAD OF THE SHEET SAYS WHAT IT IS WRITTEN FOR: the project by its file, the machine chosen, its controller, the
/// offset of the zero, the programs and the day - over a machine whose controller numbers its programs, by the numbers
/// the files written carry, and one whose controller does not, by the names of the files written.
#[test]
fn the_head_of_the_setup_sheet_names_the_project_the_machine_the_controller_the_programs_and_the_day() {
    let mut faults = Vec::new();
    for case in [
        Head {
            machine: "typical-hobby",
            name: DisplayName::Made(Phrase::new(key!("cam-machine-typical-hobby"))),
            controller: "GRBL 1.1",
            spindle: "10000",
            called: Called::File,
        },
        Head {
            machine: "haas-mini-mill",
            name: DisplayName::Given("Haas Mini Mill".to_owned()),
            controller: "Haas NGC",
            spindle: "4000",
            called: Called::Number,
        },
        Head {
            machine: "typical-vmc",
            name: DisplayName::Made(Phrase::new(key!("cam-machine-typical-vmc"))),
            controller: "Fanuc 0i",
            spindle: "4000",
            called: Called::Number,
        },
    ] {
        let mut driver = crate::start(&format!("machining-setup-sheet-head-{}", case.machine));
        Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
        qymcad_harness::choose_machine(&mut driver, &crate::machining::machine(case.machine)).expect("the machine");
        for _contour in 0..2 {
            let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
            let run = RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand };
            qymcad_harness::run_on(&mut driver, run).expect("the contour in hand");
            driver.type_field(&FieldKey::of(code!("spindle")), case.spindle).expect("the speed typed");
            driver.enter().expect("Enter");
            driver.settle().expect("the program comes to rest");
        }
        let files = crate::machining_programs::setup_written(&mut driver, 1);
        assert_eq!(files.len(), 2, "GUARD: a program for each contour: {files:?}");
        let programs: Vec<String> = files.iter().map(|file| called(file, &case.called)).collect();
        let folder = files[0].parent().expect("the folder of programs").to_path_buf();
        let before = qymcad_home::UnixSecs::now().local_date();
        let page = std::fs::read_to_string(sheet_written(&mut driver, &folder)).expect("the sheet");
        let day = fact_of(&driver, &page, key!("cam-sheet-day"));
        // written across midnight the sheet may name either day
        if ![before, qymcad_home::UnixSecs::now().local_date()].contains(&day) {
            faults.push(format!("{}: written on `{day}`", case.machine));
        }
        let shown = case.name.said(&|phrase| driver.harness().say(phrase));
        let wanted = [
            Fact { name: key!("cam-sheet-project"), value: "block.qcad".to_owned() },
            Fact { name: key!("cam-sheet-machine"), value: shown },
            Fact { name: key!("cam-sheet-controller"), value: case.controller.to_owned() },
            Fact { name: key!("cam-sheet-offset"), value: "G54".to_owned() },
            Fact { name: key!("cam-sheet-programs"), value: programs.join(", ") },
            Fact { name: key!("cam-sheet-time-changes"), value: "0".to_owned() },
        ];
        for fact in wanted {
            let said = fact_of(&driver, &page, fact.name);
            if said != fact.value {
                faults.push(format!("{}, {}: `{said}`, not `{}`", case.machine, driver.say(fact.name), fact.value));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the program in `file` is called by: the O-number it carries, or its name - one that carries none.
fn called(file: &Path, by: &Called) -> String {
    let text = std::fs::read_to_string(file).expect("a program");
    let number = text.split_whitespace().find(|word| {
        word.strip_prefix('O').is_some_and(|digits| !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
    });
    match by {
        Called::Number => number.unwrap_or_else(|| panic!("GUARD: no O-number in\n{text}")).to_owned(),
        Called::File => {
            assert_eq!(number, None, "GUARD: an O-number in\n{text}");
            file.file_name().and_then(|name| name.to_str()).expect("the name of the file").to_owned()
        }
    }
}

/// A fact looked for on the sheet.
struct Fact {
    /// The key of its name.
    name: Key,
    /// Its value.
    value: String,
}

/// A SETUP OF NO OPERATION HAS NO SHEET: the folder of programs chosen by the entry of the sheet itself, the entry of
/// the setup says why in words and no page is written.
#[test]
fn the_sheet_of_a_setup_of_no_operation_is_refused_in_words_and_nothing_is_written() {
    let mut driver = crate::start("machining-setup-sheet-empty");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let project = driver.home().file("empty/block.qcad");
    let folder = project.parent().expect("the folder of the project").join(NC);
    std::fs::create_dir_all(&folder).expect("the folders of the project");
    driver.save_as(&project).expect("saved");
    sheet_pressed(&mut driver);
    let asked = driver.harness().os().asked().last().map(|ask| ask.chooser);
    assert_eq!(asked, Some(Chooser::Folder), "the sheet with no folder of programs does not ask for one");
    driver.answer_file(&folder).expect("the folder chosen");
    let said = driver.harness().told_count();
    sheet_pressed(&mut driver);
    // said by the sheet itself, or by the entry greyed for a setup with nothing to write
    let told = driver.harness().words_since(said);
    assert!(!told.is_empty(), "the sheet of the empty setup is refused without a word");
    assert!(pages_in(&folder).is_empty(), "a sheet is written of a setup of no operation");
    driver.quit();
}

/// Whether the bar of a sheet kept waiting stands: words beginning as its caption does, before its counts.
fn bar_stands(driver: &Driver) -> bool {
    let caption = driver
        .harness()
        .say(&Phrase::new(key!("cam-sheet-drawing")).with("done", Arg::count(0_u32)).with("of", Arg::count(0_u32)));
    let before: String = caption.chars().take_while(|letter| !letter.is_ascii_digit()).collect();
    driver
        .harness()
        .seen()
        .nodes
        .iter()
        .any(|node| qymcad_harness::words_of(node).is_some_and(|words| words.starts_with(&before)))
}

/// A SHEET ASKED AND LEFT FOR THE CAD IS WRITTEN ALL THE SAME: the folder of programs chosen, the entry pressed and the
/// CAD chosen on the path bar at once, before its pictures are drawn; once the program comes to rest the page stands
/// beside the programs. Reported behaviour: the sheet waited until the Machining was chosen again.
#[test]
fn a_sheet_asked_and_left_for_the_cad_is_written_as_soon_as_its_pictures_are_drawn() {
    let mut driver = crate::start("machining-setup-sheet-left");
    let folder = two_contours_saved(&mut driver).join(NC);
    sheet_pressed(&mut driver);
    driver.answer_file(&folder).expect("the folder chosen");
    let setup = plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    let row = driver.widgets(&setup).into_iter().find_map(|node| node.bounds).expect("the row of the setup");
    // the entry and the path bar pressed one after the other, the program not waited for between them: the CAD is
    // chosen while the pictures of the sheet are still being drawn. The entry is the one the menu opened, not a
    // button of the same words elsewhere
    let words = driver.say(key!("cam-menu-write-sheet"));
    let before: Vec<_> = driver.widgets(&words).into_iter().map(|node| node.bounds).collect();
    driver.click_with(row.center(), qymcad_harness::Button::Secondary).expect("the menu of the row");
    let opened = driver.widgets(&words).into_iter().map(|node| node.bounds).filter(|bounds| !before.contains(bounds));
    let entry = opened.flatten().last().expect("the entry of the sheet in the menu");
    driver.click_now(entry.center(), qymcad_harness::Button::Primary);
    // the Machining pressed again on the path bar gives the window back to the CAD
    let machining = driver.place_of(&driver.say(key!("wb-machining"))).expect("the Machining on the path bar");
    driver.click_now(machining, qymcad_harness::Button::Primary);
    assert!(pages_in(&folder).is_empty(), "GUARD: the CAD is chosen before the pictures of the sheet are drawn");
    driver.settle().expect("the program comes to rest");
    assert_ne!(
        driver.harness().bench().map(|bench| bench.as_str().to_owned()),
        Some(qymcad::harness::MACHINING.to_owned())
    );
    let pages = pages_in(&folder);
    driver.quit();
    assert_eq!(pages.len(), 1, "the sheet asked and left for the CAD is not written: {pages:?}");
}

/// The value standing beside the words of `name` among the facts of the sheet `page`.
fn fact_of(driver: &Driver, page: &str, name: Key) -> String {
    let words = driver.say(name);
    let after = page.split_once(&format!("<th>{words}</th><td>")).map(|parts| parts.1);
    let value = after.and_then(|after| after.split_once("</td>")).map(|parts| parts.0.to_owned());
    value.unwrap_or_else(|| panic!("`{words}` is not among the facts of the sheet"))
}

/// The seconds a time of a sheet says: `m:ss`, or `h:mm:ss`.
fn seconds_said(time: &str) -> u32 {
    time.split(':').fold(0, |whole, part| {
        whole * 60 + part.trim().parse::<u32>().unwrap_or_else(|why| panic!("`{time}` is no time: {why}"))
    })
}

/// The sheet of the first setup written over the one in `folder`, the question before it is replaced answered Yes.
fn sheet_replaced(driver: &mut Driver, folder: &Path) -> String {
    sheet_pressed(driver);
    driver.press(key!("confirm-yes")).expect("the question before the file is replaced answered Yes");
    driver.settle().expect("the program comes to rest");
    let pages = pages_in(folder);
    assert_eq!(pages.len(), 1, "written again the sheet makes another file: {pages:?}");
    std::fs::read_to_string(folder.join(&pages[0])).expect("the sheet")
}

/// THE CHANGES OF THE CUTTER ARE COUNTED BY THE TIME TYPED ON THE CARD OF THE MACHINE, from the click: two contours by
/// two cutters make one change. With no machine chosen the sheet says so, on a machine that does not say how long a
/// change takes it says that; both count the paths alone. The router copied as the person's own, thirty seconds typed
/// into "Time of one change" and the copy chosen, the sheet says one change and its time, and the whole time is longer
/// by it.
#[test]
fn the_time_of_a_change_typed_on_the_card_of_the_machine_is_counted_on_the_sheet_and_one_not_told_is_said() {
    let mut driver = crate::start("machining-setup-sheet-changes");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    crate::applied_on_top(&mut driver, code!("contour"));
    crate::machining_tools::contour_with(&mut driver, "Flat end mill 6 mm, 3 flutes");
    let folder = crate::machining_programs::project_saved(&mut driver).join(NC);
    sheet_pressed(&mut driver);
    driver.answer_file(&folder).expect("the folder chosen");
    let changes = key!("cam-sheet-time-changes");
    let whole = key!("cam-sheet-time-total");
    let one = |driver: &Driver, words: Key| driver.harness().say(&Phrase::new(words).with("count", Arg::count(1)));

    let file = sheet_written(&mut driver, &folder);
    let unbound = std::fs::read_to_string(&file).expect("the sheet");
    assert_eq!(fact_of(&driver, &unbound, changes), one(&driver, key!("cam-sheet-changes-no-machine")));

    qymcad_harness::choose_machine(&mut driver, &crate::machining::machine("generic-router")).expect("the router");
    let untold = sheet_replaced(&mut driver, &folder);
    assert_eq!(fact_of(&driver, &untold, changes), one(&driver, key!("cam-sheet-changes-untold")));

    crate::machining_library::open(&mut driver, key!("cam-kits-machines"));
    driver.press_words(&driver.say(key!("cam-machine-generic-router"))).expect("the router in the list");
    crate::machining_library::pressed(&mut driver, key!("cam-kit-copy"));
    crate::machining_library::typed(&mut driver, key!("cam-machine-field-change-time"), "30");
    // the button stands at the top of the card, scrolled out of sight by the field typed into: the wheel turned back
    // over the card itself, the middle column of the window
    let caption = driver.widget(&driver.say(key!("cam-machine-field-change-time"))).and_then(|node| node.bounds);
    driver.wheel(caption.expect("the field of the time").center(), 40.0).expect("the card wheeled up");
    crate::machining_library::pressed(&mut driver, key!("cam-kit-save"));
    let copy = crate::resource_files(&driver, ResourceKind::Machine).into_iter().next().expect("the copy written");
    let bytes = crate::resource_bytes(&driver, ResourceKind::Machine, &copy).expect("the copy written");
    let mine = qymcad_post::Machine::parse(&bytes).expect("the copy reads");
    let taken = mine.change_time().map(qymcad_toolpath::ChangeSeconds::get);
    assert_eq!(taken, Some(30.0), "the time typed is not written: {}", String::from_utf8_lossy(&bytes));
    let title = driver.say(key!("cam-kits-title"));
    crate::windows::close_window(&mut driver, &title);
    qymcad_harness::choose_machine(&mut driver, &crate::machining::machine(mine.id().as_str())).expect("the copy");
    let told = sheet_replaced(&mut driver, &folder);
    let said = Phrase::new(key!("cam-sheet-changes-told"))
        .with("count", Arg::count(1))
        .with("time", Arg::Clock(std::time::Duration::from_secs(30)));
    assert_eq!(fact_of(&driver, &told, changes), driver.harness().say(&said));
    let time = |page: &str| seconds_said(&fact_of(&driver, page, whole));
    assert_eq!(time(&unbound), time(&untold), "a change not told is counted");
    assert_eq!(time(&told), time(&untold) + 30, "the change is not in the whole time");
    driver.quit();
}
