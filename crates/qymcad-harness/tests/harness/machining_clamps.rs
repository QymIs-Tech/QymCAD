//! THE TOOL "CLAMP", from the click: taken on the block on its setup with nothing selected it opens with a clamp by
//! the stock, drawn in the view before Enter; each kind of the bar - strap, vise jaw, block, bolt - put by Enter is one
//! record of its shape in the setup, still drawn after Enter, and undo takes it out and the view back as it was; a
//! clamp reopened from its row and given another length is changed in one step. A click says what the clamp stands
//! on - the table, the top of the stock, the top of another clamp as a face over the table; before Enter the plate
//! counts the operations whose paths strike the clamp in hand; a body drawn in the CAD stands as a clamp where it is
//! drawn; the arrows of its sizes and of its height over the table are dragged.

use qymcad_cam::{FixtureAt, FixtureShape, FixtureStands};
use qymcad_harness::{Against, Driver, Fixture};
use qymcad_harness::{RunEnds, RunOn};
use qymcad_math::{Point3, Span3, tol};
use qymcad_phrase::{Arg, Notice, Phrase, Tone, key};
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::machining::{cam_section, enter};

/// The kinds of the bar a clamp of its own shape is put by, by their codes, and whether a shape is of that kind.
const KINDS: [Kind; 4] = [
    Kind { code: "strap", is: |shape| matches!(shape, FixtureShape::Strap(_)) },
    Kind { code: "vise-jaw", is: |shape| matches!(shape, FixtureShape::ViseJaw(_)) },
    Kind { code: "block", is: |shape| matches!(shape, FixtureShape::Block(_)) },
    Kind { code: "bolt", is: |shape| matches!(shape, FixtureShape::Bolt(_)) },
];

/// A kind of clamp on the bar.
struct Kind {
    /// Its code in the group "Clamp".
    code: &'static str,
    /// Whether a shape is of it.
    is: fn(FixtureShape) -> bool,
}

/// The lines the wheel is turned to zoom out before the view is looked at: the view the Machining opens on is framed on
/// the block, and a bolt put beside it stood past the edge.
const ZOOMED_OUT: f32 = -10.0;

/// The shapes of the clamps of the section, in the order they were put.
fn shapes(driver: &Driver) -> Vec<FixtureShape> {
    cam_section(driver).fixtures().map(|entry| entry.fixture.shape).collect()
}

/// "Clamp" taken with nothing selected and the kind `code` chosen on its bar.
fn clamp_taken(driver: &mut Driver, code: &str) {
    driver.clear_selection().expect("nothing selected");
    driver.run_named(qymcad::harness::MACHINING, code!("fixture")).expect("Clamp taken");
    driver.settle().expect("the program comes to rest");
    let kind = ModeIs { group: ModeKey::of(code!("fixture-kind")), choice: ChoiceKey::new(code).expect("a code") };
    driver.set_mode(&kind).expect("the kind chosen");
    driver.settle().expect("the program comes to rest");
}

