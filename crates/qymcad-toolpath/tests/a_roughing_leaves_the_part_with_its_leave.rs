//! A ROUGHING BY LAYERS TAKES EVERYTHING ITS CUTTER REACHES AT ITS LEVELS AND NOTHING OF THE PART, over generated parts
//! (a boss on a slab, a dome, a slope, a closed hollow with an island) in every form of stock (a box, a bar standing
//! and lying, a sheet far wider than the part, what a cut before left), by rings and adaptive, flat and round corners,
//! leaves on walls and floors, fine steps and none, by region and by depth: the tip never stands under the drop of the
//! cutter on the part with its leave, no rapid meets material, the cutter is never fed straight down into it, no move
//! cuts deeper than the step, and no cell is left over the lowest level a cutter covering it could stand at.

use proptest::prelude::*;
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Length, Point2, Point3, Span3};
use qymcad_mesh::{Mesh, Triangle3};
use qymcad_phrase::{Phrase, Said};
use qymcad_toolpath::{
    Between, BlockAsk, BlockLeft, Bottom, CellAt, ClearBy, CutterSwept, Direction, Dropped, Entry, EntrySlope,
    FlatLevels, Heights, HeightsSpec, Leave, MoveKind, RoughJob, RoughOrder, RoughRefusal, SpindleTurn, StepDown,
    Stepover, Surface, Sweep3,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
#[expect(dead_code, reason = "each probe of a path over a surface takes what it needs of the parts")]
#[path = "common/parts.rs"]
mod parts;

use parts::{Ring, turned};

fn never() -> bool {
    false
}

/// How far the tip may stand under its drop, mm: what the outline of a level strays by.
const STRAYS: f64 = 0.03;
/// The side of a cell of the stock, mm.
const CELL: f64 = 0.25;

/// The ridges between the rings of a level, as a share of the step: what the next move there may meet.
const MOST_RIDGE: f64 = 0.1;

/// The top of the stock and the lowest level, over the zero at the bottom of the part.
const TOP: f64 = 16.0;

fn cuboid([min, max]: [[f64; 3]; 2]) -> Vec<Triangle3> {
    let at = |p: [f64; 3]| Point3 { x: p[0], y: p[1], z: p[2] };
    Mesh::cuboid(Span3 { min: at(min), max: at(max) }).expect("a box").placed_triangles().collect()
}

/// The sides a round body is laid in.
const SIDES: u32 = 48;

/// What is roughed.
#[derive(Clone, Copy, Debug)]
enum Part {
    /// A boss 20 x 14 on a slab 40 x 30.
    Boss { slab: f64, top: f64 },
    /// A dome on a slab.
    Dome { radius: f64 },
    /// A cone frustum, steep or flat.
    Slope { foot: f64, head: f64 },
    /// A block with a hollow 30 x 22 in it and a post standing in the hollow.
    Hollow { floor: f64, post: f64 },
    /// Two level floors side by side.
    Terraces { low: f64, high: f64 },
}

impl Part {
    fn triangles(self) -> Vec<Triangle3> {
        let ring = |r, z| Ring { r, z };
        match self {
            Part::Boss { slab, top } => {
                [cuboid([[-20.0, -15.0, 0.0], [20.0, 15.0, slab]]), cuboid([[-10.0, -7.0, 0.0], [10.0, 7.0, top]])]
                    .concat()
            }
            Part::Dome { radius } => {
                let turn = |k: u32| f64::from(k) / 12.0 * std::f64::consts::FRAC_PI_2;
                let outline: Vec<Ring> =
                    (0..=12).map(|k| ring(radius * turn(k).cos(), 2.0 + 0.8 * radius * turn(k).sin())).collect();
                [cuboid([[-18.0, -15.0, 0.0], [18.0, 15.0, 2.0]]), turned(&outline, SIDES)].concat()
            }
            Part::Slope { foot, head } => turned(&[ring(foot, 0.0), ring(head, 13.0), ring(0.0, 13.0)], SIDES),
            Part::Hollow { floor, post } => [
                cuboid([[-20.0, -16.0, 0.0], [20.0, 16.0, floor]]),
                cuboid([[-20.0, -16.0, 0.0], [-15.0, 16.0, 14.0]]),
                cuboid([[15.0, -16.0, 0.0], [20.0, 16.0, 14.0]]),
                cuboid([[-20.0, -16.0, 0.0], [20.0, -11.0, 14.0]]),
                cuboid([[-20.0, 11.0, 0.0], [20.0, 16.0, 14.0]]),
                turned(&[ring(3.0, 0.0), ring(3.0, post), ring(0.0, post)], SIDES),
            ]
            .concat(),
            Part::Terraces { low, high } => {
                [cuboid([[-20.0, -15.0, 0.0], [0.0, 15.0, low]]), cuboid([[0.0, -15.0, 0.0], [20.0, 15.0, high]])]
                    .concat()
            }
        }
    }
}

/// The stock it stands in.
#[derive(Clone, Copy, Debug)]
enum StockOf {
    Block {
        margin: f64,
    },
    StandingBar,
    LyingBar,
    Sheet,
    /// A block a groove was cut across before.
    Rest,
}

fn stock(of: StockOf) -> BlockLeft {
    let ask = |x: f64, y: f64, bottom: f64, top: f64| BlockAsk {
        span: Span3 { min: Point3 { x: -x, y: -y, z: bottom }, max: Point3 { x, y, z: top } },
        cell: Length::mm(CELL),
    };
    let laid = match of {
        StockOf::Block { margin } => BlockLeft::whole(ask(20.0 + margin, 16.0 + margin, 0.0, TOP)),
        StockOf::StandingBar => {
            BlockLeft::topped(ask(27.0, 27.0, 0.0, TOP), |at| (at.x.hypot(at.y) <= 27.0).then_some(TOP))
        }
        StockOf::LyingBar => BlockLeft::topped(ask(23.0, 20.0, -24.0, TOP), |at| {
            (at.y.abs() <= 20.0).then(|| (400.0 - at.y * at.y).sqrt() - 4.0)
        }),
        StockOf::Sheet => BlockLeft::whole(ask(60.0, 45.0, 0.0, TOP)),
        StockOf::Rest => {
            BlockLeft::topped(ask(23.0, 19.0, 0.0, TOP), |at| Some(if at.x > 4.0 && at.x < 16.0 { 9.0 } else { TOP }))
        }
    };
    laid.expect("a stock")
}

#[derive(Clone, Copy, Debug)]
struct Case {
    part: Part,
    stock: StockOf,
    corner: f64,
    share: f64,
    leave: Leave,
    step: f64,
    fine: Option<f64>,
    clearing: ClearBy,
    order: RoughOrder,
    between: Between,
    direction: Direction,
}

fn part() -> impl Strategy<Value = Part> {
    prop_oneof![
        (1.0..6.0f64, 8.0..13.0f64).prop_map(|(slab, top)| Part::Boss { slab, top }),
        (8.0..14.0f64).prop_map(|radius| Part::Dome { radius }),
        (12.0..19.0f64, 2.0..11.0f64).prop_map(|(foot, head)| Part::Slope { foot, head }),
        (2.0..8.0f64, 4.0..13.0f64).prop_map(|(floor, post)| Part::Hollow { floor, post }),
    ]
}

fn case() -> impl Strategy<Value = Case> {
    let stock = prop_oneof![
        (0.0..8.0f64).prop_map(|margin| StockOf::Block { margin }),
        Just(StockOf::StandingBar),
        Just(StockOf::LyingBar),
        Just(StockOf::Sheet),
        Just(StockOf::Rest),
    ];
    let leave =
        (0.0..0.6f64, 0.0..0.6f64).prop_map(|(side, floor)| Leave { side: Length::mm(side), floor: Length::mm(floor) });
    (
        (part(), stock, prop_oneof![Just(0.0), 0.3..1.5f64], 0.4..0.95f64, leave, 2.0..5.0f64),
        prop_oneof![Just(None), (0.25..0.6f64).prop_map(Some)],
        prop_oneof![Just(ClearBy::Rings), Just(ClearBy::Adaptive)],
        prop_oneof![Just(RoughOrder::ByRegion), Just(RoughOrder::ByDepth)],
        prop_oneof![Just(Between::Lift), Just(Between::StayDown)],
        prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
    )
        .prop_map(|((part, stock, corner, share, leave, step), fine, clearing, order, between, direction)| Case {
            part,
            stock,
            corner,
            share,
            leave,
            step,
            fine: fine.map(|share| share * step),
            clearing,
            order,
            between,
            direction,
        })
}

fn job<'a>(case: &Case, part: &'a Surface, stock: &'a BlockLeft) -> RoughJob<'a> {
    let tool = kit::mill_rounded(case.corner);
    let step = |mm: f64| StepDown::new(Length::mm(mm)).expect("a step");
    RoughJob {
        part,
        stock,
        tool,
        heights: Heights::new(HeightsSpec { clearance: 30.0, retract: 20.0, top: TOP, bottom: 0.0 })
            .and_then(|heights| heights.feeding_from(18.0))
            .expect("heights"),
        step_down: step(case.step),
        fine_step: case.fine.map(step),
        flats: FlatLevels::Cut,
        // a ball has no flat: its rows stand by the ridge they leave
        stepover: Stepover::new(Length::mm(tool.flat_radius().mm.max(1.2) * case.share)).expect("a stepover"),
        clearing: case.clearing,
        leave: case.leave,
        ignored: Length::mm(0.0),
        tolerance: Length::mm(0.02),
        entry: Entry::Ramp(EntrySlope::DEFAULT),
        feeds: kit::feeds(),
        direction: case.direction,
        spindle: SpindleTurn::Clockwise,
        order: case.order,
        between: case.between,
    }
}

/// The tips a cutter covering `p` by its flat may stand at: over it and round it.
fn covering(p: Point2, flat: f64) -> Vec<Point2> {
    let round = |share: f64| {
        (0..12).map(move |k| {
            let angle = std::f64::consts::TAU * f64::from(k) / 12.0;
            Point2 { x: p.x + flat * share * angle.cos(), y: p.y + flat * share * angle.sin() }
        })
    };
    std::iter::once(p).chain(round(0.5)).chain(round(1.0)).collect()
}

/// What a roughing left.
struct Roughed {
    left: BlockLeft,
    unreached: usize,
}

fn roughed_as_it_should(case: &Case) -> Result<Roughed, TestCaseError> {
    let part = Surface::of(&case.part.triangles()).expect("a part");
    let block = stock(case.stock);
    let job = job(case, &part, &block);
    let laid = job.toolpath(&never).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let tool = job.tool;
    let cutter = parts::form(tool);
    let slim = CutterSwept { radius: Length::mm(tool.radius().mm - CELL), ..cutter };
    let dropped = Dropped::new(&part, cutter, case.leave).expect("a cutter");
    let lowest = |at: Point2| dropped.rest(at).map_or(f64::NEG_INFINITY, |rest| rest.z);
    let mut left = block.clone();
    for leg in laid.path.legs() {
        let Some(course) = leg.course() else { continue };
        let parts = qymcad_value::count32(
            (1..100_000).find(|parts| course.length() / qymcad_value::real(*parts) <= 0.5).unwrap_or(1),
        );
        for k in 0..=parts {
            let at = course.at(f64::from(k) / f64::from(parts));
            // in the part by no more than the edge of a room strays, sideways or in height, whichever is less
            let near = covering(at.flat(), STRAYS).into_iter().map(lowest).fold(f64::INFINITY, f64::min);
            prop_assert!(at.z >= near - STRAYS, "{:?} at {at:?} under {near}", leg.step.kind());
        }
        let kind = leg.step.kind();
        // a wall brushes the cells it runs through: what a move meets is read by a cutter a cell slimmer
        let met = left.met(&Sweep3::new(course, slim));
        // the round of the corner leaves ridges to its height until the ring beside is cut
        let most = match kind {
            MoveKind::Rapid | MoveKind::Retract | MoveKind::Plunge => (MOST_RIDGE * case.step).max(case.corner) + 0.05,
            MoveKind::Cut | MoveKind::Ramp | MoveKind::LeadIn | MoveKind::LeadOut => case.step + case.corner + 0.1,
        };
        prop_assert!(met.deepest <= most, "{kind:?} to {:?} met {met:?}", leg.step.to());
        left.cut(&Sweep3::new(course, cutter));
    }
    // what is left: no higher than the lowest level any cutter covering the place could stand at
    let steps = (0..).map(|k| TOP - f64::from(k) * case.step).take_while(|level| *level > 1e-9 * case.step);
    let levels: Vec<f64> = steps.chain([0.0]).collect();
    let level_over = |z: f64| levels.iter().copied().filter(|level| *level >= z - 1e-6).fold(TOP + 9.0, f64::min);
    let grid = left.grid();
    let (mut asked, mut over) = (0, Vec::new());
    for row in (0..grid.rows()).step_by(3) {
        for column in (0..grid.columns()).step_by(3) {
            let at = CellAt { column, row };
            let p = grid.middle_of(at);
            let height = f64::from(left.height(at).expect("a cell"));
            asked += 1;
            let best =
                covering(p, (tool.flat_radius().mm - 0.3).max(0.0)).into_iter().map(|c| level_over(lowest(c) + 0.02));
            let best = best.fold(f64::INFINITY, f64::min);
            if height > best + MOST_RIDGE * case.step + 0.05 {
                over.push((p, height, best));
            }
        }
    }
    if laid.unreached == 0 {
        prop_assert!(over.is_empty(), "{} of {asked} places left: {:?}", over.len(), &over[..over.len().min(5)]);
    }
    Ok(Roughed { left, unreached: laid.unreached })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 8, max_shrink_iters: 40, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn a_roughing_takes_what_its_cutter_reaches_and_nothing_of_the_part(case in case()) {
        let Roughed { unreached, .. } = roughed_as_it_should(&case)?;
        // round a part standing free every room is open to the cutter
        if !matches!(case.part, Part::Hollow { .. }) {
            prop_assert_eq!(unreached, 0, "rooms round a part standing free are not cut");
        }
    }
}

/// THE LAST CORE OF A ROOM IS COME ONTO FROM ITS SIDE, whatever its size: rings a share of the flat apart close on a
/// core as small as the share leaves it - four cells of the layer at 0.4 - and the cutter came down onto it.
#[test]
fn the_last_core_of_a_room_is_come_onto_from_its_side() {
    let mut faults = Vec::new();
    for hundredth in (40..=95).step_by(5).chain([41, 42, 43, 58, 67]) {
        let case = Case {
            part: Part::Boss { slab: 1.0, top: 12.906_822_415_526_172 },
            stock: StockOf::Rest,
            corner: 1.331_421_236_175_347_5,
            share: f64::from(hundredth) / 100.0,
            leave: Leave { side: Length::mm(0.198_699_239_978_073_54), floor: Length::mm(0.0) },
            step: 4.084_803_633_615_132,
            ..plain()
        };
        if let Err(fault) = roughed_as_it_should(&case) {
            faults.push(format!("{}: {fault}", case.share));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

fn plain() -> Case {
    Case {
        part: Part::Boss { slab: 4.0, top: 11.0 },
        stock: StockOf::Block { margin: 5.0 },
        corner: 0.0,
        share: 0.8,
        leave: Leave { side: Length::mm(0.3), floor: Length::mm(0.2) },
        step: 3.0,
        fine: None,
        clearing: ClearBy::Rings,
        order: RoughOrder::ByRegion,
        between: Between::StayDown,
        direction: Direction::Climb,
    }
}

#[test]
fn a_block_round_a_boss_is_come_into_from_beside_it_and_its_floors_are_cut_at_their_heights() {
    for clearing in [ClearBy::Rings, ClearBy::Adaptive] {
        let case = Case { clearing, ..plain() };
        roughed_as_it_should(&case).expect("roughed");
        let part = Surface::of(&case.part.triangles()).expect("a part");
        let block = stock(case.stock);
        let path = job(&case, &part, &block).toolpath(&never).expect("a path").path;
        let ramps = path.moves().iter().filter(|one| one.kind() == MoveKind::Ramp).count();
        assert_eq!(ramps, 0, "{clearing:?}: an open block needs no way down into the material");
        for floor in [4.2, 11.2] {
            let cut = path.moves().iter().any(|one| one.kind() == MoveKind::Cut && (one.to().z - floor).abs() < 1e-6);
            assert!(cut, "{clearing:?}: the floor at {floor}");
        }
    }
}

#[test]
fn a_cutter_comes_down_beside_a_lying_bar_clear_of_its_side() {
    let case = Case {
        part: Part::Boss { slab: 1.0, top: 8.0 },
        stock: StockOf::LyingBar,
        share: 0.628_396_057_291_64,
        leave: Leave { side: Length::mm(0.079_213_785_148_088_41), floor: Length::mm(0.0) },
        step: 2.517_935_010_812_575_8,
        clearing: ClearBy::Adaptive,
        between: Between::Lift,
        ..plain()
    };
    roughed_as_it_should(&case).unwrap_or_else(|why| panic!("{case:?}: {why}"));
}

#[test]
fn a_lying_bar_is_roughed_by_rings_down_to_its_part() {
    let case = Case {
        part: Part::Boss { slab: 5.059_541_627_042_077, top: 8.0 },
        stock: StockOf::LyingBar,
        share: 0.4,
        leave: Leave { side: Length::mm(0.399_992_900_600_053_4), floor: Length::mm(0.0) },
        step: 3.577_742_796_587_355_4,
        between: Between::Lift,
        ..plain()
    };
    let laid = roughed_as_it_should(&case).unwrap_or_else(|why| panic!("{case:?}: {why}"));
    assert_eq!(laid.unreached, 0, "{case:?}");
}

#[test]
fn a_ball_and_a_round_corner_rough_as_a_flat_does() {
    for corner in [1.2, 3.0] {
        for clearing in [ClearBy::Rings, ClearBy::Adaptive] {
            for part in [Part::Boss { slab: 4.0, top: 11.0 }, Part::Dome { radius: 12.0 }] {
                let case = Case { part, corner, clearing, step: 2.0, ..plain() };
                let laid = roughed_as_it_should(&case).unwrap_or_else(|why| panic!("{case:?}: {why}"));
                assert_eq!(laid.unreached, 0, "{case:?}");
            }
        }
    }
}

#[test]
fn a_floor_a_hair_over_a_level_and_floors_a_hair_apart_keep_no_whole_step() {
    // the levels stand at 13, 10, 7, 4 and 1, 0.2 is left on a floor
    let terraces = |low: f64, high: f64| Case { part: Part::Terraces { low, high }, ..plain() };
    for case in [terraces(3.83, 9.83), terraces(5.0, 5.03), terraces(3.8, 3.83), terraces(6.77, 6.8)] {
        let Roughed { left, .. } = roughed_as_it_should(&case).expect("roughed");
        let part = Surface::of(&case.part.triangles()).expect("a part");
        let needle = CutterSwept { radius: Length::mm(0.01), bottom: Bottom::Flat };
        let floors = Dropped::new(&part, needle, Leave::NONE).expect("a needle");
        for x in [-10.0, 10.0] {
            let at = Point2 { x, y: 0.0 };
            let floor = floors.rest(at).expect("a floor").z;
            let stays = f64::from(left.height_over(at).expect("a cell")) - floor;
            assert!((0.19..0.26).contains(&stays), "{stays} left on the floor {floor} of {:?}", case.part);
        }
    }
}

#[test]
fn fine_steps_leave_lower_stairs_on_a_slope() {
    let left_over = |fine: Option<f64>| {
        let case = Case { part: Part::Slope { foot: 18.0, head: 4.0 }, step: 4.0, fine, ..plain() };
        let Roughed { left, .. } = roughed_as_it_should(&case).expect("roughed");
        // along the slope towards +X
        let foot = Curve::Line(Segment2 { from: Point2 { x: 4.5, y: 0.0 }, to: Point2 { x: 17.5, y: 0.0 } });
        let over = |k: u32| {
            let p = foot.at(f64::from(k) / 60.0);
            f64::from(left.height_over(p).expect("a cell")) - 13.0 * (18.0 - p.x) / 14.0
        };
        (0..=60).map(over).fold(0.0, f64::max)
    };
    let coarse = left_over(None);
    let fine = left_over(Some(1.0));
    assert!(fine < 0.5 * coarse, "stairs {fine} with fine steps, {coarse} without");
}

#[test]
fn every_refusal_of_a_roughing_is_met_by_its_own_input_and_said_by_its_own_key() {
    let part = Surface::of(&plain().part.triangles()).expect("a part");
    let block = stock(plain().stock);
    let plain = job(&plain(), &part, &block);
    let wide = StepDown::new(Length::mm(3.0)).expect("a step");
    let deep = StepDown::new(Length::mm(0.01)).expect("a step");
    let far = Stepover::new(Length::mm(2.9)).expect("a stepover");
    let narrow = Surface::of(&cuboid([[-500.0, -500.0, 0.0], [500.0, 500.0, TOP]])).expect("a part");
    let pit = [
        cuboid([[-25.0, -21.0, 0.0], [-3.5, 21.0, TOP]]),
        cuboid([[3.5, -21.0, 0.0], [25.0, 21.0, TOP]]),
        cuboid([[-3.5, -21.0, 0.0], [3.5, -3.5, TOP]]),
        cuboid([[-3.5, 3.5, 0.0], [3.5, 21.0, TOP]]),
    ];
    // a pit 7 mm square under a cutter of 6 mm: it would turn on the spot
    let pit = Surface::of(&pit.concat()).expect("a part");
    let low = Heights::new(HeightsSpec { clearance: 30.0, retract: 10.5, top: 10.0, bottom: 0.0 }).expect("heights");
    let asked = [
        RoughJob { leave: Leave { side: Length::mm(-0.1), floor: Length::mm(0.0) }, ..plain },
        RoughJob { fine_step: Some(wide), ..plain },
        RoughJob { step_down: deep, ..plain },
        RoughJob { tool: kit::mill_rounded(1.5), stepover: far, ..plain },
        RoughJob { part: &narrow, ..plain },
        RoughJob { part: &pit, ..plain },
        RoughJob { heights: low, ..plain },
    ];
    let told = [
        "toolpath-leave-below-zero",
        "toolpath-rough-fine-step-past-step",
        "toolpath-rough-too-many-levels",
        "toolpath-rough-stepover-leaves-ridges",
        "toolpath-rough-nothing-to-cut",
        "toolpath-rough-not-reached",
        "toolpath-part-over-retract",
    ];
    let said: Vec<Phrase> = asked.iter().map(|job| job.toolpath(&never).expect_err("refused").phrase()).collect();
    let keys: Vec<&str> = said.iter().map(|phrase| phrase.key.text()).collect();
    assert_eq!(keys, told);
    assert_eq!(plain.toolpath(&|| true), Err(RoughRefusal::Stopped));
}

#[test]
fn a_roughing_is_the_same_on_any_number_of_threads() {
    let hollow = Part::Hollow { floor: 3.0, post: 9.0 };
    let cases = [
        plain(),
        // rings from beside a wide sheet in to the part, and a room in the part with a post in it
        Case { part: hollow, stock: StockOf::Sheet, ..plain() },
        Case { part: hollow, stock: StockOf::Rest, clearing: ClearBy::Adaptive, ..plain() },
        // steps cut from the lower level up find less over them than the untouched stock holds
        Case { part: Part::Dome { radius: 12.0 }, fine: Some(0.8), ..plain() },
        Case { part: Part::Terraces { low: 4.0, high: 9.0 }, stock: StockOf::LyingBar, ..plain() },
    ];
    for case in cases {
        let block = stock(case.stock);
        kit::same_on_threads(&case.part.triangles(), kit::Tries::Ahead, |surface, stopped| {
            job(&case, surface, &block).toolpath(stopped).map(|laid| laid.path)
        });
    }
}
