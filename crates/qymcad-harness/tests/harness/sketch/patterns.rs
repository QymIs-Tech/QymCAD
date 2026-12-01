//! THE PATTERNS OF A SKETCH taken with a selection made before them: a side of a
//! rectangle selected brings the whole rectangle, and a point selected with the shapes for the circular pattern is its
//! centre, not a shape repeated. A pattern taken again opens on the counts and steps its last use laid.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, FieldKey, code};

use super::{line_ends, open_sketch};
use crate::{shown_number, start};

/// The points of the open sketch.
fn points(driver: &mut Driver) -> Vec<Point2> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| read.doc().sketch(sketch).map(|held| held.points.iter().map(|p| p.at).collect()))
        .expect("the program runs")
        .unwrap_or_default()
}

/// A value typed into a field of the pattern in hand.
struct Typed {
    field: &'static str,
    text: &'static str,
}

/// The values typed into the box of the pattern in hand, then Enter.
fn lay(driver: &mut Driver, values: &[Typed]) {
    for typed in values {
        let key = FieldKey::new(typed.field).expect("a field code");
        driver.type_field(&key, typed.text).expect("the value typed");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
}

/// A SIDE SELECTED BRINGS ITS RECTANGLE: the bottom of the 40 x 30 rectangle selected with nothing in hand, the linear
/// pattern taken, two copies 60 apart along X laid by Enter - the whole rectangle is copied, eight lines.
#[test]
fn a_side_of_a_rectangle_selected_patterns_the_whole_rectangle() {
    let mut driver = start("pattern-whole-figure");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom selected");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    lay(
        &mut driver,
        &[
            Typed { field: "count", text: "2" },
            Typed { field: "step-x", text: "60" },
            Typed { field: "step-y", text: "0" },
        ],
    );
    let lines = line_ends(&mut driver);
    driver.quit();
    let copied = lines.iter().filter(|[a, b]| a.x >= 59.999 && b.x >= 59.999).count();
    assert!(lines.len() == 8 && copied == 4, "the rectangle is not copied whole 60 along: {lines:?}");
}

/// A POINT SELECTED IS THE CENTRE OF A CIRCULAR PATTERN: the bottom of the rectangle and its corner (40, 30) selected,
/// the circular pattern taken, two copies over 360 deg laid by Enter - the rectangle turned half round about that corner
/// stands from (40, 30) to (80, 60), and the corner is no shape repeated.
#[test]
fn a_point_selected_with_the_shapes_is_the_centre_of_a_circular_pattern() {
    let mut driver = start("pattern-centre-selected");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom selected");
    let corner = driver.aim(&Aim::Sheet(Point2 { x: 40.0, y: 30.0 })).expect("on screen");
    driver.click_holding(corner, egui::Modifiers::SHIFT).expect("the corner added");
    let tool = driver.tool("sketch", code!("pattern-circular")).expect("the circular pattern");
    driver.take(&tool).expect("taken");
    lay(&mut driver, &[Typed { field: "count", text: "2" }, Typed { field: "total-angle", text: "360" }]);
    let (lines, at) = (line_ends(&mut driver), points(&mut driver));
    driver.quit();
    let far = at.iter().any(|p| (p.x - 80.0).abs() < 1e-6 && (p.y - 60.0).abs() < 1e-6);
    assert!(lines.len() == 8 && far, "no rectangle turned about (40, 30) to (80, 60): {lines:?}");
}

/// A PATTERN TAKEN AGAIN OPENS ON WHAT ITS LAST USE LAID: the released pattern kept its counts and steps in the settings
/// of the tool. Four copies 60 apart along X laid, the bottom selected again and the linear pattern taken - its box
/// shows 4 copies, 60 along X and 0 along Y; five copies over 180 deg laid by the circular pattern, it opens again on 5
/// and 180. The count typed is not 2, the number the hidden second direction opens on under the same caption. Red
/// before: they opened on 3 copies 20 along X and on 3 copies over 360 deg every time.
#[test]
fn a_pattern_taken_again_opens_on_the_counts_and_steps_it_laid() {
    let mut driver = start("pattern-kept");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let bottom = Aim::Sheet(Point2 { x: 20.0, y: 0.0 });
    let linear = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    let circular = driver.tool("sketch", code!("pattern-circular")).expect("the circular pattern");
    driver.click_aim(&bottom).expect("the bottom selected");
    driver.take(&linear).expect("taken");
    lay(
        &mut driver,
        &[
            Typed { field: "count", text: "4" },
            Typed { field: "step-x", text: "60" },
            Typed { field: "step-y", text: "0" },
        ],
    );
    driver.click_aim(&bottom).expect("the bottom selected again");
    driver.take(&linear).expect("taken again");
    let along = shown(&mut driver, &["count", "step-x", "step-y"]);
    driver.click_aim(&bottom).expect("the bottom selected for the circular pattern");
    driver.take(&circular).expect("the circular pattern taken");
    lay(&mut driver, &[Typed { field: "count", text: "5" }, Typed { field: "total-angle", text: "180" }]);
    driver.click_aim(&bottom).expect("the bottom selected again");
    driver.take(&circular).expect("the circular pattern taken again");
    let around = shown(&mut driver, &["count", "total-angle"]);
    driver.quit();
    assert_eq!(along, [Some(4.0), Some(60.0), Some(0.0)], "the copies, X and Y the linear pattern opens on again");
    assert_eq!(around, [Some(5.0), Some(180.0)], "the copies and the angle the circular pattern opens on again");
}

