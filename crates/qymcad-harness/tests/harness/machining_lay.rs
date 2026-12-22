//! A PART LAID ON THE TABLE BY ITS GIZMO: the arrows of "Lay part" stand along the axes of the table however far the
//! part is turned, so an arrow dragged moves the part the way it is dragged; its fields show where the part stands.

use qymcad_harness::{Driver, Fixture, first_copy_box};
use qymcad_math::Point2;
use qymcad_tool::{Aim, FieldKey, code, kit::BLOCK};

/// The turn typed, deg: not a quarter, so a field that shows a quarter of its own is caught.
const TURNED: f64 = 70.0;

/// How far apart two ways on the screen may point and be one, as the cosine between them: about 2.6 deg.
const SAME_WAY: f32 = 0.999;

/// THE ARROW ALONG X OF "Lay part" POINTS THE SAME WAY ON THE SCREEN WITH THE PART TURNED AS NOT: the copy of the
/// block clicked, the arrow read; 90 typed into the turn, the arrow read again - the two ways one. Reported behaviour:
/// with the part turned the arrows turned with it, and an arrow dragged down moved the part to the right.
#[test]
fn the_arrows_of_lay_part_stay_along_the_table_with_the_part_turned() {
    let mut driver = crate::start("machining-lay-turned");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    driver.clear_selection().expect("nothing selected");
    driver.run_named(qymcad::harness::MACHINING, code!("lay-part")).expect("the tool taken");
    driver.settle().expect("settled");
    // a quarter of the way into the top of the block 40 x 30 x 10, as the contracts click its copy
    let top = BLOCK.on_top(Point2 { x: 10.0, y: 8.0 });
    driver.click_aim(&Aim::Face(top)).expect("the copy clicked");
    driver.settle().expect("settled");
    let way = |driver: &mut Driver| {
        let handles = crate::laid_handles(driver).expect("GUARD: the gizmo is in hand");
        let arrow = crate::arrow_on_screen(&handles, "move-x-handle").expect("GUARD: the arrow along X is laid");
        (qymcad_ui::pos_of(arrow.to) - qymcad_ui::pos_of(arrow.from)).normalized()
    };
    let before = way(&mut driver);
    driver.type_field(&FieldKey::of(code!("turn-z")), "90").expect("the turn typed");
    driver.settle().expect("settled");
    let after = way(&mut driver);
    assert!(before.dot(after) >= SAME_WAY, "the arrow along X turned with the part: {before:?} then {after:?}");
}

/// The box of the first copy of the section, where it lies.
fn copy_box(driver: &Driver) -> qymcad_math::Span3 {
    first_copy_box(driver).expect("GUARD: a copy measured")
}

/// The number the field `field` of the tool in hand shows; NaN for none.
fn shown(driver: &mut Driver, field: &str) -> f64 {
    driver.field_number(&FieldKey::new(field).expect("a field code")).unwrap_or(f64::NAN)
}

