//! A DRILLING ORDERS ITS HOLES BY A SHORT WAY AND CUTS THEM INTO CYCLES OF ONE LEVEL, over 1 to 200 generated holes on
//! up to four levels: every hole is drilled once, every cycle holds holes of one level, no exchange of two legs
//! shortens the way left, and the same holes in another order give the same way. A cycle spelt out goes down every
//! hole to its bottom, no peck deeper than its step, with a pause at the bottom of each hole of a cycle that pauses;
//! a twist drill refuses a point angle out of (0, 180) deg and reaches 0.30 of its diameter past it at 118 deg.

use proptest::prelude::*;
use qymcad_math::{Angle, Length, Point2, tol};
use qymcad_toolpath::{
    CycleMove, CycleReturn, DrillCycle, DrillJob, DrillSpec, Dwell, FeedRef, HoleAt, InputRefusal, Peck, SpindleTurn,
    TwistDrill, TwistDrillSize, way_length,
};

/// The levels a hole is drawn on: retract and bottom.
const LEVELS: [HoleLevel; 4] = [
    HoleLevel { retract: 2.0, bottom: -5.0 },
    HoleLevel { retract: 2.0, bottom: -12.0 },
    HoleLevel { retract: -8.0, bottom: -15.0 },
    HoleLevel { retract: 7.0, bottom: 0.0 },
];

/// The two heights of a level.
#[derive(Clone, Copy, Debug)]
struct HoleLevel {
    retract: f64,
    bottom: f64,
}

fn holes() -> impl Strategy<Value = Vec<HoleAt>> {
    prop::collection::vec((0u32..400, 0u32..300, 0usize..4), 1..200).prop_map(|drawn| {
        let mut holes: Vec<HoleAt> = Vec::new();
        for (x, y, level) in drawn {
            let at = Point2 { x: f64::from(x) / 2.0, y: f64::from(y) / 2.0 };
            // one hole to a place: a second hole on the same axis is no hole to drill
            if holes.iter().all(|hole| hole.at.distance(at) > tol::WELD.mm) {
                let HoleLevel { retract, bottom } = LEVELS[level];
                holes.push(HoleAt { at, retract, bottom });
            }
        }
        holes
    })
}

/// The job over `holes`, from the origin.
fn job(holes: &[HoleAt]) -> DrillJob<'_> {
    DrillJob { holes, start: 20.0, peck: Peck::Whole, back: CycleReturn::Start, from: Point2 { x: 0.0, y: 0.0 } }
}

/// The places of the cycles, in the order drilled.
fn drilled(cycles: &[DrillCycle]) -> Vec<Point2> {
    cycles.iter().flat_map(|cycle| cycle.spec().holes.iter().copied()).collect()
}

fn ordered_as_it_should(holes: &[HoleAt]) -> Result<(), TestCaseError> {
    let cycles = job(holes).cycles().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let way = drilled(&cycles);
    prop_assert_eq!(way.len(), holes.len(), "a hole drilled twice or left");
    for hole in holes {
        prop_assert!(way.iter().any(|at| at.distance(hole.at) <= tol::WELD.mm), "the hole {:?} is left", hole.at);
    }
    // a new cycle exactly where the level changes along the way
    let level_of = |at: &Point2| {
        holes.iter().find(|hole| hole.at.distance(*at) <= tol::WELD.mm).map(|hole| (hole.retract, hole.bottom))
    };
    let levels: Vec<_> = way.iter().map(level_of).collect();
    let changes = levels.windows(2).filter(|pair| pair[0] != pair[1]).count();
    prop_assert_eq!(cycles.len(), changes + 1, "the cycles are not the runs of one level");
    for cycle in &cycles {
        let spec = cycle.spec();
        for at in &spec.holes {
            let hole = holes.iter().find(|hole| hole.at.distance(*at) <= tol::WELD.mm).expect("a hole asked");
            prop_assert!(
                (hole.retract - spec.retract).abs() <= tol::HELD.mm
                    && (hole.bottom - spec.bottom).abs() <= tol::HELD.mm,
                "a hole of another level in a cycle"
            );
        }
    }
    // no exchange of two legs shortens the open way from the origin
    let order: Vec<usize> = (0..way.len()).collect();
    let from = Point2 { x: 0.0, y: 0.0 };
    let length = way_length(&way, from, &order);
    for first in 0..way.len() {
        for last in (first + 1)..way.len() {
            let mut turned = order.clone();
            turned[first..=last].reverse();
            let shorter = way_length(&way, from, &turned);
            prop_assert!(shorter + tol::HELD.mm >= length, "turning {}..={} shortens the way", first, last);
        }
    }
    // the same holes in another order: the same way
    let mut turned_round: Vec<HoleAt> = holes.to_vec();
    turned_round.reverse();
    let again = job(&turned_round).cycles().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    prop_assert_eq!(drilled(&again), way, "the order of the holes asked changed the way");
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn every_hole_is_drilled_once_by_a_way_no_exchange_shortens_in_cycles_of_one_level(holes in holes()) {
        ordered_as_it_should(&holes)?;
    }
}

