//! The program's own window, driven as a person drives it through real frames: the title it wears for every state of
//! the document's file, the recent files and a file of them gone from the disk, the folder a chooser opens in, the
//! start screen, the window of support, the export of every format the program writes and the panels a person hides.

use std::path::{Path, PathBuf};

use qymcad::harness::{Harness, SeenNode};
use qymcad_diag::support_ways;
use qymcad_home::{Chosen, OsTarget};
use qymcad_io::{FORMATS, Writes};
use qymcad_phrase::{Arg, Phrase, Tone, key};

use crate::hand::{CheckHome, SCREEN, click_at, empty_home, frame, middle, start_on};

/// Frames with no input.
fn frames(harness: &mut Harness, count: u32) {
    for _ in 0..count {
        frame(harness, Vec::new());
    }
}

/// The first widget whose words end with `words` (an item of a menu carries its icon first, a submenu its arrow
/// after).
fn ending_with(harness: &Harness, words: &str) -> Option<SeenNode> {
    let submenu = format!("{words} \u{23f5}");
    harness
        .seen()
        .nodes
        .iter()
        .find(|node| node.label.as_deref().is_some_and(|label| label.ends_with(words) || label.ends_with(&submenu)))
        .cloned()
}

/// Click the widget whose words end with the words of `key`, which must be on screen.
fn click_words(harness: &mut Harness, words: &str) {
    let node = ending_with(harness, words).unwrap_or_else(|| panic!("\"{words}\" is on screen"));
    click_at(harness, middle(&node));
    frames(harness, 2);
}

/// Open the menu `menu` and click its item `item`.
fn menu_item(harness: &mut Harness, menu: qymcad_phrase::Key, item: &str) {
    let menu = harness.say(&Phrase::new(menu));
    click_words(harness, &menu);
    click_words(harness, item);
}

/// A submenu: the menu it stands in and its own words.
#[derive(Clone, Copy)]
struct Submenu {
    menu: qymcad_phrase::Key,
    sub: qymcad_phrase::Key,
}

/// Open the menu and the submenu of `path`, which stays open while the pointer rests on it.
fn submenu(harness: &mut Harness, path: Submenu) {
    let Submenu { menu, sub } = path;
    let menu = harness.say(&Phrase::new(menu));
    click_words(harness, &menu);
    let sub = harness.say(&Phrase::new(sub));
    let labels: Vec<String> = harness.seen().nodes.iter().filter_map(|node| node.label.clone()).collect();
    let node = ending_with(harness, &sub).unwrap_or_else(|| panic!("the submenu \"{sub}\" is on screen: {labels:?}"));
    frame(harness, vec![egui::Event::PointerMoved(middle(&node))]);
    click_at(harness, middle(&node));
    frames(harness, 3);
}

/// Answer the chooser put up last with `path`, and let the file land.
fn choose(harness: &mut Harness, path: &Path) {
    frames(harness, 1);
    let _sent = harness.os().answer(Chosen::Path(path.to_path_buf()));
    frames(harness, 4);
    let _settled = harness.settle(240);
}

/// Save the document as `path` through File > Save As.
fn save_as(harness: &mut Harness, path: &Path) {
    let words = harness.say(&Phrase::new(key!("file-save-as")));
    menu_item(harness, key!("menu-file"), &words);
    choose(harness, path);
}

/// The title of a saved document, clean, in the words of the program.
fn titled(harness: &Harness, document: &str) -> String {
    let app = harness.say(&Phrase::new(key!("app-name")));
    let phrase =
        Phrase::new(key!("window-title")).with("app", Arg::Text(app)).with("document", Arg::Text(document.to_owned()));
    harness.say(&phrase)
}

/// The program started on `home` and settled, the start screen let go.
fn started(home: &CheckHome) -> Harness {
    let mut harness = Harness::start(start_on(home)).expect("the program starts");
    let _settled = harness.settle(120);
    harness
}

/// A file of the check's home, its folder made.
fn file_in(home: &CheckHome, parts: &[&str]) -> PathBuf {
    let path = parts.iter().fold(home.path(), |path, part| path.join(part));
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("its folder");
    path
}

