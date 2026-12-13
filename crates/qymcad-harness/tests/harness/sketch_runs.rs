//! THE CURVES OF A SKETCH READ IN RUNS ([`qymcad_ops::sketch_runs`]) on sketches drawn from the click: every kind of
//! curve picked runs as its one curve on the plane its sketch stands on; a side of a rectangle, its contour, the sketch
//! whole and all of them run once as its four sides; a text runs as the loops of its letters; picks of nothing of a sketch, of two sketches
//! and of a construction aid are refused by their causes.

use qymcad_doc::{AnyId, Id, SketchRec};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_ops::{DerivedFacts, RunsRefused, SketchRead, SketchRuns, sketch_runs};
use qymcad_tool::{Aim, CurveKind, FieldKey, code};

/// The runs `picks` make, read against the document, the facts and the values as they stand.
fn runs_of(driver: &Driver, picks: &[AnyId]) -> Result<SketchRuns, RunsRefused> {
    driver
        .harness()
        .read(|read| {
            let facts = read.facts();
            let evaluation = &read.state().evaluation;
            sketch_runs(SketchRead { doc: read.doc(), facts: &facts, evaluation }, picks)
        })
        .expect("the program runs")
}

/// The curves of `sketch`, in the order it holds them.
fn curves_of(driver: &Driver, sketch: Id<SketchRec>) -> Vec<AnyId> {
    let read = |read: qymcad_session::SessionView<'_>| {
        read.doc().sketch(sketch).map(|held| held.entities.iter().map(|curve| AnyId::Entity(curve.id)).collect())
    };
    driver.harness().read(read).flatten().expect("the sketch")
}

/// Where `sketch` stands in the world, as the rebuild seated it.
fn plane_of(driver: &Driver, sketch: Id<SketchRec>) -> Option<qymcad_math::Frame3> {
    driver.harness().read(|read| read.facts().sketch_plane(sketch)).flatten()
}

#[test]
fn every_kind_of_curve_picked_twice_runs_once_as_its_one_curve_on_the_plane_of_its_sketch() {
    let mut driver = crate::start("sketch-runs-kinds");
    for kind in CurveKind::ALL {
        Fixture::of_curve(kind).build(&mut driver).expect("the sketch of the curve");
        let sketch = crate::sketch::open_sketch(&mut driver);
        let curves = curves_of(&driver, sketch);
        assert_eq!(curves.len(), 1, "{kind:?}: the sketch holds {} curves", curves.len());
        let runs = runs_of(&driver, &[curves[0], curves[0]]).unwrap_or_else(|why| panic!("{kind:?}: {why:?}"));
        assert_eq!(runs.sketch, sketch, "{kind:?}: another sketch");
        assert_eq!(Some(runs.plane), plane_of(&driver, sketch), "{kind:?}: not the plane of the sketch");
        let lengths: Vec<usize> = runs.runs.iter().map(|run| run.curves.len()).collect();
        assert_eq!(lengths, vec![1], "{kind:?}: the curve picked twice runs as {lengths:?}");
    }
    driver.quit();
}

#[test]
fn a_side_of_a_rectangle_its_contour_and_both_run_once_as_its_four_sides() {
    let mut driver = crate::start("sketch-runs-rectangle");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let sketch = crate::sketch::open_sketch(&mut driver);
    let sides = curves_of(&driver, sketch);
    let contour = driver
        .harness()
        .read(|read| read.doc().sketch(sketch)?.contours.iter().next().map(|contour| AnyId::Contour(contour.id)))
        .flatten()
        .expect("the contour of the rectangle");
    let shape = |picks: &[AnyId]| -> Vec<usize> {
        let runs = runs_of(&driver, picks).unwrap_or_else(|why| panic!("{picks:?}: {why:?}"));
        runs.runs.iter().map(|run| run.curves.len()).collect()
    };
    assert_eq!(sides.len(), 4, "the rectangle holds {} curves", sides.len());
    assert_eq!(shape(&[sides[0]]), vec![4], "a side");
    assert_eq!(shape(&[contour]), vec![4], "the contour");
    assert_eq!(shape(&[sides[0], contour, sides[2]]), vec![4], "a side, the contour and the opposite side");
    assert_eq!(shape(&[AnyId::Sketch(sketch)]), vec![4], "the sketch whole");
    assert_eq!(shape(&[AnyId::Sketch(sketch), sides[1]]), vec![4], "the sketch whole and a side of it");
    driver.quit();
}

#[test]
fn a_text_runs_as_the_loops_of_its_letters() {
    let mut driver = crate::sketch::kit::empty_sketch("sketch-runs-text");
    let tool = driver.tool("sketch", code!("text")).expect("the text tool");
    driver.take(&tool).expect("taken");
    driver.type_field(&FieldKey::of(code!("height")), "20").expect("the height typed");
    driver.type_field(&FieldKey::of(code!("words")), "OI").expect("the words typed");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 20.0 })).expect("the words placed");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        driver.put_down().expect("put down");
    }
    let sketch = crate::sketch::open_sketch(&mut driver);
    let text = driver
        .harness()
        .read(|read| read.doc().sketch(sketch)?.texts.iter().next().map(|text| AnyId::Text(text.id)))
        .flatten()
        .expect("the text");
    let runs = runs_of(&driver, &[text]);
    driver.quit();
    // "O" is two loops, its outside and its hole; "I" one
    let loops = runs.map(|runs| runs.runs.len());
    assert_eq!(loops, Ok(3), "the letters of \"OI\" run as {loops:?} loops");
}

#[test]
fn picks_of_nothing_of_a_sketch_of_two_sketches_and_of_a_construction_aid_are_refused_by_their_causes() {
    let mut driver = crate::start("sketch-runs-refused");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let first = crate::sketch::open_sketch(&mut driver);
    let line = curves_of(&driver, first)[0];
    let root = driver.harness().read(|read| read.doc().root()).expect("the root");
    let cause = |driver: &Driver, picks: &[AnyId]| runs_of(driver, picks).err();
    assert_eq!(cause(&driver, &[]), Some(RunsRefused::NothingOfSketch), "no pick");
    assert_eq!(cause(&driver, &[AnyId::Component(root)]), Some(RunsRefused::NothingOfSketch), "a part");
    driver.select(&[Aim::OnCurve(Point2 { x: 5.0, y: 0.0 })]).expect("the line selected");
    driver.key(egui::Key::X).expect("X pressed");
    driver.settle().expect("settled");
    assert_eq!(cause(&driver, &[line]), Some(RunsRefused::Construction), "a construction aid");
    driver.finish_open().expect("the sketch finished");
    qymcad_harness::sketch_on(&mut driver, qymcad_harness::plane_xz()).expect("a second sketch");
    qymcad_harness::lines(&mut driver, &[Point2 { x: 0.0, y: 0.0 }, Point2 { x: 20.0, y: 0.0 }]).expect("its line");
    let second = crate::sketch::open_sketch(&mut driver);
    let other = curves_of(&driver, second)[0];
    let two = cause(&driver, &[other, line]);
    driver.quit();
    assert_eq!(two, Some(RunsRefused::TwoSketches), "curves of two sketches");
}
