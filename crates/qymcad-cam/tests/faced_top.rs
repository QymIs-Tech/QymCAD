//! A CUT AFTER A FACING STARTS AT THE FLOOR THE FACING LEFT: a contour, a pocket and a deeper facing planned after a
//! facing of their setup cut nothing over its floor, the same cut with no facing before it starts at the top of the
//! stock as it came; whatever the facings and their order, the top an operation finds is the lowest floor of the
//! facings above it in the plan, the top of the stock under none; and the setups as every operation finds them, read
//! in one walk of the plan, are the ones read before each.
//!
//! Reported behaviour: after a facing every cut of the setup began its first level at the top of the raw stock, its
//! first pass in the air the facing had taken off.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{brought, chain, places, span};
use proptest::prelude::*;
use qymcad_cam::{
    Before, CamOp, CamSection, CamTool, ContourRecord, CopyCut, CurvesTaken, FaceRecord, FaceTo, HeightAt, HeightFrom,
    Margins, MarginsAsked, OpCopies, OpHeights, OperationDraft, OperationId, OperationInput, OperationKind,
    OperationParts, PartCopyId, PocketRecord, RecordOp, RowUse, RowsUseAsk, Setup, SetupAsk, SetupId, Stock, TouchOff,
    ZeroHeight, ZeroIn, apply, laid_path,
};
use qymcad_math::work::{Counted, WorkKind, counted};
use qymcad_math::{Length, Point3, Vec3, tol};
use qymcad_toolpath::{Coolant, RunKind, SpindleTurn};

/// The stock over the part, mm: the top of the part at 10, the top of the stock at 16.
const TOP_MARGIN: f64 = 6.0;
/// The top of the part, in the world.
const PART_TOP: f64 = 10.0;

/// A section of one part 20 x 20 x 10 on a setup whose stock stands `TOP_MARGIN` over it.
struct Bench {
    section: CamSection,
    part: PartCopyId,
    setup: SetupId,
}

/// The part brought in and set up under its margin, its tools touched off as set.
fn bench() -> Bench {
    bench_of(ZeroHeight::AsSet)
}

/// The part brought in and set up under its margin, its tools touched off as `zero_height` asks after a facing.
fn bench_of(zero_height: ZeroHeight) -> Bench {
    let held = brought(&[span(Point3::ORIGIN, Vec3 { x: 20.0, y: 20.0, z: PART_TOP })]);
    let part = held.parts[0];
    let asked = MarginsAsked { side: Length::mm(2.0), top: Length::mm(TOP_MARGIN), bottom: Length::mm(0.0) };
    let stock = Stock::AroundParts(Margins::new(asked).expect("margins"));
    let ask = SetupAsk::plain(Setup { stock, zero_height, ..Setup::of(vec![part]) });
    let applied = apply(&held.section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup");
    let qymcad_cam::Made::Setup(setup) = applied.made else { panic!("a setup made") };
    Bench { section: applied.section, part, setup }
}

impl Bench {
    /// `kind` added at the end of the plan, cut with a fresh end mill.
    fn add(&mut self, kind: OperationKind) -> OperationId {
        let draft = OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: OpCopies::One,
            setup: self.setup,
            name: None,
            coolant: Coolant::Off,
            turn: SpindleTurn::Clockwise,
            tool: CamTool::fresh_end_mill(),
            kind,
        };
        let applied = apply(&self.section, &CamOp::Record(RecordOp::AddOperation(Box::new(draft)))).expect("a row");
        let qymcad_cam::Made::Operation(id) = applied.made else { panic!("a row made") };
        self.section = applied.section;
        id
    }

    /// A facing down to `under` mm under the top of the part.
    fn facing(&self, under: f64) -> OperationKind {
        let record = FaceRecord::of(FaceTo::TopOf(self.part), &CamTool::fresh_end_mill());
        let bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-under) };
        OperationKind::Face(FaceRecord { heights: OpHeights { bottom, ..record.heights }, ..record })
    }

    /// The highest the operation `id` cuts at, in the world, as it stands in the plan.
    fn highest_cut(&self, id: OperationId) -> f64 {
        self.highest(id).world
    }

    /// The highest the operation `id` cuts at, as its program is computed where it stands in the plan.
    fn highest(&self, id: OperationId) -> Highest {
        let op = self.section.operation(id).expect("the row");
        let laid = self.section.measured_to_cut(self.zero_in(id)).expect("measured");
        let tool = self.section.tool(op.tool).expect("its tool");
        let parts = OperationParts::of(&self.section, &op.kind);
        let input = OperationInput {
            kind: &op.kind,
            tool,
            setup: laid,
            parts: &parts,
            turn: op.turn,
            found: qymcad_cam::StockFound::AsSetup,
        };
        let path = laid_path(input, &op.copies, &|| false).expect("a path");
        let top = |levels: Vec<f64>| {
            assert!(!levels.is_empty(), "nothing cut");
            levels.into_iter().fold(f64::NEG_INFINITY, f64::max)
        };
        let cuts = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == RunKind::Cut);
        let from_zero = top(cuts.flat_map(|run| run.points).map(|at| at.z).collect());
        Highest { world: top(places(&path, RunKind::Cut).iter().map(|at| at.z).collect()), from_zero }
    }
}

