//! THE HEIGHTS OF A CUT SET BY HAND ARE THE HEIGHTS IT RUNS AT: every cut starts a step under the top asked, from
//! whatever it is measured - the top of the stock, the curves, the zero; every cut that feeds from a height of its own
//! comes down to it at a rapid and cuts as it did; a file says the feed height only where it is not the retract.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Cut, SetUp, chain, flat, on_top, path_by, places, set_up};
use qymcad_cam::{
    CamTool, ChamferRecord, ContourRecord, CurvesTaken, EngraveRecord, FaceRecord, FaceTo, FeedHeight, FlatsRecord,
    GivenBy, HeightAt, HeightFrom, OpHeights, OperationKind, PathWork, PocketRecord, RecordOp, SetupSide, SlotRecord,
    read_section, write_section,
};
use qymcad_math::{Frame3, Length, Point3, tol};
use qymcad_toolpath::{Move, MoveKind, RunKind};

/// Where the curves of every cut lie, in the frame of the part: on its top.
const CURVES: f64 = 10.0;
/// The step down of every cut, mm.
const STEP: f64 = 0.5;

/// A cut of the table: its name, its operation and its cutter.
struct Row {
    name: &'static str,
    kind: OperationKind,
    tool: CamTool,
}

/// The heights of a cut 2 mm under its curves.
fn under() -> OpHeights {
    OpHeights { bottom: height(HeightFrom::Chain, -2.0), ..OpHeights::DEFAULT }
}

/// The height `offset` mm over `from`.
fn height(from: HeightFrom, offset: f64) -> HeightAt {
    HeightAt { from, offset: Length::mm(offset) }
}

/// The cuts whose top a person sets.
fn topped(held: &SetUp) -> Vec<Row> {
    let mill = CamTool::fresh_end_mill();
    let step_down = Length::mm(STEP);
    let curves = || on_top(held);
    let row = |name, kind| Row { name, kind, tool: CamTool::fresh_end_mill() };
    vec![
        row(
            "contour",
            OperationKind::Contour(ContourRecord {
                heights: under(),
                step_down,
                ..ContourRecord::of(vec![curves()], &mill)
            }),
        ),
        row(
            "pocket",
            OperationKind::Pocket(PocketRecord {
                heights: under(),
                step_down,
                ..PocketRecord::of(vec![curves()], &mill)
            }),
        ),
        row(
            "facing",
            OperationKind::Face(FaceRecord {
                heights: under(),
                step_down,
                ..FaceRecord::of(FaceTo::Plane(curves()), &mill)
            }),
        ),
        row("slot", OperationKind::Slot(SlotRecord { heights: under(), step_down, ..SlotRecord::of(curves(), &mill) })),
        Row {
            name: "engraving",
            kind: OperationKind::Engrave(EngraveRecord { heights: under(), step_down, ..EngraveRecord::of(curves()) }),
            tool: CamTool::fresh_engraver(),
        },
    ]
}

/// Every cut that has a feed height: those of [`topped`], flat areas, a V-carving and a chamfer.
fn fed(held: &SetUp) -> Vec<Row> {
    let floor = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z: CURVES - 2.0 }, ..Frame3::WORLD };
    let area = flat(CurvesTaken { plane: floor, ..chain(held.parts[0], 4) });
    let mill = CamTool::fresh_end_mill();
    let mut rows = topped(held);
    rows.push(Row {
        name: "flat area",
        kind: OperationKind::Flats(FlatsRecord::of(vec![area], &mill)),
        tool: CamTool::fresh_end_mill(),
    });
    rows.push(Row {
        name: "V-carving",
        kind: OperationKind::VCarve(EngraveRecord::carving(on_top(held))),
        tool: CamTool::fresh_v_bit(),
    });
    rows.push(Row {
        name: "chamfer",
        kind: OperationKind::Chamfer(ChamferRecord::of(vec![on_top(held)])),
        tool: CamTool::fresh_chamfer(),
    });
    rows
}

#[test]
fn every_cut_starts_a_step_under_the_top_asked_whatever_it_is_measured_from() {
    let held = set_up(1);
    let refs = held.section.height_refs(held.setups[0], &on_top(&held)).expect("what the heights are measured from");
    let curves = refs.level(height(HeightFrom::Chain, 0.0));
    let stock = refs.level(height(HeightFrom::StockTop, 0.0));
    for Row { name, kind, tool } in topped(&held) {
        for from in [HeightFrom::StockTop, HeightFrom::Chain, HeightFrom::Zero] {
            for offset in [0.0, -0.5, 0.25] {
                let asked = height(from, offset);
                let mut kind = kind.clone();
                *kind.top_mut().expect("a cut whose top is set") = asked;
                assert_eq!(kind.top(), Some(asked), "{name}");
                let path = path_by(&held, Cut { side: SetupSide::Top, kind: &kind, tool: &tool })
                    .unwrap_or_else(|why| panic!("{name} from {asked:?}: {why:?}"));
                let cuts = places(&path, RunKind::Cut);
                let highest = cuts.iter().map(|at| at.z).fold(f64::NEG_INFINITY, f64::max);
                // a top over the stock is the stock: nothing is cut in the air
                let want = CURVES + refs.level(asked).min(stock) - curves - STEP;
                assert!((highest - want).abs() <= tol::WELD.mm, "{name} from {asked:?}: {highest}, not {want}");
            }
        }
    }
}

