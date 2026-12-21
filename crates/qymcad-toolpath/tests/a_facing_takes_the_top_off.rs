//! A FACING TAKES THE WHOLE TOP OFF AND COMES DOWN BESIDE THE STOCK, over generated rectangles, corners of the cutter
//! short of a ball, stepovers up to the width of its flat and every way of the rows: every place of the rectangle is
//! swept by the flat at every level, no move down and no
//! rapid stands over the stock under its top, the cut runs at the levels of the depth alone, every row run one way has
//! the stock not cut yet on the hand its direction asks, and the same facing asked twice is the same path. Every
//! refusal is met by its own input and said by its own key.

use proptest::prelude::*;
use qymcad_math::{Length, Point2, Point3, Span2, Vec2, tol};
use qymcad_toolpath::{
    Between, Direction, FaceJob, FaceRows, MoveKind, RunOut, SpindleTurn, Start, Stepover, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// What is faced: the rectangle from a corner, the corner of the cutter, the stepover as a share of the width
/// of its flat, the rows, the spindle, how it goes from level to level.
#[derive(Clone, Copy, Debug)]
struct Case {
    area: Span2,
    corner: f64,
    share: f64,
    run_out: f64,
    rows: FaceRows,
    spindle: SpindleTurn,
    between: Between,
}

impl Case {
    fn job(&self) -> FaceJob {
        let tool = kit::mill_rounded(self.corner);
        FaceJob {
            area: self.area,
            tool,
            heights: kit::heights(),
            step_down: kit::step_2(),
            stepover: Stepover::new(Length::mm(tool.flat_radius().mm * 2.0 * self.share)).expect("above zero"),
            run_out: RunOut::new(Length::mm(self.run_out)).expect("not below zero"),
            feeds: kit::feeds(),
            rows: self.rows,
            spindle: self.spindle,
            between: self.between,
        }
    }
}

fn case() -> impl Strategy<Value = Case> {
    let rows = prop_oneof![
        Just(FaceRows::BothWays),
        Just(FaceRows::OneWay(Direction::Climb)),
        Just(FaceRows::OneWay(Direction::Conventional)),
    ];
    let spindle = prop_oneof![Just(SpindleTurn::Clockwise), Just(SpindleTurn::CounterClockwise)];
    let corner = prop_oneof![Just(0.0), 0.2..2.5f64];
    let at = (-50.0..50.0f64, -50.0..50.0f64);
    let ways = (rows, spindle, prop_oneof![Just(Between::Lift), Just(Between::StayDown)]);
    (at, (2.0..120.0f64, 2.0..120.0f64), corner, 0.1..1.0f64, 0.0..20.0f64, ways).prop_map(
        |((x, y), (wide, tall), corner, share, run_out, (rows, spindle, between))| {
            let min = Point2 { x, y };
            let area = Span2 { min, max: min + Vec2 { x: wide, y: tall } };
            Case { area, corner, share, run_out, rows, spindle, between }
        },
    )
}

/// One straight row of a path: from and to.
#[derive(Clone, Copy, Debug)]
struct Row {
    from: Point3,
    to: Point3,
}

/// The rows of `path` in the order cut.
fn rows_of(path: &Toolpath) -> Vec<Row> {
    let cuts = path.legs().filter(|leg| leg.step.kind() == MoveKind::Cut);
    let begins = |start| match start {
        Start::At(from) => from,
        Start::Unknown => panic!("a cut begins nowhere"),
    };
    cuts.map(|leg| Row { from: begins(leg.start), to: leg.step.to() }).collect()
}

/// Whether the disc of the cutter at `at` touches `area`.
fn over(area: Span2, at: Point2, radius: f64) -> bool {
    let near = Point2 { x: at.x.clamp(area.min.x, area.max.x), y: at.y.clamp(area.min.y, area.max.y) };
    near.distance(at) < radius - tol::SAME_POINT.mm
}

fn faced_as_it_should(case: &Case) -> Result<(), TestCaseError> {
    let job = case.job();
    let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    prop_assert_eq!(&path, &job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?, "twice");
    let radius = job.tool.radius().mm;
    let rows = rows_of(&path);
    let levels = job.heights.levels(job.step_down).expect("levels");
    for &z in &levels {
        let here: Vec<&Row> = rows.iter().filter(|row| (row.from.z - z).abs() <= tol::SAME_POINT.mm).collect();
        // every corner of the rectangle and a grid inside it stands under a row
        for k in 0..=24 {
            for j in 0..=24 {
                let size = case.area.max - case.area.min;
                let step = Vec2 { x: size.x * f64::from(k) / 24.0, y: size.y * f64::from(j) / 24.0 };
                let at = case.area.min + step;
                let swept = here.iter().any(|row| off_row(row, at) <= job.tool.flat_radius().mm + tol::SAME_POINT.mm);
                prop_assert!(swept, "{:?} is left at {}", at, z);
            }
        }
    }
    // both ends of every row stand as far past the edge as asked
    for row in &rows {
        let way = (row.to.flat() - row.from.flat()).unit().expect("a row of some length").get();
        let along = |at: Point2| (at - Point2::ORIGIN).dot(way);
        let edges = [along(case.area.min), along(case.area.max)];
        let past = radius + case.run_out;
        let begins = edges[0].min(edges[1]) - along(row.from.flat());
        let ends = along(row.to.flat()) - edges[0].max(edges[1]);
        prop_assert!((begins - past).abs() <= tol::WELD.mm && (ends - past).abs() <= tol::WELD.mm, "{:?}", row);
    }
    let known = |z: f64| levels.iter().any(|level| (level - z).abs() <= tol::SAME_POINT.mm);
    prop_assert!(rows.iter().all(|row| known(row.from.z) && known(row.to.z)), "a row between the levels");
    for leg in path.legs() {
        let to = leg.step.to();
        let down = matches!(leg.step.kind(), MoveKind::Plunge | MoveKind::LeadIn);
        prop_assert!(!down || !over(case.area, to.flat(), radius), "comes down on the stock at {:?}", to);
        let flies = matches!(leg.step.kind(), MoveKind::Rapid | MoveKind::Retract);
        prop_assert!(!flies || to.z > job.heights.top(), "a rapid at {:?} under the top", to);
    }
    // the hand of the stock ahead: the next row of the level stands where the stock is not cut yet
    if let FaceRows::OneWay(direction) = case.rows {
        let ahead_left =
            match (direction, case.spindle) {
                (Direction::Climb, SpindleTurn::Clockwise)
                | (Direction::Conventional, SpindleTurn::CounterClockwise) => -1.0,
                (Direction::Conventional, SpindleTurn::Clockwise)
                | (Direction::Climb, SpindleTurn::CounterClockwise) => 1.0,
            };
        for pair in rows.windows(2).filter(|pair| (pair[0].from.z - pair[1].from.z).abs() <= tol::SAME_POINT.mm) {
            let way = pair[0].to.flat() - pair[0].from.flat();
            let next = pair[1].from.flat() - pair[0].from.flat();
            prop_assert!(way.cross(next) * ahead_left > 0.0, "the stock ahead on the wrong hand");
        }
    }
    Ok(())
}

/// How far `at` stands from the line of `row`, within its ends.
fn off_row(row: &Row, at: Point2) -> f64 {
    let way = row.to.flat() - row.from.flat();
    let t = ((at - row.from.flat()).dot(way) / way.dot(way)).clamp(0.0, 1.0);
    (row.from.flat() + way * t).distance(at)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn a_facing_sweeps_the_whole_rectangle_and_comes_down_beside_it(case in case()) {
        faced_as_it_should(&case)?;
    }

    /// Staying down, a facing cuts the same rows at the same levels and rises once less for every level after the
    /// first: back over the level just cut, down past the edge.
    #[test]
    fn a_facing_asked_to_stay_down_cuts_the_same_rows_and_rises_once_less_a_level(case in case()) {
        let lifted = Case { between: Between::Lift, ..case }.job();
        let down = Case { between: Between::StayDown, ..case }.job();
        let fail = |refused| TestCaseError::fail(format!("{refused:?}"));
        let lifted_path = lifted.toolpath().map_err(fail)?;
        let down_path = down.toolpath().map_err(fail)?;
        let ends = |path: &Toolpath| rows_of(path).iter().map(|row| [row.from, row.to]).collect::<Vec<_>>();
        prop_assert_eq!(ends(&lifted_path), ends(&down_path), "other rows");
        let rises = |path: &Toolpath| path.legs().filter(|leg| leg.step.kind() == MoveKind::Retract).count();
        let levels = lifted.heights.levels(lifted.step_down).expect("levels").len();
        prop_assert_eq!(rises(&down_path) + levels - 1, rises(&lifted_path));
    }
}

/// A STOCK NO WIDER THAN THE STEPOVER IS TAKEN BY ONE ROW ALONG ITS MIDDLE.
#[test]
fn a_narrow_stock_is_faced_by_one_row_along_its_middle() {
    let area = Span2 { min: Point2 { x: 0.0, y: 10.0 }, max: Point2 { x: 4.0, y: 60.0 } };
    let spindle = SpindleTurn::Clockwise;
    let case =
        Case { area, corner: 0.0, share: 0.8, run_out: 2.0, rows: FaceRows::BothWays, spindle, between: Between::Lift };
    let path = case.job().toolpath().expect("a facing");
    let rows = rows_of(&path);
    let levels = kit::heights().levels(kit::step_2()).expect("levels").len();
    assert_eq!(rows.len(), levels, "one row a level");
    assert!(rows.iter().all(|row| (row.from.x - 2.0).abs() <= tol::SAME_POINT.mm), "off the middle: {rows:?}");
}

/// One refusal of the facing: the stepover that meets it and the key it is said by.
struct Refused {
    what: &'static str,
    share: f64,
    wide: f64,
    key: &'static str,
}

#[test]
fn every_refusal_of_a_facing_is_met_by_its_own_input_and_said_by_its_own_key() {
    use qymcad_phrase::{Said as _, Tone};
    use qymcad_toolpath::{Heights, HeightsSpec};
    let rows = [
        Refused { what: "wider than the cutter", share: 1.1, wide: 40.0, key: "toolpath-stepover-past-row" },
        Refused { what: "too many rows", share: 0.001, wide: 40.0, key: "toolpath-face-too-many-rows" },
    ];
    let case = |row: &Refused| Case {
        area: Span2 { min: Point2::ORIGIN, max: Point2 { x: row.wide, y: row.wide } },
        corner: 0.0,
        share: row.share,
        run_out: 2.0,
        rows: FaceRows::BothWays,
        spindle: SpindleTurn::Clockwise,
        between: Between::Lift,
    };
    for row in &rows {
        let refusal = case(row).job().toolpath().expect_err(row.what);
        assert_eq!(refusal.tone(), Tone::Refusal, "{}: not said as a refusal", row.what);
        assert_eq!(refusal.phrase().key.text(), row.key, "{}: said by another key", row.what);
    }
    let deep = Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -30.0 }).expect("in order");
    let fine = Refused { what: "fine", share: 0.5, wide: 40.0, key: "" };
    let refusal = FaceJob { heights: deep, ..case(&fine).job() }.toolpath().expect_err("deeper than the flutes");
    assert_eq!(refusal.phrase().key.text(), "toolpath-deeper-than-flutes");
}