/// The highest a cut goes, in the world and in the program.
struct Highest {
    /// In the world.
    world: f64,
    /// Over the zero its program is measured from.
    from_zero: f64,
}

impl Bench {
    /// Where the tool of the operation `id` is touched off.
    fn touch(&self, id: OperationId) -> ZeroHeight {
        match self.section.touched_off(self.zero_in(id), CopyCut::Every).expect("measured") {
            TouchOff::AsSet => ZeroHeight::AsSet,
            TouchOff::OnFaced => ZeroHeight::OnFaced,
            other @ (TouchOff::SetBack { .. } | TouchOff::OnFace { .. }) => {
                panic!("a setup alone moves a zero no other way: {other:?}")
            }
        }
    }

    /// The operation `id` where it stands, as it asks its zero.
    fn zero_in(&self, id: OperationId) -> ZeroIn {
        self.section.operation(id).expect("the row").zero_in(id)
    }
}

/// The outline of the part at its foot, in the world.
fn outline(part: PartCopyId) -> CurvesTaken {
    chain(part, 4)
}

/// A cut of the table: its name and its record on the part.
struct Row {
    name: &'static str,
    kind: fn(&Bench) -> OperationKind,
}

/// The cuts that start from the top of the stock.
fn rows() -> [Row; 3] {
    [
        Row {
            name: "contour",
            kind: |bench| {
                OperationKind::Contour(ContourRecord::of(vec![outline(bench.part)], &CamTool::fresh_end_mill()))
            },
        },
        Row {
            name: "pocket",
            kind: |bench| {
                OperationKind::Pocket(PocketRecord::of(vec![outline(bench.part)], &CamTool::fresh_end_mill()))
            },
        },
        Row { name: "facing 2 mm under the top of the part", kind: |bench| bench.facing(2.0) },
    ]
}

#[test]
fn every_cut_after_a_facing_begins_at_the_faced_level_and_with_none_at_the_top_of_the_stock() {
    for row in rows() {
        let mut alone = bench();
        let before = alone.add((row.kind)(&alone));
        let first = alone.highest_cut(before);
        let mut faced = bench();
        let facing = faced.facing(0.0);
        faced.add(facing);
        let after = faced.add((row.kind)(&faced));
        let second = faced.highest_cut(after);
        assert!(first > PART_TOP + 1.0, "{}: with no facing its first level is at {first}", row.name);
        assert!(
            second <= PART_TOP + tol::WELD.mm,
            "{}: after the facing it cuts at {second}, over the floor",
            row.name
        );
    }
}

/// Up to four facings, each how far under the top of the part its floor stands, mm.
fn floors() -> impl Strategy<Value = Vec<f64>> {
    prop::collection::vec(0.0..4.0f64, 0..4)
}

proptest! {
    #[test]
    fn the_top_an_operation_finds_is_the_lowest_floor_of_the_facings_above_it_whatever_their_order(
        unders in floors(),
    ) {
        let mut bench = bench();
        let stock_top = bench.section.measured(bench.section.setup(bench.setup).expect("the setup"))
            .expect("measured").stock_top();
        let part_top = bench.section.part_levels(bench.setup, bench.part).expect("its levels").top;
        let mut ids = Vec::new();
        for under in &unders {
            let facing = bench.facing(*under);
            ids.push(bench.add(facing));
        }
        let mut lowest = stock_top;
        for (at, id) in ids.iter().enumerate() {
            let found = bench.section.measured_before(bench.setup, Before::Op(*id)).expect("measured").left_top;
            prop_assert!((found - lowest).abs() <= tol::SAME_POINT.mm, "facing {at}: top {found}, not {lowest}");
            lowest = lowest.min(part_top - unders[at]);
        }
        let end = bench.section.measured_before(bench.setup, Before::End).expect("measured").left_top;
        prop_assert!((end - lowest).abs() <= tol::SAME_POINT.mm, "at the end: top {end}, not {lowest}");
    }
}

/// A row of a seeded plan.
#[derive(Clone, Copy, Debug)]
enum Planned {
    /// A facing, its floor so far under the top of the part, mm.
    Facing(f64),
    /// A contour round the part.
    Contour,
}

