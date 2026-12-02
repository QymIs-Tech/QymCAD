//! THE PART'S TOOLS OF A PROFILE driven through the window and read against the released program: the extrusion, the
//! revolution, the sweep and the loft - what they wait for, what they take at once, what a click on a contour does,
//! what Enter and Esc do on the way.

use qymcad_doc::{AnyId, FeatureCode, FeatureKind};
use qymcad_harness::{Driver, End, NewDoc, ToolUse};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Tone, key};
use qymcad_tool::{Aim, Borrows, ChoiceKey, Gate, ModeKey, ViewRequest, code};

use crate::start;

mod command;
mod extrude;
mod others;

/// The rectangle of the plate, mm, from the origin.
const PLATE: Point2 = Point2 { x: 40.0, y: 30.0 };
/// The hole of the plate: its centre and radius, mm.
const HOLE_CENTRE: Point2 = Point2 { x: 20.0, y: 15.0 };
pub(crate) const HOLE_RADIUS: f64 = 5.0;
/// A point of the ring between the rectangle and the hole, on the plane XY.
const RING: Point3 = Point3 { x: 5.0, y: 5.0, z: 0.0 };
/// A point inside the hole.
const IN_HOLE: Point3 = Point3 { x: 20.0, y: 15.0, z: 0.0 };
/// A point of the plane XY far from both contours.
const PAST: Point3 = Point3 { x: -60.0, y: -60.0, z: 0.0 };

/// A sketch of the part opened on the plane whose row reads `plane`, drawn by `draw`, finished.
pub(crate) fn sketch(driver: &mut Driver, plane: Aim, draw: impl FnOnce(&mut Driver)) {
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    let using = ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![plane], Vec::new()) };
    match driver.use_tool(&using) {
        Err(qymcad_harness::DriverError::NotTaken { .. }) => {}
        done => done.expect("the sketch opened"),
    }
    if driver.tool_in_hand().is_some() && driver.view().expect("the view").sketch.is_none() {
        driver.enter().expect("Enter");
    }
    driver.put_down().expect("the sketch tool put down");
    draw(driver);
    driver.finish_open().expect("the sketch finished");
}

/// The base plane XY clicked in the view where its square stands in front of the other two.
pub(crate) const PLANE_XY: Aim = Aim::Space(Point3 { x: 15.0, y: -15.0, z: 0.0 });
/// The base plane XZ clicked in the view on the side of the camera's eye.
pub(crate) const PLANE_XZ: Aim = Aim::Space(Point3 { x: 15.0, y: 0.0, z: 15.0 });

/// The base plane YZ clicked in the view on the side of the camera's eye, in front of the plane XZ.
pub(crate) const PLANE_YZ: Aim = Aim::Space(Point3 { x: 0.0, y: -15.0, z: 15.0 });

/// A rectangle drawn from the origin to `to` and a circle about `centre`.
fn plate_with_hole(driver: &mut Driver) {
    let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
    let corners = vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 }), Aim::Sheet(PLATE)];
    driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the rectangle drawn");
    let circle = driver.tool("sketch", code!("circle")).expect("the circle");
    let rim = Point2 { x: HOLE_CENTRE.x + HOLE_RADIUS, y: HOLE_CENTRE.y };
    driver.use_tool(&ToolUse::drawn(circle, vec![Aim::Sheet(HOLE_CENTRE), Aim::Sheet(rim)])).expect("the circle");
}

/// An open line of the sketch.
fn open_line(driver: &mut Driver) {
    let line = driver.tool("sketch", code!("line")).expect("the line");
    let ends = vec![Aim::Sheet(Point2 { x: -40.0, y: 10.0 }), Aim::Sheet(Point2 { x: -10.0, y: 40.0 })];
    driver.use_tool(&ToolUse::drawn(line, ends)).expect("the line drawn");
}

/// The sketches of the part, oldest first.
pub(crate) fn sketches(driver: &Driver) -> Vec<AnyId> {
    driver.harness().read(|read| read.doc().sketches().ids().map(AnyId::Sketch).collect()).unwrap_or_default()
}

/// A click on the row of `item` in the tree, the tool in hand kept.
fn click_row(driver: &mut Driver, item: AnyId) {
    let words = driver.row_words(item).expect("the words of the row");
    driver.click_aim(&Aim::Named(words)).expect("the row clicked");
    driver.settle().expect("settled");
}

/// The words the tool in hand waits with, if it waits.
fn waits_with(driver: &Driver) -> Option<String> {
    let notice = driver.harness().held(|tool| match tool.gate() {
        Gate::Waiting(notice) => Some(notice.phrase),
        Gate::Open | Gate::Checking | Gate::Refused(_) | Gate::Applying => None,
    });
    notice.flatten().map(|phrase| driver.harness().say(&phrase))
}

