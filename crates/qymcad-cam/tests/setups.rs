//! THE SETUPS AND OPERATIONS OF THE SECTION: the stock of a setup is the box of its parts grown exactly by its margins
//! and its zero stands at the place asked on its top, for any parts and every place; every refusal of a setup and of
//! an operation is met where its check says, and nothing changes; a section of version 2 reads with its parts
//! unmeasured, and a setup of such a part is refused until it is brought in again; a section of version 3 reads as it
//! was written.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Brought, bring_of, brought, chain, span};

use std::sync::Arc;

use proptest::prelude::*;
use qymcad_cam::{
    Bring, CamOp, CamRefusal, CamTool, ContourRecord, CopyHeld, CopyPick, CurveRun, CurvesFrom, CurvesTaken,
    DrillRecord, EngraveRecord, HoleEndKept, HoleTaken, HolesTaken, KitBytes, KitCopy, Made, Margins, MarginsAsked,
    OperationChangeAsk, OperationDraft, OperationKind, PartCopyId, PartExtent, PocketRecord, RecordOp, ReimportAsk,
    RemoveAsk, ResourceText, Setup, SetupAsk, SetupChangeAsk, SetupId, SetupKit, SetupSide, SketchSource, Stock,
    ToolChangeAsk, ToolOrigin, TopCorner, ZeroAt, apply, check, read_section, write_section,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::SideName;
use qymcad_home::ResourceId;
use qymcad_math::{Angle, Bits128, Frame3, Length, Point2, Point3, Span3, Vec3, tol};
use qymcad_toolpath::{InputRefusal, TwistDrillSize};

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
        let over = extents.iter().copied().reduce(Span3::union).expect("one box at least");
        let asked = MarginsAsked { side: Length::mm(side), top: Length::mm(top) };
        let margins = Margins::new(asked).expect("margins in range");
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
                ZeroAt::TopCorner(TopCorner::FrontLeft) => s.min.flat(),
                ZeroAt::TopCorner(TopCorner::FrontRight) => Point2 { x: s.max.x, y: s.min.y },
                ZeroAt::TopCorner(TopCorner::BackLeft) => Point2 { x: s.min.x, y: s.max.y },
                ZeroAt::TopCorner(TopCorner::BackRight) => s.max.flat(),
                ZeroAt::TopCentre => Point2 { x: f64::midpoint(s.min.x, s.max.x), y: f64::midpoint(s.min.y, s.max.y) },
            };
            let off = laid.zero.flat().distance(at);
            prop_assert!(off <= tol::SAME_POINT.mm, "{zero:?}: {:?}", laid.zero);
            prop_assert!((laid.zero.z - s.max.z).abs() <= tol::SAME_POINT.mm, "the zero is off the top");
        }
    }
}

