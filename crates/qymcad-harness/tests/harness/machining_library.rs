//! THE WINDOW OF THE LIBRARIES AND THE MATERIAL OF A SETUP, from the click: a built-in cutter copied into the person's
//! own library, its sizes typed and written, taken from the window for the operation in hand, put in place of a tool
//! of the project; a material chosen in "Set up" offers the feeds and the speed of its operations, in one step, and
//! keeps the ones typed; the search of a long list leaves what it finds. A built-in holder copied is given another
//! step and a height and written; a cutter of the person's is put in a holder of the libraries by the button beside
//! it and written with it.

use qymcad_cam::{CamSection, OperationKind, ToolOrigin};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, Sight};
use qymcad_home::{Folder, Home, Resource, ResourceBytes, ResourceKind};
use qymcad_phrase::{Key, key};
use qymcad_tool::{Aim, FieldKey, ModeKey, code};
use qymcad_tooling::{HolderLibrary, MaterialLibrary, ToolLibrary, built_in_holder_libraries};

use crate::machining::{block_in_hand, cam_section};

/// The contour in hand applied.
fn applied(driver: &mut Driver) {
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
}

/// The window opened on the part `tab`.
pub(crate) fn open(driver: &mut Driver, tab: Key) {
    driver.run_named(qymcad::harness::MACHINING, code!("kits")).expect("the command of the window");
    driver.settle().expect("the program comes to rest");
    assert!(driver.harness().dialog_open("machining-kits"), "the window did not open");
    pressed(driver, tab);
}

/// The button or the tab `word` pressed.
pub(crate) fn pressed(driver: &mut Driver, word: Key) {
    driver.press(word).unwrap_or_else(|why| panic!("{word:?}: {why:?}"));
    driver.settle().expect("the program comes to rest");
}

/// `text` typed over the field of the card after `caption`, Enter.
pub(crate) fn typed(driver: &mut Driver, caption: Key, text: &str) {
    typed_in(driver, caption, text);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
}

/// The bytes of the one library of `kind` in the person's folder.
fn own_bytes(driver: &Driver, kind: ResourceKind) -> ResourceBytes {
    let files = crate::resource_files(driver, kind);
    assert_eq!(files.len(), 1, "the libraries of the person: {files:?}");
    ResourceBytes::File(crate::resource_bytes(driver, kind, &files[0]).expect("the file read"))
}

/// The feed, the plunge and the speed of the contour `at`.
fn rates(section: &CamSection, at: usize) -> [f64; 3] {
    let entry = section.operations().nth(at).expect("the contour");
    let OperationKind::Contour(record) = &entry.op.kind else { panic!("a contour") };
    [record.rates.cut, record.rates.plunge, record.rates.spindle]
}