/// The numbers the box of the tool in hand shows in the fields `fields`.
fn shown(driver: &mut Driver, fields: &[&str]) -> Vec<Option<f64>> {
    fields.iter().map(|field| shown_number(driver, &FieldKey::new(field).expect("a field code"))).collect()
}

/// A COPY OF A RECTANGLE A PATTERN LAID REOPENS THE PATTERN: the rectangle copied once 60 along X, the bottom of the
/// copy double-clicked with nothing in hand - the linear pattern is in hand, not the rectangle's box. The released
/// sketch asked the pattern before the shape (`sketching.rs`). Reported behaviour: the copy opened the box of its
/// rectangle, and the pattern could not be reopened from it.
#[test]
fn a_copy_of_a_rectangle_a_pattern_laid_reopens_the_pattern() {
    let mut driver = start("pattern-copy-reopens");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom selected");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    lay(
        &mut driver,
        &[
            Typed { field: "count", text: "2" },
            Typed { field: "step-x", text: "60" },
            Typed { field: "step-y", text: "0" },
        ],
    );
    driver.put_down().expect("put down");
    driver.escape().expect("the selection let go");
    let copy = driver.aim(&Aim::Sheet(Point2 { x: 80.0, y: 0.0 })).expect("the copy on screen");
    driver.double_click(copy).expect("the copy double-clicked");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.quit();
    assert_eq!(in_hand.as_deref(), Some("pattern-linear"), "the tool the copy reopens");
}

/// THE BOX OF A NEW PATTERN NAMES ITS NUMBERS: the bottom of the rectangle selected and the linear pattern taken, the
/// box offers a "Driver" beside the copies and a "ref." for them; "kk" typed as the name of the copies and Enter, the
/// number of copies of the pattern is named "kk". The released box held the name cells of every value before the item
/// was laid (`item_field_name`). Reported behaviour: the box of a pattern held the numbers alone, no driver, no
/// reference.
#[test]
fn the_box_of_a_new_pattern_names_its_numbers() {
    let mut driver = start("pattern-named");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom selected");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    let reference = driver.say(qymcad_phrase::key!("sk-ref-short"));
    let references = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| qymcad_harness::words_of(node) == Some(reference.as_str()))
        .count();
    driver.name_field(&FieldKey::new("count").expect("a field"), "kk").expect("the copies named");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let named = driver
        .harness()
        .read(|read| {
            read.doc()
                .names()
                .all()
                .any(|named| named.name.as_str() == "kk" && matches!(named.key, qymcad_doc::ValueKey::SketchItem(_)))
        })
        .unwrap_or(false);
    driver.quit();
    assert!(references >= 3, "the box of a new pattern shows {references} \"ref.\", one for each number in sight");
    assert!(named, "the copies of the pattern are named kk");
}

/// THE FIRST ESC LETS THE PICKS OF A PATTERN GO, THE NEXT PUTS IT DOWN, as every tool steps back: the rectangle taken
/// whole by the linear pattern and its copies seen, one Esc - the pattern in hand with nothing picked and no copy
/// shown, the next Esc - nothing in hand and no copy laid. Reported behaviour: Esc let go of one pick at a time, a
/// pattern of ten curves took twelve presses.
#[test]
fn the_first_esc_lets_the_picks_of_a_pattern_go_the_next_puts_it_down() {
    let mut driver = start("pattern-one-esc");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom selected");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    driver.escape().expect("the first Esc");
    driver.settle().expect("settled");
    let picks = driver.values_held();
    driver.escape().expect("the second Esc");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().is_some();
    let lines = line_ends(&mut driver).len();
    driver.quit();
    assert_eq!(picks, Some(0), "after the first Esc the pattern holds no pick and stays in hand");
    assert!(!in_hand, "the second Esc puts the pattern down");
    assert_eq!(lines, 4, "no copy stays after Esc");
}

