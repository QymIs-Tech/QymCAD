//! THE REGIONS OF A DRAWING ARE FOUND ONCE AND GO WITH IT: a drawing moved whole cuts none of its curves in the call
//! that writes it, one turned the few whose boxes came to meet, and what it holds is what cutting them there finds, bit for bit; a drawing brought in and
//! one opened have their curves cut by the job that reads the file, not by the landing or the first asking.

use qymcad_curve2::arrange::{Pieces, regions_laid};
use qymcad_doc::{LaidCurves, SketchRec, UndoOutcome, ValueInput};
use qymcad_math::work::WorkKind;
use qymcad_math::{Box2, Point2, Vec2, tol};
use qymcad_ops::{ItemTransform, SketchSeat};
use qymcad_session::{FileOutcome, FileRequest, GestureStep, ImportFrom, OpOutcome, PendingAnswer, SeatAnswer};

use crate::bench::{Bench, work_of};
use crate::carried_whole::of_all;
use crate::remembered::{Drawn, drawn};

/// What the sketch remembers of its regions and its contours against its curves cut from nothing: the first that
/// differs.
fn off_the_cut(sketch: &SketchRec) -> Option<String> {
    let held = sketch.arranged(LaidCurves::Nothing, Pieces::Joined);
    let fresh = regions_laid(&sketch.geometry_curves(LaidCurves::Nothing), tol::SKETCH_WELD, Pieces::Joined);
    if format!("{:?}", held.regions) != format!("{fresh:?}") {
        return Some("the regions remembered are not those of a cut".to_owned());
    }
    let mut places: Vec<String> = fresh
        .list
        .iter()
        .filter_map(|r| if let Box2::Spanned(span) = r.outer.bounds() { Some(format!("{span:?}")) } else { None })
        .collect();
    let mut kept: Vec<String> = sketch.contours.iter().filter_map(|c| c.place).map(|s| format!("{s:?}")).collect();
    places.sort();
    kept.sort();
    (places != kept).then(|| "a contour keeps another place than its region has".to_owned())
}

/// The most curves of the drawing a turn cuts: the boxes of two of its shapes meet where the shapes are turned and do
/// not where they stand level, and shapes told apart before are cut together.
const BOXES_MET: u64 = 8;

/// A DRAWING MOVED OR TURNED WHOLE IS NOT CUT, by a request run at once and by a gesture let go alike: its contours
/// keep their ids, the regions and the places its contours keep are those of a cut made where it stands now, and undone
/// and done again it is the same sketch.
#[test]
fn a_drawing_moved_or_turned_whole_keeps_its_regions_and_is_not_cut() {
    let about = Point2 { x: 12.0, y: -7.0 };
    let turn = |degrees: f64| ItemTransform::Rotate { about, by: ValueInput::Literal(degrees) };
    let hows = [ItemTransform::Move { by: Vec2 { x: 37.5, y: -12.25 } }, turn(33.0), turn(180.0)];
    for (n, how) in hows.into_iter().enumerate() {
        for by_gesture in [false, true] {
            let mut whole = drawn(&format!("carried-regions-{n}-{by_gesture}"));
            let was = whole.bench.sketch_held(whole.sketch);
            assert_eq!(off_the_cut(&was), None, "GUARD: as drawn");
            assert!(was.contours.len() >= 20, "GUARD: {} contours", was.contours.len());
            let request = of_all(&whole, how.clone());
            let work = work_of(|| {
                let done = if by_gesture {
                    let _shown = whole.bench.session.gesture(GestureStep::Begin(request));
                    whole.bench.session.gesture(GestureStep::Finish)
                } else {
                    whole.bench.session.run(&request)
                };
                assert!(matches!(done, OpOutcome::Done { .. }), "{how:?}: {done:?}");
            });
            let cut = work.of(WorkKind::CurveArranged);
            let most = if matches!(how, ItemTransform::Move { .. }) { 0 } else { BOXES_MET };
            assert!(cut <= most, "{how:?}, gesture {by_gesture}: {cut} curves cut");
            whole.bench.settle();
            let now = whole.bench.sketch_held(whole.sketch);
            assert!(was.contours.ids().eq(now.contours.ids()), "{how:?}: the ids of the contours");
            assert_eq!(off_the_cut(&now), None, "{how:?}, gesture {by_gesture}");
            assert!(matches!(whole.bench.session.undo(), UndoOutcome::Undone { .. }), "undone");
            assert_eq!(whole.bench.sketch_held(whole.sketch), was, "{how:?}: undone");
            assert!(matches!(whole.bench.session.redo(), UndoOutcome::Redone { .. }));
            assert_eq!(whole.bench.sketch_held(whole.sketch), now, "{how:?}: done again");
        }
    }
}

/// A DRAWING BROUGHT IN IS CUT BY THE JOB THAT READS IT: the landing cuts no curve, and what the landed sketch holds is
/// what cutting its curves finds.
#[test]
fn a_drawing_brought_in_is_cut_by_the_job_that_reads_it() {
    let mut bench = Bench::new("cut-by-the-import");
    let file =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../qymcad-io/tests/data/released/drawing.dxf");
    let started = bench.session.file(crate::bench::import_of(ImportFrom::File(file)));
    assert!(matches!(started, FileOutcome::Started(_)), "{started:?}");
    bench.settle();
    let part = bench.session.read().doc().root();
    let seat = SketchSeat::World(qymcad_doc::BasePlane::Xy);
    let work = work_of(|| {
        let landed = bench.session.answer(PendingAnswer::Seat(SeatAnswer { seat, part }));
        assert!(matches!(landed, OpOutcome::Done { .. }), "{landed:?}");
    });
    assert_eq!(work.of(WorkKind::CurveArranged), 0, "the landing cut curves");
    let sketch = bench.doc(|doc| doc.sketches().iter().find(|s| s.source.is_some()).cloned()).expect("the sketch");
    assert!(!sketch.contours.is_empty(), "GUARD: the drawing encloses something");
    assert_eq!(off_the_cut(&sketch), None);
}

/// A DOCUMENT OPENED HAS ITS SKETCHES CUT BY THE JOB THAT READS IT: the first asking for the regions cuts nothing.
#[test]
fn a_document_opened_has_its_sketches_cut_by_the_job_that_reads_it() {
    let Drawn { mut bench, sketch } = drawn("cut-by-the-opening");
    let path = bench.folder().join("drawn.qcad");
    assert!(matches!(bench.session.file(FileRequest::SaveAs(path.clone())), FileOutcome::Started(_)));
    bench.settle();
    let mut next = bench.next_run();
    assert!(matches!(next.session.file(FileRequest::Open(path)), FileOutcome::Started(_)));
    next.settle();
    let opened = next.sketch_held(sketch);
    let work = work_of(|| {
        let regions = opened.arranged(LaidCurves::Nothing, Pieces::Joined);
        assert!(!regions.regions.list.is_empty(), "GUARD: the drawing encloses something");
    });
    assert_eq!(work.of(WorkKind::CurveArranged), 0, "the first asking cut curves");
}
