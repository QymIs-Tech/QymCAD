//! THE END OF A THREAD MILL UNDER ITS TEETH, read from the record of a thread milling: in a blind hole the end goes to
//! the floor and no lower, whatever its tip, and the thread stops the tip short of it; in a hole that comes out, and
//! in a thread of a typed length, the end goes the tip lower, so the teeth go as low as those of a cutter with none.

#[expect(dead_code, reason = "each probe of the section takes what it needs of the shared parts")]
mod common;

use common::{Cut, of_every_kind, path_by, set_up};
use qymcad_cam::{CamTool, HoleEndKept, OperationKind, SetupSide, ThreadRecord};
use qymcad_math::{Length, tol};
use qymcad_toolpath::{CutterShape, ThreadMillSize};

/// A thread milling asked and how much lower the end of a cutter with a tip goes in it than one with none.
struct Asked {
    what: &'static str,
    end: HoleEndKept,
    length: Option<Length>,
    /// The tip.
    tip: f64,
    lower: f64,
}

/// `tool` with its end `tip` mm under its teeth.
fn with_tip(tool: &CamTool, tip: f64) -> CamTool {
    let CutterShape::ThreadMill(size) = tool.record.shape else { panic!("no thread mill: {tool:?}") };
    let mut tool = tool.clone();
    tool.record.shape = CutterShape::ThreadMill(ThreadMillSize { tip: Length::mm(tip), ..size });
    tool
}

#[test]
fn the_end_of_a_thread_mill_stops_at_a_floor_and_goes_its_tip_lower_where_there_is_none() {
    let held = set_up(1);
    let drafts = of_every_kind(held.parts[0], held.setups[0]);
    let draft = drafts.iter().find(|draft| matches!(draft.kind, OperationKind::Thread(_))).expect("a thread milling");
    let OperationKind::Thread(record) = &draft.kind else { panic!("no thread milling") };
    let some = |mm: f64| Some(Length::mm(mm));
    for asked in [
        Asked { what: "a blind hole", end: HoleEndKept::Flat, length: None, tip: 1.0, lower: 0.0 },
        Asked { what: "a hole that comes out", end: HoleEndKept::Through, length: None, tip: 1.0, lower: 1.0 },
        Asked { what: "a thread of 3 mm", end: HoleEndKept::Flat, length: some(3.0), tip: 1.0, lower: 1.0 },
        Asked {
            what: "a thread of 4.5 mm, the floor at 5",
            end: HoleEndKept::Flat,
            length: some(4.5),
            tip: 1.0,
            lower: 0.5,
        },
    ] {
        let mut record: ThreadRecord = record.clone();
        record.length = asked.length;
        for hole in &mut record.holes.holes {
            hole.end = asked.end;
        }
        let kind = OperationKind::Thread(record);
        let lowest = |tip: f64| {
            let tool = with_tip(&draft.tool, tip);
            let path = path_by(&held, Cut { side: SetupSide::Top, kind: &kind, tool: &tool });
            let runs = path.unwrap_or_else(|refused| panic!("{}: {refused:?}", asked.what)).drawn(tol::SAG_MIN);
            runs.iter().flat_map(|run| &run.points).map(|p| p.z).fold(f64::INFINITY, f64::min)
        };
        let lower = lowest(0.0) - lowest(asked.tip);
        assert!((lower - asked.lower).abs() < 1e-6, "{}: the end goes {lower} lower", asked.what);
    }
}
