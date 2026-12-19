//! THE TOOL "CLAMP", from the click: taken on the block on its setup with nothing selected it opens with a clamp by
//! the stock, drawn in the view before Enter; each kind of the bar - strap, vise jaw, block, bolt - put by Enter is one
//! record of its shape in the setup, still drawn after Enter, and undo takes it out and the view back as it was; a
//! clamp reopened from its row and given another length is changed in one step.

use qymcad_cam::FixtureShape;
use qymcad_harness::{Against, Driver, Fixture};
use qymcad_math::{Point3, tol};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{ChoiceKey, FieldKey, ModeIs, ModeKey, code};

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
    let strap = Phrase::new(key!("cam-fixture-strap"));
    let row = Phrase::new(key!("cam-plan-fixture-row"))
        .with("kind", Arg::Phrase(Box::new(strap)))
        .with("number", Arg::count(1_u32));
    let row = driver.harness().say(&row);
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

/// A CLICK ON THE TABLE PUTS THE CLAMP THERE: the table is no thing to pick, yet a click on it beside the stock lands
/// on its top - two clicks 3 mm apart put the strap 3 mm apart.
#[test]
fn a_click_on_the_table_beside_the_stock_puts_the_clamp_where_it_lands() {
    let mut driver = crate::start("machining-clamp-on-table");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    let seen = crate::machining::laid(&mut driver);
    let table = seen.laid.iter().map(|one| one.whole).min_by(|a, b| a.max.z.total_cmp(&b.max.z)).expect("a table");
    let beyond = seen.laid.iter().map(|one| one.whole.max.x).filter(|x| *x < table.max.x).fold(f64::MIN, f64::max);
    let first = Point3 { x: beyond.midpoint(table.max.x), y: table.min.y.midpoint(table.max.y), z: table.max.z };
    let second = Point3 { y: first.y + 3.0, ..first };
    let put_at = |driver: &mut Driver, at: Point3| {
        clamp_taken(driver, "strap");
        let on_screen = driver.on_screen(at).expect("the table beside the stock on screen");
        driver.click(on_screen).expect("the table clicked");
        driver.settle().expect("the program comes to rest");
        enter(driver);
        driver.put_down().expect("the clamp tool put down");
        cam_section(driver).fixtures().last().expect("a clamp put").fixture.at
    };
    let one = put_at(&mut driver, first);
    // The first clamp is taken back: 3 mm away the second click would land on its strap, not on the table.
    driver.undo().expect("the first clamp undone");
    let other = put_at(&mut driver, second);
    driver.quit();
    let apart = (other.x.mm - one.x.mm).hypot(other.y.mm - one.y.mm);
    assert!((apart - 3.0).abs() < 0.01, "two clicks 3 mm apart on the table put the clamps {apart} mm apart");
}
