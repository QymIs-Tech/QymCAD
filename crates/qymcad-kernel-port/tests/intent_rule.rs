//! The intent rule, one table: the intent an operation declares, the body measured before (with the tool it brings)
//! and after -> accepted, or the refusal that tells what did not happen. Reported faults are rows: a revolve cut that
//! removed nothing, a hole moved off its face, a thickening grown into the body, a thread groove measured on meshes.

use qymcad_kernel_port::{
    Intent, PieceCount, RefusalReason, ToolVolume, Volume, VolumeChange, VolumeReading, judge_intent, met_to_a_percent,
};
use qymcad_math::tol;

/// A body of one solid of `mm3`, with no tool.
fn body(mm3: f64) -> VolumeReading {
    VolumeReading { volume: Volume::mm3(mm3), pieces: PieceCount::ONE, tool: ToolVolume::NoTool }
}

/// The volumes, in mm^3, of a body and of the tool that meets it.
#[derive(Clone, Copy)]
struct Mixed {
    body: f64,
    tool: f64,
}

/// The volumes, in mm^3, of a body before and after an operation.
#[derive(Clone, Copy)]
struct Change {
    before: f64,
    after: f64,
}

/// A body of one solid of `volumes.body`, met by a tool of `volumes.tool` mm^3.
fn body_and_tool(volumes: Mixed) -> VolumeReading {
    VolumeReading { tool: ToolVolume::Of(Volume::mm3(volumes.tool)), ..body(volumes.body) }
}

/// A body of `pieces` solids of `mm3` in all.
fn in_pieces(mm3: f64, pieces: u32) -> VolumeReading {
    VolumeReading { pieces: PieceCount::of(pieces), ..body(mm3) }
}

/// One row: what is asked, what is measured, what the rule answers.
struct Row {
    case: &'static str,
    intent: Intent,
    before: VolumeReading,
    after: VolumeReading,
    want: Result<(), RefusalReason>,
}

/// The refusal of a removal that removed nothing measurable.
fn nothing_removed(change: Change) -> Result<(), RefusalReason> {
    Err(RefusalReason::NothingRemoved { before: Volume::mm3(change.before), after: Volume::mm3(change.after) })
}

/// The refusal of an addition that added nothing measurable.
fn nothing_added(change: Change) -> Result<(), RefusalReason> {
    Err(RefusalReason::NothingAdded { before: Volume::mm3(change.before), after: Volume::mm3(change.after) })
}

