//! THE SETUPS AND OPERATIONS OF THE SECTION: the stock of a setup is the box of its parts grown exactly by its margins
//! and its zero stands at the place asked on its top, for any parts and every place; every refusal of a setup and of
//! an operation is met where its check says, and nothing changes; a section of version 2 reads with its parts
//! unmeasured, and a setup of such a part is refused until it is brought in again; a section of version 3 reads as it
//! was written.

mod common;

use std::sync::Arc;

use proptest::prelude::*;
use qymcad_cam::{
    Bring, CamOp, CamOperation, CamRefusal, CamSection, ChainEdge, ChainTaken, ContourRecord, CopyHeld, CurveRun,
    CurvesTaken, DrillRecord, EngraveRecord, HoleEndKept, HoleTaken, HolesTaken, ImportAsk, IslandTaken, Made, Margins,
    MarginsAsked, OperationChangeAsk, OperationKind, PartCopyId, PartExtent, PartSource, PocketRecord, RecordOp,
    ReimportAsk, RemoveAsk, Setup, SetupChangeAsk, SetupId, SketchSource, Stock, TopCorner, ZeroAt, apply, check,
    read_section,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::{BodyRef, BodySlot, IdAlloc, Name, NameId};
use qymcad_math::{Bits128, Frame3, Length, Placement, Point2, Point3, Span3, Vec3, tol};
use qymcad_toolpath::InputRefusal;

/// A section with parts brought in, and their ids in the order brought.
struct Brought {
    section: CamSection,
    parts: Vec<PartCopyId>,
}

/// A section of `extents.len()` parts brought in, each reaching as its box.
fn brought(extents: &[Span3]) -> Brought {
    let mut ids = IdAlloc::past(1, None);
    let component = ids.fresh();
    let bodies = extents
        .iter()
        .map(|extent| {
            bring_of(
                PartSource { component, body: BodyRef { node: ids.fresh(), slot: BodySlot { index: 0 } } },
                *extent,
            )
        })
        .collect();
    let applied = apply(&CamSection::default(), &CamOp::Import(ImportAsk { bodies })).expect("brought in");
    let Made::Parts(parts) = applied.made else { panic!("parts brought in") };
    Brought { section: applied.section, parts }
}

/// The body of `source` brought in, reaching as `extent`, its copy one byte.
fn bring_of(source: PartSource, extent: Span3) -> Bring {
    Bring {
        source,
        name: Name::Given(String::from("Part")),
        recipe: Bits128::of(1),
        copy: CopyHeld::Taken(Arc::from(vec![1u8])),
        placed: Placement::IDENTITY,
        extent,
    }
}

/// A box of a corner and a size.
fn span(corner: Point3, size: Vec3) -> Span3 {
    Span3 { min: corner, max: Point3 { x: corner.x + size.x, y: corner.y + size.y, z: corner.z + size.z } }
}

fn point(range: std::ops::Range<f64>) -> impl Strategy<Value = Point3> {
    (range.clone(), range.clone(), range).prop_map(|(x, y, z)| Point3 { x, y, z })
}

proptest! {
    /// THE STOCK IS THE PARTS GROWN BY THE MARGINS: any boxes of parts, any margins in range, every place of the zero.
    #[test]
    fn the_stock_is_the_box_of_the_parts_grown_exactly_by_the_margins_and_the_zero_stands_where_asked(
        boxes in prop::collection::vec((point(-500.0..500.0), point(0.1..300.0).prop_map(|p| Vec3 { x: p.x, y: p.y, z: p.z })), 1..4),
        side in 0.0f64..1000.0,
        top in 0.0f64..1000.0,
    ) {
        let extents: Vec<Span3> = boxes.iter().map(|(corner, size)| span(*corner, *size)).collect();
        let Brought { section, parts } = brought(&extents);
        let over = extents.iter().copied().reduce(Span3::union).expect("one box at least");
        let margins = Margins::new(MarginsAsked { side: Length::mm(side), top: Length::mm(top) }).expect("margins in range");
        for zero in ZeroAt::ALL {
            let setup = Setup { stock: Stock::AroundParts(margins), zero, ..Setup::of(parts.clone()) };
            let laid = section.measured(&setup).expect("measured");
            let wanted = Span3 {
                min: Point3 { x: over.min.x - side, y: over.min.y - side, z: over.min.z },
                max: Point3 { x: over.max.x + side, y: over.max.y + side, z: over.max.z + top },
            };
            prop_assert_eq!(laid.stock, wanted);
            let s = laid.stock;
            let at = match zero {
                ZeroAt::TopCorner(TopCorner::FrontLeft) => Point2 { x: s.min.x, y: s.min.y },
                ZeroAt::TopCorner(TopCorner::FrontRight) => Point2 { x: s.max.x, y: s.min.y },
                ZeroAt::TopCorner(TopCorner::BackLeft) => Point2 { x: s.min.x, y: s.max.y },
                ZeroAt::TopCorner(TopCorner::BackRight) => Point2 { x: s.max.x, y: s.max.y },
                ZeroAt::TopCentre => Point2 { x: f64::midpoint(s.min.x, s.max.x), y: f64::midpoint(s.min.y, s.max.y) },
            };
            let off = Point2 { x: laid.zero.x, y: laid.zero.y }.distance(at);
            prop_assert!(off <= tol::SAME_POINT.mm, "{zero:?}: {:?}", laid.zero);
            prop_assert!((laid.zero.z - s.max.z).abs() <= tol::SAME_POINT.mm, "the zero is off the top");
        }
    }
}

/// A closed square chain on `part`, or three sides of it.
fn chain(part: PartCopyId, sides: usize) -> ChainTaken {
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 20.0, y: 0.0 },
        Point2 { x: 20.0, y: 20.0 },
        Point2 { x: 0.0, y: 20.0 },
    ];
    let edges = (0..sides)
        .map(|k| ChainEdge {
            name: ron::from_str::<NameId>(&format!("(hash: {k})")).expect("a name"),
            curve: Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] }),
        })
        .collect();
    ChainTaken { part, imports: 1, plane: Frame3::WORLD, edges }
}

