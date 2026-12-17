//! RUNS OF A SKETCH THAT DO NOT CLOSE: a contour stands its radius off them on the side the sketch shows, whichever
//! side of the part the setup cuts from; a slot runs on them, down a slope and never straight into the solid; a
//! contour of edges that do not close, and a pocket, are refused.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, chain, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    CamOp, CamRefusal, CamTool, ContourRecord, ContourSide, CurveRun, CurvesFrom, CurvesTaken, HeightAt, HeightFrom,
    OpHeights, OperationDraft, OperationInput, OperationKind, OperationParts, PathOf, PocketRecord, RecordOp,
    SetupSide, SketchSource, SlotRecord, apply, operation_path,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{Id, SketchRec};
use qymcad_math::{Bits128, Length, Point2, Point3, tol};
use qymcad_toolpath::{Coolant, RunKind};

/// Half the diameter of the fresh end mill, mm.
const RADIUS: f64 = 3.0;
/// The line the cuts run along: from here to [`TO`], in the plane of the sketch.
const FROM: Point2 = Point2 { x: 2.0, y: 5.0 };
/// Its end.
const TO: Point2 = Point2 { x: 42.0, y: 5.0 };

/// The line as a run of a sketch on the part of `held`.
fn line(held: &SetUp) -> CurvesTaken {
    let sketch: Id<SketchRec> = ron::from_str("1").expect("an id");
    let source = SketchSource { sketch, picks: Vec::new(), print: Bits128::of(0) };
    let run = CurveRun { curves: vec![Curve::Line(Segment2 { from: FROM, to: TO })] };
    CurvesTaken { runs: vec![run], from: CurvesFrom::Sketch(source), ..chain(held.parts[0], 4) }
}

/// The path of `kind` in the setup of `held` cutting from `side`.
fn path(held: &SetUp, side: SetupSide, kind: &OperationKind) -> PathOf {
    let mut setup = held.section.setup(held.setups[0]).expect("the setup").clone();
    setup.side = side;
    let laid = held.section.measured(&setup).expect("measured");
    let parts = OperationParts::of(&held.section, kind);
    let tool = CamTool::fresh_end_mill();
    operation_path(OperationInput { kind, tool: &tool, setup: laid, parts: &parts }).expect("a path")
}

/// The heights of a cut `depth` under the line.
fn under(depth: f64) -> OpHeights {
    OpHeights { bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(-depth) }, ..OpHeights::DEFAULT }
}

/// The places the cutter is at along the runs of `kind`, in the frame of the part.
fn places(path: &PathOf, kind: RunKind) -> Vec<Point3> {
    let runs = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == kind);
    runs.flat_map(|run| run.points.into_iter().map(|p| path.frame.point(p))).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn a_contour_stands_beside_a_line_on_the_side_the_sketch_shows_from_either_side_of_the_part(
        depth in 0.5..8.0f64,
        stock in 0.0..1.0f64,
        from in prop_oneof![Just(SetupSide::Top), Just(SetupSide::Bottom)],
        side in prop_oneof![Just(ContourSide::Outside), Just(ContourSide::Inside)],
    ) {
        let held = set_up(1);
        let record = ContourRecord::of(vec![line(&held)], &CamTool::fresh_end_mill());
        let heights = under(depth);
        let stock_to_leave = Length::mm(stock);
        let kind = OperationKind::Contour(ContourRecord { heights, side, stock_to_leave, ..record });
        let cuts = places(&path(&held, from, &kind), RunKind::Cut);
        // looking along the line, its left is up the sheet of the sketch
        let hand = if side == ContourSide::Outside { 1.0 } else { -1.0 };
        prop_assert!(!cuts.is_empty());
        for p in cuts {
            let off = (p.y - FROM.y) * hand;
            prop_assert!((off - RADIUS - stock).abs() <= tol::WELD.mm, "{} off the line", off);
        }
    }

    #[test]
    fn a_slot_runs_on_its_line_and_goes_down_a_slope(depth in 0.5..10.0f64, step in 0.5..4.0f64) {
        let held = set_up(1);
        let record = SlotRecord::of(line(&held), &CamTool::fresh_end_mill());
        let kind = OperationKind::Slot(SlotRecord { heights: under(depth), step_down: Length::mm(step), ..record });
        let path = path(&held, SetupSide::Top, &kind);
        let cuts = places(&path, RunKind::Cut);
        prop_assert!(cuts.iter().all(|p| (p.y - FROM.y).abs() <= tol::WELD.mm));
        let reach = |pick: fn(f64, f64) -> f64, from: f64| cuts.iter().map(|p| p.x).fold(from, pick);
        prop_assert!((reach(f64::min, f64::INFINITY) - FROM.x).abs() <= tol::WELD.mm);
        prop_assert!((reach(f64::max, f64::NEG_INFINITY) - TO.x).abs() <= tol::WELD.mm);
        let lowest = cuts.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
        prop_assert!((lowest + depth).abs() <= tol::WELD.mm, "the bottom at {}", lowest);
    }
}

/// Half the side of the square drawn in one sketch with the line, about [`MIDDLE`], mm.
const HALF: f64 = 10.0;
/// The middle of the square: 35 mm over the line, so no cut of one comes near the other.
const MIDDLE: Point2 = Point2 { x: 22.0, y: 40.0 };

