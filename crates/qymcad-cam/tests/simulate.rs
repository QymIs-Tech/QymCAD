//! A SETUP RUN WITHOUT A MACHINE: a part of 20 x 20 x 10 in a stock 2 mm wider a side and 1 mm higher, its wall cut
//! round, a pocket cleared in its top and a hole drilled through - the stock left stands where the operations leave it,
//! on either side of the part; the stock at any time is the one every move before it cuts from the start, reached by a
//! jump or played on; a flight through material and a mill fed straight down are named with their operation; a run
//! nobody wants any more ends at the next move.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use std::cell::Cell;
use std::sync::Arc;

use common::bench::{Bench, bench, under_stock};
use common::{chain, rates};
use proptest::prelude::{ProptestConfig, prop_assert};
use proptest::test_runner::TestRunner;
use qymcad_cam::{
    CamRefusal, CamTool, ContourRecord, CopyCut, CopyPick, CurveRun, CurvesFrom, CurvesTaken, DrillCycleKind,
    DrillRecord, EngraveRecord, FaceRecord, FixturesLaid, HeightAt, HeightFrom, HoleEndKept, HoleMouthKept, HoleTaken,
    HolesFrom, HolesTaken, OpCopies, OperationId, OperationInput, OperationKind, PathOf, PocketRecord, SetupId,
    SetupSide, SimAsk, SimEventKind, SimOperation, SimStep, Simulation, SketchSource, StockAt, StockFound, StockStart,
    laid_path, simulate,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{IdAlloc, PatternNumbers, RowNumbers};
use qymcad_math::work::{WorkDone, WorkKind, counted};
use qymcad_math::{Frame3, Length, Point2, Point3, Unit3, Vec2};
use qymcad_toolpath::{BlockLeft, BlockRefusal, ChangeSeconds, Spent, Sweep3};

impl Bench {
    /// The whole top of the part cleared 4 mm under the top of the stock.
    fn pocket(&self) -> SimOperation {
        let mill = CamTool::fresh_end_mill();
        let mut record = PocketRecord::of(vec![chain(self.part, 4)], &mill);
        record.heights.bottom = under_stock(-4.0);
        self.operation(2, mill, OperationKind::Pocket(record))
    }

    /// The whole top of the stock faced down to the top of the part.
    fn faced(&self) -> SimOperation {
        let mill = CamTool::fresh_end_mill();
        let mut record = FaceRecord::of(qymcad_cam::FaceTo::Plane(chain(self.part, 4)), &mill);
        record.heights.bottom = under_stock(-1.0);
        self.operation(4, mill, OperationKind::Face(record))
    }

    /// A hole of 6 mm through the middle.
    fn hole(&self) -> SimOperation {
        let hole = HoleTaken {
            faces: Vec::new(),
            top: Point3 { x: 10.0, y: 10.0, z: 10.0 },
            down: Unit3::Z.reversed(),
            diameter: Length::mm(6.0),
            depth: Length::mm(10.0),
            end: HoleEndKept::Through,
            mouth: HoleMouthKept::Plain,
        };
        let holes = HolesTaken { part: self.part, holes: vec![hole], from: HolesFrom::Copy { imports: 1 } };
        let record = DrillRecord::of(holes).expect("a drilling");
        self.operation(3, CamTool::fresh_drill(Length::mm(6.0)), OperationKind::Drill(record))
    }

    /// The lines `lines` cut 2 mm deep into the top of the stock with the flat mill, its centre on
    /// them, carried from one to the next at `over` from the top of the stock and let down 0.2 mm before they cut.
    fn grooves(&self, lines: &[Segment2], over: f64) -> SimOperation {
        self.along(lines.iter().map(|line| CurveRun { curves: vec![Curve::Line(*line)] }).collect(), over)
    }

    /// The path of `one` at all its copies, as the view shows it.
    fn path(&self, one: &SimOperation) -> Arc<PathOf> {
        let input = OperationInput {
            kind: &one.asked.kind,
            tool: &one.asked.tool,
            setup: self.setup,
            parts: &one.parts,
            turn: one.asked.turn,
            found: StockFound::AsSetup,
        };
        Arc::new(laid_path(input, &one.asked.copies, &|| false).expect("a path"))
    }

    /// The runs `runs` cut as [`Bench::grooves`] are.
    fn along(&self, runs: Vec<CurveRun>, over: f64) -> SimOperation {
        let mut ids = IdAlloc::past(1, None);
        let plane = Frame3::WORLD;
        let print = qymcad_cam::runs_print(plane, &runs);
        let curves = CurvesTaken {
            part: self.part,
            from: CurvesFrom::Sketch(SketchSource { sketch: ids.fresh(), picks: Vec::new(), print }),
            plane,
            runs,
        };
        let mut record = EngraveRecord::of(curves);
        record.heights.clearance = under_stock(over);
        record.heights.retract = under_stock(over - 0.2);
        record.heights.top = under_stock(over.min(0.0) - 0.5);
        record.heights.bottom = under_stock(-2.0);
        record.step_down = Length::mm(2.0);
        self.operation(4, CamTool::fresh_end_mill(), OperationKind::Engrave(record))
    }

    /// The run of the hole and of the wall after it, `fixtures` on the table, a change of the tool taking `change`.
    fn hole_and_wall(&self, fixtures: &FixturesLaid, change: Option<ChangeSeconds>) -> Simulation {
        simulate(SimAsk {
            stopped: &|| false,
            threads: None,
            setup: self.setup,
            operations: &[self.hole(), self.wall(1)],
            rates: rates(),
            parts: None,
            start: StockStart::OfSetup,
            fixtures,
            nose: None,
            change,
        })
        .expect("a run")
    }
}

/// The line along X at the height `y`.
fn across(y: f64) -> Segment2 {
    Segment2 { from: Point2 { x: 4.0, y }, to: Point2 { x: 16.0, y } }
}

/// The heights of every cell of `left`.
fn heights(left: &BlockLeft) -> Vec<f32> {
    left.tiles().iter().flat_map(|tile| tile.heights().iter().copied()).collect()
}

/// The stock at `time` cut by every move before it from the start, nothing kept on the way.
fn from_the_start(run: &Simulation, time: f64) -> BlockLeft {
    let mut left = run.stock_at(0.0, None).left().clone();
    for one in run.runs() {
        for stretch in one.clocked.stretches() {
            let gone = time - stretch.start;
            // a flight that says nothing cuts nothing
            if gone > 0.0 && stretch.spent == Spent::Feed {
                left.cut(&Sweep3::new(stretch.course, one.cutter.swept()).upto(gone / stretch.takes));
            }
        }
    }
    left
}

/// The farthest the stock `got` stands from `wanted`, on one grid.
fn off(got: &StockAt, wanted: &BlockLeft) -> f32 {
    heights(got.left()).iter().zip(heights(wanted)).map(|(one, other)| (one - other).abs()).fold(0.0, f32::max)
}

#[test]
fn the_stock_left_stands_where_the_operations_of_the_setup_leave_it() {
    let bench = bench(SetupSide::Top);
    let run = bench.run(&[bench.wall(1), bench.pocket(), bench.hole()]);
    assert!(run.left_out().is_empty(), "{:?}", run.left_out());
    assert!(run.events().is_empty(), "{:?}", run.events());
    let end = run.stock_at(run.total(), None).left().clone();
    let cases = [
        ("outside the wall", Point2 { x: -1.0, y: 10.0 }, -11.0),
        ("the corner of the part, where the round mill of the pocket does not reach", Point2 { x: 0.3, y: 0.3 }, 0.0),
        ("the floor of the pocket", Point2 { x: 5.0, y: 5.0 }, -4.0),
        ("the hole", Point2 { x: 10.0, y: 10.0 }, -11.0),
        ("the edge of the hole", Point2 { x: 12.8, y: 10.0 }, -11.0),
        ("beside the hole", Point2 { x: 13.2, y: 10.0 }, -4.0),
    ];
    for (what, at, wanted) in cases {
        let left = bench.under_top(&end, at);
        assert!((left - wanted).abs() < 1e-3, "{what}: {left} of {wanted}");
    }
    assert!((run.total() - run.runs().iter().map(|one| one.clocked.total()).sum::<f64>()).abs() < 1e-9);
}

/// A RUN WANTED NO MORE ENDS AT THE NEXT BATCH OF ITS MOVES, whenever it is let go: the stop told at any of the
/// questions of the whole run, the run is refused as stopped and asks no more; told at the first question of an
/// operation, it sweeps less of the stock than the whole run.
#[test]
fn a_run_wanted_no_more_is_stopped_at_the_next_batch_of_moves_with_the_rest_of_the_stock_unswept() {
    let bench = bench(SetupSide::Top);
    let operations = [bench.wall(1), bench.pocket(), bench.hole()];
    let clamps = FixturesLaid::default();
    let run_until = |after: u32| {
        let asked = Cell::new(0_u32);
        let stopped = || {
            asked.set(asked.get() + 1);
            asked.get() > after
        };
        let ask = SimAsk {
            threads: None,
            setup: bench.setup,
            operations: &operations,
            rates: rates(),
            parts: None,
            start: StockStart::OfSetup,
            fixtures: &clamps,
            nose: None,
            change: None,
            stopped: &stopped,
        };
        let run = counted(|| simulate(ask));
        RunUntil { refused: run.answer.err(), asked: asked.get(), swept: run.work.of(WorkKind::CellSwept) }
    };
    let whole = run_until(u32::MAX);
    assert_eq!(whole.refused, None, "a run nobody stops");
    assert!(whole.asked >= 3, "GUARD: three operations ask {} times", whole.asked);
    for after in 0..whole.asked {
        let cut = run_until(after);
        assert_eq!(cut.refused, Some(CamRefusal::Stopped), "stopped after {after}");
        assert_eq!(cut.asked, after + 1, "stopped after {after}: asked again once it was told to stop");
        assert!(cut.swept <= whole.swept, "stopped after {after}: {} cells of {}", cut.swept, whole.swept);
        let halfway = after * 2 <= whole.asked;
        assert!(!halfway || cut.swept < whole.swept, "stopped after {after}, the whole stock is swept");
    }
}

/// What came of a run told to stop after so many questions.
struct RunUntil {
    /// Why it gave nothing, if it did not run to its end.
    refused: Option<CamRefusal>,
    /// How many times it asked whether it is still wanted.
    asked: u32,
    /// The cells of the stock it swept.
    swept: u64,
}

#[test]
fn a_facing_takes_the_whole_top_of_the_stock_down_to_the_part_and_no_deeper() {
    for side in [SetupSide::Top, SetupSide::Bottom] {
        let bench = bench(side);
        let run = bench.run(&[bench.faced()]);
        assert!(run.left_out().is_empty(), "{:?}", run.left_out());
        assert!(run.events().is_empty(), "{:?}", run.events());
        let end = run.stock_at(run.total(), None);
        // the cells of the grid alone: the tiles run on past the stock
        let grid = end.left().grid();
        let cells = grid.cells();
        let heights = cells.map(|cell| end.left().height(cell).expect("a cell of the grid"));
        let top = bench.setup.stock_top();
        // 1 mm of stock over the part, gone from corner to corner
        let off = heights.map(|height| (f64::from(height) - (top - 1.0)).abs()).fold(0.0, f64::max);
        assert!(off < 1e-3, "{side:?}: the top left stands {off} mm off the part");
    }
}

#[test]
fn a_setup_turned_over_is_run_from_its_own_side() {
    let bench = bench(SetupSide::Bottom);
    let run = bench.run(&[bench.wall(1)]);
    let end = run.stock_at(run.total(), None).left().clone();
    for (at, wanted) in [(Point2 { x: 10.0, y: 10.0 }, 0.0), (Point2 { x: 10.0, y: -1.0 }, -11.0)] {
        let left = bench.under_top(&end, at);
        assert!((left - wanted).abs() < 1e-3, "{at:?}: {left} of {wanted}");
    }
}

#[test]
fn a_flight_through_material_and_a_mill_fed_straight_down_are_named_once_with_their_operation() {
    let bench = bench(SetupSide::Top);
    let named = |run: &Simulation| run.events().iter().map(|one| one.kind).collect::<Vec<_>>();
    // two lines with the flight between them 1 mm under the top of the stock, and the same flight over it; the flight
    // across and the one let down after it are named once
    let low = bench.run(&[bench.grooves(&[across(4.0), across(16.0)], -1.0)]);
    assert!(low.left_out().is_empty(), "{:?}", low.left_out());
    let (flight, plunge) = (SimEventKind::RapidInStock, SimEventKind::PlungeInStock);
    assert_eq!(named(&low), [flight, plunge, flight, plunge]);
    let high = bench.run(&[bench.grooves(&[across(4.0), across(16.0)], 3.0)]);
    assert_eq!(named(&high), [SimEventKind::PlungeInStock, SimEventKind::PlungeInStock]);
    let alone = bench.run(&[bench.wall(1), bench.grooves(&[across(10.0)], 3.0)]);
    assert_eq!(named(&alone), [SimEventKind::PlungeInStock], "one mill fed down once");
    assert_eq!(alone.events()[0].operation, OperationId::of_raw(4));
    let time = alone.events()[0].time;
    let at = alone.cutter_at(time).expect("the cutter");
    assert_eq!((at.operation, at.spent), (OperationId::of_raw(4), Spent::Feed));
}

/// What goes wrong in `run`, kind by kind.
fn kinds(run: &Simulation) -> Vec<SimEventKind> {
    run.events().iter().map(|one| one.kind).collect()
}

/// The area of the cells of the stock cut into the part at the end of `run`, mm^2.
fn gouged(run: &Simulation) -> f64 {
    let end = run.stock_at(run.total(), None);
    let grid = end.left().grid();
    let cells = grid.cells();
    cells.filter(|at| run.gouged(end.left(), *at)).map(|_| grid.cell().size().powi(2)).sum()
}

/// A wall round a part drawn smaller than it is cut to is cut through to the bottom of the stock, from either side: the
/// whole ring of it is told. How far the triangles may stray is taken off it, and a ring within that says nothing.
#[test]
fn a_wall_cut_into_the_part_through_to_the_bottom_is_told_past_what_its_triangles_stray() {
    for side in SetupSide::PLAIN {
        let bench = bench(side);
        // the part reaches 1 mm further than the chain the mill runs round
        let mut shape = bench.shape([10.0; 16]);
        let (middle, grown) = (bench.setup.in_setup(Point3 { x: 10.0, y: 10.0, z: 0.0 }), 1.1);
        for corner in shape.triangles.iter_mut().flat_map(|one| &mut one.corners) {
            corner.x = middle.x + grown * (corner.x - middle.x);
            corner.y = middle.y + grown * (corner.y - middle.y);
        }
        let told = bench.run_on(&shape, &[bench.wall(1)]);
        assert!(kinds(&told).contains(&SimEventKind::Gouge), "{side:?}: {:?}", told.events());
        // a ring 1 mm wide round 20 x 20, its corners and a cell a side aside
        let area = gouged(&told);
        assert!((70.0..84.0).contains(&area), "{side:?}: {area} mm^2 of a ring of 84");
        shape.strays = Length::mm(1.0);
        let strays = bench.run_on(&shape, &[bench.wall(1)]);
        assert_eq!((kinds(&strays), gouged(&strays)), (Vec::new(), 0.0), "{side:?}");
    }
}

/// What one operation is meant to cut into the part, the next one finds cut; what it spoils stays spoilt.
#[test]
fn an_engraving_under_a_later_cut_is_no_gouge_and_a_gouge_engraved_over_stays_one() {
    let bench = bench(SetupSide::Top);
    let whole = bench.shape([10.0; 16]);
    let groove = || bench.grooves(&[across(10.0)], 3.0);
    let twice = bench.run_on(&whole, &[groove(), groove()]);
    assert!(gouged(&twice) < 1e-9);
    let spoilt = gouged(&bench.run_on(&whole, &[bench.pocket()]));
    let after = gouged(&bench.run_on(&whole, &[bench.pocket(), groove()]));
    assert!(spoilt > 300.0 && (spoilt - after).abs() < 1e-9, "{spoilt} mm^2 spoilt, {after} after the engraving");
    // an engraving deeper than what was spoilt before it takes none of it back
    let mut deeper = groove();
    if let OperationKind::Engrave(record) = &mut deeper.asked.kind {
        record.heights.bottom = under_stock(-6.0);
    }
    let after = gouged(&bench.run_on(&whole, &[bench.pocket(), deeper]));
    assert!((spoilt - after).abs() < 1e-9, "{spoilt} mm^2 spoilt, {after} after a deeper engraving");
    // two drillings of one hole, each past the one before it by less than the point of the drill
    let drilled = |cone: f64| {
        let mut hole = bench.hole();
        if let OperationKind::Drill(record) = &mut hole.asked.kind {
            for hole in &mut record.holes.holes {
                hole.depth = Length::mm(1.0);
                hole.end = HoleEndKept::Tip { length: Length::mm(cone) };
            }
        }
        hole
    };
    let mut tops = [10.0_f32; 16];
    for place in [5, 6, 9, 10] {
        tops[place] = 9.0;
    }
    let shallow = bench.shape(tops);
    assert_eq!(kinds(&bench.run_on(&shallow, &[drilled(1.5)])), []);
    let further = bench.run_on(&shallow, &[drilled(1.5), drilled(3.0)]);
    assert!(kinds(&further).contains(&SimEventKind::Gouge), "{:?}", further.events());
}

/// A cut that leaves the part as it is drawn says nothing, seen from either side; one past its floor by 0.1 mm does,
/// and the cells it spoilt are told from the rest.
#[test]
fn a_cut_into_the_part_is_named_and_one_down_to_its_faces_is_not() {
    let whole = [10.0; 16];
    for side in SetupSide::PLAIN {
        let bench = bench(side);
        let shape = bench.shape(whole);
        let fair = bench.run_on(&shape, &[bench.wall(1)]);
        assert_eq!((kinds(&fair), gouged(&fair)), (Vec::new(), 0.0), "the wall of the part from {side:?}");
    }
    let bench = bench(SetupSide::Top);
    let deep = |under: f64| {
        let mut pocket = bench.pocket();
        if let OperationKind::Pocket(record) = &mut pocket.asked.kind {
            record.heights.bottom = under_stock(under);
        }
        pocket
    };
    let shape = bench.shape(whole);
    let face = bench.run_on(&shape, &[deep(-1.0)]);
    assert_eq!((kinds(&face), gouged(&face)), (Vec::new(), 0.0), "the top of the part faced");
    let spoilt = bench.run_on(&shape, &[deep(-1.1)]);
    assert!(kinds(&spoilt).contains(&SimEventKind::Gouge), "{:?}", spoilt.events());
    let area = gouged(&spoilt);
    assert!(
        (360.0..400.0).contains(&area),
        "{area} mm^2 of 400 spoilt, less the rounds of the corners and a cell a side"
    );
    // the pocket modelled in the part is cut as deep as it is drawn
    let pocketed = bench.run_on(&bench.shape([6.0; 16]), &[deep(-5.0)]);
    assert_eq!(kinds(&pocketed), []);
    let unread = bench.run(&[deep(-5.0)]);
    assert_eq!((kinds(&unread), gouged(&unread)), (Vec::new(), 0.0), "a part with no shape to read");
}

/// The outline of the part, asked by a wall of it, in place of the edges `curves` were taken by; written and read back.
fn outlined(mut curves: CurvesTaken) -> CurvesTaken {
    if let CurvesFrom::Copy(copy) = &mut curves.from {
        copy.picked = CopyPick::Outline(ron::from_str("(hash: 9)").expect("a name"));
    }
    let written = ron::to_string(&curves).expect("the curves written");
    let read: CurvesTaken = ron::from_str(&written).expect("the curves read");
    assert_eq!(read, curves, "{written}");
    read
}

/// A pocket and a contour inside taken by the outline of the part - the round side of a cylinder laid down has no
/// face to stop at - cut a flat into the part as asked and are no gouge, at every depth typed; taken by its edges, the
/// same cuts are.
#[test]
fn a_cut_taken_by_the_outline_of_the_part_goes_into_it_as_asked_and_one_by_its_edges_is_a_gouge() {
    let bench = bench(SetupSide::Top);
    let shape = bench.shape([10.0; 16]);
    for into in [0.1, 0.5, 2.0] {
        let bottom = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-into) };
        for (taken, wanted) in [chain(bench.part, 4), outlined(chain(bench.part, 4))].into_iter().zip([true, false]) {
            let mill = CamTool::fresh_end_mill();
            let mut pocket = PocketRecord::of(vec![taken.clone()], &mill);
            pocket.heights.bottom = bottom;
            let mut contour = ContourRecord::of(vec![taken], &mill);
            contour.heights.bottom = bottom;
            contour.side = qymcad_cam::ContourSide::Inside;
            for kind in [OperationKind::Pocket(pocket), OperationKind::Contour(contour)] {
                let run = bench.run_on(&shape, &[bench.operation(5, mill.clone(), kind)]);
                assert!(run.left_out().is_empty(), "{:?}", run.left_out());
                let told = kinds(&run).contains(&SimEventKind::Gouge);
                assert_eq!(told, wanted, "{into} mm into the part: {:?}", run.events());
            }
        }
    }
}

