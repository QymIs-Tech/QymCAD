//! THE SETUP SHEET AS DATA: over seeded plans of contours on one or two tools, some left out, every operation worked
//! stands on the sheet once in the order it is cut and those left out do not; every tool cut with stands once in the
//! order of its first use with every operation that cuts with it; the time of each operation is the clock of its path,
//! and the times of the operations and of the tools sum to the totals; the reach of a tool is that of its deepest
//! operation; the changes of the cutter are counted, each as long as the machine says. A sheet without the path of an
//! operation worked, or of a setup of none worked, or of a setup gone is refused; a tool is said short exactly when its
//! deepest cut reaches past its stick-out.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Cut, SetUp, path_by, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamTool, OperationId, PathOf, RecordOp, RowUse, RowsUseAsk, SetupId, SetupSheet, SetupSide,
    SheetAsk, SheetPath, StandsOut, apply,
};
use qymcad_math::{Length, tol};
use qymcad_toolpath::{AxisFeeds, ChangeSeconds, Feed};

/// How far two sums of one set of times, added in another order, may stand apart, as a share of the larger: a sum of a
/// few hundred stretches rounds at 1e-13 of itself.
const SUM_SHARE: f64 = 1e-9;

/// Two times, seconds.
#[derive(Clone, Copy)]
struct Times {
    one: f64,
    other: f64,
}

/// Whether `times` are one sum added in two orders.
fn same_time(times: Times) -> bool {
    let Times { one, other } = times;
    (one - other).abs() <= SUM_SHARE * one.abs().max(other.abs()).max(1.0)
}

/// The rapids the times are counted by: 5 m/min, a hobby router's.
fn rates() -> AxisFeeds {
    let rate = Feed::new(5000.0).expect("a feed");
    AxisFeeds { xy: rate, z: rate }
}

/// A plan drawn by the seed: for each contour, whether it cuts with the second tool and whether it is left out.
#[derive(Clone, Debug)]
struct PlanDrawn {
    /// For each contour: cut with a mill of 3 mm in place of the fresh one.
    second_tool: Vec<bool>,
    /// For each contour: left out.
    left_out: Vec<bool>,
}

/// The plans a seed draws: one to six contours.
fn plans_drawn() -> impl Strategy<Value = PlanDrawn> {
    (1usize..=6).prop_flat_map(|cuts| {
        (prop::collection::vec(any::<bool>(), cuts), prop::collection::vec(prop::bool::weighted(0.25), cuts))
            .prop_map(|drawn| PlanDrawn { second_tool: drawn.0, left_out: drawn.1 })
    })
}

/// A plan put into a section, and the ids of its operations in the order added.
struct Planned {
    /// The section.
    held: SetUp,
    /// The operations, in the order of the plan.
    ids: Vec<OperationId>,
}

/// The plan `drawn` on the first setup of a section of one part, every contour cut with `tool` or a mill of 3 mm.
fn plan_of(drawn: &PlanDrawn, tool: &CamTool) -> Planned {
    let mut held = set_up(1);
    let mut ids = Vec::new();
    for second in &drawn.second_tool {
        let mut draft = held.contour(0);
        draft.tool = if *second { tool.with_diameter(Length::mm(3.0)) } else { tool.clone() };
        ids.push(held.add_row(RecordOp::AddOperation(Box::new(draft))));
    }
    let out: Vec<OperationId> = ids.iter().zip(&drawn.left_out).filter(|pair| *pair.1).map(|pair| *pair.0).collect();
    if !out.is_empty() {
        let ask = RowsUseAsk { rows: out, used: RowUse::Suppressed };
        held.section = apply(&held.section, &CamOp::Record(RecordOp::UseRows(ask))).expect("left out").section;
    }
    Planned { held, ids }
}

/// The path of an operation, as the window gives it to the sheet.
struct Given {
    /// The operation.
    operation: OperationId,
    /// Its path.
    path: PathOf,
}