#[test]
fn a_cutter_copied_into_my_library_is_edited_written_taken_for_the_operation_and_put_in_place_of_a_tool() {
    let mut driver = block_in_hand("machining-library-cutter", code!("contour"));
    applied(&mut driver);
    let t1 = cam_section(&driver).tools().next().map(|entry| entry.id).expect("the fresh end mill");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("a second contour in hand");
    open(&mut driver, key!("cam-lib-cutters"));
    driver.press_words("Flat end mill 8 mm, 2 flutes").expect("the cutter in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    typed(&mut driver, key!("cam-lib-field-diameter"), "7.5");
    typed(&mut driver, key!("cam-lib-field-maker"), "Acme");
    let before = ToolLibrary::read(own_bytes(&driver, ResourceKind::ToolLibrary)).expect("the library reads");
    assert!((before.records()[0].record.shape.diameter().mm - 8.0).abs() < 1e-9, "written before Save");
    pressed(&mut driver, key!("cam-kit-save"));
    let own = ToolLibrary::read(own_bytes(&driver, ResourceKind::ToolLibrary)).expect("the library reads");
    let record = own.records()[0].record.clone();
    assert!((record.shape.diameter().mm - 7.5).abs() < 1e-9, "the diameter typed is not in the file: {record:?}");
    assert_eq!(record.bought.maker, "Acme", "the maker typed is not in the file");

    pressed(&mut driver, key!("cam-lib-take"));
    let in_hand = driver.harness().held(|tool| tool.spec.id.tool.as_str().to_owned());
    assert_eq!(in_hand.as_deref(), Some("contour"), "the window put the tool down");
    crate::windows::close_libraries(&mut driver);
    applied(&mut driver);
    let section = cam_section(&driver);
    let second = section.operations().nth(1).and_then(|entry| section.tool(entry.op.tool)).expect("its tool");
    assert_eq!(second.record, record, "the contour is not cut with the cutter taken");

    open(&mut driver, key!("cam-lib-cutters"));
    let first = qymcad_harness::tool_row_words(&driver, section.tool(t1).expect("T1"));
    driver
        .press_row_button(qymcad_harness::RowButton { words: &first, glyph: egui_phosphor::regular::SWAP })
        .expect("the cutter put in place of T1");
    driver.settle().expect("the program comes to rest");
    let replaced = cam_section(&driver);
    let tool = replaced.tool(t1).expect("T1").clone();
    driver.undo().expect("Ctrl+Z");
    driver.settle().expect("the program comes to rest");
    let back = cam_section(&driver);
    driver.quit();
    assert_eq!(tool.number, 1, "the number of the tool is lost");
    assert_eq!(tool.record, record, "T1 is not the cutter shown");
    assert!(matches!(tool.origin, ToolOrigin::Library(_)), "where it came from is lost");
    assert_eq!(back, section, "one step back does not bring the tool back");
}

#[test]
fn a_number_that_makes_no_cutter_is_refused_in_words_and_undo_all_edits_brings_the_file_back() {
    let mut driver = crate::start("machining-library-refused");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    open(&mut driver, key!("cam-lib-cutters"));
    driver.press_words("Flat end mill 8 mm, 2 flutes").expect("the cutter in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    let told = driver.harness().told().len();
    // a cutter shorter than its flutes
    typed(&mut driver, key!("cam-lib-field-length"), "5");
    assert!(driver.harness().told().len() > told, "a length shorter than the flutes is not said");
    typed(&mut driver, key!("cam-lib-field-diameter"), "9");
    assert!(driver.widgets("Flat end mill 9 mm, 2 flutes").len() > 1, "the card and the table do not follow");
    pressed(&mut driver, key!("cam-kit-revert"));
    assert!(driver.widgets("Flat end mill 9 mm, 2 flutes").is_empty(), "the edit stayed");
    pressed(&mut driver, key!("cam-kit-delete"));
    let shown = driver.harness().seen().nodes.len();
    pressed(&mut driver, key!("cam-kit-save"));
    let left = ToolLibrary::read(own_bytes(&driver, ResourceKind::ToolLibrary)).expect("the library reads");
    driver.quit();
    assert!(shown > 0 && left.records().is_empty(), "the record deleted is in the file: {left:?}");
}

#[test]
fn a_material_is_found_by_its_grade_copied_and_its_numbers_written() {
    let mut driver = crate::start("machining-library-material");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    open(&mut driver, key!("cam-lib-materials"));
    let pine = driver.say(key!("cam-material-softwood"));
    let standing = driver.widgets(&pine).len();
    let hint = driver.say(key!("cam-lib-search"));
    let field = driver.widget(&hint).and_then(|node| node.bounds);
    crate::machining_import::search_at(&mut driver, field, "6061");
    let aluminium = driver.say(key!("cam-material-aluminium"));
    assert!(driver.widgets(&pine).len() < standing, "the pine stands in the table under 6061");
    driver.press_words(&aluminium).expect("the aluminium in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    typed(&mut driver, key!("cam-lib-field-name"), "My alloy");
    pressed(&mut driver, key!("cam-kit-save"));
    let own = MaterialLibrary::read(own_bytes(&driver, ResourceKind::MaterialLibrary)).expect("the library reads");
    driver.quit();
    let names: Vec<_> = own.records().iter().map(|entry| entry.record.name.clone()).collect();
    assert_eq!(names, vec![qymcad_toolpath::RecordName::Typed("My alloy".to_owned())]);
}

/// The button of `word` on the card pressed - of several alike, the one nearest the middle of the window - the card
/// wheeled first until it stands in the lower half of the window, clear of the bar over the card, as a person scrolls
/// a long card to it.
fn pressed_in_sight(driver: &mut Driver, word: Key) {
    let words = driver.say(word);
    let window = driver.window(&driver.say(key!("cam-kits-title"))).expect("the window of the libraries");
    let sight = Sight {
        words: &words,
        // the lower half of the window: below the tabs, the bar and the heading of the card, above its foot
        within: egui::Rect::from_x_y_ranges(window.x_range(), window.center().y..=window.max.y - 4.0),
        // over the card, on the right of the window
        over: egui::pos2(window.max.x - window.width() / 4.0, window.center().y),
    };
    let button = driver.wheeled_into_sight(&sight).expect("the button brought into the window");
    driver.click(button.center()).expect("the button pressed");
    driver.settle().expect("the program comes to rest");
}

/// The first material of the person's library: the number of its classes, and the diameters of the chip of each.
fn first_material(driver: &Driver) -> Vec<Vec<f64>> {
    let own = MaterialLibrary::read(own_bytes(driver, ResourceKind::MaterialLibrary)).expect("the library reads");
    let material = own.records().first().map(|entry| entry.record.clone()).expect("a material of the person's");
    material.cutting.iter().map(|data| data.chip_load.iter().map(|row| row.diameter).collect()).collect()
}

/// How many rows of the chip `classes` hold together.
fn rows_of(classes: &[Vec<f64>]) -> usize {
    classes.iter().map(Vec::len).sum()
}

#[test]
fn a_material_is_given_a_diameter_of_the_chip_and_a_class_and_both_are_taken_away_by_their_buttons() {
    let mut driver = crate::start("machining-library-material-rows");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    open(&mut driver, key!("cam-lib-materials"));
    driver.press_words(&driver.say(key!("cam-material-aluminium"))).expect("the aluminium in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    pressed(&mut driver, key!("cam-kit-save"));
    let before = first_material(&driver);
    pressed_in_sight(&mut driver, key!("cam-lib-chip-add"));
    pressed_in_sight(&mut driver, key!("cam-lib-class-add"));
    pressed(&mut driver, key!("cam-kit-save"));
    let more = first_material(&driver);
    pressed_in_sight(&mut driver, key!("cam-lib-chip-remove"));
    pressed(&mut driver, key!("cam-kit-save"));
    let dropped = first_material(&driver);
    pressed_in_sight(&mut driver, key!("cam-lib-class-remove"));
    pressed(&mut driver, key!("cam-kit-save"));
    let fewer = first_material(&driver);
    driver.quit();
    // the diameter added to a class is twice its last, and stands last
    let grown = before.iter().zip(&more).find(|pair| pair.1.len() == pair.0.len() + 1);
    let doubled = grown.is_some_and(|pair| pair.1.last() == pair.0.last().map(|last| last * 2.0).as_ref());
    assert_eq!(more.len(), before.len() + 1, "no class added: {before:?} -> {more:?}");
    // the class added copies the last as it stood, its rows of the chip with it
    assert_eq!(rows_of(&more), rows_of(&before) + more.last().map_or(0, Vec::len) + 1, "{before:?} -> {more:?}");
    assert!(doubled, "the diameter added is not twice the last of its class: {before:?} -> {more:?}");
    assert_eq!(rows_of(&dropped), rows_of(&more) - 1, "the diameter is not taken away: {more:?} -> {dropped:?}");
    assert_eq!(fewer.len(), dropped.len() - 1, "the class is not taken away: {dropped:?} -> {fewer:?}");
    // the class went with all its rows
    let gone = rows_of(&dropped) - rows_of(&fewer);
    assert!(dropped.iter().any(|class| class.len() == gone), "{dropped:?} -> {fewer:?}");
}

#[test]
fn a_material_chosen_in_set_up_offers_the_rates_of_its_operations_and_keeps_those_typed() {
    let mut driver = block_in_hand("machining-library-rates", code!("contour"));
    applied(&mut driver);
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("a second contour in hand");
    driver.type_number(&FieldKey::of(code!("feed")), 777.0).expect("the feed typed");
    applied(&mut driver);
    let before = cam_section(&driver);

    let setup = qymcad_harness::plan_row_words(&driver, key!("cam-plan-setup-row"), 1);
    driver.double_click_words(&setup).expect("the row of the setup double-clicked");
    driver.settle().expect("the program comes to rest");
    let softwood = driver.say(key!("cam-material-softwood"));
    let mode = driver.mode_named(&ModeKey::of(code!("material")), &softwood).expect("the pine in the list");
    driver.set_mode(&mode).expect("the pine chosen");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let chosen = cam_section(&driver);
    driver.undo().expect("Ctrl+Z");
    driver.settle().expect("the program comes to rest");
    let back = cam_section(&driver);
    driver.quit();
    assert!(chosen.setups().next().is_some_and(|entry| entry.setup.material.is_some()), "the setup keeps no material");
    assert_ne!(rates(&chosen, 0), rates(&before, 0), "the rates offered do not follow the material");
    assert!((rates(&chosen, 1)[0] - 777.0).abs() < 1e-9, "the feed typed changed: {:?}", rates(&chosen, 1));
    assert!((rates(&chosen, 1)[1] - rates(&before, 1)[1]).abs() > 1e-9, "the plunge offered stands");
    assert_eq!(back, before, "the material and the rates are not one step");
}

#[test]
fn a_feed_typed_and_taken_out_of_its_field_is_the_one_offered_again() {
    let mut driver = block_in_hand("machining-library-cleared", code!("contour"));
    applied(&mut driver);
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("a second contour in hand");
    let feed = FieldKey::of(code!("feed"));
    driver.type_number(&feed, 777.0).expect("the feed typed");
    driver.type_field(&feed, "").expect("the field emptied");
    applied(&mut driver);
    let section = cam_section(&driver);
    driver.quit();
    assert!((rates(&section, 1)[0] - rates(&section, 0)[0]).abs() < 1e-9, "{:?}", rates(&section, 1));
    let second = section.operations().nth(1).expect("the second contour");
    assert!(second.op.kind.offers_rates(), "the rate emptied is kept as typed");
}

/// The part of the window of the libraries a field is typed in, points from its top: below its tabs and its bar of
/// buttons, where the first row of a card stands.
const UNDER_THE_BAR: f32 = 96.0;

/// `text` typed over the field of the card after `caption`, the keyboard left in it; the card wheeled first until the
/// caption stands in the window, as a person scrolls a long card to it.
pub(crate) fn typed_in(driver: &mut Driver, caption: Key, text: &str) {
    let words = driver.say(caption);
    let window = driver.window(&driver.say(key!("cam-kits-title"))).expect("the window of the libraries");
    // the caption of the field on the card, right of a head of the table that says the same words
    let found = driver.widgets(&words).into_iter().filter_map(|node| node.bounds);
    let label =
        found.max_by(|one, other| one.center().x.total_cmp(&other.center().x)).expect("the caption on the card");
    let sight = Sight {
        words: &words,
        within: egui::Rect::from_x_y_ranges(label.x_range(), window.min.y + UNDER_THE_BAR..=window.max.y - 8.0),
        over: egui::pos2(label.center().x, window.center().y),
    };
    let caption = driver.wheeled_into_sight(&sight).expect("the caption brought into the window");
    // the field right of the caption on its line: the bar of a tool in hand behind the window has fields of its own
    let nodes = driver.harness().seen().nodes.clone();
    let beside =
        nodes.into_iter().filter(|node| node.role == "TextInput").filter_map(|node| node.bounds).filter(|field| {
            field.min.x >= caption.max.x && (field.center().y - caption.center().y).abs() < caption.height()
        });
    let field = beside
        .min_by(|one, other| one.min.x.total_cmp(&other.min.x))
        .unwrap_or_else(|| panic!("no field after {words}"));
    driver.click(field.center()).expect("the field clicked");
    driver.replace_text(text).expect("the text typed");
}

#[test]
fn a_number_typed_and_left_by_a_click_on_write_or_on_a_tab_is_kept_and_a_copy_made_then_is_not_lost() {
    let mut driver = crate::start("machining-library-left");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    open(&mut driver, key!("cam-lib-cutters"));
    driver.press_words("Flat end mill 8 mm, 2 flutes").expect("the cutter in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    let sizes = |driver: &Driver| -> Vec<f64> {
        let own = ToolLibrary::read(own_bytes(driver, ResourceKind::ToolLibrary)).expect("the library reads");
        own.records().iter().map(|entry| entry.record.shape.diameter().mm).collect()
    };
    typed_in(&mut driver, key!("cam-lib-field-diameter"), "7.5");
    pressed(&mut driver, key!("cam-kit-save"));
    let written = sizes(&driver);
    typed_in(&mut driver, key!("cam-lib-field-diameter"), "7");
    pressed(&mut driver, key!("cam-lib-materials"));
    pressed(&mut driver, key!("cam-lib-cutters"));
    // a copy of what stands on the desk, then everything written: the edit and the copy are both in the file
    pressed(&mut driver, key!("cam-kit-copy"));
    let copied = sizes(&driver);
    pressed(&mut driver, key!("cam-kit-save"));
    let all = sizes(&driver);
    driver.quit();
    assert_eq!(written, vec![7.5], "Write took the number from before the click");
    assert_eq!(copied, vec![7.5, 7.0], "a copy wrote an edit nobody wrote, or not itself");
    assert_eq!(all, vec![7.0, 7.0], "the number left by a click on a tab, or the copy, is lost");
}

#[test]
fn a_feed_typed_before_and_taken_out_of_a_reopened_operation_is_the_one_offered() {
    let mut driver = block_in_hand("machining-library-reopened", code!("contour"));
    let feed = FieldKey::of(code!("feed"));
    driver.type_number(&feed, 777.0).expect("the feed typed");
    applied(&mut driver);
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-contour-row"), 1);
    driver.double_click_words(&row).expect("the row of the contour double-clicked");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&feed, "").expect("the field emptied");
    applied(&mut driver);
    let section = cam_section(&driver);
    driver.quit();
    assert!((rates(&section, 0)[0] - 777.0).abs() > 1.0, "the number taken out came back as offered");
}

/// A HOLDER COPIED IS GIVEN STEPS AND A CUTTER IS PUT IN A HOLDER: on the tab "Holders" the nut of ER25 copied, the
/// height of its one step typed 30 and its steps typed 2, written - two steps in the file, the first the nut 30 tall,
/// the second added as the top one; a cutter copied on the tab "Cutters", the round button beside the nut of ER11
/// pressed and written - the cutter in the file stands in that holder.
#[test]
fn a_holder_copied_is_given_steps_and_a_cutter_of_my_own_is_put_in_a_holder_of_the_libraries() {
    let mut driver = crate::start("machining-library-holder");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let built_in = HolderLibrary::read(built_in_holder_libraries()[0].bytes.clone()).expect("the built-in holders");
    let holder = |key: &str| built_in.record(key).map(|entry| entry.record.clone()).expect("a built-in holder");
    open(&mut driver, key!("cam-lib-holders"));
    driver.press_words(&driver.say(key!("cam-holder-er25-nut"))).expect("the nut of ER25 in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    typed(&mut driver, key!("cam-holder-step-height"), "30");
    typed(&mut driver, key!("cam-holder-steps"), "2");
    pressed(&mut driver, key!("cam-kit-save"));
    let own = HolderLibrary::read(own_bytes(&driver, ResourceKind::HolderLibrary)).expect("my holders read");
    let steps = own.records().first().map(|entry| entry.record.steps.clone()).unwrap_or_default();
    let nut = holder("er25-nut").steps[0];

    pressed(&mut driver, key!("cam-lib-cutters"));
    driver.press_words("Flat end mill 8 mm, 2 flutes").expect("the cutter in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    let er11 = driver.say(key!("cam-holder-er11-nut"));
    // the holders offered stand under the card, under the drawing of the cutter: wheeled to as a person scrolls
    let window = driver.window(&driver.say(key!("cam-kits-title"))).expect("the window of the libraries");
    let sight = Sight {
        words: &er11,
        within: egui::Rect::from_x_y_ranges(window.x_range(), window.min.y + UNDER_THE_BAR..=window.max.y - 8.0),
        over: egui::pos2(window.max.x - window.width() / 4.0, window.center().y),
    };
    driver.wheeled_into_sight(&sight).expect("the nut of ER11 brought into the window");
    driver
        .press_row_button(qymcad_harness::RowButton { words: &er11, glyph: egui_phosphor::regular::CIRCLE })
        .expect("the cutter put in the nut of ER11");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-save"));
    let cutters = ToolLibrary::read(own_bytes(&driver, ResourceKind::ToolLibrary)).expect("my cutters read");
    let held = cutters.records().first().and_then(|entry| entry.record.holder.clone());
    driver.quit();
    assert_eq!(steps.len(), 2, "two steps typed: {steps:?}");
    assert!((steps[0].height.mm - 30.0).abs() < 1e-9, "the first step is not 30 tall: {steps:?}");
    let copied = qymcad_toolpath::HolderStep { height: steps[0].height, ..nut };
    assert_eq!(steps[0], copied, "the first step is not the nut copied");
    assert_eq!(steps[1], steps[0], "the step added is not the top one");
    assert_eq!(held, Some(holder("er11-nut")), "the cutter does not stand in the nut of ER11");
}

/// A library of the person's as they keep it by hand: comments over it, between its rows and on the line of a row.
const MY_CUTTERS: &str = r#"// my cutters, measured on the shelf (left)
ToolLibrary(
    format: 1,
    id: "my-cutters",
    name: Typed("My cutters"),
    tools: [
        // the big one
        (key: "my-6", tool: (name: Typed("Big six"), shape: FlatEnd((diameter: (mm: 6.0), flutes: 2, flute_length: (mm: 22.0))), made_of: Carbide)),
        (key: "my-3", tool: (name: Typed("Small three"), shape: FlatEnd((diameter: (mm: 3.0), flutes: 2, flute_length: (mm: 12.0))), made_of: Carbide)), // worn (a little)
    ],
)
// the end
"#;

#[test]
fn a_library_of_mine_kept_by_hand_and_edited_in_the_window_keeps_every_comment_and_every_row_not_changed() {
    let home =
        qymcad_harness::CheckHome::under(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")), "machining-library-kept")
            .expect("a home of the check");
    crate::put_resource(
        &home,
        &crate::ResourceFile { kind: ResourceKind::ToolLibrary, name: "my-cutters.ron", text: MY_CUTTERS },
    );
    let mut driver = Driver::start(qymcad_harness::Machine::of(home)).expect("the program starts");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    open(&mut driver, key!("cam-lib-cutters"));
    driver.press_words("Big six").expect("the cutter of mine in the table");
    driver.settle().expect("the program comes to rest");
    typed(&mut driver, key!("cam-lib-field-diameter"), "6.5");
    pressed(&mut driver, key!("cam-kit-save"));
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::ToolLibrary));
    let written = std::fs::read_to_string(folder.join("my-cutters.ron")).expect("the file of mine");
    driver.quit();
    assert_eq!(crate::comments(&written), crate::comments(MY_CUTTERS), "a comment of the file is lost:\n{written}");
    let small = MY_CUTTERS.lines().find(|line| line.contains("my-3")).expect("the small one");
    assert!(written.lines().any(|line| line == small), "the row not changed is written again:\n{written}");
    let own = ToolLibrary::read(ResourceBytes::File(written.into_bytes())).expect("the file reads");
    let big = own.record("my-6").expect("the big one").record.shape.diameter().mm;
    assert!((big - 6.5).abs() < 1e-9, "the diameter typed is not in the file: {big}");
}

/// Frames with no input the probe of reading watches.
const WATCHED_FRAMES: u32 = 5;

#[test]
fn frames_with_the_cutters_offered_on_a_bar_and_the_window_of_the_libraries_open_read_no_library_again() {
    let mut driver = crate::start("machining-libraries-read-once");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour on the top");
    let mode = crate::machining_tools::tool_named(&driver, "Flat end mill 6 mm, 3 flutes");
    driver.set_mode(&mode).expect("a cutter of the library chosen");
    applied(&mut driver);
    let before = qymcad_math::work::done_here();
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour on the top again");
    driver.frames_seen(WATCHED_FRAMES, |_| {});
    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    open(&mut driver, key!("cam-lib-cutters"));
    driver.frames_seen(WATCHED_FRAMES, |_| {});
    let read = qymcad_math::work::done_here().since(before).of(qymcad_math::work::WorkKind::LibraryRead);
    driver.quit();
    assert_eq!(read, 0, "the libraries of the shelf are read again by frames that change nothing");
}

#[test]
fn a_copy_the_disk_refuses_leaves_the_card_on_the_cutter_it_was_to_be_made_of_and_take_takes_that_one() {
    let mut driver = block_in_hand("machining-library-copy-refused", code!("contour"));
    open(&mut driver, key!("cam-lib-cutters"));
    let cutter = "Flat end mill 8 mm, 2 flutes";
    driver.press_words(cutter).expect("the cutter in the table");
    driver.settle().expect("the program comes to rest");
    // a file where the folder of the person's libraries stands: no library can be written there
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::ToolLibrary));
    std::fs::create_dir_all(folder.parent().expect("the folder of the resources")).expect("its parent made");
    std::fs::write(&folder, b"in the way").expect("the folder taken by a file");
    pressed(&mut driver, key!("cam-kit-copy"));
    pressed(&mut driver, key!("cam-lib-take"));
    let chosen = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("tool"))).cloned()).flatten();
    let wanted = crate::machining_tools::tool_named(&driver, cutter).choice;
    driver.quit();
    assert_eq!(chosen, Some(wanted), "the card left the cutter whose copy the disk refused");
}

