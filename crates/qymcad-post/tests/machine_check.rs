//! A program is held against its machine before it is written: a path longer along an axis than the axis travels, a
//! speed outside the range of the spindle, a feed faster than the machine feeds and a tool past the pockets of the
//! changer are refused in words, each only where the profile knows it; what fits passes.

#[expect(dead_code, reason = "each probe of the post takes what it needs of the shared reference part")]
mod common;

use common::{Operation, Swap, machine_source};
use qymcad_math::{Box3, Length, Point3, Span3};
use qymcad_phrase::{Said, Tone};
use qymcad_post::{Axis, Machine, MachineCheck, MachineRefusal};

/// The box of a path held against the machines: 46 across X, 36 across Y, 15 along Z.
const REACH: Box3 =
    Box3::Spanned(Span3 { min: Point3 { x: -3.0, y: -3.0, z: -3.0 }, max: Point3 { x: 43.0, y: 33.0, z: 12.0 } });

/// One profile, the operation held against it and what must come of it.
struct Row {
    /// What the row shows.
    what: &'static str,
    /// The text of the router replaced, and what replaces it.
    swap: Swap,
    /// The operation of the reference part.
    operation: Operation,
    /// The kind of refusal wanted; `None` for a program that fits.
    wanted: Option<Wanted>,
}

/// The kind of a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wanted {
    /// Past the travel of an axis.
    Travel(Axis),
    /// Outside the range of the spindle.
    Speed,
    /// Faster than the machine feeds.
    Feed,
    /// Past the pockets.
    Pockets,
}

/// The kind of `refusal`.
fn kind_of(refusal: &MachineRefusal) -> Wanted {
    match refusal {
        MachineRefusal::PathPastTravel { axis, .. } => Wanted::Travel(*axis),
        MachineRefusal::SpeedPastSpindle { .. } => Wanted::Speed,
        MachineRefusal::FeedPastMachine { .. } => Wanted::Feed,
        MachineRefusal::ToolPastPockets { .. } => Wanted::Pockets,
    }
}

/// The rows of the travels and of the spindle: each refusal with a profile it meets and one it does not.
fn rows() -> Vec<Row> {
    let row = |what, swap, operation, wanted| Row { what, swap, operation, wanted };
    let travels = |to| Swap { from: "travels: Unknown", to };
    vec![
        row("nothing known", Swap { from: "format: 1", to: "format: 1" }, Operation::Contour, None),
        row(
            "X short",
            travels("travels: Known(x_mm: 40.0, y_mm: 100.0, z_mm: 50.0)"),
            Operation::Contour,
            Some(Wanted::Travel(Axis::X)),
        ),
        row(
            "Y short",
            travels("travels: Known(x_mm: 50.0, y_mm: 30.0, z_mm: 50.0)"),
            Operation::Contour,
            Some(Wanted::Travel(Axis::Y)),
        ),
        row(
            "Z short",
            travels("travels: Known(x_mm: 50.0, y_mm: 40.0, z_mm: 10.0)"),
            Operation::Contour,
            Some(Wanted::Travel(Axis::Z)),
        ),
        row(
            "travels to spare",
            travels("travels: Known(x_mm: 46.0, y_mm: 36.0, z_mm: 15.0)"),
            Operation::Contour,
            None,
        ),
        row(
            "spindle too slow",
            Swap { from: "spindle: Unknown", to: "spindle: Range(min_rpm: 1000.0, max_rpm: 12000.0)" },
            Operation::Contour,
            Some(Wanted::Speed),
        ),
        row(
            "spindle too fast",
            Swap { from: "spindle: Unknown", to: "spindle: Range(min_rpm: 20000.0, max_rpm: 24000.0)" },
            Operation::Contour,
            Some(Wanted::Speed),
        ),
        row(
            "spindle fits",
            Swap { from: "spindle: Unknown", to: "spindle: Range(min_rpm: 18000.0, max_rpm: 18000.0)" },
            Operation::Contour,
            None,
        ),
        row(
            "cut too fast",
            Swap { from: "feed_most: Unknown", to: "feed_most: Known(xy_mm_min: 1000.0, z_mm_min: 500.0)" },
            Operation::Contour,
            Some(Wanted::Feed),
        ),
        row(
            "plunge too fast",
            Swap { from: "feed_most: Unknown", to: "feed_most: Known(xy_mm_min: 2000.0, z_mm_min: 200.0)" },
            Operation::Contour,
            Some(Wanted::Feed),
        ),
        row(
            "feeds fit",
            Swap { from: "feed_most: Unknown", to: "feed_most: Known(xy_mm_min: 1200.0, z_mm_min: 300.0)" },
            Operation::Contour,
            None,
        ),
        row(
            "rapids are no feeds",
            Swap { from: "rapid: Unknown", to: "rapid: Known(xy_mm_min: 1.0, z_mm_min: 1.0)" },
            Operation::Contour,
            None,
        ),
    ]
}

