//! THE WINDOW THE PARTS ARE BROUGHT IN FROM, as a person uses it: with nothing selected the command opens it; parts
//! ticked under a search come in as one step and are marked; a double click brings one in, a row let go over the view
//! brings it in and over the window does nothing; a part changed in the CAD is marked and brought in again from it;
//! Esc takes the search away first and then the window, the selection left as it was; every body has its picture,
//! hidden in the CAD or not.

use std::collections::BTreeSet;

use qymcad_doc::{AnyId, BodyRef, ComponentRec, Id};
use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_phrase::key;
use qymcad_settings::Switched;
use qymcad_tool::Aim;

use crate::machining::{bring_in, brought_in, machining_on, press_machining, shown_name};

/// The program with `fixture` built and nothing selected, the Machining worked in and the window open.
fn window_over(name: &str, fixture: Fixture) -> Driver {
    let mut driver = crate::start(name);
    fixture.build(&mut driver).expect("the fixture");
    machining_on(&mut driver);
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver);
    bring_in(&mut driver);
    assert!(stands(&driver), "the command with nothing selected opens the window");
    assert!(brought_in(&driver).is_empty(), "and brings nothing in");
    driver
}

/// Whether the window stands.
pub(crate) fn stands(driver: &Driver) -> bool {
    driver.harness().dialog_open("machining-import")
}

/// The components of the document but its root, in the order made.
fn parts(driver: &Driver) -> Vec<Id<ComponentRec>> {
    let ids = driver.harness().read(|read| {
        let root = read.doc().root();
        read.doc().components().store().ids().filter(|id| *id != root).collect()
    });
    ids.expect("the program runs")
}

/// Where the window stands.
fn window(driver: &Driver) -> egui::Rect {
    driver.window(&driver.say(key!("cam-import-title"))).expect("the window stands")
}

/// Where the window shows `words`, the first place from the left; `None` where it does not.
pub(crate) fn place(driver: &Driver, words: &str) -> Option<egui::Rect> {
    let window = window(driver);
    let shown = driver.widgets(words).into_iter().filter_map(|node| node.bounds);
    shown.filter(|rect| window.contains(rect.center())).min_by(|a, b| a.left().total_cmp(&b.left()))
}

/// Whether the window says the words of `key`.
pub(crate) fn says(driver: &Driver, key: qymcad_phrase::Key) -> bool {
    place(driver, &driver.say(key)).is_some()
}

/// The box of the tick on the row of `name`; `None` for a row with none.
pub(crate) fn tick(driver: &Driver, name: &str) -> Option<qymcad::harness::SeenNode> {
    let row = place(driver, name).expect("the row stands in the window");
    let window = window(driver);
    driver.tick_left_of(row).filter(|node| node.bounds.is_some_and(|rect| window.contains(rect.center())))
}

/// The tick on the row of `name` pressed.
pub(crate) fn press_tick(driver: &mut Driver, name: &str) {
    let at = tick(driver, name).and_then(|node| node.bounds).expect("the row has its tick").center();
    driver.click(at).expect("the tick pressed");
}

/// A place over the view the window leaves in sight.
fn beside_the_window(driver: &mut Driver) -> egui::Pos2 {
    let clear = driver.view().expect("the view").clear;
    let corners = [
        [clear.min.x + 30.0, clear.min.y + 30.0],
        [clear.max.x - 30.0, clear.min.y + 30.0],
        [clear.min.x + 30.0, clear.max.y - 30.0],
        [clear.max.x - 30.0, clear.max.y - 30.0],
    ];
    let window = window(driver).expand(10.0);
    corners
        .into_iter()
        .map(|[x, y]| egui::pos2(qymcad_math::single(x), qymcad_math::single(y)))
        .find(|at| !window.contains(*at))
        .expect("GUARD: the window leaves some of the view in sight")
}