/// THE FIELDS OF "Lay part" SHOW WHERE THE PART STANDS: clicked, the field of X shows the middle of its box; turned
/// 70 deg and laid, the field of the turn shows 70 and the field of X still the middle, and 0 typed into the turn lays
/// it back square. Reported behaviour: a part turned 70 deg showed 0 in every field, so it could not be turned on to
/// a whole angle.
#[test]
fn the_fields_of_lay_part_show_where_the_part_stands_and_set_it_there() {
    let mut driver = crate::start("machining-lay-absolute");
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    driver.clear_selection().expect("nothing selected");
    driver.run_named(qymcad::harness::MACHINING, code!("lay-part")).expect("the tool taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(BLOCK.on_top(Point2 { x: 10.0, y: 8.0 }))).expect("the copy clicked");
    driver.settle().expect("settled");
    // the fields show three decimals
    let near = |a: f64, b: f64| (a - b).abs() <= 1e-3;
    let x = copy_box(&driver).centre().x;
    assert!(
        near(shown(&mut driver, "move-x"), x),
        "the field of X shows {}, the middle at {x}",
        shown(&mut driver, "move-x")
    );
    driver.type_field(&FieldKey::of(code!("turn-z")), &TURNED.to_string()).expect("the turn typed");
    driver.enter().expect("laid");
    driver.settle().expect("settled");
    let turn = shown(&mut driver, "turn-z");
    assert!(near(turn, TURNED), "laid turned {TURNED} deg, the field of the turn shows {turn}");
    let x = copy_box(&driver).centre().x;
    assert!(
        near(shown(&mut driver, "move-x"), x),
        "laid, the field of X shows {}, the middle at {x}",
        shown(&mut driver, "move-x")
    );
    driver.type_field(&FieldKey::of(code!("turn-z")), "0").expect("the turn typed back");
    driver.enter().expect("laid back");
    driver.settle().expect("settled");
    let span = copy_box(&driver);
    // the block is 40 x 30: laid back square, its box is as wide as the block again
    assert!(near(span.max.x - span.min.x, 40.0), "0 typed did not lay it square: {span:?}");
}

/// A tip of "Lay part" and the size of the block 40 x 30 x 10 tipped by it.
struct Tip {
    field: &'static str,
    size: qymcad_math::Vec3,
}

/// THE COPY TIPPED OVER BY "Lay part" GOES WITH THE FIELD BEFORE ENTER AND RESTS ON THE TABLE, from the click: the
/// copy of the block clicked, 90 typed into the turn about X or Y - before Enter the view draws it tipped, its bottom
/// where it lay; Enter lays it so in the document. Taken again and 0 typed, the view draws it back square; Esc leaves
/// it tipped as laid. Reported behaviour: a cylinder could not be laid on its side to be held in a vice.
#[test]
fn a_copy_tipped_over_by_lay_part_is_drawn_tipped_before_enter_rests_on_the_table_and_esc_keeps_it_as_laid() {
    let tips = [
        Tip { field: "turn-x", size: qymcad_math::Vec3 { x: BLOCK.width, y: BLOCK.height, z: BLOCK.depth } },
        Tip { field: "turn-y", size: qymcad_math::Vec3 { x: BLOCK.height, y: BLOCK.depth, z: BLOCK.width } },
    ];
    let near = |a: f64, b: f64| (a - b).abs() <= qymcad_math::tol::WELD.mm;
    let size = |span: qymcad_math::Span3| qymcad_math::Box3::Spanned(span).size();
    let same = |a: qymcad_math::Vec3, b: qymcad_math::Vec3| near(a.x, b.x) && near(a.y, b.y) && near(a.z, b.z);
    for tip in tips {
        let mut driver = crate::start("machining-lay-tipped");
        Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
        driver.clear_selection().expect("nothing selected");
        let lay = |driver: &mut Driver, turn: &str| {
            driver.run_named(qymcad::harness::MACHINING, code!("lay-part")).expect("the tool taken");
            driver.settle().expect("settled");
            driver.click_aim(&Aim::Face(BLOCK.on_top(Point2 { x: 10.0, y: 8.0 }))).expect("the copy clicked");
            driver.settle().expect("settled");
            driver.type_field(&FieldKey::new(tip.field).expect("a field code"), turn).expect("the tip typed");
            driver.settle().expect("settled");
        };
        let before = crate::machining::the_copy(&mut driver);
        lay(&mut driver, "90");
        // before Enter the copy is read as the view draws it, after it as the document measures it
        let preview = crate::machining::the_copy(&mut driver);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let laid = copy_box(&driver);
        driver.clear_selection().expect("nothing selected");
        let drawn_laid = crate::machining::the_copy(&mut driver);
        lay(&mut driver, "0");
        let square_again = crate::machining::the_copy(&mut driver);
        // Esc first leaves the field, then puts the tool down
        driver.put_down().expect("the tool put down by Esc");
        let given_up = crate::machining::the_copy(&mut driver);
        driver.quit();
        let wanted = tip.size;
        assert!(
            same(size(preview), wanted),
            "{}: before Enter the copy is drawn {preview:?}, not tipped to {wanted:?}",
            tip.field
        );
        assert!(near(preview.min.z, before.min.z), "{}: the tipped copy does not rest where it lay", tip.field);
        assert!(same(size(laid), wanted), "{}: Enter laid it {laid:?}", tip.field);
        assert!(same(size(square_again), size(before)), "{}: 0 typed draws it {square_again:?}", tip.field);
        assert!(
            same(size(given_up), size(drawn_laid)) && near(given_up.min.x, drawn_laid.min.x),
            "{}: Esc left the copy at {given_up:?}, it lay at {drawn_laid:?}",
            tip.field
        );
    }
}
