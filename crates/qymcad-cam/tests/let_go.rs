//! WHICH OPERATION LETS GO OF A PIECE another is cut in after it: a loop run through the whole stock with no tab, by a
//! contour or a slot, whatever the operation cut inside it; nothing lets go of a piece held by its tabs, by stock under
//! the cut, by the order of the plan, or standing outside the loop.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{SetUp, brought, chain, span};

use qymcad_cam::{
    AskedAt, CamOp, CamTool, ContourRecord, ContourSide, CurveRun, CurvesTaken, CutLoose, DrillRecord, EngraveRecord,
    FaceRecord, FlatsRecord, HeightAt, HeightFrom, HoleEndKept, HoleMouthKept, HoleTaken, HolesFrom, HolesTaken, Made,
    OpTabs, OperationDraft, OperationId, OperationKind, PartCopyId, PocketRecord, RecordOp, RowUse, RowsUseAsk, Setup,
    SetupAsk, SlotRecord, apply, read_section, write_section,
};
use qymcad_curve2::{Curve, Segment2};
use qymcad_math::{Length, Point2, Point3, Unit3, Vec3};
use qymcad_toolpath::Coolant;

/// The height of the part.
const HEIGHT: f64 = 10.0;

/// A part 20 by 20 in the stock 20 wider on each side, on its setup; its chain lies on its underside.
fn plate() -> SetUp {
    let size = Vec3 { x: 20.0, y: 20.0, z: HEIGHT };
    let held = brought(&[span(Point3::ORIGIN, size)]);
    let ask = SetupAsk::plain(Setup::of(held.parts.clone()));
    let applied = apply(&held.section, &CamOp::Record(RecordOp::AddSetup(Box::new(ask)))).expect("a setup");
    let Made::Setup(setup) = applied.made else { panic!("a setup made") };
    SetUp { section: applied.section, parts: held.parts, setups: vec![setup] }
}

/// A square of the side 4 with its low corner at `low`.
fn square(part: PartCopyId, low: f64) -> CurvesTaken {
    let corner = |x: f64, y: f64| Point2 { x: low + x, y: low + y };
    let c = [corner(0.0, 0.0), corner(4.0, 0.0), corner(4.0, 4.0), corner(0.0, 4.0)];
    let curves = (0..4).map(|k| Curve::Line(Segment2 { from: c[k], to: c[(k + 1) % 4] })).collect();
    CurvesTaken { runs: vec![CurveRun { curves }], ..chain(part, 4) }
}

/// An operation of the kind `kind` of the one setup of `held`.
fn draft(held: &SetUp, tool: &CamTool, kind: OperationKind) -> OperationDraft {
    OperationDraft {
        zero: qymcad_cam::OpZero::AsSetup,
        copies: qymcad_cam::OpCopies::One,
        setup: held.setups[0],
        name: None,
        coolant: Coolant::Off,
        turn: qymcad_toolpath::SpindleTurn::Clockwise,
        tool: tool.clone(),
        kind,
    }
}

/// How high a bottom stands over the underside of the part.
fn over(up: f64) -> HeightAt {
    HeightAt { from: HeightFrom::Chain, offset: Length::mm(up) }
}

/// Every kind of operation cut at the place `low` of the part, by its name.
fn every_kind_at(held: &SetUp, low: f64) -> Vec<OperationDraft> {
    let mill = CamTool::fresh_end_mill();
    let small = mill.with_diameter(Length::mm(1.0));
    let drill = CamTool::fresh_drill(Length::mm(3.0));
    let part = held.parts[0];
    let hole = HoleTaken {
        faces: Vec::new(),
        top: Point3 { x: low + 2.0, y: low + 2.0, z: HEIGHT },
        down: Unit3::Z.reversed(),
        diameter: Length::mm(3.0),
        depth: Length::mm(HEIGHT),
        end: HoleEndKept::Through,
        mouth: HoleMouthKept::Plain,
    };
    let holes = HolesTaken { part, holes: vec![hole], from: HolesFrom::Copy { imports: 1 } };
    // they stop over the underside, so none of them lets go of another
    let mut contour = ContourRecord::of(vec![square(part, low)], &small);
    contour.heights.bottom = over(1.0);
    let mut slot = SlotRecord::of(square(part, low), &small);
    slot.heights.bottom = over(1.0);
    vec![
        draft(held, &small, OperationKind::Contour(contour)),
        draft(held, &small, OperationKind::Pocket(PocketRecord::of(vec![square(part, low)], &small))),
        draft(held, &small, OperationKind::Slot(slot)),
        draft(held, &small, OperationKind::Flats(FlatsRecord::of(vec![common::flat(square(part, low))], &small))),
        draft(held, &small, OperationKind::Engrave(EngraveRecord::of(square(part, low)))),
        draft(held, &drill, OperationKind::Drill(DrillRecord::of(holes).expect("a drilling"))),
    ]
}