#[test]
fn a_cycle_spelt_out_goes_down_every_hole_to_its_bottom_by_its_pecks_and_pauses_where_it_pauses() {
    use qymcad_curve2::thread::Hand;
    let dwell = Dwell::new(std::time::Duration::from_millis(500)).expect("a pause");
    let step = Length::mm(3.0);
    let holes = vec![Point2 { x: 10.0, y: 10.0 }, Point2 { x: 30.0, y: 10.0 }, Point2 { x: 30.0, y: 20.0 }];
    let pecks = [
        Peck::Whole,
        Peck::WholeDwell { dwell },
        Peck::Steps { step },
        Peck::ChipBreak { step },
        Peck::Tapped { hand: Hand::Right },
        Peck::Tapped { hand: Hand::Left },
        Peck::FedOut { dwell: None },
        Peck::FedOut { dwell: Some(dwell) },
    ];
    for peck in pecks {
        for back in [CycleReturn::Start, CycleReturn::Retract] {
            let spec = DrillSpec {
                holes: holes.clone(),
                start: 10.0,
                retract: 1.0,
                bottom: -12.5,
                peck,
                back,
                feed: FeedRef::Plunge,
            };
            let cycle = DrillCycle::new(spec).expect("a cycle");
            let moves = cycle.spelt_out();
            let mut reached = 1.0;
            let mut bottoms = 0;
            let mut pauses = 0;
            let mut turns: Vec<SpindleTurn> = Vec::new();
            let mut after_bottom = false;
            for (place, step_of) in moves.iter().enumerate() {
                if let CycleMove::Dwell { .. } = step_of {
                    assert!(after_bottom, "{peck:?}: a pause not at the bottom");
                }
                after_bottom = matches!(step_of, CycleMove::Dwell { .. } | CycleMove::Spindle { .. }) && after_bottom
                    || matches!(step_of, CycleMove::Feed { to } if (to.z + 12.5).abs() <= tol::HELD.mm);
                // between two feeds down one hole: out to the retract plane for chips, a back-off to break them
                if let (Some(CycleMove::Feed { .. }), CycleMove::Rapid { to }) =
                    (place.checked_sub(1).map(|at| moves[at]), step_of)
                {
                    let next_feeds =
                        matches!(moves.get(place + 1), Some(CycleMove::Feed { .. } | CycleMove::Rapid { .. }));
                    let going_on = moves[place + 1..]
                        .iter()
                        .take_while(|later| !matches!(later, CycleMove::Across { .. }))
                        .any(|later| matches!(later, CycleMove::Feed { .. }));
                    if next_feeds && going_on {
                        match peck {
                            Peck::Steps { .. } => {
                                assert!((to.z - 1.0).abs() <= tol::HELD.mm, "{peck:?}: not out to the retract plane");
                            }
                            Peck::ChipBreak { .. } => assert!(
                                (to.z - reached - 0.254).abs() <= tol::HELD.mm,
                                "{peck:?}: a back-off of {}",
                                to.z - reached
                            ),
                            Peck::Whole | Peck::WholeDwell { .. } | Peck::Tapped { .. } | Peck::FedOut { .. } => {
                                panic!("{peck:?}: a stroke after the bottom")
                            }
                        }
                    }
                }
                match *step_of {
                    CycleMove::Feed { to } => {
                        let deepest = peck.step().map_or(f64::NEG_INFINITY, |step| reached - step.mm);
                        assert!(to.z >= deepest - tol::HELD.mm, "{peck:?}: a peck of {} past its step", reached - to.z);
                        assert!(to.z >= -12.5 - tol::HELD.mm, "{peck:?}: below the bottom");
                        if (to.z + 12.5).abs() <= tol::HELD.mm {
                            bottoms += 1;
                        }
                        reached = to.z;
                    }
                    CycleMove::Across { .. } => reached = 1.0,
                    CycleMove::Rapid { to } => {
                        assert!(to.z >= reached - tol::HELD.mm, "{peck:?}: a rapid down into the cut");
                    }
                    CycleMove::Dwell { .. } => pauses += 1,
                    // a tap and a reamer leave their hole at the feed, up to the retract plane
                    CycleMove::FeedOut { to } => {
                        assert!(matches!(peck, Peck::Tapped { .. } | Peck::FedOut { .. }), "{peck:?}: fed out");
                        assert!((to.z - 1.0).abs() <= tol::HELD.mm, "{peck:?}: fed out to {}", to.z);
                        reached = to.z;
                    }
                    CycleMove::Spindle { turn } => turns.push(turn),
                }
            }
            let walked = Walked { turns, bottoms, pauses };
            ends_as_asked(&cycle, &moves, walked, Asked { peck, back, holes: holes.len() });
        }
    }
}

