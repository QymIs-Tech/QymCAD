//! AN ADAPTIVE POCKET HOLDS ITS LOAD, over generated rectangles with a round island or none, every load from a tenth to
//! two thirds of the radius of the 6 mm cutter, both directions, every way down, lifted between levels or staying down,
//! with a finishing pass and without, its walls led onto by arcs or not: the path run over a block of material
//! ([`BlockLeft`]), no straight cut ends with more of the leading half of the cutter in the material than the angle of
//! its load and the reading of it, but the finishing ring; every place the cutter can reach is cut down to the bottom;
//! every cut keeps the radius of the cutter off the walls and the island; the cutter goes down by a ramp or a helix
//! where one is asked and never straight into the material, and crosses the floor only where it is cut, to a cell; the
//! finishing ring is come onto by an arc along it; the same pocket asked twice is the same path. A load too small to be
//! walked is refused by its own key.

use proptest::prelude::*;
use qymcad_curve2::arrange::Region;
use qymcad_math::{Angle, Length, Point2, Point3, Span3, Vec2, tol};
use qymcad_toolpath::{
    Between, BlockAsk, BlockLeft, Bottom, ClearBy, CutterSwept, Direction, Entry, EntrySlope, FinishStock, HelixEntry,
    Lead, LeadSize, Leads, Leg, Motion, MoveKind, PocketJob, Start, Stepover, Sweep3, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The side of a cell of the block the path is run over, mm: a thirtieth of the radius of the cutter, as the walk reads
/// the material.
const CELL: f64 = 0.1;

/// Points of the leading half of the cutter its engagement is read at, two cells inside its rim: material the cutter
/// takes stands nearer its centre than its radius, while at a corner of the pocket the rim only touches what no place
/// of the centre reaches - read on the rim itself, that touch counted 60 deg at a corner of a load of 26 deg. The walk
/// reads a cell inside the rim on a grid of its own; a crescent a cell thick, left between two steps into a corner,
/// falls on the two grids by chance (24 deg on the walk's, 32 deg on the block's at a load of 26 deg), and read two
/// cells in, only what is thicker than the walk can tell counts.
const RIM: u32 = 180;

/// What the engagement read on the block may pass the load by, radians: two readings of the walk (4 deg) and a cell
/// at the rim (2 deg).
const READING: f64 = 6.0 * std::f64::consts::PI / 180.0;

/// What a path is held to: the angle of its load, radians, the stock its finishing ring takes, mm, and the way down
/// asked.
#[derive(Clone, Copy)]
struct Held {
    load: f64,
    finish: f64,
    down: Down,
}

/// The way down a case asks.
#[derive(Clone, Copy, Debug)]
enum Down {
    Ramp,
    Helix,
    Plunge,
}

/// What is pocketed.
#[derive(Clone, Copy, Debug)]
struct Case {
    size: Vec2,
    /// A round island at the middle of the rectangle, by its radius.
    island: Option<f64>,
    /// The load, a share of the radius of the cutter.
    share: f64,
    /// What is left for a finishing pass, mm.
    finish: Option<f64>,
    direction: Direction,
    down: Down,
    between: Between,
    /// The radius of the arcs the walls are come onto and left by, mm; none for straight across.
    lead: Option<f64>,
}

fn case() -> impl Strategy<Value = Case> {
    (
        16.0..36.0f64,
        14.0..28.0f64,
        prop_oneof![Just(None), (2.0..3.5f64).prop_map(Some)],
        0.1..0.66f64,
        prop_oneof![Just(None), (0.3..1.0f64).prop_map(Some)],
        prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
        prop_oneof![Just(Down::Ramp), Just(Down::Helix), Just(Down::Plunge)],
        prop_oneof![Just(Between::Lift), Just(Between::StayDown)],
        prop_oneof![Just(None), (0.3..2.0f64).prop_map(Some)],
    )
        .prop_map(|(x, y, island, share, finish, direction, down, between, lead)| {
            // an island only where a cutter passes round it on every side
            let island = island.filter(|_| x.min(y) >= 26.0);
            Case { size: Vec2 { x, y }, island, share, finish, direction, down, between, lead }
        })
}

/// The region of `case`.
fn region_of(case: &Case) -> Region<usize> {
    let middle = Point2 { x: case.size.x / 2.0, y: case.size.y / 2.0 };
    let holes = case.island.map(|radius| kit::circle(middle, radius)).into_iter().collect();
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: case.size.x, y: 0.0 },
        Point2 { x: case.size.x, y: case.size.y },
        Point2 { x: 0.0, y: case.size.y },
    ];
    Region { outer: kit::polygon(&corners), holes }
}

