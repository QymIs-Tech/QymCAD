//! EVERY CUT ASKED TO STAY DOWN BETWEEN LEVELS RISES FEWER TIMES AND CUTS THE SAME LEVELS: an engraving and a slot
//! along a closed square, a slot wider than its cutter along a line, a flat area, a facing - each cut lifted and
//! staying down - staying down it rises fewer times than lifted, its cuts stand at the same levels and reach the same
//! bottom.
//!
//! Reported behaviour: a cut rose to the retract plane after every level and came down again, with no setting in any
//! tool but the contour to keep the cutter down as other CAM programs do.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Cut, SetUp, chain, flat, path_by, places, set_up};
use qymcad_cam::{
    CamTool, CurveRun, CurvesTaken, EngraveRecord, FaceRecord, FaceTo, FlatsRecord, HeightAt, HeightFrom, OpHeights,
    OperationKind, PathWork, SetupSide, SlotRecord,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Frame3, Length, Point2, Point3};
use qymcad_toolpath::{Between, MoveKind, RunKind};

/// A cut of the table: its name, the operation asked to go between levels as it is told, and its cutter.
struct Row {
    name: &'static str,
    kind: fn(&SetUp, Between) -> OperationKind,
    tool: CamTool,
}

/// What a cut came to: how many times the cutter rose, and the levels it cut at, in thousandths of a mm, each once.
struct CutDone {
    rises: usize,
    levels: Vec<i64>,
}

/// The heights of a cut 2 mm under its curves.
fn under() -> OpHeights {
    OpHeights { bottom: HeightAt { from: HeightFrom::Chain, offset: Length::mm(-2.0) }, ..OpHeights::DEFAULT }
}

/// Half a millimetre a level: four levels to the bottom.
fn step() -> Length {
    Length::mm(0.5)
}

/// The closed square on the top of the part, 10 mm high.
fn on_top(held: &SetUp) -> CurvesTaken {
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, ..Frame3::WORLD };
    CurvesTaken { plane, ..chain(held.parts[0], 4) }
}

/// An engraving along the closed square, going between levels by `between`.
fn engraving(held: &SetUp, between: Between) -> OperationKind {
    let record = EngraveRecord::of(on_top(held));
    OperationKind::Engrave(EngraveRecord { heights: under(), step_down: step(), between, ..record })
}

/// A slot as wide as its cutter along the closed square.
fn slot_round(held: &SetUp, between: Between) -> OperationKind {
    let record = SlotRecord::of(on_top(held), &CamTool::fresh_end_mill());
    OperationKind::Slot(SlotRecord { heights: under(), step_down: step(), between, ..record })
}

/// A slot 10 mm wide along a line 30 mm long.
fn slot_wide(held: &SetUp, between: Between) -> OperationKind {
    let line = Curve::Line(Segment2 { from: Point2 { x: 2.0, y: 5.0 }, to: Point2 { x: 32.0, y: 5.0 } });
    let curves = CurvesTaken { runs: vec![CurveRun { curves: vec![line] }], ..on_top(held) };
    let record = SlotRecord::of(curves, &CamTool::fresh_end_mill());
    let width = Some(Length::mm(10.0));
    OperationKind::Slot(SlotRecord { heights: under(), step_down: step(), width, between, ..record })
}

/// The flat square 2 mm under the top of the part, a millimetre a level.
fn flats(held: &SetUp, between: Between) -> OperationKind {
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 8.0 }, ..Frame3::WORLD };
    let area = flat(CurvesTaken { plane, ..chain(held.parts[0], 4) });
    let record = FlatsRecord::of(vec![area], &CamTool::fresh_end_mill());
    OperationKind::Flats(FlatsRecord { step_down: Length::mm(1.0), between, ..record })
}

/// A facing down to 2 mm under the top of the part, half a millimetre a level.
fn facing(held: &SetUp, between: Between) -> OperationKind {
    let record = FaceRecord::of(FaceTo::Plane(on_top(held)), &CamTool::fresh_end_mill());
    OperationKind::Face(FaceRecord { heights: under(), step_down: step(), between, ..record })
}

/// `row` cut from the top going between levels by `between`.
fn cut(held: &SetUp, row: &Row, between: Between) -> CutDone {
    let kind = (row.kind)(held, between);
    let path = path_by(held, Cut { side: SetupSide::Top, kind: &kind, tool: &row.tool })
        .unwrap_or_else(|why| panic!("{}: {why:?}", row.name));
    let mut levels: Vec<i64> = places(&path, RunKind::Cut)
        .iter()
        .filter_map(|p| qymcad_value::grid_cell(p.z * 1000.0, qymcad_value::CellSide::UNIT))
        .collect();
    levels.sort_unstable();
    levels.dedup();
    let PathWork::Moves(moves) = path.work else { panic!("{}: a path of moves", row.name) };
    let rises = moves.moves().iter().filter(|step| step.kind() == MoveKind::Retract).count();
    CutDone { rises, levels }
}

#[test]
fn every_cut_asked_to_stay_down_rises_fewer_times_and_cuts_the_same_levels() {
    let held = set_up(1);
    let rows = [
        Row { name: "engraving round a square", kind: engraving, tool: CamTool::fresh_engraver() },
        Row { name: "slot round a square", kind: slot_round, tool: CamTool::fresh_end_mill() },
        Row { name: "slot wider than its cutter", kind: slot_wide, tool: CamTool::fresh_end_mill() },
        Row { name: "flat area", kind: flats, tool: CamTool::fresh_end_mill() },
        Row { name: "facing", kind: facing, tool: CamTool::fresh_end_mill() },
    ];
    for row in &rows {
        let lifted = cut(&held, row, Between::Lift);
        let down = cut(&held, row, Between::StayDown);
        assert!(lifted.levels.len() > 1, "{}: one level only, {:?}", row.name, lifted.levels);
        assert!(
            down.rises < lifted.rises,
            "{}: staying down it rises {} times, lifted {}",
            row.name,
            down.rises,
            lifted.rises
        );
        assert_eq!(down.levels, lifted.levels, "{}: the levels cut differ", row.name);
    }
}
