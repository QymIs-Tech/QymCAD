//! THE ARC IS DRAWN THE WAY ITS HINT SAYS AND THE POINTER SWEEPS: by three points the clicks are the start, the end,
//! then a point the arc passes through; about a centre the arc goes from the start the way the pointer swept round
//! the centre, past half a turn when the pointer is carried round, the short way when it was not.

use qymcad_doc::EntityKind;
use qymcad_harness::{Driver, Fixture};
use qymcad_math::{Point2, tol};
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use crate::start;

/// An arc drawn: where it starts and ends, the point halfway along it, and its length.
#[derive(Clone, Copy, Debug)]
struct Drawn {
    start: Point2,
    end: Point2,
    middle: Point2,
    length: f64,
}

/// The last arc of the sketch open.
fn last_arc(driver: &Driver) -> Option<Drawn> {
    driver
        .harness()
        .read(|read| {
            let sketch = read.doc().sketches().iter().last()?;
            let entity = sketch.entities.iter().filter(|entity| matches!(entity.kind, EntityKind::Arc(_))).last()?;
            let curve = sketch.curve(entity)?;
            let range = curve.range();
            Some(Drawn {
                start: curve.at(range.from),
                end: curve.at(range.to),
                middle: curve.at(f64::midpoint(range.from, range.to)),
                length: curve.length(),
            })
        })
        .flatten()
}

/// Whether the points `of` are one point of the sketch: within the weld of a sketch of each other.
fn same(of: &[Point2]) -> bool {
    of.iter().all(|a| of.iter().all(|b| a.distance(*b) <= tol::SKETCH_WELD.mm))
}

/// The pointer carried over the sheet through `path`, a frame at each place, as a person moves it.
fn sweep(driver: &mut Driver, path: &[Point2]) {
    for at in path {
        let on = driver.aim(&Aim::Sheet(*at)).expect("on screen");
        driver.move_to(on);
        driver.settle().expect("settled");
    }
}

/// Clicks on the sheet at `at`, in order.
fn click(driver: &mut Driver, at: &[Point2]) {
    for place in at {
        driver.click_aim(&Aim::Sheet(*place)).expect("a click");
    }
}

