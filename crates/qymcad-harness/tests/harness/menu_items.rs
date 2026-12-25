//! WHAT AN ITEM OF THE MENUS DOES, pressed through the menu bar in real frames on the block: the window it opens, the
//! file chooser it asks, the question about unsaved work before it leaves the document, the step it gives back, the
//! list it empties, the view it frames and the colours it puts on the window. A window is looked for by the words of
//! its title as the person reads them, a modal one as well as one that stands beside the view.
//!

use qymcad_harness::{Driver, Fixture, Snapshot};
use qymcad_home::{Chooser, Chosen};
use qymcad_io::{FORMATS, Writes};
use qymcad_math::Point3;
use qymcad_phrase::{Arg, Key, Phrase, key};

/// An item that opens a window: the way through the menus, and the title of the window.
struct OpensWindow {
    way: [Key; 2],
    title: Key,
}

/// The block, built in a fresh program.
fn on_block(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    driver
}

/// Whether the words of `title` stand on screen: the title of a window, modal or not.
fn shows(driver: &Driver, title: &str) -> bool {
    driver.widget(title).is_some()
}

/// The last file chooser the program asked the system for.
fn last_chooser(driver: &Driver) -> Option<Chooser> {
    driver.harness().os().asked().last().map(|asked| asked.chooser)
}