/// The outline of the part cut round down to `up` over its underside, held by `tabs`.
fn outline(held: &SetUp, up: f64, tabs: Option<OpTabs>) -> OperationDraft {
    let mill = CamTool::fresh_end_mill();
    let mut record = ContourRecord::of(vec![chain(held.parts[0], 4)], &mill);
    record.heights.bottom = over(up);
    record.tabs = tabs;
    draft(held, &mill, OperationKind::Contour(record))
}

/// `op` put last in the plan of `held`.
fn put(held: &mut SetUp, op: &OperationDraft) -> OperationId {
    held.add_row(RecordOp::AddOperation(Box::new(op.clone())))
}

/// What lets go of a fresh operation `asked`.
fn fresh(held: &SetUp, asked: &OperationDraft) -> Option<OperationId> {
    held.section.lets_go_before(AskedAt { asked, id: None })
}

#[test]
fn a_loop_cut_through_with_no_tabs_lets_go_of_every_operation_inside_it_and_of_none_outside() {
    for slot in [Through::Contour, Through::Slot] {
        let mut held = plate();
        let mill = CamTool::fresh_end_mill();
        let cut = match slot {
            Through::Contour => outline(&held, 0.0, None),
            Through::Slot => {
                let mut record = SlotRecord::of(chain(held.parts[0], 4), &mill);
                record.heights.bottom = over(0.0);
                draft(&held, &mill, OperationKind::Slot(record))
            }
        };
        let id = put(&mut held, &cut);
        for asked in every_kind_at(&held, 8.0) {
            assert_eq!(fresh(&held, &asked), Some(id), "{slot:?}: inside, {:?}", asked.kind);
        }
        for asked in every_kind_at(&held, 24.0) {
            assert_eq!(fresh(&held, &asked), None, "{slot:?}: outside, {:?}", asked.kind);
        }
        // a facing is cut over the whole stock
        let face = OperationKind::Face(FaceRecord::of(qymcad_cam::FaceTo::Plane(chain(held.parts[0], 4)), &mill));
        assert_eq!(fresh(&held, &draft(&held, &mill, face)), Some(id), "{slot:?}: a facing");
        // a pocket of the whole of the piece clears inside the loop it stands on
        let whole = OperationKind::Pocket(PocketRecord::of(vec![chain(held.parts[0], 4)], &mill));
        assert_eq!(fresh(&held, &draft(&held, &mill, whole)), Some(id), "{slot:?}: a pocket of the whole piece");
        // lines of a sketch: from edge to edge of the piece, past it on both sides, and beside it
        let across = Reach { from: 0.0, to: 20.0 };
        let past = Reach { from: -15.0, to: 35.0 };
        for reach in [across, past, Reach { from: 24.0, to: 40.0 }] {
            let along = OperationKind::Slot(SlotRecord::of(line(held.parts[0], reach), &mill));
            let cut = (reach.from < 20.0).then_some(id);
            assert_eq!(fresh(&held, &draft(&held, &mill, along)), cut, "{slot:?}: a line {reach:?}");
        }
        // one pocket of this piece and of a region outside it, in either order
        let takings = [chain(held.parts[0], 4), square(held.parts[0], 24.0)];
        for curves in [takings.to_vec(), takings.iter().rev().cloned().collect()] {
            let both = OperationKind::Pocket(PocketRecord::of(curves, &mill));
            assert_eq!(fresh(&held, &draft(&held, &mill, both)), Some(id), "{slot:?}: a pocket of two takings");
        }
        // a second pass round the same loop cuts nothing inside it
        assert_eq!(fresh(&held, &outline(&held, 0.0, None)), None, "{slot:?}: the same loop again");
    }
}

/// What runs round the loop.
#[derive(Clone, Copy, Debug)]
enum Through {
    Contour,
    Slot,
}

#[test]
fn a_piece_held_by_tabs_by_the_stock_under_it_or_cut_before_the_loop_is_not_let_go() {
    for held_by in [outline(&plate(), 0.0, Some(OpTabs::DEFAULT)), outline(&plate(), 1.0, None)] {
        let mut held = plate();
        put(&mut held, &held_by);
        for asked in every_kind_at(&held, 8.0) {
            assert_eq!(fresh(&held, &asked), None, "{:?} after {:?}", asked.kind, held_by.kind);
        }
    }
    // the place of an operation in the plan: before the loop nothing is let go, after it everything, and a loop left
    // out of the work lets go of nothing
    let mut held = plate();
    let inside = every_kind_at(&held, 8.0);
    let before: Vec<OperationId> = inside.iter().map(|op| put(&mut held, op)).collect();
    let cut = outline(&held, 0.0, None);
    let cut = put(&mut held, &cut);
    let after: Vec<OperationId> = inside.iter().map(|op| put(&mut held, op)).collect();
    let seen = |held: &SetUp, ids: &[OperationId]| -> Vec<Option<OperationId>> {
        let asked = inside.iter().zip(ids).map(|(asked, id)| AskedAt { asked, id: Some(*id) });
        asked.map(|asked| held.section.lets_go_before(asked)).collect()
    };
    assert_eq!(seen(&held, &before), vec![None; inside.len()], "before the loop");
    assert_eq!(seen(&held, &after), vec![Some(cut); inside.len()], "after the loop");
    let left_out = RecordOp::UseRows(RowsUseAsk { rows: vec![cut], used: RowUse::Suppressed });
    held.section = apply(&held.section, &CamOp::Record(left_out)).expect("left out").section;
    assert_eq!(seen(&held, &after), vec![None; inside.len()], "a loop left out");
}

