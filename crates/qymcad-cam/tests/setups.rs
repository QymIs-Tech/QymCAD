//! THE SETUPS AND OPERATIONS OF THE SECTION: the stock of a setup is the box of its parts grown exactly by its margins
//! and its zero stands at the place asked on its top, for any parts and every place; every refusal of a setup and of
//! an operation is met where its check says, and nothing changes.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, bring_of, brought, chain, span};

use std::sync::Arc;

use proptest::prelude::*;
use qymcad_cam::{
    Along, BoxPoint, Bring, CamOp, CamRefusal, CamTool, ContourRecord, CopyHeld, CurveRun, CurvesFrom, CurvesTaken,
    DrillRecord, EngraveRecord, FaceRecord, HoleEndKept, HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, Made,
    Margins, MarginsAsked, OperationChangeAsk, OperationDraft, OperationKind, PartCopyId, PocketRecord, RecordOp,
    ReimportAsk, RemoveAsk, Setup, SetupAsk, SetupChangeAsk, SetupId, SketchSource, Stock, ToolChangeAsk, ZeroAt,
    apply, check, read_section, write_section,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Bits128, Frame3, Length, Point3, Span3, Vec3, tol};
use qymcad_toolpath::{Coolant, CutterShape, InputRefusal, RoundTipSize};

fn point(range: std::ops::Range<f64>) -> impl Strategy<Value = Point3> {
    (range.clone(), range.clone(), range).prop_map(|(x, y, z)| Point3 { x, y, z })
}

proptest! {
    /// THE STOCK IS THE PARTS GROWN BY THE MARGINS: any boxes of parts, any margins in range, every place of the zero.
    #[test]
    fn the_stock_is_the_box_of_the_parts_grown_exactly_by_the_margins_and_the_zero_stands_where_asked(
        boxes in prop::collection::vec(
            (point(-500.0..500.0), point(0.1..300.0).prop_map(|p| Vec3 { x: p.x, y: p.y, z: p.z })),
            1..4,
        ),
        side in 0.0f64..1000.0,
        top in 0.0f64..1000.0,
    ) {
        let extents: Vec<Span3> = boxes.iter().map(|(corner, size)| span(*corner, *size)).collect();
        let Brought { section, parts } = brought(&extents);
        // where they were laid on the table: a part over another stands beside it
        let laid = section.parts().map(|entry| entry.part.extent);
        let over = laid.reduce(Span3::union).expect("one box at least");
        let asked = MarginsAsked { side: Length::mm(side), top: Length::mm(top), bottom: Length::mm(0.0) };
        let margins = Margins::new(asked).expect("margins in range");
        for point in BoxPoint::all() {
            let zero = ZeroAt::Stock(point);
            let setup = Setup { stock: Stock::AroundParts(margins), zero, ..Setup::of(parts.clone()) };
            let laid = section.measured(&setup).expect("measured");
            let wanted = Span3 {
                min: Point3 { x: over.min.x - side, y: over.min.y - side, z: over.min.z },
                max: Point3 { x: over.max.x + side, y: over.max.y + side, z: over.max.z + top },
            };
            let s = common::stock_of(laid);
            let off = s.corners_off(wanted);
            prop_assert!(off <= tol::SAME_POINT.mm, "{s:?} is not {wanted:?}");
            // each place along each axis: the least side, the middle, the most side of the stock
            let along = |place: Along, least: f64, most: f64| match place {
                Along::Least => least,
                Along::Middle => f64::midpoint(least, most),
                Along::Most => most,
            };
            let at = Point3 {
                x: along(point.x, s.min.x, s.max.x),
                y: along(point.y, s.min.y, s.max.y),
                z: along(point.z, s.min.z, s.max.z),
            };
            let off = laid.zero.distance(at);
            prop_assert!(off <= tol::SAME_POINT.mm, "{zero:?}: {:?}", laid.zero);
        }
    }
}