/// A facing whose depth is typed past its own level cuts a flat into the part as asked - the tool told how deep it goes
/// in - and is no gouge, at every depth typed; one taken past the part by the top of the stock alone still is.
#[test]
fn a_facing_typed_past_its_level_cuts_a_flat_into_the_part_and_one_past_it_by_the_stock_is_a_gouge() {
    let bench = bench(SetupSide::Top);
    let shape = bench.shape([10.0; 16]);
    let faced = |bottom: HeightAt| {
        let mut face = bench.faced();
        if let OperationKind::Face(record) = &mut face.asked.kind {
            record.heights.bottom = bottom;
        }
        face
    };
    for into in [0.1, 0.5, 2.0] {
        let typed = HeightAt { from: HeightFrom::Chain, offset: Length::mm(-into) };
        let flat = bench.run_on(&shape, &[faced(typed)]);
        assert_eq!((kinds(&flat), gouged(&flat)), (Vec::new(), 0.0), "a flat {into} mm into the part");
        let past = bench.run_on(&shape, &[faced(under_stock(-1.0 - into))]);
        assert!(kinds(&past).contains(&SimEventKind::Gouge), "{into} mm past by the stock: {:?}", past.events());
    }
}

#[test]
fn an_engraving_and_the_point_of_a_drill_go_into_the_part_and_a_deeper_hole_is_named() {
    let bench = bench(SetupSide::Top);
    let whole = bench.shape([10.0; 16]);
    let engraved = bench.run_on(&whole, &[bench.grooves(&[across(10.0)], 3.0)]);
    assert_eq!((kinds(&engraved), gouged(&engraved)), (vec![SimEventKind::PlungeInStock], 0.0));
    // a blind hole of 10 x 10 with its floor 5 mm down, drilled past that floor by less than the point of a drill of 6
    // (1.8 mm) and by more, in one stroke and in pecks shorter than that point
    let mut tops = [10.0_f32; 16];
    for place in [5, 6, 9, 10] {
        tops[place] = 5.0;
    }
    let blind = bench.shape(tops);
    let drilled = |cycle: DrillCycleKind, cone: f64| {
        let mut hole = bench.hole();
        if let OperationKind::Drill(record) = &mut hole.asked.kind {
            record.cycle = cycle;
            for hole in &mut record.holes.holes {
                hole.depth = Length::mm(5.0);
                hole.end = HoleEndKept::Tip { length: Length::mm(cone) };
            }
        }
        bench.run_on(&blind, &[hole])
    };
    let step = |mm: f64| Length::mm(mm);
    let cycles = [
        DrillCycleKind::Drill,
        DrillCycleKind::Dwell { seconds: 0.5 },
        DrillCycleKind::Peck { step: step(1.0) },
        DrillCycleKind::Peck { step: step(4.0) },
        DrillCycleKind::ChipBreak { step: step(0.5) },
    ];
    for cycle in cycles {
        let fair = drilled(cycle, 1.5);
        assert!(fair.left_out().is_empty(), "{:?}", fair.left_out());
        assert_eq!((kinds(&fair), gouged(&fair)), (Vec::new(), 0.0), "{cycle:?}");
        let deep = drilled(cycle, 3.0);
        assert!(kinds(&deep).contains(&SimEventKind::Gouge), "{cycle:?}: {:?}", deep.events());
        assert!(gouged(&deep) > 20.0, "{cycle:?}: {} mm^2 of a hole of 28", gouged(&deep));
    }
}

