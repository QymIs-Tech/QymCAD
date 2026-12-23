//! THE TOOL "ENGRAVE" BY ITS RULES, from the click: on the block with a line of a sketch on its top, on its setup,
//! the sketch is shown while "Engrave" is in hand; the line clicked is taken and its path drawn before Enter in the
//! colour of a cut; Enter adds the engraving as one step, half a millimetre under the line, and undo takes it back.
//! Its row "Engraving 1" double-clicked reopens "Engrave" on it: the depth typed changes it as one step. A sketch
//! changed in the CAD after its engraving is said once and marks its row; the curves of a part moved in its assembly
//! are kept in the frame of the part, where its copy carries them. The letters of a text carved on a person's own
//! document hold no small loop and no dot at the bottom, and the cutter goes down once for every wall of theirs.

use qymcad_cam::{HeightFrom, OperationKind};
use qymcad_doc::{AnyId, ComponentRec, Id};
use qymcad_harness::{Driver, Fixture, RunEnds, RunOn, press_machining};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Phrase, key};
use qymcad_tool::{Aim, FieldKey, code};

use crate::machining::cam_operations;

/// "Engrave" taken - the sketches of the parts brought in shown while it is in hand - and the line of the sketch
/// clicked, the tool left in hand.
fn engrave_on_the_line(driver: &mut Driver) {
    let line = Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
    qymcad_harness::run_on_line(driver, code!("engrave"), line).expect("Engrave taken and the line clicked");
}

/// The depths of the engravings the section holds, below their curves.
fn engraved(driver: &Driver) -> Vec<f64> {
    cam_operations(driver, |kind| match kind {
        OperationKind::Engrave(engrave) if engrave.heights.bottom.from == HeightFrom::Chain => {
            Some(-engrave.heights.bottom.offset.mm)
        }
        OperationKind::Engrave(_)
        | OperationKind::Contour(_)
        | OperationKind::Pocket(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::VCarve(_)
        | OperationKind::Surface(_)
        | OperationKind::Chamfer(_) => None,
    })
}

/// How many walls the letters of the name of the program have: six outlines and the islands of Q, A and D.
const LETTER_WALLS: usize = 9;
/// How many levels they are carved in: 1 mm deep by 0.25.
const LEVELS: usize = 4;
/// Under what width a closed pass at the bottom is a walk out along a centre line and back, mm: its two ways stand
/// within 0.01 mm of the middle each.
const WALKED: f64 = 0.05;
/// Over what width a closed pass at the bottom rings a room a centre line cannot reach all of, mm: a ring is cut only
/// round a room its middle line leaves more than a ridge of 0.1 mm in, under a cone of 40 deg with a flat of 0.2.
const RINGED: f64 = 0.2;

/// Reported behaviour: a text carved with a V-bit had small circles where the strokes of its "y" and "m" meet, and
/// dots and dashes at the corners of its "D". On the reporter's document, from its file: at every level the cutter goes
/// down once for every wall of the letters, and a pass over the floor is a walk along the middle of a stroke or rings
/// a room wider than a ridge is left over - no loop between the two.
#[test]
fn the_letters_of_a_text_are_carved_with_no_small_loop_and_one_way_down_a_wall() {
    use qymcad_toolpath::RunKind;
    let Some(sample) = crate::private_samples::sample("cam/cam-test.qcad") else {
        eprintln!("PASSED OVER: cam/cam-test.qcad is not among the private samples");
        return;
    };
    let mut driver = crate::start("machining-letters-carved");
    driver.open(&sample).expect("the sample opens");
    driver.settle().expect("the program comes to rest");
    let section = crate::machining::cam_section(&driver);
    driver.quit();
    let carved = section.operations().find(|entry| matches!(entry.op.kind, OperationKind::VCarve(_)));
    let runs = crate::machining::path_in_world(&section, carved.expect("the document holds a V-carving"));
    let ways_down = runs.iter().filter(|run| run.kind == RunKind::Plunge).count();
    assert_eq!(ways_down, LEVELS * LETTER_WALLS, "the cutter goes down more than once a wall at a level");
    // a pass over the floor stands between two ways across it, and is closed where nothing hangs on it in its turn
    for three in runs.windows(3) {
        let [before, pass, after] = three else { continue };
        if pass.kind != RunKind::Cut || before.kind != RunKind::Lead || after.kind != RunKind::Lead {
            continue;
        }
        let ring: Vec<Point2> = pass.points.iter().map(|p| Point2 { x: p.x, y: p.y }).collect();
        let (Some(first), Some(last)) = (ring.first(), ring.last()) else { continue };
        if first.distance(*last) >= 1e-6 {
            continue;
        }
        let round: f64 = ring.windows(2).map(|side| side[0].distance(side[1])).sum();
        let width = 4.0 * qymcad_math::ring_area(&ring).abs() / round;
        assert!(width < WALKED || width > RINGED, "a loop {width} wide, {round} round, at {:?}", ring[0]);
        assert!(round > RINGED, "a dot {round} round at {:?}", ring[0]);
    }
}

/// The pixels of the colours a path into the part is drawn in: its cuts, under the top of the part and hidden by it,
/// and its moves through the air and down over it.
pub(crate) fn path_pixels(driver: &mut Driver) -> usize {
    let roles =
        [qymcad_scheme::Role::ToolpathCut, qymcad_scheme::Role::ToolpathRapid, qymcad_scheme::Role::ToolpathPlunge];
    driver.pixels_of(&roles).expect("a picture of the view")
}

#[test]
fn the_line_of_a_sketch_is_engraved_half_a_millimetre_under_it_as_one_step_and_undo_takes_it_back() {
    let mut driver = crate::start("machining-engrave-enter");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    let steps = driver.undo_steps().expect("the steps");
    let before = path_pixels(&mut driver);
    engrave_on_the_line(&mut driver);
    let drawn = path_pixels(&mut driver);
    assert!(
        drawn > before + 20,
        "the path of the engraving is not drawn before Enter: {drawn} pixels, {before} before"
    );
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = engraved(&driver);
    assert_eq!(made.len(), 1, "one engraving is made");
    assert!((made[0] - 0.5).abs() < 1e-9, "the engraving is not half a millimetre deep: {}", made[0]);
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "not one step");
    driver.undo().expect("undo");
    driver.settle().expect("the program comes to rest");
    assert!(engraved(&driver).is_empty(), "undo left the engraving");
    driver.quit();
}