/// The bodies brought in, each once.
fn bodies_brought(driver: &Driver) -> BTreeSet<BodyRef> {
    crate::machining::cam_section(driver)
        .parts()
        .filter_map(|entry| match entry.part.source.shape {
            qymcad_cam::ShapeSource::Body(body) => Some(body),
            qymcad_cam::ShapeSource::Sheet(_) => None,
        })
        .collect()
}

/// `text` typed into the field of the search of the window.
fn search(driver: &mut Driver, text: &str) {
    let hint = driver.say(key!("cam-import-search"));
    let field = place(driver, &hint);
    search_at(driver, field, text);
}

/// `text` typed into the search shown at `field`.
pub(crate) fn search_at(driver: &mut Driver, field: Option<egui::Rect>, text: &str) {
    driver.click(field.expect("the field of the search").center()).expect("the field clicked");
    driver.type_text(text).expect("the text typed");
    driver.settle().expect("the program comes to rest");
}

#[test]
fn parts_ticked_under_a_search_come_in_as_one_step_and_are_marked_until_undone() {
    let mut driver = window_over("machining-import-ticked", Fixture::ThreeBlocksInAssembly);
    let parts = parts(&driver);
    let names: Vec<String> = parts.iter().map(|part| shown_name(&driver, *part)).collect();
    assert_eq!(names.len(), 3, "GUARD: three parts");
    press_tick(&mut driver, &names[0]);
    // the end of the third name in other capitals leaves that part alone
    let skip = names[2].chars().count().saturating_sub(3);
    let share: String = names[2].chars().skip(skip).collect::<String>().to_uppercase();
    search(&mut driver, &share);
    assert!(place(&driver, &names[0]).is_none(), "a part the search does not find is shown");
    press_tick(&mut driver, &names[2]);
    assert!(brought_in(&driver).is_empty(), "a tick brings nothing in by itself");
    let take = driver.say(key!("cam-import-take"));
    driver.click(place(&driver, &take).expect("the button").center()).expect("the button pressed");
    assert_eq!(brought_in(&driver), vec![parts[0], parts[2]], "the parts ticked, one of them out of sight, came in");
    assert!(stands(&driver), "the window stays for the next parts");
    assert!(tick(&driver, &names[2]).is_none(), "a part brought in may be ticked again");
    assert!(says(&driver, key!("cam-import-here")), "and is not marked");
    driver.escape().expect("the search let go");
    driver.escape().expect("the window closed");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(brought_in(&driver).is_empty(), "one undo takes out all that came in at once");
    bring_in(&mut driver);
    let box_now = tick(&driver, &names[2]).expect("undone, the part may be ticked again");
    assert_eq!(box_now.ticked, Some(Switched::Off), "its tick went with it");
    driver.quit();
}

#[test]
fn the_tick_of_an_assembly_ticks_every_part_under_it_and_a_second_press_none() {
    let mut driver = window_over("machining-import-assembly", Fixture::ThreeBlocksInAssembly);
    let root = driver.harness().read(|read| read.doc().root()).expect("the program runs");
    let root = driver.row_words(AnyId::Component(root)).expect("the name of the assembly");
    let names: Vec<String> = parts(&driver).iter().map(|part| shown_name(&driver, *part)).collect();
    for state in [Switched::On, Switched::Off] {
        press_tick(&mut driver, &root);
        for name in &names {
            let seen = tick(&driver, name).expect("the part has its tick").ticked;
            assert_eq!(seen, Some(state), "{name} under the assembly ticked");
        }
    }
    driver.quit();
}