#[expect(clippy::too_many_lines, reason = "one table of every intent and reported fault reads as one piece")]
fn rows() -> Vec<Row> {
    let floor = tol::VOLUME_FLOOR.mm3;
    vec![
        Row {
            case: "a new body from nothing",
            intent: Intent::AddsVolume,
            before: VolumeReading::NOTHING,
            after: body(1000.0),
            want: Ok(()),
        },
        Row {
            case: "a join that grew the body",
            intent: Intent::AddsVolume,
            before: body_and_tool(Mixed { body: 1000.0, tool: 500.0 }),
            after: body(1400.0),
            want: Ok(()),
        },
        Row {
            case: "a join that only touched the body",
            intent: Intent::AddsVolume,
            before: body_and_tool(Mixed { body: 1000.0, tool: 500.0 }),
            after: body(1000.1),
            want: nothing_added(Change { before: 1000.0, after: 1000.1 }),
        },
        Row {
            case: "a change under the floor is no change",
            intent: Intent::AddsVolume,
            before: body(1000.0),
            after: body(1000.0 + floor / 2.0),
            want: nothing_added(Change { before: 1000.0, after: 1000.0 + floor / 2.0 }),
        },
        Row {
            case: "Reported behaviour: a thickening of -30 grew into the body and stood green",
            intent: Intent::AddsVolume,
            before: body(8000.0),
            after: body(8000.0),
            want: nothing_added(Change { before: 8000.0, after: 8000.0 }),
        },
        Row {
            case: "Reported behaviour: a revolve cut that removed nothing was accepted",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 1000.0, tool: 3000.0 }),
            after: body(1000.0),
            want: nothing_removed(Change { before: 1000.0, after: 1000.0 }),
        },
        Row {
            case: "Reported behaviour: a hole moved off its face cut nothing",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 8000.0, tool: 785.4 }),
            after: body(8000.0),
            want: nothing_removed(Change { before: 8000.0, after: 8000.0 }),
        },
        Row {
            case: "a tool far larger than the body taking a quarter of it out",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 471.24, tool: 128_000.0 }),
            after: body(353.43),
            want: Ok(()),
        },
        Row {
            case: "a tool far larger than the body only touching it",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 471.24, tool: 128_000.0 }),
            after: body(471.2),
            want: nothing_removed(Change { before: 471.24, after: 471.2 }),
        },
        Row {
            case: "a cut that only touched the face it stood on: 0.1 of a tool of 500",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 16000.0, tool: 500.0 }),
            after: body(15999.9),
            want: nothing_removed(Change { before: 16000.0, after: 15999.9 }),
        },
        Row {
            case: "a thread groove measured unchanged",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 11546.04, tool: 120.0 }),
            after: body(11546.04),
            want: nothing_removed(Change { before: 11546.04, after: 11546.04 }),
        },
        Row {
            case: "a hole drilled into the body",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 8000.0, tool: 785.4 }),
            after: body(7214.6),
            want: Ok(()),
        },
        Row {
            case: "a 1 mm hole in a block of a metre: judged by its tool, not by the body",
            intent: Intent::RemovesVolumeInside,
            before: body_and_tool(Mixed { body: 1e9, tool: 0.785 }),
            after: body(1e9 - 0.785),
            want: Ok(()),
        },
        Row {
            case: "an inward shell with no tool hollowed the body",
            intent: Intent::RemovesVolumeInside,
            before: body(1000.0),
            after: body(600.0),
            want: Ok(()),
        },
        Row {
            case: "an intersection that kept something",
            intent: Intent::KeepsVolumeInside,
            before: body_and_tool(Mixed { body: 1000.0, tool: 500.0 }),
            after: body(200.0),
            want: Ok(()),
        },
        Row {
            case: "an intersection of bodies apart",
            intent: Intent::KeepsVolumeInside,
            before: body_and_tool(Mixed { body: 1000.0, tool: 500.0 }),
            after: body(0.0),
            want: Err(RefusalReason::NothingInCommon),
        },
        Row {
            case: "a split into the two pieces asked",
            intent: Intent::SplitsInto { pieces: PieceCount::of(2) },
            before: body(1000.0),
            after: in_pieces(1000.0, 2),
            want: Ok(()),
        },
        Row {
            case: "a split plane beside the body",
            intent: Intent::SplitsInto { pieces: PieceCount::of(2) },
            before: body(1000.0),
            after: in_pieces(1000.0, 1),
            want: Err(RefusalReason::SplitPieceCount { asked: PieceCount::of(2), got: PieceCount::ONE }),
        },
        Row {
            case: "a split into more pieces than asked",
            intent: Intent::SplitsInto { pieces: PieceCount::of(2) },
            before: body(1000.0),
            after: in_pieces(1000.0, 3),
            want: Err(RefusalReason::SplitPieceCount { asked: PieceCount::of(2), got: PieceCount::of(3) }),
        },
        Row {
            case: "a fillet that took material",
            intent: Intent::ChangesFaces,
            before: body(1000.0),
            after: body(990.0),
            want: Ok(()),
        },
        Row {
            case: "a split of faces leaves the volume",
            intent: Intent::ChangesFaces,
            before: body(1000.0),
            after: body(1000.0),
            want: Ok(()),
        },
        Row {
            case: "a move keeps the volume",
            intent: Intent::Places,
            before: body(1000.0),
            after: body(1000.0),
            want: Ok(()),
        },
    ]
}

#[test]
fn every_intent_judges_the_change_of_volume_by_one_rule() {
    let mut failed = Vec::new();
    for row in rows() {
        let got = judge_intent(row.intent, VolumeChange { before: row.before, after: row.after });
        if got != row.want {
            failed.push(format!("{}: {:?} gave {got:?}, want {:?}", row.case, row.intent, row.want));
        }
    }
    assert!(failed.is_empty(), "the intent rule disagrees:\n{}", failed.join("\n"));
}

#[test]
fn the_threshold_of_a_tool_is_a_share_of_it_and_never_under_the_floor() {
    let tool = 500.0;
    let edge = tol::CUT_TOUCH.share * tool;
    let before = body_and_tool(Mixed { body: 10_000.0, tool });
    let just_over = body(10_000.0 - edge * 1.01);
    let just_under = body(10_000.0 - edge * 0.99);
    assert_eq!(
        judge_intent(Intent::RemovesVolumeInside, VolumeChange { before, after: just_over }),
        Ok(()),
        "a cut past a touch was refused"
    );
    assert!(
        judge_intent(Intent::RemovesVolumeInside, VolumeChange { before, after: just_under }).is_err(),
        "a touch passed for a cut"
    );

    let tiny_tool = body_and_tool(Mixed { body: 10.0, tool: 1e-9 });
    let under_floor = body(10.0 - tol::VOLUME_FLOOR.mm3 / 2.0);
    assert!(
        judge_intent(Intent::RemovesVolumeInside, VolumeChange { before: tiny_tool, after: under_floor }).is_err(),
        "a change under the floor passed because the tool was tiny"
    );
}

/// One case of readings to a percent: what is asked, the readings, and whether they already show it met.
struct Rough {
    case: &'static str,
    intent: Intent,
    change: VolumeChange,
    met: bool,
}

/// `reading` with its volume and its tool taken by the factors of `by`.
fn scaled(reading: VolumeReading, by: Factors) -> VolumeReading {
    let tool = match reading.tool {
        ToolVolume::NoTool => ToolVolume::NoTool,
        ToolVolume::Of(tool) => ToolVolume::Of(Volume::mm3(tool.mm3 * by.tool)),
    };
    VolumeReading { volume: Volume::mm3(reading.volume.mm3 * by.body), tool, ..reading }
}

