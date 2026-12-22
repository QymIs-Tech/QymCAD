//! THE MACHINING BRINGS PARTS IN, through the window as a person does it: the Machining ticked on, pressed on the path
//! bar it takes the window - its plan says what to do while it holds no part - and pressed again gives it back; the
//! body of a part selected before "Bring part in" comes in at once as one step, which undo takes out and redo brings
//! back. The window the parts are chosen in with nothing selected is `machining_import.rs`.

use qymcad_phrase::key;
use qymcad_tool::{Aim, CommandId, WorkbenchId};

use qymcad_harness::{Against, Driver, Fixture};

/// The Machining switched on on the page of the add-ons, the settings closed again.
pub(crate) fn machining_on(driver: &mut Driver) {
    qymcad_harness::machining_on(driver).expect("the Machining is ticked on");
}

/// The Machining unticked on the page of the add-ons, the settings closed again.
fn machining_off(driver: &mut Driver) {
    driver.settings_page(key!("settings-sec-addons")).expect("the page of the add-ons");
    let name = driver.say(key!("wb-machining"));
    let tick = crate::settings_pages::page_button(driver, &name);
    driver.click(tick.center()).expect("the Machining is unticked");
    driver.settle().expect("the program comes to rest");
    driver.close_settings_if_open().expect("the settings close");
    driver.settle().expect("the program comes to rest");
}

/// The button of the Machining on the path bar pressed.
pub(crate) fn press_machining(driver: &mut Driver) {
    qymcad_harness::press_machining(driver).expect("the Machining on the path bar");
}

/// The parts the Machining's section holds, and the side files of their copies.
struct Held {
    parts: usize,
    copies: usize,
}

/// What the document's section of the Machining holds now.
fn held(driver: &Driver) -> Held {
    let code = qymcad_value::Code::new("machining").expect("a code");
    let copies = driver.harness().read(|read| read.doc().section(&code).map(|section| section.sides().count()));
    Held { parts: cam_section(driver).parts().count(), copies: copies.flatten().unwrap_or(0) }
}

/// The pixels of the picture of the view near the colour of a cut of a toolpath.
pub(crate) fn cut_pixels(driver: &mut Driver) -> usize {
    pixels_of(driver, &[qymcad_scheme::Role::ToolpathCut])
}

/// The pixels of the picture of the view near the colour of any of `roles`: the moves of a path drawn in them.
pub(crate) fn pixels_of(driver: &mut Driver, roles: &[qymcad_scheme::Role]) -> usize {
    let colours: Vec<_> = roles.iter().map(|role| crate::sketch::role_colour(driver, *role)).collect();
    let picture = driver.picture(qymcad_harness::CHECK_PICTURE).expect("a picture of the view");
    let near = |a: u8, b: u8| a.abs_diff(b) <= 24;
    picture
        .pixels()
        .iter()
        .filter(|p| colours.iter().any(|c| near(p.r, c.r()) && near(p.g, c.g()) && near(p.b, c.b())))
        .count()
}

/// THE SETUPS THE ROWS OF THE PLAN THAT `counts` TAKES STAND IN, by their places among the setups.
pub(crate) fn setups_of_rows(driver: &Driver, counts: impl Fn(&qymcad_cam::PlanRow) -> bool) -> Vec<usize> {
    let section = cam_section(driver);
    let rows = section.rows().filter(|entry| counts(entry.row));
    rows.filter_map(|entry| section.setups().position(|one| one.id == entry.row.setup())).collect()
}

/// THE DATA OF THE MACHINING the document holds now, as its section reads; empty while it holds none.
pub(crate) fn cam_section(driver: &Driver) -> qymcad_cam::CamSection {
    qymcad_harness::machining_section(driver).expect("the section reads")
}

/// "By the diameter typed" chosen in the group "Tool" of the bar of the operation in hand: its diameter field shown,
/// as a person reopening an operation on its tool asks a fresh one of another diameter.
pub(crate) fn choose_typed(driver: &mut Driver) {
    let typed = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(qymcad_tool::code!("tool")),
        choice: qymcad_tool::ChoiceKey::of(qymcad_tool::code!("typed")),
    };
    driver.set_mode(&typed).expect("\"By the diameter typed\" chosen on the bar");
}

/// What `pick` reads of every operation of the Machining's section it reads something of, in the order of the plan.
pub(crate) fn cam_operations<T>(driver: &Driver, pick: impl Fn(&qymcad_cam::OperationKind) -> Option<T>) -> Vec<T> {
    cam_section(driver).operations().filter_map(|entry| pick(&entry.op.kind)).collect()
}