/// The adaptive pocket of `case`.
fn job_of<'a>(case: &Case, regions: &'a [Region<usize>]) -> PocketJob<'a, usize> {
    let radius = kit::mill_6().radius().mm;
    let load = Stepover::new(Length::mm(radius * case.share)).expect("a load above zero");
    let entry = match case.down {
        Down::Ramp => Entry::Ramp(EntrySlope::DEFAULT),
        Down::Helix => Entry::Helix(HelixEntry::new(Length::mm(1.5), EntrySlope::DEFAULT).expect("a helix")),
        Down::Plunge => Entry::Plunge,
    };
    let finish = case.finish.map(|layer| FinishStock::new(Length::mm(layer)).expect("a layer above zero"));
    let by_arc = case.lead.map_or(Lead::Direct, |r| Lead::Arc(LeadSize::new(Length::mm(r)).expect("a lead")));
    PocketJob {
        leads: Leads { lead_in: by_arc, lead_out: by_arc },
        clearing: ClearBy::Adaptive,
        entry,
        finish,
        direction: case.direction,
        between: case.between,
        ..kit::pocket(regions, load)
    }
}

/// The block the pocket of `region` is cut from: its box from the bottom of the cut up to the top.
fn block_of(region: &Region<usize>) -> BlockLeft {
    let heights = kit::heights();
    let size = region.outer.bounds().size();
    let span = Span3 {
        min: Point3 { x: 0.0, y: 0.0, z: heights.bottom() - 1.0 },
        max: Point3 { x: size.x, y: size.y, z: heights.top() },
    };
    BlockLeft::whole(BlockAsk { span, cell: Length::mm(CELL) }).expect("a block")
}

/// The arc of the leading half of the 6 mm cutter at the end of the straight move `leg`, from `from`, that lies in
/// what is left of the material over its level, within the walls of `region`.
fn engaged(left: &BlockLeft, region: &Region<usize>, leg: &Leg<'_>, from: Point3) -> f64 {
    let to = leg.step.to();
    let heading = (to.flat() - from.flat()).heading().to_radians();
    let radius = kit::mill_6().radius().mm - 2.0 * CELL;
    let within = |p: Point2| region.contains(p) && region.distance_to(p).is_some_and(|off| off > CELL);
    let buried = (0..RIM)
        .map(|k| heading - std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * (f64::from(k) + 0.5) / f64::from(RIM))
        .map(|angle| to.flat() + Vec2::at_heading(Angle::radians(angle)) * radius)
        .filter(|p| within(*p))
        .filter(|p| {
            let cell = left.grid().cell_under(*p);
            cell.and_then(|cell| left.height(cell)).is_some_and(|height| f64::from(height) > to.z + 0.01)
        })
        .count();
    std::f64::consts::PI * f64::from(u32::try_from(buried).expect("a count")) / f64::from(RIM)
}