/// The path of every operation worked of the first setup of `held`, cut from the top.
fn paths_of(held: &SetUp) -> Vec<Given> {
    held.section
        .worked_in(held.setups[0])
        .map(|entry| {
            let tool = held.section.tool(entry.op.tool).expect("its tool");
            let path = path_by(held, Cut { side: SetupSide::Top, kind: &entry.op.kind, tool }).expect("a path");
            Given { operation: entry.id, path }
        })
        .collect()
}

/// The sheet of `setup` of `held` with the paths `given`, on a machine that does not say how long a change takes.
fn sheet_of(held: &SetUp, setup: SetupId, given: &[Given]) -> Result<SetupSheet, CamRefusal> {
    sheet_changing(held, given, Changing { setup, each: None })
}

/// A setup and how long a change of the cutter takes on its machine.
#[derive(Clone, Copy)]
struct Changing {
    /// The setup.
    setup: SetupId,
    /// How long one change takes; `None`: the machine does not say.
    each: Option<ChangeSeconds>,
}

/// The sheet of `on.setup` of `held` with the paths `given`, on a machine that changes a cutter in `on.each`.
fn sheet_changing(held: &SetUp, given: &[Given], on: Changing) -> Result<SetupSheet, CamRefusal> {
    let paths: Vec<SheetPath<'_>> =
        given.iter().map(|one| SheetPath { operation: one.operation, path: &one.path }).collect();
    held.section.sheet(SheetAsk { setup: on.setup, paths: &paths, rates: rates(), change: on.each })
}