/// EVERY KIND OF CLAMP IS DRAWN BEFORE ENTER, PUT AS ONE RECORD OF ITS SHAPE AND TAKEN OUT BY UNDO: for each kind of
/// the bar the view in hand differs from the bare one and nothing is put yet; Enter is one step, one clamp of that
/// shape in the one setup, still drawn; undo leaves no clamp and the view as bare as before.
#[test]
fn every_kind_of_clamp_is_drawn_before_enter_put_as_one_step_and_taken_out_by_undo() {
    let mut driver = crate::start("machining-clamps");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    driver.clear_selection().expect("nothing selected");
    // the view the Machining opens on is framed on the block: zoomed out, as a person does, so a clamp beside it shows
    let origin = driver.on_screen(Point3::ORIGIN).expect("the origin on screen");
    driver.wheel(origin, ZOOMED_OUT).expect("zoomed out");
    let bare = crate::view_picture(&mut driver);
    let setup = cam_section(&driver).setups().next().expect("the setup").id;
    for kind in &KINDS {
        clamp_taken(&mut driver, kind.code);
        let held = crate::view_picture(&mut driver);
        assert!(
            crate::pictures_apart(Against { want: &bare, got: &held }) > crate::SAME_SHARE,
            "{}: the clamp is not drawn before Enter",
            kind.code
        );
        assert!(shapes(&driver).is_empty(), "{}: a clamp is put before Enter", kind.code);
        let steps = crate::undo_steps(&driver);
        enter(&mut driver);
        assert_eq!(crate::undo_steps(&driver), steps + 1, "{}: the clamp is not one step", kind.code);
        let put: Vec<bool> = shapes(&driver).into_iter().map(kind.is).collect();
        assert_eq!(put, vec![true], "{}: not one clamp of its shape", kind.code);
        let section = cam_section(&driver);
        assert!(section.fixtures().all(|entry| entry.fixture.setup == setup), "{}: put in another setup", kind.code);
        driver.put_down().expect("the clamp tool put down");
        let after = crate::view_picture(&mut driver);
        assert!(
            crate::pictures_apart(Against { want: &bare, got: &after }) > crate::SAME_SHARE,
            "{}: the clamp is not drawn after Enter",
            kind.code
        );
        driver.undo().expect("undo");
        let undone = crate::view_picture(&mut driver);
        assert!(shapes(&driver).is_empty(), "{}: undo leaves the clamp", kind.code);
        let off = crate::pictures_apart(Against { want: &bare, got: &undone });
        assert!(off <= crate::SAME_SHARE, "{}: undo leaves the view changed by {:.3} %", kind.code, off * 100.0);
    }
    driver.quit();
}

/// A CLAMP IS DELETED BY ITS ROW, by the key and by the entry of its menu, each one step undo takes back. Reported
/// behaviour: a row of the plan could be neither deleted nor its menu opened.
#[test]
fn a_clamp_is_deleted_by_its_row_by_the_key_and_by_its_menu() {
    let mut driver = crate::start("machining-clamps-deleted");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    clamp_taken(&mut driver, "strap");
    enter(&mut driver);
    driver.put_down().expect("nothing in hand");
    let row = strap_row(&driver);
    assert_eq!(shapes(&driver).len(), 1, "GUARD: one strap is put");
    let steps = crate::undo_steps(&driver);
    driver.press_words(&row).expect("the row clicked");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("the program comes to rest");
    let by_key = shapes(&driver).len();
    let made = crate::undo_steps(&driver) - steps;
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    let back = shapes(&driver).len();
    crate::of_the_row(&mut driver, &row, key!("props-delete"));
    let by_menu = shapes(&driver).len();
    driver.quit();
    assert_eq!(by_key, 0, "Delete leaves the clamp");
    assert_eq!(made, 1, "the clamp deleted is not one step");
    assert_eq!(back, 1, "GUARD: undo gives the clamp back");
    assert_eq!(by_menu, 0, "the menu of the row leaves the clamp");
}

/// The words of the row of the first strap put.
fn strap_row(driver: &Driver) -> String {
    let strap = Phrase::new(key!("cam-fixture-strap"));
    let row = Phrase::new(key!("cam-plan-fixture-row"))
        .with("kind", Arg::Phrase(Box::new(strap)))
        .with("number", Arg::count(1_u32));
    driver.harness().say(&row)
}

/// A CLAMP REOPENED FROM ITS ROW IS CHANGED IN ONE STEP: a strap put, its row "Strap 1" double-clicked - the tool in
/// hand on it; its length typed 95 and Enter - still one clamp, a strap 95 long, one step; undo gives back the length
/// it was put with.
#[test]
fn a_clamp_reopened_from_its_row_is_changed_in_one_step() {
    let mut driver = crate::start("machining-clamps-reopened");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    clamp_taken(&mut driver, "strap");
    enter(&mut driver);
    let put = shapes(&driver);
    let length = |shapes: &[FixtureShape]| match shapes {
        [FixtureShape::Strap(strap)] => Some(strap.bar.length.mm),
        _ => None,
    };
    assert!(length(&put).is_some(), "GUARD: one strap is put");
    let row = strap_row(&driver);
    driver.double_click_words(&row).expect("the row of the strap double-clicked");
    driver.settle().expect("the program comes to rest");
    let held = driver.tool_in_hand().map(|tool| tool.tool.as_str().to_owned());
    assert_eq!(held.as_deref(), Some("fixture"), "the row does not reopen the clamp");
    let steps = crate::undo_steps(&driver);
    driver.type_field(&FieldKey::of(code!("fixture-length")), "95").expect("the length typed");
    enter(&mut driver);
    assert_eq!(crate::undo_steps(&driver), steps + 1, "the change is not one step");
    let now = length(&shapes(&driver));
    assert!(now.is_some_and(|now| (now - 95.0).abs() <= tol::SAME_POINT.mm), "the strap is not 95 long: {now:?}");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert_eq!(shapes(&driver), put, "undo does not give back the strap as it was put");
    driver.quit();
}

