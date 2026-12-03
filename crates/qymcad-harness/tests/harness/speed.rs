//! THE COST OF A FRAME, measured on the program driven through real frames: every kind of frame a person makes - the
//! window at rest, the pointer moving over the view, the view turned or slid, a tool in hand drawing a rubber band,
//! a rebuild running and landing - on every kind of document (nothing, a body, an open sketch, a body with a tool in
//! hand) keeps within the frame of a 60 Hz display, the bar the released program held its frames to. A frame at rest
//! draws no picture: it costs a share of a frame that draws one.
//!
//! The budgets are a measure of time: they run in the tier of time of a release build
//! ([`qymcad_math::work::measures_time`]), where a frame costs what a person feels.

use std::time::{Duration, Instant};

use qymcad_doc::AnyId;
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
/// out; where it is not ([`crate::private_samples::sample`]), the check says so and passes over.
#[test]
fn a_frame_at_rest_on_the_sketch_of_the_report_keeps_within_its_work() {
    let Some(path) = crate::private_samples::sample("pref_sketch.qcad") else { return };
    let mut driver = start("rest-on-the-report");
    driver.open(&path).expect("the sample opens");
    let sketch = driver
        .harness()
        .read(|read| read.doc().sketches().iter().max_by_key(|s| s.entities.len()).map(|s| s.id))
        .flatten()
        .expect("the sample holds its sketch");
    driver.open_row(AnyId::Sketch(sketch)).expect("the sketch opens from its row");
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

/// An assembly a step of a drag is counted on, and what of it the gizmo is taken on.
#[derive(Clone, Copy, Debug)]
enum Assembled {
    /// A block in an assembly: one part.
    OnePart,
    /// One part of the sample frame (`Rama.stp`: one product under the root, 66 components, 137 bodies): the
    /// product stepped into by its row, a part of it clicked.
    FramePart,
    /// The sample frame whole: a body of it clicked from the root picks the product.
    FrameWhole,
}

/// What the person does while the gizmo is in hand.
#[derive(Clone, Copy, Debug)]
enum Dragged {
    /// The arrow along X dragged 40 points in eight steps.
    Arrow,
    /// The view turned by the middle button, 200 by 80 points in eight steps.
    Camera,
}

/// What the frames of a drag of a part did, from the press to the release.
#[derive(Debug)]
struct DragWork {
    done: qymcad_math::work::WorkDone,
}

/// Why a drag could not be counted.
enum NotCounted {
    /// The private sample is not here.
    NoSample,
    /// The sample came in with no component under the root.
    NoProduct,
    /// A step of the driver failed.
    Driver { error: qymcad_harness::DriverError },
    /// No part clicked in the view took a gizmo with its arrow along X laid.
    NoGizmo { parts: usize },
}

impl From<qymcad_harness::DriverError> for NotCounted {
    fn from(error: qymcad_harness::DriverError) -> NotCounted {
        NotCounted::Driver { error }
    }
}

impl NotCounted {
    /// The words of why.
    fn said(&self) -> String {
        match self {
            NotCounted::NoSample => String::from("no sample"),
            NotCounted::NoProduct => String::from("no product under the root"),
            NotCounted::Driver { error } => format!("the driver: {error}"),
            NotCounted::NoGizmo { parts } => format!("no gizmo on any of {parts} bodies clicked"),
        }
    }
}

/// The work of a drag of the arrow along X of the gizmo of a part clicked in the view, counted from the press to the
/// release.
fn drag_work(of: Assembled, how: Dragged) -> Result<DragWork, NotCounted> {
    let mut driver = start(&format!("drag-work-{of:?}-{how:?}"));
    match of {
        Assembled::OnePart => Fixture::BlockInAssembly.build(&mut driver)?,
        Assembled::FramePart | Assembled::FrameWhole => {
            let path = crate::private_samples::sample("Rama.stp").ok_or(NotCounted::NoSample)?;
            driver.new_document(qymcad_harness::NewDoc::Assembly)?;
            driver.import(&path)?;
            if driver.harness().read(|read| read.pending().is_some() || !read.dialogs().is_empty()).unwrap_or(false) {
                driver.enter()?;
            }
            driver.settle()?;
        }
    }
    if let Assembled::FramePart = of {
        // the frame comes in as one product under the root: a click picks the product whole, so its row is
        // double-clicked to step into it, and a click then picks one part of it
        let product = driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                doc.components().children(doc.root()).map(|child| child.id).next()
            })
            .flatten()
            .ok_or(NotCounted::NoProduct)?;
        driver.open_row(AnyId::Component(product))?;
        driver.settle()?;
    }
    // a part clicked in the view where its body stands, as a person picks a part of a frame: one that takes a gizmo
    // with its arrow along X (a grounded part shows none)
    let middles: Vec<Point3> = driver
        .view()?
        .scene
        .items()
        .iter()
        .filter_map(qymcad_scene::SceneItem::bounds)
        .map(|span| span.min.lerp(span.max, 0.5))
        .collect();
    let mut arrow = None;
    for middle in &middles {
        driver.escape()?;
        let Some(at) = driver.on_screen(*middle) else { continue };
        driver.click(at)?;
        driver.settle()?;
        arrow = crate::laid_handles(&mut driver).and_then(|handles| crate::arrow_on_screen(&handles, "move-x-handle"));
        if arrow.is_some() {
            break;
        }
    }
    let Some(arrow) = arrow else { return Err(NotCounted::NoGizmo { parts: middles.len() }) };
    let path = match how {
        Dragged::Arrow => crate::along_arrow(arrow, 40.0),
        Dragged::Camera => {
            let at = middle(&mut driver);
            DragPath { from: at, to: at + egui::vec2(200.0, 80.0), button: Button::Middle, steps: Some(8) }
        }
    };
    let before = qymcad_math::work::done_here();
    driver.drag(&path)?;
    let done = qymcad_math::work::done_here().since(before);
    driver.quit();
    Ok(DragWork { done })
}

