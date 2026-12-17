//! A POCKET CLEARS ITS REGION AND NOTHING MORE, over generated rectangles and pairs of rooms joined by a neck, each
//! with up to two round islands, every corner of the 6 mm cutter short of a ball, every stepover up to the radius of
//! its flat, both directions, with a finishing pass and without: every cut keeps the cutter's radius off the walls
//! and the islands, every cut keeps its nearest wall on the hand its direction asks, every place the cutter can reach
//! is cut level at the bottom by the flat of its tip, the cutter goes down into the material by a ramp of 3 deg and
//! never straight, it rises from the floor only to go down another ramp, and crosses the floor only where it is cut,
//! no move goes below the bottom, and the same pocket asked twice is the same path. Every refusal of a pocket is met
//! by its own input and said by its own key.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_math::{Length, Point2, Vec2, tol};
use qymcad_toolpath::{
    Direction, Entry, EntrySlope, FinishStock, HelixEntry, MoveKind, PocketJob, RunKind, SpindleTurn, Stepover,
};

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

/// The outline pocketed, within a rectangle from the origin.
#[derive(Clone, Copy, Debug)]
enum Outline {
    /// The rectangle itself.
    Room,
    /// Two rooms, the left and the right two fifths of it, joined along its middle by a neck this wide: narrower than
    /// the 6 mm cutter it parts the pocket in two.
    Rooms { neck: f64 },
}

impl Outline {
    /// The outline within the rectangle of `size`, counter-clockwise.
    fn within(self, size: Vec2) -> Contour<usize> {
        let Outline::Rooms { neck } = self else { return rectangle(size) };
        let [left, right] = [0.4 * size.x, 0.6 * size.x];
        let [low, high] = [0.5 * (size.y - neck), f64::midpoint(size.y, neck)];
        let lower = [(0.0, 0.0), (left, 0.0), (left, low), (right, low), (right, 0.0), (size.x, 0.0)];
        let upper = [(size.x, size.y), (right, size.y), (right, high), (left, high), (left, size.y), (0.0, size.y)];
        let corners: Vec<Point2> = lower.into_iter().chain(upper).map(|(x, y)| Point2 { x, y }).collect();
        kit::polygon(&corners)
    }
}

/// What is pocketed: the outline within the rectangle, its islands, the corner of the cutter, the stepover as a share
/// of the radius of its flat, the way.
#[derive(Clone, Debug)]
struct Case {
    size: Vec2,
    outline: Outline,
    islands: Vec<Island>,
    corner: f64,
    share: f64,
    /// What is left for a finishing pass, as a share of the radius of its flat.
    finish: Option<f64>,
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
        prop_oneof![Just(Outline::Room), (3.0..25.0f64).prop_map(|neck| Outline::Rooms { neck })],
        prop::collection::vec((0.15..0.85f64, 0.25..0.75f64, 1.0..5.0f64), 0..3),
        prop_oneof![Just(0.0), 0.2..2.0f64],
        0.2..1.0f64,
        prop_oneof![Just(None), (0.02..1.0f64).prop_map(Some)],
        prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
    )
        .prop_map(|(x, y, outline, drawn, corner, share, finish, direction)| {
            let size = Vec2 { x, y };
            let walls = outline.within(size);
            let mut islands: Vec<Island> = Vec::new();
            for (u, v, radius) in drawn {
                let island = Island { centre: Point2 { x: u * x, y: v * y }, radius };
                let off = |other: &Island| other.centre.distance(island.centre) > other.radius + radius + 2.0;
                let in_room = walls.contains(island.centre)
                    && walls.distance_to(island.centre).is_some_and(|wall| wall > radius + 1.0);
                if in_room && islands.iter().all(off) {
                    islands.push(island);
                }
            }
            Case { size, outline, islands, corner, share, finish, direction }
        })
}

/// How far `p` stands from `segment`.
fn to_segment(p: Point2, segment: Segment2) -> f64 {
    Curve::Line(segment).nearest(p).point.distance(p)
}