#[test]
fn a_double_click_brings_one_part_in_and_a_row_let_go_over_the_view_another() {
    let mut driver = window_over("machining-import-gestures", Fixture::ThreeBlocksInAssembly);
    let parts = parts(&driver);
    let names: Vec<String> = parts.iter().map(|part| shown_name(&driver, *part)).collect();
    driver.double_click(place(&driver, &names[1]).expect("the row").center()).expect("the row double-clicked");
    assert_eq!(brought_in(&driver), vec![parts[1]], "the part of the row double-clicked came in, and only it");
    assert!(stands(&driver), "the window stays");
    let row = place(&driver, &names[2]).expect("the row").center();
    let window = window(&driver);
    let carried = |to| DragPath { from: row, to, button: Button::Primary, steps: None };
    driver.drag(&carried(window.right_bottom() - egui::vec2(20.0, 40.0))).expect("the row let go over the window");
    assert_eq!(brought_in(&driver).len(), 1, "let go over the window nothing comes in");
    let over_view = beside_the_window(&mut driver);
    driver.drag_given_up(&carried(over_view)).expect("Esc while the row is carried");
    assert!(stands(&driver), "Esc while a row is carried closed the window");
    assert_eq!(brought_in(&driver).len(), 1, "the row given up came in");
    driver.drag(&carried(over_view)).expect("the row let go over the view");
    assert_eq!(brought_in(&driver), vec![parts[1], parts[2]], "let go over the view the part came in");
    driver.quit();
}

#[test]
fn esc_takes_the_search_away_first_then_the_window_and_leaves_the_selection() {
    let mut driver = crate::start("machining-import-esc");
    Fixture::Block.build(&mut driver).expect("the block");
    machining_on(&mut driver);
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the block is selected");
    press_machining(&mut driver);
    bring_in(&mut driver);
    assert_eq!(brought_in(&driver).len(), 1, "GUARD: the block selected came in at once");
    assert!(!stands(&driver), "what is selected comes in with no window");
    bring_in(&mut driver);
    assert!(stands(&driver), "with nothing new selected the window opens");
    let selected = crate::selected(&driver);
    assert!(!selected.is_empty(), "GUARD: something is selected");
    search(&mut driver, "bolt");
    assert!(says(&driver, key!("settings-search-empty")), "nothing found is not said");
    driver.escape().expect("Esc in the field");
    assert!(stands(&driver), "Esc in the field closed the window");
    assert!(!says(&driver, key!("settings-search-empty")), "Esc in the field did not take the search away");
    driver.escape().expect("Esc over the window");
    assert!(!stands(&driver), "Esc does not close the window");
    assert_eq!(crate::selected(&driver), selected, "the press that closed the window let the selection go");
    driver.quit();
}

/// A MENU OPEN OVER THE WINDOW takes the Esc: the window stands until the next one.
#[test]
fn esc_over_an_open_menu_closes_the_menu_and_leaves_the_window() {
    let mut driver = window_over("import-esc-menu", Fixture::BlockInAssembly);
    let save_as = |driver: &Driver| !driver.widgets(&driver.say(key!("file-save-as"))).is_empty();
    let file = driver.say(key!("menu-file"));
    driver.press_words(&file).expect("the menu of the files");
    assert!(save_as(&driver) && stands(&driver), "the menu does not stand over the window");
    driver.escape().expect("Esc over the menu");
    assert!(!save_as(&driver), "Esc left the menu open");
    assert!(stands(&driver), "Esc over an open menu closed the window behind it");
    driver.escape().expect("Esc over the window");
    assert!(!stands(&driver), "the next Esc does not close the window");
    driver.quit();
}

#[test]
fn a_part_changed_in_the_cad_is_marked_in_the_window_and_brought_in_again_from_it() {
    let mut driver = window_over("machining-import-changed", Fixture::BlockWithHole);
    let part = parts(&driver)[0];
    let name = shown_name(&driver, part);
    driver.double_click(place(&driver, &name).expect("the row").center()).expect("the block brought in");
    assert!(!says(&driver, key!("cam-import-changed")), "GUARD: a part as it came in is not marked");
    driver.escape().expect("the window closed");
    let recipe = |driver: &Driver| {
        crate::machining::cam_section(driver).parts().next().map(|entry| entry.part.print).expect("a part")
    };
    let before = recipe(&driver);
    press_machining(&mut driver);
    crate::machining::delete_the_hole(&mut driver);
    press_machining(&mut driver);
    driver.clear_selection().expect("nothing selected");
    bring_in(&mut driver);
    assert!(says(&driver, key!("cam-import-changed")), "the part changed in the CAD is not marked");
    driver.click(place(&driver, &name).expect("the row").center()).expect("the row picked");
    driver.press(key!("cam-import-again")).expect("brought in again");
    assert!(!says(&driver, key!("cam-import-changed")), "brought in again, it is still marked");
    assert_eq!(brought_in(&driver), vec![part], "it came in a second time");
    assert_ne!(recipe(&driver), before, "the copy is still of the body with the hole");
    driver.quit();
}

