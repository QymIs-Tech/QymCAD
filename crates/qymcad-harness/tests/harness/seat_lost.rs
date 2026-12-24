//! The question when a step takes away the support of a sketch or a datum, from the click: a sketch with a circle, or
//! a datum plane, on the top of the block, the extrusion of the block deleted alone from its row - the window asks
//! about it, and "Make a plane here" seats the sketch on a datum plane where it stood, or fixes the datum where it
//! stood, no longer marked.

use qymcad_doc::{FeatureCode, FeatureKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::key;
use qymcad_rebuild::NodeNote;

use crate::start;

/// The sketches standing without their support, and the datum planes the document holds.
struct Stands {
    lost: usize,
    planes: usize,
}

/// What stands now.
fn stands(driver: &Driver) -> Stands {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let lost = doc
                .timeline()
                .in_order()
                .filter(|node| matches!(node.kind, FeatureKind::Sketch(_)))
                .filter(|node| {
                    read.derived().node(node.id).is_some_and(|built| built.notes.contains(&NodeNote::SeatLost))
                })
                .count();
            Stands { lost, planes: doc.planes().iter().count() }
        })
        .unwrap_or(Stands { lost: usize::MAX, planes: usize::MAX })
}

/// An answer to the question about a sketch whose support is gone.
#[derive(Clone, Copy, Debug)]
enum Answer {
    /// "Make a plane here".
    Plane,
    /// "Leave it".
    Leave,
    /// "Pick the support again".
    Repick,
}

/// The sketch on the top of the block with a circle, finished, the extrusion of the block deleted alone from its row:
/// the sketch stands without its support. The sketch's id.
pub(crate) fn sketch_left_without_support(driver: &mut Driver) -> qymcad_doc::AnyId {
    Fixture::SketchOnBlockTop.build(driver).expect("the sketch on the top of the block");
    crate::circle_drawn(driver, Point2 { x: 20.0, y: 15.0 }, 4.0);
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let node = driver.last_node(Some(FeatureCode::Sketch)).expect("the sketch");
    // the record the node holds its place for: what a tool takes and what the selection holds
    let held = driver.harness().read(|read| {
        let qymcad_doc::AnyId::Node(node) = node else { return None };
        read.doc().node(node).and_then(|node| qymcad_doc::held_by(&node.kind))
    });
    let sketch = held.flatten().expect("the sketch's record");
    extrusion_deleted_alone(driver);
    sketch
}

/// The extrusion of the block deleted alone from its row: its part stepped into first when it is not worked in, the
/// row pressed, Delete, and the delete answered yes, alone.
pub(crate) fn extrusion_deleted_alone(driver: &mut Driver) {
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion of the block");
    // the row of the extrusion stands in the tree of its part: the part stepped into first when it is not worked in
    let elsewhere = driver
        .harness()
        .read(|read| {
            let qymcad_doc::AnyId::Node(node) = extrusion else { return None };
            let part = read.doc().node(node)?.part;
            let worked_in = qymcad_ops::component_worked_in(read.doc(), read.context());
            (part != worked_in).then_some(part)
        })
        .flatten();
    if let Some(part) = elsewhere {
        driver.open_row(qymcad_doc::AnyId::Component(part)).expect("the part stepped into");
        driver.settle().expect("settled");
    }
    driver.select_row(extrusion).expect("the row of the extrusion pressed");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.enter().expect("the delete answered yes, alone");
    driver.settle().expect("settled");
    driver.calm_frames();
}

