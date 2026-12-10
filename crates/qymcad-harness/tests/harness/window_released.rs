//! FUNCTIONS OF THE RELEASED WINDOW driven by hand in real frames: Rebuild everything in the Edit menu; redo by
//! Ctrl+Shift+Z beside Ctrl+Y; Edit in the menu of an operation reopening its tool; the base planes under the Origin
//! making a sketch on a click; a datum renamed in place from its menu; the mark of a clone part; the file of the
//! document named at the right end of the menu bar.

use qymcad_doc::{AnyId, FeatureCode};
use qymcad_harness::{Button, Driver, Fixture, PARAMETER, Parameter, Place, Setup};
use qymcad_phrase::key;

use crate::{row_rect, start, tree_shows};

/// The frames the pointer rests over a button before its tooltip is read: 45 frames of 1/60 s, past the toolkit's
/// delay of half a second.
pub(crate) const TOOLTIP_FRAMES: u32 = 45;

/// How far into a field under its caption a click lands, points: past the gap between them.
const FIELD_DOWN: f32 = 12.0;

/// The height of the menu bar from the top of the window, points.
const MENU_BAR: f32 = 30.0;

/// The menu of the row of `id` opened, and the item of it told by the words of `item` pressed: the item the menu
/// brought up, never a widget of the same words standing before it (the Edit menu's title for the Edit item).
fn row_menu_item(driver: &mut Driver, id: AnyId, item: qymcad_phrase::Key) {
    let at = row_rect(driver, id).center();
    let before = driver.harness().seen().nodes.clone();
    driver.click_with(at, Button::Secondary).expect("the menu of the row");
    let words = driver.say(item);
    let place = driver
        .widgets(&words)
        .into_iter()
        .filter(|node| !before.contains(node))
        .find_map(|node| node.bounds)
        .unwrap_or_else(|| panic!("the menu of the row holds {words:?}"));
    driver.click(place.center()).expect("the item pressed");
}

/// How many steps the history can undo and redo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Steps {
    undo: usize,
    redo: usize,
}

/// The steps the history can undo and redo.
fn history(driver: &Driver) -> Steps {
    Steps { undo: driver.undo_steps().expect("the program runs"), redo: driver.redo_steps().expect("the program runs") }
}

/// REBUILD EVERYTHING in the Edit menu builds every node of the document again: the derived data is replaced.
#[test]
fn rebuild_everything_in_the_edit_menu_builds_the_document_again() {
    let mut driver = start("rebuild-everything");
    Fixture::Block.build(&mut driver).expect("the block");
    let before = driver.harness().read(|read| read.derived().rev()).expect("the program runs");
    driver.menu(&[key!("menu-edit"), key!("menu-rebuild")]).expect("Edit holds Rebuild everything");
    driver.settle().expect("the rebuild ends");
    let after = driver.harness().read(|read| read.derived().rev()).expect("the program runs");
    driver.quit();
    assert_ne!(before, after, "Rebuild everything built nothing again");
}

/// REDO BY CTRL+SHIFT+Z, as the released program answered it beside Ctrl+Y.
#[test]
fn ctrl_shift_z_redoes_the_step_undone() {
    let mut driver = start("redo-shift-z");
    Fixture::Block.build(&mut driver).expect("the block");
    let before = history(&driver);
    driver.undo().expect("Ctrl+Z");
    driver.key_with(egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT).expect("Ctrl+Shift+Z");
    let after = history(&driver);
    driver.quit();
    assert_eq!(after, Steps { redo: 0, ..before }, "Ctrl+Shift+Z did not redo the step undone");
}

/// EDIT IN THE MENU OF AN OPERATION reopens the tool it was made with, as a double click on its row does.
#[test]
fn edit_in_the_menu_of_an_operation_reopens_its_tool() {
    let mut driver = start("menu-edit-reopens");
    Fixture::Block.build(&mut driver).expect("the block");
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    driver.put_down().expect("nothing in hand");
    row_menu_item(&mut driver, extrusion, key!("act-edit"));
    let held = driver.tool_in_hand();
    driver.quit();
    assert!(held.as_ref().is_some_and(|tool| tool.tool.as_str() == "extrude"), "Edit reopened {held:?}");
}

