//! A SURFACE FINISHED BY ROWS KEEPS ITS PART AND ITS RIDGES, over generated parts, cutters, angles and distances: the
//! cutter goes nowhere deeper into the part than its tolerance; with a ridge asked no place of the part keeps more,
//! measured square to it by the sweeps of the path; the distance of a ridge leaves that ridge; only the slopes asked
//! are cut; every way between two rows along the surface is as short as asked.

use proptest::prelude::*;
use qymcad_math::{Angle, Bracket, Length, Point2, Point3, Tried, Vec2, Vec3, golden_least, tol};
use qymcad_toolpath::{
    CutterShape, Direction, Dropped, FaceRows, FeedRef, InputRefusal, Leave, MoveKind, ParallelJob, ParallelRefusal,
    RowsApart, Scallop, SlopeEnds, SlopeRange, SpindleTurn, Start, Stepover, Surface, Toolpath,
};

#[expect(dead_code, reason = "each probe takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
#[expect(dead_code, reason = "each probe takes what it needs of the reliefs")]
#[path = "common/relief.rs"]
mod relief;

use kit::{EVERY, rises, tips};
use relief::{Relief, any_relief, ball, bull, clear, left_over, sweeps, tapered};

const TOLERANCE: f64 = 0.01;

fn scallop(height: f64) -> RowsApart {
    RowsApart::Scallop(Scallop::new(Length::mm(height)).expect("a ridge"))
}

fn step(apart: f64) -> RowsApart {
    RowsApart::Step(Stepover::new(Length::mm(apart)).expect("a distance"))
}

fn job<'a>(surface: &'a Surface, cutter: &CutterShape, apart: RowsApart) -> ParallelJob<'a> {
    ParallelJob {
        over: Dropped::new(surface, cutter.swept(), Leave::NONE).expect("a cutter"),
        apart,
        angle: Angle::ZERO,
        rows: FaceRows::BothWays,
        slopes: SlopeRange::EVERY,
        low_within: Length::mm(3.0),
        tolerance: Length::mm(TOLERANCE),
        heights: relief::heights(),
        feeds: kit::feeds(),
        spindle: SpindleTurn::Clockwise,
    }
}

fn cutter() -> impl Strategy<Value = CutterShape> {
    prop_oneof![
        (1.5..4.0f64).prop_map(ball),
        (3.0..5.0f64, 0.5..1.2f64).prop_map(|(diameter, corner)| bull(diameter, Length::mm(corner))),
        (1.0..2.0f64, 3.0..10.0f64).prop_map(|(ball, taper)| tapered(ball, Angle::degrees(taper))),
    ]
}

/// The place of the part over `at` and the way it looks there, read off the triangles by a needle.
fn on_part(surface: &Surface, at: Point2) -> Option<Place> {
    let needle = ball(4e-3).swept();
    let rest = Dropped::new(surface, needle, Leave::NONE).expect("a needle").rest(at)?;
    Some(Place { at: rest.touch, up: rest.normal.get() })
}

struct Place {
    at: Point3,
    up: Vec3,
}

/// The highest ridge `path` leaves on places of the part spread by the golden ratio, those left out that stand by an
/// inner corner: where the cutter does not touch the part within its radius.
fn highest(surface: &Surface, over: &Dropped<'_>, path: &Toolpath, asked: f64) -> f64 {
    let form = over.cutter();
    let sweeps = sweeps(path, form);
    let inside = Relief::HALF - form.radius.mm - 1.0;
    let near = form.radius.mm;
    let place = |k: u32| {
        let share = |by: f64| (0.5 + f64::from(k) * by).fract();
        Point2 { x: (share(0.754_877_666) * 2.0 - 1.0) * inside, y: (share(0.569_840_291) * 2.0 - 1.0) * inside }
    };
    let places = (0..160).filter_map(|k| on_part(surface, place(k)));
    // four rings of eight places: a corner is met by one of them, however near it runs
    let ring = |k: i32| Vec2::at_heading(Angle::degrees(f64::from(k % 8) * 45.0)) * (near * f64::from(k / 8 + 1) / 4.0);
    let round = |at: Point2| (0..32).map(move |k| at + ring(k));
    let beside = |at: Point2| round(at).filter_map(|at| on_part(surface, at)).all(|on| reached(over, &on));
    let left = places.filter(|on| on.up.z > 0.2 && reached(over, on) && beside(on.at.flat()));
    let left: Vec<f64> = left.map(|on| left_over(&sweeps, on.at, on.up, 6.0 * asked)).collect();
    left.into_iter().reduce(f64::max).expect("a place weighed")
}