/// The rows of the records refused in themselves, on the part `one` of `setup`: a contour with no step down, a pocket
/// round a loop that does not close or that crosses its outline, a pocket of no stepover or of one past the radius
/// of its cutter.
fn record_rows(setup: SetupId, one: PartCopyId) -> Vec<Row> {
    let mill = CamTool::fresh_end_mill();
    let add_with = |tool: &CamTool, kind| {
        CamOp::Record(RecordOp::AddOperation(Box::new(OperationDraft { setup, name: None, tool: tool.clone(), kind })))
    };
    let add = |kind| add_with(&mill, kind);
    let drill = CamTool::fresh_drill(Length::mm(3.0));
    let stepless = ContourRecord { step_down: Length::mm(0.0), ..ContourRecord::of(vec![chain(one, 4)], &mill) };
    let with_loop = |inner: CurvesTaken| {
        let mut curves = chain(one, 4);
        curves.runs.extend(inner.runs);
        PocketRecord::of(curves, &mill)
    };
    let open_island = with_loop(chain(one, 3));
    let stepover_zero = PocketRecord { stepover: Length::mm(0.0), ..PocketRecord::of(chain(one, 4), &mill) };
    let stepover_wide = PocketRecord { stepover: Length::mm(3.5), ..PocketRecord::of(chain(one, 4), &mill) };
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
                value: InputRefusal::StepoverPastRadius { stepover: Length::mm(3.5), radius: Length::mm(3.0) },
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

/// The curves of a line from (1, 1) to (8, 1) on the top of the part `one`, as an engraving takes them.
fn line_curves(one: PartCopyId) -> CurvesTaken {
    let line = Curve::Line(Segment2 { from: Point2 { x: 1.0, y: 1.0 }, to: Point2 { x: 8.0, y: 1.0 } });
    let source = SketchSource { sketch: ron::from_str("1").expect("an id"), picks: Vec::new(), print: Bits128::of(0) };
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, ..Frame3::WORLD };
    CurvesTaken { part: one, plane, runs: vec![CurveRun { curves: vec![line] }], from: CurvesFrom::Sketch(source) }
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
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(Setup::of(vec![one])))))
        .expect("a setup of one part");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mill = CamTool::fresh_end_mill();
    let contour = |c: CurvesTaken| OperationDraft {
        setup,
        name: None,
        tool: mill.clone(),
        kind: OperationKind::Contour(ContourRecord::of(vec![c], &mill)),
    };
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperation(Box::new(contour(chain(one, 4))))))
        .expect("a contour");
    let Made::Operation(operation) = cut.made else { panic!("an operation made") };
    let held = cut.section;
    let far_setup = SetupId::of_raw(99);
    let wide: Margins = ron::from_str("(side: (mm: 1001.0), top: (mm: 1.0))").expect("margins");
    let add = |setup| CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(setup)));
    let change = |id, setup| CamOp::Record(RecordOp::ChangeSetup(SetupChangeAsk { id, ask: SetupAsk::plain(setup) }));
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
                    setup,
                    name: None,
                    tool: mill.clone(),
                    kind: OperationKind::Pocket(PocketRecord::of(chain(one, 4), &mill)),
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
    let other = Bring { recipe: Bits128::of(2), copy: CopyHeld::Taken(Arc::from(vec![2u8])), ..bring_of(source, unit) };
    let again = apply(&held, &CamOp::Reimport(ReimportAsk { part: one, body: other })).expect("brought in again");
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

#[test]
fn a_section_of_version_two_reads_with_its_parts_unmeasured_and_a_setup_of_them_is_refused() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let text = String::from_utf8(write_section(&section).expect("written")).expect("text");
    // version 2 kept no extent, no setup and no operation
    let fields = ["extent", "setups", "next_setup", "operations", "next_operation", "tools", "next_tool"];
    let old = common::as_version(&text, &fields, 2);
    assert!(!old.contains("extent") && !old.contains("setups"), "{old}");
    let read = read_section(old.as_bytes()).expect("a section of version 2 reads");
    assert_eq!(read.part(parts[0]).map(|part| part.extent), Some(PartExtent::Unmeasured));
    assert_eq!(read.setups().count(), 0);
    assert_eq!(
        check(&read, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(Setup::of(parts.clone()))))),
        Some(CamRefusal::PartUnmeasured { part: parts[0] })
    );
}