/// THE PATH OF THE OPERATION `entry` OF `section` as it is drawn, its runs in the world.
pub(crate) fn path_in_world(
    section: &qymcad_cam::CamSection,
    entry: qymcad_cam::OperationEntry<'_>,
) -> Vec<qymcad_toolpath::DrawnRun> {
    use qymcad_cam::{Before, OperationInput, OperationParts, operation_path};
    let kind = &entry.op.kind;
    let setup = section.measured_to_cut(entry.op.setup, Before::Op(entry.id)).expect("the setup measured");
    let tool = section.tool(entry.op.tool).expect("its tool");
    let parts = OperationParts::of(section, kind);
    let path =
        operation_path(OperationInput { kind, tool, setup, parts: &parts, turn: entry.op.turn }).expect("its path");
    let mut runs = path.drawn(qymcad_math::tol::SAG_MIN);
    for at in runs.iter_mut().flat_map(|run| run.points.iter_mut()) {
        *at = path.frame.point(*at);
    }
    runs
}

/// The contours the section holds.
pub(crate) fn contours(driver: &Driver) -> Vec<qymcad_cam::ContourRecord> {
    use qymcad_cam::OperationKind::Contour;
    cam_operations(driver, |kind| if let Contour(one) = kind { Some(one.clone()) } else { None })
}

/// The pockets the section holds.
pub(crate) fn pockets(driver: &Driver) -> Vec<qymcad_cam::PocketRecord> {
    use qymcad_cam::OperationKind::Pocket;
    cam_operations(driver, |kind| if let Pocket(one) = kind { Some(one.clone()) } else { None })
}

/// The facings the section holds.
pub(crate) fn facings(driver: &Driver) -> Vec<qymcad_cam::FaceRecord> {
    use qymcad_cam::OperationKind::Face;
    cam_operations(driver, |kind| if let Face(one) = kind { Some(one.clone()) } else { None })
}

/// The slots the section holds.
pub(crate) fn slots(driver: &Driver) -> Vec<qymcad_cam::SlotRecord> {
    use qymcad_cam::OperationKind::Slot;
    cam_operations(driver, |kind| if let Slot(one) = kind { Some(one.clone()) } else { None })
}

/// THE WORDS ON SCREEN SAID LIKE `said`: a warning or a note told by its words before its first number, whatever its
/// numbers are.
pub(crate) fn shown_like(driver: &Driver, said: &str) -> Option<String> {
    let before: String = said.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let nodes = &driver.harness().seen().nodes;
    nodes.iter().filter_map(qymcad_harness::words_of).find(|seen| seen.contains(before.trim())).map(str::to_owned)
}

/// The copies laid over the table and the table, the lowest of what a view lays.
pub(crate) struct Spread<'a> {
    pub(crate) table: &'a LaidSeen,
    pub(crate) copies: Vec<&'a LaidSeen>,
}

/// What `seen` lays, the table told from the copies: the lowest of all, its top under the parts.
pub(crate) fn spread(seen: &Laid) -> Spread<'_> {
    let table = seen.laid.iter().min_by(|a, b| a.whole.max.z.total_cmp(&b.whole.max.z)).expect("the table is laid");
    let copies = seen.laid.iter().filter(|one| !std::ptr::eq(*one, table)).collect();
    Spread { table, copies }
}