/// The last thing the program said in the tone of a refusal, and how many such it said in all.
pub(crate) fn refusals(driver: &Driver) -> Vec<String> {
    driver.harness().told().into_iter().filter(|told| told.tone == Tone::Refusal).map(|told| told.words).collect()
}

/// Whether the tool in hand shows the sheet of a sketch flat.
fn flat(driver: &Driver) -> bool {
    driver.harness().held(|tool| matches!(tool.derived.borrows, Borrows::View(ViewRequest::Flat(_)))).unwrap_or(false)
}

/// The words of the catalogue entry `key`.
fn words(driver: &Driver, key: qymcad_phrase::Key) -> String {
    driver.say(key)
}

/// A new part with the plate and its hole on XY and an open line on XZ.
fn plate_and_line(name: &str) -> Driver {
    let mut driver = start(name);
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XY, plate_with_hole);
    sketch(&mut driver, PLANE_XZ, open_line);
    driver.clear_selection().expect("nothing selected");
    driver
}

/// The arrows the tool in hand lays, each with where it stands and the way it points.
fn arrows(driver: &Driver) -> Vec<qymcad_tool::HandlePlace> {
    driver.harness().held(|tool| tool.derived.handles.clone()).unwrap_or_default()
}

/// The arrow `handle` of the tool in hand: where it stands and the way it points.
fn arrow_of(driver: &Driver, handle: &str) -> Option<qymcad_tool::HandlePlace> {
    arrows(driver).into_iter().find(|place| place.handle.as_str() == handle)
}

/// Whether `place` stands at `at` and points along `dir`, within a thousandth.
fn arrow_stands(place: Option<&qymcad_tool::HandlePlace>, at: Point3, dir: qymcad_math::Vec3) -> bool {
    place.is_some_and(|place| place.at.distance(at) < 1e-3 && (place.dir.get() - dir).length() < 1e-3)
}

/// What the tool in hand says on its plate, in words.
fn tool_says(driver: &Driver) -> Vec<String> {
    driver
        .harness()
        .held(|tool| tool.derived.says.iter().map(|notice| driver.harness().say(&notice.phrase)).collect())
        .unwrap_or_default()
}

/// A triangle on XY: a polygon of three sides about the middle of the plate, its first corner straight above it.
fn triangle(driver: &mut Driver) {
    let polygon = driver.tool("sketch", code!("polygon")).expect("the polygon");
    driver.take(&polygon).expect("the polygon taken");
    let sides = qymcad_tool::FieldKey::new("sides").expect("a field key");
    driver.type_field(&sides, "3").expect("three sides typed");
    driver.click_aim(&Aim::Sheet(HOLE_CENTRE)).expect("the middle clicked");
    driver.click_aim(&Aim::Sheet(Point2 { x: HOLE_CENTRE.x, y: HOLE_CENTRE.y + 10.0 })).expect("the corner clicked");
    driver.put_down().expect("the polygon put down");
}

/// The block 40 x 30 x 10 from the origin with a finished sketch on its top holding a circle of 5 about its middle.
pub(crate) fn block_with_circle_on_top(name: &str) -> Driver {
    let mut driver = start(name);
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let top = Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 });
    sketch(&mut driver, top, |driver| {
        let circle = driver.tool("sketch", code!("circle")).expect("the circle");
        let rim = Point2 { x: HOLE_CENTRE.x + HOLE_RADIUS, y: HOLE_CENTRE.y };
        driver.use_tool(&ToolUse::drawn(circle, vec![Aim::Sheet(HOLE_CENTRE), Aim::Sheet(rim)])).expect("the circle");
    });
    driver
}

/// The length of the last extrusion of the part to a length, as stored: its sign is its side.
fn last_length(driver: &Driver) -> Option<f64> {
    match last_extent(driver) {
        Some(qymcad_doc::Extent::Length { value }) => match value.input() {
            qymcad_doc::ValueInput::Literal(number) => Some(*number),
            qymcad_doc::ValueInput::Formula(_) => None,
        },
        _ => None,
    }
}

/// The extent of the last extrusion of the part, as stored.
pub(crate) fn last_extent(driver: &Driver) -> Option<qymcad_doc::Extent> {
    match last_kind(driver, FeatureCode::Prism) {
        Some(FeatureKind::Prism(prism)) => Some(prism.extent),
        _ => None,
    }
}

/// The kind of the last node of `code` the part holds.
pub(crate) fn last_kind(driver: &Driver, code: FeatureCode) -> Option<FeatureKind> {
    let Ok(AnyId::Node(node)) = driver.last_node(Some(code)) else { return None };
    driver.harness().read(|read| read.doc().node(node).map(|node| node.kind.clone())).flatten()
}

/// How many bodies the last node of `code` built.
fn bodies_of(driver: &Driver, code: FeatureCode) -> usize {
    let Ok(AnyId::Node(node)) = driver.last_node(Some(code)) else { return 0 };
    driver.harness().read(|read| read.derived().bodies().keys().filter(|key| key.node == node).count()).unwrap_or(0)
}