/// A CLICK ON THE TABLE PLACES THE CLAMP THERE: the table is no thing to pick, yet a click on it beside the stock lands
/// on its top - the strap in hand stands on the table, and two clicks 3 mm apart place it 3 mm apart.
#[test]
fn a_click_on_the_table_beside_the_stock_places_the_clamp_where_it_lands() {
    let mut driver = crate::start("machining-clamp-on-table");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let seen = crate::machining::laid(&mut driver);
    let table = seen.laid.iter().map(|one| one.whole).min_by(|a, b| a.max.z.total_cmp(&b.max.z)).expect("a table");
    let beyond = seen.laid.iter().map(|one| one.whole.max.x).filter(|x| *x < table.max.x).fold(f64::MIN, f64::max);
    let first = Point3 { x: beyond.midpoint(table.max.x), y: table.min.y.midpoint(table.max.y), z: table.max.z };
    let second = Point3 { y: first.y + 3.0, ..first };
    let placed = |driver: &mut Driver, at: Point3| {
        clicked(driver, "strap", at);
        let stands = driver.harness().held(|tool| tool.state.modes.get(&ModeKey::of(code!("fixture-stands"))).cloned());
        let x = crate::number_in_hand(driver, code!("move-x")).expect("the move-x in hand");
        let y = crate::number_in_hand(driver, code!("move-y")).expect("the move-y in hand");
        driver.put_down().expect("the clamp tool put down");
        PlacedAt { stands: stands.flatten(), x, y }
    };
    let one = placed(&mut driver, first);
    let other = placed(&mut driver, second);
    driver.quit();
    let table_choice = Some(ChoiceKey::of(code!("table")));
    assert_eq!(one.stands, table_choice, "a strap clicked on the table stands on it");
    let apart = (other.x - one.x).hypot(other.y - one.y);
    assert!(
        (apart - 3.0).abs() <= tol::WELD.mm,
        "two clicks 3 mm apart on the table place the clamps {apart} mm apart"
    );
}

/// What the clamp in hand stands on and where its middle is placed from the middle of the stock, mm.
struct PlacedAt {
    stands: Option<ChoiceKey>,
    x: f64,
    y: f64,
}

/// How far from the middle of the stock a clamp clicked on the table is typed to stand clear of it, mm.
const OFF: f64 = 150.0;

/// How many times the program is let come to rest while the paths are checked against the clamp in hand.
const RESTS: u32 = 60;

/// The clamp of the kind `code` taken and clicked at `at`, the program at rest; not put yet.
fn clicked(driver: &mut Driver, code: &str, at: Point3) {
    clamp_taken(driver, code);
    let on_screen = driver.on_screen(at).expect("the place on screen");
    driver.click(on_screen).expect("the place clicked");
    driver.settle().expect("the program comes to rest");
}

/// Where the last clamp put stands.
fn last_at(driver: &Driver) -> FixtureAt {
    cam_section(driver).fixtures().last().expect("a clamp put").fixture.at
}