/// The only one of `found`.
pub(crate) fn the_one<T: std::fmt::Debug>(mut found: Vec<T>) -> T {
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

/// Enter, and the program at rest.
pub(crate) fn enter(driver: &mut Driver) {
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
}

/// The first row named by `row` reopened by a double click.
pub(crate) fn reopened(driver: &mut Driver, row: qymcad_phrase::Key) {
    let words = qymcad_harness::plan_row_words(driver, row, 1);
    driver.double_click_words(&words).expect("the row double-clicked");
    driver.settle().expect("the program comes to rest");
}

/// The words `key` says of the one part brought in, named as the CAD names its part.
pub(crate) fn said_of_the_part(driver: &Driver, key: qymcad_phrase::Key) -> String {
    let code = qymcad_value::Code::new("machining").expect("a code");
    let words = driver.harness().read(|read| {
        let section = read.doc().section(&code)?;
        let cam = qymcad_cam::read_section(section.main()).ok()?;
        let component = cam.parts().next()?.part.source.component;
        Some(qymcad_doc::display_name(&read.doc(), qymcad_doc::AnyId::Component(component)))
    });
    let name = words.flatten().expect("the part brought in");
    driver.harness().say(&qymcad_phrase::Phrase::new(key).with("name", qymcad_phrase::Arg::from(name)))
}

/// The command "Bring part in" run as its button runs it.
pub(crate) fn bring_in(driver: &mut Driver) {
    let bench = WorkbenchId::new("machining").expect("an id");
    let command = CommandId { bench, command: qymcad_value::Code::new("bring-in").expect("a code") };
    driver.run_command(&command).expect("Bring part in");
    driver.settle().expect("the program comes to rest");
}

#[test]
fn the_machining_pressed_on_the_path_bar_takes_the_window_and_pressed_again_gives_it_back() {
    let mut driver = crate::start("machining-path-bar");
    machining_on(&mut driver);
    let empty = driver.say(key!("cam-plan-no-parts"));
    assert!(driver.widgets(&empty).is_empty(), "GUARD: the CAD is worked in, the plan is not shown");
    press_machining(&mut driver);
    assert_eq!(driver.harness().bench().map(|bench| bench.as_str().to_owned()), Some("machining".to_owned()));
    assert!(!driver.widgets(&empty).is_empty(), "the plan says what to do while it holds no part");
    press_machining(&mut driver);
    assert_ne!(driver.harness().bench().map(|bench| bench.as_str().to_owned()), Some("machining".to_owned()));
    assert!(driver.widgets(&empty).is_empty(), "the plan went with the Machining");
    driver.quit();
}

#[test]
fn a_body_selected_before_bringing_in_comes_in_at_once_as_one_step() {
    let mut driver = crate::start("machining-bring-selected");
    Fixture::Block.build(&mut driver).expect("the block");
    machining_on(&mut driver);
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the block is selected");
    driver.settle().expect("the program comes to rest");
    press_machining(&mut driver);
    bring_in(&mut driver);
    let brought = held(&driver);
    assert_eq!(brought.parts, 1, "the block came in with its copy");
    assert_eq!(brought.copies, 1, "one copy a part");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(held(&driver).parts, 0, "undo took the part out");
    driver.redo().expect("redo");
    driver.settle().expect("the program comes to rest");
    let again = held(&driver);
    assert_eq!(again.parts, 1, "redo brought it back with its copy");
    assert_eq!(again.copies, 1, "one copy a part");
    driver.quit();
}

/// The entry `entry` of the menu of the row of the one part of the plan pressed.
pub(crate) fn press_part_entry(driver: &mut Driver, entry: qymcad_phrase::Key) {
    let part = brought_in(driver).first().copied().expect("a part in the plan");
    let words = shown_name(driver, part);
    crate::of_the_row(driver, &words, entry);
}

/// The block selected and brought into the Machining, chosen on the path bar.
pub(crate) fn block_brought_in(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    machining_on(&mut driver);
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the block is selected");
    driver.settle().expect("the program comes to rest");
    press_machining(&mut driver);
    bring_in(&mut driver);
    assert_eq!(held(&driver).parts, 1, "GUARD: the block came in");
    driver
}

#[test]
fn a_row_of_the_plan_brings_an_unchanged_part_in_again_never_and_its_menu_takes_it_out() {
    let mut driver = block_brought_in("machining-row");
    let said = driver.harness().told_count();
    press_part_entry(&mut driver, key!("cam-reimport-hint"));
    driver.settle().expect("the program comes to rest");
    let unchanged = driver.say(key!("cam-part-unchanged"));
    assert!(driver.harness().words_since(said).contains(&unchanged), "the part as it came in is said unchanged");
    assert_eq!(held(&driver).copies, 1, "nothing was brought in again");
    press_part_entry(&mut driver, key!("props-delete"));
    driver.settle().expect("the program comes to rest");
    let gone = held(&driver);
    assert_eq!(gone.parts, 0, "the menu took the part out");
    assert_eq!(gone.copies, 0, "and its copy");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(held(&driver).parts, 1, "undo brought it back");
    driver.quit();
}

#[test]
fn the_tree_of_the_cad_gives_its_place_to_the_machining_and_comes_back_with_the_cad() {
    let mut driver = crate::start("machining-tree");
    Fixture::Block.build(&mut driver).expect("the block");
    machining_on(&mut driver);
    let tree = driver.say(key!("tree-title"));
    // the card of the part worked in shows its name field's caption
    let card = driver.say(key!("pp-name"));
    assert!(!driver.widgets(&tree).is_empty(), "GUARD: the tree stands while the CAD is worked in");
    assert!(!driver.widgets(&card).is_empty(), "GUARD: the card of the properties stands while the CAD is worked in");
    press_machining(&mut driver);
    assert!(driver.widgets(&tree).is_empty(), "the tree gave its place to the Machining");
    assert!(driver.widgets(&card).is_empty(), "the card of the properties went with the CAD");
    press_machining(&mut driver);
    assert!(!driver.widgets(&tree).is_empty(), "the tree came back with the CAD");
    driver.quit();
}

/// A point of the top of the block drilled through, beside its hole.
const BESIDE_THE_HOLE: qymcad_math::Point3 = qymcad_math::Point3 { x: 4.0, y: 4.0, z: 10.0 };

/// THE HOLE DELETED IN THE CAD, worked in already: the body of the part is the plain block now.
pub(crate) fn delete_the_hole(driver: &mut Driver) {
    let hole = driver.last_node(Some(qymcad_doc::FeatureCode::Hole)).expect("the hole");
    driver.click(crate::row_rect(driver, hole).center()).expect("the hole's row");
    driver.key(egui::Key::Delete).expect("delete");
    driver.press(key!("confirm-yes")).expect("the delete confirmed");
    driver.settle().expect("the rebuild lands");
}

#[test]
fn a_part_changed_in_the_cad_is_said_once_and_marked_in_the_plan() {
    let mut driver = crate::start("machining-changed");
    Fixture::BlockWithHole.build(&mut driver).expect("the block with its hole");
    machining_on(&mut driver);
    driver.click_aim(&Aim::Face(BESIDE_THE_HOLE)).expect("the block is selected");
    driver.settle().expect("the program comes to rest");
    press_machining(&mut driver);
    bring_in(&mut driver);
    assert_eq!(held(&driver).parts, 1, "GUARD: the block came in");
    press_machining(&mut driver);
    let said = driver.harness().told_count();
    delete_the_hole(&mut driver);
    let changed: Vec<String> = driver.harness().words_since_in(said, qymcad_phrase::Tone::Warning);
    let words = said_of_the_part(&driver, key!("cam-part-changed-notice"));
    assert_eq!(changed, vec![words], "one warning, of the part changed by its name");
    let settled = driver.harness().told_count();
    driver.settle().expect("frames after the rebuild");
    assert_eq!(driver.harness().words_since(settled), Vec::<String>::new(), "the change is said once");
    press_machining(&mut driver);
    let mark = driver.harness().seen().nodes.iter().any(|node| node.label.as_deref() == Some(changed[0].as_str()));
    assert!(mark || !driver.widgets(&changed[0]).is_empty(), "the row of the part is marked: {changed:?}");
    driver.quit();
}

#[test]
fn a_part_deleted_in_the_cad_keeps_its_copy_and_is_said_once() {
    let mut driver = block_brought_in("machining-gone");
    press_machining(&mut driver);
    let words = said_of_the_part(&driver, key!("cam-part-source-gone-notice"));
    let part = driver
        .harness()
        .read(|read| read.doc().components().store().ids().find(|id| *id != read.doc().root()))
        .flatten()
        .expect("the part of the block");
    let said = driver.harness().told_count();
    driver.click(crate::row_rect(&driver, qymcad_doc::AnyId::Component(part)).center()).expect("the part's row");
    driver.key(egui::Key::Delete).expect("delete");
    driver.press(key!("confirm-yes")).expect("the delete confirmed");
    driver.settle().expect("the rebuild lands");
    let warned = driver.harness().words_since_in(said, qymcad_phrase::Tone::Warning);
    assert_eq!(warned, vec![words], "one warning, of the part deleted by its name");
    assert_eq!(held(&driver).copies, 1, "its copy is kept");
    driver.quit();
}

/// The shapes saved for a copy over `step`.
fn shapes_saved(driver: &mut Driver, step: impl FnOnce(&mut Driver)) -> u64 {
    let before = qymcad_math::work::done_here();
    step(driver);
    qymcad_math::work::done_here().since(before).of(qymcad_math::work::WorkKind::ShapeSaved)
}

#[test]
fn a_part_only_rebuilt_is_compared_once_and_never_said() {
    let mut driver = block_brought_in("machining-rebuilt");
    press_machining(&mut driver);
    let said = driver.harness().told_count();
    // the bodies drawn finer: every recipe moves, no shape does
    let finer = shapes_saved(&mut driver, |driver| {
        driver.settings_page(key!("settings-sec-system")).expect("the page of the system");
        let fine = driver.say(key!("quality-fine"));
        driver.press_words(&fine).expect("the bodies drawn finer");
        driver.close_settings_if_open().expect("the settings close");
        driver.settle().expect("the rebuild lands");
    });
    assert_eq!(finer, 1, "the part was compared once, by its shape");
    assert!(
        driver.harness().words_since_in(said, qymcad_phrase::Tone::Warning).is_empty(),
        "a part only rebuilt is no change"
    );
    // another step of the document, the part's recipe where it was: nothing to compare again
    let again = shapes_saved(&mut driver, |driver| {
        driver.run_named("assembly", qymcad_tool::code!("new-part")).expect("a new part");
        driver.settle().expect("the rebuild lands");
    });
    assert_eq!(again, 0, "the part compared at its recipe is not compared again");
    driver.quit();
}

/// The bodies of the CAD the view draws now; what the Machining lays (its parts, the table of the machine) is not
/// one.
fn bodies_drawn(driver: &mut Driver) -> usize {
    let view = driver.view().expect("the view");
    view.scene.items().iter().filter(|item| !matches!(item.item(), qymcad_doc::ItemRef::Laid(_))).count()
}

#[test]
fn the_bodies_of_the_cad_stand_aside_while_the_machining_is_worked_in() {
    let mut driver = crate::start("machining-aside");
    Fixture::Block.build(&mut driver).expect("the block");
    machining_on(&mut driver);
    assert!(bodies_drawn(&mut driver) > 0, "GUARD: the block is drawn in the CAD");
    press_machining(&mut driver);
    assert_eq!(bodies_drawn(&mut driver), 0, "the bodies of the CAD stand aside in the Machining");
    press_machining(&mut driver);
    assert!(bodies_drawn(&mut driver) > 0, "back in the CAD the bodies stand");
    driver.quit();
}

/// What the view lays now: the bodies of the CAD drawn, and the bodies a workbench lays (the copy, the table), each
/// with its box in the world and its mesh.
pub(crate) struct Laid {
    cad: usize,
    pub(crate) laid: Vec<LaidSeen>,
}

/// One body a workbench lays, as the view draws it.
pub(crate) struct LaidSeen {
    pub(crate) whole: qymcad_math::Span3,
    built: std::sync::Arc<qymcad_mesh::Built<qymcad_doc::NameId>>,
}

/// What the view lays now.
pub(crate) fn laid(driver: &mut Driver) -> Laid {
    let view = driver.view().expect("the view");
    let items = view.scene.items();
    let laid = items
        .iter()
        .filter(|item| matches!(item.item(), qymcad_doc::ItemRef::Laid(_)))
        .map(|item| LaidSeen {
            whole: item.full_bounds().expect("a laid body has a box"),
            built: std::sync::Arc::clone(item.built()),
        })
        .collect();
    Laid { cad: items.iter().filter(|item| item.body().is_some()).count(), laid }
}

/// The copy and the table of a view that lays one part.
pub(crate) struct OnTable<'a> {
    pub(crate) copy: &'a LaidSeen,
    pub(crate) table: &'a LaidSeen,
}