/// The top of the stock of the first setup of `held`, from its zero.
fn stock_top(held: &SetUp) -> f64 {
    let setup = held.section.setup(held.setups[0]).expect("the setup");
    held.section.measured(setup).expect("measured").stock_top()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 32, ..ProptestConfig::default() })]

    /// EVERY OPERATION WORKED STANDS ON THE SHEET ONCE IN THE ORDER IT IS CUT, EVERY TOOL ONCE IN THE ORDER OF ITS
    /// FIRST USE, AND THE TIMES SUM: over seeded plans of one to six contours on one or two tools, some left out.
    #[test]
    fn the_sheet_holds_every_operation_worked_once_in_order_every_tool_once_and_times_that_sum(drawn in plans_drawn()) {
        let Planned { held, ids } = plan_of(&drawn, &CamTool::fresh_end_mill());
        let given = paths_of(&held);
        let worked: Vec<OperationId> =
            ids.iter().zip(&drawn.left_out).filter(|pair| !*pair.1).map(|pair| *pair.0).collect();
        let sheet = match sheet_of(&held, held.setups[0], &given) {
            Ok(sheet) => sheet,
            Err(refusal) => {
                prop_assert!(worked.is_empty(), "a sheet of operations worked refused: {:?}", refusal);
                prop_assert_eq!(refusal, CamRefusal::SheetNothingWorked);
                return Ok(());
            }
        };
        prop_assert_eq!(sheet.setup, held.setups[0]);
        prop_assert_eq!(sheet.place, 0, "the first setup");
        let listed: Vec<OperationId> = sheet.operations.iter().map(|op| op.id).collect();
        prop_assert_eq!(&listed, &worked, "the operations of the sheet, in the order they are cut");
        for op in &sheet.operations {
            let place = ids.iter().position(|id| *id == op.id).expect("of the plan");
            prop_assert_eq!(op.place, place, "the place of an operation in the plan, left-out ones counted");
            let tool = held.section.tool(held.section.operation(op.id).expect("held").tool).expect("its tool");
            prop_assert_eq!(op.tool.number.get(), tool.number, "the number of the tool of an operation");
            prop_assert!(op.heights.bottom.mm <= op.heights.top.mm, "the heights of the cutting");
            prop_assert!(op.lengths.feed.mm > 0.0, "a contour cuts");
            let path = &given.iter().find(|one| one.operation == op.id).expect("its path").path;
            let clock = path.clocked(rates()).total();
            let time = op.times.total();
            prop_assert!(
                same_time(Times { one: time, other: clock }),
                "the time of an operation: {} against its clock {}", time, clock
            );
        }
        // every tool once, in the order of its first use, holding every operation that cuts with it
        let mut first_use: Vec<u32> = Vec::new();
        for op in &sheet.operations {
            if !first_use.contains(&op.tool.number.get()) {
                first_use.push(op.tool.number.get());
            }
        }
        let numbers: Vec<u32> = sheet.tools.iter().map(|tool| tool.number).collect();
        prop_assert_eq!(numbers, first_use, "the tools in the order of their first use");
        let top = stock_top(&held);
        for tool in &sheet.tools {
            let its: Vec<OperationId> =
                sheet.operations.iter().filter(|op| op.tool.number.get() == tool.number).map(|op| op.id).collect();
            prop_assert_eq!(&tool.operations, &its, "the operations of T{}", tool.number);
            let bottoms = sheet.operations.iter().filter(|op| its.contains(&op.id)).map(|op| op.heights.bottom.mm);
            let deepest = bottoms.fold(f64::INFINITY, f64::min);
            let reach = (top - deepest).max(0.0);
            prop_assert!((tool.reach.mm - reach).abs() <= tol::SAME_POINT.mm, "the reach of T{}", tool.number);
            prop_assert_eq!(tool.stands_out, StandsOut::Untold, "a fresh tool tells no stick-out");
            let its_time: f64 =
                sheet.operations.iter().filter(|op| its.contains(&op.id)).map(|op| op.times.total()).sum();
            prop_assert!(same_time(Times { one: tool.times.total(), other: its_time }), "the time of T{}", tool.number);
        }
        let sum: f64 = sheet.operations.iter().map(|op| op.times.total()).sum();
        prop_assert!(same_time(Times { one: sheet.totals.total(), other: sum }), "the totals");
        let feed: f64 = sheet.operations.iter().map(|op| op.times.feed).sum();
        prop_assert!(same_time(Times { one: sheet.totals.feed, other: feed }), "the time at a feed");
        let by_tools: f64 = sheet.tools.iter().map(|tool| tool.times.total()).sum();
        prop_assert!(same_time(Times { one: by_tools, other: sum }), "the times of the tools");
    }

    /// EVERY CHANGE OF THE CUTTER IS COUNTED AS LONG AS THE MACHINE SAYS ONE TAKES, AND NONE WHERE IT DOES NOT SAY:
    /// over seeded plans, a change stands between two neighbours cut with two tools; the time of the setup is that of
    /// its paths and its changes, that of the paths alone with the time of a change not told.
    #[test]
    fn a_sheet_counts_every_change_of_the_cutter_at_the_time_of_the_machine_and_none_where_it_is_not_told(
        drawn in plans_drawn(),
        seconds in 0.5_f64..600.0,
    ) {
        let Planned { held, .. } = plan_of(&drawn, &CamTool::fresh_end_mill());
        let given = paths_of(&held);
        let each = ChangeSeconds::new(seconds);
        prop_assert!(each.is_some(), "seconds above zero are a time");
        let setup = held.setups[0];
        let Ok(told) = sheet_changing(&held, &given, Changing { setup, each }) else {
            prop_assert!(given.is_empty(), "a sheet of operations worked refused");
            return Ok(());
        };
        let numbers: Vec<u32> = told.operations.iter().map(|op| op.tool.number.get()).collect();
        let changes = numbers.windows(2).filter(|pair| pair.first() != pair.last()).count();
        prop_assert_eq!(usize::try_from(told.changes.count), Ok(changes), "the changes between neighbours");
        let whole = told.totals.total() + f64::from(told.changes.count) * seconds;
        prop_assert!(same_time(Times { one: told.cycle(), other: whole }), "{} against {}", told.cycle(), whole);
        let untold = match sheet_of(&held, setup, &given) {
            Ok(sheet) => sheet,
            Err(refusal) => return Err(TestCaseError::fail(format!("{refusal:?}"))),
        };
        prop_assert_eq!(untold.changes.count, told.changes.count, "the changes are counted all the same");
        prop_assert_eq!(untold.changes.seconds(), None, "a time not told is said as none");
        prop_assert!(same_time(Times { one: untold.cycle(), other: untold.totals.total() }), "the paths alone");
    }
}

