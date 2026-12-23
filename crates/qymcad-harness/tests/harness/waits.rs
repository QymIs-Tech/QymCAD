//! WHAT THE WINDOW SHOWS WHILE THE PERSON WAITS, as the released window showed it, seen in real frames and in the
//! picture of the window. The workers of the program are held busy (`hold_workers`, a machine busy elsewhere) so the
//! work started stays in flight while the frames are looked at; let go, it lands.
//!
//! * The start: the window opens under its card for two seconds - the cover of the whole window in one colour, the
//!   card in its middle with the name and "Starting..." - then the program.
//! * A file brought in and a project opened: the card over the whole window with the words of the format, the time
//!   gone and "Cancel import"; the cancel gives the window back at once, says so, and the file never lands.
//! * A file written out: the card with its words, no time and no way out.
//! * A rebuild of a few nodes: the view veiled a shade darker past 300 ms, the panels left as they are and the words
//!   on the status line; a rebuild of everything: the panels round the view dimmed, the view itself not, and the card
//!   with the count and "Cancel" at the foot of the view.
//! * The window closed while work runs: the card "Closing..." until the work ends, the window alive under it.
//! * A leaving answered "Save": the card "Saving..." over the window while the write runs.

use std::time::Duration;

use qymcad::harness::WindowStands;
use qymcad_harness::{Button, Driver, Fixture, Machine, StartSplash};
use qymcad_home::{Answered, Chosen};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_raster::{Picture, PixelAt, Rgba8};

use crate::start;

/// How many frames a wait is looked at for: past the pause of a sign (300 ms) at 16 ms a frame.
const FRAMES: u32 = 30;

/// The colour of the picture of the window at `at`, points (a check's window has one pixel to the point).
fn colour_at(picture: &Picture, at: egui::Pos2) -> Option<Rgba8> {
    let cell = |points: f32| qymcad_value::grid_cell(f64::from(points), qymcad_value::CellSide::UNIT);
    let column = u32::try_from(cell(at.x)?).ok()?;
    let row = u32::try_from(cell(at.y)?).ok()?;
    picture.at(PixelAt { column, row })
}

/// The picture of the window as the last frame drew it.
fn shot(driver: &Driver) -> Picture {
    driver.harness().window_picture().expect("a picture of the window").picture
}

/// The sum of the three channels of a colour: how light it is.
fn lightness(colour: Option<Rgba8>) -> u32 {
    colour.map_or(0, |c| u32::from(c.r) + u32::from(c.g) + u32::from(c.b))
}

/// The two corners of the window, a step in from the edge.
fn corners() -> [egui::Pos2; 2] {
    let size = qymcad_harness::SCREEN;
    [egui::pos2(3.0, 3.0), egui::pos2(size.width - 4.0, size.height - 4.0)]
}

/// WHAT A CARD OVER THE WHOLE WINDOW LOOKS LIKE in `picture`: the window covered in one colour corner to corner,
/// the card at the middle in another.
fn covered_with_a_card(picture: &Picture) -> Vec<String> {
    let [first, last] = corners();
    let size = qymcad_harness::SCREEN;
    let middle = egui::pos2(size.width / 2.0, size.height / 2.0);
    let cover = colour_at(picture, first);
    let mut faults = Vec::new();
    if cover != colour_at(picture, last) {
        faults.push(format!("the corners are {cover:?} and {:?}: the window is not covered", colour_at(picture, last)));
    }
    if colour_at(picture, middle) == cover {
        faults.push("the middle of the window is the colour of the cover: no card stands there".to_owned());
    }
    faults
}

#[test]
fn the_window_opens_under_its_card_for_two_seconds_then_shows_the_program() {
    let home = qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "wait-start")
        .expect("a home of the check");
    let mut driver =
        Driver::start(Machine { splash: StartSplash::Shown, ..Machine::of(home) }).expect("the program starts");
    let starting = driver.say(key!("io-starting"));
    let name = driver.say(key!("app-name"));
    let under = driver.widget(&starting).is_some() && driver.widget(&name).is_some();
    let first = shot(&driver);
    let faults = covered_with_a_card(&first);
    std::thread::sleep(Duration::from_millis(2100));
    driver.frames_seen(3, |_| {});
    let after = driver.widget(&starting).is_some();
    let menu = driver.widget(&driver.say(key!("menu-file"))).is_some();
    driver.quit();
    assert!(under, "the window did not open under its card with the name and \"{starting}\"");
    assert!(faults.is_empty(), "{faults:#?}");
    assert!(!after && menu, "two seconds on the card still stands ({after}) or the program is not shown ({menu})");
}

