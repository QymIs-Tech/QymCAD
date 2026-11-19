//! THE COST OF A FRAME, measured on the program driven through real frames: every kind of frame a person makes - the
//! window at rest, the pointer moving over the view, the view turned or slid, a tool in hand drawing a rubber band,
//! a rebuild running and landing - on every kind of document (nothing, a body, an open sketch, a body with a tool in
//! hand) keeps within the frame of a 60 Hz display, the bar the released program held its frames to. A frame at rest
//! draws no picture: it costs a share of a frame that draws one.
//!
//! The budgets are a measure of time: they run in the tier of time of a release build
//! ([`qymcad_math::work::measures_time`]), where a frame costs what a person feels.

use std::time::{Duration, Instant};

use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::{Point2, Point3};
use qymcad_tool::code;

use crate::start;

/// One frame of a 60 Hz display: the bar of every frame a person makes.
const FRAME: Duration = Duration::from_micros(16_667);

/// The frames a rebuild may hold the window for at its worst: the frame that lays out the geometry it landed and the
/// one that draws it.
const LANDING_FRAMES: u32 = 2;

/// The frames each kind of frame is measured over.
const FRAMES: u32 = 40;

/// How many times a frame at rest is cheaper than a frame that draws the picture, at the least. Measured on the
/// release build: 0.7 to 1.0 ms at rest against 10 to 14 ms turning the view (the processor's raster drawing an
/// 887 x 686 view).
const REST_SHARE: u32 = 4;

/// A document a kind of frame is measured on.
#[derive(Clone, Copy, Debug)]
enum Document {
    /// A new document, nothing in it: the floor and the base planes.
    Empty,
    /// A block, its sketch finished.
    Body,
    /// A sketch open on its sheet, holding a rectangle.
    Sketch,
    /// A block with the extrusion in hand.
    ToolInHand,
}

const DOCUMENTS: [Document; 4] = [Document::Empty, Document::Body, Document::Sketch, Document::ToolInHand];

/// What one kind of frame cost.
#[derive(Debug)]
struct Cost {
    kind: &'static str,
    mean: Duration,
}

/// The mean of `frames` frames made by `each`.
fn mean_of(frames: u32, mut each: impl FnMut(u32)) -> Duration {
    let began = Instant::now();
    for k in 0..frames {
        each(k);
    }
    began.elapsed() / frames
}

/// The document of `document` built through the window.
fn build(driver: &mut Driver, document: Document) {
    match document {
        Document::Empty => {}
        Document::Body => Fixture::Block.build(driver).expect("the block is built"),
        Document::Sketch => Fixture::RectangleInSketch.build(driver).expect("the sketch is built"),
        Document::ToolInHand => {
            Fixture::Block.build(driver).expect("the block is built");
            let extrude = driver.tool("part", code!("extrude")).expect("the part has its extrusion");
            driver.take(&extrude).expect("the extrusion is taken");
        }
    }
    driver.settle().expect("the program comes to rest");
}

/// The middle of the view: the origin of the model where it stands on screen.
fn middle(driver: &mut Driver) -> egui::Pos2 {
    driver.on_screen(Point3::ORIGIN).expect("the origin stands in the view")
}

/// Every kind of frame on the document the driver holds: at rest, the pointer moving, the view turned (slid on a
/// sheet).
fn frames_of(driver: &mut Driver) -> Vec<Cost> {
    let at = middle(driver);
    driver.rest_over(at);
    let rest = mean_of(FRAMES, |_| driver.move_to(at));
    let hover = mean_of(FRAMES, |k| {
        let step = f32::from(u16::try_from(k).unwrap_or(u16::MAX));
        driver.move_to(at + egui::vec2((step * 7.0) % 200.0 - 100.0, (step * 3.0) % 120.0 - 60.0));
    });
    let turned = Instant::now();
    let path = DragPath { from: at, to: at + egui::vec2(200.0, 80.0), button: Button::Middle, steps: Some(FRAMES) };
    driver.drag(&path).expect("the view turns");
    let turn = turned.elapsed() / FRAMES;
    vec![Cost { kind: "rest", mean: rest }, Cost { kind: "hover", mean: hover }, Cost { kind: "turn", mean: turn }]
}

/// The rubber band of a rectangle drawn on the open sketch: its first corner clicked, the pointer carried.
fn rubber_band(driver: &mut Driver) -> Cost {
    let rect = driver.tool("sketch", code!("rect")).expect("the sketch has its rectangle");
    driver.take(&rect).expect("the rectangle is taken");
    let first = driver.sheet_on_screen(Point2 { x: -30.0, y: -30.0 }).expect("a sketch is open").expect("in the view");
    driver.click(first).expect("the first corner is clicked");
    let mean = mean_of(FRAMES, |k| {
        let step = f32::from(u16::try_from(k).unwrap_or(u16::MAX));
        driver.move_to(first + egui::vec2(20.0 + step * 2.0, -10.0 - step));
    });
    driver.escape().expect("the rectangle is put down");
    Cost { kind: "rubber band", mean }
}