/// A COPY A PATTERN LAID REOPENS THE PATTERN WITH A TOOL IN HAND, as the released sketch asked the pattern whatever
/// stood in hand but a drawing tool: the rectangle copied once 60 along X, the mirror taken, the bottom of the copy
/// double-clicked - the linear pattern is in hand. Reported behaviour: a double click on a pattern did not open it.
#[test]
fn a_copy_a_pattern_laid_reopens_the_pattern_with_a_tool_in_hand() {
    let mut driver = start("pattern-copy-reopens-in-hand");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom selected");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    lay(
        &mut driver,
        &[
            Typed { field: "count", text: "2" },
            Typed { field: "step-x", text: "60" },
            Typed { field: "step-y", text: "0" },
        ],
    );
    driver.put_down().expect("put down");
    driver.escape().expect("the selection let go");
    let mirror = driver.tool("sketch", code!("mirror")).expect("the mirror");
    driver.take(&mirror).expect("the mirror taken");
    let copy = driver.aim(&Aim::Sheet(Point2 { x: 80.0, y: 0.0 })).expect("the copy on screen");
    driver.double_click(copy).expect("the copy double-clicked");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.quit();
    assert_eq!(in_hand.as_deref(), Some("pattern-linear"), "the tool the copy reopens");
}

/// THE COPIES OF A PATTERN KEEP THE SIZE OF THEIR SOURCE: a circle drawn 10 across and 24 typed for its diameter,
/// copied twice 30 along X, then the size caption of the source (the leftmost) double-clicked and 16 typed - every
/// circle of the pattern takes that size, the copies with their source. Reported behaviour: the copies were curves of
/// their own, each with a size of its own, and a radius changed on the source changed the source alone.
#[test]
fn the_copies_of_a_pattern_keep_the_size_of_their_source() {
    let mut driver = start("pattern-copies-linked");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let circle = driver.tool("sketch", code!("circle")).expect("the circle tool");
    driver.take(&circle).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 30.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 30.0 })).expect("the rim");
    driver.type_field(&FieldKey::of(code!("diameter")), "24").expect("the diameter typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    driver.click_aim(&Aim::OnCurve(Point2 { x: 0.0, y: 40.0 })).expect("the circle selected");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    lay(
        &mut driver,
        &[
            Typed { field: "count", text: "3" },
            Typed { field: "step-x", text: "30" },
            Typed { field: "step-y", text: "0" },
        ],
    );
    driver.put_down().expect("put down");
    driver.escape().expect("the selection let go");
    let caption = driver
        .harness()
        .laid_over()
        .into_iter()
        .filter_map(|element| match (element.role, element.shape) {
            (qymcad_pick::ElementRole::Dimension(_), qymcad_pick::HitShape::Label(label)) => Some(label.centre),
            (_, _) => None,
        })
        .min_by(|a, b| a.x.total_cmp(&b.x))
        .expect("a size caption");
    driver.double_click(qymcad_ui::pos_of(caption)).expect("the caption double-clicked");
    driver.settle().expect("settled");
    let typed = driver.type_field(&FieldKey::of(code!("value")), "16");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let radii: Vec<f64> = driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map(|held| {
                held.entities
                    .iter()
                    .filter(|e| matches!(e.kind, qymcad_doc::EntityKind::Circle { .. }))
                    .map(|e| held.radius_of(e).map_or(f64::NAN, |r| r.mm))
                    .collect()
            })
        })
        .flatten()
        .unwrap_or_default();
    let told: Vec<String> = driver.harness().told().iter().rev().take(6).map(|t| t.words.clone()).collect();
    driver.quit();
    assert!(
        typed.is_ok()
            && radii.len() == 3
            && radii.iter().all(|r| (r - 16.0).abs() < 1e-6 || (r - 8.0).abs() < 1e-6)
            && radii.windows(2).all(|pair| (pair[0] - pair[1]).abs() < 1e-6),
        "typed {typed:?}; the circles stand at radii {radii:?}; told {told:?}"
    );
}