/// A PART OF TWO BODIES IS BROUGHT IN BODY BY BODY, and each is watched by itself: neither is said changed by being
/// compared with the other.
#[test]
fn the_bodies_of_one_part_stand_on_rows_of_their_own_and_neither_is_taken_for_the_other() {
    let mut driver = window_over("machining-import-bodies", Fixture::OverlappingPiecesUpperPicked);
    let part = parts(&driver)[0];
    let name = shown_name(&driver, part);
    press_tick(&mut driver, &name);
    driver.press(key!("cam-import-take")).expect("the button pressed");
    let bodies = bodies_brought(&driver);
    assert_eq!(bodies.len(), 2, "the tick of the part brought in both of its bodies");
    assert!(says(&driver, key!("cam-import-here")), "they are marked as brought in");
    assert!(!says(&driver, key!("cam-import-changed")), "a body is taken for its neighbour");
    driver.escape().expect("the window closed");
    press_machining(&mut driver);
    // the boss is joined to the lower body alone
    let boss = driver.last_node(Some(qymcad_doc::FeatureCode::Prism)).expect("the boss");
    driver.click(crate::row_rect(&driver, boss).center()).expect("the row of the boss");
    driver.key(egui::Key::Delete).expect("delete");
    driver.press(key!("confirm-yes")).expect("the delete confirmed");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver);
    driver.clear_selection().expect("nothing selected");
    bring_in(&mut driver);
    let changed = driver.say(key!("cam-import-changed"));
    let marked: Vec<_> = driver.widgets(&changed).into_iter().filter_map(|node| node.bounds).collect();
    assert_eq!(marked.len(), 1, "one body changed, and only it is marked");
    driver.click(marked[0].center()).expect("the row of the body changed");
    driver.press(key!("cam-import-again")).expect("brought in again");
    assert!(!says(&driver, key!("cam-import-changed")), "brought in again, it is still marked");
    let now = bodies_brought(&driver);
    assert_eq!(now.len(), 2, "the body brought in again became its neighbour");
    assert_eq!(now.intersection(&bodies).count(), 1, "the body left alone is another now");
    driver.quit();
}

/// A PART COPIED BY A PATTERN OF COMPONENTS: a copy comes in as that copy, and is marked there and nowhere else, though
/// the bodies of every copy are made by the one node of the pattern.
#[test]
fn a_copy_made_by_a_pattern_of_components_comes_in_as_that_copy() {
    let mut driver = crate::start("machining-import-copies");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block in an assembly");
    let pattern = crate::asm_copies::linear(&driver);
    driver.use_tool(&pattern).expect("three of the part");
    machining_on(&mut driver);
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver);
    bring_in(&mut driver);
    let ids = parts(&driver);
    let names: Vec<String> = ids.iter().map(|part| shown_name(&driver, *part)).collect();
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), 3, "GUARD: three parts told apart by name: {names:?}");
    press_tick(&mut driver, &names[2]);
    driver.press(key!("cam-import-take")).expect("the button pressed");
    assert_eq!(brought_in(&driver), vec![ids[2]], "the last copy came in as itself");
    assert!(tick(&driver, &names[2]).is_none(), "the copy brought in may be ticked again");
    for other in &names[..2] {
        assert!(tick(&driver, other).is_some(), "{other} is taken for the copy brought in");
    }
    driver.quit();
}