/// A block written as an STL file in the home of the check.
fn block_stl(driver: &mut Driver) -> std::path::PathBuf {
    Fixture::Block.build(driver).expect("the block");
    let path = driver.home().file("block.stl");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).expect("a folder");
    }
    driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
    let caption = Phrase::new(key!("file-export-as")).with("format", Arg::Text("STL".to_owned()));
    let words = driver.harness().say(&caption);
    driver.press_words(&words).expect("STL in the export submenu");
    // the detail of the mesh is chosen first, in its window, as the released export asked it before the chooser
    let detail = driver.harness().say(&Phrase::new(qymcad_session::MESH_PRESETS[1].words));
    driver.press_words(&detail).expect("the detail in its window");
    driver.answer_file(&path).expect("the chooser answered");
    path
}

/// The chooser of the program answered with `path` and nothing more: the program is not waited for.
fn answer_now(driver: &Driver, path: &std::path::Path) {
    let answered = driver.harness().os().answer(Chosen::Path(path.to_path_buf()));
    assert!(matches!(answered, Answered::Sent), "GUARD: the chooser waited for its answer");
}

#[test]
fn a_file_brought_in_waits_under_its_card_and_cancel_gives_the_window_back() {
    let mut driver = start("wait-import");
    let file = block_stl(&mut driver);
    let bodies_before = driver.harness().read(|read| read.derived().bodies().len()).expect("the program runs");
    let importing =
        driver.harness().say(&Phrase::new(key!("g-import-mesh")).with("format", Arg::Text("STL".to_owned())));
    let cancel = driver.say(key!("io-cancel-import"));
    let mut faults = Vec::new();
    {
        let _held = driver.harness().hold_workers();
        driver.menu(&[key!("menu-file"), key!("file-import")]).expect("File, Import");
        answer_now(&driver, &file);
        driver.frames_seen(FRAMES, |_| {});
        if driver.widget(&importing).is_none() {
            faults.push(format!("the card does not say \"{importing}\""));
        }
        if driver.widget("0:00").is_none() && driver.widget("0:01").is_none() {
            faults.push("the card does not count the time gone".to_owned());
        }
        faults.extend(covered_with_a_card(&shot(&driver)));
        let at = driver.place_of(&cancel).expect("the card offers its way out");
        driver.click_now(at, Button::Primary);
        driver.frames_seen(2, |_| {});
        if driver.widget(&importing).is_some() {
            faults.push("the card stands after its cancel".to_owned());
        }
    }
    driver.settle().expect("the program comes to rest");
    let cancelled = driver.say(key!("in-import-cancelled"));
    let said = driver.harness().told().iter().any(|told| told.words == cancelled);
    let bodies_after = driver.harness().read(|read| read.derived().bodies().len()).expect("the program runs");
    driver.quit();
    assert!(said, "the cancel of the import said nothing");
    assert_eq!(bodies_after, bodies_before, "the file let go landed");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The frames drawn, at most, until the window closed by itself, or `None` when it stood through them.
fn frames_to_the_close(driver: &mut Driver) -> Option<usize> {
    (0..600).find(|_| {
        driver.frames_seen(1, |_| {});
        driver.harness().window_stands() == WindowStands::Closed
    })
}

/// The project of `driver` saved to `name`, so a close asks nothing.
fn saved(driver: &mut Driver, name: &str) {
    let project = driver.home().file(name);
    driver.key_now(egui::Key::S, egui::Modifiers::COMMAND);
    driver.answer_file(&project).expect("the project saved");
}

/// STL asked from the menu into `path`, at the detail in the middle, and the frames of its card not drawn yet.
fn export_stl(driver: &mut Driver, path: &std::path::Path) {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).expect("a folder");
    }
    driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
    let caption = Phrase::new(key!("file-export-as")).with("format", Arg::Text("STL".to_owned()));
    let words = driver.harness().say(&caption);
    driver.press_words(&words).expect("STL in the export submenu");
    let detail = driver.harness().say(&Phrase::new(qymcad_session::MESH_PRESETS[1].words));
    driver.press_words(&detail).expect("the detail in its window");
    answer_now(driver, path);
}

/// What a read gives is wanted by no one once the window closes. Reported behaviour: an import let go and the window
/// closed, it stood closing for as long as the rebuild ran.
#[test]
fn a_window_closed_while_an_import_let_go_still_reads_closes_without_waiting_for_it() {
    let mut driver = start("wait-close");
    let file = block_stl(&mut driver);
    saved(&mut driver, "closed.qcad");
    let cancel = driver.say(key!("io-cancel-import"));
    let closed = {
        let _held = driver.harness().hold_workers();
        driver.menu(&[key!("menu-file"), key!("file-import")]).expect("File, Import");
        answer_now(&driver, &file);
        driver.frames_seen(FRAMES, |_| {});
        let at = driver.place_of(&cancel).expect("the card offers its way out");
        driver.click_now(at, Button::Primary);
        driver.frames_seen(2, |_| {});
        driver.ask_close();
        frames_to_the_close(&mut driver)
    };
    driver.quit();
    assert!(closed.is_some(), "the window went on standing for a read nobody wants");
}

