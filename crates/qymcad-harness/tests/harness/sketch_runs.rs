//! THE CURVES OF A SKETCH READ IN RUNS ([`qymcad_ops::sketch_runs`]) on sketches drawn from the click: every kind of
//! curve picked runs as its one curve on the plane its sketch stands on; a side of a rectangle, its contour, the sketch
//! whole and all of them run once as its four sides; a text runs as the loops of its letters, a region round the
//! letters in it; picks of nothing of a sketch, of two sketches and of a construction aid are refused by their causes,
//! and so are a sketch nothing was derived for and a text whose height has no number; a sketch whose support is gone
//! reads where it stood.

use qymcad_doc::{AnyId, Evaluation, Id, SketchRec};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_ops::{DerivedFacts, NothingDerived, RegionRuns, RunsAsk, RunsRefused, SketchRead, SketchRuns, sketch_runs};
use qymcad_tool::{Aim, CurveKind};

/// The runs `picks` make, read against the document, the facts and the values as they stand.
fn runs_of(driver: &Driver, picks: &[AnyId]) -> Result<SketchRuns, RunsRefused> {
    asked_of(driver, RunsAsk { picks, region: RegionRuns::Outline })
}

/// The runs `ask` makes, read against the document, the facts and the values as they stand.
fn asked_of(driver: &Driver, ask: RunsAsk<'_>) -> Result<SketchRuns, RunsRefused> {
    driver
        .harness()
        .read(|read| {
            let facts = read.facts();
            let evaluation = &read.state().evaluation;
            sketch_runs(SketchRead { doc: read.doc(), facts: &facts, evaluation }, ask)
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
    crate::sketch::lay_letters(&mut driver, Point2 { x: 10.0, y: 20.0 });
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

/// A REGION PICKED RUNS AS THE LOOPS THAT BOUND IT: three circles one in another - the outer region runs as its two
/// loops, or as the outer one where the outline alone is asked; two regions side by side as the loops of what they
/// cover together, the loop between them no edge; the inner disc as its one.
#[test]
fn a_region_picked_runs_as_the_loops_of_what_is_covered() {
    let mut driver = crate::sketch::kit::empty_sketch("sketch-runs-regions");
    for radius in [30.0, 20.0, 10.0] {
        crate::circle_drawn(&mut driver, Point2 { x: 0.0, y: 0.0 }, radius);
    }
    driver.settle().expect("settled");
    let sketch = crate::sketch::open_sketch(&mut driver);
    let regions: Vec<AnyId> = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let round = |curve: &AnyId| {
                let AnyId::Entity(curve) = curve else { return None };
                held.contours.iter().find(|contour| contour.boundary.contains(curve)).map(|one| AnyId::Contour(one.id))
            };
            Some(curves_of(&driver, sketch).iter().filter_map(round).collect())
        })
        .flatten()
        .expect("the regions");
    let radii = |picks: &[AnyId], region: RegionRuns| -> Vec<i64> {
        let runs = asked_of(&driver, RunsAsk { picks, region }).unwrap_or_else(|why| panic!("{picks:?}: {why:?}"));
        let radius = |run: &qymcad_ops::SketchRun| {
            let far = run.curves[0].at(0.0).distance(Point2 { x: 0.0, y: 0.0 });
            qymcad_value::grid_cell(far, qymcad_value::CellSide::UNIT).expect("a radius")
        };
        let mut radii: Vec<i64> = runs.runs.iter().map(radius).collect();
        radii.sort_unstable();
        radii
    };
    let [outer, middle, inner] = regions[..] else { panic!("the circles bound {} regions", regions.len()) };
    let rows = [
        (vec![outer], RegionRuns::Outline, vec![30]),
        (vec![outer], RegionRuns::WithInside, vec![20, 30]),
        (vec![middle], RegionRuns::WithInside, vec![10, 20]),
        (vec![inner], RegionRuns::WithInside, vec![10]),
        (vec![outer, middle], RegionRuns::WithInside, vec![10, 30]),
        (vec![outer, inner], RegionRuns::WithInside, vec![10, 20, 30]),
        (vec![outer, middle, inner], RegionRuns::WithInside, vec![30]),
    ];
    let read: Vec<Vec<i64>> = rows.iter().map(|(picks, region, _)| radii(picks, *region)).collect();
    driver.quit();
    for ((picks, region, wanted), read) in rows.iter().zip(read) {
        assert_eq!(&read, wanted, "{picks:?} {region:?}");
    }
}

/// A REGION WITH A TEXT IN IT RUNS ROUND THE LETTERS: the outline of the region, the outside of the "O" and the "I" -
/// the loops directly inside it, as an extrusion of it leaves the letters out; the outline alone where that is asked;
/// the region of the "O" as its outside and its hole.
#[test]
fn a_region_with_a_text_in_it_runs_round_its_letters() {
    let mut driver = crate::sketch::kit::empty_sketch("sketch-runs-letters");
    let corners = qymcad_harness::Corners { from: Point2::ORIGIN, to: Point2 { x: 60.0, y: 40.0 } };
    qymcad_harness::rectangle(&mut driver, corners).expect("the rectangle");
    crate::sketch::lay_letters(&mut driver, Point2 { x: 20.0, y: 15.0 });
    let sketch = crate::sketch::open_sketch(&mut driver);
    let contours = |of: fn(&qymcad_doc::ContourRec) -> bool| -> Vec<AnyId> {
        let held = driver.harness().read(|read| {
            let held = read.doc().sketch(sketch)?;
            Some(held.contours.iter().filter(|one| of(one)).map(|one| AnyId::Contour(one.id)).collect())
        });
        held.flatten().expect("the contours")
    };
    let region = contours(|one| one.glyph.is_none());
    assert_eq!(region.len(), 1, "setup: one region of curves");
    let letters = contours(|one| one.glyph.is_some_and(|glyph| glyph.outline == 0));
    let loops = |picks: &[AnyId], region| asked_of(&driver, RunsAsk { picks, region }).map(|runs| runs.runs.len());
    let read = [
        loops(&region, RegionRuns::WithInside),
        loops(&region, RegionRuns::Outline),
        loops(&letters, RegionRuns::WithInside),
    ];
    driver.quit();
    assert_eq!(read, [Ok(3), Ok(1), Ok(2)], "the region, its outline alone, the region of the \"O\"");
}

/// A SKETCH NOTHING WAS DERIVED FOR IS UNSEATED, A TEXT WHOSE HEIGHT HAS NO NUMBER IS BROKEN: the same text read
/// before the first rebuild, before its values, and with both.
#[test]
fn a_sketch_not_derived_yet_is_unseated_and_a_text_of_no_height_does_not_read() {
    let mut driver = crate::sketch::kit::empty_sketch("sketch-runs-unread");
    crate::sketch::lay_letters(&mut driver, Point2 { x: 10.0, y: 20.0 });
    let sketch = crate::sketch::open_sketch(&mut driver);
    let read = driver.harness().read(|read| {
        let text = read.doc().sketch(sketch)?.texts.iter().next().map(|text| AnyId::Text(text.id))?;
        let facts = read.facts();
        let evaluation = &read.state().evaluation;
        let unvalued = Evaluation::default();
        let on = |facts: &dyn DerivedFacts, evaluation: &Evaluation, pick: AnyId| {
            let ask = RunsAsk { picks: &[pick], region: RegionRuns::Outline };
            sketch_runs(SketchRead { doc: read.doc(), facts, evaluation }, ask).map(|runs| runs.runs.len())
        };
        Some([
            on(&NothingDerived, evaluation, text),
            on(&facts, &unvalued, text),
            on(&facts, &unvalued, AnyId::Sketch(sketch)),
            on(&facts, evaluation, text),
        ])
    });
    driver.quit();
    let wanted = [Err(RunsRefused::Unseated), Err(RunsRefused::Broken), Err(RunsRefused::Broken), Ok(3)];
    assert_eq!(read.flatten(), Some(wanted));
}

/// A SKETCH WHOSE SUPPORT IS GONE READS WHERE IT STOOD, from the click: the circle on the top of the block, the
/// extrusion of the block deleted alone and the sketch left as it is - its one run stands on the top that was.
#[test]
fn a_sketch_left_without_its_support_reads_on_the_plane_it_stood_on() {
    let mut driver = crate::start("sketch-runs-seat-lost");
    let AnyId::Sketch(sketch) = crate::seat_lost::sketch_left_without_support(&mut driver) else {
        panic!("the record of a sketch")
    };
    driver.press_words(&driver.say(qymcad_phrase::key!("seat-lost-leave"))).expect("the sketch left as it is");
    driver.settle().expect("settled");
    let runs = runs_of(&driver, &[AnyId::Sketch(sketch)]);
    driver.quit();
    let runs = runs.expect("the sketch reads");
    assert_eq!(runs.runs.len(), 1, "the circle is not its one run");
    let top = qymcad_tool::kit::BLOCK.height;
    assert!((runs.plane.origin.z - top).abs() <= qymcad_math::tol::SAME_POINT.mm, "not at the top: {:?}", runs.plane);
}