/// The worst frame of an undo and a redo of the last step: a rebuild runs and lands.
fn rebuild(driver: &mut Driver) -> Duration {
    driver.calm_frames();
    driver.undo().expect("the step is undone");
    driver.redo().expect("the step is redone");
    driver.worst_frame()
}

#[test]
fn every_kind_of_frame_keeps_within_a_frame_of_the_display() {
    if !qymcad_math::work::measures_time() {
        eprintln!("PASSED OVER: the budgets of frames are measured in the tier of time of a release build");
        return;
    }
    let mut over: Vec<String> = Vec::new();
    for document in DOCUMENTS {
        let mut driver = start(&format!("speed-{document:?}"));
        build(&mut driver, document);
        let mut costs = frames_of(&mut driver);
        if matches!(document, Document::Sketch) {
            costs.push(rubber_band(&mut driver));
        }
        if matches!(document, Document::Body) {
            let worst = rebuild(&mut driver);
            eprintln!("{document:?}: a rebuild's worst frame {worst:?}");
            if worst > FRAME * LANDING_FRAMES {
                over.push(format!("{document:?}: a rebuild held the window {worst:?}"));
            }
        }
        for cost in &costs {
            eprintln!("{document:?}: {} {:?} a frame", cost.kind, cost.mean);
            if cost.mean > FRAME {
                over.push(format!("{document:?}: {} {:?} a frame", cost.kind, cost.mean));
            }
        }
        driver.quit();
    }
    assert!(over.is_empty(), "frames past {FRAME:?}: {over:#?}");
}

#[test]
fn a_frame_at_rest_draws_no_picture_on_any_document() {
    let mut drew: Vec<String> = Vec::new();
    for document in DOCUMENTS {
        let mut driver = start(&format!("rest-{document:?}"));
        build(&mut driver, document);
        let costs = frames_of(&mut driver);
        driver.quit();
        let rest = costs.iter().find(|cost| cost.kind == "rest").map(|cost| cost.mean).unwrap_or_default();
        let turn = costs.iter().find(|cost| cost.kind == "turn").map(|cost| cost.mean).unwrap_or_default();
        if qymcad_math::work::measures_time() && rest * REST_SHARE > turn {
            drew.push(format!("{document:?}: at rest {rest:?}, turning {turn:?}"));
        }
    }
    assert!(drew.is_empty(), "frames at rest that cost as much as drawing the picture: {drew:#?}");
}

/// The most work (processor time of the thread running it) a frame at rest may take with the sketch of the report open,
/// in the test build. The released window's frame at rest on it: 0.17 s (stand `the_frames_at_rest_and_of_a_drag`);
/// this window's 0.30 to 0.34 s, of which 0.25 to 0.30 s is the card of the node picked in the tree (the dependencies
/// of the whole document gathered every frame). Reported behaviour: the first frame of its scene arranged the 973
/// curves once for each of its 26 000 contours and held the window for minutes; after it every frame at rest took
/// 2.8 s, the freedom and the standing of its 1 089 constraints read four times a frame, the lineage of its node and
/// the name of each curve counted afresh, every row of its list laid out.
const REPORT_REST_WORK: Duration = Duration::from_millis(600);

/// The frames at rest measured on the sketch of the report.
const REPORT_REST_FRAMES: u32 = 10;

/// THE WINDOW AT REST ON THE SKETCH OF THE REPORT: the private sample `pref_sketch` opened from File, its sketch opened
/// by a double click on its row; no frame at rest after it works past [`REPORT_REST_WORK`]. The sample cannot be given
/// out; where it is not (`QYMCAD_SAMPLES`, else `private/samples` of the tree), the check says so and passes over.
#[test]
fn a_frame_at_rest_on_the_sketch_of_the_report_keeps_within_its_work() {
    let folder = std::env::var_os("QYMCAD_SAMPLES")
        .map_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../private/samples"), From::from);
    let path = folder.join("pref_sketch.qcad");
    if !path.is_file() {
        eprintln!("PASSED OVER: the private sample pref_sketch.qcad is not in this tree");
        return;
    }
    let mut driver = start("rest-on-the-report");
    driver.open(&path).expect("the sample opens");
    let sketch = driver
        .harness()
        .read(|read| read.doc().sketches().iter().max_by_key(|s| s.entities.len()).map(|s| s.id))
        .flatten()
        .expect("the sample holds its sketch");
    driver.open_row(qymcad_doc::AnyId::Sketch(sketch)).expect("the sketch opens from its row");
    driver.settle().expect("the program comes to rest");
    driver.calm_frames();
    driver.frames_seen(REPORT_REST_FRAMES, |_| {});
    let work = driver.worst_work();
    driver.quit();
    eprintln!("the sketch of the report at rest: the longest frame worked {work:?}");
    assert!(
        !qymcad_math::work::measures_time() || work < REPORT_REST_WORK,
        "a frame at rest worked {work:?}, past {REPORT_REST_WORK:?}"
    );
}