/// Whether the cutter touches the part at the place `on`: a foot of a dome sharper than its tip it stands off.
fn reached(over: &Dropped<'_>, on: &Place) -> bool {
    let form = over.cutter();
    let aside = on.up.x.hypot(on.up.y);
    let steep = aside / on.up.z;
    let bracket = Bracket { low: 0.0, high: form.radius.mm };
    let touch = golden_least(bracket, 40, |t| Tried { t, value: form.over(t) - t * steep, with: () }).t;
    let out = if aside > 1e-9 { touch / aside } else { 0.0 };
    let tip = Point2 { x: on.at.x + on.up.x * out, y: on.at.y + on.up.y * out };
    let left = over.leave().floor.mm;
    // stood off square to the part by what it leaves
    let tip = Point2 { x: tip.x + on.up.x * left, y: tip.y + on.up.y * left };
    over.rest(tip).is_some_and(|rest| rest.z <= on.at.z + on.up.z * left - form.over(touch) + 1e-4)
}

fn failed(refused: ParallelRefusal) -> TestCaseError {
    TestCaseError::fail(format!("{refused:?}"))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn no_row_and_no_way_between_rows_goes_into_the_part(
        relief in any_relief(12.0), cutter in cutter(), angle in 0.0..180.0f64,
        apart in prop_oneof![(0.3..1.2f64).prop_map(step), (0.02..0.1f64).prop_map(scallop)],
    ) {
        let surface = relief.surface();
        let job = ParallelJob { angle: Angle::degrees(angle), ..job(&surface, &cutter, apart) };
        let path = job.toolpath(&|| false).map_err(failed)?;
        prop_assert_eq!(&path, &job.toolpath(&|| false).map_err(failed)?, "twice");
        for tip in tips(&path, &EVERY, 0.4) {
            prop_assert!(clear(&job.over, tip, TOLERANCE * 1.2), "{:?} is in the part", tip);
        }
    }

    #[test]
    fn no_place_keeps_a_higher_ridge_than_asked(
        relief in any_relief(12.0), cutter in cutter(), angle in 0.0..180.0f64, asked in 0.02..0.1f64,
        leave in prop_oneof![Just(0.0), 0.05..0.5f64],
    ) {
        let surface = relief.surface();
        let over = Dropped::new(&surface, cutter.swept(), Leave::even(Length::mm(leave))).expect("a cutter");
        let job = ParallelJob { over, angle: Angle::degrees(angle), ..job(&surface, &cutter, scallop(asked)) };
        let path = job.toolpath(&|| false).map_err(failed)?;
        let left = highest(&surface, &job.over, &path, leave + asked);
        prop_assert!(left <= leave + asked, "{} left of {} asked over {}", left, asked, leave);
        prop_assert!(left >= leave - TOLERANCE, "{} left, {} asked to be", left, leave);
    }

    #[test]
    fn the_distance_of_a_ridge_leaves_that_ridge_on_a_floor(cutter in cutter(), asked in 0.01..0.1f64) {
        let form = cutter.swept();
        let apart = scallop(asked).on_level(form).mm;
        // the two cutters meet half way between them, as high as their bottoms stand there
        prop_assert!((form.over(apart / 2.0) - asked).abs() < 1e-6, "{} apart, {} asked", apart, asked);
        prop_assert!((step(apart).on_level(form).mm - apart).abs() < 1e-12);
        let surface = Relief::Lean { x: 0.0, y: 0.0 }.surface();
        let base = job(&surface, &cutter, step(apart));
        let path = base.toolpath(&|| false).map_err(failed)?;
        // the rows stand evenly, a whole number of distances over the part
        let mut rows: Vec<f64> =
            path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut).map(|leg| leg.step.to().y).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        let (low, next) = (rows[rows.len() / 2 - 1], rows[rows.len() / 2]);
        let middle = Point3 { x: 0.3, y: f64::midpoint(low, next), z: 0.0 };
        let left = left_over(&sweeps(&path, form), middle, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, 1.0);
        prop_assert!((left - form.over((next - low) / 2.0)).abs() < 1e-3, "{} left", left);
        prop_assert!(left <= asked + 1e-3, "{} left of {}", left, asked);
    }
}