/// The rows of the records refused in themselves, on the part `one` of `setup`: a contour with no step down, a pocket
/// round an island that does not close or stands out of its outline, a pocket of no stepover or of one past the radius
/// of its cutter.
fn record_rows(setup: SetupId, one: PartCopyId) -> Vec<Row> {
    let add = |kind| CamOp::Record(RecordOp::AddOperation(CamOperation { setup, name: None, kind }));
    let stepless = ContourRecord { step_down: Length::mm(0.0), ..ContourRecord::of(chain(one, 4)) };
    let open_island = PocketRecord::of(chain(one, 4), vec![IslandTaken { edges: chain(one, 3).edges }]);
    let stepover_zero = PocketRecord { stepover: Length::mm(0.0), ..PocketRecord::of(chain(one, 4), Vec::new()) };
    let stepover_wide = PocketRecord { stepover: Length::mm(3.5), ..PocketRecord::of(chain(one, 4), Vec::new()) };
    // the square of the outline moved 30 along X: it lies out of the outline
    let shift = qymcad_math::Vec2 { x: 30.0, y: 0.0 };
    let moved = chain(one, 4).edges.into_iter().map(|edge| {
        let Curve::Line(line) = edge.curve else { panic!("the square is of lines") };
        ChainEdge { curve: Curve::Line(Segment2 { from: line.from + shift, to: line.to + shift }), ..edge }
    });
    let island_out = PocketRecord::of(chain(one, 4), vec![IslandTaken { edges: moved.collect() }]);
    vec![
        Row {
            op: add(OperationKind::Contour(stepless)),
            refused: CamRefusal::Value { value: InputRefusal::StepDownNotPositive { step: Length::mm(0.0) } },
        },
        Row { op: add(OperationKind::Pocket(open_island)), refused: CamRefusal::ChainNotClosed },
        Row {
            op: add(OperationKind::Pocket(stepover_zero)),
            refused: CamRefusal::Value { value: InputRefusal::StepoverNotPositive { stepover: Length::mm(0.0) } },
        },
        Row {
            op: add(OperationKind::Pocket(stepover_wide)),
            refused: CamRefusal::Value {
                value: InputRefusal::StepoverPastRadius { stepover: Length::mm(3.5), radius: Length::mm(3.0) },
            },
        },
        Row { op: add(OperationKind::Pocket(island_out)), refused: CamRefusal::IslandOutside },
        Row {
            op: add(OperationKind::Drill(no_holes(one))),
            refused: CamRefusal::Value { value: InputRefusal::NoHoles },
        },
        Row { op: add(OperationKind::Drill(two_diameters(one))), refused: CamRefusal::HolesOfTwoDiameters },
        Row { op: CamOp::Record(RecordOp::AddOperations(Vec::new())), refused: CamRefusal::NothingToAdd },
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
    };
    DrillRecord::of(HolesTaken { part: one, imports: 1, holes: vec![hole(3.0, 4.0), hole(7.0, 6.0)] })
        .expect("a drilling of holes")
}

