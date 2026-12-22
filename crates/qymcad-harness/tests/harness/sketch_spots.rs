//! THE PLACES OF HOLES A SKETCH GIVES ([`qymcad_ops::sketch_spots`]) on sketches drawn from the click: of every kind of
//! curve picked, a circle alone is a place, at its centre with its diameter, the others refused as no place; a lone
//! point is a place with no diameter; the circle and its centre picked together, or the sketch picked whole, give each
//! place once.

use qymcad_doc::{AnyId, Id, SketchRec};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::{Length, Point2};
use qymcad_ops::{RunsRefused, SketchRead, SketchSpot, SketchSpots, sketch_spots};
use qymcad_tool::{CurveKind, code};

/// The places `picks` give, read against the document, the facts and the values as they stand.
fn spots_of(driver: &Driver, picks: &[AnyId]) -> Result<SketchSpots, RunsRefused> {
    driver
        .harness()
        .read(|read| {
            let facts = read.facts();
            let evaluation = &read.state().evaluation;
            sketch_spots(SketchRead { doc: read.doc(), facts: &facts, evaluation }, picks)
        })
        .expect("the program runs")
}

/// The curves and the lone points of `sketch`, in the order it holds them.
fn records_of(driver: &Driver, sketch: Id<SketchRec>) -> Vec<AnyId> {
    let read = |read: qymcad_session::SessionView<'_>| {
        read.doc().sketch(sketch).map(|held| {
            let curves = held.entities.iter().map(|curve| AnyId::Entity(curve.id));
            curves.chain(held.lone_points().map(|point| AnyId::SketchPoint(point.id))).collect()
        })
    };
    driver.harness().read(read).flatten().expect("the sketch")
}

#[test]
fn of_every_kind_of_curve_a_circle_alone_is_a_place_at_its_centre_with_its_diameter() {
    let mut driver = crate::start("sketch-spots-kinds");
    for kind in CurveKind::ALL {
        Fixture::of_curve(kind).build(&mut driver).expect("the sketch of the curve");
        let sketch = crate::sketch::open_sketch(&mut driver);
        let curve = records_of(&driver, sketch)[0];
        let spots = spots_of(&driver, &[curve]).map(|read| read.spots);
        match kind {
            CurveKind::Circle => {
                let spots = spots.unwrap_or_else(|why| panic!("the circle: {why:?}"));
                let [SketchSpot { across: Some(across), .. }] = spots.as_slice() else { panic!("{spots:?}") };
                assert!(across.mm > 0.0, "the circle is {across:?} across");
            }
            CurveKind::Line | CurveKind::Arc | CurveKind::Ellipse | CurveKind::Spline => {
                assert_eq!(spots, Err(RunsRefused::NotASpot), "{kind:?}");
            }
        }
    }
    driver.quit();
}

#[test]
fn a_circle_with_its_centre_a_lone_point_and_the_sketch_whole_give_each_place_once() {
    let mut driver = crate::sketch::kit::empty_sketch("sketch-spots-once");
    let centre = Point2 { x: 10.0, y: 10.0 };
    crate::circle_drawn(&mut driver, centre, 3.0);
    let point = driver.tool("sketch", code!("point")).expect("the point tool");
    driver.take(&point).expect("taken");
    driver.click_aim(&qymcad_tool::Aim::Sheet(Point2 { x: 30.0, y: 20.0 })).expect("a point put");
    driver.put_down().expect("put down");
    driver.settle().expect("settled");
    let sketch = crate::sketch::open_sketch(&mut driver);
    let records = records_of(&driver, sketch);
    let centre_of = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            held.points.iter().find(|one| one.at.distance(centre) < 1e-9).map(|one| AnyId::SketchPoint(one.id))
        })
        .flatten()
        .expect("the centre of the circle");
    let whole = spots_of(&driver, &[AnyId::Sketch(sketch)]).map(|read| read.spots);
    let both = spots_of(&driver, &[records[0], centre_of]).map(|read| read.spots);
    let picked = spots_of(&driver, &records).map(|read| read.spots);
    driver.quit();
    let circle = SketchSpot { of: records[0], at: centre, across: Some(Length::mm(6.0)) };
    let lone = SketchSpot { of: records[1], at: Point2 { x: 30.0, y: 20.0 }, across: None };
    assert_eq!(both, Ok(vec![circle]), "the circle and its centre");
    assert_eq!(whole, Ok(vec![lone, circle]), "the sketch whole: its lone point, then its circle");
    assert_eq!(picked, Ok(vec![circle, lone]), "the circle and the point picked");
}