/// THE ORIGIN lists the three base planes and the origin point; a click on a plane makes a sketch on it.
#[test]
fn the_origin_lists_the_base_planes_and_a_click_on_one_makes_a_sketch() {
    let mut driver = start("origin-planes");
    Fixture::FirstPart.build(&mut driver).expect("a part");
    let sketches = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.doc().timeline().in_order().filter(|n| n.kind.code() == FeatureCode::Sketch).count())
            .unwrap_or(0)
    };
    let origin = driver.say(key!("tree-origin-node"));
    let heading = driver.tree_row_showing(&origin).expect("the Origin heading");
    driver.click(heading.center()).expect("the Origin unfolded");
    let missing: Vec<String> = [key!("plane-xy"), key!("plane-xz"), key!("plane-yz")]
        .into_iter()
        .map(|plane| driver.say(plane))
        .filter(|words| driver.widget(words).is_none())
        .collect();
    let before = sketches(&driver);
    let made = if missing.is_empty() {
        driver.press(key!("plane-xz")).expect("XZ clicked");
        sketches(&driver)
    } else {
        before
    };
    driver.quit();
    assert!(missing.is_empty(), "the Origin does not list {missing:?}");
    assert_eq!(made, before + 1, "a click on XZ made no sketch");
}

/// A DATUM IS RENAMED IN PLACE from the menu of its row: the field opens on its name, the name typed is its name after
/// Enter, in one step.
#[test]
fn a_datum_is_renamed_in_place_from_the_menu_of_its_row() {
    let mut driver = start("datum-rename");
    Fixture::PlaneByHandInFile.build(&mut driver).expect("a plane made by hand");
    let datum = driver
        .harness()
        .read(|read| {
            read.doc()
                .timeline()
                .in_order()
                .find(|node| node.kind.code() == FeatureCode::Plane)
                .map(|node| AnyId::Node(node.id))
        })
        .flatten()
        .expect("the plane's node");
    let steps = crate::undo_steps(&driver);
    row_menu_item(&mut driver, datum, key!("act-rename"));
    driver.replace_text("Datum renamed").expect("typed");
    driver.enter().expect("Enter");
    let name = driver.row_words(datum).expect("the program runs");
    let after = crate::undo_steps(&driver);
    driver.quit();
    assert_eq!(name, "Datum renamed", "the datum's row is not renamed");
    assert_eq!(after, steps + 1, "the rename is not one step");
}

/// THE FILE OF THE DOCUMENT is named at the right end of the menu bar.
#[test]
fn the_menu_bar_names_the_file_of_the_document() {
    let mut driver = start("file-on-the-bar");
    Fixture::BlockMovedInFile.build(&mut driver).expect("a block opened from a file");
    let named = driver
        .widgets("block-moved.qcad")
        .into_iter()
        .filter_map(|node| node.bounds)
        .any(|rect| rect.bottom() < MENU_BAR);
    driver.quit();
    assert!(named, "the menu bar does not name the file");
}

/// A CLONE PART is marked in the tree of its assembly.
#[test]
fn a_clone_part_is_marked_in_the_tree() {
    let mut driver = start("clone-mark");
    Fixture::BlockAndCopyInAssembly.build(&mut driver).expect("a block and its copy");
    driver.finish_open().expect("out of the copy");
    let mark = driver.say(key!("tree-clone-mark"));
    let marked = tree_shows(&driver, &mark);
    driver.quit();
    assert!(marked, "the clone part carries no mark");
}

/// A BUTTON OF THE BAR says under the pointer what its command does, the command's hint, as the released bar did; the
/// "More" button says what it holds.
#[test]
fn a_button_of_the_bar_says_what_its_command_does_under_the_pointer() {
    let mut driver = start("bar-hints");
    Fixture::FirstPart.build(&mut driver).expect("a part");
    let commands = driver.harness().commands();
    // the first button of the bar, the sketch, which a part with nothing in it can press
    let button = driver
        .command_buttons()
        .into_iter()
        .find(|button| commands.iter().any(|row| row.name == button.words && row.hint != row.name))
        .expect("a button of the bar whose command has a hint");
    let hint = commands.iter().find(|row| row.name == button.words).map(|row| row.hint.clone()).unwrap_or_default();
    driver.rest_over(button.at.center());
    // the pointer rests past the toolkit's delay of a tooltip, half a second: 45 frames of 1/60 s
    driver.frames_seen(TOOLTIP_FRAMES, |_| {});
    let said = driver.widget(&hint).is_some();
    driver.quit();
    assert!(said, "under the pointer {:?} does not say {hint:?}", button.words);
}