/// An engraving on the part `one` of two sides of the square that do not meet.
fn broken_curves(one: PartCopyId) -> EngraveRecord {
    let sides = chain(one, 4).edges;
    let curves = vec![sides[0].curve.clone(), sides[2].curve.clone()];
    let sketch = ron::from_str("1").expect("an id");
    let source = SketchSource { sketch, picks: Vec::new(), print: Bits128::of(0) };
    EngraveRecord::of(CurvesTaken { part: one, plane: Frame3::WORLD, runs: vec![CurveRun { curves }], source })
}

/// A drilling on the part `one` whose holes were all taken out of it, as a file could hold it.
fn no_holes(one: PartCopyId) -> DrillRecord {
    let mut record = two_diameters(one);
    record.holes.holes.clear();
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
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(Setup::of(vec![one])))).expect("a setup of one part");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let contour =
        |c: ChainTaken| CamOperation { setup, name: None, kind: OperationKind::Contour(ContourRecord::of(c)) };
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperation(contour(chain(one, 4))))).expect("a contour");
    let Made::Operation(operation) = cut.made else { panic!("an operation made") };
    let held = cut.section;
    let far_setup = SetupId::of_raw(99);
    let wide: Margins = ron::from_str("(side: (mm: 1001.0), top: (mm: 1.0))").expect("margins");
    let rows: Vec<Row> = vec![
        Row { op: CamOp::Record(RecordOp::AddSetup(Setup::of(Vec::new()))), refused: CamRefusal::NoParts },
        Row {
            op: CamOp::Record(RecordOp::AddSetup(Setup::of(vec![two, two]))),
            refused: CamRefusal::PartTwiceInSetup { part: two },
        },
        Row {
            op: CamOp::Record(RecordOp::AddSetup(Setup { stock: Stock::AroundParts(wide), ..Setup::of(vec![two]) })),
            refused: CamRefusal::MarginOutOfRange,
        },
        Row {
            op: CamOp::Record(RecordOp::AddSetup(Setup::of(vec![held.next()]))),
            refused: CamRefusal::NoSuchPart { part: held.next() },
        },
        Row {
            op: CamOp::Record(RecordOp::ChangeSetup(SetupChangeAsk { id: far_setup, setup: Setup::of(vec![one]) })),
            refused: CamRefusal::NoSuchSetup { setup: far_setup },
        },
        Row {
            op: CamOp::Record(RecordOp::ChangeSetup(SetupChangeAsk { id: setup, setup: Setup::of(vec![one]) })),
            refused: CamRefusal::SetupUnchanged { setup },
        },
        Row {
            op: CamOp::Record(RecordOp::ChangeSetup(SetupChangeAsk { id: setup, setup: Setup::of(vec![two]) })),
            refused: CamRefusal::PartCut { part: one, operation },
        },
        Row {
            op: CamOp::Record(RecordOp::RemoveSetup(far_setup)),
            refused: CamRefusal::NoSuchSetup { setup: far_setup },
        },
        Row { op: CamOp::Remove(RemoveAsk { part: one }), refused: CamRefusal::PartInSetup { part: one, setup } },
        Row {
            op: CamOp::Record(RecordOp::AddOperation(contour(chain(two, 4)))),
            refused: CamRefusal::PartNotInSetup { part: two, setup },
        },
        Row { op: CamOp::Record(RecordOp::AddOperation(contour(chain(one, 3)))), refused: CamRefusal::ChainNotClosed },
        Row {
            op: CamOp::Record(RecordOp::AddOperation(contour(ChainTaken { imports: 2, ..chain(one, 4) }))),
            refused: CamRefusal::ChainNotOfCopy,
        },
        Row {
            op: CamOp::Record(RecordOp::AddOperation(CamOperation { setup: far_setup, ..contour(chain(one, 4)) })),
            refused: CamRefusal::NoSuchSetup { setup: far_setup },
        },
        Row {
            op: CamOp::Record(RecordOp::ChangeOperation(OperationChangeAsk {
                id: operation,
                op: contour(chain(one, 4)),
            })),
            refused: CamRefusal::OperationUnchanged { operation },
        },
        Row {
            op: CamOp::Record(RecordOp::ChangeOperation(OperationChangeAsk {
                id: operation,
                op: CamOperation {
                    setup,
                    name: None,
                    kind: OperationKind::Pocket(PocketRecord::of(chain(one, 4), Vec::new())),
                },
            })),
            refused: CamRefusal::KindChanged { operation },
        },
    ];
    for Row { op, refused } in rows.into_iter().chain(record_rows(setup, one)) {
        assert_eq!(check(&held, &op), Some(refused), "{op:?}");
        assert_eq!(apply(&held, &op).map(|applied| applied.section), Err(refused), "{op:?}");
    }
    // the part brought in again: the operation kept on its old copy stays readable, a new one there is refused
    let source = held.part(one).expect("the part").source;
    let other = Bring { recipe: Bits128::of(2), copy: CopyHeld::Taken(Arc::from(vec![2u8])), ..bring_of(source, unit) };
    let again = apply(&held, &CamOp::Reimport(ReimportAsk { part: one, body: other })).expect("brought in again");
    assert!(again.section.whole(), "an operation stale since its part came in again is no section");
    assert_eq!(
        check(&again.section, &CamOp::Record(RecordOp::AddOperation(contour(chain(one, 4))))),
        Some(CamRefusal::ChainNotOfCopy),
        "a new operation on a copy no longer held"
    );
    // the setup removed takes its operations with it, and then its part goes out
    let gone = apply(&held, &CamOp::Record(RecordOp::RemoveSetup(setup))).expect("the setup removed");
    assert_eq!(gone.section.operations().count(), 0, "the operations of a removed setup stay");
    assert!(apply(&gone.section, &CamOp::Remove(RemoveAsk { part: one })).is_ok(), "a part of no setup goes out");
}

