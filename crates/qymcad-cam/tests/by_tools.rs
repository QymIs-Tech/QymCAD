//! THE ORDER BY TOOLS: over seeded plans of one setup, among other setups' rows, with manual steps among them -
//! operations on parts of their own, which no rule binds, grouped by their cutters in the order each cutter first came,
//! each group in the order given; operations on one place, a roughing put before a finishing, each in the order given -
//! the order written is exactly that, a permutation of the rows of the setup with every manual step and every row of
//! another setup where it stood and every record as it was, the changes of the cutter said before and after as they
//! are, refused when it changes nothing, and a second run is refused (twice is once). A table of the rules of the
//! holes and the edges by hand: a tap after its drill, a boring after it, a chamfer after its wall, a pocket and a
//! drilling of its floor as the person gave them.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{brought, chain, of_every_kind, set_up, span};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamSection, CamTool, CamToolId, ContourRecord, CopiesAsk, CopiesOrder, Made, ManualStep,
    OpCopies, OperationDraft, OperationId, OperationKind, PartCopyId, RecordOp, RowDraft, Setup, SetupAsk, SetupId,
    StepWords, ToolOrderMade, apply, check, read_section,
};
use qymcad_doc::{PatternNumbers, RowNumbers};
use qymcad_math::{Length, Point3, Vec2, Vec3};
use qymcad_toolpath::Coolant;

/// Whether a contour drawn leaves stock on its wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stock {
    /// Half a millimetre left: a roughing.
    Left,
    /// None left: a finishing.
    ToSize,
}

/// A row of a plan drawn.
#[derive(Clone, Copy, Debug)]
enum RowDraw {
    /// A contour cut with the end mill `cutter` of four, roughing or finishing.
    Cut {
        /// Which of the four end mills.
        cutter: u8,
        /// What it leaves.
        stock: Stock,
    },
    /// A manual step.
    Manual,
}

/// A contour of any of four cutters, roughing or finishing, six times as often as a manual step.
fn row_draw() -> impl Strategy<Value = RowDraw> {
    let stock = prop_oneof![Just(Stock::Left), Just(Stock::ToSize)];
    prop_oneof![
        6 => (0u8..4, stock).prop_map(|(cutter, stock)| RowDraw::Cut { cutter, stock }),
        1 => Just(RowDraw::Manual),
    ]
}

/// Where the operations of a plan drawn stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Places {
    /// Each on a part of its own: no rule binds two of them.
    Apart,
    /// All on one chain of one part: every two cut one place.
    OnePlace,
}

/// A plan drawn put into a section: the setup ordered, its rows, and a setup of another part whose row stands first.
struct Plan {
    /// The section.
    section: CamSection,
    /// The setup ordered.
    setup: SetupId,
    /// Its rows, in the order given.
    rows: Vec<OperationId>,
}

/// A contour of the square chain of `part` in `setup`, cut with an end mill of `mill` mm, leaving `stock`.
fn contour_on(part: PartCopyId, setup: SetupId, mill: f64, stock: Stock) -> OperationDraft {
    let tool = CamTool::fresh_end_mill().with_diameter(Length::mm(mill));
    let left = match stock {
        Stock::Left => Length::mm(0.5),
        Stock::ToSize => Length::mm(0.0),
    };
    let record = ContourRecord { stock_to_leave: left, ..ContourRecord::of(vec![chain(part, 4)], &tool) };
    OperationDraft {
        zero: qymcad_cam::OpZero::AsSetup,
        copies: OpCopies::One,
        setup,
        name: None,
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        tool,
        kind: OperationKind::Contour(record),
    }
}

/// A section and a setup made in it.
struct WithSetup {
    /// The section after the setup was made.
    section: CamSection,
    /// The setup.
    setup: SetupId,
}

/// The setup of `parts` made in `section`.
fn setup_of(section: &CamSection, parts: Vec<PartCopyId>) -> WithSetup {
    let asked = CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(parts)))));
    let applied = apply(section, &asked).expect("a setup");
    let Made::Setup(setup) = applied.made else { panic!("a setup made") };
    WithSetup { section: applied.section, setup }
}