// a folder made read-only refuses a new file on Unix; Windows keeps the flag for files alone
#[cfg(unix)]
#[test]
fn a_copy_the_disk_refused_and_written_later_by_write_does_not_turn_the_card_from_the_cutter_picked_since() {
    let mut driver = block_in_hand("machining-library-copy-late", code!("contour"));
    open(&mut driver, key!("cam-lib-cutters"));
    driver.press_words("Flat end mill 8 mm, 2 flutes").expect("the cutter in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    typed(&mut driver, key!("cam-lib-field-diameter"), "7.5");
    // the folder of the person's libraries made read-only: the copy into their library is refused, the library stays
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::ToolLibrary));
    let writable = std::fs::metadata(&folder).expect("the folder").permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&folder, read_only).expect("the folder made read-only");
    let said = driver.harness().told_count();
    driver.press_words("Flat end mill 6 mm, 3 flutes").expect("another cutter in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    let cutter = "Flat end mill 4 mm, 2 flutes";
    driver.press_words(cutter).expect("a third cutter picked");
    driver.settle().expect("the program comes to rest");
    let refused = driver.harness().words_since_in(said, qymcad_phrase::Tone::Error);
    assert!(!refused.is_empty(), "GUARD: the copy was not refused");
    std::fs::set_permissions(&folder, writable).expect("the folder made writable again");
    pressed(&mut driver, key!("cam-kit-save"));
    pressed(&mut driver, key!("cam-lib-take"));
    let chosen = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("tool"))).cloned()).flatten();
    let wanted = crate::machining_tools::tool_named(&driver, cutter).choice;
    driver.quit();
    assert_eq!(chosen, Some(wanted), "the copy written later turned the card from the cutter picked since");
}

