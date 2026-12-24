//! The clipboard of a sketch driven by hand, in real frames: a copy or a cut given by its key and by the Edit menu asks
//! for the base point and, clicked, fills the clipboard with the sketch as it was; the insert brings the geometry held
//! by that point, a click lays it, again and again, into this sketch or another, a rectangle still a rectangle. A copy
//! given with a drawing tool in hand puts the tool down first, a half-built curve with it; a copy with nothing picked
//! keeps the tool.

use qymcad_doc::{Id, SketchRec};
use qymcad_harness::{ClipKey, Driver, End, Fixture, ToolUse};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use crate::start;

/// How a command of the clipboard is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By {
    /// Ctrl+C, Ctrl+X, Ctrl+V.
    Keys,
    /// Edit -> Copy, Cut, Insert.
    Menu,
}

/// A command of the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Clip {
    Copy,
    Cut,
    Paste,
}

/// What a sketch holds, counted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    curves: usize,
    figures: usize,
}

fn open_sketch(driver: &mut Driver) -> Id<SketchRec> {
    driver.view().expect("the view").sketch.expect("a sketch is open")
}

fn held(driver: &Driver, sketch: Id<SketchRec>) -> Held {
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map(|held| Held { curves: held.entities.len(), figures: held.figures.len() })
        })
        .flatten()
        .expect("the sketch is in the document")
}

/// Whether a point of `sketch` stands at `at`.
fn point_at(driver: &Driver, sketch: Id<SketchRec>, at: Point2) -> bool {
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).is_some_and(|held| held.points.iter().any(|point| point.at.distance(at) < 1e-6))
        })
        .expect("the program runs")
}

fn give(driver: &mut Driver, clip: Clip, by: By) {
    match by {
        // the keys as the windowing layer reports them: events of their own, a paste only with text to paste
        By::Keys => {
            let key = match clip {
                Clip::Copy => ClipKey::Copy,
                Clip::Cut => ClipKey::Cut,
                Clip::Paste => ClipKey::Paste,
            };
            driver.clip_key(key).expect("the key is given");
        }
        By::Menu => {
            let item = match clip {
                Clip::Copy => key!("menu-copy"),
                Clip::Cut => key!("menu-cut"),
                Clip::Paste => key!("win-insert"),
            };
            driver.menu(&[key!("menu-edit"), item]).expect("the Edit menu holds the item");
        }
    }
    driver.settle().expect("the program comes to rest");
}

fn click(driver: &mut Driver, at: Point2) {
    driver.click_aim(&Aim::Sheet(at)).expect("the click lands on the sheet");
}

fn select_all(driver: &mut Driver) {
    driver.key_with(egui::Key::A, egui::Modifiers::COMMAND).expect("Ctrl+A");
}

/// The code of the tool in hand.
fn in_hand(driver: &Driver) -> Option<String> {
    driver.tool_in_hand().map(|tool| tool.tool.to_string())
}

/// How a copy is given and how its paste is.
#[derive(Clone, Copy, Debug)]
struct Ways {
    copy: By,
    paste: By,
}