/// The copy and the table of a view that lays one part: the copy the higher of the two.
pub(crate) fn copy_and_table(seen: &Laid) -> OnTable<'_> {
    let Spread { table, copies } = spread(seen);
    let [copy] = copies.as_slice() else { panic!("one copy and its table are laid: {} laid", seen.laid.len()) };
    OnTable { copy, table }
}

/// A box seen in the view and the box it should be.
#[derive(Clone, Copy)]
struct Boxes {
    seen: qymcad_math::Span3,
    wanted: qymcad_math::Span3,
}

/// Whether the box seen is the box wanted within a micron.
fn same_box(boxes: Boxes) -> bool {
    same_span(Against { want: boxes.wanted, got: boxes.seen })
}

/// WHETHER THE BOX GOT IS THE BOX WANTED within the weld distance at both corners: the one comparison of two boxes the
/// checks of the Machining make.
pub(crate) fn same_span(boxes: Against<qymcad_math::Span3>) -> bool {
    let Against { want, got } = boxes;
    let near = |p: qymcad_math::Point3, q: qymcad_math::Point3| p.distance(q) <= qymcad_math::tol::WELD.mm;
    near(got.min, want.min) && near(got.max, want.max)
}

/// The box of the world the stock of `laid` stands in.
pub(crate) fn stock_of(laid: qymcad_cam::SetupLaid) -> qymcad_math::Span3 {
    let stood = qymcad_math::Box3::Spanned(laid.block).placed(laid.frame);
    let qymcad_math::Box3::Spanned(stock) = stood else { panic!("a stock of no size") };
    stock
}