#[test]
fn the_title_names_the_document_once_per_change_and_a_saved_file_is_remembered_and_its_folder_offered() {
    let home = empty_home();
    let mut harness = started(&home);
    let app = harness.say(&Phrase::new(key!("app-name")));
    assert_eq!(harness.titles().last(), Some(&app), "a blank document never saved shows the program alone");

    save_as(&mut harness, &file_in(&home, &["work", "plate.qcad"]));
    let never = harness.os().asked().first().cloned().expect("Save As put up a chooser");
    assert_eq!(never.folder, None, "a document never saved offers no folder");
    let plate = titled(&harness, "plate");
    assert_eq!(harness.titles().last(), Some(&plate), "the title names the stem of the file, no extension");
    assert_eq!(harness.recent(), vec![home.path().join("work").join("plate.qcad")], "the file saved is remembered");

    save_as(&mut harness, &file_in(&home, &["lid", "lid.qcad"]));
    let saved = harness.os().asked().last().cloned().expect("Save As put up a chooser");
    assert_eq!(saved.folder, Some(home.path().join("work")), "Save As opens in the folder of the document");
    assert_eq!(saved.file_name.as_deref(), Some("plate.qcad"), "and offers its file name");
    let lid = titled(&harness, "lid");
    assert_eq!(harness.titles().last(), Some(&lid));
    assert_eq!(
        harness.recent(),
        vec![home.path().join("lid").join("lid.qcad"), home.path().join("work").join("plate.qcad")],
        "the freshest file comes first"
    );
    let titles = harness.titles().to_vec();
    assert!(titles.windows(2).all(|pair| pair[0] != pair[1]), "a title is sent once per change: {titles:?}");
    harness.quit();
}

#[test]
fn a_recent_file_opens_from_the_menu_and_one_gone_from_the_disk_is_said_and_leaves_the_list() {
    let home = empty_home();
    let mut harness = started(&home);
    let plate = file_in(&home, &["work", "plate.qcad"]);
    let lid = file_in(&home, &["lid", "lid.qcad"]);
    save_as(&mut harness, &plate);
    save_as(&mut harness, &lid);

    submenu(&mut harness, Submenu { menu: key!("menu-file"), sub: key!("file-recent") });
    click_words(&mut harness, "plate.qcad");
    let _settled = harness.settle(240);
    let opened = harness.read(|read| read.file().path.clone()).flatten();
    assert_eq!(opened, Some(plate.clone()), "the row of the recent list opened its file");
    assert_eq!(harness.recent(), vec![plate.clone(), lid.clone()], "the file opened rose to the top, once");

    std::fs::remove_file(&lid).expect("the file goes from the disk");
    submenu(&mut harness, Submenu { menu: key!("menu-file"), sub: key!("file-recent") });
    click_words(&mut harness, "lid.qcad");
    let gone = harness.say(&Phrase::new(key!("recent-missing")).with("path", Arg::Text(lid.display().to_string())));
    let told = harness.told();
    assert!(
        told.iter().any(|said| said.tone == Tone::Refusal && said.words == gone),
        "a file gone from the disk is said: {told:?}"
    );
    assert_eq!(harness.recent(), vec![plate], "it left the list, and the other row stayed");
    harness.quit();
}

#[test]
fn the_start_screen_greets_a_blank_slate_goes_once_the_document_holds_a_file_and_comes_back_when_asked() {
    let home = empty_home();
    let mut harness = Harness::start_greeted(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    assert!(harness.dialog_open("start"), "a first start on a blank slate shows the start screen");
    let title = harness.say(&Phrase::new(key!("start-title")));
    let screen = ending_with(&harness, &title).and_then(|node| node.bounds).expect("the start screen is on screen");
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(SCREEN.width, SCREEN.height));
    assert!(window.contains_rect(screen), "the start screen stands inside the window: {screen:?}");
    assert!(screen.width() <= 0.75 * SCREEN.width, "the start screen leaves the window round it: {screen:?}");
    for words in [key!("start-new-part"), key!("start-new-assembly"), key!("start-first-lesson"), key!("start-help")] {
        let words = harness.say(&Phrase::new(words));
        assert!(ending_with(&harness, &words).is_some(), "the start screen offers \"{words}\"");
    }

    save_as(&mut harness, &file_in(&home, &["work", "plate.qcad"]));
    frames(&mut harness, 2);
    assert!(!harness.dialog_open("start"), "a document with a file of its own is no blank slate: the screen went");

    let item = harness.say(&Phrase::new(key!("win-start")));
    menu_item(&mut harness, key!("menu-windows"), &item);
    frames(&mut harness, 2);
    assert!(harness.dialog_open("start"), "asked for from the menu, the screen stands over the work");
    // The button inside the screen: another Close stands on the bar of the window.
    let title = harness.say(&Phrase::new(key!("start-title")));
    let screen = ending_with(&harness, &title).and_then(|node| node.bounds).expect("the start screen is on screen");
    let close = harness.say(&Phrase::new(key!("start-close")));
    let button = harness
        .seen()
        .nodes
        .iter()
        .find(|node| {
            node.label.as_deref() == Some(close.as_str()) && node.bounds.is_some_and(|at| screen.contains_rect(at))
        })
        .cloned()
        .expect("the start screen has its Close");
    click_at(&mut harness, middle(&button));
    frames(&mut harness, 2);
    assert!(!harness.dialog_open("start"), "Close takes it away");
    frames(&mut harness, 4);
    assert!(!harness.dialog_open("start"), "and it does not come back by itself");
    harness.quit();
}