/// The kinds of work `how` on `large` did past [`DRAG_GROWTH`] times what it did on a block in an assembly; `None`,
/// where the private sample is not here.
fn grown_against_one_part(large: Assembled, how: Dragged) -> Option<Vec<qymcad_math::work::Grown>> {
    let small = match drag_work(Assembled::OnePart, how) {
        Ok(work) => work,
        Err(why) => panic!("{how:?} on one part was not counted: {}", why.said()),
    };
    let large = match drag_work(large, how) {
        Ok(work) => work,
        Err(NotCounted::NoSample) => return None,
        Err(why) => panic!("{how:?} on {large:?} was not counted: {}", why.said()),
    };
    Some(large.done.grown_past(small.done, DRAG_GROWTH))
}

/// How many times the work of a step of a drag of the frame may be the work of the one part: a step remakes what the
/// moved part shows, not every part of the assembly.
const DRAG_GROWTH: u64 = 3;

/// A STEP OF A DRAG IN A LARGE ASSEMBLY WORKS AS IN A SMALL ONE: the arrow along X of the gizmo of a part clicked in
/// the view dragged 40 points in eight steps, on a block in an assembly and on the sample frame (`Rama.stp`, 57
/// solids, one product under the root stepped into, so a click picks one part of it) - no kind of work counted over
/// the drag grows past [`DRAG_GROWTH`] times: a step lays the colours of the moved part's faces, composes the poses of
/// what moved and reads no row of the tree again, not every part's. Reported behaviour: a board of hundreds of parts
/// turned smoothly, but a part of it dragged crawled. A private sample: passed over where it is not here.
#[test]
fn a_step_of_a_drag_in_a_large_assembly_works_as_in_a_small_one() {
    let Some(grown) = grown_against_one_part(Assembled::FramePart, Dragged::Arrow) else {
        eprintln!("PASSED OVER: Rama.stp is not among the private samples");
        return;
    };
    assert!(grown.is_empty(), "the drag of the frame worked past {DRAG_GROWTH} times the drag of one part: {grown:?}");
}

/// THE VIEW TURNED WITH THE GIZMO OF A WHOLE LARGE ASSEMBLY IN HAND WORKS AS WITH ONE PART: the gizmo of the sample
/// frame taken whole (a body clicked from the root picks its one product) and the view turned by the middle button
/// 200 by 80 points in eight steps, against the same turn with the gizmo of a block in an assembly - no kind of work
/// counted grows past [`DRAG_GROWTH`] times: the gizmo stands at the middle of the box of what it moves, laid once for
/// where its bodies stand, not every vertex of the frame on every frame. Reported behaviour: the whole frame taken by
/// the gizmo, the view turned slowly. A private sample: passed over where it is not here.
#[test]
fn the_view_turned_with_the_gizmo_of_a_whole_large_assembly_in_hand_works_as_with_one_part() {
    let Some(grown) = grown_against_one_part(Assembled::FrameWhole, Dragged::Camera) else {
        eprintln!("PASSED OVER: Rama.stp is not among the private samples");
        return;
    };
    assert!(
        grown.is_empty(),
        "the turn with the frame worked past {DRAG_GROWTH} times the turn with one part: {grown:?}"
    );
}

/// A DRAG OF A WHOLE LARGE ASSEMBLY WORKS AS A DRAG OF ONE PART: the sample frame taken whole by its gizmo (a body
/// clicked from the root picks its one product) and its arrow along X dragged 40 points in eight steps, against the
/// same drag of a block in an assembly - no kind of work counted grows past [`DRAG_GROWTH`] times but the poses
/// composed again, one for each component the drag carries: a body moved is placed by its matrix, its mesh, its
/// edges and the box of the gizmo laid once in its own frame. Reported behaviour: the whole frame dragged slowly, no
/// joint inside it. A private sample: passed over where it is not here.
#[test]
fn a_drag_of_a_whole_large_assembly_works_as_a_drag_of_one_part() {
    let Some(grown) = grown_against_one_part(Assembled::FrameWhole, Dragged::Arrow) else {
        eprintln!("PASSED OVER: Rama.stp is not among the private samples");
        return;
    };
    let grown: Vec<_> =
        grown.into_iter().filter(|grown| grown.work != qymcad_math::work::WorkKind::PoseComposed).collect();
    assert!(grown.is_empty(), "the drag of the frame worked past {DRAG_GROWTH} times the drag of one part: {grown:?}");
}