/// THE PATH OF A NAMED VALUE in the window of parameters is a road: a click on it leads to the sketch the value lives
/// in, selected, as the released table led.
#[test]
fn the_path_of_a_named_value_leads_to_the_sketch_it_lives_in() {
    let mut driver = start("params-road");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    Fixture::FirstPart.build_in(&mut driver, setup).expect("a part with a named value");
    let sketch = driver
        .harness()
        .read(|read| {
            read.doc().timeline().in_order().find_map(|node| {
                if let qymcad_doc::FeatureKind::Sketch(sketch) = node.kind { Some(AnyId::Sketch(sketch)) } else { None }
            })
        })
        .flatten()
        .expect("the sketch of the named value");
    driver.press(key!("wb-params")).expect("the window of parameters");
    let name = driver
        .widgets(PARAMETER)
        .into_iter()
        .filter_map(|node| node.bounds)
        .max_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the row of the named value");
    let path = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter_map(|node| node.bounds)
        .filter(|rect| (rect.center().y - name.center().y).abs() < 2.0 && rect.left() >= name.right())
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .expect("the path beside the name");
    driver.escape().expect("the selection let go");
    driver.click(path.center()).expect("the path clicked");
    let went = driver
        .harness()
        .read(|read| read.selection().items().iter().map(|picked| picked.item).collect::<Vec<_>>())
        .unwrap_or_default();
    driver.quit();
    assert_eq!(went, vec![qymcad_doc::ItemRef::Record(sketch)], "the path did not lead to the sketch");
}

/// The file a check writes, in a folder of the home of the check.
fn written_file(driver: &Driver, name: &str) -> std::path::PathBuf {
    let path = driver.home().file(name);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).expect("a folder for the files of the check");
    }
    path
}

/// THE DRAWING OF A SKETCH is exported from the menu of its row, the chooser answered: the file holds it.
#[test]
fn the_menu_of_a_sketch_exports_its_drawing() {
    let mut driver = start("sketch-export");
    Fixture::Block.build(&mut driver).expect("the block");
    let sketch = driver.last_node(Some(FeatureCode::Sketch)).expect("the sketch");
    let path = written_file(&driver, "sketch.svg");
    row_menu_item(&mut driver, sketch, key!("act-export-svg"));
    driver.answer_file(&path).expect("the chooser answered");
    driver.settle().expect("the file written");
    let written = std::fs::read_to_string(&path).unwrap_or_default();
    driver.quit();
    assert!(written.contains("<svg"), "the drawing of the sketch was not written: {written:?}");
}

/// THE MENU OF A COMPONENT counts the components selected in its Copy and Cut, pastes the clipboard where it stands,
/// and exports the component's bodies from its own submenu.
#[test]
fn the_menu_of_a_component_counts_the_selected_pastes_here_and_exports_it() {
    let mut driver = start("component-menu");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let parts: Vec<AnyId> = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let root = doc.root();
            doc.components().store().iter().filter(|c| c.parent == Some(root)).map(|c| AnyId::Component(c.id)).collect()
        })
        .unwrap_or_default();
    let count =
        |driver: &Driver| driver.harness().read(|read| read.doc().components().store().iter().count()).unwrap_or(0);
    driver.click(row_rect(&driver, parts[0]).center()).expect("the first part");
    driver.click_holding(row_rect(&driver, parts[1]).center(), egui::Modifiers::COMMAND).expect("and the second");
    let copy_two = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("act-copy-selected")).with("n", qymcad_phrase::Arg::Count(2)));
    let at = row_rect(&driver, parts[0]).center();
    driver.click_with(at, Button::Secondary).expect("the menu of the row");
    let counted = driver.widget(&copy_two).is_some();
    driver.escape().expect("the menu closed");
    row_menu_item(&mut driver, parts[0], key!("act-copy-ctrl-c"));
    let before = count(&driver);
    row_menu_item(&mut driver, parts[0], key!("act-paste-here"));
    let pasted = count(&driver);
    let path = written_file(&driver, "part.step");
    let at = row_rect(&driver, parts[1]).center();
    driver.click_with(at, Button::Secondary).expect("the menu of the row");
    driver.press(key!("act-export")).expect("the submenu of the export");
    let step = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("file-export-as")).with("format", qymcad_phrase::Arg::Text("STEP".to_owned())),
    );
    driver.press_words(&step).expect("STEP in the submenu");
    driver.answer_file(&path).expect("the chooser answered");
    driver.settle().expect("the file written");
    let written = std::fs::read_to_string(&path).unwrap_or_default();
    driver.quit();
    assert!(counted, "Copy does not count the two parts selected");
    assert!(pasted > before, "Paste here pasted nothing: {before} components, {pasted} after");
    assert!(written.contains("ISO-10303-21"), "the part was not exported");
}