/// THE ARC BY THREE POINTS RUNS FROM THE FIRST CLICK TO THE SECOND AND THROUGH THE THIRD, bowing to the side of the
/// third whichever it is. Reported behaviour: the second click was taken for the point on the arc and the third for its
/// end, against the hint and the help.
#[test]
fn the_arc_by_three_points_runs_from_the_first_click_to_the_second_and_through_the_third() {
    let mut driver = start("arc-three-points");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("arc")).expect("the arc");
    driver.take(&tool).expect("taken");
    driver
        .set_mode(&ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::of(code!("three-points")) })
        .expect("by three points");
    let start_at = Point2 { x: 0.0, y: 30.0 };
    let end_at = Point2 { x: 20.0, y: 30.0 };
    let mut faults = Vec::new();
    for through in [Point2 { x: 10.0, y: 35.0 }, Point2 { x: 10.0, y: 25.0 }] {
        click(&mut driver, &[start_at, end_at, through]);
        driver.settle().expect("laid");
        let Some(arc) = last_arc(&driver) else {
            faults.push(format!("through {through:?}: no arc"));
            continue;
        };
        let ends_right = (same(&[arc.start, start_at]) && same(&[arc.end, end_at]))
            || (same(&[arc.start, end_at]) && same(&[arc.end, start_at]));
        let bows_right = (arc.middle.y - 30.0).signum() == (through.y - 30.0).signum();
        if !ends_right || !bows_right {
            faults.push(format!("through {through:?}: {arc:?}"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A row of the arcs about a centre: the path the pointer is carried along before the end is clicked, and the length
/// the arc comes to.
struct Row {
    name: &'static str,
    path: Vec<Point2>,
    length: f64,
}

/// THE ARC ABOUT A CENTRE GOES THE WAY THE POINTER SWEPT: about (0, 60) from (10, 60), the pointer carried a little
/// clockwise to (0, 50) lays a quarter clockwise, carried counter-clockwise up and round through (0, 70) and (-10, 60)
/// to (0, 50) three quarters; the same end clicked with no sweep before it lays the short quarter. Reported behaviour:
/// every arc about a centre ran counter-clockwise, so a clockwise one came out the long way round.
#[test]
fn the_arc_about_a_centre_goes_the_way_the_pointer_swept() {
    let mut driver = start("arc-swept");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("arc")).expect("the arc");
    driver.take(&tool).expect("taken");
    let centre = Point2 { x: 0.0, y: 60.0 };
    let start_at = Point2 { x: 10.0, y: 60.0 };
    let end_at = Point2 { x: 0.0, y: 50.0 };
    let quarter = std::f64::consts::FRAC_PI_2 * 10.0;
    let rows = [
        Row { name: "clockwise", path: vec![Point2 { x: 7.07, y: 52.93 }], length: quarter },
        Row {
            name: "counter-clockwise round",
            path: vec![
                Point2 { x: 7.07, y: 67.07 },
                Point2 { x: 0.0, y: 70.0 },
                Point2 { x: -7.07, y: 67.07 },
                Point2 { x: -10.0, y: 60.0 },
                Point2 { x: -7.07, y: 52.93 },
            ],
            length: 3.0 * quarter,
        },
        Row { name: "no sweep", path: Vec::new(), length: quarter },
    ];
    let mut faults = Vec::new();
    for Row { name, path, length } in rows {
        click(&mut driver, &[centre, start_at]);
        sweep(&mut driver, &path);
        click(&mut driver, &[end_at]);
        driver.settle().expect("laid");
        match last_arc(&driver) {
            // the length of a quarter of R10 to within the weld of a sketch
            Some(arc) if (arc.length - length).abs() <= tol::SKETCH_WELD.mm => {}
            other => faults.push(format!("{name}: {other:?}, not {length}")),
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A curve a tangent arc goes on from: the fixture that draws it, the end clicked, and the way the curve leaves that
/// end towards the arc.
struct From {
    name: &'static str,
    fixture: Fixture,
    end: Point2,
    way: qymcad_math::Vec2,
}

/// THE TANGENT ARC GOES ON FROM THE END OF ANY CURVE: the end of a line and the end of a spline clicked, a place off
/// the curve clicked - an arc laid from that end, leaving it along the way the curve goes on there. Reported
/// behaviour: a tangent arc started only from a line or an arc, any other curve was refused.
#[test]
fn the_tangent_arc_goes_on_from_the_end_of_any_curve() {
    let rows = [
        From {
            name: "a line",
            fixture: Fixture::LineInSketch,
            end: Point2 { x: 20.0, y: 0.0 },
            way: qymcad_math::Vec2 { x: 1.0, y: 0.0 },
        },
        From {
            name: "a spline",
            fixture: Fixture::SplineInSketch,
            end: Point2 { x: 20.0, y: 0.0 },
            way: qymcad_math::Vec2 { x: 1.0, y: 0.0 },
        },
    ];
    let mut faults = Vec::new();
    for From { name, fixture, end, way } in rows {
        let mut driver = start("arc-tangent");
        fixture.build(&mut driver).expect("a curve");
        let tool = driver.tool("sketch", code!("arc")).expect("the arc");
        driver.take(&tool).expect("taken");
        driver
            .set_mode(&ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::of(code!("tangent")) })
            .expect("tangent");
        click(&mut driver, &[end, Point2 { x: end.x + 10.0, y: end.y + 10.0 }]);
        driver.settle().expect("laid");
        let arc = last_arc(&driver);
        driver.quit();
        // the arc starts at the end, and its middle lies ahead of the end along the way the curve leaves it
        let goes_on = arc
            .is_some_and(|arc| (same(&[arc.start, end]) || same(&[arc.end, end])) && (arc.middle - end).dot(way) > 0.0);
        if !goes_on {
            faults.push(format!("{name}: {arc:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE ROUND THROUGH THE POINTER FOLLOWS A CENTRE CLICKED: the arc about a centre with only its centre clicked, the
/// pointer resting 10 away - what follows the pointer is the round of radius 10 about the centre, not a line to it.
#[test]
fn the_round_through_the_pointer_follows_a_centre_clicked() {
    let mut driver = start("arc-round-ghost");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("arc")).expect("the arc");
    driver.take(&tool).expect("taken");
    let centre = Point2 { x: 0.0, y: 60.0 };
    click(&mut driver, &[centre]);
    sweep(&mut driver, &[Point2 { x: 10.0, y: 60.0 }]);
    // the farthest any point of the longest line following the pointer stands from a round of radius 10 about the
    // centre, and how many points it has
    let round = driver
        .harness()
        .held(|held| {
            held.follow.ghost().and_then(|ghost| {
                ghost
                    .items
                    .iter()
                    .filter_map(|item| item.line_points(tol::SAG_MAX).map(std::borrow::Cow::into_owned))
                    .max_by_key(Vec::len)
            })
        })
        .flatten()
        .unwrap_or_default();
    driver.quit();
    let off = round.iter().map(|at| (at.flat().distance(centre) - 10.0).abs()).fold(0.0, f64::max);
    // a round closes on itself: its first and last points are one, a line to the pointer has two apart
    let closed =
        round.first().is_some_and(|first| round.last().is_some_and(|last| first.distance(*last) <= tol::SAME_POINT.mm));
    assert!(
        round.len() > 2 && closed && off <= tol::SKETCH_WELD.mm,
        "the round followed: {off} off, closed {closed}, {} points",
        round.len()
    );
}

/// WHAT FOLLOWS THE POINTER IS ROUND ON THE SCREEN AT ANY ZOOM: the circle and the arc about a centre clicked, the
/// pointer resting beside it and the view wheeled nearer with the pointer at rest - every straight piece the view draws
/// of the round stands within half a point of the circle it is a piece of. Reported behaviour: the circle of a small
/// part seen near was drawn with corners while its radius was led.
#[test]
fn the_round_following_the_pointer_is_round_on_the_screen_at_any_zoom() {
    /// How far a piece drawn may stand off the round, logical points: twice what a curve of the sketch is laid with.
    const OFF_PX: f64 = 2.0 * tol::SAG_ON_SCREEN_PX;
    let centre = Point2 { x: 4.0, y: 6.0 };
    // a whole step of every grid the view shows here: the snap of the pointer leaves the radius as aimed
    let radius = 2.0;
    let mut faults = Vec::new();
    for (name, tool) in [("circle", code!("circle")), ("arc", code!("arc"))] {
        let mut driver = start(&format!("round-on-screen-{name}"));
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", tool).expect("the tool");
        driver.take(&tool).expect("taken");
        click(&mut driver, &[centre]);
        let beside = Point2 { x: centre.x + radius, y: centre.y };
        for turns in [0.0, 5.0, 10.0, 10.0] {
            let on = driver.aim(&Aim::Sheet(beside)).expect("on screen");
            driver.rest_over(on);
            driver.wheel(on, turns).expect("the view wheeled nearer");
            let seen = driver.view().expect("the view");
            let scale = seen.camera.scale.px_per_mm;
            let round = driver.harness().held(|held| {
                let ghost = held.follow.ghost()?;
                let rounds = ghost
                    .items
                    .iter()
                    .filter(|item| item.line_points(tol::SAG_MAX).is_some_and(|points| points.len() > 2));
                let overlays = qymcad_raster::OverlayList { items: rounds.cloned().collect() };
                Some(qymcad_raster::lay_overlays(&qymcad_raster::LayAsk {
                    overlays: &overlays,
                    scene: &seen.scene,
                    camera: &seen.camera,
                    palette: &qymcad_scheme::dark(),
                    px_per_point: 1.0,
                    marks: qymcad_raster::MarksAsked::All,
                }))
            });
            let laid = round.flatten().expect("a round follows the pointer");
            let middle = driver.aim(&Aim::Sheet(centre)).map(qymcad_ui::screen_of).expect("the centre on screen");
            let off = laid
                .marks
                .iter()
                .filter_map(|mark| match mark {
                    qymcad_raster::LaidMark::Line(line) => Some(qymcad_view::ScreenPoint {
                        x: f64::midpoint(line.from.at.x, line.to.at.x),
                        y: f64::midpoint(line.from.at.y, line.to.at.y),
                    }),
                    qymcad_raster::LaidMark::Fill(_)
                    | qymcad_raster::LaidMark::Disc(_)
                    | qymcad_raster::LaidMark::Text(_) => None,
                })
                .map(|at| (at.distance(middle) - radius * scale).abs())
                .fold(0.0, f64::max);
            if laid.marks.len() < 8 || off > OFF_PX {
                faults.push(format!("{name} at {scale:.1} px/mm: {} pieces, {off:.2} off", laid.marks.len()));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
