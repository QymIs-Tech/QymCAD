//! A PATH AGAINST THE CLOCK: the time of a path is the sum of its moves at their feeds, of its flights at the slower
//! axis and of the pauses of its drilling; the cutter found at a time stands on the path and never goes back.

use qymcad_curve2::Winding;
use qymcad_math::{Length, Point2, Point3};
use qymcad_toolpath::{
    ArcTo, AxisFeeds, Clocked, Direction, DrillCycle, DrillSpec, Dwell, Feed, FeedRef, Motion, Move, MoveKind, Peck,
    Side, Spent, Toolpath, ToolpathWriter,
};

#[path = "common/kit.rs"]
#[expect(dead_code, reason = "the kit is shared by the probes of the crate; this one takes the job and its shapes")]
mod kit;
use kit::{direct, feeds, job, shapes, sided};

/// Flights of 5000 mm/min across and 1000 up and down.
fn rates() -> AxisFeeds {
    AxisFeeds { xy: Feed::new(5000.0).expect("a feed"), z: Feed::new(1000.0).expect("a feed") }
}

/// A path of one flight down, one cut and one flight up and across.
fn three_moves() -> Toolpath {
    let mut writer = ToolpathWriter::new(feeds());
    let at = |x: f64, z: f64| Point3 { x, y: 0.0, z };
    let mut push = |kind, motion| writer.push(Move::new(kind, motion).expect("a move")).expect("in order");
    push(MoveKind::Rapid, Motion::Rapid { to: at(0.0, 10.0) });
    push(MoveKind::Rapid, Motion::Rapid { to: at(0.0, 0.0) });
    push(MoveKind::Cut, Motion::Line { to: at(80.0, 0.0), feed: FeedRef::Cut });
    push(MoveKind::Retract, Motion::Rapid { to: at(0.0, 10.0) });
    writer.finish()
}

#[test]
fn a_path_takes_the_sum_of_its_moves_the_slower_axis_ending_a_flight() {
    let clocked = three_moves().clocked(rates());
    let takes: Vec<f64> = clocked.stretches().iter().map(|one| one.takes).collect();
    // down 10 at 1000: 0.6 s; 80 at 800: 6 s; back 80 at 5000 is 0.96 s, up 10 at 1000 is 0.6 s
    let wanted = [0.6, 6.0, 0.96];
    assert_eq!(takes.len(), wanted.len());
    for (takes, wanted) in takes.iter().zip(wanted) {
        assert!((takes - wanted).abs() < 1e-9, "{takes} against {wanted}");
    }
    assert!((clocked.total() - 7.56).abs() < 1e-9, "{}", clocked.total());
    let moment = clocked.at(3.6).expect("in the cut");
    let place = clocked.stretches()[moment.stretch].course.at(moment.share);
    assert!(place.distance(Point3 { x: 40.0, y: 0.0, z: 0.0 }) < 1e-9, "{place:?}");
}

/// Half a turn of R 10 rising 5 at 800 mm/min: 31.416 across and 5 up is 31.811 mm, 2.3859 s. A flight along the
/// diagonal ends when X and Y both do: 80 and 60 at 5000 is 0.96 s.
#[test]
fn a_turn_takes_its_true_length_and_a_diagonal_flight_its_longest_axis() {
    let mut writer = ToolpathWriter::new(feeds());
    let at = |x: f64, y: f64, z: f64| Point3 { x, y, z };
    let mut push = |kind, motion| writer.push(Move::new(kind, motion).expect("a move")).expect("in order");
    push(MoveKind::Rapid, Motion::Rapid { to: at(10.0, 0.0, 0.0) });
    let arc = ArcTo { to: at(-10.0, 0.0, 5.0), centre: Point2::ORIGIN, turn: Winding::CounterClockwise };
    push(MoveKind::Cut, Motion::Arc { arc, feed: FeedRef::Cut });
    push(MoveKind::Rapid, Motion::Rapid { to: at(70.0, 60.0, 5.0) });
    let clocked = writer.finish().clocked(rates());
    let wanted = (10.0 * std::f64::consts::PI).hypot(5.0) / 800.0 * 60.0;
    assert!((clocked.stretches()[0].takes - wanted).abs() < 1e-9, "{:?}", clocked.stretches());
    assert!((clocked.stretches()[1].takes - 0.96).abs() < 1e-9, "{:?}", clocked.stretches());
}