#[test]
fn an_operation_whose_path_is_refused_is_left_out_with_its_reason_and_the_others_run() {
    let bench = bench(SetupSide::Top);
    let mut stale = bench.wall(1);
    if let OperationKind::Contour(record) = &mut stale.asked.kind {
        record.curves = vec![chain(bench.part, 4).as_of(9)];
    }
    let run = bench.run(&[stale, bench.pocket()]);
    let left_out: Vec<&CamRefusal> = run.left_out().iter().map(|one| &one.refusal).collect();
    assert_eq!(left_out, [&CamRefusal::ChainNotOfCopy]);
    assert_eq!(run.runs().iter().map(|one| one.operation).collect::<Vec<_>>(), [OperationId::of_raw(2)]);
    // a setup of no operation: the stock whole, no cutter, no time
    let idle = bench.run(&[]);
    assert!(idle.cutter_at(1.0).is_none() && idle.total() <= 0.0);
    assert!(idle.stock_at(5.0, None).time() <= 0.0);
}

/// The stock at any share of the run, after one at an earlier share.
#[test]
fn the_stock_at_any_time_is_what_every_move_before_it_leaves() {
    let bench = bench(SetupSide::Top);
    let run = bench.run(&[bench.wall(1), bench.pocket(), bench.hole()]);
    let config = ProptestConfig { cases: 12, failure_persistence: None, ..ProptestConfig::default() };
    let checked = TestRunner::new(config).run(&(0.0..=1.0_f64, 0.0..=1.0_f64), |(share, earlier)| {
        let time = share * run.total();
        let wanted = from_the_start(&run, time);
        let jumped = run.stock_at(time, None);
        prop_assert!(off(&jumped, &wanted) < 1e-4, "a jump to {time} leaves another stock");
        // played on from an earlier time, and asked back from a later one
        let held = run.stock_at(earlier * time, None);
        let played = run.stock_at(time, Some(&held));
        prop_assert!(off(&played, &wanted) < 1e-4, "played on to {time} leaves another stock");
        let back = run.stock_at(earlier * time, Some(&played));
        prop_assert!(off(&back, held.left()) < 1e-4, "a step back keeps what was cut later");
        prop_assert!((jumped.time() - time).abs() < 1e-9);
        Ok(())
    });
    checked.expect("the stock at any time");
}