/// What the walk of the moves of one cycle counted.
struct Walked {
    turns: Vec<SpindleTurn>,
    bottoms: usize,
    pauses: usize,
}

/// What one cycle was asked: its peck, its return and how many holes.
#[derive(Clone, Copy)]
struct Asked {
    peck: Peck,
    back: CycleReturn,
    holes: usize,
}

/// The turns of the spindle, the bottoms and the pauses `walked` counted as `asked` wants them, every hole left at the
/// level of its return, and the drawing of `cycle` its moves `moves`.
fn ends_as_asked(cycle: &DrillCycle, moves: &[CycleMove], walked: Walked, asked: Asked) {
    use qymcad_curve2::thread::Hand;
    let Walked { turns, bottoms, pauses } = walked;
    let Asked { peck, back, .. } = asked;
    // a tap is turned back at the bottom and on again at the top, the way its hand turns it in
    let wanted_turns: Vec<SpindleTurn> = match peck {
        Peck::Tapped { hand: Hand::Right } => [SpindleTurn::CounterClockwise, SpindleTurn::Clockwise].repeat(3),
        Peck::Tapped { hand: Hand::Left } => [SpindleTurn::Clockwise, SpindleTurn::CounterClockwise].repeat(3),
        Peck::Whole | Peck::WholeDwell { .. } | Peck::Steps { .. } | Peck::ChipBreak { .. } | Peck::FedOut { .. } => {
            Vec::new()
        }
    };
    assert_eq!(turns, wanted_turns, "{peck:?}: the turns of the spindle");
    assert_eq!(bottoms, asked.holes, "{peck:?}: every hole to its bottom once");
    // every hole left at the level of its return
    let back_to = match back {
        CycleReturn::Start => 10.0,
        CycleReturn::Retract => 1.0,
    };
    let placed: Vec<CycleMove> = moves.iter().copied().filter(|one| one.to().is_some()).collect();
    let lefts = placed.windows(2).filter(|pair| matches!(pair[1], CycleMove::Across { .. })).map(|pair| pair[0]);
    for left in lefts.chain(placed.last().copied()) {
        let to = left.to().expect("a move to a place");
        assert!(
            matches!(left, CycleMove::Rapid { .. } | CycleMove::FeedOut { .. }),
            "{peck:?}: a hole left by {left:?}"
        );
        assert!((to.z - back_to).abs() <= tol::HELD.mm, "{peck:?} {back:?}: left at {}", to.z);
    }
    let wanted =
        if matches!(peck, Peck::WholeDwell { .. } | Peck::FedOut { dwell: Some(_) }) { asked.holes } else { 0 };
    assert_eq!(pauses, wanted, "{peck:?}: the pauses");
    let drawn = cycle.toolpath(qymcad_toolpath::FeedTable {
        cut: qymcad_toolpath::Feed::new(100.0).expect("a feed"),
        plunge: qymcad_toolpath::Feed::new(100.0).expect("a feed"),
    });
    // the drawing is the cycle spelt out, the pauses left out and a move of no length dropped, each to its end
    let drawn = drawn.expect("the cycle is drawn");
    let mut ends: Vec<_> = moves.iter().filter_map(CycleMove::to).collect();
    ends.dedup_by(|later, earlier| later.distance(*earlier) <= tol::SAME_POINT.mm);
    let drawn_ends: Vec<_> = drawn.moves().iter().map(qymcad_toolpath::Move::to).collect();
    assert_eq!(drawn_ends, ends, "{peck:?}: the drawing is not the cycle");
}