/// The rows of the records refused in themselves, on the part `one` of `setup`: a contour with no step down, a pocket
/// round a loop that does not close or that crosses its outline, a pocket of no stepover or of one past the radius
/// of its cutter, a cutter that does not cut what is asked.
fn record_rows(setup: SetupId, one: PartCopyId) -> Vec<Row> {
    let mill = CamTool::fresh_end_mill();
    let add_with = |tool: &CamTool, kind| {
        CamOp::Record(RecordOp::AddOperation(Box::new(OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup,
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            tool: tool.clone(),
            kind,
        })))
    };
    let add = |kind| add_with(&mill, kind);
    let drill = CamTool::fresh_drill(Length::mm(3.0));
    let mut ball = CamTool::fresh_end_mill();
    let six = RoundTipSize { diameter: Length::mm(6.0), flutes: 2, flute_length: Length::mm(20.0) };
    ball.record.shape = CutterShape::BallEnd(six);
    let stepless = ContourRecord { step_down: Length::mm(0.0), ..ContourRecord::of(vec![chain(one, 4)], &mill) };
    let with_loop = |inner: CurvesTaken| {
        let mut curves = chain(one, 4);
        curves.runs.extend(inner.runs);
        PocketRecord::of(vec![curves], &mill)
    };
    let open_island = with_loop(chain(one, 3));
    let stepover_zero = PocketRecord { stepover: Length::mm(0.0), ..PocketRecord::of(vec![chain(one, 4)], &mill) };
    let stepover_wide = PocketRecord { stepover: Length::mm(3.5), ..PocketRecord::of(vec![chain(one, 4)], &mill) };
    // the square of the outline moved half its side along X and Y: the two cross
    let shift = qymcad_math::Vec2 { x: 10.0, y: 10.0 };
    let mut moved = chain(one, 4);
    for curve in moved.runs.iter_mut().flat_map(|run| &mut run.curves) {
        let Curve::Line(line) = curve else { panic!("the square is of lines") };
        *line = Segment2 { from: line.from + shift, to: line.to + shift };
    }
    let crossed = with_loop(moved);
    vec![
        Row {
            op: add(OperationKind::Contour(stepless)),
            refused: CamRefusal::Value { value: InputRefusal::StepDownNotPositive { step: Length::mm(0.0) } },
        },
        Row { op: add(OperationKind::Contour(ContourRecord::of(Vec::new(), &mill))), refused: CamRefusal::NoChain },
        Row { op: add(OperationKind::Pocket(open_island)), refused: CamRefusal::ChainNotClosed },
        Row {
            op: add(OperationKind::Pocket(stepover_zero)),
            refused: CamRefusal::Value { value: InputRefusal::StepoverNotPositive { stepover: Length::mm(0.0) } },
        },
        Row {
            op: add(OperationKind::Pocket(stepover_wide)),
            refused: CamRefusal::Value {
                value: InputRefusal::StepoverPastRing { stepover: Length::mm(3.5), most: Length::mm(3.0) },
            },
        },
        Row { op: add(OperationKind::Pocket(crossed)), refused: CamRefusal::LoopsCross },
        Row {
            op: add_with(&drill, OperationKind::Drill(no_holes(one))),
            refused: CamRefusal::Value { value: InputRefusal::NoHoles },
        },
        Row {
            op: add_with(&drill, OperationKind::Drill(two_diameters(one))),
            refused: CamRefusal::HolesOfTwoDiameters,
        },
        // a contour cut by a drill, a drilling by an end mill
        Row {
            op: add_with(&drill, OperationKind::Contour(ContourRecord::of(vec![chain(one, 4)], &mill))),
            refused: CamRefusal::ToolNotFit,
        },
        Row { op: add(OperationKind::Drill(two_diameters(one))), refused: CamRefusal::ToolNotFit },
        // a floor cut by a ball
        Row {
            op: add_with(&ball, OperationKind::Pocket(PocketRecord::of(vec![chain(one, 4)], &ball))),
            refused: CamRefusal::ToolNotFit,
        },
        Row {
            op: add_with(&ball, OperationKind::Face(FaceRecord::of(qymcad_cam::FaceTo::Plane(chain(one, 4)), &ball))),
            refused: CamRefusal::ToolNotFit,
        },
        Row { op: CamOp::Record(RecordOp::AddRows(Vec::new())), refused: CamRefusal::NothingToAdd },
        Row { op: add(OperationKind::Engrave(broken_curves(one))), refused: CamRefusal::CurvesBroken },
    ]
}