#[test]
fn a_window_closed_while_a_file_is_written_stands_under_its_card_until_the_file_is_whole() {
    let mut driver = start("wait-close-write");
    Fixture::Block.build(&mut driver).expect("the block");
    saved(&mut driver, "written.qcad");
    let path = driver.home().file("out.stl");
    let closing = driver.say(key!("io-closing"));
    let mut faults = Vec::new();
    {
        let _held = driver.harness().hold_workers();
        export_stl(&mut driver, &path);
        driver.frames_seen(FRAMES, |_| {});
        driver.ask_close();
        if frames_to_the_close(&mut driver).is_some() {
            faults.push("the window closed with the file still being written".to_owned());
        }
        if driver.widget(&closing).is_none() {
            faults.push(format!("the card does not say \"{closing}\""));
        }
        faults.extend(covered_with_a_card(&shot(&driver)));
        // asked again it goes on waiting
        driver.ask_close();
        driver.frames_seen(2, |_| {});
        if driver.harness().window_stands() == WindowStands::Closed || driver.widget(&closing).is_none() {
            faults.push("asked to close again the window did not go on waiting under its card".to_owned());
        }
    }
    let closed = frames_to_the_close(&mut driver);
    // looked at before the program is let go: its home goes with it
    let whole = std::fs::metadata(&path).is_ok_and(|file| file.len() > 0);
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
    assert!(closed.is_some(), "the file was written and the window still stands");
    assert!(whole, "the file was not written");
}