/// The item the copy of the part `part` of the Machining is laid as.
pub(crate) fn copy_item(part: qymcad_cam::PartCopyId) -> qymcad_doc::ItemRef {
    qymcad_doc::ItemRef::Laid(qymcad_doc::LaidRef::new(qymcad::harness::MACHINING, part.raw()))
}

/// IN THE MACHINING THE COPY STANDS ON ITS TABLE WHERE THE PART STOOD, THE CAD ASIDE: of two blocks of an assembly,
/// the second, standing 60 along X, picked by its row and brought in is drawn as its copy, in the box the block stood
/// in in the CAD, on a table whose top is the bottom of the copy and which reaches a fifth of the copy's size past it
/// on every side; no body of the CAD is drawn.
#[test]
fn in_the_machining_the_copy_stands_on_its_table_where_the_part_stood_and_the_cad_stands_aside() {
    let mut driver = crate::start("machining-copy-on-table");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let view = driver.view().expect("the view");
    let far = view
        .scene
        .items()
        .iter()
        .max_by(|a, b| {
            let x = |item: &&qymcad_scene::SceneItem| item.full_bounds().map_or(f64::MIN, |span| span.min.x);
            x(a).total_cmp(&x(b))
        })
        .expect("GUARD: the blocks are drawn");
    let block = far.full_bounds().expect("a box");
    let part = far.owner();
    assert!(block.min.x > 30.0, "GUARD: the second block stands away from the origin: {block:?}");
    machining_on(&mut driver);
    driver.click(crate::row_rect(&driver, qymcad_doc::AnyId::Component(part)).center()).expect("its row");
    driver.settle().expect("the program comes to rest");
    press_machining(&mut driver);
    bring_in(&mut driver);
    driver.settle().expect("the copy is drawn");
    assert_eq!(held(&driver).parts, 1, "GUARD: the second block came in");
    let seen = laid(&mut driver);
    assert_eq!(seen.cad, 0, "no body of the CAD is drawn in the Machining");
    let OnTable { copy, table } = copy_and_table(&seen);
    assert!(
        same_box(Boxes { seen: copy.whole, wanted: block }),
        "the copy stands where the block stood: {:?} for {block:?}",
        copy.whole
    );
    let size = |low: f64, high: f64| high - low;
    let reach_x = 0.2 * size(block.min.x, block.max.x);
    let reach_y = 0.2 * size(block.min.y, block.max.y);
    let on = |a: f64, b: f64| (a - b).abs() <= qymcad_math::tol::WELD.mm;
    assert!(on(table.whole.max.z, block.min.z), "the table's top is the bottom of the copy: {:?}", table.whole);
    assert!(table.whole.min.z < table.whole.max.z, "the table has a depth");
    assert!(
        on(table.whole.min.x, block.min.x - reach_x)
            && on(table.whole.max.x, block.max.x + reach_x)
            && on(table.whole.min.y, block.min.y - reach_y)
            && on(table.whole.max.y, block.max.y + reach_y),
        "the table reaches a fifth of the copy past it: {:?} under {block:?}",
        table.whole
    );
    driver.quit();
}