/// Lines ending over the middles of cells, whose walls pass through the middles of other cells: the cutter going up at
/// the end of each stands against that wall.
#[test]
fn a_cutter_going_up_from_the_end_of_its_cut_flies_through_nothing() {
    let bench = bench(SetupSide::Top);
    let ends: Vec<Segment2> = (0..60)
        .map(|step| {
            let off = 0.025 + f64::from(step) * 0.05;
            Segment2 { from: Point2 { x: 6.0, y: 5.0 + off }, to: Point2 { x: 9.0 + off, y: 5.0 + off } }
        })
        .collect();
    for line in ends {
        let run = bench.run(&[bench.grooves(&[line], 3.0)]);
        let named: Vec<SimEventKind> = run.events().iter().map(|one| one.kind).collect();
        assert_eq!(named, [SimEventKind::PlungeInStock], "the line to {:?}", line.to);
    }
}

#[test]
fn a_jump_to_any_time_cuts_a_little_of_the_work_again() {
    let bench = bench(SetupSide::Top);
    let asked = [bench.wall(1), bench.pocket(), bench.hole()];
    let whole = counted(|| bench.run(&asked));
    let swept = |done: WorkDone| done.of(WorkKind::CellSwept);
    let all = swept(whole.work);
    // the stock is kept every 300 000 cells, and one move more is cut again
    let most = 550_000;
    assert!(all > 2 * most, "a work of {all} cells says nothing of a jump");
    for step in 0..=20_u32 {
        let time = whole.answer.total() * f64::from(step) / 20.0;
        let jump = swept(counted(|| whole.answer.stock_at(time, None)).work);
        assert!(jump <= most, "a jump to {time} tries {jump} cells of {all}");
    }
}