/// `text` put in the folder of the libraries of cutters of the program `driver` runs as "my-cutters.ron".
pub(crate) fn my_cutters_put(driver: &Driver, text: &str) {
    let file = crate::ResourceFile { kind: ResourceKind::ToolLibrary, name: "my-cutters.ron", text };
    crate::put_resource(driver.home(), &file);
}

/// Whether the window of the libraries is open and shows `words`.
pub(crate) fn window_shows(driver: &Driver, words: &str) -> bool {
    assert!(driver.harness().dialog_open("machining-kits"), "GUARD: the window of the libraries closed");
    !driver.widgets(words).is_empty()
}

#[test]
fn a_library_put_in_edited_and_taken_out_of_the_folder_by_hand_shows_in_the_open_window_with_no_restart() {
    let mut driver = crate::start("machining-library-by-hand");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    open(&mut driver, key!("cam-lib-cutters"));
    assert!(!window_shows(&driver, "Big six"), "GUARD: the cutter of the file is shown before the file is put in");
    my_cutters_put(&driver, MY_CUTTERS);
    let put_in = crate::seen_after_a_look(&mut driver, |driver| window_shows(driver, "Big six"));
    my_cutters_put(&driver, &MY_CUTTERS.replace("Big six", "Big seven"));
    let edited = crate::seen_after_a_look(&mut driver, |driver| window_shows(driver, "Big seven"));
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::ToolLibrary));
    std::fs::remove_file(folder.join("my-cutters.ron")).expect("the library taken out");
    let taken_out = crate::seen_after_a_look(&mut driver, |driver| !window_shows(driver, "Big seven"));
    driver.quit();
    assert!(put_in, "a library put in the folder by hand is not shown");
    assert!(edited, "a library edited by hand is not shown as it is");
    assert!(taken_out, "a library taken out by hand is still shown");
}

