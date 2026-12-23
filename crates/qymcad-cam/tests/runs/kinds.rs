//! The operations of every kind a run of the section adds or changes, drawn from a few numbers: the chain of a part,
//! its size, a step and a copy, each made a record of its kind as a file could hold it.

use proptest::prelude::*;
use qymcad_cam::{
    BoreRecord, CamSection, CamTool, ContourRecord, CopyPick, CopyTaken, CurveRun, CurvesFrom, CurvesTaken,
    DrillBottom, DrillRecord, EngraveRecord, FaceRecord, FaceTo, FlatPasses, FlatTaken, FlatsRecord, HoleEndKept,
    HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, OpEntry, OpLead, OperationDraft, OperationKind, PartCopyId,
    PartPoint, PocketRecord, SketchPick, SketchSource, SlotRecord, ThreadKept, ThreadRecord,
};
use qymcad_curve2::{Closure, Curve, Segment2};
use qymcad_doc::NameId;
use qymcad_math::{Angle, Bits128, Frame3, Length, Point2, Point3, Unit3};
use qymcad_toolpath::{BoreClear, Coolant, Direction, InnerCorners};

use super::{ChainDraw, OperationDraw, closure_draw, common, pick, pick_setup};

/// The name of the edge `index` of a chain drawn.
fn edge_name(index: u8) -> NameId {
    ron::from_str(&format!("(hash: {index})")).expect("a name")
}

/// A square chain of `size` mm of the part `part`, from its `imports`-th copy; three sides of it when open.
fn square(chain: ChainDraw, part: PartCopyId) -> CurvesTaken {
    let size = f64::from(chain.size) + 1.0;
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: size, y: 0.0 },
        Point2 { x: size, y: size },
        Point2 { x: 0.0, y: size },
    ];
    let taken = match chain.closure {
        Closure::Open => 3,
        Closure::Closed => 4,
    };
    let curves = (0..taken).map(|k| Curve::Line(Segment2 { from: corners[k], to: corners[(k + 1) % 4] })).collect();
    let edges = (0..taken).map(|k| edge_name(u8::try_from(k).unwrap_or(0))).collect();
    let from = CurvesFrom::Copy(CopyTaken { imports: u32::from(chain.imports), picked: CopyPick::Edges(edges) });
    CurvesTaken { part, plane: Frame3::WORLD, runs: vec![CurveRun { curves }], from }
}

/// The kind of an operation drawn.
#[derive(Clone, Copy, Debug)]
pub(super) enum KindDraw {
    /// A contour along the chain.
    Contour,
    /// A pocket inside the chain round one island, closed or not.
    Pocket(Closure),
    /// The chain as two flat areas: the floor of a recess of its shape, and one with nothing over it.
    Flats,
    /// A facing down to the chain.
    Face,
    /// A drilling of a hole at each corner of the chain; none where the chain is open.
    Drill,
    /// An engraving along the chain, its curves broken where the chain is open and its last side is put first.
    Engrave,
    Slot,
    /// A boring of the holes of a drilling, the whole hole or its wall, climb or conventional.
    Bore,
    /// A thread milling of the holes of a drilling, of the thread they are drilled for or none.
    Thread,
}

pub(super) fn kind_draw() -> impl Strategy<Value = KindDraw> {
    prop_oneof![
        Just(KindDraw::Contour),
        closure_draw().prop_map(KindDraw::Pocket),
        Just(KindDraw::Face),
        Just(KindDraw::Flats),
        Just(KindDraw::Drill),
        Just(KindDraw::Engrave),
        Just(KindDraw::Slot),
        Just(KindDraw::Bore),
        Just(KindDraw::Thread),
    ]
}

/// A way down of every sort in its turn, now and then one the toolpath does not take.
fn entry_drawn(step: u8) -> OpEntry {
    let slope = Angle::degrees(f64::from(step));
    match step % 4 {
        0 => OpEntry::default(),
        1 => OpEntry::Plunge,
        2 => OpEntry::Ramp { slope },
        _ => OpEntry::Helix { radius: Length::mm(f64::from(step) / 4.0), slope },
    }
}

/// The coolant a step draws: off, a flood or a mist in turn.
fn coolant_drawn(step: u8) -> Coolant {
    match step % 3 {
        0 => Coolant::Off,
        1 => Coolant::Flood,
        _ => Coolant::Mist,
    }
}