/// A FRAME OF A RUN PLAYED WALKS THE MOVES IT PLAYS: as many in a run of a thousand moves as in one of ten thousand.
#[test]
fn a_frame_of_a_run_played_walks_no_move_it_does_not_play() {
    let bench = bench(SetupSide::Top);
    let walked = |moves: u32| {
        let step = 18.0 / f64::from(moves);
        let at = |place: u32| Point2 { x: 1.0 + step * f64::from(place), y: 10.0 };
        let lines: Vec<Segment2> = (0..moves).map(|place| Segment2 { from: at(place), to: at(place + 1) }).collect();
        let curves = lines.iter().map(|line| Curve::Line(*line)).collect();
        let run = bench.run(&[bench.along(vec![CurveRun { curves }], 1.0)]);
        let half = 0.5 * run.total();
        let held = run.stock_at(half, None);
        let frame = counted(|| run.stock_at(half + 1e-6 * run.total(), Some(&held)));
        assert!(run.runs()[0].clocked.stretches().len() > 900, "GUARD: the moves are joined into fewer");
        frame.work.of(WorkKind::StretchWalked)
    };
    let (short, long) = (walked(1_000), walked(10_000));
    assert!(short <= 2 && long <= 2, "{short} moves walked of a thousand, {long} of ten thousand");
}