#[test]
fn a_library_changed_in_the_window_and_taken_out_of_the_folder_by_hand_is_not_written_back_by_write() {
    let mut driver = crate::start("machining-library-gone-by-hand");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    my_cutters_put(&driver, MY_CUTTERS);
    open(&mut driver, key!("cam-lib-cutters"));
    let put_in = crate::seen_after_a_look(&mut driver, |driver| window_shows(driver, "Big six"));
    assert!(put_in, "GUARD: the library put in is not shown");
    driver.press_words("Big six").expect("the cutter of mine in the table");
    driver.settle().expect("the program comes to rest");
    typed(&mut driver, key!("cam-lib-field-diameter"), "6.5");
    let folder = Home::under(driver.home().path().to_path_buf()).folder(Folder::Resource(ResourceKind::ToolLibrary));
    std::fs::remove_file(folder.join("my-cutters.ron")).expect("the library taken out");
    let taken_out = crate::seen_after_a_look(&mut driver, |driver| !window_shows(driver, "Big six"));
    pressed(&mut driver, key!("cam-kit-save"));
    let files = crate::resource_files(&driver, ResourceKind::ToolLibrary);
    driver.quit();
    assert!(taken_out, "GUARD: the library taken out is still shown");
    assert_eq!(files, Vec::<String>::new(), "Write brought back a library taken out of the folder by hand");
}