/// A cut that keeps heights of its own, those of `kind` to be set; `None` for a chamfer, whose cone tells them.
fn heights_of(kind: &mut OperationKind) -> Option<&mut OpHeights> {
    match kind {
        OperationKind::Contour(record) => Some(&mut record.heights),
        OperationKind::Pocket(record) => Some(&mut record.heights),
        OperationKind::Flats(record) => Some(&mut record.heights),
        OperationKind::Face(record) => Some(&mut record.heights),
        OperationKind::Slot(record) => Some(&mut record.heights),
        OperationKind::Engrave(record) | OperationKind::VCarve(record) => Some(&mut record.heights),
        OperationKind::Surface(record) => Some(&mut record.heights),
        OperationKind::Chamfer(_) | OperationKind::Drill(_) | OperationKind::Bore(_) | OperationKind::Thread(_) => None,
    }
}

/// A BOTTOM OFFERED ANEW IS TAKEN BY A CUT WHOSE BOTTOM THE PROGRAM GAVE, and by no other: one typed stays where it was
/// typed, and nothing else of the record moves. The file says who gave it only where the program did, so a file written
/// before the mark reads as typed.
#[test]
fn a_bottom_offered_anew_moves_the_bottom_the_program_gave_and_never_one_typed() {
    let held = set_up(1);
    let new = height(HeightFrom::Chain, -7.0);
    for row in fed(&held) {
        for by in [GivenBy::Offered, GivenBy::Typed] {
            let mut kind = row.kind.clone();
            if let Some(heights) = heights_of(&mut kind) {
                heights.bottom_by = by;
            }
            let text = ron::to_string(&kind).expect("the record written");
            assert_eq!(ron::from_str::<OperationKind>(&text).expect("read back"), kind, "{} {by:?}", row.name);
            let kept = heights_of(&mut kind).is_some();
            let says = kept && by == GivenBy::Offered;
            assert_eq!(text.contains("bottom_by"), says, "{} {by:?}: {text}", row.name);
            let mut want = kind.clone();
            if let Some(heights) = heights_of(&mut want).filter(|_| says) {
                heights.bottom = new;
            }
            kind.offer_bottom(new);
            assert_eq!(kind, want, "{} {by:?}", row.name);
        }
    }
}

/// The path of `row` fed from `feed`, its moves.
fn moves_fed(held: &SetUp, row: &Row, feed: FeedHeight) -> Vec<Move> {
    let mut kind = row.kind.clone();
    *kind.feed_height_mut().expect("a cut that has a feed height") = feed;
    assert_eq!(kind.feed_height(), Some(feed), "{}", row.name);
    let path = path_by(held, Cut { side: SetupSide::Top, kind: &kind, tool: &row.tool })
        .unwrap_or_else(|why| panic!("{} fed from {feed:?}: {why:?}", row.name));
    let PathWork::Moves(path) = path.work else { panic!("{}: a path of moves", row.name) };
    path.moves().to_vec()
}

#[test]
fn every_cut_comes_down_at_a_rapid_to_the_feed_height_asked_and_cuts_as_it_did() {
    let held = set_up(1);
    let refs = held.section.height_refs(held.setups[0], &on_top(&held)).expect("what the heights are measured from");
    for row in fed(&held) {
        let plain = moves_fed(&held, &row, FeedHeight::Retract);
        for asked in [OpHeights::DEFAULT.retract, height(HeightFrom::StockTop, 1.0)] {
            let moves = moves_fed(&held, &row, FeedHeight::At(asked));
            let rapids = moves.iter().filter(|step| step.kind() == MoveKind::Rapid);
            let lowest = rapids.map(|step| step.to().z).fold(f64::INFINITY, f64::min);
            let want = refs.level(asked);
            assert!((lowest - want).abs() <= tol::SAME_POINT.mm, "{}: down to {lowest}, not {want}", row.name);
            let but_rapids =
                |moves: &[Move]| moves.iter().filter(|m| m.kind() != MoveKind::Rapid).copied().collect::<Vec<_>>();
            assert_eq!(but_rapids(&moves), but_rapids(&plain), "{}: it cuts otherwise", row.name);
        }
    }
}

#[test]
fn a_file_says_the_feed_height_only_where_it_is_not_the_retract_and_reads_back_the_same() {
    let contour = |feed: FeedHeight| {
        let mut held = set_up(1);
        let mut draft = held.contour(0);
        *draft.kind.feed_height_mut().expect("a contour has a feed height") = feed;
        held.add_row(RecordOp::AddOperation(Box::new(draft)));
        held.section
    };
    let written =
        |section: &qymcad_cam::CamSection| String::from_utf8(write_section(section).expect("written")).expect("text");
    let plain = contour(FeedHeight::Retract);
    let text = written(&plain);
    assert!(!text.contains("feed: "), "a fresh contour says its feed height:\n{text}");
    assert_eq!(read_section(text.as_bytes()).as_ref(), Ok(&plain));
    let own = contour(FeedHeight::At(height(HeightFrom::StockTop, 1.5)));
    let text = written(&own);
    assert!(text.contains("feed: At("), "the feed height is not written:\n{text}");
    assert_eq!(read_section(text.as_bytes()), Ok(own));
}
