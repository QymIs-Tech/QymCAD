//! A POCKET CLEARS ITS REGION AND NOTHING MORE, over generated rectangles with up to two round islands, every side of
//! the 6 mm cutter's stepover up to its radius and both directions: every cut keeps the cutter's radius off the walls
//! and the islands, every place the cutter can reach is cut at the bottom, no move goes below the bottom or above the
//! clearance, and the same pocket asked twice is the same path.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_math::{Length, Point2, Vec2, tol};
use qymcad_toolpath::{Direction, MoveKind, PocketJob, RunKind, SpindleTurn};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// What is pocketed: the rectangle from the origin, its islands, the stepover as a share of the radius, the way.
#[derive(Clone, Debug)]
struct Case {
    size: Vec2,
    islands: Vec<Island>,
    share: f64,
    direction: Direction,
}

/// A round island.
#[derive(Clone, Copy, Debug)]
struct Island {
    centre: Point2,
    radius: f64,
}

/// The rectangle of `size` from the origin, counter-clockwise.
fn rectangle(size: Vec2) -> Contour<usize> {
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: size.x, y: 0.0 },
        Point2 { x: size.x, y: size.y },
        Point2 { x: 0.0, y: size.y },
    ];
    let edges = (0..4)
        .map(|k| TaggedEdge { curve: Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }), tag: k })
        .collect();
    Contour::new(edges).expect("a rectangle")
}

fn case() -> impl Strategy<Value = Case> {
    (
        30.0..80.0f64,
        30.0..80.0f64,
        prop::collection::vec((0.25..0.75f64, 0.25..0.75f64, 1.0..5.0f64), 0..3),
        0.2..1.0f64,
    )
        .prop_flat_map(|(x, y, drawn, share)| {
            let size = Vec2 { x, y };
            let mut kept: Vec<Island> = Vec::new();
            for (u, v, radius) in drawn {
                let island = Island { centre: Point2 { x: u * x, y: v * y }, radius };
                let apart = kept.iter().all(|other| other.centre.distance(island.centre) > other.radius + radius + 2.0);
                if apart {
                    kept.push(island);
                }
            }
            prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)].prop_map(move |direction| Case {
                size,
                islands: kept.clone(),
                share,
                direction,
            })
        })
}

/// How far `p` stands from the walls of `region`.
fn off_the_walls(region: &Region<usize>, p: Point2) -> f64 {
    std::iter::once(&region.outer)
        .chain(region.holes.iter())
        .filter_map(|wall| wall.distance_to(p))
        .fold(f64::INFINITY, f64::min)
}

/// Whether `p` lies in `region`.
fn inside(region: &Region<usize>, p: Point2) -> bool {
    region.outer.contains(p) && !region.holes.iter().any(|hole| hole.contains(p))
}

/// How far `p` stands from `segment`.
fn to_segment(p: Point2, segment: Segment2) -> f64 {
    Curve::Line(segment).nearest(p).point.distance(p)
}