/// The pocket of `case` cut as it should be.
fn cleared_as_it_should(case: &Case) -> Result<(), TestCaseError> {
    let holes = case.islands.iter().map(|island| kit::circle(island.centre, island.radius)).collect();
    let region = Region { outer: case.outline.within(case.size), holes };
    let tool = kit::mill_rounded(case.corner);
    let radius = tool.radius().mm;
    let flat = tool.flat_radius().mm;
    let stepover = Stepover::new(Length::mm(flat * case.share))
        .map_err(|refused| TestCaseError::fail(format!("a stepover within the flat refused: {refused:?}")))?;
    let finish = case.finish.map(|share| FinishStock::new(Length::mm(flat * share)).expect("a layer above zero"));
    let plain = kit::pocket(std::slice::from_ref(&region), stepover);
    let job = PocketJob { tool, finish, direction: case.direction, ..plain };
    let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    prop_assert_eq!(&path, &job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?, "twice");
    let heights = kit::heights();
    let widest = flat * case.share.max(case.finish.unwrap_or(0.0));
    let widest = Stepover::new(Length::mm(widest)).expect("a step above zero");
    prop_assert_eq!(
        kit::plunged_into_solid(&path, heights.top(), Length::mm(radius)),
        None,
        "straight down into the material"
    );
    prop_assert_eq!(
        kit::crossed_the_solid(&path, widest, Length::mm(radius)),
        None,
        "a way across the floor goes through the material"
    );
    prop_assert_eq!(kit::rises_for_nothing(&path), 0, "the cutter rises with the floor open");
    // thirty laps at most: round a loop too short for them, a nook cut off by an island, the ramp is as steep as they
    // make it
    let loops = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == RunKind::Cut);
    let round = loops.map(|run| run.points.windows(2).map(|pair| pair[0].distance(pair[1])).sum::<f64>());
    let steepest = kit::GENTLE.max(kit::step_2().length().mm / (30.0 * round.fold(f64::INFINITY, f64::min)));
    let steep = kit::steepest_ramp(&path);
    prop_assert!(steep > 0.0 && steep <= 1.01 * steepest, "the ramp goes {} down a millimetre", steep);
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
    // every place the cutter's centre may stand on is within the flat of a cut at the bottom: the runs of cuts at the
    // bottom, each joined only within itself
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
            prop_assert!(near <= flat + tol::SAG_MIN.mm, "a reachable place {:?} is left {} from every cut", p, near);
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

/// THE CUTTER CROSSES OVER THE FLOOR IN TWO ROOMS WITH AN ISLAND IN EACH, where the loops of a ring lie beside the
/// rooms on either side of the neck, and round a grid of islands, whose rings close round the places between them.
#[test]
fn two_rooms_with_islands_and_a_room_of_a_grid_are_cleared_without_rising() {
    let island = |x: f64, y: f64, radius: f64| Island { centre: Point2 { x, y }, radius };
    for share in [0.2, 0.35, 0.5, 0.7, 0.95] {
        for neck in [8.0, 14.0, 22.0] {
            for (shift, finish) in [(-9.0, None), (-3.0, Some(0.1)), (0.0, None), (6.0, Some(0.9))] {
                let islands = vec![island(16.0, 30.0 + shift, 2.0), island(64.0, 30.0 - shift, 3.0)];
                let size = Vec2 { x: 80.0, y: 60.0 };
                let outline = Outline::Rooms { neck };
                let case = Case { size, outline, islands, corner: 0.0, share, finish, direction: Direction::Climb };
                cleared_as_it_should(&case).unwrap_or_else(|why| panic!("{why} in {case:?}"));
            }
        }
    }
    let place = |k: u32| 10.0 + 10.0 * f64::from(k);
    let islands = (0..25).map(|k| island(place(k % 5), place(k / 5), 1.0)).collect();
    let size = Vec2 { x: 60.0, y: 60.0 };
    let direction = Direction::Conventional;
    let case = Case { size, outline: Outline::Room, islands, corner: 1.0, share: 0.5, finish: Some(0.1), direction };
    cleared_as_it_should(&case).unwrap_or_else(|why| panic!("{why} with a grid of islands"));
}