#[test]
fn a_twist_drill_takes_a_point_between_0_and_180_deg_and_reaches_its_tip_past_it() {
    let size = |degrees: f64| TwistDrillSize {
        diameter: Length::mm(10.0),
        tip_angle: Angle::degrees(degrees),
        flute_length: Length::mm(30.0),
    };
    for degrees in [0.0, 180.0, -5.0, 200.0, f64::NAN] {
        let refused = TwistDrill::new(size(degrees));
        assert!(matches!(refused, Err(InputRefusal::TipAngleOutOfRange { .. })), "{degrees} deg taken");
    }
    let drill = TwistDrill::new(size(118.0)).expect("a common drill");
    assert!((drill.tip_length().mm - 3.0044).abs() <= 1e-3, "the tip of 118 deg is {}", drill.tip_length().mm);
    let flat = TwistDrill::new(size(179.0)).expect("a nearly flat point");
    assert!(flat.tip_length().mm < 0.1, "a point of 179 deg reaches {}", flat.tip_length().mm);
}

#[test]
fn the_way_of_an_order_is_the_sum_of_its_legs_from_where_the_cutter_stands() {
    let from = Point2 { x: 0.0, y: 0.0 };
    let square = [Point2 { x: 1.0, y: 0.0 }, Point2 { x: 1.0, y: 1.0 }, Point2 { x: 0.0, y: 1.0 }];
    assert!((way_length(&square, from, &[0, 1, 2]) - 3.0).abs() <= tol::HELD.mm, "round the square");
    assert!((way_length(&square, from, &[1, 0, 2]) - (2.0_f64.sqrt() + 1.0 + 2.0_f64.sqrt())).abs() <= tol::HELD.mm);
    assert!(way_length(&square, from, &[]).abs() <= tol::HELD.mm, "no place, no way");
}

/// Holes scattered on a plate of 400 x 300 by a fixed step of a linear congruential walk: the same plate every run.
fn scattered(count: u32) -> Vec<HoleAt> {
    let mut seed: u64 = 12_345;
    let mut next = || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        f64::from(u32::try_from(seed >> 40).unwrap_or(0)) / f64::from(1u32 << 24)
    };
    (0..count)
        .map(|_| HoleAt { at: Point2 { x: next() * 400.0, y: next() * 300.0 }, retract: 2.0, bottom: -5.0 })
        .collect()
}

#[test]
fn the_order_of_two_thousand_holes_settles_in_a_handful_of_passes_of_2_opt() {
    for count in [200u32, 2000] {
        let holes = scattered(count);
        let before = qymcad_math::work::done_here();
        let cycles = job(&holes).cycles().expect("the holes ordered");
        let weighed = qymcad_math::work::done_here().since(before).of(qymcad_math::work::WorkKind::LegsWeighed);
        let n = u64::from(count);
        let pass = n * (n - 1) / 2;
        let passes = weighed / pass;
        eprintln!("{count} holes: {passes} passes ({weighed} exchanges weighed)");
        assert!(passes <= 8, "{count} holes took {passes} passes of 2-opt");
        assert_eq!(drilled(&cycles).len(), holes.len());
    }
}