/// The places the cutter stands at over the time of `clocked`, stepped evenly: each on the path, the order kept.
fn walked(clocked: &Clocked, what: &str) {
    let mut last = 0.0;
    for k in 0..=500_u32 {
        let time = clocked.total() * f64::from(k) / 500.0;
        let moment = clocked.at(time).expect("a path with stretches");
        let one = clocked.stretches()[moment.stretch];
        let back = one.start + one.takes * moment.share;
        assert!((back - time).abs() < 1e-6, "{what}: asked {time}, found {back}");
        assert!(back >= last, "{what}: the cutter goes back");
        last = back;
    }
    let ends = [(-1.0, 0.0), (clocked.total() + 5.0, clocked.total())];
    for (asked, wanted) in ends {
        let moment = clocked.at(asked).expect("a path with stretches");
        let one = clocked.stretches()[moment.stretch];
        assert!((one.start + one.takes * moment.share - wanted).abs() < 1e-9, "{what}: past an end");
    }
}

#[test]
fn the_cutter_stands_on_its_path_at_every_time_of_every_shape() {
    for shape in shapes() {
        let chains = [shape.chain];
        let path = job(&sided(&chains, Side::Outside), Direction::Climb, direct()).toolpath().expect(shape.name);
        let clocked = path.clocked(rates());
        let joined = clocked.stretches().windows(2).all(|pair| {
            (pair[0].start + pair[0].takes - pair[1].start).abs() < 1e-9
                && pair[0].course.to().distance(pair[1].course.from()) < 1e-9
        });
        assert!(joined, "{}: a gap between two stretches", shape.name);
        walked(&clocked, shape.name);
    }
    assert!(ToolpathWriter::new(feeds()).finish().clocked(rates()).at(1.0).is_none(), "a path of no move");
}

#[test]
fn a_drilling_takes_its_pauses_and_its_pecks() {
    let clocked = |peck: Peck| {
        let spec = DrillSpec {
            holes: vec![Point2::ORIGIN, Point2 { x: 50.0, y: 0.0 }],
            start: 10.0,
            retract: 2.0,
            bottom: -18.0,
            peck,
            back: qymcad_toolpath::CycleReturn::Retract,
            feed: FeedRef::Plunge,
        };
        let cycle = DrillCycle::new(spec).expect("a cycle");
        DrillCycle::clocked([&cycle], feeds(), rates())
    };
    let whole = clocked(Peck::Whole);
    // down at 200: 20 mm is 6 s a hole
    let fed = |clocked: &Clocked| -> f64 {
        clocked.stretches().iter().filter(|one| one.spent == Spent::Feed).map(|one| one.takes).sum()
    };
    assert!((fed(&whole) - 12.0).abs() < 1e-9, "{}", fed(&whole));
    let dwell = Dwell::new(std::time::Duration::from_millis(1500)).expect("a pause");
    let paused = clocked(Peck::WholeDwell { dwell });
    assert!((paused.total() - whole.total() - 3.0).abs() < 1e-9, "two pauses of a second and a half");
    let pecked = clocked(Peck::Steps { step: Length::mm(5.0) });
    assert!(pecked.total() > whole.total() + 1.0, "the way up and down between pecks takes no time");
    walked(&paused, "a drilling with pauses");
    walked(&pecked, "a drilling in pecks");
}

/// Two cycles of one hole each, the second 30 mm aside and 5 deeper, timed by hand: down to 2 over the mouth from 10 is
/// 8 at 1000, down at 200, up to the plane, across 30 at 5000 and on to the second hole from where the first left off.
#[test]
fn the_cycles_of_a_drilling_run_one_after_another_with_the_flight_between_them() {
    let cycle = |x: f64, bottom: f64| {
        DrillCycle::new(DrillSpec {
            holes: vec![Point2 { x, y: 0.0 }],
            start: 10.0,
            retract: 2.0,
            bottom,
            peck: Peck::Whole,
            back: qymcad_toolpath::CycleReturn::Start,
            feed: FeedRef::Plunge,
        })
        .expect("a cycle")
    };
    let cycles = [cycle(0.0, -8.0), cycle(30.0, -13.0)];
    let clocked = DrillCycle::clocked(&cycles, feeds(), rates());
    let joined = clocked.stretches().windows(2).all(|pair| pair[0].course.to() == pair[1].course.from());
    assert!(joined, "a gap between two cycles: {:?}", clocked.stretches());
    let spent = |spent: Spent| -> f64 {
        clocked.stretches().iter().filter(|one| one.spent == spent).map(|one| one.takes).sum()
    };
    // 10 and 15 mm at 200
    assert!((spent(Spent::Feed) - 7.5).abs() < 1e-9, "{}", spent(Spent::Feed));
    // down 8, up 18, down 8, up 23 at 1000, and 30 across at 5000
    let flown = 57.0 * 0.06 + 30.0 * 0.012;
    assert!((spent(Spent::Air) - flown).abs() < 1e-9, "{} of {flown}", spent(Spent::Air));
}