/// The plan of `draws` with its operations placed by `places`, after a row of another setup.
fn plan_of(draws: &[RowDraw], places: Places) -> Plan {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let held = brought(&vec![unit; draws.len() + 1]);
    let lone = held.parts[draws.len()];
    let other = setup_of(&held.section, vec![lone]);
    let WithSetup { section, setup } = setup_of(&other.section, held.parts[..draws.len()].to_vec());
    let first = contour_on(lone, other.setup, 6.0, Stock::ToSize);
    let section = apply(&section, &CamOp::Record(RecordOp::AddOperation(Box::new(first)))).expect("a row").section;
    let rows: Vec<RowDraft> = draws
        .iter()
        .enumerate()
        .map(|(at, draw)| match *draw {
            RowDraw::Cut { cutter, stock } => {
                let part = match places {
                    Places::Apart => held.parts[at],
                    Places::OnePlace => held.parts[0],
                };
                RowDraft::from(contour_on(part, setup, 3.0 + f64::from(cutter), stock))
            }
            RowDraw::Manual => {
                RowDraft::Manual(ManualStep { setup, words: StepWords::new("turn the clamp").expect("words") })
            }
        })
        .collect();
    let applied = apply(&section, &CamOp::Record(RecordOp::AddRows(rows))).expect("the plan");
    let Made::Operations(rows) = applied.made else { panic!("rows made") };
    Plan { section: applied.section, setup, rows }
}

/// The cutter of the row `id`; `None` for a manual step.
fn tool_of(section: &CamSection, id: OperationId) -> Option<CamToolId> {
    section.operation(id).map(|op| op.tool)
}

/// The changes of the cutter along `rows`, manual steps passed over: counted here, not by the crate.
fn changes_of(section: &CamSection, rows: &[OperationId]) -> u32 {
    let tools: Vec<CamToolId> = rows.iter().filter_map(|id| tool_of(section, *id)).collect();
    u32::try_from(tools.windows(2).filter(|pair| pair[0] != pair[1]).count()).expect("a count")
}

/// The rows of `setup` in the order of the plan.
fn rows_in(section: &CamSection, setup: SetupId) -> Vec<OperationId> {
    section.rows().filter(|entry| entry.row.setup() == setup).map(|entry| entry.id).collect()
}

/// `rows` with every stretch between two manual steps put in the order `within` gives it, the manual steps kept.
fn per_stretch(
    section: &CamSection,
    rows: &[OperationId],
    within: &dyn Fn(&[OperationId]) -> Vec<OperationId>,
) -> Vec<OperationId> {
    let mut out = Vec::new();
    let mut stretch = Vec::new();
    for id in rows {
        if section.operation(*id).is_some() {
            stretch.push(*id);
        } else {
            out.extend(within(&stretch));
            stretch.clear();
            out.push(*id);
        }
    }
    out.extend(within(&stretch));
    out
}

/// `stretch` grouped by its cutters in the order each first came, each group in the order given.
fn grouped(section: &CamSection, stretch: &[OperationId]) -> Vec<OperationId> {
    let mut tools: Vec<CamToolId> = Vec::new();
    for tool in stretch.iter().filter_map(|id| tool_of(section, *id)) {
        if !tools.contains(&tool) {
            tools.push(tool);
        }
    }
    let of = |tool: CamToolId| stretch.iter().copied().filter(move |id| tool_of(section, *id) == Some(tool));
    tools.into_iter().flat_map(of).collect()
}

/// Whether the operation `id` leaves stock on its wall.
fn roughs(section: &CamSection, id: OperationId) -> bool {
    let kind = section.operation(id).map(|op| &op.kind);
    matches!(kind, Some(OperationKind::Contour(record)) if record.stock_to_leave.mm > 0.0)
}