#[test]
fn a_section_of_version_two_reads_with_its_parts_unmeasured_and_a_setup_of_them_is_refused() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let text = String::from_utf8(qymcad_cam::write_section(&section).expect("written")).expect("text");
    // version 2 kept no extent, no setup and no operation
    let old = common::as_version(&text, &["extent", "setups", "next_setup", "operations", "next_operation"], 2);
    assert!(!old.contains("extent") && !old.contains("setups"), "{old}");
    let read = read_section(old.as_bytes()).expect("a section of version 2 reads");
    assert_eq!(read.part(parts[0]).map(|part| part.extent), Some(PartExtent::Unmeasured));
    assert_eq!(read.setups().count(), 0);
    assert_eq!(
        check(&read, &CamOp::Record(RecordOp::AddSetup(Setup::of(parts.clone())))),
        Some(CamRefusal::PartUnmeasured { part: parts[0] })
    );
}

#[test]
fn a_section_of_version_three_with_its_operations_reads_as_it_was_written() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(Setup::of(parts.clone())))).expect("a setup");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let kind = OperationKind::Contour(ContourRecord::of(chain(parts[0], 4)));
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperation(CamOperation { setup, name: None, kind })))
        .expect("a contour");
    let text = String::from_utf8(qymcad_cam::write_section(&cut.section).expect("written")).expect("text");
    // version 3 kept what version 4 keeps of a section with no kind of operation version 4 added
    let old = common::as_version(&text, &[], 3);
    assert!(old.contains("version: 3"), "{old}");
    assert_eq!(read_section(old.as_bytes()), Ok(cut.section));
}