/// A drilling of two holes of 4 and 6 mm on the part `one`.
fn two_diameters(one: PartCopyId) -> DrillRecord {
    let hole = |x: f64, diameter: f64| HoleTaken {
        faces: Vec::new(),
        top: Point3 { x, y: 5.0, z: 10.0 },
        down: qymcad_math::Unit3::Z.reversed(),
        diameter: Length::mm(diameter),
        depth: Length::mm(5.0),
        end: HoleEndKept::Through,
        mouth: HoleMouthKept::Plain,
    };
    DrillRecord::of(HolesTaken {
        part: one,
        holes: vec![hole(3.0, 4.0), hole(7.0, 6.0)],
        from: HolesFrom::Copy { imports: 1 },
    })
    .expect("a drilling of holes")
}

/// An engraving on the part `one` of two sides of the square that do not meet.
fn broken_curves(one: PartCopyId) -> EngraveRecord {
    let mut curves = chain(one, 4).runs.remove(0).curves;
    curves.truncate(3);
    curves.remove(1);
    let sketch = ron::from_str("1").expect("an id");
    let source = SketchSource { sketch, picks: Vec::new(), print: Bits128::of(0) };
    EngraveRecord::of(CurvesTaken {
        part: one,
        plane: Frame3::WORLD,
        runs: vec![CurveRun { curves }],
        from: CurvesFrom::Sketch(source),
    })
}

/// A drilling on the part `one` whose holes were all taken out of it, as a file could hold it.
fn no_holes(one: PartCopyId) -> DrillRecord {
    let mut record = two_diameters(one);
    record.holes.holes.clear();
    record
}

/// A drilling of one hole of 4 at (3, 5) on the part `one`.
fn single_hole(one: PartCopyId) -> DrillRecord {
    let mut record = two_diameters(one);
    record.holes.holes.truncate(1);
    record
}

/// One row of the table of refusals: an operation and what it meets.
struct Row {
    op: CamOp,
    refused: CamRefusal,
}

