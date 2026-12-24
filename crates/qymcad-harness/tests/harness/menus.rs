//! THE MENU BAR driven by the pointer in real frames: every menu holds the items of the released program in its order,
//! and once a menu is open the next title opens by hover alone, as menu bars behave everywhere (Reported behaviour: a
//! menu opened by a click, the pointer led to the next title, and nothing opened).

use qymcad_harness::{CheckHome, Driver, Fixture, Machine, Wanted, words_of};
use qymcad_io::{FORMATS, Writes};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Arg, Key, Phrase, key};
use qymcad_tool::Aim;

use crate::start;

/// One menu of the bar: its title and its items, top to bottom.
struct MenuRows {
    title: Key,
    items: &'static [Key],
}

/// The menus of the program as the released program ordered them (the File menu's two new documents stand where its
/// one "New" stood).
const MENUS: [MenuRows; 5] = [
    MenuRows {
        title: key!("menu-file"),
        items: &[
            key!("start-new-part"),
            key!("start-new-assembly"),
            key!("file-new-from-template"),
            key!("file-save-as-template"),
            key!("file-open"),
            key!("file-recent"),
            key!("file-save"),
            key!("file-doc-props"),
            key!("file-save-as"),
            key!("file-import"),
            key!("file-export"),
            key!("file-quit"),
        ],
    },
    MenuRows {
        title: key!("menu-edit"),
        items: &[
            key!("menu-undo"),
            key!("menu-redo"),
            key!("menu-copy"),
            key!("menu-cut"),
            key!("win-insert"),
            key!("menu-rebuild"),
        ],
    },
    MenuRows {
        title: key!("menu-view"),
        items: &[
            key!("menu-fit-view"),
            key!("menu-panels"),
            key!("settings-scheme"),
            key!("scheme-dark"),
            key!("scheme-light"),
            key!("scheme-dracula"),
            key!("scheme-alucard"),
        ],
    },
    MenuRows {
        title: key!("menu-windows"),
        items: &[key!("win-settings"), key!("win-parts-library"), key!("win-start")],
    },
    MenuRows {
        title: key!("menu-help"),
        items: &[
            key!("help-title"),
            key!("help-hotkeys"),
            key!("help-report"),
            key!("help-about"),
            key!("help-support"),
        ],
    },
];

/// The top of the widget whose words hold the words of `key` after an icon, among those `opened` shows; none when no
/// widget shows them.
pub(crate) fn top_of(driver: &Driver, opened: &[qymcad::harness::SeenNode], key: Key) -> Option<f32> {
    let words = driver.say(key);
    opened
        .iter()
        .filter(|node| words_of(node).is_some_and(|shown| Wanted { words: &words }.on(shown)))
        .find_map(|node| node.bounds.map(|rect| rect.top()))
}

/// The widgets a click on the title of `menu` brought up.
fn open(driver: &mut Driver, menu: Key) -> Vec<qymcad::harness::SeenNode> {
    let before = driver.harness().seen().nodes.clone();
    driver.press(menu).expect("the title of the menu");
    driver.harness().seen().nodes.iter().filter(|node| !before.contains(node)).cloned().collect()
}