#[test]
fn a_copy_fills_the_clipboard_by_its_base_point_and_an_insert_lays_it_again_and_again() {
    let mut faults: Vec<String> = Vec::new();
    // the keys and the menu each alone, and a copy from the menu pasted by the keys: the mark the menu's copy puts
    // in the clipboard of the system is what lets the toolkit report the Ctrl+V after it
    let ways = [
        Ways { copy: By::Keys, paste: By::Keys },
        Ways { copy: By::Menu, paste: By::Menu },
        Ways { copy: By::Menu, paste: By::Keys },
    ];
    for way in ways {
        let mut driver = start(&format!("clip-copy-{:?}-{:?}", way.copy, way.paste));
        Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle is drawn");
        let sketch = open_sketch(&mut driver);
        let first = held(&driver, sketch);
        select_all(&mut driver);
        give(&mut driver, Clip::Copy, way.copy);
        if in_hand(&driver).is_none() {
            faults.push(format!("{way:?}: the copy asked for no base point"));
        }
        click(&mut driver, Point2 { x: 0.0, y: 0.0 });
        if held(&driver, sketch) != first || in_hand(&driver).is_some() {
            faults.push(format!(
                "{way:?}: the base point clicked - the sketch holds {:?}, not {first:?}; in hand {:?}",
                held(&driver, sketch),
                in_hand(&driver)
            ));
            driver.quit();
            continue;
        }
        for (laid, at) in [Point2 { x: 60.0, y: 0.0 }, Point2 { x: 0.0, y: 50.0 }].into_iter().enumerate() {
            give(&mut driver, Clip::Paste, way.paste);
            if in_hand(&driver).is_none() {
                faults.push(format!("{way:?}: insert {} brought nothing to lay", laid + 1));
                break;
            }
            click(&mut driver, at);
            let now = held(&driver, sketch);
            let times = laid + 2;
            let want = Held { curves: first.curves * times, figures: first.figures * times };
            if now != want || !point_at(&driver, sketch, at) {
                faults.push(format!(
                    "{way:?}: insert {} at {at:?} - the sketch holds {now:?}, not {want:?}; a corner on the click {}",
                    laid + 1,
                    point_at(&driver, sketch, at)
                ));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a copy to the clipboard: {faults:#?}");
}

#[test]
fn a_cut_and_its_insert_leave_the_geometry_once_where_it_is_laid() {
    let mut faults: Vec<String> = Vec::new();
    for by in [By::Keys, By::Menu] {
        let mut driver = start(&format!("clip-cut-{by:?}"));
        Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle is drawn");
        let sketch = open_sketch(&mut driver);
        let first = held(&driver, sketch);
        select_all(&mut driver);
        give(&mut driver, Clip::Cut, by);
        click(&mut driver, Point2 { x: 0.0, y: 0.0 });
        give(&mut driver, Clip::Paste, by);
        let at = Point2 { x: 10.0, y: 10.0 };
        click(&mut driver, at);
        let now = held(&driver, sketch);
        if now != first || !point_at(&driver, sketch, at) || point_at(&driver, sketch, Point2 { x: 0.0, y: 30.0 }) {
            faults.push(format!("{by:?}: the cut laid back at {at:?} - the sketch holds {now:?}, not {first:?} moved"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a cut to the clipboard: {faults:#?}");
}

#[test]
fn a_copy_is_laid_into_another_sketch_and_the_first_is_left_as_it_was() {
    let mut driver = start("clip-other-sketch");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle is drawn");
    let first = open_sketch(&mut driver);
    let before = held(&driver, first);
    select_all(&mut driver);
    give(&mut driver, Clip::Copy, By::Keys);
    click(&mut driver, Point2 { x: 0.0, y: 0.0 });
    driver.finish_open().expect("the sketch is finished");
    let tool = driver.tool("part", code!("sketch")).expect("the part makes sketches");
    let on = Aim::Space(Point3 { x: 15.0, y: 0.0, z: 15.0 });
    driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![on], Vec::new()) }).expect("a sketch on XZ");
    if driver.tool_in_hand().is_some() && driver.view().expect("the view").sketch.is_none() {
        driver.enter().expect("Enter");
    }
    driver.put_down().expect("the tool is put down");
    let other = open_sketch(&mut driver);
    assert_ne!(other, first, "a second sketch is open");
    give(&mut driver, Clip::Paste, By::Keys);
    click(&mut driver, Point2 { x: 30.0, y: 30.0 });
    let laid = held(&driver, other);
    let quit_first = held(&driver, first);
    driver.quit();
    assert_eq!(laid, before, "the copy laid into another sketch is the rectangle as it was");
    assert_eq!(quit_first, before, "the first sketch changed");
}

/// What is in hand when the copy is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hand {
    /// The line tool, its first point laid, everything selected after it.
    HalfLineAllPicked,
    /// The line tool, its first point laid, nothing picked.
    HalfLineNothingPicked,
}

#[test]
fn a_copy_puts_a_drawing_tool_down_first_and_a_copy_of_nothing_keeps_it() {
    let mut faults: Vec<String> = Vec::new();
    for hand in [Hand::HalfLineAllPicked, Hand::HalfLineNothingPicked] {
        let mut driver = start(&format!("clip-tool-down-{hand:?}"));
        Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle is drawn");
        let sketch = open_sketch(&mut driver);
        let before = held(&driver, sketch);
        let line = driver.tool("sketch", code!("line")).expect("the line tool");
        driver.take(&line).expect("the line is taken");
        click(&mut driver, Point2 { x: 60.0, y: 60.0 });
        if hand == Hand::HalfLineAllPicked {
            select_all(&mut driver);
        }
        give(&mut driver, Clip::Copy, By::Keys);
        let now = in_hand(&driver);
        match hand {
            Hand::HalfLineAllPicked => {
                if now.as_deref() == Some("line") || now.is_none() {
                    faults.push(format!("{hand:?}: in hand after the copy: {now:?}, not the base point asked"));
                }
                click(&mut driver, Point2 { x: 0.0, y: 0.0 });
                if held(&driver, sketch) != before {
                    faults.push(format!("{hand:?}: the half-built line was left: {:?}", held(&driver, sketch)));
                }
            }
            Hand::HalfLineNothingPicked => {
                if now.as_deref() != Some("line") {
                    faults.push(format!("{hand:?}: a copy of nothing took the line away; in hand {now:?}"));
                }
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a copy with a tool in hand: {faults:#?}");
}

/// A SKETCH COPIED BY THE KEYS IS PASTED BY THE KEYS into the part worked in, beside the first: the rectangle's sketch
/// selected by its row, Ctrl+C and Ctrl+V, the part holds two sketches. Reported behaviour: a sketch could not be
/// copied and pasted.
#[test]
fn a_sketch_copied_by_the_keys_is_pasted_by_the_keys() {
    let mut driver = start("sketch-copy-paste");
    Fixture::RectangleSketch.build(&mut driver).expect("the rectangle's sketch");
    driver.put_down().expect("nothing in hand");
    let count = |driver: &Driver| driver.harness().read(|read| read.doc().sketches().len()).unwrap_or_default();
    let sketch = driver.harness().read(|read| read.doc().sketches().ids().next()).flatten().expect("the sketch");
    driver.select_row(qymcad_doc::AnyId::Sketch(sketch)).expect("the sketch's row selected");
    let before = count(&driver);
    give(&mut driver, Clip::Copy, By::Keys);
    give(&mut driver, Clip::Paste, By::Keys);
    let after = count(&driver);
    driver.quit();
    assert_eq!(after, before + 1, "sketches before and after Ctrl+C and Ctrl+V");
}

/// A DATUM PLANE COPIED BY THE KEYS OPENS ITS COMMAND AGAIN ON PASTE, as a node copied does: the plane 30 above XY
/// selected by its row, Ctrl+C and Ctrl+V, the datum plane's tool is in hand. Reported behaviour: Ctrl+C did nothing on
/// a datum.
#[test]
fn a_datum_plane_copied_by_the_keys_opens_its_command_on_paste() {
    let mut driver = start("datum-copy-paste");
    Fixture::LoftSquares.build(&mut driver).expect("a datum plane 30 above XY");
    driver.put_down().expect("nothing in hand");
    let qymcad_doc::AnyId::Node(node) = driver.last_node(Some(qymcad_doc::FeatureCode::Plane)).expect("the plane")
    else {
        panic!("the plane is a node")
    };
    driver.select_row(qymcad_doc::AnyId::Node(node)).expect("the plane's row selected");
    give(&mut driver, Clip::Copy, By::Keys);
    give(&mut driver, Clip::Paste, By::Keys);
    let tool = in_hand(&driver);
    driver.quit();
    assert!(tool.as_deref().is_some_and(|t| t.contains("plane")), "the tool in hand after Ctrl+V: {tool:?}");
}

/// A COPY OF NOTHING IN A SKETCH SAYS WHAT TO PICK, as the released copy said: the sketch open with nothing selected,
/// Ctrl+C tells "Select the sketch entities to copy". Reported behaviour: Ctrl+C said nothing.
#[test]
fn a_copy_of_nothing_in_a_sketch_says_what_to_pick() {
    let mut driver = start("copy-of-nothing");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    driver.put_down().expect("nothing in hand");
    driver.escape().expect("nothing selected");
    let words = driver.say(key!("g-pick-for-copy"));
    give(&mut driver, Clip::Copy, By::Keys);
    let told = driver.harness().told_since(0).into_iter().any(|told| told.words.contains(&words));
    driver.quit();
    assert!(told, "Ctrl+C with nothing selected did not say {words:?}");
}

/// A SKETCH COPIED IS PASTED ONTO THE FACE PICKED AT THE PASTE, as a sketch is pasted onto a plane or a face selected
/// in the pro-CAD programs: the block's sketch on XY selected by its row, Ctrl+C, the top face of the block clicked,
/// Ctrl+V - the new sketch lies on that face. Reported behaviour: a sketch could not be pasted onto another plane.
#[test]
fn a_sketch_copied_is_pasted_onto_the_face_picked_at_the_paste() {
    let mut driver = start("sketch-paste-onto-face");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.put_down().expect("nothing in hand");
    let sketches = |driver: &Driver| {
        driver.harness().read(|read| read.doc().sketches().ids().collect::<Vec<_>>()).unwrap_or_default()
    };
    let before = sketches(&driver);
    let sketch = *before.first().expect("the sketch of the block");
    driver.select_row(qymcad_doc::AnyId::Sketch(sketch)).expect("the sketch's row selected");
    give(&mut driver, Clip::Copy, By::Keys);
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top face clicked");
    give(&mut driver, Clip::Paste, By::Keys);
    let made: Vec<_> = sketches(&driver).into_iter().filter(|id| !before.contains(id)).collect();
    let plane = made.first().and_then(|id| {
        driver.harness().read(|read| read.doc().sketch(*id).map(|record| record.plane.clone())).flatten()
    });
    driver.quit();
    assert!(
        matches!(plane, Some(qymcad_doc::SketchPlane::Face { .. })),
        "the sketch pasted lies on {plane:?}, not on the face picked"
    );
}

/// What follows the pointer in the colour of the clipboard: its lines and its marks.
#[derive(Debug, Default, PartialEq)]
struct ClipDrawn {
    /// The lines drawn in the colour of the clipboard.
    lines: usize,
    /// The marks drawn in it, where they stand on the sheet.
    marks: Vec<Point2>,
}

/// What the tool in hand draws in the colour of the clipboard with the pointer resting over `at` of the sheet.
fn clip_drawn(driver: &mut Driver, at: Point2) -> ClipDrawn {
    use qymcad_raster::{Anchor, Overlay, OverlayRole};
    let pos = driver.aim(&Aim::Sheet(at)).expect("the sheet on screen");
    driver.rest_over(pos);
    driver
        .harness()
        .held(|held| {
            let mut drawn = ClipDrawn::default();
            for item in held.follow.ghost().map(|ghost| ghost.items.as_slice()).unwrap_or_default() {
                match item {
                    Overlay::Lines { role: OverlayRole::Clip, .. }
                    | Overlay::Curves { role: OverlayRole::Clip, .. } => drawn.lines += 1,
                    Overlay::Glyph { at: Anchor::Sketch { at, .. }, role: OverlayRole::Clip, .. } => {
                        drawn.marks.push(*at);
                    }
                    Overlay::Lines { .. }
                    | Overlay::Faces { .. }
                    | Overlay::Triangles { .. }
                    | Overlay::Region { .. }
                    | Overlay::Glyph { .. }
                    | Overlay::Text { .. }
                    | Overlay::Layout { .. }
                    | Overlay::Kept(_)
                    | Overlay::Curves { .. }
                    | Overlay::ScreenLines { .. } => {}
                }
            }
            drawn
        })
        .unwrap_or_default()
}

/// A COPY SHOWS WHAT IT HOLDS AND WHERE ITS BASE POINT GOES, AND AN INSERT WHERE IT LAYS IT, in the colour of the
/// clipboard: the line picked and Ctrl+C, the pointer by the end (0, 20) of the upright line - the line drawn over
/// itself and a cross at that end, snapped as a click of the base point snaps; the line copied and Insert from the Edit
/// menu, the pointer over (50, 0) - the line laid there and a dot at its base point, in its document and in a sketch of
/// another one.
/// Reported behaviour: a copy waiting for its base point showed nothing, and an insert drew its ghost as a line of the
/// sketch with no point.
#[test]
fn a_copy_shows_what_it_holds_and_an_insert_where_it_lays_it() {
    let mut faults = Vec::new();
    let mut driver = start("copy-shows-what-it-holds");
    Fixture::LineAndAxisPicked.build(&mut driver).expect("a line picked");
    give(&mut driver, Clip::Copy, By::Keys);
    let held = clip_drawn(&mut driver, Point2 { x: 0.4, y: 19.6 });
    driver.quit();
    if held.lines != 1
        || held.marks.len() != 1
        || held.marks.iter().any(|at| at.distance(Point2 { x: 0.0, y: 20.0 }) > 1e-6)
    {
        faults.push(format!("the copy waiting for its base point drew {held:?}"));
    }
    for origin in [qymcad_doc::Origin::ThisDocument, qymcad_doc::Origin::OtherDocument] {
        let mut driver = start("insert-shows-where-it-lays");
        Fixture::LineAndAxisCopied.build(&mut driver).expect("a line copied");
        if origin == qymcad_doc::Origin::OtherDocument {
            driver.new_document(qymcad_harness::NewDoc::Part).expect("another document");
            qymcad_harness::sketch_on(&mut driver, qymcad_harness::plane_xy()).expect("a sketch of it");
        }
        // the fixture copied by the tool, not by the keys: the windowing layer gives no paste key without text to paste
        give(&mut driver, Clip::Paste, By::Menu);
        let laid = clip_drawn(&mut driver, Point2 { x: 50.0, y: 0.0 });
        driver.quit();
        if laid.lines != 1
            || laid.marks.len() != 1
            || laid.marks.iter().any(|at| at.distance(Point2 { x: 50.0, y: 0.0 }) > 1e-6)
        {
            faults.push(format!("{origin:?}: the insert following the pointer drew {laid:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SUB-ASSEMBLY COPIED BY THE KEYS IS PASTED BESIDE IT, NOT INTO IT: the block in a part of a sub-assembly, the
/// sub-assembly selected, Ctrl+C and Ctrl+V: the root holds two sub-assemblies of one part each. Reported behaviour:
/// a sub-assembly could not be copied properly - pasted while still selected, the copy went inside it.
#[test]
fn a_subassembly_copied_by_the_keys_is_pasted_beside_it_not_into_it() {
    let mut driver = start("clip-subassembly");
    let setup =
        qymcad_harness::Setup { place: qymcad_harness::Place::Subassembly, parameter: qymcad_harness::Parameter::None };
    Fixture::Block.build_in(&mut driver, setup).expect("the block in a sub-assembly");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let sub = driver
        .harness()
        .read(|read| {
            read.doc()
                .components()
                .store()
                .iter()
                .find(|c| c.kind == qymcad_doc::ComponentKind::Assembly && c.parent.is_some())
                .map(|c| c.id)
        })
        .flatten()
        .expect("the sub-assembly");
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    give(&mut driver, Clip::Copy, By::Keys);
    give(&mut driver, Clip::Paste, By::Keys);
    driver.settle().expect("settled");
    let held = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let components = doc.components();
            let inside = components.children(sub).count();
            let beside = components
                .store()
                .iter()
                .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly && c.parent.is_some() && c.id != sub)
                .filter(|c| c.parent == doc.component(sub).and_then(|s| s.parent))
                .count();
            [inside, beside]
        })
        .unwrap_or_default();
    driver.quit();
    assert_eq!(held, [1, 1], "the original holds [children], beside it stand [copies]");
}