/// `stretch` with its roughings first, then its finishings, each in the order given.
fn roughing_first(section: &CamSection, stretch: &[OperationId]) -> Vec<OperationId> {
    let rough = stretch.iter().copied().filter(|id| roughs(section, *id));
    rough.chain(stretch.iter().copied().filter(|id| !roughs(section, *id))).collect()
}

/// Whether "Order by tools" on the setup of `plan` writes `wanted`: said before and after as counted here, refused
/// exactly when `wanted` is the order given, every other row and every record kept, refused when run again. The changes
/// after are not held to be fewer: where the order given breaks a rule, the order the rules force may change more.
fn orders_as(plan: &Plan, wanted: &[OperationId]) -> Result<(), TestCaseError> {
    let Plan { section, setup, .. } = plan;
    let setup = *setup;
    let given = rows_in(section, setup);
    let asked = CamOp::Record(RecordOp::OrderByTools(setup));
    let said = ToolOrderMade { before: changes_of(section, &given), after: changes_of(section, wanted) };
    prop_assert_eq!(section.tool_order(setup), Some(said));
    prop_assert_eq!(section.tool_changes(setup), said.before);
    let unchanged = CamRefusal::OrderUnchanged { setup };
    let applied = match apply(section, &asked) {
        Err(refusal) => {
            prop_assert_eq!(refusal, unchanged);
            prop_assert_eq!(&given, wanted, "refused, yet the order wanted is another");
            return Ok(());
        }
        Ok(applied) => applied,
    };
    let after = &applied.section;
    prop_assert_eq!(&rows_in(after, setup), wanted);
    prop_assert_eq!(&applied.made, &Made::Operations(wanted.to_vec()));
    let others = |of: &CamSection| {
        of.rows().map(|entry| (entry.row.setup() != setup).then_some(entry.id)).collect::<Vec<Option<OperationId>>>()
    };
    prop_assert_eq!(others(after), others(section), "a row of another setup moved");
    for id in &given {
        prop_assert_eq!(after.row(*id), section.row(*id), "the record of {:?} changed", id);
    }
    prop_assert_eq!(after.tool_changes(setup), said.after);
    let read = read_section(&applied.change.main);
    prop_assert_eq!(read.as_ref(), Ok(after), "the change is not the section after");
    // twice is once
    prop_assert_eq!(check(after, &asked), Some(unchanged));
    prop_assert_eq!(after.tool_order(setup), Some(ToolOrderMade { before: said.after, after: said.after }));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn operations_no_rule_binds_are_grouped_by_cutter_in_the_order_each_came_and_ordering_twice_is_once(
        draws in prop::collection::vec(row_draw(), 1..14),
    ) {
        let plan = plan_of(&draws, Places::Apart);
        let wanted = per_stretch(&plan.section, &plan.rows, &|stretch| grouped(&plan.section, stretch));
        orders_as(&plan, &wanted)?;
    }

    #[test]
    fn operations_on_one_place_put_every_roughing_before_every_finishing_each_in_the_order_given(
        draws in prop::collection::vec(row_draw(), 1..14),
    ) {
        let plan = plan_of(&draws, Places::OnePlace);
        let wanted = per_stretch(&plan.section, &plan.rows, &|stretch| roughing_first(&plan.section, stretch));
        orders_as(&plan, &wanted)?;
    }
}

/// An operation of [`of_every_kind`], by its kind.
#[derive(Clone, Copy, Debug)]
enum Pick {
    /// The contour.
    Contour,
    /// The pocket.
    Pocket,
    /// The boring.
    Bore,
    /// The thread milling.
    Thread,
    /// The chamfer.
    Chamfer,
    /// The drilling.
    Drill,
}

impl Pick {
    /// Whether `kind` is the one picked.
    fn is(self, kind: &OperationKind) -> bool {
        match self {
            Pick::Contour => matches!(kind, OperationKind::Contour(_)),
            Pick::Pocket => matches!(kind, OperationKind::Pocket(_)),
            Pick::Bore => matches!(kind, OperationKind::Bore(_)),
            Pick::Thread => matches!(kind, OperationKind::Thread(_)),
            Pick::Chamfer => matches!(kind, OperationKind::Chamfer(_)),
            Pick::Drill => matches!(kind, OperationKind::Drill(_)),
        }
    }
}