/// The path run over the block of `region`: no straight cut engaged past `load`, no way over the floor through the
/// material, no plunge into it unless plunging was asked, and the block left. A way over the floor and a plunge are
/// read by a cutter a cell narrower: the walk knows the material to a cell, and a way along a wall the rings have not
/// run yet shaves what it left there, 0.01 mm thick; a plunge at a corner of the centres stands over a crescent of
/// the corner no step before reached whole, thinner than a cell.
fn run_over(path: &Toolpath, region: &Region<usize>, held: Held) -> Result<BlockLeft, TestCaseError> {
    let Held { load, finish, down } = held;
    let radius = kit::mill_6().radius().mm;
    // the finishing ring alone runs nearer the walls than the stock it takes: it takes that stock as asked, a whole
    // inner corner of it at once, not by the load, and is led in across it - to the start of its lead, which stands in
    // the stock where the lead is narrower than it (a lead of 0.68 mm in a stock of 0.95 mm)
    let nearest_cleared = radius + finish - tol::OFFSET.mm;
    let finishing = |p: Point2| finish > 0.0 && region.distance_to(p).is_some_and(|off| off < nearest_cleared);
    let mut left = block_of(region);
    let cutter = CutterSwept { radius: kit::mill_6().radius(), bottom: Bottom::Flat };
    let narrower = CutterSwept { radius: Length::mm(kit::mill_6().radius().mm - CELL), bottom: Bottom::Flat };
    for leg in path.legs() {
        let Start::At(from) = leg.start else { continue };
        let over_the_floor =
            leg.course().filter(|_| leg.step.kind() == MoveKind::LeadIn && !finishing(leg.step.to().flat()));
        if let Some(course) = over_the_floor {
            let met = left.met(&Sweep3::new(course, narrower));
            prop_assert_eq!(met.lowered, 0, "across the floor to {:?} through the material", leg.step.to());
        }
        let plunged = leg.course().filter(|_| leg.step.kind() == MoveKind::Plunge && !matches!(down, Down::Plunge));
        if let Some(course) = plunged {
            let met = left.met(&Sweep3::new(course, narrower));
            prop_assert_eq!(met.lowered, 0, "straight down into the material at {:?}", leg.step.to());
        }
        let straight = matches!(leg.step.motion(), Motion::Line { .. });
        if leg.step.kind() == MoveKind::Cut
            && straight
            && !finishing(leg.step.to().flat())
            && from.flat().distance(leg.step.to().flat()) > tol::SAME_POINT.mm
        {
            let found = engaged(&left, region, &leg, from);
            prop_assert!(
                found <= load + READING,
                "a cut to {:?} engaged {} deg over a load of {} deg",
                leg.step.to(),
                found.to_degrees(),
                load.to_degrees()
            );
        }
        if let Some(course) = leg.course() {
            left.cut(&Sweep3::new(course, cutter));
        }
    }
    Ok(left)
}