#[test]
fn every_menu_holds_the_items_of_the_released_program_in_order() {
    let mut driver = start("every-menu-holds-its-items");
    let mut faults = Vec::new();
    for menu in &MENUS {
        let opened = open(&mut driver, menu.title);
        let tops: Vec<Option<f32>> = menu.items.iter().map(|item| top_of(&driver, &opened, *item)).collect();
        for (item, top) in menu.items.iter().zip(&tops) {
            if top.is_none() {
                faults.push(format!("{}: no item {}", driver.say(menu.title), driver.say(*item)));
            }
        }
        let placed: Vec<f32> = tops.iter().flatten().copied().collect();
        if placed.windows(2).any(|pair| pair.first() >= pair.get(1)) {
            faults.push(format!("{}: the items stand out of order at {placed:?}", driver.say(menu.title)));
        }
        driver.escape().expect("the menu closed");
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_open_menu_moves_to_the_title_under_the_pointer_and_a_closed_bar_waits_for_a_click() {
    let mut driver = start("an-open-menu-moves-by-hover");
    let undo = driver.say(key!("menu-undo"));
    let open_file = driver.say(key!("file-open"));
    let edit = driver.place_of(&driver.say(key!("menu-edit"))).expect("the Edit title");
    driver.rest_over(edit);
    let shown = |driver: &Driver, words: &str| driver.widgets(words).into_iter().any(|node| node.bounds.is_some());
    let undo_items = |driver: &Driver| shown(driver, &undo);
    assert!(!undo_items(&driver), "hover alone over a closed bar opened the Edit menu");
    let _ = open(&mut driver, key!("menu-file"));
    assert!(shown(&driver, &open_file), "File did not open");
    driver.rest_over(edit);
    driver.calm_frames();
    assert!(undo_items(&driver), "the pointer came to Edit with File open and Edit did not open");
    assert!(!shown(&driver, &open_file), "Edit opened by hover and File stayed open under it");
}

#[test]
fn the_export_submenu_lists_the_exact_formats_first_and_the_meshes_under_them() {
    let mut driver = start("the-export-submenu");
    let before = driver.harness().seen().nodes.clone();
    driver.menu(&[key!("menu-file"), key!("file-export")]).expect("the export submenu");
    let opened: Vec<qymcad::harness::SeenNode> =
        driver.harness().seen().nodes.iter().filter(|node| !before.contains(node)).cloned().collect();
    let mut tops = Vec::new();
    for writes in [Writes::Exact, Writes::Mesh] {
        for format in FORMATS.iter().filter(|format| format.writes == Some(writes)) {
            let caption = Phrase::new(key!("file-export-as")).with("format", Arg::Text(format.name.to_owned()));
            let words = driver.harness().say(&caption);
            let top = opened
                .iter()
                .filter(|node| words_of(node).is_some_and(|shown| Wanted { words: &words }.on(shown)))
                .find_map(|node| node.bounds.map(|rect| rect.top()));
            match top {
                Some(top) => tops.push(top),
                None => panic!("the export submenu has no {words:?}"),
            }
        }
    }
    assert!(tops.windows(2).all(|pair| pair.first() < pair.get(1)), "the formats stand out of order at {tops:?}");
}

/// THE SEARCH OF THE COMMANDS AS RELEASED (`command_search_window`): in the Part, a name shared by a tool of the Part
/// and a command of the Sketch lists the Part's first, lit; the Sketch's row says whose it is; the arrows move the row
/// lit round past either end (up from the first lights the last, down from the last the first); Enter takes the row
/// lit, here the Part's tool.
#[test]
fn the_search_of_the_commands_marks_another_workbench_and_enter_takes_the_row_lit() {
    let mut driver = start("search-rows");
    Fixture::Block.build(&mut driver).expect("the block");
    let commands = driver.harness().commands();
    let sketch_names: Vec<String> =
        commands.iter().filter(|row| row.bench.as_str() == "sketch").map(|row| row.name.clone()).collect();
    let row = commands
        .iter()
        .find(|row| {
            row.bench.as_str() == "part"
                && sketch_names.contains(&row.name)
                && matches!(row.runs, qymcad_tool::Runs::Tool(_))
        })
        .expect("a tool of the Part named as a command of the Sketch");
    let qymcad_tool::Runs::Tool(run) = &row.runs else { panic!("the row takes a tool") };
    let name = row.name.clone();
    let tool = run.tool.clone();
    let sketch_bench = driver.say(key!("wb-sketch"));
    let marks_before = driver.widgets(&sketch_bench).len();
    driver.key_with(egui::Key::K, egui::Modifiers::COMMAND).expect("the search opened");
    driver.type_text(&name).expect("the name typed");
    let marks = driver.widgets(&sketch_bench).len();
    driver.key(egui::Key::ArrowUp).expect("up, round to the last row");
    driver.key(egui::Key::ArrowDown).expect("down, round to the first");
    driver.enter().expect("Enter");
    let taken = driver.tool_in_hand();
    driver.quit();
    assert!(
        marks > marks_before,
        "the Sketch's row of {name:?} says whose it is: {marks} marks, {marks_before} before"
    );
    assert_eq!(taken, Some(tool), "Enter takes the row lit, gone round to the Part's {name:?}");
}

/// THE SEARCH OF THE COMMANDS BY ITS TWO KEYS, as released (`handle_key_commands`): Space while the keyboard is free
/// opens it, and Ctrl+K pressed again from it closes it; from a field being typed into - the name of a row of the
/// tree under F2 - Space stays the field's and Ctrl+K opens the search all the same.
#[test]
fn the_search_of_the_commands_opens_by_space_and_by_ctrl_k_from_a_field() {
    let mut driver = start("search-keys");
    Fixture::Block.build(&mut driver).expect("the block");
    let hint = driver.say(key!("commands-search"));
    let shown = |driver: &Driver| !driver.widgets(&hint).is_empty();
    let mut faults = Vec::new();
    driver.key(egui::Key::Space).expect("Space");
    if !shown(&driver) {
        faults.push("Space with the keyboard free did not open the search".to_owned());
    }
    driver.key_with(egui::Key::K, egui::Modifiers::COMMAND).expect("Ctrl+K");
    if shown(&driver) {
        faults.push("Ctrl+K from the search did not close it".to_owned());
    }
    let sketch = driver.harness().read(|read| read.doc().sketches().ids().max()).flatten().expect("the sketch");
    let row = crate::row_rect(&driver, qymcad_doc::AnyId::Sketch(sketch)).center();
    driver.click(row).expect("the row is selected");
    driver.key(egui::Key::F2).expect("F2");
    driver.key(egui::Key::Space).expect("Space in the field");
    if shown(&driver) {
        faults.push("Space typed into the name of a row opened the search".to_owned());
    }
    driver.key_with(egui::Key::K, egui::Modifiers::COMMAND).expect("Ctrl+K in the field");
    if !shown(&driver) {
        faults.push("Ctrl+K from the name of a row did not open the search".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// UNDO IN THE EDIT MENU NAMES THE STEP IT TAKES: a block built in a few steps, the Edit menu opened - its Undo item
/// names the last step, the one undo takes back next, not the first of the document.
#[test]
fn undo_in_the_edit_menu_names_the_step_it_takes() {
    let mut driver = start("edit-menu-names-the-next-step");
    Fixture::Block.build(&mut driver).expect("the block");
    let steps = driver.harness().read(|view| view.names().undo.clone()).expect("the program runs");
    assert!(steps.len() > 1, "setup: the block is more than one step: {steps:?}");
    let next = crate::step_item(&driver, qymcad::harness::HistoryMove::Undo, 0);
    let farthest = crate::step_item(&driver, qymcad::harness::HistoryMove::Undo, steps.len() - 1);
    let _ = open(&mut driver, key!("menu-edit"));
    let shown = |words: &str| driver.widgets(words).into_iter().any(|node| node.bounds.is_some());
    assert!(shown(&next), "the Edit menu does not name the next step to undo, {next:?}");
    assert!(next == farthest || !shown(&farthest), "the Edit menu names the farthest step, {farthest:?}");
}

/// A CLICK OUTSIDE AN OPEN MENU ENDS IT, as menus behave everywhere: File opened, a click on the middle of the view
/// takes its items off the screen and leaves the document as it was.
#[test]
fn a_click_outside_an_open_menu_ends_it() {
    let mut driver = start("a-click-outside-a-menu");
    let open_file = driver.say(key!("file-open"));
    let shown = |driver: &Driver| driver.widgets(&open_file).into_iter().any(|node| node.bounds.is_some());
    let steps = crate::undo_steps(&driver);
    let _ = open(&mut driver, key!("menu-file"));
    assert!(shown(&driver), "GUARD: File opened");
    let clear = driver.view().expect("the view").clear;
    let middle = egui::pos2(
        qymcad_math::single(f64::midpoint(clear.min.x, clear.max.x)),
        qymcad_math::single(f64::midpoint(clear.min.y, clear.max.y)),
    );
    driver.click(middle).expect("a click in the view");
    let still = shown(&driver);
    let after = crate::undo_steps(&driver);
    driver.quit();
    assert!(!still, "the File menu stayed open after a click outside it");
    assert_eq!(after, steps, "the click outside the menu changed the document");
}

/// Where a menu of the view is opened in a check: what stands there and its place.
struct MenuPlace {
    what: &'static str,
    aim: Aim,
}

/// The tallest and the widest item of the menu a right click at `place` opens, points, and the menu put away.
fn menu_measured(driver: &mut Driver, place: &MenuPlace) -> egui::Vec2 {
    let before = driver.harness().seen().nodes.clone();
    let at = driver.aim(&place.aim).unwrap_or_else(|why| panic!("{}: {why:?}", place.what));
    driver.click_with(at, qymcad_harness::Button::Secondary).expect("the right button");
    driver.settle().expect("settled");
    let items = driver.harness().seen().nodes.iter().filter(|node| node.role == "Button" && !before.contains(node));
    let most = items.filter_map(|node| node.bounds).fold(egui::Vec2::ZERO, |most, rect| most.max(rect.size()));
    driver.key(egui::Key::Escape).expect("Esc");
    driver.clear_selection().expect("nothing selected");
    driver.settle().expect("settled");
    assert!(most.x > 0.0, "GUARD: {}: no menu opened", place.what);
    most
}

/// A MENU OPENED AFTER ANY OTHER IS AS WIDE AS IT IS OPENED FIRST, every item of it on one line: over every pair of
/// places of a part and of an open sketch, in English and in Russian. Reported behaviour: the menu of the right button
/// stood squeezed to the width of a shorter menu opened before it, its words broken in the middle.
#[test]
fn a_menu_opened_after_any_other_keeps_every_item_on_one_line() {
    let part = [
        MenuPlace { what: "the empty view of a part", aim: Aim::Space(Point3 { x: -30.0, y: -30.0, z: 0.0 }) },
        MenuPlace { what: "a face", aim: Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }) },
    ];
    let sketch = [
        MenuPlace { what: "a line", aim: Aim::Sheet(Point2 { x: 10.0, y: 0.0 }) },
        MenuPlace { what: "the end of a line", aim: Aim::Sheet(Point2 { x: 20.0, y: 0.0 }) },
        MenuPlace { what: "the empty sheet", aim: Aim::Sheet(Point2 { x: 12.0, y: 14.0 }) },
    ];
    let mut faults = Vec::new();
    for locale in ["en", "ru"] {
        for (fixture, places) in [(Fixture::Block, part.as_slice()), (Fixture::LineInSketch, sketch.as_slice())] {
            let begun = || {
                let home = CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "menus-in-pairs");
                let machine = Machine { locale: locale.to_owned(), ..Machine::of(home.expect("a home of the check")) };
                let mut driver = Driver::start(machine).expect("the program starts");
                fixture.build(&mut driver).expect("the fixture");
                driver
            };
            let alone: Vec<egui::Vec2> = places
                .iter()
                .map(|place| {
                    let mut driver = begun();
                    let size = menu_measured(&mut driver, place);
                    driver.quit();
                    size
                })
                .collect();
            let mut driver = begun();
            for first in places {
                for (second, wanted) in places.iter().zip(&alone) {
                    let _before = menu_measured(&mut driver, first);
                    let size = menu_measured(&mut driver, second);
                    if (size - *wanted).abs().max_elem() > 1.0 {
                        faults.push(format!(
                            "{locale}: {} after {}: the items are up to {size:?}, opened first {wanted:?}",
                            second.what, first.what
                        ));
                    }
                }
            }
            driver.quit();
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE LIST OF THE "MORE" BUTTON OPENED AFTER A SHORTER ONE KEEPS EVERY ROW ON ONE LINE: over the bars of a sketch and
/// of a part, in Russian, whose names are the longer, no row stands higher than the lowest by a half.
#[test]
fn the_more_list_of_a_bar_keeps_every_row_on_one_line() {
    let home = CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "menus-more");
    let machine = Machine { locale: "ru".to_owned(), ..Machine::of(home.expect("a home of the check")) };
    let mut driver = Driver::start(machine).expect("the program starts");
    let mut faults = Vec::new();
    let mut opened = 0;
    for (what, fixture) in [("a sketch", Fixture::LineInSketch), ("a part", Fixture::Block)] {
        fixture.build(&mut driver).expect("the fixture");
        let before = driver.harness().seen().nodes.clone();
        let Ok(more) = driver.place_of(&driver.say(key!("bar-more-hint"))) else { continue };
        driver.click(more).expect("the More button");
        let rows: Vec<f32> = driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == "Button" && !before.contains(node))
            .filter_map(|node| node.bounds.map(|rect| rect.height()))
            .collect();
        opened += usize::from(rows.len() > 1);
        let least = rows.iter().copied().fold(f32::INFINITY, f32::min);
        if rows.iter().any(|height| *height > 1.5 * least) {
            faults.push(format!("{what}: rows of the heights {rows:?}"));
        }
        driver.click(more).expect("the list put away");
    }
    driver.quit();
    assert!(opened > 0, "GUARD: no bar holds a More list");
    assert!(faults.is_empty(), "{faults:#?}");
}