/// THE COPY IS DRAWN ONCE AND STANDS WHATEVER THE CAD DOES: back in the CAD nothing is laid and the block is drawn;
/// in the Machining again the copy is the very mesh drawn before; the part deleted in the CAD, the copy still stands
/// in the Machining, the same mesh in the same box.
#[test]
fn the_copy_is_drawn_once_and_stands_when_its_part_is_deleted_in_the_cad() {
    let mut driver = block_brought_in("machining-copy-stands");
    driver.settle().expect("the copy is drawn");
    let first = laid(&mut driver);
    let copy = copy_and_table(&first).copy;
    let mesh = std::sync::Arc::clone(&copy.built);
    let place = copy.whole;
    press_machining(&mut driver);
    let cad = laid(&mut driver);
    assert!(cad.laid.is_empty() && cad.cad > 0, "back in the CAD the block is drawn and nothing is laid");
    let part = driver
        .harness()
        .read(|read| read.doc().components().store().ids().find(|id| *id != read.doc().root()))
        .flatten()
        .expect("the part of the block");
    press_machining(&mut driver);
    let again = laid(&mut driver);
    assert!(std::sync::Arc::ptr_eq(&copy_and_table(&again).copy.built, &mesh), "the copy was drawn again");
    press_machining(&mut driver);
    driver.click(crate::row_rect(&driver, qymcad_doc::AnyId::Component(part)).center()).expect("the part's row");
    driver.key(egui::Key::Delete).expect("delete");
    driver.press(key!("confirm-yes")).expect("the delete confirmed");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver);
    let kept = laid(&mut driver);
    let copy = copy_and_table(&kept).copy;
    assert!(std::sync::Arc::ptr_eq(&copy.built, &mesh), "the part deleted, the copy was drawn again");
    assert!(
        same_box(Boxes { seen: copy.whole, wanted: place }),
        "the part deleted, the copy moved: {:?} from {place:?}",
        copy.whole
    );
    driver.quit();
}

/// A COPY IS SHOWN AFTER SAVE AND OPEN: the document with the block brought in saved and opened again, the Machining
/// draws the copy from its side file in the box it stood in.
#[test]
fn a_copy_is_shown_from_its_side_file_after_save_and_open() {
    let mut driver = block_brought_in("machining-copy-saved");
    driver.settle().expect("the copy is drawn");
    let before = copy_and_table(&laid(&mut driver)).copy.whole;
    let saved = driver.home().file("brought-in.qcad");
    std::fs::create_dir_all(saved.parent().expect("a folder")).expect("the folder of the file");
    driver.save_as(&saved).expect("saved");
    driver.open(&saved).expect("opened");
    driver.settle().expect("the copy is drawn");
    if driver.harness().bench().map(|bench| bench.as_str().to_owned()) != Some("machining".to_owned()) {
        press_machining(&mut driver);
    }
    let after = laid(&mut driver);
    assert_eq!(after.cad, 0, "GUARD: the Machining is worked in");
    let copy = copy_and_table(&after).copy.whole;
    assert!(
        same_box(Boxes { seen: copy, wanted: before }),
        "opened again, the copy stands in {copy:?}, not {before:?}"
    );
    driver.quit();
}

/// ENTERING THE MACHINING FRAMES WHAT IT LAYS, AND LEAVING GIVES BACK THE VIEW OF THE CAD: the view of the CAD zoomed
/// in by the wheel; the Machining entered, the view is another - its copy framed, whatever the size of the table
/// under it, the middle of its box in the middle of the view, every corner of it on the screen; the CAD chosen again,
/// the view is the one the CAD was left in, to the bit; entered again, framed again.
#[test]
fn entering_the_machining_frames_what_it_lays_and_leaving_gives_back_the_view_of_the_cad() {
    let mut driver = block_brought_in("machining-view-framed");
    press_machining(&mut driver);
    let corner = driver.view().expect("the view").camera.viewport.min;
    let near_corner = egui::pos2(qymcad_math::single(corner.x + 40.0), qymcad_math::single(corner.y + 40.0));
    driver.wheel(near_corner, 15.0).expect("the view zoomed in");
    driver.settle().expect("the program comes to rest");
    let cad = driver.view().expect("the view").camera;
    for entry in ["first", "again"] {
        press_machining(&mut driver);
        driver.settle().expect("the copy is drawn and framed");
        let seen = laid(&mut driver);
        let span = copy_and_table(&seen).copy.whole;
        let camera = driver.view().expect("the view").camera;
        assert_ne!(camera, cad, "{entry}: the Machining entered, the view was not framed on what it lays");
        let middle = camera.project(qymcad_math::Point3 {
            x: f64::midpoint(span.min.x, span.max.x),
            y: f64::midpoint(span.min.y, span.max.y),
            z: f64::midpoint(span.min.z, span.max.z),
        });
        let centre = camera.viewport.centre();
        let off = middle.screen.distance(centre);
        let width = camera.viewport.max.x - camera.viewport.min.x;
        assert!(off < 0.1 * width, "{entry}: the copy stands {off} from the middle of a view {width} wide");
        for at in span.corners() {
            assert!(driver.on_screen(at).is_some(), "{entry}: a corner of the copy is off the screen: {at:?}");
        }
        press_machining(&mut driver);
        driver.settle().expect("the program comes to rest");
        assert_eq!(driver.view().expect("the view").camera, cad, "{entry}: back in the CAD, the view moved");
    }
    driver.quit();
}