#[test]
fn an_engraving_is_reopened_from_its_row_by_its_own_tool_and_its_depth_changed_in_one_step() {
    let mut driver = crate::start("machining-engrave-reopened");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    engrave_on_the_line(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-engrave-row"), 1);
    driver.double_click_words(&row).expect("the row of the engraving double-clicked");
    driver.settle().expect("the program comes to rest");
    let steps = driver.undo_steps().expect("the steps");
    driver.type_field(&FieldKey::of(code!("depth")), "0.8").expect("the depth typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let made = engraved(&driver);
    assert_eq!(made.len(), 1, "the engraving reopened was made again or lost, not changed");
    assert!((made[0] - 0.8).abs() < 1e-9, "the depth typed is not kept: {}", made[0]);
    assert_eq!(driver.undo_steps().expect("the steps"), steps + 1, "the change is not one step");
    driver.quit();
}

/// The last sketch of the document.
pub(crate) fn last_sketch(driver: &Driver) -> Id<qymcad_doc::SketchRec> {
    driver
        .harness()
        .read(|read| read.doc().sketches().iter().last().map(|sketch| sketch.id))
        .flatten()
        .expect("a sketch")
}

/// A mark of a row of a list asked for: the words of the row, the words its mark says.
pub(crate) struct MarkAsked<'a> {
    /// The words of the row.
    pub(crate) row: &'a str,
    /// The words the mark says under the pointer.
    pub(crate) says: &'a str,
}

/// Whether a widget on the line of the row - its mark before its words, the mark of its state at its right end - says
/// what is asked under the pointer resting on it.
pub(crate) fn row_marked(driver: &mut Driver, asked: &MarkAsked<'_>) -> bool {
    let nodes = driver.harness().seen().nodes.clone();
    let row = Some(asked.row);
    let Some(at) = nodes.iter().find(|node| node.label.as_deref() == row).and_then(|node| node.bounds) else {
        return false;
    };
    // the plan stands left of the view
    let panel = driver.view().expect("the view").clear.min.x;
    let on_line = nodes.iter().filter_map(|node| node.bounds).filter(|bounds| {
        let beside = bounds.max.x <= at.min.x + 1.0 || bounds.min.x >= at.max.x - 1.0;
        beside && f64::from(bounds.max.x) <= panel && (at.min.y..=at.max.y).contains(&bounds.center().y)
    });
    for bounds in on_line {
        driver.rest_over(bounds.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        if !driver.widgets(asked.says).is_empty() {
            return true;
        }
    }
    false
}

/// A SKETCH CHANGED IN THE CAD AFTER ITS ENGRAVING IS SAID ONCE AND MARKS ITS ROW: the line engraved, the CAD worked
/// in, the sketch opened and a second line drawn on from the end of the first - their run is longer now - and finished:
/// one warning that the sketch of the engraving changed, said once, and the row of the engraving marked by it.
#[test]
fn a_sketch_changed_in_the_cad_after_its_engraving_is_said_once_and_marks_the_row_of_the_engraving() {
    let mut driver = crate::start("machining-engrave-changed");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    engrave_on_the_line(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    press_machining(&mut driver).expect("the CAD worked in");
    driver.open_row(AnyId::Sketch(last_sketch(&driver))).expect("the sketch opened");
    driver.settle().expect("the program comes to rest");
    let said = driver.harness().told_count();
    qymcad_harness::lines(&mut driver, &[Point2 { x: 25.0, y: 5.0 }, Point2 { x: 25.0, y: 15.0 }]).expect("drawn");
    driver.finish_open().expect("the sketch finished");
    driver.settle().expect("the rebuild lands");
    let warned = driver.harness().words_since_in(said, qymcad_phrase::Tone::Warning);
    let words = driver.harness().say(&Phrase::new(key!("cam-curves-changed")));
    assert_eq!(warned, vec![words.clone()], "one warning, of the sketch of the engraving changed");
    let settled = driver.harness().told_count();
    driver.settle().expect("frames after the rebuild");
    assert_eq!(driver.harness().words_since(settled), Vec::<String>::new(), "the change is said once");
    press_machining(&mut driver).expect("the Machining worked in");
    let row = qymcad_harness::plan_row_words(&driver, key!("cam-plan-engrave-row"), 1);
    let marked = row_marked(&mut driver, &MarkAsked { row: &row, says: &words });
    assert!(marked, "the row of the engraving has no mark that says the change");
    driver.quit();
}

/// The part `part` of the assembly moved to 25 along X by its card, in the CAD.
pub(crate) fn put_at_25(driver: &mut Driver, part: Id<ComponentRec>) {
    put_along(driver, part, PutAlong { axis: qymcad_doc::Axis3::X, to: "25" });
}

/// Where a part is moved along an axis of its assembly, as typed.
#[derive(Clone, Copy)]
pub(crate) struct PutAlong<'a> {
    pub(crate) axis: qymcad_doc::Axis3,
    pub(crate) to: &'a str,
}

/// The part `part` of the assembly moved by its card, in the CAD.
pub(crate) fn put_along(driver: &mut Driver, part: Id<ComponentRec>, put: PutAlong<'_>) {
    driver.select_row(AnyId::Component(part)).expect("the row of the part");
    let caption = driver.say(put.axis.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &caption, text: put.to }).expect("the place of the part");
    driver.enter().expect("Enter");
    driver.settle().expect("moved");
}

/// The part `part` stepped into, a line from (70, 15) to (90, 15) of the sheet drawn on its face at `top`, and the part
/// left.
pub(crate) fn line_drawn_on(driver: &mut Driver, part: Id<ComponentRec>, top: &Aim) {
    driver.open_row(AnyId::Component(part)).expect("the part stepped into");
    driver.settle().expect("settled");
    qymcad_harness::sketch_on(driver, top.clone()).expect("a sketch on its top");
    let ends = [Point2 { x: 70.0, y: 15.0 }, Point2 { x: 90.0, y: 15.0 }];
    qymcad_harness::lines(driver, &ends).expect("the line drawn");
    driver.finish_open().expect("the sketch finished");
    driver.finish_open().expect("the part left");
    driver.settle().expect("settled");
}

/// THE CURVES OF A PART MOVED IN ITS ASSEMBLY ARE KEPT IN THE FRAME OF THE PART: of two blocks in an assembly, the
/// second moved 25 along X by its card, stepped into, a line drawn on its top and the part left; the second block
/// brought into the Machining and set up by its top, its line engraved - the plane the engraving keeps puts the line
/// 25 short of where it stands in the world along X, in the numbers of the part its copy is laid by.
#[test]
fn the_curves_of_a_part_moved_in_its_assembly_are_kept_in_the_frame_of_the_part() {
    use crate::assembly::{SECOND_TOP, parts};
    let mut driver = crate::start("machining-engrave-moved-part");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let second = *parts(&driver).get(1).expect("the second block");
    put_at_25(&mut driver, second);
    let top = Aim::Face(Point3 { x: SECOND_TOP.x + 25.0, ..SECOND_TOP });
    line_drawn_on(&mut driver, second, &top);
    let middle = Point2 { x: 80.0, y: 15.0 };
    let world = qymcad_harness::seen_on_last_sketch(&driver, middle).expect("the line seated");
    qymcad_harness::machining_on(&mut driver).expect("the Machining on");
    qymcad_harness::bring_in_at(&mut driver, &top).expect("the second block brought in");
    qymcad_harness::run_on(&mut driver, RunOn { aim: &top, command: code!("setup"), ends: RunEnds::Applied })
        .expect("set up");
    qymcad_harness::run_on_line(&mut driver, code!("engrave"), world).expect("Engrave taken and the line clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    let kept = cam_operations(&driver, |kind| match kind {
        OperationKind::Engrave(engrave) => Some(engrave.curves.plane.lift(middle)),
        OperationKind::Contour(_)
        | OperationKind::Pocket(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::VCarve(_)
        | OperationKind::Surface(_)
        | OperationKind::Chamfer(_) => None,
    });
    driver.quit();
    let wanted = Point3 { x: world.x - 25.0, ..world };
    assert!(
        kept.len() == 1 && kept[0].distance(wanted) < 1e-6,
        "the line is kept at {kept:?}, not at {wanted:?} in the frame of the part"
    );
}

/// A curve drawn on the top of the block: its tool of the sketch, the clicks that draw it, the places the curve drawn
/// must run through, the first of them clicked to engrave it, and whether the engraving keeps it as that curve.
struct CurveDrawn {
    what: &'static str,
    tool: qymcad_tool::Code,
    clicks: Vec<Point2>,
    through: Vec<Point2>,
    kept: fn(&qymcad_curve2::Curve) -> bool,
}

/// A curve of every kind, side by side on the top of the block of 40 x 30. The places each runs through are the clicks
/// its tool draws it by and the places of the formula of its kind.
fn one_curve_of_each_kind() -> Vec<CurveDrawn> {
    use qymcad_curve2::Curve;
    let at = |x: f64, y: f64| Point2 { x, y };
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let nodes = vec![at(28.0, 12.0), at(31.0, 18.0), at(34.0, 12.0), at(37.0, 18.0)];
    vec![
        CurveDrawn {
            what: "a line",
            tool: code!("line"),
            clicks: vec![at(3.0, 4.0), at(17.0, 6.0)],
            through: vec![at(10.0, 5.0), at(3.0, 4.0), at(17.0, 6.0)],
            kept: |curve| matches!(curve, Curve::Line(_)),
        },
        CurveDrawn {
            what: "an arc",
            tool: code!("arc"),
            clicks: vec![at(24.0, 3.0), at(30.0, 3.0), at(24.0, 9.0)],
            through: vec![at(24.0 + 6.0 * half, 3.0 + 6.0 * half), at(30.0, 3.0), at(24.0, 9.0)],
            kept: |curve| matches!(curve, Curve::Round(_)),
        },
        CurveDrawn {
            what: "a circle",
            tool: code!("circle"),
            clicks: vec![at(8.0, 20.0), at(13.0, 20.0)],
            through: vec![at(8.0 + 5.0 * half, 20.0 + 5.0 * half), at(3.0, 20.0), at(8.0, 15.0), at(13.0, 20.0)],
            kept: |curve| matches!(curve, Curve::Round(_)),
        },
        CurveDrawn {
            what: "an ellipse",
            tool: code!("ellipse"),
            clicks: vec![at(21.0, 23.0), at(27.0, 23.0), at(21.0, 26.0)],
            through: vec![at(21.0 + 6.0 * half, 23.0 + 3.0 * half), at(15.0, 23.0), at(21.0, 20.0), at(21.0, 26.0)],
            kept: |curve| matches!(curve, Curve::Oval(_)),
        },
        CurveDrawn {
            what: "a spline",
            tool: code!("spline"),
            clicks: nodes.clone(),
            through: nodes.into_iter().skip(1).collect(),
            kept: |curve| matches!(curve, Curve::Spline(_)),
        },
    ]
}

/// A CURVE OF EVERY KIND IS ENGRAVED AS IT IS DRAWN: a line, an arc, a circle, an ellipse and a spline of one sketch on
/// the top of the block, each clicked with "Engrave" in hand and applied - five engravings, each keeping the curve of
/// its own kind, its cut passing through every place the curve was drawn through, half a millimetre under the top.
#[test]
fn a_curve_of_every_kind_is_engraved_as_it_is_drawn_half_a_millimetre_under_it() {
    let height = qymcad_tool::kit::BLOCK.height;
    let drawn = one_curve_of_each_kind();
    let mut driver = crate::start("machining-engrave-kinds");
    Fixture::BlockOnSetup.build(&mut driver).expect("the block on its setup");
    press_machining(&mut driver).expect("the CAD worked in");
    driver.clear_selection().expect("nothing selected");
    qymcad_harness::sketch_on(&mut driver, Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("a sketch on the top");
    for curve in &drawn {
        let tool = driver.tool("sketch", curve.tool.clone()).expect("the tool of the curve");
        let clicks = curve.clicks.iter().copied().map(Aim::Sheet).collect();
        driver.use_tool(&qymcad_harness::ToolUse::drawn(tool, clicks)).expect(curve.what);
    }
    driver.finish_open().expect("the sketch finished");
    driver.clear_selection().expect("nothing selected");
    press_machining(&mut driver).expect("the Machining worked in");
    driver.settle().expect("the program comes to rest");
    for curve in &drawn {
        let on = Point3 { x: curve.through[0].x, y: curve.through[0].y, z: height };
        qymcad_harness::run_on_line(&mut driver, code!("engrave"), on).expect(curve.what);
        crate::machining::enter(&mut driver);
        // "Engrave" stays in hand for the next curve: put down, so each is taken by the command afresh
        driver.put_down().expect("the tool put down");
        driver.clear_selection().expect("nothing selected");
    }
    let section = crate::machining::cam_section(&driver);
    let made: Vec<_> = section.operations().collect();
    assert_eq!(made.len(), drawn.len(), "not one engraving a curve");
    for (curve, entry) in drawn.iter().zip(made) {
        let what = curve.what;
        let OperationKind::Engrave(engrave) = &entry.op.kind else { panic!("{what}: no engraving") };
        let kept: Vec<_> = engrave.curves.runs.iter().flat_map(|run| &run.curves).collect();
        assert!(!kept.is_empty() && kept.iter().all(|one| (curve.kept)(one)), "{what} is kept as {kept:?}");
        let runs = crate::machining::path_in_world(&section, entry).into_iter();
        let cuts: Vec<_> = runs.filter(|run| run.kind == qymcad_toolpath::RunKind::Cut).collect();
        for p in cuts.iter().flat_map(|run| &run.points) {
            assert!((p.z - (height - 0.5)).abs() < 1e-6, "{what}: a cut at {} is not half a millimetre deep", p.z);
        }
        for place in &curve.through {
            let off = cuts.iter().flat_map(|run| run.points.windows(2)).map(|pair| {
                let flat = |p: Point3| Point2 { x: p.x, y: p.y };
                qymcad_curve2::Segment2 { from: flat(pair[0]), to: flat(pair[1]) }.distance(*place)
            });
            let off = off.fold(f64::INFINITY, f64::min);
            assert!(off < 0.02, "{what}: the cut passes {off} from {place:?}");
        }
    }
    driver.quit();
}

/// AN ENGRAVING OF A SKETCH WHOSE SUPPORT IS GONE CUTS ON: the line engraved, the extrusion of the block deleted alone
/// in the CAD and the sketch left where it stood - the curves of the engraving and its path are the ones they were.
#[test]
fn an_engraving_keeps_its_curves_and_its_path_when_the_support_of_its_sketch_is_gone() {
    let mut driver = crate::start("machining-engrave-seat-lost");
    Fixture::LinedBlockOnSetup.build(&mut driver).expect("the block with a line on its setup");
    engrave_on_the_line(&mut driver);
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
    driver.clear_selection().expect("the selection let go");
    let curves = |driver: &Driver| {
        cam_operations(driver, |kind| {
            Some(kind.curves().into_iter().cloned().collect::<Vec<qymcad_cam::CurvesTaken>>())
        })
    };
    let before = curves(&driver);
    let drawn = crate::machining_tree::path_points(&driver);
    press_machining(&mut driver).expect("the CAD worked in");
    crate::seat_lost::extrusion_deleted_alone(&mut driver);
    driver.press_words(&driver.say(key!("seat-lost-leave"))).expect("the sketch left as it is");
    driver.settle().expect("the rebuild lands");
    press_machining(&mut driver).expect("the Machining worked in");
    driver.settle().expect("the program comes to rest");
    let after = curves(&driver);
    let still = crate::machining_tree::path_points(&driver);
    driver.quit();
    assert!(!drawn.is_empty(), "GUARD: the path of the engraving is drawn");
    assert_eq!(after, before, "the curves of the engraving changed with the support of the sketch");
    assert_eq!(still, drawn, "the path of the engraving is another one");
}