/// THE COUNT OF THE STRIKES ON THE PLATE of the clamp in hand, once the paths are checked; it is on screen in words.
pub(crate) fn strikes_on_the_plate(driver: &mut Driver) -> Notice {
    let keys = ["cam-fixture-strikes", "cam-fixture-strikes-none"];
    for _ in 0..RESTS {
        driver.settle().expect("the program comes to rest");
        let says = driver.harness().held(|tool| tool.derived.says.clone()).unwrap_or_default();
        if let Some(notice) = says.into_iter().find(|notice| keys.contains(&notice.phrase.key.text())) {
            let words = driver.harness().say(&notice.phrase);
            assert!(!driver.widgets(&words).is_empty(), "`{words}` is not on screen");
            return notice;
        }
    }
    panic!("the strikes on the clamp in hand are never counted");
}

/// The top of the copy and the table of the view, as laid.
fn copy_and_table_top(driver: &mut Driver) -> CopyAndTable {
    let seen = crate::machining::laid(driver);
    let both = crate::machining::copy_and_table(&seen);
    CopyAndTable { copy: both.copy.whole, table: both.table.whole }
}

/// The boxes of the copy and of the table.
struct CopyAndTable {
    copy: Span3,
    table: Span3,
}

/// THE STRAP OF THE BAR CLICKED ON THE TOP OF THE COPY 2 mm IN FROM ITS EDGE, across the contour round it; in hand.
pub(crate) fn strap_over_the_contour(driver: &mut Driver) {
    let laid = copy_and_table_top(driver);
    let edge = Point3 { x: laid.copy.max.x - 2.0, y: laid.copy.min.y.midpoint(laid.copy.max.y), z: laid.copy.max.z };
    clicked(driver, "strap", edge);
}

/// A CLICK SAYS WHAT THE CLAMP STANDS ON: a strap clicked on the top of the stock stands on the stock; a block clicked
/// on the table far from the stock stands on the table; another block clicked on the top of that one stands on a face
/// as high over the table as that block is tall. The table of no machine reaches a fifth past the parts: a clamp
/// clicked on it is typed [`OFF`] from the middle of the stock, clear of it.
#[test]
fn a_click_says_what_the_clamp_stands_on_the_stock_the_table_or_the_top_of_another_clamp() {
    let mut driver = crate::start("machining-clamp-stands-on");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    // zoomed out, as a person does, so the block typed off the stock shows
    let origin = driver.on_screen(Point3::ORIGIN).expect("the origin on screen");
    driver.wheel(origin, ZOOMED_OUT).expect("zoomed out");
    let laid = copy_and_table_top(&mut driver);
    let middle_y = laid.copy.min.y.midpoint(laid.copy.max.y);
    let top = Point3 { x: laid.copy.min.x.midpoint(laid.copy.max.x), y: middle_y, z: laid.copy.max.z };
    clicked(&mut driver, "strap", top);
    enter(&mut driver);
    driver.put_down().expect("the clamp tool put down");
    assert_eq!(last_at(&driver).stands, FixtureStands::Stock, "a strap clicked on the top of the stock");
    driver.undo().expect("the strap undone");
    let beside = Point3 { x: laid.copy.max.x.midpoint(laid.table.max.x), y: middle_y, z: laid.table.max.z };
    clicked(&mut driver, "block", beside);
    // the table of no machine reaches a fifth past the parts: the block is typed off the stock it would stand in
    driver.type_field(&FieldKey::of(code!("move-x")), &format!("{OFF}")).expect("the block moved off");
    enter(&mut driver);
    driver.put_down().expect("the clamp tool put down");
    assert_eq!(last_at(&driver).stands, FixtureStands::Table, "a block clicked on the table");
    let Some(FixtureShape::Block(block)) = cam_section(&driver).fixtures().last().map(|entry| entry.fixture.shape)
    else {
        panic!("GUARD: a block put");
    };
    let off = Point3 { x: laid.copy.min.x.midpoint(laid.copy.max.x) + OFF, ..beside };
    let on_it = Point3 { z: laid.table.max.z + block.height.mm, ..off };
    clicked(&mut driver, "block", on_it);
    enter(&mut driver);
    driver.put_down().expect("the clamp tool put down");
    let stands = last_at(&driver).stands;
    driver.quit();
    let FixtureStands::Face { over } = stands else {
        panic!("a block clicked on the top of a block stands on {stands:?}")
    };
    assert!(
        (over.mm - block.height.mm).abs() < 0.01,
        "the face is {} over the table, the block {}",
        over.mm,
        block.height.mm
    );
}