/// Up to eight rows, each a facing or a contour and used or left out.
fn planned() -> impl Strategy<Value = Vec<PlannedRow>> {
    let row = prop_oneof![(0.0..4.0f64).prop_map(Planned::Facing), Just(Planned::Contour)];
    let used = prop_oneof![3 => Just(RowUse::Worked), 1 => Just(RowUse::Suppressed)];
    prop::collection::vec((row, used).prop_map(|(row, used)| PlannedRow { row, used }), 1..8)
}

/// A row and whether it is worked.
#[derive(Clone, Copy, Debug)]
struct PlannedRow {
    row: Planned,
    used: RowUse,
}

proptest! {
    #[test]
    fn the_setups_found_in_one_walk_are_the_ones_measured_before_each_operation(
        rows in planned(),
        zero in prop_oneof![Just(ZeroHeight::AsSet), Just(ZeroHeight::OnFaced)],
    ) {
        let mut bench = bench_of(zero);
        for planned in &rows {
            let kind = match planned.row {
                Planned::Facing(under) => bench.facing(under),
                Planned::Contour => {
                    OperationKind::Contour(ContourRecord::of(vec![outline(bench.part)], &CamTool::fresh_end_mill()))
                }
            };
            let id = bench.add(kind);
            if planned.used == RowUse::Suppressed {
                let leave = CamOp::Record(RecordOp::UseRows(RowsUseAsk { rows: vec![id], used: planned.used }));
                bench.section = apply(&bench.section, &leave).expect("a row left out").section;
            }
        }
        let Counted { answer: found, work } = counted(|| bench.section.setups_found());
        prop_assert_eq!(found.len(), rows.len(), "an operation has no setup found");
        for (id, setup) in &found {
            let setup = setup.as_ref().expect("measured");
            let before = Before::Op(*id);
            prop_assert_eq!(setup.found, bench.section.measured_before(bench.setup, before).expect("measured"));
            prop_assert_eq!(setup.to_cut, bench.section.measured_to_cut(bench.zero_in(*id)));
        }
        // the worked rows and all of them: two walks, whatever the plan
        let walked = work.of(WorkKind::PlanRowWalked);
        let most = 2 * u64::try_from(rows.len()).expect("a count");
        prop_assert!(walked <= most, "{} rows walked of a plan of {}", walked, rows.len());
    }
}

#[test]
fn a_setup_touched_off_on_the_faced_top_measures_the_cuts_after_a_facing_from_it_and_the_world_stays() {
    let mut worlds = Vec::new();
    for asked in [ZeroHeight::AsSet, ZeroHeight::OnFaced] {
        let mut bench = bench_of(asked);
        let contour = |bench: &Bench| {
            OperationKind::Contour(ContourRecord::of(vec![outline(bench.part)], &CamTool::fresh_end_mill()))
        };
        let before = bench.add(contour(&bench));
        let facing = bench.facing(0.0);
        bench.add(facing);
        let after = bench.add(contour(&bench));
        assert_eq!(bench.touch(before), ZeroHeight::AsSet, "{asked:?}: nothing is faced before the first contour");
        assert_eq!(bench.touch(after), asked, "{asked:?}: the contour after the facing");
        let stock = bench.section.measured(bench.section.setup(bench.setup).expect("the setup")).expect("measured");
        // the zero the program after the facing is measured from, in the world
        let zero = match asked {
            ZeroHeight::AsSet => stock.zero.z,
            ZeroHeight::OnFaced => PART_TOP,
        };
        let cut = bench.highest(after);
        let said = format!("{asked:?}: the program cuts from {} at {} in the world", cut.from_zero, cut.world);
        assert!((cut.from_zero - (cut.world - zero)).abs() <= tol::WELD.mm, "{said}");
        assert!(cut.world <= PART_TOP + tol::WELD.mm && cut.world > PART_TOP - TOP_MARGIN, "{said}");
        worlds.push(cut.world);
        let first = bench.highest(before);
        assert!((first.from_zero - (first.world - stock.zero.z)).abs() <= tol::WELD.mm, "{asked:?}: before the facing");
    }
    assert!((worlds[0] - worlds[1]).abs() <= tol::WELD.mm, "the cut moved in the world: {worlds:?}");
}

#[test]
fn a_setup_touched_off_on_the_faced_top_reads_back_as_it_was_kept() {
    for zero_height in [ZeroHeight::AsSet, ZeroHeight::OnFaced] {
        let setup = Setup { zero_height, ..Setup::of(vec![bench().part]) };
        let kept = ron::to_string(&setup).expect("written");
        let read: Setup = ron::from_str(&kept).expect("read");
        assert_eq!(read, setup, "{kept}");
        assert_eq!(kept.contains("zero_height"), zero_height == ZeroHeight::OnFaced, "{kept}");
    }
}