/// A SHEET WITHOUT THE PATH OF AN OPERATION WORKED IS REFUSED NAMING IT; A SETUP OF NONE WORKED AND A SETUP GONE ARE
/// REFUSED: no sheet holds fewer operations than the plan works.
#[test]
fn a_sheet_without_the_path_of_an_operation_worked_or_of_a_setup_of_none_worked_is_refused() {
    let drawn = PlanDrawn { second_tool: vec![false, true], left_out: vec![false, false] };
    let Planned { held, ids } = plan_of(&drawn, &CamTool::fresh_end_mill());
    let given = paths_of(&held);
    let first = &given[..1];
    assert_eq!(sheet_of(&held, held.setups[0], first), Err(CamRefusal::SheetPathMissing { operation: ids[1] }));
    assert_eq!(sheet_of(&held, held.setups[0], &[]), Err(CamRefusal::SheetPathMissing { operation: ids[0] }));
    let gone = SetupId::of_raw(9_999);
    assert_eq!(sheet_of(&held, gone, &given), Err(CamRefusal::NoSuchSetup { setup: gone }));
    let all_out = PlanDrawn { second_tool: vec![false], left_out: vec![true] };
    let Planned { held, .. } = plan_of(&all_out, &CamTool::fresh_end_mill());
    assert_eq!(sheet_of(&held, held.setups[0], &[]), Err(CamRefusal::SheetNothingWorked));
}

/// A stick-out told and what the sheet says of it.
struct StickOut {
    /// The stick-out told, from the reach of the cut, mm; `None`: none told.
    past_reach: Option<f64>,
    /// Whether the sheet says it short.
    short: bool,
}

/// Stick-outs below, at and above the reach of the cut, and none told.
const STICK_OUTS: &[StickOut] = &[
    StickOut { past_reach: Some(-1.0), short: true },
    StickOut { past_reach: Some(-0.001), short: true },
    StickOut { past_reach: Some(0.0), short: false },
    StickOut { past_reach: Some(1.0), short: false },
    StickOut { past_reach: None, short: false },
];

/// A TOOL WHOSE STICK-OUT IS TOLD IS SAID SHORT EXACTLY WHEN ITS DEEPEST CUT REACHES PAST IT: a table over stick-outs
/// below, at and above the reach, and none told.
#[test]
fn a_tool_is_said_short_exactly_when_its_deepest_cut_reaches_past_its_stick_out() {
    let drawn = PlanDrawn { second_tool: vec![false], left_out: vec![false] };
    let Planned { held, .. } = plan_of(&drawn, &CamTool::fresh_end_mill());
    // the path does not hang on the stick-out: the one path stands for every tool of the table
    let given = paths_of(&held);
    let untold = sheet_of(&held, held.setups[0], &given).expect("a sheet");
    let reach = untold.tools[0].reach;
    assert!(reach.mm > 1.0, "a contour reaches into the stock: {reach:?}");
    for row in STICK_OUTS {
        let mut tool = CamTool::fresh_end_mill();
        tool.record.body.stickout = row.past_reach.map(|past| Length::mm(reach.mm + past));
        let Planned { held, .. } = plan_of(&drawn, &tool);
        let sheet = sheet_of(&held, held.setups[0], &given).expect("a sheet");
        let said = sheet.tools[0].stands_out;
        let wanted = match tool.record.body.stickout {
            None => StandsOut::Untold,
            Some(told) if row.short => StandsOut::Short { told },
            Some(told) => StandsOut::Enough { told },
        };
        assert_eq!(said, wanted, "a stick-out {:?} past the reach", row.past_reach);
        assert_eq!(sheet.tools[0].reach, reach, "the reach does not hang on the stick-out");
    }
}
