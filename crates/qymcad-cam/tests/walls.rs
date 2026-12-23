//! HOW A CONTOUR TAKES ITS WALLS, from the record to the path: the stock left moves every pass off the chain, the
//! finishing pass takes what the passes before left, the overcut goes under the bottom and leaves the tabs as high over
//! it as they were; a file of before these were kept reads as a contour with none of them.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{as_version, set_up};
use proptest::prelude::*;
use qymcad_cam::{
    ContourRecord, OpTabs, OperationInput, OperationKind, OperationParts, RecordOp, operation_path, read_section,
    write_section,
};
use qymcad_math::{Length, Point3, tol};
use qymcad_toolpath::RunKind;

/// The side of the square cut round, mm: the chain of the shared part.
const SIDE: f64 = 20.0;

/// The places the cutter cuts at along the contour of the shared part changed by `change`, in the frame of its setup.
fn cut_places(change: impl FnOnce(&mut ContourRecord)) -> Vec<Point3> {
    let held = set_up(1);
    let mut op = held.contour(0);
    let OperationKind::Contour(record) = &mut op.kind else { panic!("a contour") };
    record.heights.bottom.offset = Length::mm(-6.0);
    change(record);
    let setup = held.section.setup(op.setup).and_then(|setup| held.section.measured(setup).ok()).expect("measured");
    let parts = OperationParts::of(&held.section, &op.kind);
    let path = operation_path(
        OperationInput {
            kind: &op.kind,
            tool: &op.tool,
            setup,
            parts: &parts,
            turn: qymcad_toolpath::SpindleTurn::Clockwise,
            found: qymcad_cam::StockFound::AsSetup,
        },
        &|| false,
    )
    .expect("a path");
    let runs = path.drawn(tol::SAG_MIN).into_iter().filter(|run| run.kind == RunKind::Cut);
    runs.flat_map(|run| run.points.into_iter().map(|p| path.frame.point(p))).collect()
}

/// How far `p` stands off the square, seen from above.
fn off(p: &Point3) -> f64 {
    let out = |at: f64| (-at).max(at - SIDE).max(0.0);
    out(p.x).hypot(out(p.y))
}

/// The lowest of `places`.
fn lowest(places: &[Point3]) -> f64 {
    places.iter().map(|p| p.z).fold(f64::INFINITY, f64::min)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_stock_the_finish_and_the_overcut_are_where_the_record_says(
        stock in -1.0..3.0f64,
        finish in proptest::option::of(0.05..1.0f64),
        overcut in 0.0..2.0f64,
    ) {
        let bare = lowest(&cut_places(|_| {}));
        let places = cut_places(|record| {
            record.stock_to_leave = Length::mm(stock);
            record.finish = finish.map(Length::mm);
            record.overcut = Length::mm(overcut);
        });
        let keep = 3.0 + stock;
        let near = places.iter().map(off).fold(f64::INFINITY, f64::min);
        let far = places.iter().map(off).fold(0.0, f64::max);
        let round = 2.0 * tol::SAG_MIN.mm;
        prop_assert!((near - keep).abs() <= round, "the walls are left at {} for {}", near, keep);
        prop_assert!((far - keep - finish.unwrap_or(0.0)).abs() <= round, "the passes before run at {}", far);
        prop_assert!((bare - lowest(&places) - overcut).abs() <= tol::WELD.mm, "{} under the bottom", overcut);
    }
}

#[test]
fn tabs_stand_as_high_over_the_bottom_whatever_the_overcut() {
    let tops = |overcut: f64| {
        let places = cut_places(|record| {
            record.tabs = Some(OpTabs { count: 2, ..OpTabs::DEFAULT });
            record.overcut = Length::mm(overcut);
        });
        let bottom = lowest(&places) + overcut;
        let top = bottom + OpTabs::DEFAULT.height.mm;
        places.iter().filter(|p| (p.z - top).abs() <= tol::WELD.mm).count()
    };
    assert!(tops(0.0) > 0, "no tab is crossed");
    assert!(tops(0.5) > 0, "the tabs sank with the cut");
}

#[test]
fn a_file_of_before_these_were_kept_reads_as_a_contour_with_none_of_them() {
    let mut held = set_up(1);
    let mut op = held.contour(0);
    let plain = {
        let mut held = set_up(1);
        let op = held.contour(0);
        held.add_row(RecordOp::AddOperation(Box::new(op)));
        held.section
    };
    let OperationKind::Contour(record) = &mut op.kind else { panic!("a contour") };
    record.stock_to_leave = Length::mm(0.25);
    record.finish = Some(Length::mm(0.125));
    record.overcut = Length::mm(0.5);
    held.add_row(RecordOp::AddOperation(Box::new(op)));
    let bytes = write_section(&held.section).expect("written");
    assert_eq!(read_section(&bytes).expect("read"), held.section, "what was kept comes back");
    let text = String::from_utf8(bytes).expect("text");
    let before = as_version(&text, &["stock_to_leave", "finish", "overcut"], qymcad_cam::SECTION_VERSION);
    assert!(before.len() < text.len(), "nothing was taken out");
    assert_eq!(read_section(before.as_bytes()).expect("a file of before"), plain);
    let written = String::from_utf8(write_section(&plain).expect("written")).expect("text");
    for field in ["stock_to_leave", "finish:", "overcut"] {
        assert!(!written.contains(field), "{field} of a contour that has none is written");
    }
}