#[test]
fn every_refusal_of_a_setup_and_an_operation_is_met_where_its_check_says_and_changes_nothing() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit, unit]);
    let one = parts[0];
    let two = parts[1];
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(vec![one]))))))
        .expect("a setup of one part");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mill = CamTool::fresh_end_mill();
    let contour = |c: CurvesTaken| OperationDraft {
        zero: qymcad_cam::OpZero::AsSetup,
        copies: qymcad_cam::OpCopies::One,
        setup,
        name: None,
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        tool: mill.clone(),
        kind: OperationKind::Contour(ContourRecord::of(vec![c], &mill)),
    };
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperation(Box::new(contour(chain(one, 4))))))
        .expect("a contour");
    let Made::Operation(operation) = cut.made else { panic!("an operation made") };
    let held = cut.section;
    let far_setup = SetupId::of_raw(99);
    let wide: Margins = ron::from_str("(side: (mm: 1001.0), top: (mm: 1.0))").expect("margins");
    let add = |setup| CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(setup))));
    let change = |id, setup| CamOp::Record(RecordOp::ChangeSetup(Box::new(SetupChangeAsk { id, setup })));
    let rows: Vec<Row> = vec![
        Row { op: add(Setup::of(Vec::new())), refused: CamRefusal::NoParts },
        Row { op: add(Setup::of(vec![two, two])), refused: CamRefusal::PartTwiceInSetup { part: two } },
        Row {
            op: add(Setup { stock: Stock::AroundParts(wide), ..Setup::of(vec![two]) }),
            refused: CamRefusal::MarginOutOfRange,
        },
        Row { op: add(Setup::of(vec![held.next()])), refused: CamRefusal::NoSuchPart { part: held.next() } },
        Row { op: change(far_setup, Setup::of(vec![one])), refused: CamRefusal::NoSuchSetup { setup: far_setup } },
        Row { op: change(setup, Setup::of(vec![one])), refused: CamRefusal::SetupUnchanged { setup } },
        Row { op: change(setup, Setup::of(vec![two])), refused: CamRefusal::PartCut { part: one, operation } },
        Row {
            op: CamOp::Record(RecordOp::RemoveSetup(far_setup)),
            refused: CamRefusal::NoSuchSetup { setup: far_setup },
        },
        Row { op: CamOp::Remove(RemoveAsk { part: one }), refused: CamRefusal::PartInSetup { part: one, setup } },
        Row {
            op: CamOp::Record(RecordOp::AddOperation(Box::new(contour(chain(two, 4))))),
            refused: CamRefusal::PartNotInSetup { part: two, setup },
        },
        Row {
            op: CamOp::Record(RecordOp::AddOperation(Box::new(contour(chain(one, 3))))),
            refused: CamRefusal::ChainNotClosed,
        },
        Row {
            op: CamOp::Record(RecordOp::AddOperation(Box::new(contour(chain(one, 4).as_of(2))))),
            refused: CamRefusal::ChainNotOfCopy,
        },
        Row {
            op: CamOp::Record(RecordOp::AddOperation(Box::new(OperationDraft {
                setup: far_setup,
                ..contour(chain(one, 4))
            }))),
            refused: CamRefusal::NoSuchSetup { setup: far_setup },
        },
        Row {
            op: CamOp::Record(RecordOp::ChangeOperation(Box::new(OperationChangeAsk {
                id: operation,
                op: contour(chain(one, 4)),
            }))),
            refused: CamRefusal::OperationUnchanged { operation },
        },
        Row {
            op: CamOp::Record(RecordOp::ChangeOperation(Box::new(OperationChangeAsk {
                id: operation,
                op: OperationDraft {
                    kind: OperationKind::Pocket(PocketRecord::of(vec![chain(one, 4)], &mill)),
                    ..contour(chain(one, 4))
                },
            }))),
            refused: CamRefusal::KindChanged { operation },
        },
    ];
    for Row { op, refused } in rows.into_iter().chain(record_rows(setup, one)) {
        assert_eq!(check(&held, &op), Some(refused), "{op:?}");
        assert_eq!(apply(&held, &op).map(|applied| applied.section), Err(refused), "{op:?}");
    }
    // the part brought in again: the operation kept on its old copy stays readable, a new one there is refused
    let source = held.part(one).expect("the part").source;
    let copy = CopyHeld::Taken(qymcad_doc::SideFile::new(Arc::from(vec![2u8])));
    let other = Bring { recipe: Bits128::of(2), copy, ..bring_of(source, unit) };
    let again =
        apply(&held, &CamOp::Reimport(Box::new(ReimportAsk { part: one, body: other }))).expect("brought in again");
    assert!(again.section.whole(), "an operation stale since its part came in again is no section");
    assert_eq!(
        check(&again.section, &CamOp::Record(RecordOp::AddOperation(Box::new(contour(chain(one, 4)))))),
        Some(CamRefusal::ChainNotOfCopy),
        "a new operation on a copy no longer held"
    );
    // the setup removed takes its operations with it, and then its part goes out
    let gone = apply(&held, &CamOp::Record(RecordOp::RemoveSetup(setup))).expect("the setup removed");
    assert_eq!(gone.section.operations().count(), 0, "the operations of a removed setup stay");
    assert!(apply(&gone.section, &CamOp::Remove(RemoveAsk { part: one })).is_ok(), "a part of no setup goes out");
}