/// Operations of one place given in an order, and the order the rules want, as places into the given.
struct Ruled {
    /// What the rule is.
    what: &'static str,
    /// The operations in the order given.
    given: Vec<Pick>,
    /// The order wanted.
    wanted: Vec<usize>,
}

#[test]
fn a_tap_and_a_boring_go_after_their_drill_a_chamfer_after_its_wall_and_a_pocket_and_its_holes_stay_as_given() {
    let cases = [
        Ruled { what: "a thread milling before its drill", given: vec![Pick::Thread, Pick::Drill], wanted: vec![1, 0] },
        Ruled { what: "a boring before its drill", given: vec![Pick::Bore, Pick::Drill], wanted: vec![1, 0] },
        Ruled { what: "a chamfer before its wall", given: vec![Pick::Chamfer, Pick::Contour], wanted: vec![1, 0] },
        Ruled { what: "a drilling before its pocket", given: vec![Pick::Drill, Pick::Pocket], wanted: vec![0, 1] },
        Ruled { what: "a pocket before its drilling", given: vec![Pick::Pocket, Pick::Drill], wanted: vec![0, 1] },
        Ruled {
            what: "one mill on both sides of a drilling, held by the drilling",
            given: vec![Pick::Contour, Pick::Drill, Pick::Pocket],
            wanted: vec![0, 1, 2],
        },
    ];
    for case in cases {
        let held = set_up(1);
        let every = of_every_kind(held.parts[0], held.setups[0]);
        let rows: Vec<RowDraft> = case
            .given
            .iter()
            .map(|pick| RowDraft::from(every.iter().find(|draft| pick.is(&draft.kind)).cloned().expect("a kind")))
            .collect();
        let applied = apply(&held.section, &CamOp::Record(RecordOp::AddRows(rows))).expect("the plan");
        let Made::Operations(ids) = applied.made else { panic!("rows made") };
        let wanted: Vec<OperationId> = case.wanted.iter().map(|at| ids[*at]).collect();
        let plan = Plan { section: applied.section, setup: held.setups[0], rows: ids };
        if let Err(fault) = orders_as(&plan, &wanted) {
            panic!("{}: {fault}", case.what);
        }
    }
}

/// WHOLE PARTS CHANGE THE CUTTER AT EVERY COPY: two operations of ten copies kept apart by another are each cut at
/// every copy at once; brought side by side they would change the cutter twenty times, so the order stays as given.
#[test]
fn operations_of_whole_parts_are_not_brought_together_where_that_changes_the_cutter_at_every_copy() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let held = brought(&[unit; 4]);
    let WithSetup { section, setup } = setup_of(&held.section, held.parts.clone());
    let first = RowNumbers { count: 10, step: Vec2 { x: 0.0, y: 50.0 } };
    let ten = OpCopies::Laid(PatternNumbers::Linear { first, second: None });
    let row = |at: usize, mill: f64| contour_on(held.parts[at], setup, mill, Stock::ToSize);
    let rows = [row(0, 5.0), row(1, 3.0), row(2, 5.0), row(3, 4.0)].map(RowDraft::from).to_vec();
    let made = apply(&section, &CamOp::Record(RecordOp::AddRows(rows))).expect("the plan");
    let Made::Operations(rows) = made.made else { panic!("rows made") };
    let ask = CopiesAsk { rows: vec![rows[1], rows[3]], copies: ten, order: CopiesOrder::WholePart };
    let section = apply(&made.section, &CamOp::Record(RecordOp::ChangeCopies(ask))).expect("copies").section;
    assert_eq!(section.tool_changes(setup), 3);
    assert_eq!(section.tool_order(setup), Some(ToolOrderMade { before: 3, after: 3 }));
    let asked = CamOp::Record(RecordOp::OrderByTools(setup));
    assert_eq!(check(&section, &asked), Some(CamRefusal::OrderUnchanged { setup }));
}