/// THE PLATE COUNTS THE OPERATIONS THE CLAMP IN HAND WOULD BE STRUCK BY: a strap across the contour round the top -
/// one operation, a warning, before Enter; the same strap clicked on the table and typed 150 mm off the middle of the
/// stock, clear of it - none.
#[test]
fn the_plate_counts_the_operations_whose_paths_strike_the_clamp_in_hand() {
    let mut driver = crate::start("machining-clamp-strikes");
    Fixture::ContourOnSetup.build(&mut driver).expect("a contour on the setup");
    strap_over_the_contour(&mut driver);
    let struck = strikes_on_the_plate(&mut driver);
    let laid = copy_and_table_top(&mut driver);
    driver.put_down().expect("the clamp tool put down");
    let far = Point3 { x: laid.table.max.x - 10.0, y: laid.table.max.y - 10.0, z: laid.table.max.z };
    clicked(&mut driver, "strap", far);
    driver.type_field(&FieldKey::of(code!("move-x")), &format!("{OFF}")).expect("the strap moved off");
    let clear = strikes_on_the_plate(&mut driver);
    driver.quit();
    assert_eq!(struck.phrase.key.text(), "cam-fixture-strikes", "a strap across the contour: {struck:?}");
    assert_eq!(struck.tone, Tone::Warning);
    let count = struck.phrase.args.iter().find(|arg| arg.name == "n").map(|arg| arg.value.clone());
    assert_eq!(count, Some(Arg::count(1_u32)), "one operation: {struck:?}");
    assert_eq!(clear.phrase.key.text(), "cam-fixture-strikes-none", "a strap far from the stock: {clear:?}");
}

/// A BODY DRAWN IN THE CAD STANDS AS A CLAMP WHERE IT IS DRAWN: the block set up, "Body" chosen on the bar of
/// "Clamp" and the copy of the drum clicked where it lies aside, Enter - one body more is laid, the clamp, as large as
/// the drum and round the block as the drum is drawn round it in the CAD (its middle over the middle of the block),
/// standing as drawn.
#[test]
fn a_body_drawn_in_the_cad_stands_as_a_clamp_where_it_is_drawn() {
    let mut driver = crate::start("machining-clamp-as-drawn");
    Fixture::BlockAndDrumInMachining.build(&mut driver).expect("the block and the drum");
    let top = Aim::Face(qymcad_tool::kit::BLOCK.top());
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
        .expect("the block set up");
    let parts: Vec<_> = cam_section(&driver).parts().map(|entry| entry.part.placed).collect();
    let [block_placed, drum_placed] = parts[..] else { panic!("GUARD: the block and the drum brought in") };
    let drum_top = drum_placed.point(qymcad_tool::kit::DRUM.top());
    let block_top = block_placed.point(qymcad_tool::kit::BLOCK.top());
    let before: Vec<Span3> = crate::machining::laid(&mut driver).laid.iter().map(|one| one.whole).collect();
    let holds = |span: &Span3, at: Point3| {
        (span.min.x..=span.max.x).contains(&at.x) && (span.min.y..=span.max.y).contains(&at.y)
    };
    let drum = *before
        .iter()
        .filter(|span| holds(span, drum_top))
        .min_by(|a, b| a.max.z.total_cmp(&b.max.z).reverse())
        .expect("GUARD: the drum laid");
    clamp_taken(&mut driver, "body");
    driver.click_aim(&Aim::Face(drum_top)).expect("the drum clicked");
    driver.settle().expect("the program comes to rest");
    enter(&mut driver);
    driver.put_down().expect("the clamp tool put down");
    let after: Vec<Span3> = crate::machining::laid(&mut driver).laid.iter().map(|one| one.whole).collect();
    let stands = cam_section(&driver).fixtures().last().map(|entry| entry.fixture.at.stands);
    driver.quit();
    assert_eq!(stands, Some(FixtureStands::AsDrawn), "the clamp of a body");
    let alike = |one: &Span3, other: &Span3| one.min.distance(other.min) < 0.01 && one.max.distance(other.max) < 0.01;
    let new: Vec<&Span3> = after.iter().filter(|span| !before.iter().any(|old| alike(span, old))).collect();
    let [clamp] = new[..] else { panic!("not one clamp more is laid: {new:?}") };
    assert!(
        ((clamp.max - clamp.min) - (drum.max - drum.min)).length() < 0.01,
        "the clamp {clamp:?} is not as large as the drum {drum:?}"
    );
    let middle = clamp.centre();
    let over_block = Point3 { z: middle.z, ..block_top };
    assert!(middle.distance(over_block) < 0.01, "the clamp {clamp:?} is not round the block, its top {block_top:?}");
    assert!((clamp.min.z - drum.min.z).abs() < 0.01, "the clamp {clamp:?} does not stand on the table as the drum");
}