/// THE MACHINING SWITCHED OFF WHILE WORKED IN GIVES BACK THE VIEW OF THE CAD: the view of the CAD zoomed in by the
/// wheel, the Machining entered and framed, then its tick taken off on the page of the add-ons: the CAD stands again
/// in the view it was left in; ticked on and entered again, the Machining frames its own anew.
#[test]
fn the_machining_switched_off_while_worked_in_gives_back_the_view_of_the_cad() {
    let mut driver = block_brought_in("machining-view-switched-off");
    press_machining(&mut driver);
    let corner = driver.view().expect("the view").camera.viewport.min;
    let near_corner = egui::pos2(qymcad_math::single(corner.x + 40.0), qymcad_math::single(corner.y + 40.0));
    driver.wheel(near_corner, 15.0).expect("the view zoomed in");
    driver.settle().expect("the program comes to rest");
    let cad = driver.view().expect("the view").camera;
    press_machining(&mut driver);
    driver.settle().expect("the copy is drawn and framed");
    let framed = driver.view().expect("the view").camera;
    assert_ne!(framed, cad, "GUARD: the Machining entered is framed");
    machining_off(&mut driver);
    assert_ne!(
        driver.harness().bench().map(|bench| bench.as_str().to_owned()),
        Some("machining".to_owned()),
        "GUARD: the Machining switched off is worked in no more"
    );
    assert_eq!(driver.view().expect("the view").camera, cad, "the Machining switched off left its view to the CAD");
    machining_on(&mut driver);
    press_machining(&mut driver);
    driver.settle().expect("the copy is drawn and framed");
    assert_eq!(driver.view().expect("the view").camera, framed, "entered again, the Machining is framed anew");
    driver.quit();
}

/// The part `part` as the window names it.
pub(crate) fn shown_name(driver: &Driver, part: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> String {
    driver.row_words(qymcad_doc::AnyId::Component(part)).expect("the program runs")
}

/// The parts of the CAD the Machining's section holds copies of, in the order brought in.
pub(crate) fn brought_in(driver: &Driver) -> Vec<qymcad_doc::Id<qymcad_doc::ComponentRec>> {
    let code = qymcad_value::Code::new("machining").expect("a code");
    driver
        .harness()
        .read(|read| {
            let Some(section) = read.doc().section(&code) else { return Vec::new() };
            let cam = qymcad_cam::read_section(section.main()).expect("the section reads");
            cam.parts().map(|entry| entry.part.source.component).collect()
        })
        .expect("the program runs")
}

/// THE PICTURE OF THE MACHINING IS ITS COPY ON ITS TABLE, WHATEVER THE CAD DOES: the block with its hole brought in,
/// the picture of the Machining is another than the CAD's; the hole deleted in the CAD - the CAD's picture changes,
/// the Machining's does not (a body of the CAD drawn there would fill the hole of the copy); the block deleted in the
/// CAD - the Machining's picture still the same, and another than the empty CAD's. The sketch the block was made of
/// stands in the CAD once the block is gone, and on the copy: its tick is taken off first. The copy is drawn once on
/// the whole way.
#[test]
fn the_picture_of_the_machining_is_its_copy_whatever_the_cad_does_and_the_copy_is_drawn_once() {
    let mut driver = crate::start("machining-picture");
    Fixture::BlockWithHole.build(&mut driver).expect("the block with its hole");
    machining_on(&mut driver);
    driver.click_aim(&Aim::Face(BESIDE_THE_HOLE)).expect("the block is selected");
    driver.settle().expect("the program comes to rest");
    let cad_before = crate::view_picture(&mut driver);
    let before = qymcad_math::work::done_here();
    press_machining(&mut driver);
    bring_in(&mut driver);
    assert_eq!(held(&driver).parts, 1, "GUARD: the block came in");
    let machining = crate::view_picture(&mut driver);
    assert!(
        crate::pictures_apart(Against { want: &cad_before, got: &machining }) > crate::SAME_SHARE,
        "the Machining shows its copy on its table, not the CAD"
    );
    press_machining(&mut driver);
    let hole = driver.last_node(Some(qymcad_doc::FeatureCode::Hole)).expect("the hole");
    driver.click(crate::row_rect(&driver, hole).center()).expect("the hole's row");
    driver.key(egui::Key::Delete).expect("delete");
    driver.press(key!("confirm-yes")).expect("the delete confirmed");
    let cad_changed = crate::view_picture(&mut driver);
    assert!(
        crate::pictures_apart(Against { want: &cad_before, got: &cad_changed }) > crate::SAME_SHARE,
        "GUARD: the hole deleted changed the CAD's picture"
    );
    press_machining(&mut driver);
    let kept = crate::view_picture(&mut driver);
    let off = crate::pictures_apart(Against { want: &machining, got: &kept });
    assert!(
        off <= crate::SAME_SHARE,
        "the hole deleted in the CAD changed the Machining's picture by {:.3} %",
        off * 100.0
    );
    press_machining(&mut driver);
    // the block selected in the view and deleted, as a person deletes what they see
    driver.click_aim(&Aim::Face(BESIDE_THE_HOLE)).expect("the block is selected");
    driver.settle().expect("the program comes to rest");
    driver.key(egui::Key::Delete).expect("delete");
    driver.press(key!("confirm-yes")).expect("the delete confirmed");
    driver.settle().expect("the rebuild lands");
    assert_eq!(bodies_drawn(&mut driver), 0, "GUARD: the block is gone from the CAD");
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch)).expect("the sketch of the block");
    crate::tree::press_row_tick(&mut driver, sketch);
    let cad_empty = crate::view_picture(&mut driver);
    press_machining(&mut driver);
    let standing = crate::view_picture(&mut driver);
    let off = crate::pictures_apart(Against { want: &machining, got: &standing });
    assert!(
        off <= crate::SAME_SHARE,
        "the block deleted in the CAD changed the Machining's picture by {:.3} %",
        off * 100.0
    );
    assert!(
        crate::pictures_apart(Against { want: &cad_empty, got: &standing }) > crate::SAME_SHARE,
        "the copy stands where the CAD has nothing"
    );
    let drawn = qymcad_math::work::done_here().since(before).of(qymcad_math::work::WorkKind::ShapeDrawn);
    driver.quit();
    assert_eq!(drawn, 1, "the copy is drawn once on the whole way");
}