/// THE SOURCE OF A PATTERN REOPENS ITS OWN SHAPE, THE MENU THE PATTERN: the rectangle copied once 60 along X, the
/// bottom of the rectangle itself double-clicked with nothing in hand - the rectangle's own box is in hand, its sizes
/// open to be typed; the bottom clicked with the right button and Edit pattern chosen - the linear pattern is in hand
/// on its record, its box on the step it laid. Reported behaviour: the double click on the source opened the pattern,
/// and the rectangle could not be reached to be sized.
#[test]
fn the_source_of_a_pattern_reopens_its_own_shape_and_the_menu_the_pattern() {
    let mut driver = start("pattern-source-reopens");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom selected");
    let tool = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&tool).expect("taken");
    lay(
        &mut driver,
        &[
            Typed { field: "count", text: "2" },
            Typed { field: "step-x", text: "60" },
            Typed { field: "step-y", text: "0" },
        ],
    );
    driver.put_down().expect("put down");
    driver.escape().expect("the selection let go");
    let source = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the source on screen");
    driver.double_click(source).expect("the source double-clicked");
    driver.settle().expect("settled");
    let by_double = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.put_down().expect("put down");
    driver.escape().expect("the selection let go");
    driver.click_with(source, qymcad_harness::Button::Secondary).expect("the right button on the source");
    driver.menu(&[qymcad_phrase::key!("sk-edit-pattern")]).expect("Edit pattern");
    driver.settle().expect("settled");
    let by_menu = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    let step = shown(&mut driver, &["step-x"]);
    driver.quit();
    assert_eq!(by_double.as_deref(), Some("rect"), "the tool the double click on the source reopens");
    assert_eq!(by_menu.as_deref(), Some("pattern-linear"), "the tool Edit pattern reopens");
    assert_eq!(step, vec![Some(60.0)], "the step the reopened pattern shows");
}

/// THE COPY A MIRROR LAID REOPENS THE MIRROR: the rectangle reflected about its left side, the linear pattern taken
/// and a copy (40 to the left) double-clicked - the mirror is in hand on its record with the rectangle in what it
/// reflects, awaiting its axis; the bottom clicked lays the copies anew below it in place of the old, as many lines as
/// before, and the mirror is let go. Reported behaviour: a double click on a mirror did not open it.
#[test]
fn the_copy_a_mirror_laid_reopens_the_mirror() {
    let mut driver = start("mirror-copy-reopens");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 15.0 })).expect("the rectangle selected");
    let mirror = driver.tool("sketch", code!("mirror")).expect("the mirror");
    driver.take(&mirror).expect("the mirror taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 15.0 })).expect("the left side clicked");
    driver.settle().expect("settled");
    let laid = line_ends(&mut driver).len();
    let pattern = driver.tool("sketch", code!("pattern-linear")).expect("the linear pattern");
    driver.take(&pattern).expect("the linear pattern taken");
    let copy = driver.aim(&Aim::Sheet(Point2 { x: -40.0, y: 15.0 })).expect("the copy on screen");
    driver.double_click(copy).expect("the copy double-clicked");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    let reopened = driver
        .harness()
        .held(|held| matches!(held.state.editing, qymcad_tool::Editing::SketchItem(qymcad_doc::AnyId::Pattern(_))))
        .unwrap_or(false)
        && driver.values_held() == Some(4);
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the bottom clicked");
    driver.settle().expect("settled");
    let after = line_ends(&mut driver);
    let below = after.iter().filter(|ends| ends.iter().all(|end| end.y < -1e-6 || end.y.abs() < 1e-6)).count();
    let left = after.iter().filter(|ends| ends.iter().any(|end| end.x < -1e-6)).count();
    let in_hand_after = driver.tool_in_hand().is_some();
    driver.quit();
    assert_eq!(laid, 8, "the rectangle and its image: {laid} lines");
    assert_eq!(in_hand.as_deref(), Some("mirror"), "the tool the copy of a mirror reopens");
    assert!(reopened, "the mirror reopened without its record or the four sides it reflects");
    assert!(
        after.len() == laid && left == 0 && below >= 4,
        "the mirror laid anew below: {} lines, {left} left of the rectangle, {below} below it",
        after.len()
    );
    assert!(!in_hand_after, "the mirror reopened stays in hand after it is laid anew");
}

/// THE PATTERNS OF A RELEASED FILE HOLD THEIR COPIES: the example QymBoxPc-Case opened, each pattern of its sketches,
/// laid by the released program with no images kept, holds its copies by the images found where they stand, so the
/// copies follow their source as a pattern laid here does. Reported behaviour: an edit of the source of a pattern left
/// its copies where they were.
#[test]
fn the_patterns_of_a_released_file_hold_their_copies() {
    let mut driver = start("patterns-released-held");
    let path = crate::tree_released::example(&driver, "QymBoxPc-Case.qcad");
    driver.open(&path).expect("the example opens");
    driver.settle().expect("the example is read");
    let counts: Vec<String> = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.sketches()
                .iter()
                .flat_map(|s| s.patterns.iter())
                .filter(|p| !p.copies.is_empty() && !matches!(p.kind, qymcad_doc::PatternKind::Mirror(_)))
                .map(|p| format!("{} copies, {} images", p.copies.len(), p.images.len()))
                .collect()
        })
        .unwrap_or_default();
    driver.quit();
    assert!(
        !counts.is_empty() && counts.iter().all(|c| !c.ends_with(" 0 images")),
        "the patterns of the example: {counts:?}"
    );
}