/// The draft of an operation of `kind` in `setup` cutting with `tool`, nothing else asked of it.
fn draft_in(setup: SetupId, tool: CamTool, kind: OperationKind) -> OperationDraft {
    OperationDraft {
        zero: qymcad_cam::OpZero::AsSetup,
        copies: qymcad_cam::OpCopies::One,
        setup,
        name: None,
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        tool,
        kind,
    }
}

#[test]
fn an_operation_naming_a_tool_the_table_does_not_hold_is_no_section() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(parts.clone()))))))
        .expect("a setup");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mill = CamTool::fresh_end_mill();
    let contour = OperationKind::Contour(ContourRecord::of(vec![chain(parts[0], 4)], &mill));
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperation(Box::new(draft_in(setup, mill, contour)))))
        .expect("a contour");
    let text = String::from_utf8(write_section(&cut.section).expect("written")).expect("text");
    assert_eq!(read_section(text.as_bytes()), Ok(cut.section), "GUARD: the section reads as written");
    // an operation naming a tool the table does not hold is no section
    let at = text.find("            tool: ").expect("an operation names its tool");
    let end = at + text[at..].find(',').expect("the end of the field");
    let dangling = format!("{}            tool: 77{}", &text[..at], &text[end..]);
    assert_eq!(read_section(dangling.as_bytes()), Err(CamRefusal::Unreadable));
}

#[test]
fn a_table_of_two_cutters_of_one_number_is_no_section() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(parts.clone()))))))
        .expect("a setup");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mut section = made.section;
    for tool in [CamTool::fresh_end_mill(), CamTool::fresh_end_mill().with_diameter(Length::mm(3.0))] {
        let tool = section.numbered(&tool);
        let contour = OperationKind::Contour(ContourRecord::of(vec![chain(parts[0], 4)], &tool));
        let ask = CamOp::Record(RecordOp::AddOperation(Box::new(draft_in(setup, tool, contour))));
        section = apply(&section, &ask).expect("a contour").section;
    }
    let text = String::from_utf8(write_section(&section).expect("written")).expect("text");
    assert_eq!(read_section(text.as_bytes()), Ok(section), "GUARD: the section reads as written");
    assert_eq!(text.matches("number: 2,").count(), 1, "GUARD: the number of the second cutter stands once");
    let twice = text.replace("number: 2,", "number: 1,");
    assert_eq!(read_section(twice.as_bytes()), Err(CamRefusal::Unreadable));
}

/// One change of the table of tools and what it meets.
struct ToolRow {
    op: RecordOp,
    refused: CamRefusal,
}