/// What a cut of versions 3 and 4 held of its tool, written where that version wrote it.
#[derive(Clone, Copy)]
enum HeldTool {
    /// A cutter, written before the heights of a contour, a pocket or an engraving.
    Cutter(&'static str),
    /// A drill, written before the cycle of a drilling; the heights of a drilling hold no cutter.
    Drill(&'static str),
}

/// The curves of `curves` as a file kept them before it took curves: the first run the chain, its edges each with its
/// name, and the runs after it as islands.
struct OldLoops {
    /// The part, the plane and the edges of the chain, in its brackets.
    chain: String,
    /// The islands, in their brackets.
    islands: String,
}

/// A value as a file writes it, on one line.
fn ron_of<T: serde::Serialize>(value: &T) -> String {
    ron::to_string(value).expect("written")
}

/// The chain and the islands `curves` of a copy were kept as.
fn old_loops(curves: &CurvesTaken) -> OldLoops {
    let CurvesFrom::Copy(copy) = &curves.from else { panic!("curves of a sketch were kept by no chain") };
    let CopyPick::Edges(names) = &copy.picked else { panic!("a face picked was kept by no chain") };
    let mut names = names.iter();
    let mut loops = curves.runs.iter().map(|run| {
        let edges = run.curves.iter().map(|curve| {
            let name = names.next().expect("every edge of a copy has its name");
            format!("(name: {}, curve: {})", ron_of(name), ron_of(curve))
        });
        format!("edges: [{}]", edges.collect::<Vec<_>>().join(", "))
    });
    let edges = loops.next().expect("a chain");
    let chain = format!(
        "(part: {}, imports: {}, plane: {}, {edges})",
        ron_of(&curves.part),
        copy.imports,
        ron_of(&curves.plane)
    );
    OldLoops { chain, islands: format!("[{}]", loops.map(|one| format!("({one})")).collect::<Vec<_>>().join(", ")) }
}

/// THE TEXT `text` OF `section` WITH ITS CONTOURS AND POCKETS KEPT BY CHAINS AND ISLANDS, as files written before they
/// took curves: a contour of one chain by `chain`, of several by `chains`, a pocket by `outline` and `islands`.
fn with_chains(text: &str, section: &qymcad_cam::CamSection) -> String {
    let mut out = String::new();
    let mut rest = text;
    for entry in section.operations() {
        let opened = match &entry.op.kind {
            OperationKind::Contour(_) => "curves: Some([",
            OperationKind::Pocket(_) => "curves: (",
            OperationKind::Face(_) | OperationKind::Drill(_) | OperationKind::Engrave(_) => continue,
        };
        let of_kind = rest.find(if opened.ends_with('[') { "kind: Contour(" } else { "kind: Pocket(" });
        let kind = of_kind.expect("the operation is written");
        let at = kind + rest[kind..].find(opened).expect("its curves are written");
        // the bracket the field opens, closed where as many are closed as opened
        let from = at + "curves: ".len();
        let mut open = 0usize;
        let end = rest[from..].char_indices().find_map(|(place, sign)| {
            match sign {
                '(' | '[' | '{' => open += 1,
                ')' | ']' | '}' => open -= 1,
                _ => return None,
            }
            (open == 0).then_some(from + place + 1)
        });
        out.push_str(&rest[..at]);
        let loops: Vec<OldLoops> = entry.op.kind.curves().iter().map(old_loops).collect();
        let kept = match (&entry.op.kind, &loops[..]) {
            (OperationKind::Pocket(_), [one]) => format!("outline: {}, islands: {}", one.chain, one.islands),
            (_, [one]) => format!("chain: {}", one.chain),
            (_, many) => {
                let chains: Vec<&str> = many.iter().map(|one| one.chain.as_str()).collect();
                format!("chains: Some([{}])", chains.join(", "))
            }
        };
        out.push_str(&kept);
        rest = &rest[end.expect("the curves are closed")..];
    }
    out + rest
}

/// The text `text` of a section written now as versions 3 and 4 wrote it: no table of tools, every operation holding
/// the tool `held` names for it, in the order written.
fn as_version_four(text: &str, held: &[HeldTool], version: u32) -> String {
    let stripped = common::as_version(text, &["tools", "next_tool", "tool"], version);
    let mut out: Vec<String> = Vec::new();
    let mut next = held.iter();
    let mut pending: Option<HeldTool> = None;
    for line in stripped.lines() {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        // the record of an operation opens its fields after its kind: its tool is the next one named
        if trimmed.starts_with("kind: ") {
            pending = next.next().copied();
        }
        match pending {
            Some(HeldTool::Cutter(cutter)) if trimmed.starts_with("heights:") => {
                out.push(format!("{indent}cutter: {cutter},"));
                pending = None;
            }
            Some(HeldTool::Drill(drill)) if trimmed.starts_with("cycle:") => {
                out.push(format!("{indent}drill: {drill},"));
                pending = None;
            }
            Some(_) | None => {}
        }
        out.push(line.to_owned());
    }
    out.join("\n")
}

#[test]
fn a_section_of_versions_three_and_four_reads_with_its_cutters_folded_into_the_table_of_tools() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(Setup::of(parts.clone())))))
        .expect("a setup");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mill = CamTool::fresh_end_mill();
    let narrow = mill.with_diameter(Length::mm(4.0));
    // a drill of flutes of its own, 30 mm: a fresh one of 4 mm has 43
    let size =
        TwistDrillSize { diameter: Length::mm(4.0), tip_angle: Angle::degrees(118.0), flute_length: Length::mm(30.0) };
    let short = CamTool::drill(2, size, ToolOrigin::Typed);
    let drafts = [
        OperationDraft {
            setup,
            name: None,
            tool: mill.clone(),
            kind: OperationKind::Contour(ContourRecord::of(vec![chain(parts[0], 4)], &mill)),
        },
        OperationDraft {
            setup,
            name: None,
            tool: mill.clone(),
            kind: OperationKind::Contour(ContourRecord {
                side: qymcad_cam::ContourSide::Inside,
                ..ContourRecord::of(vec![chain(parts[0], 4)], &mill)
            }),
        },
        OperationDraft {
            setup,
            name: None,
            tool: narrow.clone(),
            kind: OperationKind::Pocket(PocketRecord::of(chain(parts[0], 4), &narrow)),
        },
        OperationDraft { setup, name: None, tool: short, kind: OperationKind::Drill(single_hole(parts[0])) },
        OperationDraft {
            setup,
            name: None,
            tool: CamTool::fresh_engraver(),
            kind: OperationKind::Engrave(EngraveRecord::of(line_curves(parts[0]))),
        },
    ];
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperations(drafts.to_vec()))).expect("three cuts");
    let text = String::from_utf8(write_section(&cut.section).expect("written")).expect("text");
    let six = "(number: 1, size: (diameter: (mm: 6.0), flutes: 2, flute_length: (mm: 22.0)))";
    let four = "(number: 1, size: (diameter: (mm: 4.0), flutes: 2, flute_length: (mm: 22.0)))";
    let drill =
        "(number: 2, size: (diameter: (mm: 4.0), tip_angle: (radians: 2.059488517353309), flute_length: (mm: 30.0)))";
    let engraver = "(number: 1, size: (diameter: (mm: 1.0), flutes: 2, flute_length: (mm: 3.0)))";
    let held = [
        HeldTool::Cutter(six),
        HeldTool::Cutter(six),
        HeldTool::Cutter(four),
        HeldTool::Drill(drill),
        HeldTool::Cutter(engraver),
    ];
    for version in [3, 4] {
        let old = as_version_four(&with_chains(&text, &cut.section), &held, version);
        assert!(old.contains(&format!("version: {version}")) && !old.contains("tools:"), "{old}");
        let read = read_section(old.as_bytes()).unwrap_or_else(|why| panic!("version {version}: {why:?}\n{old}"));
        // two cutters of one number and one size are one tool; the narrower, the drill and the engraver one each
        assert_eq!(read.tools().count(), 4, "version {version}: the cutters are not folded into four tools");
        let ops: Vec<_> = read.operations().map(|entry| entry.op.clone()).collect();
        assert_eq!(ops.len(), 5);
        // the cutters of 6, 4 and 1 mm all stand under T1, the drill alone under T2
        assert!(read.number_shared(ops[0].tool).is_some(), "version {version}: two cutters of T1 are not told of");
        assert_eq!(read.number_shared(ops[3].tool), None, "version {version}: the one tool of T2 is told of");
        assert_eq!(ops[0].tool, ops[1].tool, "the two contours of one cutter name two tools");
        assert_ne!(ops[0].tool, ops[2].tool, "the pocket of a narrower cutter names the tool of the contours");
        for (op, draft) in ops.iter().zip(&drafts) {
            let tool = read.tool(op.tool).expect("the tool of an operation held");
            assert!(tool.same(&draft.tool), "version {version}: {tool:?} is not {:?}", draft.tool);
            assert_eq!(tool.origin, ToolOrigin::Older { version });
            assert_eq!(op.kind, draft.kind, "version {version}: the operation changed on its way");
        }
        // written again as now and read back as it was
        let again = write_section(&read).expect("written again");
        assert_eq!(read_section(&again), Ok(read), "version {version}: read again otherwise");
    }
    // an operation naming a tool the table does not hold is no section
    let at = text.find("            tool: ").expect("an operation names its tool");
    let end = at + text[at..].find(',').expect("the end of the field");
    let dangling = format!("{}            tool: 77{}", &text[..at], &text[end..]);
    assert_eq!(read_section(dangling.as_bytes()), Err(CamRefusal::Unreadable));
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
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(Setup::of(parts.clone())))))
        .expect("a setup");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mill = CamTool::fresh_end_mill();
    let drill = CamTool::fresh_drill(Length::mm(3.0));
    let drafts = vec![
        OperationDraft {
            setup,
            name: None,
            tool: mill.clone(),
            kind: OperationKind::Contour(ContourRecord::of(vec![chain(parts[0], 4)], &mill)),
        },
        OperationDraft { setup, name: None, tool: drill.clone(), kind: OperationKind::Drill(single_hole(parts[0])) },
    ];
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperations(drafts))).expect("a contour and a drilling");
    let held = cut.section;
    assert_eq!(held.next_tool_number(), 3, "one past T2");
    let id_of = |tool: &CamTool| held.tools().find(|entry| entry.tool.same(tool)).map(|entry| entry.id);
    let mill_id = id_of(&mill).expect("the end mill in the table");
    let drill_id = id_of(&drill).expect("the drill in the table");
    let contour = held.operations().next().expect("the contour").id;
    let drilling = held.operations().nth(1).expect("the drilling").id;
    let far = qymcad_cam::CamToolId::of_raw(99);
    let change = |id, tool: CamTool| RecordOp::ChangeTool(ToolChangeAsk { id, tool });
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