/// A library brought in and written out by the buttons of a tab: the tab, the kind of its files, the library.
struct Carried {
    tab: Key,
    kind: ResourceKind,
    id: &'static str,
    name: &'static str,
    text: fn(&Carried) -> String,
}

/// The text of the library `id` named `name` holding `records`.
pub(crate) fn library_text<R: qymcad_tooling::Shelvable>(
    id: qymcad_home::ResourceId,
    name: &str,
    records: Vec<qymcad_tooling::LibraryEntry<R>>,
) -> String {
    let mut library = qymcad_tooling::Library::<R>::new(id, qymcad_toolpath::RecordName::Typed(name.to_owned()));
    for entry in records {
        library = library.with(entry).expect("the record taken");
    }
    library.written().expect("the library written")
}

/// The text of an empty library of `R`, the id and the name of `carried`.
fn empty_library<R: qymcad_tooling::Shelvable>(carried: &Carried) -> String {
    let id = qymcad_home::ResourceId::new(carried.id).expect("the id is a code");
    library_text::<R>(id, carried.name, Vec::new())
}

/// Every tab of records, each with a library of the person's to carry.
const CARRIED: [Carried; 3] = [
    Carried {
        tab: key!("cam-lib-cutters"),
        kind: ResourceKind::ToolLibrary,
        id: "my-cutters",
        name: "My cutters",
        text: |_| MY_CUTTERS.to_owned(),
    },
    Carried {
        tab: key!("cam-lib-holders"),
        kind: ResourceKind::HolderLibrary,
        id: "my-holders",
        name: "My holders",
        text: empty_library::<qymcad_toolpath::Holder>,
    },
    Carried {
        tab: key!("cam-lib-materials"),
        kind: ResourceKind::MaterialLibrary,
        id: "my-materials",
        name: "My materials",
        text: empty_library::<qymcad_toolpath::MaterialRecord>,
    },
];