/// The length of the cuts of `path` whose middle a ball rests on at more than `slope` deg.
fn cut_steeper(over: &Dropped<'_>, path: &Toolpath, slope: f64) -> f64 {
    let steep = Angle::degrees(slope).to_radians().cos();
    let long = path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut).filter_map(|leg| {
        let Start::At(from) = leg.start else { return None };
        let to = leg.step.to();
        over.rest(from.lerp(to, 0.5).flat()).filter(|rest| rest.normal.get().z < steep).map(|_| from.distance(to))
    });
    long.sum()
}

/// A part whose rows end up far nearer than those of a floor.
struct Bent {
    relief: Relief,
    cutter: CutterShape,
    angle: f64,
    asked: f64,
}

#[test]
fn the_ridge_is_kept_where_rows_end_up_far_nearer_than_on_a_floor() {
    let cases = [
        Bent {
            relief: Relief::Dome { radius: 12.199, high: 3.7686 },
            cutter: bull(3.8495, Length::mm(0.77156)),
            angle: 49.6523,
            asked: 0.03204,
        },
        Bent {
            relief: Relief::Waves { high: 0.5, long: 12.0 },
            cutter: bull(3.0, Length::mm(0.8016)),
            angle: 122.2977,
            asked: 0.0792,
        },
        Bent { relief: Relief::Lean { x: -0.34, y: 1.0841 }, cutter: ball(1.8211), angle: 13.7782, asked: 0.04324 },
        Bent {
            relief: Relief::Lean { x: 0.0, y: 1.4604 },
            cutter: bull(4.3591, Length::mm(0.561)),
            angle: 9.567,
            asked: 0.0622,
        },
    ];
    for Bent { relief, cutter, angle, asked } in cases {
        let surface = relief.surface();
        let job = ParallelJob { angle: Angle::degrees(angle), ..job(&surface, &cutter, scallop(asked)) };
        let left = highest(&surface, &job.over, &job.toolpath(&|| false).expect("a path"), asked);
        assert!(left <= asked, "{left} left of {asked} on {relief:?}");
    }
}

#[test]
fn a_wave_cut_on_its_gentle_slopes_alone_keeps_off_its_steep_ones() {
    let surface = Relief::Waves { high: 6.0, long: 12.0 }.surface();
    let gentle = SlopeRange::new(SlopeEnds { from: Angle::ZERO, to: Angle::degrees(25.0) }).expect("slopes");
    let whole = job(&surface, &ball(1.5), step(0.4));
    let some = ParallelJob { slopes: gentle, ..whole };
    let (every, few) = (whole.toolpath(&|| false).expect("a path"), some.toolpath(&|| false).expect("a path"));
    assert!(cut_steeper(&whole.over, &every, 28.0) > 100.0, "the wave has steep slopes");
    let steep = cut_steeper(&some.over, &few, 28.0);
    assert!(steep < 5.0, "{steep} mm cut on them");
}