/// The rows of the feeds and of the pockets.
fn feed_rows() -> Vec<Row> {
    let row = |what, swap, operation, wanted| Row { what, swap, operation, wanted };
    vec![
        row(
            "a cut just above the fastest feed",
            Swap { from: "feed_most: Unknown", to: "feed_most: Known(xy_mm_min: 1199.999, z_mm_min: 300.0)" },
            Operation::Contour,
            Some(Wanted::Feed),
        ),
        row(
            "a drilling faster down Z than the machine",
            Swap { from: "feed_most: Unknown", to: "feed_most: Known(xy_mm_min: 2000.0, z_mm_min: 50.0)" },
            Operation::Drill,
            Some(Wanted::Feed),
        ),
        row(
            "a drilling as fast down Z as the machine",
            Swap { from: "feed_most: Unknown", to: "feed_most: Known(xy_mm_min: 2000.0, z_mm_min: 100.0)" },
            Operation::Drill,
            None,
        ),
        row(
            "a drilling at the feed of the cut, faster down Z than the machine",
            Swap { from: "feed_most: Unknown", to: "feed_most: Known(xy_mm_min: 2000.0, z_mm_min: 300.0)" },
            Operation::DrillAtTheCut,
            Some(Wanted::Feed),
        ),
        row(
            "the speed of the drill below the range",
            Swap { from: "spindle: Unknown", to: "spindle: Range(min_rpm: 18000.0, max_rpm: 24000.0)" },
            Operation::Drill,
            Some(Wanted::Speed),
        ),
        row(
            "T2 past one pocket",
            Swap { from: "tool_change: ByHand", to: "tool_change: Changer(pockets: 1)" },
            Operation::Drill,
            Some(Wanted::Pockets),
        ),
        row(
            "T2 in two pockets",
            Swap { from: "tool_change: ByHand", to: "tool_change: Changer(pockets: 2)" },
            Operation::Drill,
            None,
        ),
    ]
}

#[test]
fn every_machine_check_refuses_past_the_machine_and_passes_inside_it() {
    let mut faults = Vec::new();
    for row in rows().into_iter().chain(feed_rows()) {
        let machine =
            Machine::parse(machine_source("generic-router").replacen(row.swap.from, row.swap.to, 1).as_bytes())
                .unwrap_or_else(|problem| panic!("{}: the profile reads: {problem:?}", row.what));
        let program = row.operation.program();
        let refused = machine.refused(&MachineCheck { program: &program, reach: REACH });
        if refused.as_ref().map(kind_of) != row.wanted {
            faults.push(format!("{}: {refused:?}", row.what));
        }
        if let Some(refusal) = refused {
            assert_eq!(refusal.tone(), Tone::Refusal);
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn every_machine_refusal_says_words_of_its_own() {
    let feed = |rate| qymcad_toolpath::Feed::new(rate).expect("a feed");
    let speed = |rpm| qymcad_toolpath::SpindleSpeed::new(rpm).expect("a speed");
    let range = Machine::parse(
        machine_source("generic-router")
            .replacen("spindle: Unknown", "spindle: Range(min_rpm: 1000.0, max_rpm: 2000.0)", 1)
            .as_bytes(),
    )
    .map(|machine| machine.spindle().clone())
    .expect("a profile");
    let qymcad_post::SpindleRange::Range(range) = range else { panic!("a range") };
    let said = [
        MachineRefusal::PathPastTravel { axis: Axis::X, path: Length::mm(46.0), travel: Length::mm(40.0) },
        MachineRefusal::SpeedPastSpindle { speed: speed(3000.0), range },
        MachineRefusal::FeedPastMachine { axis: Axis::Z, feed: feed(100.0), most: feed(50.0) },
        MachineRefusal::ToolPastPockets { number: 2, pockets: 1 },
    ]
    .map(|refusal| refusal.phrase().key.text().to_owned());
    assert_eq!(
        said,
        ["cam-path-past-travel", "cam-speed-past-spindle", "cam-feed-past-machine", "cam-tool-past-pockets"]
    );
}