#[test]
fn a_library_file_imported_on_every_tab_is_listed_exported_as_its_file_and_imported_again_refused_in_words() {
    let mut driver = crate::start("machining-library-carried");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let outside = driver.home().path().join("brought");
    let out = driver.home().path().join("taken-out");
    std::fs::create_dir_all(&outside).expect("the folder brought from");
    for carried in &CARRIED {
        let file = outside.join(format!("{}.ron", carried.id));
        std::fs::write(&file, (carried.text)(carried)).expect("the file to bring in");
        open(&mut driver, carried.tab);
        assert!(!window_shows(&driver, carried.name), "GUARD: {} is shown before it is brought in", carried.name);
        pressed(&mut driver, key!("cam-lib-import"));
        driver.answer_file(&file).expect("the chooser of the file answered");
        assert!(window_shows(&driver, carried.name), "{} brought in is not listed", carried.name);
        driver.press_words(carried.name).expect("the library brought in picked");
        driver.settle().expect("the program comes to rest");
        pressed(&mut driver, key!("cam-lib-export"));
        driver.answer_file(&out).expect("the chooser of the folder answered");
        let exported = std::fs::read(out.join(format!("{}.ron", carried.id))).expect("the file written out");
        assert_eq!(ResourceBytes::File(exported), own_bytes(&driver, carried.kind), "{}: not its file", carried.name);
        let said = driver.harness().told_count();
        pressed(&mut driver, key!("cam-lib-import"));
        driver.answer_file(&file).expect("the chooser of the file answered again");
        let refused = driver.harness().words_since_in(said, qymcad_phrase::Tone::Refusal);
        assert!(!refused.is_empty(), "{}: a library of an id held is brought in again with no word", carried.name);
        assert_eq!(crate::resource_files(&driver, carried.kind).len(), 1, "{}: brought in twice", carried.name);
    }
    driver.quit();
}