/// A PATH SHOWN ALREADY IS TAKEN AS IT IS: the run of operations with their paths given computes none, and leaves the
/// stock and names the things the run that computes them does - cut at all the copies, and copy by copy.
#[test]
fn a_run_takes_the_paths_given_to_it_and_leaves_the_same_stock() {
    let bench = bench(SetupSide::Top);
    let mut grooves = bench.grooves(&[across(2.0)], 1.0);
    grooves.asked.copies = OpCopies::Laid(PatternNumbers::Linear {
        first: RowNumbers { count: 2, step: Vec2 { x: 0.0, y: 9.0 } },
        second: None,
    });
    let copies = [0, 1].map(|copy| SimOperation { cut: CopyCut::At(copy), ..grooves.clone() });
    let asked: Vec<SimOperation> = [bench.wall(1), bench.pocket(), bench.hole()].into_iter().chain(copies).collect();
    let given: Vec<SimOperation> =
        asked.iter().map(|one| SimOperation { laid: Some(bench.path(one)), ..one.clone() }).collect();
    let (own, taken) = (counted(|| bench.run(&asked)), counted(|| bench.run(&given)));
    assert!(own.work.of(WorkKind::PathComputed) > 0, "GUARD: a run that computes its paths counts none");
    assert_eq!(taken.work.of(WorkKind::PathComputed), 0, "a path given is computed again");
    let end = |run: &Simulation| heights(run.stock_at(run.total(), None).left());
    assert_eq!(end(&own.answer), end(&taken.answer));
    assert_eq!(own.answer.events(), taken.answer.events());
    assert!((own.answer.total() - taken.answer.total()).abs() < 1e-9);
}