#[test]
fn the_window_of_support_shows_every_way_and_each_link_opens_its_address() {
    let home = empty_home();
    let mut harness = started(&home);
    let item = harness.say(&Phrase::new(key!("help-support")));
    menu_item(&mut harness, key!("menu-help"), &item);
    frames(&mut harness, 2);
    assert!(harness.dialog_open("support"), "the item of the help opened the window of support");
    let ways = support_ways();
    assert!(!ways.is_empty(), "the resource lists the ways");
    for way in &ways {
        click_words(&mut harness, &way.label);
        let opened = harness.os().opened();
        assert!(
            opened.contains(&OsTarget::Page { url: way.url.clone() }),
            "the link of {} opened its address: {opened:?}",
            way.label
        );
    }
    harness.quit();
}

#[test]
fn the_export_lists_every_format_the_program_writes_bodies_in_and_opens_beside_the_document() {
    let home = empty_home();
    let mut harness = started(&home);
    save_as(&mut harness, &file_in(&home, &["work", "plate.qcad"]));
    let writable: Vec<_> =
        FORMATS.iter().filter(|format| matches!(format.writes, Some(Writes::Exact | Writes::Mesh))).collect();
    for format in writable {
        submenu(&mut harness, Submenu { menu: key!("menu-file"), sub: key!("file-export") });
        let words = harness.say(&Phrase::new(key!("file-export-as")).with("format", Arg::Text(format.name.to_owned())));
        click_words(&mut harness, &words);
        if format.writes == Some(Writes::Mesh) {
            // a mesh file asks its detail before its file
            let detail = harness.say(&Phrase::new(key!("stl-standard")));
            click_words(&mut harness, &detail);
        }
        let asked = harness.os().asked().last().cloned().expect("the export put up a chooser");
        assert_eq!(
            asked.folder,
            Some(home.path().join("work")),
            "{}: the chooser opens beside the document",
            format.name
        );
        let extension = format.extensions.first().copied().unwrap_or_default();
        assert_eq!(asked.file_name, Some(format!("plate.{extension}")), "{}: the name offered", format.name);
        assert!(
            asked.filters.iter().all(|filter| filter.extensions.iter().any(|offered| offered == extension)),
            "{}: the chooser is filtered to the format",
            format.name
        );
        let _sent = harness.os().answer(Chosen::Nothing);
        frames(&mut harness, 3);
    }
    harness.quit();
}

#[test]
fn every_panel_a_person_may_hide_is_ticked_in_the_menu_and_its_tick_hides_it() {
    let home = empty_home();
    let mut harness = started(&home);
    let tree = harness.say(&Phrase::new(key!("panel-tree")));
    submenu(&mut harness, Submenu { menu: key!("menu-view"), sub: key!("menu-panels") });
    let tick = ending_with(&harness, &tree).expect("the tree has its tick in the menu of panels");
    assert_eq!(tick.role, "CheckBox", "a panel is offered as a tick");
    let title = harness.say(&Phrase::new(key!("tree-title")));
    click_at(&mut harness, middle(&tick));
    frames(&mut harness, 4);
    let _escape = harness.frame(egui::RawInput {
        events: vec![egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
        ..egui::RawInput::default()
    });
    frames(&mut harness, 2);
    assert!(
        !harness.seen().nodes.iter().any(|node| node.label.as_deref() == Some(title.as_str())),
        "the tree unticked is hidden"
    );
    harness.quit();
}