/// The square as a run of the sketch, turned counter-clockwise as a region of a sketch is.
fn square() -> CurveRun {
    let corner = |x: f64, y: f64| Point2 { x: MIDDLE.x + x * HALF, y: MIDDLE.y + y * HALF };
    let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
    let side = |k: usize| Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % 4] });
    CurveRun { curves: (0..4).map(side).collect() }
}

/// A SKETCH WITH A LINE AND A LOOP TAKEN WHOLE: the loop is cut outside or inside as alone, the line beside, from
/// either side of the part; of a hole in the loop the other side of its wall.
#[test]
fn a_loop_drawn_with_a_line_is_still_cut_round_on_the_side_asked() {
    let held = set_up(1);
    let line = line(&held);
    let runs = vec![line.runs[0].clone(), square()];
    for from in [SetupSide::Top, SetupSide::Bottom] {
        for side in [ContourSide::Outside, ContourSide::Inside] {
            let taken = CurvesTaken { runs: runs.clone(), ..line.clone() };
            let record = ContourRecord::of(vec![taken], &CamTool::fresh_end_mill());
            let kind = OperationKind::Contour(ContourRecord { heights: under(2.0), side, ..record });
            let cuts = places(&path(&held, from, &kind), RunKind::Cut);
            let round: Vec<Point3> = cuts.iter().copied().filter(|p| p.y > 20.0).collect();
            let beside: Vec<Point3> = cuts.into_iter().filter(|p| p.y <= 20.0).collect();
            assert!(!round.is_empty() && !beside.is_empty(), "{from:?} {side:?}");
            for p in round {
                let out = (p.x - MIDDLE.x).abs().max((p.y - MIDDLE.y).abs()) - HALF;
                match side {
                    ContourSide::Outside => assert!(out > 0.0, "{from:?}: the cut is {out} inside the loop"),
                    ContourSide::Inside => assert!((out + RADIUS).abs() <= tol::WELD.mm, "{from:?}: {out}"),
                }
            }
            let hand = if side == ContourSide::Outside { 1.0 } else { -1.0 };
            assert!(beside.iter().all(|p| ((p.y - FROM.y) * hand - RADIUS).abs() <= tol::WELD.mm), "{from:?} {side:?}");
        }
    }
}

/// A RECORD OF WALLS THE TOOLPATH DOES NOT TAKE IS REFUSED WHERE IT ENTERS, not when its path is computed.
#[test]
fn walls_of_no_sense_are_refused_as_the_operation_is_added() {
    let held = set_up(1);
    let mill = CamTool::fresh_end_mill();
    let fresh = ContourRecord::of(vec![line(&held)], &mill);
    let mm = Length::mm;
    let contour = |record| OperationKind::Contour(record);
    let kinds = [
        contour(ContourRecord { finish: Some(mm(0.0)), ..fresh.clone() }),
        contour(ContourRecord { finish: Some(mm(f64::NAN)), ..fresh.clone() }),
        contour(ContourRecord { stock_to_leave: mm(-RADIUS), ..fresh.clone() }),
        contour(ContourRecord { stock_to_leave: mm(f64::INFINITY), ..fresh.clone() }),
        contour(ContourRecord { overcut: mm(-0.1), ..fresh.clone() }),
        contour(ContourRecord { overcut: mm(f64::NAN), ..fresh }),
        OperationKind::Slot(SlotRecord { overcut: mm(-0.1), ..SlotRecord::of(line(&held), &mill) }),
        OperationKind::Pocket(PocketRecord {
            stock_to_leave: mm(-RADIUS),
            ..PocketRecord::of(vec![chain(held.parts[0], 4)], &mill)
        }),
    ];
    for kind in kinds {
        let op = OperationDraft { setup: held.setups[0], name: None, coolant: Coolant::Off, tool: mill.clone(), kind };
        let said = format!("{:?}", op.kind);
        let answer = apply(&held.section, &CamOp::Record(RecordOp::AddOperation(Box::new(op)))).map(|_| ());
        assert!(matches!(answer, Err(CamRefusal::Value { .. })), "{answer:?} for {said}");
    }
}

#[test]
fn edges_that_do_not_close_and_a_pocket_on_a_line_are_refused() {
    let held = set_up(1);
    let mill = CamTool::fresh_end_mill();
    let refused = |kind| {
        let op = OperationDraft { setup: held.setups[0], name: None, coolant: Coolant::Off, tool: mill.clone(), kind };
        apply(&held.section, &CamOp::Record(RecordOp::AddOperation(Box::new(op)))).map(|_| ())
    };
    let edges = chain(held.parts[0], 3);
    let contour = OperationKind::Contour(ContourRecord::of(vec![edges.clone()], &mill));
    assert_eq!(refused(contour), Err(CamRefusal::ChainNotClosed));
    let pocket = OperationKind::Pocket(PocketRecord::of(vec![line(&held)], &mill));
    assert_eq!(refused(pocket), Err(CamRefusal::ChainNotClosed));
    let beside = OperationKind::Contour(ContourRecord::of(vec![line(&held)], &mill));
    assert_eq!(refused(beside), Ok(()));
    assert_eq!(refused(OperationKind::Slot(SlotRecord::of(edges, &mill))), Ok(()));
}
