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

/// How a person comes to "Lay part" from the row of a part in the plan.
#[derive(Clone, Copy, Debug)]
enum FromRow {
    /// By a double click on it.
    Opened,
    /// By the entry of its menu.
    Menu,
}

/// THE ROW OF A PART LEADS TO WHERE IT STANDS: of two blocks brought in, the row of the second double-clicked, or "Lay
/// part" of its menu pressed - the tool stands in hand with that part, its field of X the middle of its copy; 15 more
/// typed and Enter moves it alone, as one step. Reported behaviour: a part had no fields of its own, the shifts and the
/// turn moved the whole setup.
#[test]
fn the_row_of_a_part_in_the_plan_opens_the_fields_of_its_place() {
    for from in [FromRow::Opened, FromRow::Menu] {
        let mut driver = crate::start("machining-lay-from-row");
        let _tops = crate::machining::two_blocks_brought_in(&mut driver);
        driver.clear_selection().expect("nothing selected");
        let row = crate::machining::part_rows(&driver)[1].clone();
        match from {
            FromRow::Opened => {
                let at = driver.lowest_widget(&row).expect("the row of the second part");
                driver.double_click(at.center()).expect("the row double-clicked");
                driver.settle().expect("settled");
            }
            FromRow::Menu => crate::of_the_row(&mut driver, &row, qymcad_phrase::key!("cam-lay-part")),
        }
        let middles = |driver: &Driver| -> Vec<f64> {
            crate::machining::cam_section(driver).parts().map(|entry| entry.part.middle().x).collect()
        };
        let before = middles(&driver);
        let steps = driver.undo_steps().expect("the steps");
        let tool = driver.tool_in_hand().map(|tool| tool.tool.as_str().to_owned());
        let stands = shown(&mut driver, "move-x");
        driver.type_field(&FieldKey::of(code!("move-x")), &format!("{}", before[1] + 15.0)).expect("X typed");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let after = middles(&driver);
        let made = driver.undo_steps().expect("the steps") - steps;
        driver.quit();
        assert_eq!(tool.as_deref(), Some("lay-part"), "{from:?}: the row does not take the tool");
        // the fields show three decimals
        assert!((stands - before[1]).abs() <= 1e-3, "{from:?}: X shows {stands}, the part stands at {}", before[1]);
        let moved = (after[1] - before[1] - 15.0).abs() < 1e-3 && (after[0] - before[0]).abs() < 1e-9;
        assert!(moved, "{from:?}: the parts stand at {after:?} after {before:?}");
        assert_eq!(made, 1, "{from:?}: not one step");
    }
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

/// A face of the block clicked with its copy held: a point of it, the turns it gives and the size of the block laid on
/// it.
struct Down {
    face: qymcad_math::Point3,
    turn_x: f64,
    turn_y: f64,
    size: qymcad_math::Vec3,
}

/// "Lay part" in hand with the copy of the block clicked on its top.
fn block_held(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::BlockInMachining.build(&mut driver).expect("the block brought in");
    driver.clear_selection().expect("nothing selected");
    driver.run_named(qymcad::harness::MACHINING, code!("lay-part")).expect("the tool taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(BLOCK.on_top(Point2 { x: 10.0, y: 8.0 }))).expect("the copy clicked");
    driver.settle().expect("settled");
    driver
}

/// A FACE OF THE COPY HELD CLICKED LAYS THE COPY ON IT, from the click: the copy of the block held by "Lay part", then
/// a point of its right side, of its front or of its top clicked - the fields of the turns about X and Y say how it is
/// tipped, before Enter the view draws it lying on that face as low as it lay, Enter keeps it so. Clicked again on the
/// face it lies on, it stays.
#[test]
fn a_face_of_the_copy_held_by_lay_part_clicked_lays_it_on_that_face() {
    use qymcad_math::{Box3, Point3, Vec3};
    let rows = [
        Down {
            face: Point3 { x: BLOCK.width, y: 26.0, z: 2.0 },
            turn_x: 0.0,
            turn_y: 90.0,
            size: Vec3 { x: BLOCK.height, y: BLOCK.depth, z: BLOCK.width },
        },
        Down {
            face: Point3 { x: 4.0, y: 0.0, z: 2.0 },
            turn_x: 90.0,
            turn_y: 0.0,
            size: Vec3 { x: BLOCK.width, y: BLOCK.height, z: BLOCK.depth },
        },
        Down {
            face: BLOCK.on_top(Point2 { x: 36.0, y: 26.0 }),
            turn_x: 180.0,
            turn_y: 0.0,
            size: Vec3 { x: BLOCK.width, y: BLOCK.depth, z: BLOCK.height },
        },
    ];
    let near = |a: f64, b: f64| (a - b).abs() <= qymcad_math::tol::WELD.mm;
    for Down { face, turn_x, turn_y, size } in rows {
        let mut driver = block_held("machining-lay-on-face");
        let before = crate::machining::the_copy(&mut driver);
        let steps = driver.undo_steps().expect("the steps");
        driver.click_aim(&Aim::Face(face)).expect("the face clicked");
        driver.settle().expect("settled");
        let x = shown(&mut driver, "turn-x");
        let y = shown(&mut driver, "turn-y");
        let preview = crate::machining::the_copy(&mut driver);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let laid = copy_box(&driver);
        let after = driver.undo_steps().expect("the steps");
        driver.quit();
        // the fields show three decimals
        let told = (x - turn_x).abs() <= 1e-3 && (y - turn_y).abs() <= 1e-3;
        assert!(told, "{face:?}: the fields show turns {x} and {y}, not {turn_x} and {turn_y}");
        let as_wide = |span: qymcad_math::Span3| {
            let off = Box3::Spanned(span).size() - size;
            near(off.x, 0.0) && near(off.y, 0.0) && near(off.z, 0.0) && near(span.min.z, before.min.z)
        };
        assert!(as_wide(preview), "{face:?}: before Enter the copy is drawn {preview:?}, not {size:?} on the table");
        assert!(as_wide(laid), "{face:?}: Enter laid it {laid:?}, not {size:?} on the table");
        assert_eq!(after, steps + 1, "{face:?}: not one step");
    }
}

/// A ROUND FACE OF THE COPY HELD LAYS NOTHING AND SAYS SO: the copy of a shaft held by "Lay part", its side
/// clicked - the words that the face is not flat, the copy as it lay.
#[test]
fn a_face_not_flat_clicked_with_the_copy_held_is_refused_in_words() {
    let mut driver = crate::start("machining-lay-on-round");
    Fixture::BlockAndShaftInAssembly.build(&mut driver).expect("the block and the shaft");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    // the shaft 20 across and 10 high about (70, 20)
    let shaft = Aim::Face(qymcad_math::Point3 { x: 70.0, y: 20.0, z: 10.0 });
    qymcad_harness::bring_in_at(&mut driver, &shaft).expect("the shaft brought in");
    let before = crate::machining::the_copy(&mut driver);
    driver.run_named(qymcad::harness::MACHINING, code!("lay-part")).expect("the tool taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(qymcad_math::Point3 { x: 74.0, y: 24.0, z: 10.0 })).expect("the copy clicked");
    driver.settle().expect("settled");
    let said = driver.harness().told_count();
    // the side of the shaft the home view stands facing
    let at = std::f64::consts::FRAC_1_SQRT_2 * 10.0;
    let side = qymcad_math::Point3 { x: 70.0 + at, y: 20.0 - at, z: 3.0 };
    driver.click_aim(&Aim::Face(side)).expect("the side of the shaft clicked");
    driver.settle().expect("settled");
    let words = driver.say(qymcad_phrase::key!("cam-setup-face-not-flat"));
    let refused = driver.harness().words_since(said).contains(&words);
    let after = crate::machining::the_copy(&mut driver);
    driver.quit();
    assert!(refused, "a round face is not refused in words");
    assert!((after.max.z - before.max.z).abs() < 1e-6, "the copy is tipped by a round face: {after:?}");
}

/// THE BOX OF A WEDGE TIPPED OVER IS THE BOX OF THE WEDGE AS IT IS DRAWN, laid from the field and brought in again
/// after a change in the CAD alike: a right triangle 40 x 30 drawn on XZ and extruded 20, brought in, tipped 37 about
/// Y - the box the document keeps is the one the view draws; the wedge made 35 deep in the CAD and brought in again -
/// so still. A box larger than the part is a part hanging over the table, its stock too thick.
#[test]
fn the_box_of_a_wedge_tipped_over_is_the_box_drawn_and_brought_in_again_still() {
    use qymcad_harness::{extrude, lines, plane_xz, press_machining, sketch_on};
    let mut driver = crate::start("machining-lay-wedge");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    sketch_on(&mut driver, plane_xz()).expect("a sketch on the front plane");
    let corner = |x: f64, y: f64| Point2 { x, y };
    lines(&mut driver, &[corner(0.0, 0.0), corner(40.0, 0.0), corner(0.0, 30.0), corner(0.0, 0.0)])
        .expect("a triangle");
    driver.finish_open().expect("the sketch finished");
    extrude(&mut driver, 20.0).expect("the wedge");
    driver.settle().expect("settled");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    // the end of the wedge the home view stands facing: whichever way the front plane is extruded, the nearer one
    let view = driver.view().expect("the view");
    let bodies = view.scene.items().iter().filter(|item| item.body().is_some());
    let front =
        bodies.filter_map(qymcad_scene::SceneItem::full_bounds).map(|span| span.min.y).fold(f64::INFINITY, f64::min);
    let end = Aim::Face(qymcad_math::Point3 { x: 8.0, y: front, z: 6.0 });
    qymcad_harness::bring_in_at(&mut driver, &end).expect("the wedge brought in");
    driver.run_named(qymcad::harness::MACHINING, code!("lay-part")).expect("the tool taken");
    driver.settle().expect("settled");
    driver.click_aim(&end).expect("the copy clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("turn-y")), "37").expect("the tip typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing in hand");
    let kept = copy_box(&driver);
    let drawn = crate::machining::the_copy(&mut driver);
    press_machining(&mut driver).expect("the CAD worked in");
    let prism = driver.last_node(Some(qymcad_doc::FeatureCode::Prism)).expect("the extrusion");
    driver.open_row(prism).expect("the extrusion reopened");
    driver.type_field(&FieldKey::of(code!("length")), "35").expect("the length typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver).expect("the Machining worked in");
    crate::machining::press_part_entry(&mut driver, qymcad_phrase::key!("cam-reimport-hint"));
    driver.settle().expect("settled");
    let imports = crate::machining::cam_section(&driver).parts().next().map(|entry| entry.part.imports);
    let kept_again = copy_box(&driver);
    let drawn_again = crate::machining::the_copy(&mut driver);
    driver.quit();
    let same = |got, want| crate::machining::same_span(qymcad_harness::Against { got, want });
    assert!(same(kept, drawn), "tipped it is kept as {kept:?} and drawn as {drawn:?}");
    assert_eq!(imports, Some(2), "GUARD: the wedge is brought in again");
    assert!(same(kept_again, drawn_again), "brought in again it is kept as {kept_again:?}, drawn as {drawn_again:?}");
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