/// One refusal of the pocket: the job that meets it and the key it is said by.
struct Refused {
    what: &'static str,
    stepover: Stepover,
    stock: f64,
    finish: Option<f64>,
    size: Vec2,
    entry: Entry,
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
    let ramp = Entry::Ramp(EntrySlope::DEFAULT);
    let helix = HelixEntry::new(Length::mm(4.0), EntrySlope::DEFAULT).expect("a helix");
    let row = |what, stock, key| Refused {
        what,
        stepover: step(2.0),
        stock,
        finish: None,
        size: room,
        entry: ramp,
        deep: Depth::Within,
        key,
    };
    let rows = [
        row("stock past the tool", -3.5, "toolpath-stock-past-tool"),
        row("stock not a number", f64::NAN, "toolpath-not-finite"),
        Refused { size: Vec2 { x: 5.0, y: 5.0 }, ..row("tool too big", 0.0, "toolpath-pocket-tool-too-big") },
        Refused {
            size: Vec2 { x: 12.0, y: 40.0 },
            entry: Entry::Helix(helix),
            ..row("a helix too wide", 0.0, "toolpath-pocket-helix-too-wide")
        },
        Refused { deep: Depth::Past, ..row("deeper than the flutes", 0.0, "toolpath-deeper-than-flutes") },
        Refused { stepover: step(0.01), ..row("too many rings", 0.0, "toolpath-pocket-too-many-rings") },
        Refused { finish: Some(3.2), ..row("a finish past the flat", 0.0, "toolpath-finish-past-ring") },
        Refused { stepover: step(4.0), ..row("a stepover past the flat", 0.0, "toolpath-stepover-past-ring") },
    ];
    for row in &rows {
        let region = Region { outer: rectangle(row.size), holes: Vec::new() };
        let heights = match row.deep {
            Depth::Within => kit::heights(),
            Depth::Past => Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -30.0 })
                .expect("heights in order"),
        };
        let job = PocketJob {
            heights,
            stock_to_leave: Length::mm(row.stock),
            finish: row.finish.map(|layer| FinishStock::new(Length::mm(layer)).expect("a layer above zero")),
            entry: row.entry,
            ..kit::pocket(std::slice::from_ref(&region), row.stepover)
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
    let step = Stepover::new(Length::mm(2.0)).expect("a stepover");
    let job = |regions: &[Region<usize>]| kit::pocket(regions, step).toolpath();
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

/// A FINISHING PASS RUNS THE WALLS ONCE, AT THE FULL DEPTH: over a room with an island, every level before the last
/// keeps the layer off the walls and the island, and the last runs both at their line, reached over the floor. Where
/// the layer leaves no room - a neck the cutter just passes - the outline is run at every level, and the island once.
#[test]
fn a_finishing_pass_runs_the_walls_once_at_the_full_depth_and_a_tight_outline_at_every_level() {
    struct Row {
        outline: Outline,
        /// How many levels run along the outline, and along the island.
        round: [usize; 2],
    }
    let finish = 0.4;
    let island = Island { centre: Point2 { x: 14.0, y: 20.0 }, radius: 2.0 };
    let size = Vec2 { x: 80.0, y: 40.0 };
    let levels = kit::heights().levels(kit::step_2()).expect("the levels").len();
    for Row { outline, round } in [
        Row { outline: Outline::Room, round: [1, 1] },
        Row { outline: Outline::Rooms { neck: 6.4 }, round: [levels, 1] },
    ] {
        let region = Region { outer: outline.within(size), holes: vec![kit::circle(island.centre, island.radius)] };
        let step = Stepover::new(Length::mm(2.0)).expect("a stepover");
        let layer = FinishStock::new(Length::mm(finish)).expect("a layer");
        let job = PocketJob { finish: Some(layer), ..kit::pocket(std::slice::from_ref(&region), step) };
        let path = job.toolpath().expect("the pocket");
        assert_eq!(kit::rises_for_nothing(&path), 0, "the cutter rises with the floor open: {outline:?}");
        let cuts = kit::samples(&path, &[MoveKind::Cut]);
        let found = [&region.outer, &region.holes[0]].map(|wall| {
            let along = |p: &&qymcad_math::Point3| {
                wall.distance_to(p.flat()).is_some_and(|off| off < 3.0 + finish - 2.0 * tol::SAG_MIN.mm)
            };
            let mut deep: Vec<f64> = cuts.iter().filter(along).map(|p| p.z).collect();
            deep.sort_by(f64::total_cmp);
            deep.dedup_by(|a, b| (*a - *b).abs() < tol::WELD.mm);
            assert!((deep[0] - kit::heights().bottom()).abs() < tol::WELD.mm, "{outline:?}: not at the bottom");
            deep.len()
        });
        assert_eq!(found, round, "{outline:?}: levels run along the outline and along the island");
    }
}

/// A ROUND POCKET LITTLE WIDER THAN ITS CUTTER IS GONE DOWN INTO NO STEEPER WITH A FINISHING PASS THAN WITHOUT,
/// whatever the pass takes: the ramp never goes round a sliver the pass leaves in the middle.
#[test]
fn a_finishing_pass_makes_no_ramp_of_a_small_round_pocket_steeper() {
    let step = Stepover::new(Length::mm(1.5)).expect("a stepover");
    for diameter in [6.6, 7.0, 8.0, 10.0, 14.0] {
        let round = kit::circle(Point2::ORIGIN, diameter / 2.0);
        let region = Region { outer: round, holes: Vec::new() };
        let ramp = |finish: Option<f64>| {
            let finish = finish.map(|mm| FinishStock::new(Length::mm(mm)).expect("a layer"));
            let job = PocketJob { finish, ..kit::pocket(std::slice::from_ref(&region), step) };
            let path = job.toolpath().expect("the pocket");
            assert_eq!(kit::plunged_into_solid(&path, kit::heights().top(), Length::mm(3.0)), None, "{diameter}");
            kit::steepest_ramp(&path)
        };
        let plain = ramp(None).max(kit::GENTLE);
        for finish in [0.1, 0.25, 0.4, 0.45, 0.49, 0.8, 1.5, 2.9] {
            let found = ramp(Some(finish));
            assert!(found <= 1.01 * plain, "{diameter} mm, {finish} left: {found} down a millimetre, {plain} without");
        }
    }
}