/// THE WINDOW OVER ANOTHER DOCUMENT STARTS ANEW: the same file opened again holds the same parts by the same numbers,
/// and neither a tick nor a search of the document before stands over it.
#[test]
fn the_ticks_and_the_search_of_one_document_are_gone_in_the_next() {
    let mut driver = crate::start("machining-import-next");
    Fixture::ThreeBlocksInAssembly.build(&mut driver).expect("three blocks");
    let file = driver.home().file("three.qcad");
    driver.save_as(&file).expect("the assembly saved");
    machining_on(&mut driver);
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver);
    bring_in(&mut driver);
    let names: Vec<String> = parts(&driver).iter().map(|part| shown_name(&driver, *part)).collect();
    press_tick(&mut driver, &names[0]);
    search(&mut driver, &names[0]);
    driver.open(&file).expect("the same file opened again");
    if !stands(&driver) {
        bring_in(&mut driver);
    }
    for name in &names {
        let seen = tick(&driver, name).expect("every part stands, and has its tick").ticked;
        assert_eq!(seen, Some(Switched::Off), "{name} stands ticked in a document it was not ticked in");
    }
    driver.quit();
}

#[test]
fn an_open_sheet_is_said_and_only_the_solid_beside_it_comes_in() {
    let mut driver = window_over("machining-import-sheet", Fixture::BlockAndTwoSheets);
    let name = shown_name(&driver, parts(&driver)[0]);
    let sheet = driver.say(key!("cam-import-sheet"));
    let sheets: Vec<_> = driver.widgets(&sheet).into_iter().filter_map(|node| node.bounds).collect();
    assert_eq!(sheets.len(), 2, "each sheet is said to be one");
    for row in sheets {
        let ticked = driver.tick_left_of(row).and_then(|node| node.bounds);
        assert!(ticked.is_none_or(|rect| !window(&driver).contains(rect.center())), "a sheet may be ticked");
    }
    press_tick(&mut driver, &name);
    driver.press(key!("cam-import-take")).expect("the button pressed");
    assert_eq!(bodies_brought(&driver).len(), 1, "the solid alone came in");
    driver.quit();
}

#[test]
fn a_mesh_is_ticked_and_brought_in_as_any_part() {
    let mut driver = window_over("machining-import-mesh", Fixture::MeshOfBlock);
    // the mesh came into a component of its own, beside the empty part the fixture made
    let brought = *parts(&driver).last().expect("the mesh stands in its component");
    let name = shown_name(&driver, brought);
    press_tick(&mut driver, &name);
    driver.press(key!("cam-import-take")).expect("the button pressed");
    assert_eq!(bodies_brought(&driver).len(), 1, "the mesh did not come in");
    driver.quit();
}

/// Whether a picture stands on the row of `name`: a shape painted with a texture of its own left of the name, as high
/// as the row.
fn pictured(driver: &Driver, name: &str) -> bool {
    let row = place(driver, name).expect("the row stands in the window");
    let shapes = &driver.harness().seen().shapes;
    let textured = shapes.iter().filter(|clipped| clipped.shape.texture_id() != egui::TextureId::default());
    textured.map(|clipped| clipped.shape.visual_bounding_rect()).any(|rect| {
        rect.right() <= row.left() + 1.0
            && rect.y_range().contains(row.center().y)
            && (30.0..45.0).contains(&rect.height())
    })
}

#[test]
fn a_part_hidden_in_the_cad_has_its_picture_as_one_shown() {
    let mut driver = crate::start("machining-import-picture");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let hidden = parts(&driver)[1];
    let before = driver.view().expect("the view").scene.items().len();
    crate::tree::press_row_tick(&mut driver, AnyId::Component(hidden));
    assert!(driver.view().expect("the view").scene.items().len() < before, "GUARD: the part is hidden in the CAD");
    machining_on(&mut driver);
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver);
    bring_in(&mut driver);
    for part in parts(&driver) {
        let name = shown_name(&driver, part);
        assert!(pictured(&driver, &name), "{name} has no picture");
    }
    driver.quit();
}