#[test]
fn a_stock_of_another_run_is_not_cut_on() {
    let bench = bench(SetupSide::Top);
    let cut = bench.run(&[bench.wall(1)]);
    let grooved = bench.run(&[bench.grooves(&[across(10.0)], 3.0)]);
    let time = 0.5 * grooved.total().min(cut.total());
    let held = cut.stock_at(time, None);
    let wanted = grooved.stock_at(2.0 * time, None);
    assert!(off(&grooved.stock_at(2.0 * time, Some(&held)), wanted.left()) < 1e-4);
    assert!(off(&held, wanted.left()) > 1.0, "the two runs leave one stock and say nothing");
}

#[test]
fn a_setup_whose_stock_has_no_height_is_refused() {
    let mut bench = bench(SetupSide::Top);
    bench.setup.block.max.z = bench.setup.block.min.z;
    let refused = simulate(SimAsk {
        stopped: &|| false,
        threads: None,
        setup: bench.setup,
        operations: &[],
        rates: rates(),
        parts: None,
        start: StockStart::OfSetup,
        fixtures: &FixturesLaid::default(),
        nose: None,
        change: None,
    })
    .map(|run| run.total());
    assert_eq!(refused, Err(CamRefusal::Block { block: BlockRefusal::NoBox }));
}

/// A STEP GOES TO THE MOVE OR THE OPERATION NEXT TO IT: walked on from the start, every start of a move and of an
/// operation is met once, in order, and the last step ends at the end of the work; walked back from the end, the same
/// ones are met in the other order.
#[test]
fn steps_on_and_back_meet_every_move_and_every_operation_once() {
    let bench = bench(SetupSide::Top);
    let run = bench.run(&[bench.wall(1), bench.pocket(), bench.hole()]);
    let mut moves: Vec<f64> =
        run.runs().iter().flat_map(|one| one.clocked.stretches()).map(|stretch| stretch.start).collect();
    moves.dedup();
    let operations: Vec<f64> = run.runs().iter().map(|one| one.start).collect();
    let rows =
        [(moves, SimStep::MoveOn, SimStep::MoveBack), (operations, SimStep::OperationOn, SimStep::OperationBack)];
    for (starts, on, back) in rows {
        assert!(starts.len() > 1, "{on:?} has nothing to step over");
        let mut met = vec![0.0];
        while let Some(at) = met.last().copied().filter(|at| *at < run.total()) {
            met.push(run.stepped(at, on));
        }
        let mut wanted = starts.clone();
        wanted.push(run.total());
        assert_eq!(met, wanted, "{on:?} from the start");
        let mut met = vec![run.total()];
        while let Some(at) = met.last().copied().filter(|at| *at > 0.0) {
            met.push(run.stepped(at, back));
        }
        met.reverse();
        assert_eq!(met, wanted, "{back:?} from the end");
    }
}

/// WHAT GOES WRONG IS TOLD ON EVERY MOVE IT GOES WRONG ON: halfway along each move of the run the event told is the one
/// whose moves hold it, and none between them; a flight through material of several moves is told on them all.
#[test]
fn an_event_is_told_on_its_move_and_nowhere_before() {
    let bench = bench(SetupSide::Top);
    let run = bench.run(&[bench.wall(1), bench.grooves(&[across(5.0), across(15.0)], -1.0)]);
    let mut longest = 0;
    for event in run.events() {
        assert!(event.until > event.time, "{event:?} takes no time");
    }
    for stretch in run.runs().iter().flat_map(|one| one.clocked.stretches()).filter(|one| one.takes > 0.0) {
        let middle = stretch.start + stretch.takes / 2.0;
        let wanted = run.events().iter().find(|event| event.time < middle && middle < event.until).copied();
        assert_eq!(run.event_at(middle), wanted, "at {middle} s");
        let later = wanted.is_some_and(|event| stretch.start > event.time);
        longest += usize::from(later);
    }
    assert!(longest > 0, "no event of several moves is tried: {:?}", run.events());
}

/// WHOLE PARTS LEAVE THE STOCK THAT EACH OPERATION AT ALL ITS COPIES LEAVES, every cut at its copy: the grooves of two
/// operations at two copies, run copy by copy and operation by operation.
#[test]
fn operations_run_copy_by_copy_leave_the_stock_they_leave_one_after_another() {
    let bench = bench(SetupSide::Top);
    let copies = OpCopies::Laid(PatternNumbers::Linear {
        first: RowNumbers { count: 2, step: Vec2 { x: 0.0, y: 9.0 } },
        second: None,
    });
    let operations = [2.0, 5.0].map(|y| {
        let mut one = bench.grooves(&[across(y)], 1.0);
        one.asked.copies = copies.clone();
        one
    });
    let by_parts: Vec<SimOperation> = [0, 1]
        .into_iter()
        .flat_map(|copy| operations.iter().map(move |one| SimOperation { cut: CopyCut::At(copy), ..one.clone() }))
        .collect();
    let left = |operations: &[SimOperation]| {
        let run = bench.run(operations);
        assert!(run.left_out().is_empty(), "{:?}", run.left_out());
        heights(run.stock_at(run.total(), None).left())
    };
    let (each, whole) = (left(&operations), left(&by_parts));
    assert_eq!(each, whole);
    assert_ne!(left(&by_parts[..2]), whole, "GUARD: the second copy cuts nothing");
}

