//! THE OFFSET OF CURVES: a copy made is one step, the tool stays for the next curves and what was offset leaves the
//! selection, its side let go.

use qymcad_doc::EntityKind;
use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_tool::{Aim, FieldKey, code};

use super::open_sketch;
use crate::start;

/// The circle of radius 10 selected before the tool, its outer side clicked, 3 typed and Enter: two circles, nothing
/// selected, nothing held by the tool, the offset still in hand.
#[test]
fn an_offset_made_leaves_nothing_selected_and_the_tool_in_hand() {
    let mut driver = start("offset-made");
    Fixture::CircleInSketch.build(&mut driver).expect("a circle");
    driver.select(&[Aim::Sheet(Point2 { x: 10.0, y: 0.0 })]).expect("the circle selected");
    let tool = driver.tool("sketch", code!("offset")).expect("offset");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("its outer side");
    driver.type_field(&FieldKey::of(code!("distance")), "3").expect("the distance typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let circles = driver
        .harness()
        .read(|read| {
            read.doc()
                .sketch(sketch)
                .map(|held| held.entities.iter().filter(|e| matches!(e.kind, EntityKind::Circle { .. })).count())
        })
        .flatten()
        .expect("the program runs");
    let picked = driver.harness().read(|read| read.selection().items().len()).expect("the program runs");
    let held = driver.harness().held(|tool| tool.state.slots.values().map(|fill| fill.values.len()).sum::<usize>());
    assert_eq!(circles, 2, "no copy of the circle");
    assert_eq!(picked, 0, "the offset left {picked} items selected");
    assert_eq!(held, Some(0), "the offset still holds what it offset, or the tool is put down");
    driver.quit();
}

/// What an offset named is laid on: the curves selected, the side clicked and the distance typed.
struct OffsetOf {
    /// The shape drawn first.
    shape: Offsets,
    /// The distance typed.
    distance: &'static str,
}

/// A shape an offset is laid on.
#[derive(Clone, Copy, Debug)]
enum Offsets {
    /// A square of four lines, offset inward: a dimension to the point of each copied line, line to line at the joints.
    Square,
    /// A slot, offset outward: its lines, its arcs and the joints between a line and an arc.
    Slot,
    /// The arc of the fixture, offset outward, its free ends.
    Arc,
    /// The spline of the fixture: one offset record keeping one distance.
    Spline,
}

/// The program with an offset in hand, its side clicked, and how many dimensions the sketch held before the offset was
/// taken.
struct InHand {
    driver: qymcad_harness::Driver,
    held: usize,
}

/// The program with `shape` drawn and selected and the offset in hand, its side clicked.
fn offset_in_hand(shape: Offsets) -> InHand {
    let mut driver = start(&format!("offset-named-{shape:?}"));
    let side = match shape {
        Offsets::Square => {
            Fixture::LineInSketch.build(&mut driver).expect("a sketch");
            let square = [
                Point2 { x: 0.0, y: 10.0 },
                Point2 { x: 40.0, y: 10.0 },
                Point2 { x: 40.0, y: 40.0 },
                Point2 { x: 0.0, y: 40.0 },
                Point2 { x: 0.0, y: 10.0 },
            ];
            super::chain(&mut driver, &square);
            let sides: Vec<Aim> = square.windows(2).map(|ends| Aim::OnCurve(ends[0].lerp(ends[1], 0.5))).collect();
            driver.select(&sides).expect("the four sides selected");
            Point2 { x: 20.0, y: 25.0 }
        }
        Offsets::Slot => {
            Fixture::LineInSketch.build(&mut driver).expect("a sketch");
            let tool = driver.tool("sketch", code!("slot")).expect("the slot tool");
            driver.take(&tool).expect("taken");
            for at in [Point2 { x: 10.0, y: 55.0 }, Point2 { x: 50.0, y: 55.0 }, Point2 { x: 30.0, y: 60.0 }] {
                driver.click_aim(&Aim::Sheet(at)).expect("a click of the slot");
            }
            driver.put_down().expect("put down");
            let curves = [
                Point2 { x: 30.0, y: 60.0 },
                Point2 { x: 30.0, y: 50.0 },
                Point2 { x: 5.0, y: 55.0 },
                Point2 { x: 55.0, y: 55.0 },
            ];
            driver.select(&curves.map(Aim::OnCurve)).expect("the slot selected");
            Point2 { x: 30.0, y: 70.0 }
        }
        Offsets::Arc => {
            Fixture::ArcInSketch.build(&mut driver).expect("an arc in a sketch");
            let on = 20.0 * std::f64::consts::FRAC_1_SQRT_2;
            driver.select(&[Aim::OnCurve(Point2 { x: on, y: on })]).expect("the arc selected");
            Point2 { x: 25.0, y: 25.0 }
        }
        Offsets::Spline => {
            Fixture::SplineInSketch.build(&mut driver).expect("a spline in a sketch");
            driver.select(&[Aim::OnCurve(Point2 { x: 15.0, y: -5.0 })]).expect("the spline selected");
            Point2 { x: 0.0, y: 20.0 }
        }
    };
    let held = super::dimension_inputs(&mut driver).len();
    let tool = driver.tool("sketch", code!("offset")).expect("offset");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(side)).expect("its side");
    InHand { driver, held }
}