/// The turn of the spindle a step draws: clockwise at an even step, counter-clockwise at an odd one.
fn turn_drawn(step: u8) -> qymcad_toolpath::SpindleTurn {
    if step.is_multiple_of(2) {
        qymcad_toolpath::SpindleTurn::Clockwise
    } else {
        qymcad_toolpath::SpindleTurn::CounterClockwise
    }
}

/// The operation of a draw: its tool the fresh one of its kind - a drill along a wall, an end mill down a hole, where
/// the step drawn is a multiple of four, as a file could hold it - in a size the step draws.
pub(super) fn operation_of(section: &CamSection, draw: OperationDraw) -> OperationDraft {
    let part = pick(section, draw.part);
    let step_down = Length::mm(f64::from(draw.step) / 2.0);
    let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(f64::from(draw.step) + 2.0));
    let drill = CamTool::fresh_drill(Length::mm(f64::from(draw.step) + 1.0));
    let unfit = draw.step.is_multiple_of(4);
    let draft = |tool, kind| OperationDraft {
        zero: qymcad_cam::OpZero::AsSetup,
        copies: qymcad_cam::OpCopies::One,
        setup: pick_setup(section, draw.setup),
        name: None,
        coolant: coolant_drawn(draw.step),
        turn: turn_drawn(draw.step),
        tool,
        kind,
    };
    match draw.kind {
        KindDraw::Contour => {
            let layer = Length::mm(f64::from(draw.step) / 8.0);
            let record = ContourRecord {
                step_down,
                stock_to_leave: layer,
                finish: (draw.step % 2 == 1).then_some(layer),
                overcut: layer,
                lead_in: OpLead::Straight { length: layer },
                entry: entry_drawn(draw.step),
                start: (draw.step % 2 == 1).then_some(PartPoint { part, at: Point3::ORIGIN }),
                corners: if draw.step.is_multiple_of(3) { InnerCorners::Relieved } else { InnerCorners::Rounded },
                ..ContourRecord::of(vec![square(draw.chain, part)], &mill)
            };
            draft(if unfit { drill } else { mill }, OperationKind::Contour(record))
        }
        KindDraw::Pocket(closure) => {
            let island = square(ChainDraw { size: draw.chain.size / 2, closure, ..draw.chain }, part);
            let mut curves = square(draw.chain, part);
            curves.runs.extend(island.runs);
            let entry = entry_drawn(draw.step);
            let finish = (draw.step % 2 == 1).then_some(Length::mm(0.2));
            let record = PocketRecord { step_down, finish, entry, ..PocketRecord::of(vec![curves], &mill) };
            draft(mill, OperationKind::Pocket(record))
        }
        KindDraw::Flats => {
            let passes = if unfit { FlatPasses::Last } else { FlatPasses::FromTop };
            let strays = Length::mm(f64::from(draw.step) / 100.0);
            let curves = square(draw.chain, part);
            let flats = vec![FlatTaken { over: curves.runs.clone(), curves: curves.clone() }, common::flat(curves)];
            let record = FlatsRecord { step_down, strays, passes, ..FlatsRecord::of(flats, &mill) };
            draft(mill, OperationKind::Flats(record))
        }
        KindDraw::Face => {
            let run_out = Length::mm(f64::from(draw.step));
            let record =
                FaceRecord { step_down, run_out, ..FaceRecord::of(FaceTo::Plane(square(draw.chain, part)), &mill) };
            draft(mill, OperationKind::Face(record))
        }
        KindDraw::Drill => {
            let record = drilling_drawn(draw, part);
            draft(if unfit { mill } else { drill }, OperationKind::Drill(record))
        }
        KindDraw::Bore => {
            let mut record = BoreRecord::of(corner_holes(draw, part), &mill).expect("a boring of the corners");
            record.clear = if unfit { BoreClear::Wall } else { BoreClear::Whole };
            record.direction = if draw.step % 2 == 1 { Direction::Conventional } else { Direction::Climb };
            record.finish = draw.step.is_multiple_of(3).then_some(Length::mm(0.2));
            draft(mill, OperationKind::Bore(record))
        }
        KindDraw::Thread => {
            let hole = Length::mm(f64::from(draw.step) + 1.0);
            draft(CamTool::fresh_thread_mill(hole), OperationKind::Thread(thread_drawn(draw, part)))
        }
        KindDraw::Slot => {
            let overcut = Length::mm(f64::from(draw.step) / 8.0);
            let entry = entry_drawn(draw.step);
            let width = (draw.step % 2 == 1).then_some(Length::mm(8.0));
            let record = SlotRecord::of(square(draw.chain, part), &mill);
            let record = SlotRecord { step_down, overcut, width, entry, ..record };
            draft(if unfit { drill } else { mill }, OperationKind::Slot(record))
        }
        KindDraw::Engrave => {
            let mut curves = square(draw.chain, part).runs.remove(0).curves;
            // an open chain drawn: its last side put first, a gap between it and the next
            if draw.chain.closure == Closure::Open {
                curves.rotate_right(1);
            }
            let sketch = ron::from_str("1").expect("an id");
            let source = SketchSource { sketch, picks: Vec::new(), print: Bits128::of(0) };
            let from = CurvesFrom::Sketch(source);
            let taken = CurvesTaken { part, plane: Frame3::WORLD, runs: vec![CurveRun { curves }], from };
            draft(
                CamTool::fresh_engraver(),
                OperationKind::Engrave(EngraveRecord { step_down, ..EngraveRecord::of(taken) }),
            )
        }
    }
}