/// THE WAY FROM AN OPERATION TO THE NEXT IS RUN: from where the hole ends the tool goes nowhere lower on its way to the
/// first place of the wall, no move of the run begins away from where the one before it ended, and the change of the
/// drill for the mill takes the seconds of the machine - none for one that tells none, none between two operations of
/// one tool.
#[test]
fn the_way_to_the_next_operation_is_run_unbroken_and_a_change_of_the_tool_takes_the_time_of_the_machine() {
    let bench = bench(SetupSide::Top);
    let change = ChangeSeconds::new(12.0);
    let run = bench.hole_and_wall(&FixturesLaid::default(), change);
    let courses: Vec<_> = run.runs().iter().flat_map(|one| one.clocked.stretches()).map(|one| one.course).collect();
    for pair in courses.windows(2) {
        let off = pair[0].to().distance(pair[1].from());
        assert!(off < 1e-9, "a move begins {off} mm from where the one before it ended: {pair:?}");
    }
    let hole = &run.runs()[0].clocked;
    let ends = hole.stretches().last().expect("a move of the hole").course.to();
    let wall = &run.runs()[1].clocked;
    let link: Vec<_> = wall.stretches().iter().take_while(|one| one.spent != Spent::Feed).collect();
    assert!(link.first().is_some_and(|one| one.course.from() == ends), "the way does not begin where the hole ends");
    let changed: f64 = link.iter().filter(|one| one.spent == Spent::Pause).map(|one| one.takes).sum();
    assert!((changed - 12.0).abs() < 1e-9, "the change takes {changed} s");
    let untold = bench.hole_and_wall(&FixturesLaid::default(), None);
    assert!((run.total() - untold.total() - 12.0).abs() < 1e-9, "a time nobody told is counted");
    let one_tool = simulate(SimAsk {
        stopped: &|| false,
        threads: None,
        setup: bench.setup,
        operations: &[bench.wall(1), bench.pocket()],
        rates: rates(),
        parts: None,
        start: StockStart::OfSetup,
        fixtures: &FixturesLaid::default(),
        nose: None,
        change,
    })
    .expect("a run");
    let paused = one_tool.runs().iter().flat_map(|one| one.clocked.stretches()).any(|one| one.spent == Spent::Pause);
    assert!(!paused, "one tool is changed for itself");
}

/// A CLAMP IN THE WAY TO THE NEXT OPERATION IS TOLD: a bolt standing higher than the tool flies, halfway from the hole
/// to the first place of the wall, clear of both, is struck on the way to the wall and named with it.
#[test]
fn a_clamp_standing_in_the_way_to_the_next_operation_is_told_with_that_operation() {
    let bench = bench(SetupSide::Top);
    let free = bench.hole_and_wall(&FixturesLaid::default(), None);
    let across = |one: &&qymcad_toolpath::Stretch| one.course.from().flat().distance(one.course.to().flat()) > 1.0;
    let way = free.runs()[1].clocked.stretches().iter().find(across).expect("the way across");
    let at = way.course.at(0.5);
    let middle = bench.setup.block.centre();
    let size =
        qymcad_cam::BoltSize { diameter: Length::mm(1.0), height: Length::mm(at.z - bench.setup.block.min.z + 2.0) };
    let bolt = qymcad_cam::Fixture {
        setup: SetupId::of_raw(0),
        shape: qymcad_cam::FixtureShape::Bolt(size),
        at: qymcad_cam::FixtureAt {
            x: Length::mm(at.x - middle.x),
            y: Length::mm(at.y - middle.y),
            turn: qymcad_math::Angle::ZERO,
            stands: qymcad_cam::FixtureStands::Table,
        },
    };
    let ask = qymcad_cam::FixturesAsk { laid: bench.setup, fixtures: &[bolt], copy: &|_| None };
    let run = bench.hole_and_wall(&qymcad_cam::fixtures_laid(ask), None);
    let struck = run.events().iter().find(|event| event.kind == SimEventKind::RapidInFixture);
    let struck = struck.unwrap_or_else(|| panic!("the bolt in the way is not told: {:?}", run.events()));
    let wall = &run.runs()[1];
    assert_eq!(struck.operation, wall.operation, "it is told of another operation");
    let holds = |one: &qymcad_toolpath::Stretch| one.start <= struck.time && struck.time < one.start + one.takes;
    let on = wall.clocked.stretches().iter().position(holds).expect("a move of the wall");
    let cuts = wall.clocked.stretches().iter().position(|one| one.spent == Spent::Feed).expect("the wall is cut");
    assert!(on < cuts, "it is told on the wall itself, not on the way to it");
}