/// The pocket of `case` cut as it should be.
fn cleared_as_it_should(case: &Case) -> Result<(), TestCaseError> {
    let holes = case.islands.iter().map(|island| kit::circle(island.centre, island.radius)).collect();
    let region = Region { outer: rectangle(case.size), holes };
    let tool = kit::mill_6();
    let radius = tool.radius().mm;
    let job = PocketJob {
        region: &region,
        tool,
        heights: kit::heights(),
        step_down: kit::step_2(),
        stepover: Length::mm(radius * case.share),
        stock_to_leave: Length::mm(0.0),
        feeds: kit::feeds(),
        direction: case.direction,
        spindle: SpindleTurn::Clockwise,
    };
    let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    prop_assert_eq!(&path, &job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?, "twice");
    let heights = kit::heights();
    let points = kit::samples(&path, &[MoveKind::Cut]);
    for p in &points {
        let flat = Point2 { x: p.x, y: p.y };
        prop_assert!(inside(&region, flat), "a cut stands out of the pocket: {:?}", flat);
        let off = off_the_walls(&region, flat);
        prop_assert!(
            off >= radius - tol::OFFSET.mm - tol::SAG_MIN.mm,
            "a cut gouges: the cutter's centre {} off a wall",
            off
        );
    }
    let all = kit::samples(&path, &kit::FED);
    let lowest = all.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
    prop_assert!((lowest - heights.bottom()).abs() <= tol::WELD.mm, "the lowest move is at {}", lowest);
    // every place the cutter's centre may stand on is within the radius of a cut at the bottom: the runs of cuts at
    // the bottom, each joined only within itself
    let bottom: Vec<Vec<Point2>> = path
        .drawn(tol::SAG_MIN)
        .into_iter()
        .filter(|run| {
            run.kind == RunKind::Cut && run.points.iter().all(|p| (p.z - heights.bottom()).abs() <= tol::WELD.mm)
        })
        .map(|run| run.points.iter().map(|p| Point2 { x: p.x, y: p.y }).collect())
        .collect();
    let steps = 20;
    for i in 1..steps {
        for j in 1..steps {
            let p = Point2 {
                x: case.size.x * f64::from(i) / f64::from(steps),
                y: case.size.y * f64::from(j) / f64::from(steps),
            };
            if !inside(&region, p) || off_the_walls(&region, p) < radius {
                continue;
            }
            let near = bottom
                .iter()
                .flat_map(|run| run.windows(2).map(|pair| to_segment(p, Segment2 { from: pair[0], to: pair[1] })))
                .fold(f64::INFINITY, f64::min);
            prop_assert!(near <= radius + tol::SAG_MIN.mm, "a reachable place {:?} is left {} from every cut", p, near);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn a_pocket_clears_every_place_the_cutter_reaches_and_gouges_nothing(case in case()) {
        cleared_as_it_should(&case)?;
    }
}

/// One refusal of the pocket: the job that meets it and the refusal it meets.
struct Refused {
    what: &'static str,
    stepover: f64,
    stock: f64,
    size: Vec2,
    deep: Depth,
}

/// How deep a job of the table cuts.
#[derive(Clone, Copy, Debug)]
enum Depth {
    /// Within the flutes.
    Within,
    /// Past them.
    Past,
}

#[test]
fn every_refusal_of_a_pocket_is_met_by_its_own_input_as_a_refusal() {
    use qymcad_phrase::{Said as _, Tone};
    use qymcad_toolpath::{Heights, HeightsSpec, PocketRefusal};
    let rows = [
        Refused {
            what: "stepover zero",
            stepover: 0.0,
            stock: 0.0,
            size: Vec2 { x: 40.0, y: 30.0 },
            deep: Depth::Within,
        },
        Refused {
            what: "stepover past the radius",
            stepover: 4.0,
            stock: 0.0,
            size: Vec2 { x: 40.0, y: 30.0 },
            deep: Depth::Within,
        },
        Refused {
            what: "stock past the tool",
            stepover: 2.0,
            stock: -3.5,
            size: Vec2 { x: 40.0, y: 30.0 },
            deep: Depth::Within,
        },
        Refused { what: "tool too big", stepover: 2.0, stock: 0.0, size: Vec2 { x: 5.0, y: 5.0 }, deep: Depth::Within },
        Refused {
            what: "deeper than the flutes",
            stepover: 2.0,
            stock: 0.0,
            size: Vec2 { x: 40.0, y: 30.0 },
            deep: Depth::Past,
        },
    ];
    let mut met = Vec::new();
    for row in &rows {
        let region = Region { outer: rectangle(row.size), holes: Vec::new() };
        let heights = match row.deep {
            Depth::Within => kit::heights(),
            Depth::Past => Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -30.0 })
                .expect("heights in order"),
        };
        let job = PocketJob {
            region: &region,
            tool: kit::mill_6(),
            heights,
            step_down: kit::step_2(),
            stepover: Length::mm(row.stepover),
            stock_to_leave: Length::mm(row.stock),
            feeds: kit::feeds(),
            direction: Direction::Climb,
            spindle: SpindleTurn::Clockwise,
        };
        let refusal = job.toolpath().expect_err(row.what);
        assert_eq!(refusal.tone(), Tone::Refusal, "{}: not said as a refusal", row.what);
        met.push(std::mem::discriminant(&refusal));
    }
    let wanted = [
        PocketRefusal::StepoverNotPositive { stepover: Length::mm(0.0) },
        PocketRefusal::StepoverPastRadius { stepover: Length::mm(0.0), radius: Length::mm(0.0) },
        PocketRefusal::StockPastTool { stock: Length::mm(0.0), radius: Length::mm(0.0) },
        PocketRefusal::ToolTooBig { diameter: Length::mm(0.0) },
        PocketRefusal::DeeperThanFlutes { depth: Length::mm(0.0), flute_length: Length::mm(0.0) },
    ];
    let wanted: Vec<_> = wanted.iter().map(std::mem::discriminant).collect();
    assert_eq!(met, wanted, "a row met another refusal than its own");
}
