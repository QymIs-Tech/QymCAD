//! THE WAY THE SPINDLE TURNS DECIDES THE WAY ROUND A CUT GOES: a contour round a square, a pocket in it, a flat area
//! and a facing cut one way - over both directions, a counter-clockwise spindle cuts climbing as a clockwise one cuts
//! conventionally, move for move, and the other way round from a clockwise one climbing.
//!
//! Reported behaviour: the spindle turned clockwise in every operation, with no field to turn it the other way.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Cut, SetUp, chain, flat, on_top, set_up, turned_by};
use qymcad_cam::{
    CamTool, ContourRecord, CurvesTaken, FaceRecord, FaceTo, FlatsRecord, OperationKind, PathOf, PathWork,
    PocketRecord, SetupSide,
};
use qymcad_math::{Frame3, Point3};
use qymcad_toolpath::{Direction, FaceRows, Move, SpindleTurn};

/// A cut of the table: its name and the operation cut `direction`.
struct Row {
    name: &'static str,
    kind: fn(&SetUp, Direction) -> OperationKind,
}

fn contour(held: &SetUp, direction: Direction) -> OperationKind {
    let record = ContourRecord::of(vec![on_top(held)], &CamTool::fresh_end_mill());
    OperationKind::Contour(ContourRecord { direction, ..record })
}

fn pocket(held: &SetUp, direction: Direction) -> OperationKind {
    let record = PocketRecord::of(vec![on_top(held)], &CamTool::fresh_end_mill());
    OperationKind::Pocket(PocketRecord { direction, ..record })
}

fn flats(held: &SetUp, direction: Direction) -> OperationKind {
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 8.0 }, ..Frame3::WORLD };
    let area = flat(CurvesTaken { plane, ..chain(held.parts[0], 4) });
    let record = FlatsRecord::of(vec![area], &CamTool::fresh_end_mill());
    OperationKind::Flats(FlatsRecord { direction, ..record })
}

fn facing(held: &SetUp, direction: Direction) -> OperationKind {
    let record = FaceRecord::of(FaceTo::Plane(on_top(held)), &CamTool::fresh_end_mill());
    OperationKind::Face(FaceRecord { rows: FaceRows::OneWay(direction), ..record })
}

/// The moves of `row` cut `direction` with the spindle turning `turn`.
fn moves(held: &SetUp, row: &Row, ask: Ask) -> Vec<Move> {
    let kind = (row.kind)(held, ask.direction);
    let tool = CamTool::fresh_end_mill();
    let path: PathOf = turned_by(held, Cut { side: SetupSide::Top, kind: &kind, tool: &tool }, ask.turn)
        .unwrap_or_else(|why| panic!("{}: {why:?}", row.name));
    let PathWork::Moves(toolpath) = path.work else { panic!("{}: a path of moves", row.name) };
    toolpath.moves().to_vec()
}

/// A direction and a turn asked together.
#[derive(Clone, Copy)]
struct Ask {
    direction: Direction,
    turn: SpindleTurn,
}

/// The other direction.
fn other(direction: Direction) -> Direction {
    match direction {
        Direction::Climb => Direction::Conventional,
        Direction::Conventional => Direction::Climb,
    }
}

#[test]
fn a_counter_clockwise_spindle_cuts_each_direction_as_a_clockwise_one_cuts_the_other() {
    let held = set_up(1);
    let rows = [
        Row { name: "contour", kind: contour },
        Row { name: "pocket", kind: pocket },
        Row { name: "flat area", kind: flats },
        Row { name: "facing one way", kind: facing },
    ];
    for row in &rows {
        for direction in [Direction::Climb, Direction::Conventional] {
            let counter = moves(&held, row, Ask { direction, turn: SpindleTurn::CounterClockwise });
            let mirrored = moves(&held, row, Ask { direction: other(direction), turn: SpindleTurn::Clockwise });
            let plain = moves(&held, row, Ask { direction, turn: SpindleTurn::Clockwise });
            assert_eq!(counter, mirrored, "{} {direction:?}: not the clockwise path of the other direction", row.name);
            assert_ne!(counter, plain, "{} {direction:?}: the turn changes nothing", row.name);
        }
    }
}
