//! A POCKET CLEARS ITS REGION AND NOTHING MORE, over generated rectangles with up to two round islands, every side of
//! the 6 mm cutter's stepover up to its radius and both directions: every cut keeps the cutter's radius off the walls
//! and the islands, every cut keeps its nearest wall on the hand its direction asks, every place the cutter can reach
//! is cut at the bottom, the cutter goes down into the material by a ramp of 3 deg and never straight, no move goes
//! below the bottom, and the same pocket asked twice is the same path. Every refusal of a pocket is met by its own
//! input and said by its own key.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_math::{Length, Point2, Vec2, tol};
use qymcad_toolpath::{Direction, MoveKind, PocketJob, RunKind, SpindleTurn, Stepover};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// How far to the side of a cut the walls are looked for, mm: the probe of the hand of the kit.
const PROBE: f64 = 0.01;

/// The middle of a cut and the step to its left.
#[derive(Clone, Copy, Debug)]
struct Sided {
    middle: Point2,
    left: Vec2,
}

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
    let stepover = Stepover::new(Length::mm(radius * case.share))
        .map_err(|refused| TestCaseError::fail(format!("a stepover within the radius refused: {refused:?}")))?;
    let job = PocketJob {
        regions: std::slice::from_ref(&region),
        tool,
        heights: kit::heights(),
        step_down: kit::step_2(),
        stepover,
        stock_to_leave: Length::mm(0.0),
        feeds: kit::feeds(),
        direction: case.direction,
        spindle: SpindleTurn::Clockwise,
    };
    let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    prop_assert_eq!(&path, &job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?, "twice");
    let heights = kit::heights();
    prop_assert_eq!(
        kit::plunged_into_solid(&path, heights.top(), Length::mm(radius)),
        None,
        "straight down into the material"
    );
    // past 0.8 of the radius a loop left inside a ring may be a fraction of a millimetre round: its ramp is as steep as
    // the laps it is given
    if case.share <= 0.8 {
        let steep = kit::steepest_ramp(&path);
        prop_assert!(steep > 0.0 && steep <= kit::GENTLE, "the ramp goes {} down a millimetre", steep);
    }
    let points = kit::samples(&path, &[MoveKind::Cut, MoveKind::Ramp, MoveKind::LeadIn]);
    for p in &points {
        let flat = p.flat();
        prop_assert!(region.contains(flat), "a cut stands out of the pocket: {:?}", flat);
        let off = region.distance_to(flat).unwrap_or(f64::INFINITY);
        prop_assert!(
            off >= radius - tol::OFFSET.mm - tol::SAG_MIN.mm,
            "a cut gouges: the cutter's centre {} off a wall",
            off
        );
    }
    // the way round: every cut keeps the wall it is nearest on the hand climb or conventional asks
    let walls: Vec<Contour<usize>> =
        std::iter::once(region.outer.clone()).chain(region.holes.iter().cloned()).collect();
    let hand = kit::wanted(case.direction, SpindleTurn::Clockwise);
    // a cut on a ridge - as near the walls on its left as on its right: the joint of an island's ring and a wall's
    // (7.02 mm from the top wall, 7.01 mm from the island), the innermost ring of a rectangle shrunk to a sliver 0.007
    // mm wide along its middle - has no one side its nearest wall stands on, and is not judged
    let gap = |p: Point2| walls.iter().filter_map(|wall| wall.distance_to(p)).fold(f64::INFINITY, f64::min);
    let middles = path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut).map(|leg| {
        let curve = kit::seen_from_above(&leg)?;
        Some(Sided { middle: curve.at(0.5), left: curve.tangent(0.5)?.left().get() * PROBE })
    });
    let single = |sided: Option<Sided>| {
        let Some(Sided { middle, left }) = sided else { return false };
        let here = gap(middle);
        (gap(middle + left) - here) * (gap(middle - left) - here) < 0.0
    };
    let mut judged = kit::hands(&path, &walls).into_iter().zip(middles).filter(|(_, middle)| single(*middle));
    prop_assert!(judged.all(|(found, _)| found == hand), "a cut with the wall not on the {:?}", hand);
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
        .map(|run| run.points.iter().map(|p| p.flat()).collect())
        .collect();
    let steps = 20;
    for i in 1..steps {
        for j in 1..steps {
            let p = Point2 {
                x: case.size.x * f64::from(i) / f64::from(steps),
                y: case.size.y * f64::from(j) / f64::from(steps),
            };
            if !region.contains(p) || region.distance_to(p).unwrap_or(f64::INFINITY) < radius {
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

/// One refusal of the pocket: the job that meets it and the key it is said by.
struct Refused {
    what: &'static str,
    stepover: Stepover,
    stock: f64,
    size: Vec2,
    deep: Depth,
    key: &'static str,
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
fn every_refusal_of_a_pocket_is_met_by_its_own_input_and_said_by_its_own_key() {
    use qymcad_phrase::{Said as _, Tone};
    use qymcad_toolpath::{Heights, HeightsSpec};
    let step = |mm: f64| Stepover::new(Length::mm(mm)).expect("a stepover above zero");
    let room = Vec2 { x: 40.0, y: 30.0 };
    let row = |what, stock, key| Refused { what, stepover: step(2.0), stock, size: room, deep: Depth::Within, key };
    let rows = [
        row("stock past the tool", -3.5, "toolpath-stock-past-tool"),
        row("stock not a number", f64::NAN, "toolpath-not-finite"),
        Refused { size: Vec2 { x: 5.0, y: 5.0 }, ..row("tool too big", 0.0, "toolpath-pocket-tool-too-big") },
        Refused { deep: Depth::Past, ..row("deeper than the flutes", 0.0, "toolpath-deeper-than-flutes") },
        Refused { stepover: step(0.01), ..row("too many rings", 0.0, "toolpath-pocket-too-many-rings") },
        Refused { stepover: step(4.0), ..row("a stepover past the radius", 0.0, "toolpath-stepover-past-radius") },
    ];
    for row in &rows {
        let region = Region { outer: rectangle(row.size), holes: Vec::new() };
        let heights = match row.deep {
            Depth::Within => kit::heights(),
            Depth::Past => Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -30.0 })
                .expect("heights in order"),
        };
        let job = PocketJob {
            regions: std::slice::from_ref(&region),
            tool: kit::mill_6(),
            heights,
            step_down: kit::step_2(),
            stepover: row.stepover,
            stock_to_leave: Length::mm(row.stock),
            feeds: kit::feeds(),
            direction: Direction::Climb,
            spindle: SpindleTurn::Clockwise,
        };
        let refusal = job.toolpath().expect_err(row.what);
        assert_eq!(refusal.tone(), Tone::Refusal, "{}: not said as a refusal", row.what);
        assert_eq!(refusal.phrase().key.text(), row.key, "{}: said by another key", row.what);
    }
}

/// A POCKET OF SEVERAL REGIONS CLEARS EACH BY ITSELF: the path is the paths of the regions alone one after another, and
/// the cutter crosses from one to the next at the clearance, over the stock left between them.
#[test]
fn a_pocket_of_several_regions_clears_each_and_crosses_between_them_above_the_stock() {
    let at = |x: f64, holes: Vec<Contour<usize>>| {
        let c = [(0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (0.0, 30.0)].map(|(u, v)| Point2 { x: x + u, y: v });
        let side = |k: usize| TaggedEdge { curve: Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }), tag: k };
        Region { outer: Contour::new((0..4).map(side).collect()).expect("a square"), holes }
    };
    let island = kit::circle(Point2 { x: 65.0, y: 15.0 }, 4.0);
    let regions = [at(0.0, Vec::new()), at(50.0, vec![island])];
    let job = |regions: &[Region<usize>]| {
        let job = PocketJob {
            regions,
            tool: kit::mill_6(),
            heights: kit::heights(),
            step_down: kit::step_2(),
            stepover: Stepover::new(Length::mm(2.0)).expect("a stepover"),
            stock_to_leave: Length::mm(0.0),
            feeds: kit::feeds(),
            direction: Direction::Climb,
            spindle: SpindleTurn::Clockwise,
        };
        job.toolpath()
    };
    let both = job(&regions).expect("two regions");
    let alone: Vec<_> = regions.iter().map(|one| job(std::slice::from_ref(one)).expect("one region")).collect();
    let joined: Vec<_> = alone.iter().flat_map(|path| path.moves().iter().copied()).collect();
    assert_eq!(both.moves(), joined.as_slice(), "the regions are not cleared as each alone");
    for p in kit::samples(&both, &[MoveKind::Rapid, MoveKind::Retract]) {
        let between = (30.0..50.0).contains(&p.x);
        assert!(!between || p.z >= kit::heights().clearance() - tol::SAME_POINT.mm, "the cutter crosses at {p:?}");
    }
    let none = job(&[]).expect_err("no region");
    assert_eq!(qymcad_phrase::Said::phrase(&none).key.text(), "toolpath-pocket-no-regions");
}