/// THE SUPPORT OF A SKETCH TAKEN AWAY IS ASKED ABOUT, AND EACH ANSWER DOES WHAT IT SAYS, from the click: the sketch on
/// the top of the block with a circle; the extrusion's row selected, Delete and Enter delete it alone - the window
/// shows "The support of the sketch is gone". "Make a plane here": one datum plane more, no sketch marked. "Leave it":
/// the sketch stays marked where it stood, no plane made. "Pick the support again": the command that seats a sketch in
/// hand holding the sketch, waiting for a face, no plane made. Every answer lets the question go. Reported behaviour: a
/// sketch whose face was gone stood marked with no question.
#[test]
fn the_support_of_a_sketch_taken_away_is_asked_about_and_each_answer_does_what_it_says() {
    let mut faults = Vec::new();
    for answer in [Answer::Plane, Answer::Leave, Answer::Repick] {
        let mut driver = start(&format!("seat-lost-{answer:?}"));
        let sketch = sketch_left_without_support(&mut driver);
        let before = stands(&driver);
        let title = driver.say(key!("win-seat-lost"));
        let asked = driver.widgets(&title).iter().any(|node| node.bounds.is_some());
        let words = match answer {
            Answer::Plane => key!("seat-lost-plane"),
            Answer::Leave => key!("seat-lost-leave"),
            Answer::Repick => key!("seat-lost-repick"),
        };
        let words = driver.say(words);
        let pressed = driver.press_words(&words);
        driver.settle().expect("settled");
        driver.calm_frames();
        let after = stands(&driver);
        let still = driver.widgets(&title).iter().any(|node| node.bounds.is_some());
        // the command that seats a sketch takes the sketch selected into its slot at once and waits for a face
        let held = qymcad_tool::SlotValue::Item(qymcad_select::Picked::whole(qymcad_doc::ItemRef::Record(sketch)));
        let picked = driver
            .harness()
            .held(|tool| tool.spec.slots.iter().any(|slot| tool.state.values(&slot.key).contains(&held)))
            .unwrap_or(false);
        let in_hand = driver.tool_in_hand().is_some();
        driver.quit();
        let wanted = match answer {
            Answer::Plane => after.lost == 0 && after.planes == before.planes + 1,
            Answer::Leave => after.lost == 1 && after.planes == before.planes,
            Answer::Repick => after.planes == before.planes && picked && in_hand,
        };
        if !asked || pressed.is_err() || before.lost != 1 || still || !wanted {
            faults.push(format!(
                "{answer:?}: asked {asked}, pressed {pressed:?}, marked {} -> {}, planes {} -> {}, the question stays \
                 {still}, the sketch held by the tool {picked}, a tool in hand {in_hand}",
                before.lost, after.lost, before.planes, after.planes
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Whether a datum is marked as standing without its support.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Lost,
    Clear,
}

/// How a datum plane is given: as it was made, or by numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Given {
    AsMade,
    ByNumbers,
}

/// What a datum plane stands as now: its mark, how it is given, and where it stands.
#[derive(Clone, Copy, Debug)]
struct DatumStands {
    mark: Mark,
    given: Given,
    place: Option<qymcad_math::Frame3>,
}

/// How the datum plane of `node` stands now.
fn datum_stands(driver: &Driver, node: qymcad_doc::AnyId) -> Option<DatumStands> {
    let qymcad_doc::AnyId::Node(node) = node else { return None };
    driver
        .harness()
        .read(|read| {
            let lost = read.derived().node(node)?.notes.contains(&NodeNote::SeatLost);
            let id = match read.doc().node(node).map(|n| &n.kind) {
                Some(FeatureKind::Plane(plane)) => Some(*plane),
                Some(_) | None => None,
            }?;
            let plane = read.doc().planes().get(id)?;
            let stood = match read.derived().datums().get(&qymcad_doc::AnyId::Plane(id)) {
                Some(qymcad_rebuild::DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) => Some(*frame),
                Some(_) | None => None,
            };
            Some(DatumStands {
                mark: if lost { Mark::Lost } else { Mark::Clear },
                given: if matches!(plane.def, qymcad_doc::PlaneDef::Manual { .. }) {
                    Given::ByNumbers
                } else {
                    Given::AsMade
                },
                place: stood,
            })
        })
        .flatten()
}

/// Where a datum plane stood before an answer and stands after it.
#[derive(Clone, Copy)]
struct Places {
    before: Option<qymcad_math::Frame3>,
    after: Option<qymcad_math::Frame3>,
}

/// Whether the plane stands where it stood: the same origin, X axis and Y axis.
fn same_place(places: Places) -> bool {
    places.before.zip(places.after).is_some_and(|both| {
        let qymcad_math::Frame3 { origin, x, y } = both.0;
        let near = qymcad_math::tol::SAME_POINT.mm;
        origin.distance(both.1.origin) < near
            && (x.get() - both.1.x.get()).length() < near
            && (y.get() - both.1.y.get()).length() < near
    })
}

/// THE SUPPORT OF A DATUM TAKEN AWAY IS ASKED ABOUT, AND EACH ANSWER DOES WHAT IT SAYS, from the click: a datum plane 5
/// above the top of the block, made by its tool; the extrusion of the block deleted alone - the window asks. "Make a
/// plane here": the plane given by numbers where it stood - the same origin and axes - no longer marked. "Leave it":
/// the plane stays marked, as it was given. "Pick the support again": the tool of the plane in hand. Every answer lets
/// the question go. Reported behaviour: a datum whose support was deleted went red and was asked about by no one.
#[test]
fn the_support_of_a_datum_taken_away_is_asked_about_and_each_answer_does_what_it_says() {
    let mut faults = Vec::new();
    for answer in [Answer::Plane, Answer::Leave, Answer::Repick] {
        let mut driver = start(&format!("datum-seat-lost-{answer:?}"));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", qymcad_tool::code!("datum-plane")).expect("the datum plane");
        let top = qymcad_tool::Aim::Face(qymcad_tool::kit::BLOCK.top());
        let offset = qymcad_harness::Typed::number(qymcad_tool::code!("offset"), 5.0);
        driver.use_tool(&qymcad_harness::ToolUse::of(tool, vec![top], vec![offset])).expect("the plane on the top");
        let plane = driver.last_node(Some(FeatureCode::Plane)).expect("GUARD: the plane laid");
        extrusion_deleted_alone(&mut driver);
        let before = datum_stands(&driver, plane);
        let title = driver.say(key!("win-seat-lost"));
        let asked = driver.widgets(&title).iter().any(|node| node.bounds.is_some());
        let words = match answer {
            Answer::Plane => key!("seat-lost-plane"),
            Answer::Leave => key!("seat-lost-leave"),
            Answer::Repick => key!("seat-lost-repick"),
        };
        let words = driver.say(words);
        let pressed = driver.press_words(&words);
        driver.settle().expect("settled");
        driver.calm_frames();
        let after = datum_stands(&driver, plane);
        let still = driver.widgets(&title).iter().any(|node| node.bounds.is_some());
        let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
        driver.quit();
        let marked = before.is_some_and(|stands| stands.mark == Mark::Lost && stands.given == Given::AsMade);
        let stays = same_place(Places {
            before: before.and_then(|stands| stands.place),
            after: after.and_then(|stands| stands.place),
        });
        let wanted = match answer {
            Answer::Plane => {
                after.is_some_and(|stands| stands.mark == Mark::Clear && stands.given == Given::ByNumbers) && stays
            }
            Answer::Leave => after.is_some_and(|stands| stands.mark == Mark::Lost && stands.given == Given::AsMade),
            Answer::Repick => in_hand.as_deref() == Some("datum-plane"),
        };
        if !asked || pressed.is_err() || !marked || still || !wanted {
            faults.push(format!(
                "{answer:?}: asked {asked}, pressed {pressed:?}, marked before {marked}, the question stays {still}, \
                 after {after:?}, the place kept {stays}, in hand {in_hand:?}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