#[test]
fn a_section_of_version_five_reads_with_each_setup_written_for_its_controller_and_no_machine() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let unbound =
        Setup { kit: SetupKit::Unbound { controller: ResourceId::declared("fanuc-0i") }, ..Setup::of(parts.clone()) };
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(unbound)))).expect("a setup");
    let text = String::from_utf8(write_section(&made.section).expect("written")).expect("text");
    // version 5 kept the id of the controller in the place of the kit
    // the side of a setup, one line `side: Top,` - not the side margin, a field of the margins
    let sideless = |text: &str| -> String {
        text.lines().filter(|line| line.trim() != "side: Top,").collect::<Vec<_>>().join("\n")
    };
    let stripped = common::as_version(&sideless(&text), &["kit"], 5);
    let old: String = stripped
        .lines()
        .flat_map(|line| {
            let controller = line.trim_start().starts_with("zero:").then(|| {
                let indent = &line[..line.len() - line.trim_start().len()];
                format!("{indent}controller: \"fanuc-0i\",")
            });
            controller.into_iter().chain(std::iter::once(line.to_owned()))
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(!old.contains("kit:") && old.contains("controller: \"fanuc-0i\""), "GUARD: written as version 5:\n{old}");
    let read = read_section(old.as_bytes()).expect("a section of version 5 reads");
    assert_eq!(read, made.section, "the setup of version 5 is not the same setup of no machine");
    // a file of version 6 kept no side: its setups are cut from the top
    let six = common::as_version(&sideless(&text), &[], 6);
    assert!(!six.contains("side: Top"), "GUARD: written as version 6:\n{six}");
    assert_eq!(read_section(six.as_bytes()), Ok(made.section), "a setup of version 6 is not cut from the top");
}

/// The texts of the files of a copy: the machine and its controller.
#[derive(Clone, Copy)]
struct KitTexts {
    /// The machine.
    machine: &'static str,
    /// The controller.
    controller: &'static str,
}

/// The bytes of a copy of the machine and of its controller of `texts`.
fn kit_bytes(texts: KitTexts) -> KitBytes {
    let KitTexts { machine, controller } = texts;
    let text = |id: &str, bytes: &str| ResourceText {
        id: ResourceId::new(id).expect("an id"),
        bytes: Arc::from(bytes.as_bytes()),
    };
    KitBytes { machine: text("my-router", machine), controller: text("grbl", controller) }
}

/// The names of the side files `names`, as written.
fn names_of(names: &[SideName]) -> Vec<String> {
    names.iter().map(|name| name.as_str().to_owned()).collect()
}

#[test]
fn the_copy_of_the_machine_of_a_setup_is_taken_again_only_when_its_bytes_differ_and_its_files_go_with_it() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit]);
    let ask = |copy| SetupAsk { setup: Setup::of(parts.clone()), copy };
    let made = apply(
        &section,
        &CamOp::Record(RecordOp::AddSetup(ask(Some(kit_bytes(KitTexts { machine: "m1", controller: "c1" }))))),
    )
    .expect("made");
    let Made::Setup(id) = made.made else { panic!("a setup made") };
    let rev =
        |n: u32| vec![format!("setup-{}-{n}-machine.ron", id.raw()), format!("setup-{}-{n}-controller.ron", id.raw())];
    let put: Vec<SideName> = made.change.put.iter().map(|put| put.name.clone()).collect();
    assert_eq!(names_of(&put), rev(1), "the first copy is not put as its two files");
    let held = made.section.setup(id).expect("the setup").clone();
    let SetupKit::Copied(copy) = held.kit.clone() else { panic!("the setup keeps no copy: {:?}", held.kit) };
    assert_eq!((copy.machine.as_str(), copy.controller.as_str(), copy.rev), ("my-router", "grbl", 1));
    let change = |ask: SetupAsk| CamOp::Record(RecordOp::ChangeSetup(SetupChangeAsk { id, ask }));
    // the same bytes and nothing else: no change
    let same = SetupAsk { setup: held.clone(), copy: Some(kit_bytes(KitTexts { machine: "m1", controller: "c1" })) };
    assert_eq!(check(&made.section, &change(same)), Some(CamRefusal::SetupUnchanged { setup: id }));
    // the same bytes with a margin changed: the copy stays, no file put or dropped
    let wide = Margins::new(MarginsAsked { side: Length::mm(5.0), top: Length::mm(1.0) }).expect("margins");
    let widened = SetupAsk {
        setup: Setup { stock: Stock::AroundParts(wide), ..held.clone() },
        copy: Some(kit_bytes(KitTexts { machine: "m1", controller: "c1" })),
    };
    let kept = apply(&made.section, &change(widened)).expect("widened");
    assert!(kept.change.put.is_empty() && kept.change.drop.is_empty(), "the same copy touched its files");
    assert_eq!(kept.section.setup(id).map(|setup| setup.kit.clone()), Some(held.kit.clone()));
    // other bytes: taken once more, the files before dropped
    let other = apply(&kept.section, &change(ask(Some(kit_bytes(KitTexts { machine: "m2", controller: "c1" })))))
        .expect("another copy");
    let put: Vec<SideName> = other.change.put.iter().map(|put| put.name.clone()).collect();
    assert_eq!((names_of(&put), names_of(&other.change.drop)), (rev(2), rev(1)), "the copy is not taken again");
    // no machine: the files of the copy dropped
    let plain = apply(&other.section, &change(ask(None))).expect("no machine");
    assert_eq!(names_of(&plain.change.drop), rev(2), "the files of the copy stayed with no machine");
    assert!(matches!(plain.section.setup(id).map(|setup| &setup.kit), Some(SetupKit::Unbound { .. })));
    // the setup taken out takes the files of its copy
    let removed = apply(&other.section, &CamOp::Record(RecordOp::RemoveSetup(id))).expect("removed");
    assert_eq!(names_of(&removed.change.drop), rev(2), "the setup taken out left its files");
    // a copy of no bytes, a copy named the setup does not keep
    let empty =
        SetupAsk { setup: Setup::of(parts.clone()), copy: Some(kit_bytes(KitTexts { machine: "", controller: "c1" })) };
    assert_eq!(check(&section, &CamOp::Record(RecordOp::AddSetup(empty))), Some(CamRefusal::KitEmpty));
    let no_controller =
        SetupAsk { setup: Setup::of(parts.clone()), copy: Some(kit_bytes(KitTexts { machine: "m1", controller: "" })) };
    assert_eq!(check(&section, &CamOp::Record(RecordOp::AddSetup(no_controller))), Some(CamRefusal::KitEmpty));
    let SetupKit::Copied(stranger) = other.section.setup(id).map(|setup| setup.kit.clone()).expect("held") else {
        panic!("a copy held")
    };
    let foreign =
        SetupAsk { setup: Setup { kit: SetupKit::Copied(KitCopy { rev: 7, ..stranger }), ..held }, copy: None };
    assert_eq!(check(&made.section, &change(foreign)), Some(CamRefusal::KitNotHeld));
}