/// The height over the table the arrow of the face is dragged from, mm.
const OVER: f64 = 50.0;

/// THE ARROWS OF A CLAMP SET ITS SIZES AND ITS HEIGHT OVER THE TABLE BY THE HAND: a block in hand, its arrow of the
/// length dragged 40 points the way it points makes it longer by twice the millimetres dragged (it grows both ways
/// from the middle); standing on a face 50 mm over the table, the arrow under its bottom dragged the way it points -
/// down - lowers it by the millimetres dragged; Enter puts the block of that length on the face at that height.
#[test]
fn the_arrows_of_a_clamp_dragged_set_its_length_and_its_height_over_the_table() {
    let mut driver = crate::start("machining-clamp-arrows");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let origin = driver.on_screen(Point3::ORIGIN).expect("the origin on screen");
    driver.wheel(origin, ZOOMED_OUT).expect("zoomed out");
    clamp_taken(&mut driver, "block");
    let face = ModeIs { group: ModeKey::of(code!("fixture-stands")), choice: ChoiceKey::of(code!("face")) };
    driver.set_mode(&face).expect("on a face");
    driver.settle().expect("the program comes to rest");
    driver.type_field(&FieldKey::of(code!("fixture-over")), &format!("{OVER}")).expect("the height typed");
    driver.settle().expect("the program comes to rest");
    let length = crate::number_in_hand(&driver, code!("fixture-length")).expect("the fixture-length in hand");
    let whole = qymcad_tool::HandleItem::Whole;
    let arrow = crate::part_radius_arrow::arrow_of(&driver, "fixture-length-arrow", whole).expect("the arrow");
    let along = crate::part_radius_arrow::drag_along(&mut driver, &arrow);
    driver.settle().expect("the program comes to rest");
    let longer = crate::number_in_hand(&driver, code!("fixture-length")).expect("the fixture-length in hand");
    assert!((longer - (length + 2.0 * along)).abs() <= 0.06, "{length} dragged {along} mm reads {longer}");
    let arrow =
        crate::part_radius_arrow::arrow_of(&driver, "fixture-over-arrow", whole).expect("the arrow of the face");
    let down = qymcad_math::Vec3 { x: 0.0, y: 0.0, z: -1.0 };
    assert!((arrow.dir.get() - down).length() <= 1e-9, "the arrow of the face points {:?}", arrow.dir);
    let lowered = crate::part_radius_arrow::drag_along(&mut driver, &arrow);
    driver.settle().expect("the program comes to rest");
    let over = crate::number_in_hand(&driver, code!("fixture-over")).expect("the fixture-over in hand");
    assert!((over - (OVER - lowered)).abs() <= 0.06, "{OVER} dragged {lowered} mm down reads {over}");
    enter(&mut driver);
    let put = cam_section(&driver).fixtures().next().map(|entry| *entry.fixture).expect("the block put");
    driver.quit();
    let FixtureShape::Block(size) = put.shape else { panic!("not a block: {:?}", put.shape) };
    assert!((size.length.mm - longer).abs() <= tol::SAME_POINT.mm, "the block put is {} long", size.length.mm);
    let FixtureStands::Face { over: stands } = put.at.stands else { panic!("not on a face: {:?}", put.at.stands) };
    assert!((stands.mm - over).abs() <= tol::SAME_POINT.mm, "the block stands {} mm over", stands.mm);
}