#[test]
fn an_item_that_opens_a_window_opens_it() {
    let items = [
        OpensWindow { way: [key!("menu-windows"), key!("win-parts-library")], title: key!("pl-title") },
        OpensWindow { way: [key!("menu-file"), key!("file-doc-props")], title: key!("doc-props-title") },
        OpensWindow { way: [key!("menu-help"), key!("help-about")], title: key!("win-about") },
        OpensWindow { way: [key!("menu-help"), key!("help-support")], title: key!("win-support") },
        OpensWindow { way: [key!("menu-windows"), key!("win-start")], title: key!("start-title") },
        // the keys are a page of the one window of the settings, Mouse and pick -> Keys, as decided for the new window
        OpensWindow { way: [key!("menu-help"), key!("help-hotkeys")], title: key!("win-settings") },
    ];
    let mut faults = Vec::new();
    for item in &items {
        // each item in a program of its own: a window it opens stays open and covers the next
        let mut driver = on_block("menu-items-open-windows");
        let title = driver.say(item.title);
        if let Err(error) = driver.menu(&item.way) {
            faults.push(format!("{title}: the item is not reached: {error:?}"));
        } else {
            driver.settle().expect("the program comes to rest");
            if !shows(&driver, &title) {
                faults.push(format!("{title}: the item opens no window of that title"));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE WINDOW OF SUPPORT SHOWS EVERY WAY OF THE LIST by the words of its link.
#[test]
fn the_window_of_support_shows_every_way_of_the_list() {
    let mut driver = on_block("menu-items-support");
    driver.menu(&[key!("menu-help"), key!("help-support")]).expect("the item of the Help menu");
    driver.settle().expect("the program comes to rest");
    let ways = qymcad_diag::support_ways();
    assert!(!ways.is_empty(), "the list of the ways does not read");
    let hidden: Vec<&str> = ways.iter().map(|way| way.label.as_str()).filter(|label| !shows(&driver, label)).collect();
    assert!(hidden.is_empty(), "not shown in the window: {hidden:?}");
    driver.quit();
}

#[test]
fn save_and_save_as_of_an_untitled_document_ask_where_to_write() {
    let mut faults = Vec::new();
    for item in [key!("file-save"), key!("file-save-as")] {
        let mut driver = on_block("menu-items-save");
        let asked = driver.harness().os().asked().len();
        driver.menu(&[key!("menu-file"), item]).expect("the item of the File menu");
        driver.settle().expect("the program comes to rest");
        let chooser = (driver.harness().os().asked().len() > asked).then(|| last_chooser(&driver)).flatten();
        if chooser != Some(Chooser::Save) {
            faults.push(format!("{}: no chooser of where to write, {chooser:?}", driver.say(item)));
        }
        let _sent = driver.harness().os().answer(Chosen::Nothing);
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn save_as_template_asks_the_name_of_the_template() {
    let mut driver = on_block("menu-items-save-as-template");
    let title = driver.say(key!("file-save-as-template"));
    driver.menu(&[key!("menu-file"), key!("file-save-as-template")]).expect("File -> Save as template");
    driver.settle().expect("the program comes to rest");
    let asked = shows(&driver, &title);
    driver.quit();
    assert!(asked, "File -> Save as template asks no name of the template");
}

#[test]
fn quit_and_a_new_document_ask_about_unsaved_work_first() {
    let mut faults = Vec::new();
    for item in [key!("file-quit"), key!("start-new-part"), key!("start-new-assembly")] {
        let mut driver = on_block("menu-items-unsaved");
        let question = driver.say(key!("nav-unsaved-title"));
        driver.menu(&[key!("menu-file"), item]).expect("the item of the File menu");
        driver.settle().expect("the program comes to rest");
        if !shows(&driver, &question) {
            faults.push(format!("{}: the unsaved block is left without the question", driver.say(item)));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_export_to_a_mesh_asks_its_detail_and_an_exact_export_asks_where_to_write() {
    let mut faults = Vec::new();
    // the export submenu holds the exact formats and the meshes, as released: a project is saved, a part goes to the
    // library and a drawing is written from its sketch
    let exported = |format: &&qymcad_io::Format| matches!(format.writes, Some(Writes::Exact | Writes::Mesh));
    for format in FORMATS.iter().filter(exported) {
        // each export in a program of its own: the window or the chooser it puts up waits for its answer
        let mut driver = on_block("menu-items-export");
        let words = Phrase::new(key!("file-export-as")).with("format", Arg::Text(format.name.into()));
        let item = driver.harness().say(&words);
        let asked = driver.harness().os().asked().len();
        driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
        if driver.press_words(&item).is_err() {
            faults.push(format!("{}: no item {item:?}", format.name));
            driver.quit();
            continue;
        }
        driver.settle().expect("the program comes to rest");
        if format.writes == Some(Writes::Mesh) {
            let detail = Phrase::new(key!("mesh-title")).with("format", Arg::Text(format.name.into()));
            if !shows(&driver, &driver.harness().say(&detail)) {
                faults.push(format!("{}: no window of the detail of the mesh", format.name));
            }
        } else if driver.harness().os().asked().len() == asked || last_chooser(&driver) != Some(Chooser::Save) {
            faults.push(format!("{}: no chooser of where to write", format.name));
        }
        let _sent = driver.harness().os().answer(Chosen::Nothing);
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn redo_in_the_edit_menu_gives_back_the_step_undo_took() {
    let mut driver = on_block("menu-items-redo");
    let block = Snapshot::of(&driver).expect("the block as built");
    let edit = driver.say(key!("menu-edit"));
    let undo = crate::step_item(&driver, qymcad::harness::HistoryMove::Undo, 0);
    driver.menu_words(&[edit.clone(), undo]).expect("Edit -> Undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(crate::undo_steps(&driver), block.undo - 1, "GUARD: Edit -> Undo takes one step");
    let redo = crate::step_item(&driver, qymcad::harness::HistoryMove::Redo, 0);
    driver.menu_words(&[edit, redo]).expect("Edit -> Redo");
    driver.settle().expect("the program comes to rest");
    let after = Snapshot::of(&driver).expect("the block given back");
    driver.quit();
    assert_eq!(after.undo, block.undo, "Edit -> Redo does not give back the step undo took");
    assert!(after.key == block.key, "Edit -> Redo gives back a document other than the block undo took a step of");
}

#[test]
fn clear_of_the_recent_files_empties_the_list_and_leaves_the_document() {
    let mut driver = on_block("menu-items-recent-clear");
    let path = driver.home().file("block.qcad");
    driver.menu(&[key!("menu-file"), key!("file-save")]).expect("File -> Save");
    driver.settle().expect("the program comes to rest");
    driver.answer_file(&path).expect("the block is written");
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    // the bar of the menus shows the name of the file open at its right: a row of the list is a widget of the name
    // past those
    let on_the_bar = driver.widgets(&name).len();
    driver.menu(&[key!("menu-file"), key!("file-recent")]).expect("the recent files");
    assert!(driver.widgets(&name).len() > on_the_bar, "GUARD: the file saved is among the recent files");
    driver.escape().expect("the menu closed");
    let steps = crate::undo_steps(&driver);
    driver.menu(&[key!("menu-file"), key!("file-recent"), key!("file-recent-clear")]).expect("Clear the list");
    driver.settle().expect("the program comes to rest");
    driver.menu(&[key!("menu-file"), key!("file-recent")]).expect("the recent files");
    let empty = !driver.widgets(&driver.say(key!("file-recent-empty"))).is_empty();
    let listed = driver.widgets(&name).len() > on_the_bar;
    let after = crate::undo_steps(&driver);
    driver.quit();
    assert!(empty && !listed, "the list of recent files is not emptied: empty said {empty}, the file listed {listed}");
    assert_eq!(after, steps, "clearing the list changed the document");
}

#[test]
fn fit_in_the_view_menu_brings_every_corner_of_the_block_into_the_view() {
    let mut driver = on_block("menu-items-fit");
    let corners: Vec<Point3> = (0..8_u8)
        .map(|n| Point3 {
            x: if n & 1 == 0 { 0.0 } else { 40.0 },
            y: if n & 2 == 0 { 0.0 } else { 30.0 },
            z: if n & 4 == 0 { 0.0 } else { 10.0 },
        })
        .collect();
    let middle = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 5.0 }).expect("GUARD: the block stands in the view");
    for _ in 0..20 {
        driver.wheel(middle, 5.0).expect("the wheel turned");
    }
    let seen = |driver: &mut Driver| corners.iter().filter(|corner| driver.on_screen(**corner).is_some()).count();
    assert!(seen(&mut driver) < corners.len(), "GUARD: the wheel took corners of the block out of the view");
    driver.menu(&[key!("menu-view"), key!("menu-fit-view")]).expect("View -> Fit");
    driver.settle().expect("the view settles");
    let after = seen(&mut driver);
    driver.quit();
    assert_eq!(after, corners.len(), "View -> Fit left corners of the block out of the view");
}

/// How bright the window is: the mean of its channels over every pixel, 0 to 255.
pub(crate) fn brightness(driver: &Driver) -> f64 {
    let shot = driver.harness().window_picture().expect("a picture of the window");
    assert_eq!(shot.left_out, 0, "GUARD: the picture of the window holds the 3D view");
    let picture = shot.picture;
    let size = picture.size();
    let mut sum = 0.0;
    let mut count = 0.0;
    for row in 0..size.height {
        for column in 0..size.width {
            if let Some(pixel) = picture.at(qymcad_raster::PixelAt { column, row }) {
                sum += f64::from(u16::from(pixel.r) + u16::from(pixel.g) + u16::from(pixel.b)) / 3.0;
                count += 1.0;
            }
        }
    }
    if count > 0.0 { sum / count } else { 0.0 }
}

/// Whether a scheme is dark or light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shade {
    Dark,
    Light,
}

/// A scheme of the View menu and the shade it gives the window.
struct Scheme {
    key: Key,
    shade: Shade,
}

/// The middle of the range of brightness: a dark scheme stands below it, a light one above.
pub(crate) const MIDDLE: f64 = 127.5;

#[test]
fn a_scheme_chosen_in_the_view_menu_puts_its_colours_on_the_window() {
    let mut driver = on_block("menu-items-scheme");
    let mut faults = Vec::new();
    let schemes = [
        Scheme { key: key!("scheme-light"), shade: Shade::Light },
        Scheme { key: key!("scheme-dark"), shade: Shade::Dark },
        Scheme { key: key!("scheme-alucard"), shade: Shade::Light },
        Scheme { key: key!("scheme-dracula"), shade: Shade::Dark },
    ];
    for Scheme { key: scheme, shade } in schemes {
        driver.menu(&[key!("menu-view"), scheme]).expect("the scheme of the View menu");
        driver.settle().expect("the program comes to rest");
        let bright = brightness(&driver);
        let seen = if bright < MIDDLE { Shade::Dark } else { Shade::Light };
        if seen != shade {
            faults.push(format!("{}: the window comes out at brightness {bright:.0}", driver.say(scheme)));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE WINDOW ABOUT THE PROGRAM SAYS ITS BUILD AND COPIES IT: Help, About shows the line of the build this copy is,
/// and its copy button puts on the system's clipboard a block holding that line.
#[test]
fn the_window_about_the_program_says_its_build_and_copies_it() {
    let mut driver = on_block("menu-items-about-build");
    let line = qymcad_diag::BuildStamp::of_this_build().line();
    driver.menu(&[key!("menu-help"), key!("help-about")]).expect("Help, About");
    driver.settle().expect("the program comes to rest");
    let said = shows(&driver, &line);
    let copy = driver.harness().seen().nodes.iter().find_map(|node| {
        let pressed = node.role == "Button" && node.label.as_deref() == Some(egui_phosphor::regular::COPY);
        node.bounds.filter(|_| pressed)
    });
    let copy = copy.expect("the window about the program has its copy button");
    driver.click(copy.center()).expect("the copy button pressed");
    let copied = driver.harness().copied().last().cloned().unwrap_or_default();
    driver.quit();
    assert!(said, "the window about the program does not say the build {line:?}");
    assert!(copied.contains(&line), "the copy button copied {copied:?}, not the build {line:?}");
}