/// A thread milling of [`corner_holes`] in holes a millimetre wider than the step drawn.
fn thread_drawn(draw: OperationDraw, part: PartCopyId) -> ThreadRecord {
    // a hole drilled for no thread of the table is threaded M8 all the same, as a size typed
    let thread = ThreadKept::for_hole(Length::mm(f64::from(draw.step) + 1.0)).unwrap_or(ThreadKept {
        nominal: Length::mm(8.0),
        pitch: Length::mm(1.25),
        hand: qymcad_curve2::thread::Hand::Left,
        side: qymcad_curve2::thread::ThreadSide::Internal,
    });
    let mut record = ThreadRecord::of(corner_holes(draw, part), thread).expect("a thread milling");
    record.passes = u32::from(draw.step % 3) + 1;
    record.length = (draw.step % 2 == 1).then_some(Length::mm(3.0));
    record
}

/// A drilling of [`corner_holes`]: its holes gone for an open chain, as a file could hold it; every fifth to a depth.
fn drilling_drawn(draw: OperationDraw, part: PartCopyId) -> DrillRecord {
    let mut record = DrillRecord::of(corner_holes(draw, part)).expect("a drilling of the corners");
    if draw.chain.closure == Closure::Open {
        record.holes.holes.clear();
    }
    if draw.step % 5 == 4 {
        record.heights.bottom = DrillBottom::Depth { depth: Length::mm(3.0) };
    }
    record
}

/// A hole at each corner of the chain of `draw` on `part`, its diameter one more than the step, 5 mm deep, through.
fn corner_holes(draw: OperationDraw, part: PartCopyId) -> HolesTaken {
    let corners = square(draw.chain, part).runs.remove(0).curves;
    let holes = corners
        .iter()
        .zip(0u8..)
        .map(|(side, place)| HoleTaken {
            faces: vec![edge_name(place)],
            top: Point3 { x: side.at(0.0).x, y: side.at(0.0).y, z: 0.0 },
            down: Unit3::Z.reversed(),
            diameter: Length::mm(f64::from(draw.step) + 1.0),
            depth: Length::mm(5.0),
            end: HoleEndKept::Through,
            mouth: HoleMouthKept::Plain,
        })
        .collect();
    // every fourth drawn as places of a sketch: a lone point and the sketch whole picked
    let from = if draw.step % 4 == 2 {
        let sketch = ron::from_str("1").expect("an id");
        let picks = vec![SketchPick::Point(ron::from_str("2").expect("an id")), SketchPick::Sketch(sketch)];
        HolesFrom::Sketch(SketchSource { sketch, picks, print: Bits128::of(u128::from(draw.step)) })
    } else {
        HolesFrom::Copy { imports: u32::from(draw.chain.imports) }
    };
    HolesTaken { part, holes, from }
}