#[test]
fn a_floor_asks_no_more_rows_and_a_slope_across_the_rows_does() {
    let counted = |relief: Relief, angle: f64, leave: Length| {
        let surface = relief.surface();
        let cutter = ball(3.0);
        let over = Dropped::new(&surface, cutter.swept(), Leave::even(leave)).expect("a cutter");
        let job = ParallelJob { over, angle: Angle::degrees(angle), ..job(&surface, &cutter, scallop(0.03)) };
        let path = job.toolpath(&|| false).expect("a path");
        let across = |tip: Point3| if angle == 0.0 { tip.y } else { tip.x };
        let mut rows: Vec<f64> =
            path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut).map(|leg| across(leg.step.to())).collect();
        rows.sort_by(f64::total_cmp);
        rows.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        rows.len()
    };
    let count = |relief, angle| counted(relief, angle, Length::mm(0.0));
    let floor = count(Relief::Lean { x: 0.0, y: 0.0 }, 0.0);
    let left = counted(Relief::Lean { x: 0.0, y: 0.0 }, 0.0, Length::mm(0.4));
    assert!(left.abs_diff(floor) <= 2, "{left} rows with a leave, {floor} without");
    let along = count(Relief::Lean { x: 1.5, y: 0.0 }, 0.0);
    let across = count(Relief::Lean { x: 1.5, y: 0.0 }, 90.0);
    let apart = 2.0 * (0.027f64 * (3.0 - 0.027)).sqrt();
    assert!((f64::from(u32::try_from(floor).expect("few")) - 20.0 / apart).abs() < 6.0, "{floor} rows of {apart}");
    assert!(along.abs_diff(floor) <= 2, "{along} rows along the slope, {floor} on the floor");
    assert!(across > floor * 3 / 2, "{across} rows across the slope, {floor} on the floor");
}

#[test]
fn rows_one_way_all_run_that_way_and_rows_both_ways_are_joined_along_the_surface() {
    let surface = Relief::Waves { high: 1.0, long: 15.0 }.surface();
    let base = job(&surface, &ball(3.0), step(0.6));
    assert_eq!(rises(&base.toolpath(&|| false).expect("a path")), 1, "there and back in one go");
    let lifted = ParallelJob { low_within: Length::mm(0.0), ..base };
    assert!(rises(&lifted.toolpath(&|| false).expect("a path")) > 30, "lifted after every row");
    for direction in [Direction::Climb, Direction::Conventional] {
        let one_way = ParallelJob { rows: FaceRows::OneWay(direction), ..base };
        let path = one_way.toolpath(&|| false).expect("a path");
        let ways: Vec<f64> = path
            .legs()
            .filter(|leg| leg.step.kind() == MoveKind::Cut)
            .filter_map(|leg| match leg.start {
                Start::At(from) => Some(leg.step.to().x - from.x),
                Start::Unknown => None,
            })
            .collect();
        // the material not cut yet stands to the left of +X: a clockwise spindle climbs with it on its right
        let sign = if direction == Direction::Climb { -1.0 } else { 1.0 };
        assert!(ways.iter().all(|way| way * sign > 0.0), "{direction:?}");
    }
}

#[test]
fn a_bottom_holds_the_tip_up_and_a_part_over_the_flight_is_refused() {
    let surface = Relief::Dome { radius: 12.0, high: 3.0 }.surface();
    let heights = |retract: f64, bottom: f64| {
        let spec = qymcad_toolpath::HeightsSpec { clearance: 60.0, retract, top: retract - 0.5, bottom };
        qymcad_toolpath::Heights::new(spec).expect("in order")
    };
    let base = job(&surface, &ball(3.0), step(0.6));
    let held = ParallelJob { heights: heights(50.0, 1.0), ..base }.toolpath(&|| false).expect("a path");
    assert!(tips(&held, &EVERY, 0.4).iter().all(|tip| tip.z >= 1.0 - tol::SAME_POINT.mm));
    let low = ParallelJob { heights: heights(2.0, -5.0), ..base }.toolpath(&|| false);
    assert!(matches!(low, Err(ParallelRefusal::PartOverRetract { .. })), "{low:?}");
}