/// THE DISTANCE OF AN OFFSET NAMED NAMES THE FIRST DIMENSION IT LAYS AND THE OTHERS READ IT, as the released box of an
/// offset named what its one distance laid (`name_what_was_laid`: every dimension laid with the value): a square
/// offset inward, a slot and an arc offset outward and a spline, the distance typed and "d" in its name row, then
/// Enter: the document names one value "d" on a dimension holding the distance, every other dimension laid reads "d",
/// in one step. Red before: the distance had no name row; then the slot and the arc were refused, their distances laid
/// line to arc.
#[test]
fn the_distance_of_an_offset_named_names_the_first_dimension_and_the_others_read_it() {
    let distance = FieldKey::of(code!("distance"));
    let rows = [
        OffsetOf { shape: Offsets::Square, distance: "2" },
        OffsetOf { shape: Offsets::Slot, distance: "2" },
        OffsetOf { shape: Offsets::Arc, distance: "2" },
        OffsetOf { shape: Offsets::Spline, distance: "3" },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let InHand { mut driver, held } = offset_in_hand(row.shape);
        driver.type_field(&distance, row.distance).expect("the distance typed");
        let name_row = driver.name_field(&distance, "d");
        let before = crate::undo_steps(&driver);
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let steps = crate::undo_steps(&driver);
        let laid: Vec<String> = super::dimension_inputs(&mut driver).into_iter().skip(held).collect();
        let names = crate::value_names(&driver);
        let on = super::named_input(&driver, "d");
        driver.quit();
        let reading = laid.iter().filter(|input| *input == "d").count();
        let right = name_row.is_ok()
            && names == ["d"]
            && on.as_deref() == Some(row.distance)
            && reading + 1 == laid.len()
            && steps == before + 1;
        if !right {
            let shape = row.shape;
            faults.push(format!(
                "{shape:?}: row {name_row:?}, names {names:?} on {on:?}, laid {laid:?}, steps {before} -> {steps}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN OFFSET LAYS NO DIMENSION BEFORE ENTER: a square offset inward, its side clicked and its distance typed - the
/// sketch holds the dimensions it held before; Enter lays the eight of the copy. As the released offset drew polylines
/// only while it was set up (`offset_preview`). Reported behaviour: the offset laid a heap of dimensions while it was
/// being set up.
#[test]
fn an_offset_lays_no_dimension_before_enter() {
    let InHand { mut driver, held } = offset_in_hand(Offsets::Square);
    driver.type_field(&FieldKey::of(code!("distance")), "2").expect("the distance typed");
    driver.settle().expect("settled");
    let before = super::dimension_inputs(&mut driver).len() - held;
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after = super::dimension_inputs(&mut driver).len() - held;
    driver.quit();
    assert_eq!(before, 0, "dimensions laid before Enter");
    assert_eq!(after, 8, "dimensions laid by Enter");
}

/// The figure of the band of an offset: the bottom, two uprights, two slopes, the top - 60 x 30, slopes of 15.
const BANDED: [Point2; 7] = [
    Point2 { x: 0.0, y: 0.0 },
    Point2 { x: 60.0, y: 0.0 },
    Point2 { x: 60.0, y: 15.0 },
    Point2 { x: 45.0, y: 30.0 },
    Point2 { x: 15.0, y: 30.0 },
    Point2 { x: 0.0, y: 15.0 },
    Point2 { x: 0.0, y: 0.0 },
];

/// THE BAND BETWEEN A CONTOUR AND ITS OFFSET CLOSED TO THE BOTTOM IS A CONTOUR OF ITS OWN: the figure of the bottom,
/// two uprights, two slopes and the top, offset 6 inward on all sides, the copy of the bottom deleted, the ends of the
/// copy closed by lines of 6 down onto the bottom - the sketch holds two closed contours, the band and the middle, and
/// a click in the band extruded 10 grows the band alone, not the whole figure. Reported behaviour: the band could not
/// be picked, only the whole figure.
#[test]
fn the_band_between_a_contour_and_its_offset_closed_to_the_bottom_is_a_contour_of_its_own() {
    let mut driver = start("offset-band-closed");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    crate::part_profile::sketch(&mut driver, crate::part_profile::PLANE_XY, |driver| {
        super::chain(driver, &BANDED);
        let sides: Vec<Aim> = BANDED.windows(2).map(|ends| Aim::OnCurve(ends[0].lerp(ends[1], 0.5))).collect();
        driver.select(&sides).expect("the six sides selected");
        let tool = driver.tool("sketch", code!("offset")).expect("offset");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 30.0, y: 12.0 })).expect("its side, inward");
        driver.type_field(&FieldKey::of(code!("distance")), "6").expect("the distance typed");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        driver.put_down().expect("put down");
        // clear of the label of the offset's distance, which stands at the middle of the copy
        driver.select(&[Aim::OnCurve(Point2 { x: 45.0, y: 6.0 })]).expect("the copy of the bottom selected");
        driver.key(egui::Key::Delete).expect("Delete");
        driver.settle().expect("settled");
        super::chain(driver, &[Point2 { x: 6.0, y: 6.0 }, Point2 { x: 6.0, y: 0.0 }]);
        super::chain(driver, &[Point2 { x: 54.0, y: 6.0 }, Point2 { x: 54.0, y: 0.0 }]);
    });
    let sketch = *crate::part_profile::sketches(&driver).last().expect("the sketch");
    let closed = driver
        .harness()
        .read(|read| {
            let qymcad_doc::AnyId::Sketch(id) = sketch else { return None };
            let held = read.doc().sketch(id)?;
            Some(held.contours.iter().filter(|c| c.closure == qymcad_doc::ContourClosure::Closed).count())
        })
        .flatten();
    // the band clicked for an extrusion of 10: the band alone grows, not the whole figure (1575 mm^2, 15750 mm^3)
    driver.clear_selection().expect("nothing selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Space(qymcad_math::Point3 { x: 3.0, y: 10.0, z: 0.0 })).expect("the band clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("length")), "10").expect("the length typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let volume = crate::part_extent::solid_volume(&mut driver);
    driver.quit();
    assert_eq!(closed, Some(2), "closed contours of the sketch: the band and the middle");
    assert!(volume.is_some_and(|v| v > 1000.0 && v < 0.6 * 15750.0), "the band extruded 10 holds {volume:?} mm^3");
}

/// THE BAND OF 2 OF AN OFFSET OF FIVE SIDES IS PICKED IN THE VIEW: the figure of the band offset 2 inward on its
/// uprights, slopes and top, not its bottom - the copy's ends land on the bottom; a click in the middle of the band of
/// 2 at the view's own scale extrudes the band alone, 10 high: less than the whole figure (15750 mm^3).
#[test]
fn the_band_of_2_of_an_offset_of_five_sides_is_picked_in_the_view() {
    let mut driver = start("offset-band-of-2");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    crate::part_profile::sketch(&mut driver, crate::part_profile::PLANE_XY, |driver| {
        super::chain(driver, &BANDED);
        let sides: Vec<Aim> = BANDED.windows(2).skip(1).map(|ends| Aim::OnCurve(ends[0].lerp(ends[1], 0.5))).collect();
        driver.select(&sides).expect("the five sides selected");
        let tool = driver.tool("sketch", code!("offset")).expect("offset");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 30.0, y: 12.0 })).expect("its side, inward");
        driver.type_field(&FieldKey::of(code!("distance")), "2").expect("the distance typed");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        driver.put_down().expect("put down");
    });
    driver.clear_selection().expect("nothing selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Space(qymcad_math::Point3 { x: 1.0, y: 7.0, z: 0.0 })).expect("the band clicked");
    driver.settle().expect("settled");
    driver.type_field(&FieldKey::of(code!("length")), "10").expect("the length typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let volume = crate::part_extent::solid_volume(&mut driver);
    driver.quit();
    assert!(volume.is_some_and(|v| v > 1000.0 && v < 0.6 * 15750.0), "the band extruded 10 holds {volume:?} mm^3");
}
