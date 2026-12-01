//! "ALL CORNERS" OF THE FILLET AND THE CHAMFER: a shape clicked brings every corner of it, by every way a shape is
//! taken - a click, Shift, a second shape, a selection made before the tool with the tick remembered.

use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_tool::{Aim, Code, FieldKey, code};

use super::{SQUARE, arc_radii, chain, line_ends};
use crate::start;

/// A corner tool with "All corners" ticked, its field and what it lays at the four corners of a square.
struct EveryCorner {
    tool: &'static str,
    field: &'static str,
    /// The arcs laid, of R3.
    arcs: usize,
    /// The lines standing after it, the line of the fixture counted.
    lines: usize,
}

/// ALL CORNERS TAKES THE CONNECTED CHAIN CLICKED: a square drawn as one chain of four lines (no figure), the fillet and
/// the chamfer each taken with "All corners" ticked, the bottom clicked, 3 and Enter - the fillet rounds the four
/// corners (four arcs of R3, four lines and the line of the fixture), the chamfer bevels them (eight lines and the line
/// of the fixture). Red before: the tick did not exist,
/// and a click on the bottom named its one nearest corner.
#[test]
fn all_corners_ticked_cuts_every_corner_of_the_chain_clicked() {
    let rows = [
        EveryCorner { tool: "corner", field: "radius", arcs: 4, lines: 5 },
        EveryCorner { tool: "corner-chamfer", field: "size", arcs: 0, lines: 9 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start(&format!("all-corners-{}", row.tool));
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        chain(&mut driver, &SQUARE);
        crate::sketch::kit::every_corner(&mut driver, Code::new(row.tool).expect("a code"));
        driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 10.0 })).expect("the bottom of the square");
        let typed = driver.type_field(&FieldKey::new(row.field).expect("a field code"), "3");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let radii = arc_radii(&mut driver);
        let lines = line_ends(&mut driver).len();
        driver.quit();
        let arcs = radii.iter().filter(|r| (*r - 3.0).abs() < 1e-6).count();
        if typed.is_err() || arcs != row.arcs || lines != row.lines {
            faults.push(format!("{}: typed {typed:?}, arcs {radii:?}, lines {lines}", row.tool));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A triangle beside [`SQUARE`], drawn as one chain: three corners of its own.
const TRIANGLE: [Point2; 4] = [
    Point2 { x: 60.0, y: 10.0 },
    Point2 { x: 90.0, y: 10.0 },
    Point2 { x: 60.0, y: 40.0 },
    Point2 { x: 60.0, y: 10.0 },
];

/// A click of a case: on the bottom of the square or of the triangle, with Shift or without.
#[derive(Clone, Copy, Debug)]
enum ShapeClick {
    Square,
    Triangle,
    SquareShift,
    TriangleShift,
}

/// How a case takes the fillet: "All corners" ticked in hand, or remembered from a take before with the square
/// selected first.
#[derive(Clone, Copy, Debug)]
enum Taken {
    Ticked,
    SquareSelectedFirst,
}

/// A case of "All corners": how the fillet is taken, the clicks, and the arcs of R3 Enter lays.
#[derive(Clone, Copy, Debug)]
struct ShapeCase {
    taken: Taken,
    clicks: &'static [ShapeClick],
    arcs: usize,
}

/// EVERY WAY "ALL CORNERS" TAKES A SHAPE: a square and a triangle drawn as chains, the fillet with "All corners" -
/// the square then the triangle with Shift rounds all seven corners; the square then the triangle without Shift
/// rounds the triangle's three; the square, the triangle with Shift and the square with Shift again rounds the
/// triangle's three; the tick remembered from a take before and the square selected before the fillet rounds its four.
#[test]
fn every_way_all_corners_takes_a_shape_rounds_its_corners() {
    let rows = [
        ShapeCase { taken: Taken::Ticked, clicks: &[ShapeClick::Square, ShapeClick::TriangleShift], arcs: 7 },
        ShapeCase { taken: Taken::Ticked, clicks: &[ShapeClick::Square, ShapeClick::Triangle], arcs: 3 },
        ShapeCase {
            taken: Taken::Ticked,
            clicks: &[ShapeClick::Square, ShapeClick::TriangleShift, ShapeClick::SquareShift],
            arcs: 3,
        },
        ShapeCase { taken: Taken::SquareSelectedFirst, clicks: &[], arcs: 4 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start("all-corners-ways");
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        chain(&mut driver, &SQUARE);
        chain(&mut driver, &TRIANGLE);
        let square = Aim::Sheet(Point2 { x: 20.0, y: 10.0 });
        let triangle = Aim::Sheet(Point2 { x: 75.0, y: 10.0 });
        match row.taken {
            Taken::Ticked => crate::sketch::kit::every_corner(&mut driver, code!("corner")),
            Taken::SquareSelectedFirst => {
                crate::sketch::kit::every_corner(&mut driver, code!("corner"));
                driver.put_down().expect("put down");
                driver.click_aim(&square).expect("the square selected");
                let fillet = driver.tool("sketch", code!("corner")).expect("the fillet");
                driver.take(&fillet).expect("taken again");
            }
        }
        for click in row.clicks {
            let (aim, held) = match click {
                ShapeClick::Square => (&square, egui::Modifiers::NONE),
                ShapeClick::Triangle => (&triangle, egui::Modifiers::NONE),
                ShapeClick::SquareShift => (&square, egui::Modifiers::SHIFT),
                ShapeClick::TriangleShift => (&triangle, egui::Modifiers::SHIFT),
            };
            let at = driver.aim(aim).expect("on screen");
            driver.click_holding(at, held).expect("clicked");
        }
        let typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let radii = arc_radii(&mut driver);
        driver.quit();
        let arcs = radii.iter().filter(|r| (*r - 3.0).abs() < 1e-6).count();
        if typed.is_err() || arcs != row.arcs {
            faults.push(format!("{row:?}: typed {typed:?}, arcs {radii:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