#[test]
fn values_that_are_none_are_refused_by_their_own_words() {
    let surface = Relief::Lean { x: 0.0, y: 0.0 }.surface();
    let wide = job(&surface, &ball(2.0), step(2.5)).toolpath(&|| false);
    assert!(matches!(wide, Err(ParallelRefusal::Input(InputRefusal::StepoverPastTool { .. }))), "{wide:?}");
    let base = job(&surface, &ball(2.0), step(0.5));
    let back = ParallelJob { low_within: Length::mm(-1.0), ..base }.toolpath(&|| false);
    assert!(matches!(back, Err(ParallelRefusal::Input(InputRefusal::NotFinite))), "{back:?}");
    let many = ParallelJob { apart: step(1e-4), ..base }.toolpath(&|| false);
    assert!(matches!(many, Err(ParallelRefusal::TooManyRows { .. })), "{many:?}");
    let steep = SlopeRange::new(SlopeEnds { from: Angle::degrees(30.0), to: Angle::degrees(60.0) }).expect("slopes");
    let none = ParallelJob { slopes: steep, ..base }.toolpath(&|| false);
    assert!(matches!(none, Err(ParallelRefusal::NothingToCut)), "{none:?}");
    assert!(Scallop::new(Length::mm(0.0)).is_err() && Scallop::new(Length::mm(f64::NAN)).is_err());
    let loose = ParallelJob { tolerance: Length::mm(0.0), ..base }.toolpath(&|| false);
    assert!(matches!(loose, Err(ParallelRefusal::Input(InputRefusal::NotFinite))), "{loose:?}");
    assert!(SlopeRange::new(SlopeEnds { from: Angle::degrees(30.0), to: Angle::degrees(20.0) }).is_err());
}

#[test]
fn a_way_that_sinks_faster_than_the_feed_into_the_material_runs_at_that_feed() {
    // 800 along, 200 down: sinking faster than a quarter of the way
    let feeds = |slope: f64| {
        let surface = Relief::Lean { x: slope, y: 0.0 }.surface();
        let path = job(&surface, &ball(3.0), step(0.6)).toolpath(&|| false).expect("a path");
        let inside = |leg: &qymcad_toolpath::Leg<'_>| leg.step.kind() == MoveKind::Cut;
        let named =
            |feed: FeedRef| path.legs().filter(inside).filter(|leg| leg.step.motion().feed() == Some(feed)).count();
        Named { cut: named(FeedRef::Cut), plunge: named(FeedRef::Plunge) }
    };
    let (gentle, steep) = (feeds(0.2), feeds(1.0));
    assert!(gentle.plunge == 0 && gentle.cut > 0, "{gentle:?}");
    assert!(steep.plunge > 10 && steep.cut > 10, "down at one feed, up at the other: {steep:?}");
}

/// How many cuts name each feed.
#[derive(Debug)]
struct Named {
    cut: usize,
    plunge: usize,
}

#[test]
fn rows_wanted_no_more_are_not_laid() {
    let surface = Relief::Lean { x: 0.0, y: 0.0 }.surface();
    let laid = job(&surface, &ball(2.0), step(0.5)).toolpath(&|| true);
    assert_eq!(laid, Err(ParallelRefusal::Stopped));
}

#[test]
fn rows_are_the_same_on_any_number_of_threads() {
    kit::same_on_threads(&Relief::Waves { high: 2.0, long: 8.0 }.triangles(), kit::Tries::Alike, |surface, stopped| {
        job(surface, &ball(2.0), step(0.5)).toolpath(stopped)
    });
}