/// The pocket of `case` cut as an adaptive one should be.
fn held_as_it_should(case: &Case) -> Result<(), TestCaseError> {
    let regions = [region_of(case)];
    let region = &regions[0];
    let job = job_of(case, &regions);
    let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    prop_assert_eq!(&path, &job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?, "twice");
    let radius = kit::mill_6().radius().mm;
    let load = (1.0 - case.share).acos();
    let left = run_over(&path, region, Held { load, finish: case.finish.unwrap_or(0.0), down: case.down })?;
    // every place the centre of the cutter reaches is cut to the bottom, the walls a cell inside its reach
    let reach = region.shrunk(Length::mm(radius)).expect("the region shrunk");
    let bottom = kit::heights().bottom();
    let grid = left.grid();
    for row in 0..grid.rows() {
        for column in 0..grid.columns() {
            let cell = qymcad_toolpath::CellAt { column, row };
            let p = grid.middle_of(cell);
            let reached = reach
                .iter()
                .any(|room| room.contains(p) || room.distance_to(p).is_some_and(|off| off <= radius - 2.0 * CELL));
            if region.contains(p) && reached {
                let height = left.height(cell).map_or(f64::INFINITY, f64::from);
                prop_assert!(height <= bottom + 0.01, "material left at {:?}: {}", p, height);
            }
        }
    }
    for p in kit::samples(&path, &[MoveKind::Cut, MoveKind::Ramp, MoveKind::LeadIn, MoveKind::LeadOut]) {
        let flat = p.flat();
        prop_assert!(region.contains(flat), "a cut stands out of the pocket: {:?}", flat);
        let off = region.distance_to(flat).unwrap_or(f64::INFINITY);
        prop_assert!(off >= radius - tol::OFFSET.mm - tol::SAG_MIN.mm, "a cut gouges: the centre {} off a wall", off);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    #[test]
    fn an_adaptive_pocket_holds_its_load_clears_what_the_cutter_reaches_and_gouges_nothing(case in case()) {
        held_as_it_should(&case)?;
    }
}

/// A pocket whose steps round its island stood on the ring round it: a step of 0.75 mm along a ring of 5 mm is a chord
/// 0.014 mm nearer the island, past what a place of the centre may stand under its distance.
#[test]
fn a_step_along_the_ring_round_an_island_keeps_off_the_island() {
    let case = |size, share, direction| Case {
        size,
        island: Some(2.0),
        share,
        finish: None,
        direction,
        down: Down::Ramp,
        between: Between::Lift,
        lead: None,
    };
    for case in [
        case(Vec2 { x: 34.582, y: 26.630 }, 0.33377, Direction::Climb),
        case(Vec2 { x: 28.783, y: 27.321 }, 0.33253, Direction::Conventional),
    ] {
        held_as_it_should(&case).unwrap_or_else(|fault| panic!("{case:?}: {fault}"));
    }
}

#[test]
fn the_finishing_ring_is_come_onto_by_an_arc_along_it() {
    let radius = kit::mill_6().radius().mm;
    let finish = 0.5;
    for direction in [Direction::Climb, Direction::Conventional] {
        let case = Case {
            size: Vec2 { x: 34.0, y: 28.0 },
            island: Some(3.0),
            share: 0.4,
            finish: Some(finish),
            direction,
            down: Down::Ramp,
            between: Between::Lift,
            lead: None,
        };
        let regions = [region_of(&case)];
        let path = job_of(&case, &regions).toolpath().expect("a pocket");
        let on_ring =
            |p: Point3| regions[0].distance_to(p.flat()).is_some_and(|off| (off - radius).abs() < tol::OFFSET.mm);
        let mut landed = 0;
        let legs: Vec<Leg<'_>> = path.legs().collect();
        for pair in legs.windows(2) {
            let [before, ring] = pair else { continue };
            let Start::At(at) = ring.start else { continue };
            let begins = before.step.kind() == MoveKind::LeadIn && ring.step.kind() == MoveKind::Cut;
            if !(begins && on_ring(at) && on_ring(ring.step.to())) {
                continue;
            }
            landed += 1;
            let Motion::Arc { arc, .. } = before.step.motion() else {
                panic!("{direction:?}: the ring at {at:?} is come onto by {:?}", before.step.motion())
            };
            let Some(course) = ring.course() else { panic!("a cut from nowhere") };
            let soon = course.laid(tol::SAG_MIN)[1];
            let along = (soon.flat() - at.flat()).unit().expect("a way").get();
            let out = (arc.centre - at.flat()).unit().expect("a radius").get();
            assert!(along.dot(out).abs() < 0.05, "{direction:?}: the arc meets the ring at {at:?} across it");
        }
        // the ring round the walls and the one round the island
        assert_eq!(landed, 2, "{direction:?}: the finishing rings come onto");
        held_as_it_should(&case).unwrap_or_else(|fault| panic!("{case:?}: {fault}"));
    }
}

#[test]
fn a_load_too_small_to_walk_is_refused_by_its_own_key() {
    use qymcad_phrase::{Said as _, Tone};
    let case = Case {
        size: Vec2 { x: 40.0, y: 30.0 },
        island: None,
        share: 0.0005,
        finish: None,
        direction: Direction::Climb,
        down: Down::Ramp,
        between: Between::Lift,
        lead: None,
    };
    let regions = [region_of(&case)];
    let refusal = job_of(&case, &regions).toolpath().expect_err("a load of a thousandth of a millimetre");
    assert_eq!(refusal.tone(), Tone::Refusal);
    assert_eq!(refusal.phrase().key.text(), "toolpath-pocket-too-many-steps");
}