/// A POCKET OF SEVERAL TAKINGS SURVIVES A FILE, and one of a single taking is written as it was before a pocket took
/// several, so a build of that time reads it.
#[test]
fn a_pocket_of_several_takings_is_read_as_it_was_written_and_one_of_a_single_taking_says_nothing_more() {
    for lows in [vec![2.0], vec![2.0, 10.0], vec![2.0, 8.0, 14.0]] {
        let mut held = plate();
        let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(1.0));
        let curves = lows.iter().map(|low| square(held.parts[0], *low)).collect();
        let op = draft(&held, &mill, OperationKind::Pocket(PocketRecord::of(curves, &mill)));
        put(&mut held, &op);
        let bytes = write_section(&held.section).expect("written");
        assert_eq!(read_section(&bytes).expect("read"), held.section, "{lows:?}");
        let text = String::from_utf8(bytes).expect("text");
        assert_eq!(text.contains("also:"), lows.len() > 1, "{lows:?}");
    }
}

/// A LOOP THE CUTTER CLEARS WHOLE LEAVES NO PIECE: a hole milled by a contour inside it leaves one only when the hole
/// is wider than two cuts side by side, and a slot round a loop when the loop is wider than the cutter.
#[test]
fn a_hole_no_wider_than_two_cuts_is_cut_with_no_piece_left_in_it() {
    for (diameter, side) in [4.0, 8.0, 11.0, 4.0, 11.0].into_iter().zip([
        ContourSide::Inside,
        ContourSide::Inside,
        ContourSide::Inside,
        ContourSide::Outside,
        ContourSide::Outside,
    ]) {
        let mut held = plate();
        let mill = CamTool::fresh_end_mill().with_diameter(Length::mm(diameter));
        let mut record = ContourRecord::of(vec![chain(held.parts[0], 4)], &mill);
        record.heights.bottom = over(0.0);
        record.side = side;
        let cut = draft(&held, &mill, OperationKind::Contour(record));
        let id = put(&mut held, &cut);
        let left = side == ContourSide::Outside || 2.0 * diameter < 20.0;
        let face = OperationKind::Face(FaceRecord::of(qymcad_cam::FaceTo::Plane(chain(held.parts[0], 4)), &mill));
        let asked = draft(&held, &mill, face);
        assert_eq!(fresh(&held, &asked), left.then_some(id), "{side:?} by {diameter}");
    }
    // a slot round the loop wide enough to meet itself in the middle of the piece leaves nothing of it
    for (width, left) in [(None, true), (Some(12.0), true), (Some(21.0), false)] {
        let mut held = plate();
        let mill = CamTool::fresh_end_mill();
        let mut record = SlotRecord { width: width.map(Length::mm), ..SlotRecord::of(chain(held.parts[0], 4), &mill) };
        record.heights.bottom = over(0.0);
        let cut = draft(&held, &mill, OperationKind::Slot(record));
        let id = put(&mut held, &cut);
        let drilled = every_kind_at(&held, 8.0).remove(0);
        assert_eq!(fresh(&held, &drilled), left.then_some(id), "a slot {width:?} wide");
    }
}

/// THE WHOLE PLAN READ AT ONCE SAYS OF EVERY OPERATION WHAT IT SAYS ASKED ALONE.
#[test]
fn the_plan_read_at_once_agrees_with_every_operation_asked_alone() {
    let mut held = plate();
    let inside = every_kind_at(&held, 8.0);
    let cut = outline(&held, 0.0, None);
    for op in inside.iter().chain([&cut]).chain(&inside).chain(&every_kind_at(&held, 24.0)) {
        put(&mut held, op);
    }
    let alone: Vec<CutLoose> = held
        .section
        .operations()
        .filter_map(|entry| {
            let asked = held.section.draft(entry.op).expect("an operation of the plan");
            let by = held.section.lets_go_before(AskedAt { asked: &asked, id: Some(entry.id) })?;
            Some(CutLoose { operation: entry.id, by })
        })
        .collect();
    assert_eq!(alone.len(), inside.len(), "GUARD: the five inside after the outline");
    assert_eq!(held.section.cut_loose(), alone);
}

/// How far a line reaches along X.
#[derive(Clone, Copy, Debug)]
struct Reach {
    from: f64,
    to: f64,
}

/// One line across the part, half way up its side.
fn line(part: PartCopyId, reach: Reach) -> CurvesTaken {
    let at = |x: f64| Point2 { x, y: 10.0 };
    let curves = vec![Curve::Line(Segment2 { from: at(reach.from), to: at(reach.to) })];
    CurvesTaken { runs: vec![CurveRun { curves }], ..chain(part, 4) }
}