/// THE TWO BLOCKS OF AN ASSEMBLY, 60 APART, BROUGHT INTO THE MACHINING, its view framing both copies: where each is
/// clicked on its top, the near one first.
pub(crate) fn two_blocks_brought_in(driver: &mut Driver) -> Vec<Aim> {
    Fixture::TwoBlocksInAssembly.build(driver).expect("two blocks");
    qymcad_harness::machining_on(driver).expect("the Machining on");
    let tops = vec![crate::machining_contour::top_of_block(0.0), crate::machining_contour::top_of_block(60.0)];
    for top in &tops {
        qymcad_harness::bring_in_at(driver, top).expect("a block brought in");
    }
    // the Machining left and entered again: it frames what it lays, both copies
    qymcad_harness::press_machining(driver).expect("back to the CAD");
    qymcad_harness::press_machining(driver).expect("the Machining framing both copies");
    tops
}

/// THE BLOCK ON ITS SETUP with `command` in hand on its top.
pub(crate) fn block_in_hand(name: &str, command: qymcad_value::Code) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(
        &mut driver,
        qymcad_harness::RunOn { aim: &top, command, ends: qymcad_harness::RunEnds::InHand },
    )
    .expect("the tool in hand");
    driver
}

/// The machine `id` in the group of the machines.
pub(crate) fn machine(id: &str) -> qymcad_tool::ModeIs {
    let code = qymcad_value::Code::new(id).expect("an id is a code");
    qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(qymcad_tool::code!("machine")),
        choice: qymcad_tool::ChoiceKey::of(code),
    }
}

/// The bounds of the lowest widget showing `words`: the row of the plan, under the path bar that may name a part too.
pub(crate) fn lowest(driver: &Driver, words: &str) -> egui::Rect {
    let shown = driver.widgets(words).into_iter().filter_map(|node| node.bounds);
    shown.max_by(|a, b| a.top().total_cmp(&b.top())).expect("the row is shown")
}

/// The tick before the words of the row of the plan showing `words` pressed, the program come to rest.
pub(crate) fn tick_pressed(driver: &mut Driver, words: &str) {
    let line = lowest(driver, words);
    let tick = crate::tick_left_of(driver, line).and_then(|node| node.bounds).expect("the row has a tick");
    driver.click(tick.center()).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
}

/// The words of the rows of the parts of the plan, in the order of their ids: the order they were brought in.
pub(crate) fn part_rows(driver: &Driver) -> Vec<String> {
    let section = qymcad_harness::machining_section(driver).expect("the section of the Machining");
    let name = |component| {
        let record = qymcad_doc::AnyId::Component(component);
        driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), record)).expect("the program runs")
    };
    let row = |component| {
        qymcad_phrase::Phrase::new(key!("cam-plan-part-row")).with("name", qymcad_phrase::Arg::from(name(component)))
    };
    section.parts().map(|entry| driver.harness().say(&row(entry.part.source.component))).collect()
}