/// The face mill of the built-in library, as its name says it.
const FACE_MILL: &str = "Face mill 50 mm, 4 flutes";

/// How deep the inserts of that face mill cut, mm: the step down of a facing with it.
const FACE_MILL_INSERTS: f64 = 4.0;

#[test]
fn a_face_mill_is_offered_for_facing_not_for_a_contour_and_its_card_turns_its_inserts_square() {
    let mut driver = block_in_hand("machining-library-face-mill", code!("face"));
    let group = ModeKey::of(code!("tool"));
    let face_mill = driver.mode_named(&group, FACE_MILL);
    let facing = face_mill.is_some();
    driver.set_mode(&face_mill.expect("the face mill offered for facing")).expect("the face mill chosen");
    applied(&mut driver);
    let section = cam_section(&driver);
    let faced = section.operations().count() == 1
        && section.tools().any(|held| matches!(held.tool.record.shape, qymcad_toolpath::CutterShape::FaceMill(_)));
    let steps = section
        .operations()
        .find_map(|entry| if let OperationKind::Face(face) = &entry.op.kind { Some(face.step_down.mm) } else { None });
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("contour"), ends: RunEnds::InHand })
        .expect("Cut contour on the top");
    let contour = driver.mode_named(&group, FACE_MILL).is_some();
    driver.escape().expect("Esc");
    driver.settle().expect("the program comes to rest");
    open(&mut driver, key!("cam-lib-cutters"));
    let field = driver.widget(&driver.say(key!("cam-lib-search"))).and_then(|node| node.bounds);
    crate::machining_import::search_at(&mut driver, field, "Face");
    driver.press_words(FACE_MILL).expect("the face mill in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    let lead_field = !driver.widgets(&driver.say(key!("cam-lib-field-lead"))).is_empty();
    typed(&mut driver, key!("cam-lib-field-lead"), "90");
    pressed(&mut driver, key!("cam-kit-save"));
    let ResourceBytes::File(written) = own_bytes(&driver, ResourceKind::ToolLibrary) else { panic!("a file") };
    driver.quit();
    assert!(facing, "the face mill is not offered for facing");
    assert!(faced, "the facing with the face mill is not made, or cuts with another tool");
    assert_eq!(steps, Some(FACE_MILL_INSERTS), "a facing with the face mill steps down past its inserts");
    assert!(!contour, "a face mill of 45 deg is offered for a contour, which it cannot cut");
    assert!(lead_field, "the card of a face mill has no field of its lead");
    let own = ToolLibrary::read(ResourceBytes::File(written)).expect("the file reads");
    let square = own.records().iter().any(|entry| {
        let right = std::f64::consts::FRAC_PI_2;
        let same =
            |lead: qymcad_math::Angle| (lead.to_radians() - right).abs() < qymcad_math::tol::PARALLEL.to_radians();
        matches!(entry.record.shape, qymcad_toolpath::CutterShape::FaceMill(size) if same(size.lead))
    });
    assert!(square, "the lead typed is not in the file");
}

#[test]
fn a_preset_given_to_a_cutter_on_its_card_is_written_and_gives_the_rates_of_a_cut_with_it_on_a_setup_of_no_material() {
    let mut driver = block_in_hand("machining-library-preset", code!("contour"));
    open(&mut driver, key!("cam-lib-cutters"));
    driver.press_words("Flat end mill 8 mm, 2 flutes").expect("the cutter in the table");
    driver.settle().expect("the program comes to rest");
    pressed(&mut driver, key!("cam-kit-copy"));
    pressed_in_sight(&mut driver, key!("cam-lib-preset-add"));
    typed(&mut driver, key!("cam-lib-field-speed"), "12000");
    pressed(&mut driver, key!("cam-kit-save"));
    let own = ToolLibrary::read(own_bytes(&driver, ResourceKind::ToolLibrary)).expect("the library reads");
    let presets = own.records()[0].record.presets.clone();
    pressed(&mut driver, key!("cam-lib-take"));
    crate::windows::close_libraries(&mut driver);
    applied(&mut driver);
    let section = cam_section(&driver);
    driver.quit();
    let turns = |preset: &qymcad_toolpath::CutterPreset| match preset.spindle {
        qymcad_toolpath::SpindleIntent::Fixed { rpm } => Some(rpm),
        qymcad_toolpath::SpindleIntent::Surface { .. } | qymcad_toolpath::SpindleIntent::ShareOfMax { .. } => None,
    };
    assert_eq!(presets.len(), 1, "the preset added is not in the file: {presets:?}");
    assert_eq!(presets[0].for_stock, qymcad_toolpath::PresetFor::Any, "a first preset is not for any stock");
    assert_eq!(turns(&presets[0]), Some(12_000.0), "the speed typed is not in the file: {presets:?}");
    let [_, _, spindle] = rates(&section, 0);
    assert!((spindle - 12_000.0).abs() < 1e-9, "the cut does not turn at the cutter's own speed: {spindle}");
}