/// WORK CHANGED WHILE IT WAS BEING SAVED IS ASKED ABOUT AT THE CLOSE, whatever else still runs: the project saved, a step
/// taken back while the write runs, the window asked to close - it waits for the write, and then asks about the step,
/// a rebuild still running beside.
#[test]
fn work_changed_while_a_save_runs_is_asked_about_though_a_rebuild_still_runs() {
    let mut driver = start("wait-close-changed");
    Fixture::Block.build(&mut driver).expect("the block");
    saved(&mut driver, "changed.qcad");
    driver.key_now(egui::Key::Z, egui::Modifiers::COMMAND);
    driver.settle().expect("the step taken back");
    let writing = driver.harness().hold_workers();
    driver.key_now(egui::Key::S, egui::Modifiers::COMMAND);
    // behind the write, so what is asked after it waits though the write is done
    let _behind = driver.harness().hold_workers();
    driver.key_now(egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
    driver.frames_seen(FRAMES, |_| {});
    driver.ask_close();
    driver.frames_seen(2, |_| {});
    std::thread::sleep(Duration::from_millis(700));
    drop(writing);
    let closed = frames_to_the_close(&mut driver);
    let asked = driver.harness().dialog_open("unsaved");
    driver.quit();
    assert!(closed.is_none(), "the window closed and the step made while the file was written is lost");
    assert!(asked, "the window does not ask about the work the write left unsaved");
}

#[test]
fn a_file_written_out_waits_under_its_card_with_no_time_and_no_way_out() {
    let mut driver = start("wait-export");
    Fixture::Block.build(&mut driver).expect("the block");
    let path = driver.home().file("out.stl");
    let exporting =
        driver.harness().say(&Phrase::new(key!("io-export-mesh")).with("format", Arg::Text("STL".to_owned())));
    let cancel = driver.say(key!("io-cancel-import"));
    let mut faults = Vec::new();
    {
        let _held = driver.harness().hold_workers();
        export_stl(&mut driver, &path);
        driver.frames_seen(FRAMES, |_| {});
        if driver.widget(&exporting).is_none() {
            faults.push(format!("the card does not say \"{exporting}\""));
        }
        if driver.widget(&cancel).is_some() {
            faults.push("the card of a file written offers a way out".to_owned());
        }
        if driver.widget("0:00").is_some() || driver.widget("0:01").is_some() {
            faults.push("the card of a file written counts its time".to_owned());
        }
        faults.extend(covered_with_a_card(&shot(&driver)));
    }
    driver.settle().expect("the program comes to rest");
    let written = path.is_file();
    driver.quit();
    assert!(written, "the file was not written once the workers were let go");
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The middle of the 3D view and a place of the panel left of it, on screen.
struct Places {
    view: egui::Pos2,
    panel: egui::Pos2,
}

/// Where the view and the panel beside it stand: the origin of the model is in the view, the tree at the left edge.
fn places(driver: &mut Driver) -> Places {
    let view = driver.on_screen(qymcad_math::Point3::ORIGIN).expect("the origin stands in the view");
    let size = qymcad_harness::SCREEN;
    Places { view, panel: egui::pos2(20.0, size.height / 2.0) }
}

#[test]
fn a_rebuild_of_a_few_nodes_veils_the_view_and_holds_nothing() {
    let mut driver = start("wait-quiet");
    Fixture::BlockWithHole.build(&mut driver).expect("the block with its hole");
    driver.undo().expect("the hole undone");
    let at = places(&mut driver);
    let before = shot(&driver);
    let mut faults = Vec::new();
    {
        let _held = driver.harness().hold_workers();
        driver.key_now(egui::Key::Y, egui::Modifiers::COMMAND);
        driver.frames_seen(FRAMES, |_| {});
        let during = shot(&driver);
        if lightness(colour_at(&during, at.view)) >= lightness(colour_at(&before, at.view)) {
            faults.push("the view is not veiled while a few nodes are rebuilt".to_owned());
        }
        if colour_at(&during, at.panel) != colour_at(&before, at.panel) {
            faults.push("the panel beside the view changed under a rebuild of a few nodes".to_owned());
        }
        let line = driver.harness().say(&Phrase::new(key!("io-rebuilding-quiet")).with("n", Arg::count(1)));
        if driver.widget(&line).is_none() {
            faults.push(format!("the status line does not say \"{line}\""));
        }
        if driver.widget(&driver.say(key!("io-rebuild-cancel"))).is_some() {
            faults.push("a rebuild of a few nodes offers a Cancel".to_owned());
        }
    }
    driver.settle().expect("the program comes to rest");
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_rebuild_of_everything_dims_the_panels_and_cards_its_count_at_the_foot_of_the_view() {
    let mut driver = start("wait-loud");
    Fixture::Block.build(&mut driver).expect("the block");
    let at = places(&mut driver);
    let before = shot(&driver);
    let mut faults = Vec::new();
    {
        let _held = driver.harness().hold_workers();
        // the item pressed without waiting for rest: with the workers held the rebuild never lands
        driver.menu(&[key!("menu-edit")]).expect("the Edit menu");
        let item = driver.place_of(&driver.say(key!("menu-rebuild"))).expect("Rebuild everything in the menu");
        driver.click_now(item, Button::Primary);
        driver.frames_seen(FRAMES, |_| {});
        let during = shot(&driver);
        if lightness(colour_at(&during, at.panel)) >= lightness(colour_at(&before, at.panel)) {
            faults.push("the panel beside the view is not dimmed under a rebuild of everything".to_owned());
        }
        if colour_at(&during, at.view) != colour_at(&before, at.view) {
            faults.push(
                "the middle of the view changed under a rebuild of everything: it is dimmed or covered".to_owned(),
            );
        }
        let cancel = driver
            .widgets(&driver.say(key!("io-rebuild-cancel")))
            .into_iter()
            .find_map(|node| node.bounds)
            .map(|rect| rect.center());
        match cancel {
            Some(button) if button.y > at.view.y => {}
            Some(button) => {
                faults.push(format!("the Cancel of the card stands at {button:?}, above the middle of the view"));
            }
            None => faults.push("the card offers no Cancel".to_owned()),
        }
    }
    driver.settle().expect("the program comes to rest");
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_leaving_answered_save_shows_the_card_of_the_save_while_it_writes() {
    let mut driver = start("wait-save");
    Fixture::Block.build(&mut driver).expect("the block");
    let path = driver.home().file("block.qcad");
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).expect("a folder");
    }
    driver.save_as(&path).expect("saved");
    // a step undone keeps the file the document was saved to and leaves the work unsaved; a second block would be built
    // in a new document of no file, whose Save asks for a name before anything is written
    driver.undo().expect("a step undone, so the work is unsaved");
    let saving = driver.say(key!("io-saving"));
    let mut faults = Vec::new();
    {
        let _held = driver.harness().hold_workers();
        driver.menu(&[key!("menu-file"), key!("start-new-part")]).expect("File, New part");
        let save = driver.say(key!("file-save"));
        let button = driver.widgets(&save).into_iter().rev().find_map(|node| node.bounds).map(|rect| rect.center());
        let Some(button) = button else { panic!("GUARD: leaving unsaved work asks first") };
        driver.click_now(button, Button::Primary);
        driver.frames_seen(FRAMES, |_| {});
        if driver.widget(&saving).is_none() {
            faults.push(format!("the window does not say \"{saving}\" while the leaving waits for the write"));
        }
        faults.extend(covered_with_a_card(&shot(&driver)));
    }
    driver.settle().expect("the program comes to rest");
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
