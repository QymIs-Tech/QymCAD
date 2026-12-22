//! A CUTTER COMES DOWN AT A RAPID TO THE FEED HEIGHT AND FEEDS FROM THERE, whatever cuts: a profile, a pocket by rings
//! and adaptive, a facing, a V-carving, each at feed heights from the retract plane down to just over the material. The
//! lowest rapid ends at the feed height, every fed move and every rise is the one of the same job fed from the retract
//! plane, and a feed height at the retract plane is that very path.

use qymcad_curve2::arrange::Region;
use qymcad_math::{Length, Point2, Span2, Vec2, tol};
use qymcad_toolpath::{
    Between, ClearBy, Direction, FaceJob, FaceRows, Heights, HeightsSpec, Move, MoveKind, PocketJob, ProfileJob,
    RunOut, Side, SpindleTurn, Stepover, Toolpath, VCarveJob,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// The retract plane of the heights, mm over the material.
const RETRACT: f64 = 3.0;

/// The heights of every job: 3 mm deep, in reach of the flank of the cone.
fn heights() -> Heights {
    Heights::new(HeightsSpec { clearance: 10.0, retract: RETRACT, top: 0.0, bottom: -3.0 }).expect("heights in order")
}

/// A job of the table: its name and its path between the heights given.
struct Job {
    name: &'static str,
    path: fn(Heights) -> Toolpath,
}

/// The profile of a square from outside.
fn profile(heights: Heights) -> Toolpath {
    let chains = kit::sided(&[kit::square(30.0)], Side::Outside);
    ProfileJob { heights, ..kit::job(&chains, Direction::Climb, kit::direct()) }.toolpath().expect("a profile")
}

/// The pocket of a square cleared by `clearing`, a step of `stepover` mm aside.
fn pocket(heights: Heights, clearing: ClearBy, stepover: f64) -> Toolpath {
    let regions = [Region { outer: kit::square(30.0), holes: Vec::new() }];
    let stepover = Stepover::new(Length::mm(stepover)).expect("a stepover");
    PocketJob { heights, clearing, ..kit::pocket(&regions, stepover) }.toolpath().expect("a pocket")
}

/// A facing one way: it comes down over the start of every row.
fn facing(heights: Heights) -> Toolpath {
    FaceJob {
        area: Span2 { min: Point2 { x: 0.0, y: 0.0 }, max: Point2 { x: 30.0, y: 20.0 } },
        tool: kit::mill_6(),
        heights,
        step_down: kit::step_2(),
        stepover: Stepover::new(Length::mm(4.0)).expect("a stepover"),
        run_out: RunOut::DEFAULT,
        feeds: kit::feeds(),
        rows: FaceRows::OneWay(Direction::Climb),
        spindle: SpindleTurn::Clockwise,
        between: Between::Lift,
    }
    .toolpath()
    .expect("a facing")
}

/// The carving of a slot 2 mm wide.
fn carving(heights: Heights) -> Toolpath {
    let regions = [Region { outer: kit::slot(Vec2 { x: 20.0, y: 2.0 }), holes: Vec::new() }];
    VCarveJob { regions: &regions, cone: kit::cone(60.0), heights, step_down: kit::step_2(), feeds: kit::feeds() }
        .toolpath()
        .expect("a carving")
}

/// Every job of the table.
const JOBS: [Job; 5] = [
    Job { name: "profile", path: profile },
    Job { name: "pocket by rings", path: |heights| pocket(heights, ClearBy::Rings, 2.0) },
    Job { name: "adaptive pocket", path: |heights| pocket(heights, ClearBy::Adaptive, 1.0) },
    Job { name: "facing one way", path: facing },
    Job { name: "V-carving", path: carving },
];

/// The lowest place a rapid of `path` ends at.
fn lowest_rapid(path: &Toolpath) -> f64 {
    let rapids = path.moves().iter().filter(|step| step.kind() == MoveKind::Rapid);
    rapids.map(|step| step.to().z).fold(f64::INFINITY, f64::min)
}

/// The moves of `path` that are no rapids.
fn but_rapids(path: &Toolpath) -> Vec<Move> {
    path.moves().iter().filter(|step| step.kind() != MoveKind::Rapid).copied().collect()
}

#[test]
fn every_job_comes_down_at_a_rapid_to_the_feed_height_and_cuts_as_it_does_fed_from_the_retract_plane() {
    for job in JOBS {
        let plain = (job.path)(heights());
        assert!((lowest_rapid(&plain) - RETRACT).abs() <= tol::SAME_POINT.mm, "{}: fed from the retract", job.name);
        for feed in [RETRACT, 2.0, 0.5, 0.01] {
            let path = (job.path)(heights().feeding_from(feed).expect("a feed height in order"));
            let lowest = lowest_rapid(&path);
            assert!((lowest - feed).abs() <= tol::SAME_POINT.mm, "{}: fed from {feed}, down to {lowest}", job.name);
            assert_eq!(but_rapids(&path), but_rapids(&plain), "{}: fed from {feed} it cuts otherwise", job.name);
        }
        let same = (job.path)(heights().feeding_from(RETRACT).expect("a feed height at the retract"));
        assert_eq!(same.moves(), plain.moves(), "{}: fed from the retract plane by name", job.name);
    }
}