/// The factors a volume of a body and of its tool are taken by.
#[derive(Clone, Copy)]
struct Factors {
    body: f64,
    tool: f64,
}

/// Every exact volume readings to a percent may stand for at their extremes: each of the body before, its tool and the
/// body after read the share [`tol::ROUGH_VOLUME`] above or below what it truly is.
fn exact_readings(rough: VolumeChange) -> Vec<VolumeChange> {
    let share = tol::ROUGH_VOLUME.share;
    let ends = [1.0 / (1.0 - share), 1.0 / (1.0 + share)];
    let mut all = Vec::new();
    for body in ends {
        for tool in ends {
            for after in ends {
                all.push(VolumeChange {
                    before: scaled(rough.before, Factors { body, tool }),
                    after: scaled(rough.after, Factors { body: after, tool }),
                });
            }
        }
    }
    all
}

/// A CUT IS TOLD TO A PERCENT WHERE A PERCENT LEAVES NO DOUBT: a cut that took a tenth of its body is met by readings
/// to a percent; one that took less than the error of a percent of both bodies asks the exact ones, as a touch does; a
/// boss is told alike; an intersection keeping a block is met, one keeping nothing asks; a cut of a sheet, which weighs
/// nothing, asks the exact rule; a split into the pieces asked is met, into others not; a blend and a move are met with
/// nothing read. Every row met to a percent is met by the exact rule on every reading the exact volumes may give - each
/// volume read up to the share [`tol::ROUGH_VOLUME`] off either way.
#[test]
fn a_cut_is_told_to_a_percent_where_a_percent_leaves_no_doubt() {
    let cut = |change: Change, tool: f64| VolumeChange {
        before: body_and_tool(Mixed { body: change.before, tool }),
        after: body(change.after),
    };
    let rows = [
        Rough {
            case: "a cut taking a tenth",
            intent: Intent::RemovesVolumeInside,
            change: cut(Change { before: 10_000.0, after: 9_000.0 }, 1_000.0),
            met: true,
        },
        Rough {
            case: "a cut taking under the error of a percent of both bodies",
            intent: Intent::RemovesVolumeInside,
            change: cut(Change { before: 10_000.0, after: 9_900.0 }, 100.0),
            met: false,
        },
        Rough {
            case: "a touch",
            intent: Intent::RemovesVolumeInside,
            change: cut(Change { before: 10_000.0, after: 10_000.0 }, 100.0),
            met: false,
        },
        Rough {
            case: "a boss adding a tenth",
            intent: Intent::AddsVolume,
            change: cut(Change { before: 10_000.0, after: 11_000.0 }, 1_000.0),
            met: true,
        },
        Rough {
            case: "a boss adding under the error",
            intent: Intent::AddsVolume,
            change: cut(Change { before: 10_000.0, after: 10_100.0 }, 100.0),
            met: false,
        },
        Rough {
            case: "an intersection keeping a block",
            intent: Intent::KeepsVolumeInside,
            change: VolumeChange { before: body(10_000.0), after: body(1_000.0) },
            met: true,
        },
        Rough {
            case: "an intersection keeping nothing",
            intent: Intent::KeepsVolumeInside,
            change: VolumeChange { before: body(10_000.0), after: body(0.0) },
            met: false,
        },
        Rough {
            case: "a cut of a sheet",
            intent: Intent::RemovesVolumeInside,
            change: cut(Change { before: 0.0, after: 0.0 }, 1_000.0),
            met: false,
        },
        Rough {
            case: "a split into the two pieces asked",
            intent: Intent::SplitsInto { pieces: PieceCount::of(2) },
            change: VolumeChange { before: body(10_000.0), after: in_pieces(10_000.0, 2) },
            met: true,
        },
        Rough {
            case: "a split into three pieces where two were asked",
            intent: Intent::SplitsInto { pieces: PieceCount::of(2) },
            change: VolumeChange { before: body(10_000.0), after: in_pieces(10_000.0, 3) },
            met: false,
        },
        Rough {
            case: "a move",
            intent: Intent::Places,
            change: VolumeChange { before: VolumeReading::NOTHING, after: VolumeReading::NOTHING },
            met: true,
        },
        Rough {
            case: "a blend",
            intent: Intent::ChangesFaces,
            change: VolumeChange { before: VolumeReading::NOTHING, after: VolumeReading::NOTHING },
            met: true,
        },
    ];
    let mut failed = Vec::new();
    for row in rows {
        let got = met_to_a_percent(row.intent, row.change);
        if got != row.met {
            failed.push(format!("{}: {got}, want {}", row.case, row.met));
        }
        if got {
            for exact in exact_readings(row.change) {
                if judge_intent(row.intent, exact).is_err() {
                    failed.push(format!("{}: met to a percent and refused by the exact rule on {exact:?}", row.case));
                }
            }
        }
    }
    assert!(failed.is_empty(), "the rule to a percent disagrees:\n{}", failed.join("\n"));
}