#[test]
fn a_tool_of_the_table_is_changed_for_every_operation_naming_it_and_taken_out_only_once_none_names_it() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(Box::new(SetupAsk::plain(Setup::of(parts.clone()))))))
        .expect("a setup");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mill = CamTool::fresh_end_mill();
    let drill = CamTool::fresh_drill(Length::mm(3.0));
    let drafts = vec![
        OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup,
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            tool: mill.clone(),
            kind: OperationKind::Contour(ContourRecord::of(vec![chain(parts[0], 4)], &mill)),
        },
        OperationDraft {
            zero: qymcad_cam::OpZero::AsSetup,
            copies: qymcad_cam::OpCopies::One,
            setup,
            name: None,
            coolant: Coolant::Off,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            tool: drill.clone(),
            kind: OperationKind::Drill(single_hole(parts[0])),
        },
    ];
    let cut = apply(
        &made.section,
        &CamOp::Record(RecordOp::AddRows(drafts.into_iter().map(qymcad_cam::RowDraft::from).collect())),
    )
    .expect("a contour and a drilling");
    let held = cut.section;
    assert_eq!(held.next_tool_number(), 3, "one past T2");
    let id_of = |tool: &CamTool| held.tools().find(|entry| entry.tool.same(tool)).map(|entry| entry.id);
    let mill_id = id_of(&mill).expect("the end mill in the table");
    let drill_id = id_of(&drill).expect("the drill in the table");
    let contour = held.operations().next().expect("the contour").id;
    let drilling = held.operations().nth(1).expect("the drilling").id;
    let far = qymcad_cam::CamToolId::of_raw(99);
    let change = |id, tool: CamTool| RecordOp::ChangeTool(Box::new(ToolChangeAsk { id, tool }));
    let rows = [
        ToolRow { op: RecordOp::RemoveTool(far), refused: CamRefusal::NoSuchTool { tool: far } },
        ToolRow {
            op: RecordOp::RemoveTool(mill_id),
            refused: CamRefusal::ToolInUse { tool: mill_id, operation: contour },
        },
        ToolRow { op: change(far, mill.clone()), refused: CamRefusal::NoSuchTool { tool: far } },
        ToolRow { op: change(mill_id, mill.clone()), refused: CamRefusal::ToolUnchanged { tool: mill_id } },
        // the contour cut by a drill, the hole of 4 by a drill of 6
        ToolRow {
            op: change(mill_id, CamTool { number: mill.number, ..CamTool::fresh_drill(Length::mm(3.5)) }),
            refused: CamRefusal::ToolNotFit,
        },
        // the number of the drill, which stands in one pocket of the magazine
        ToolRow {
            op: change(mill_id, CamTool { number: drill.number, ..mill.clone() }),
            refused: CamRefusal::NumberHeld { number: drill.number },
        },
        ToolRow {
            op: change(drill_id, CamTool::fresh_drill(Length::mm(6.0))),
            refused: CamRefusal::DrillWiderThanHole { drill: Length::mm(6.0), hole: Length::mm(4.0) },
        },
        ToolRow {
            op: change(mill_id, mill.with_diameter(Length::mm(0.0))),
            refused: CamRefusal::Value { value: InputRefusal::DiameterNotPositive { diameter: Length::mm(0.0) } },
        },
    ];
    for ToolRow { op, refused } in rows {
        let op = CamOp::Record(op);
        assert_eq!(check(&held, &op), Some(refused), "{op:?}");
        assert_eq!(apply(&held, &op).map(|applied| applied.section), Err(refused), "{op:?}");
    }
    // a narrower end mill: its id kept, the contour cutting with it
    let narrow = mill.with_diameter(Length::mm(4.0));
    let changed = apply(&held, &CamOp::Record(change(mill_id, narrow.clone()))).expect("the end mill changed");
    assert_eq!(changed.made, Made::Tool(mill_id));
    assert_eq!(changed.section.tool(mill_id), Some(&narrow), "the tool is not changed in its place");
    assert_eq!(changed.section.operation(contour).map(|op| op.tool), Some(mill_id), "the contour names another tool");
    assert!(changed.section.whole(), "the section changed is no section");
    // the drilling taken out: its drill, named by no operation, may not change to no tool nor to the end mill
    let removed = apply(&held, &CamOp::Record(RecordOp::RemoveRows(vec![drilling]))).expect("the drilling removed");
    let unnumbered = CamOp::Record(change(drill_id, CamTool { number: 0, ..drill.clone() }));
    let refused = Some(CamRefusal::Value { value: InputRefusal::ToolNumberZero });
    assert_eq!(check(&removed.section, &unnumbered), refused, "a tool of no number");
    let twice = CamOp::Record(change(drill_id, mill.clone()));
    assert_eq!(check(&removed.section, &twice), Some(CamRefusal::ToolTwice { tool: drill_id, held: mill_id }));
    // and goes out
    let out = apply(&removed.section, &CamOp::Record(RecordOp::RemoveTool(drill_id))).expect("the drill taken out");
    assert_eq!(out.section.tools().count(), 1, "the drill stays in the table");
    assert!(out.section.whole(), "the section without the drill is no section");
}