/// A PART BROUGHT IN OVER A PART UNTICKED LIES WHERE IT STANDS IN THE CAD, from the click: a block brought in and a
/// drum standing round it in the CAD; the drum brought in beside the block and that undone, the block unticked in the
/// plan, the drum double-clicked in the window - its copy stands where it stands in the CAD, round the block left
/// out. Reported behaviour: with the parts before it hidden the new part was still laid aside of them.
#[test]
fn a_part_brought_in_over_a_part_unticked_lies_where_it_stands_in_the_cad() {
    let mut driver = crate::start("machining-import-over-unticked");
    Fixture::BlockAndDrumInMachining.build(&mut driver).expect("the block and the drum brought in");
    let beside = the_copies(&mut driver);
    driver.undo().expect("the drum taken out again");
    driver.settle().expect("the program comes to rest");
    let block = crate::machining::part_rows(&driver)[0].clone();
    driver.press_row_tick(&block).expect("the block unticked in the plan");
    driver.clear_selection().expect("nothing selected");
    bring_in(&mut driver);
    assert!(stands(&driver), "GUARD: the window opens");
    let drum = shown_name(&driver, parts(&driver)[1]);
    driver.double_click(place(&driver, &drum).expect("the row of the drum").center()).expect("the drum brought in");
    let copy = crate::machining::the_copy(&mut driver);
    driver.quit();
    let kit = qymcad_tool::kit::DRUM;
    let near = |a: f64, b: f64| (a - b).abs() <= qymcad_math::tol::WELD.mm;
    assert_eq!(beside, 2, "GUARD: the block and the drum laid apart at first");
    let at = copy.centre();
    assert!(
        near(at.x, kit.centre.x) && near(at.y, kit.centre.y) && near(copy.min.z, 0.0),
        "the drum brought in over the block unticked lies at {copy:?}, not round {:?} where it stands in the CAD",
        kit.centre
    );
}

/// How many copies the view lays over its table.
fn the_copies(driver: &mut Driver) -> usize {
    let seen = crate::machining::laid(driver);
    crate::machining::spread(&seen).copies.len()
}

/// A PART TURNED IN THE CAD IS MARKED IN THE WINDOW AND BROUGHT IN AGAIN TURNED, from the click: the block of an
/// assembly brought in, back in the CAD clicked and turned 90 deg about Z on its gizmo, Enter; the window marks it
/// changed, and "Bring in again" lays its copy turned - 30 along X and 40 along Y where it lay 40 and 30. Reported
/// behaviour: brought in again after a turn in the CAD nothing changed, as its shape had not.
#[test]
fn a_part_turned_in_the_cad_is_marked_in_the_window_and_brought_in_again_turned() {
    let mut driver = window_over("machining-import-turned", Fixture::BlockInAssembly);
    let part = parts(&driver)[0];
    let name = shown_name(&driver, part);
    driver.double_click(place(&driver, &name).expect("the row").center()).expect("the block brought in");
    driver.escape().expect("the window closed");
    let before = crate::machining::the_copy(&mut driver);
    press_machining(&mut driver);
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the block clicked");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&qymcad_tool::FieldKey::of(qymcad_tool::code!("turn-z")), "90").expect("the turn typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    press_machining(&mut driver);
    driver.clear_selection().expect("nothing selected");
    bring_in(&mut driver);
    assert!(says(&driver, key!("cam-import-changed")), "the part turned in the CAD is not marked");
    driver.click(place(&driver, &name).expect("the row").center()).expect("the row picked");
    driver.press(key!("cam-import-again")).expect("brought in again");
    driver.escape().expect("the window closed");
    let after = crate::machining::the_copy(&mut driver);
    driver.quit();
    let near = |a: f64, b: f64| (a - b).abs() <= qymcad_math::tol::WELD.mm;
    let size = |span: qymcad_math::Span3| qymcad_math::Box3::Spanned(span).size();
    assert!(near(size(before).x, 40.0) && near(size(before).y, 30.0), "GUARD: the block lay 40 x 30: {before:?}");
    assert!(
        near(size(after).x, 30.0) && near(size(after).y, 40.0),
        "brought in again after its turn in the CAD the copy lies {after:?}, not turned"
    );
}