#[test]
fn a_setup_from_the_bottom_stands_its_zero_on_the_bottom_of_the_stock_turned_over() {
    let part = span(Point3::ORIGIN, Vec3 { x: 30.0, y: 20.0, z: 12.0 });
    let Brought { section, parts } = brought(&[part]);
    let mut faults = Vec::new();
    // the top margin grows the stock toward the spindle: over the top from the top, under the bottom from the bottom
    let margins = Margins::new(MarginsAsked { side: Length::mm(2.0), top: Length::mm(4.0) }).expect("margins");
    for side in SetupSide::ALL {
        let setup = Setup { stock: Stock::AroundParts(margins), side, ..Setup::of(parts.clone()) };
        let stock = section.measured(&setup).expect("it measures").stock;
        let toward = |toward_bottom: f64, toward_top: f64| match side {
            SetupSide::Top => toward_top,
            SetupSide::Bottom => toward_bottom,
        };
        let bottom = part.min.z - toward(4.0, 0.0);
        let top = part.max.z + toward(0.0, 4.0);
        if (stock.min.z - bottom).abs() > tol::SAME_POINT.mm || (stock.max.z - top).abs() > tol::SAME_POINT.mm {
            faults.push(format!("{side:?}: the stock {stock:?} is not grown toward the spindle"));
        }
    }
    for zero in ZeroAt::ALL {
        let top = Setup { zero, ..Setup::of(parts.clone()) };
        let bottom = Setup { side: SetupSide::Bottom, ..top.clone() };
        let up = section.measured(&top).expect("from the top");
        let down = section.measured(&bottom).expect("from the bottom");
        // the zero of the bottom is the zero of the top seen turned over about X: the same X, the Y mirrored across the
        // stock, on the bottom
        let stock = down.stock;
        let wanted = Point3 { x: up.zero.x, y: stock.min.y + stock.max.y - up.zero.y, z: stock.min.z };
        if down.zero.distance(wanted) > tol::SAME_POINT.mm {
            faults.push(format!("{zero:?}: from the bottom the zero stands at {:?}, not {wanted:?}", down.zero));
        }
        // the top of the part is the far side of the stock from below, the bottom the face toward the spindle
        let far = down.in_setup(Point3 { z: stock.max.z, ..down.zero });
        if far.z > -(stock.max.z - stock.min.z) + tol::SAME_POINT.mm || down.stock_top().abs() > tol::SAME_POINT.mm {
            faults.push(format!("{zero:?}: the setup's Z does not run up from the bottom: {far:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_section_kept_with_chains_and_islands_reads_into_curves_and_both_or_neither_is_refused() {
    let unit = span(Point3::ORIGIN, Vec3 { x: 10.0, y: 10.0, z: 10.0 });
    let Brought { section, parts } = brought(&[unit, unit]);
    let made = apply(&section, &CamOp::Record(RecordOp::AddSetup(SetupAsk::plain(Setup::of(parts.clone())))))
        .expect("a setup");
    let Made::Setup(setup) = made.made else { panic!("a setup made") };
    let mill = CamTool::fresh_end_mill();
    let draft = |kind| OperationDraft { setup, name: None, tool: mill.clone(), kind };
    // a pocket round an island of half its size in its middle
    let mut round = chain(parts[0], 4);
    let half = |p: Point2| Point2 { x: 5.0 + p.x / 2.0, y: 5.0 + p.y / 2.0 };
    let mut island = chain(parts[0], 4);
    for curve in &mut island.runs[0].curves {
        let Curve::Line(line) = curve else { panic!("the square is of lines") };
        *line = Segment2 { from: half(line.from), to: half(line.to) };
    }
    let CurvesFrom::Copy(names) = &mut round.from else { panic!("the curves of a copy") };
    let CopyPick::Edges(names) = &mut names.picked else { panic!("the edges of a copy") };
    names.extend_from_within(..);
    round.runs.extend(island.runs);
    let contour = |of: &[PartCopyId]| {
        OperationKind::Contour(ContourRecord::of(of.iter().map(|part| chain(*part, 4)).collect(), &mill))
    };
    let drafts = [
        draft(contour(&parts[..1])),
        draft(OperationKind::Pocket(PocketRecord::of(round, &mill))),
        draft(contour(&parts)),
    ];
    let cut = apply(&made.section, &CamOp::Record(RecordOp::AddOperations(drafts.to_vec()))).expect("three cuts");
    let text = String::from_utf8(write_section(&cut.section).expect("written")).expect("text");
    // a file of version 6 kept one chain a contour, of version 7 a list of them
    let old = with_chains(&text, &cut.section);
    for word in ["chain: (", "chains: Some([", "outline: (", "islands: [(edges: ["] {
        assert!(old.contains(word), "GUARD: no {word} in the old text:\n{old}");
    }
    assert!(!old.contains("runs:"), "GUARD: curves in the old text:\n{old}");
    assert_eq!(read_section(old.as_bytes()), Ok(cut.section.clone()), "the chains are not the curves they were");
    let unread = |text: &str, what: &str| {
        assert_eq!(read_section(text.as_bytes()), Err(CamRefusal::Unreadable), "{what} read");
    };
    unread(&old.replacen("chain: (", "chains: Some([]),\nchain: (", 1), "a contour of chains and a chain");
    unread(&old.replacen("chain: (", "curves: Some([]),\nchain: (", 1), "a contour of curves and a chain");
    unread(&common::as_version(&old, &["chain"], qymcad_cam::SECTION_VERSION), "a contour of nothing");
    unread(&text.replacen("curves: (", "islands: [(edges: [])],\ncurves: (", 1), "a pocket of curves and an island");
}