/// The name the chooser of the last file asked was offered with.
fn offered_name(driver: &Driver) -> Option<String> {
    driver.harness().os().asked().last().and_then(|asked| asked.file_name.clone())
}

/// A row exported and the name its file is to be offered under.
struct Offer {
    row: AnyId,
    wanted: String,
}

/// AN EXPORT FROM THE MENU OF A ROW IS OFFERED UNDER THE PATH OF THE ROW: in an assembly, a sub-assembly made with U and
/// a part made in it with N; from the sub-assembly, the part's row exports STEP and the chooser offers the names of
/// the sub-assembly and the part joined by `_`; from the root, the sub-assembly's row offers its own name. Reported
/// behaviour: a part exported from the menu of its row was offered under the name of the project, wanted as
/// `Torso_Head_Ear` for the part Ear in the sub-assembly Head of Torso.
#[test]
fn an_export_from_the_menu_of_a_row_is_offered_under_the_path_of_the_row() {
    let mut driver = start("export-under-the-path");
    Fixture::EmptyAssembly.build(&mut driver).expect("an assembly");
    driver.key(egui::Key::U).expect("a sub-assembly made and stepped into");
    driver.key(egui::Key::N).expect("a part made in it and stepped into");
    driver.settle().expect("settled");
    let part = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components().store().iter().filter(|c| c.kind == qymcad_doc::ComponentKind::Part).last().map(|c| c.id)
        })
        .flatten()
        .expect("a part in a sub-assembly");
    let sub = driver
        .harness()
        .read(|read| read.doc().component(part).and_then(|c| c.parent))
        .flatten()
        .map(AnyId::Component)
        .expect("the sub-assembly holding it");
    let part = AnyId::Component(part);
    // up to the sub-assembly, whose tree shows the part
    driver.key_with(egui::Key::Enter, egui::Modifiers::COMMAND).expect("one level up");
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    let step = driver.harness().say(
        &qymcad_phrase::Phrase::new(key!("file-export-as")).with("format", qymcad_phrase::Arg::Text("STEP".to_owned())),
    );
    let offers = [
        Offer {
            row: part,
            wanted: format!(
                "{}_{}.step",
                driver.row_words(sub).expect("the name of the sub-assembly"),
                driver.row_words(part).expect("the name of the part")
            ),
        },
        Offer { row: sub, wanted: format!("{}.step", driver.row_words(sub).expect("the name of the sub-assembly")) },
    ];
    for Offer { row, wanted } in offers {
        let at = row_rect(&driver, row).center();
        driver.click_with(at, Button::Secondary).expect("the menu of the row");
        driver.press(key!("act-export")).expect("the submenu of the export");
        driver.press_words(&step).expect("STEP in the submenu");
        driver.settle().expect("settled");
        let offered = offered_name(&driver);
        if offered.as_deref() != Some(wanted.as_str()) {
            faults.push(format!("{row:?}: offered {offered:?}, wanted {wanted:?}"));
        }
        // the chooser closed without a file, as the person closes it
        let _closed = driver.harness().os().answer(qymcad_home::Chosen::Nothing);
        driver.settle().expect("settled");
        // up to the root, whose tree shows the sub-assembly
        driver.key_with(egui::Key::Enter, egui::Modifiers::COMMAND).expect("one level up");
        driver.settle().expect("settled");
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Every file named `name` under `folder`, at any depth.
fn files_named(folder: &std::path::Path, name: &str) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .flat_map(|path| {
            if path.is_dir() {
                files_named(&path, name)
            } else if path.file_name().is_some_and(|file| file == name) {
                vec![path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

/// REPORT A PROBLEM in the Help menu: what happened typed, the files gathered into one folder of the home of the
/// program with the report written in it. Nothing is sent: the form is only an address the system would open.
#[test]
fn report_a_problem_gathers_the_report_into_a_folder() {
    let mut driver = start("report-a-problem");
    driver.menu(&[key!("menu-help"), key!("help-report")]).expect("Help holds Report a problem");
    let what = driver.say(key!("report-what"));
    let opened = driver.harness().dialog_open("report");
    let caption = driver.widgets(&what).into_iter().find_map(|node| node.bounds).expect("the caption of what happened");
    // the field stands right under its caption, across the window
    driver.click(egui::pos2(caption.left() + FIELD_DOWN, caption.bottom() + FIELD_DOWN)).expect("the field clicked");
    driver.type_text("The fillet fails on the edge of the housing").expect("typed");
    driver.press(key!("report-collect")).expect("Gather the files");
    let reports = files_named(driver.home().path(), "report.md");
    let written = reports.first().map(|path| std::fs::read_to_string(path).unwrap_or_default()).unwrap_or_default();
    driver.quit();
    assert!(opened, "the window of the report did not open");
    assert!(written.contains("The fillet fails"), "no report gathered: {reports:?}");
}

/// THE DOCUMENT ATTACHED TO A REPORT IS SAID TO GO PUBLIC where its tick is: an untitled document says it cannot be
/// attached, a saved one, ticked, says that the tracker shows it to everyone.
#[test]
fn the_document_ticked_onto_a_report_is_said_to_go_public() {
    let mut driver = start("report-document-public");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.menu(&[key!("menu-help"), key!("help-report")]).expect("Help holds Report a problem");
    let unsaved = driver.widget(&driver.say(key!("report-doc-unsaved"))).is_some();
    driver.escape().expect("the window closed");
    let path = driver.home().file("block.qcad");
    driver.save_as(&path).expect("the block saved");
    driver.menu(&[key!("menu-help"), key!("help-report")]).expect("Help holds Report a problem");
    let public = driver.say(key!("report-doc-public"));
    let before = driver.widget(&public).is_some();
    if !before {
        driver.press(key!("report-attach-doc")).expect("the tick of the document");
    }
    let after = driver.widget(&public).is_some();
    driver.quit();
    assert!(unsaved, "an untitled document does not say it cannot be attached");
    assert!(after, "the document ticked onto the report does not say it goes public");
}

/// A FACE OF A BODY PICKED ALONE in the view is shown by the card of the Part for a face, with no card of the body
/// above it, as the released panel showed it.
#[test]
fn a_face_picked_alone_shows_no_card_of_its_body() {
    let mut driver = start("face-card");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    driver.escape().expect("the selection let go");
    driver.click_aim(&qymcad_tool::Aim::Face(qymcad_math::Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top face");
    let picked = driver
        .harness()
        .read(|read| read.selection().items().iter().all(|picked| picked.sub.is_some()))
        .unwrap_or(false);
    let name = driver.say(key!("pp-name"));
    let body_card = driver.widget(&name).is_some();
    driver.quit();
    assert!(picked, "the click picked no face");
    assert!(!body_card, "the card of the body stands over the face picked");
}

/// THE EMBEDDED ORIGINALS OF THE IMPORTS are listed under the tree, and the menu of one brings the file in again, as
/// the session reads a file chosen on the disk.
#[test]
fn a_kept_file_of_an_import_is_listed_under_the_tree_and_brought_in_again() {
    let mut driver = start("import-sources");
    Fixture::MeshOfBlock.build(&mut driver).expect("a mesh brought in");
    let kept = driver.harness().read(|read| read.doc().sources().len()).unwrap_or(0);
    let heading = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("tree-import-sources")).with("n", qymcad_phrase::Arg::Count(1)));
    let listed = driver.widget(&heading).is_some();
    let made = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.doc().timeline().in_order().count() + usize::from(read.pending().is_some()))
            .unwrap_or(0)
    };
    let before = made(&driver);
    if listed {
        driver.press_words(&heading).expect("the section unfolded");
        let name = driver
            .harness()
            .read(|read| read.doc().sources().iter().next().map(|source| source.file_name.clone()))
            .flatten()
            .unwrap_or_default();
        let row = driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| qymcad_harness::words_of(node).is_some_and(|words| words.starts_with(&name)))
            .find_map(|node| node.bounds)
            .expect("the row of the kept file");
        driver.click_with(row.center(), Button::Secondary).expect("the menu of the kept file");
        driver.press(key!("tree-source-again")).expect("Bring this file in again");
        driver.settle().expect("the file read");
    }
    let after = made(&driver);
    driver.quit();
    assert_eq!(kept, 1, "the fixture keeps one file");
    assert!(listed, "the tree does not list the kept file");
    assert!(after > before, "the file was not brought in again: {before} -> {after}");
}

/// A BODY OF A PART IS RENAMED IN PLACE from the menu of its row, in one step, as the released menu of a body's row
/// offered it.
#[test]
fn a_body_is_renamed_in_place_from_the_menu_of_its_row() {
    let mut driver = start("body-rename");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    let body = crate::body_words(&driver, 1);
    let row = driver.tree_row_showing(&body).expect("the row of the body");
    let steps = crate::undo_steps(&driver);
    let before = driver.harness().seen().nodes.clone();
    driver.click_with(row.center(), Button::Secondary).expect("the menu of the row");
    let rename = driver.say(key!("act-rename"));
    let item = driver
        .widgets(&rename)
        .into_iter()
        .filter(|node| !before.contains(node))
        .find_map(|node| node.bounds)
        .expect("the menu of a body's row holds Rename");
    driver.click(item.center()).expect("Rename pressed");
    driver.replace_text("Housing").expect("typed");
    driver.enter().expect("Enter");
    let renamed = tree_shows(&driver, "Housing");
    let after = crate::undo_steps(&driver);
    driver.quit();
    assert!(renamed, "the body's row is not renamed");
    assert_eq!(after, steps + 1, "the rename is not one step");
}

/// EDIT THE PATTERN in the menu of the source of a pattern of components reopens the pattern's tool, as the released
/// menu of a component offered it.
#[test]
fn edit_the_pattern_in_the_menu_of_its_source_reopens_it() {
    let mut driver = start("component-edit-pattern");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block picked");
    let pattern = driver.tool("assembly", qymcad_tool::code!("comp-pattern")).expect("the pattern of components");
    driver.take(&pattern).expect("the pattern taken with the block picked");
    driver.enter().expect("Enter");
    driver.put_down().expect("the pattern put down");
    driver.settle().expect("the program settles");
    let source = driver
        .harness()
        .read(|read| read.doc().comp_patterns().iter().next().map(|pattern| AnyId::Component(pattern.source)))
        .flatten()
        .expect("the source of the pattern");
    row_menu_item(&mut driver, source, key!("act-edit-array"));
    let held = driver.tool_in_hand();
    driver.quit();
    assert_eq!(held, Some(pattern), "Edit the pattern did not reopen it");
}

/// PASTE HERE ON A SUB-ASSEMBLY'S ROW pastes into that sub-assembly, as the released program pasted into the
/// sub-assembly selected rather than into the assembly worked in.
#[test]
fn paste_here_on_a_subassembly_row_pastes_into_it() {
    let mut driver = start("paste-into-subassembly");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let root = driver.harness().read(|read| read.doc().root()).expect("the program runs");
    let parts: Vec<AnyId> = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components().store().iter().filter(|c| c.parent == Some(root)).map(|c| AnyId::Component(c.id)).collect()
        })
        .unwrap_or_default();
    driver.run_named("assembly", qymcad_tool::code!("new-subassembly")).expect("a new sub-assembly");
    if driver.harness().read(|read| read.context().active()).flatten().is_some() {
        driver.finish_open().expect("back at the root");
    }
    let sub = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components()
                .store()
                .iter()
                .find(|c| c.parent == Some(root) && c.kind == qymcad_doc::ComponentKind::Assembly)
                .map(|c| c.id)
        })
        .flatten()
        .expect("the sub-assembly");
    row_menu_item(&mut driver, parts[0], key!("act-copy-ctrl-c"));
    row_menu_item(&mut driver, AnyId::Component(sub), key!("act-paste-here"));
    let inside = driver
        .harness()
        .read(|read| read.doc().components().store().iter().filter(|c| c.parent == Some(sub)).count())
        .unwrap_or(0);
    driver.quit();
    assert_eq!(inside, 1, "the paste did not land in the sub-assembly");
}
