//! WHAT A CLICK IN THE VIEW TAKES, with nothing in hand: a part hidden by the tick of its row is not taken where it
//! stood, and is taken again once shown; a click on a face seen in front of an edge behind it takes the face, never the
//! edge; on a body of a mesh each face clicked is taken as a face of its own; a sketch laid by a click on a face seen
//! through a base plane stands on the face, not on the plane; a neighbour seen in context is no plane of a mirror, and
//! its face takes a sketch, its body the tool of a boolean; in an assembly a click on a part takes the part. A sketch
//! of the assembly extruded into a part is listed on the part's card and broken by its cross.

use qymcad_doc::{AnyId, SketchPlane, TopoKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use crate::assembly::{FIRST_TOP, SECOND_TOP, parts};

/// What the selection holds, each item with the kind of its face, edge or vertex when one was taken.
fn taken(driver: &Driver) -> Vec<Option<TopoKind>> {
    driver
        .harness()
        .read(|read| read.selection().items().iter().map(|picked| picked.sub.map(|sub| sub.kind())).collect())
        .unwrap_or_default()
}

/// A click with nothing in hand on what the view shows through `at`, the selection let go first.
fn click_through(driver: &mut Driver, at: Point3) {
    driver.escape().expect("the selection let go");
    driver.click_aim(&Aim::Face(at)).expect("the click");
    driver.settle().expect("the program comes to rest");
}

/// The tick of the row of `id` pressed.
fn press_tick(driver: &mut Driver, id: AnyId) {
    let tick = crate::tick_left_of(driver, crate::row_rect(driver, id)).and_then(|node| node.bounds);
    driver.click(tick.expect("the row has a tick").center()).expect("the tick pressed");
    driver.settle().expect("the program comes to rest");
}

#[test]
fn a_part_hidden_by_its_tick_is_not_taken_and_is_taken_again_once_shown() {
    let mut driver = crate::start("hidden-part-not-picked");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = *parts(&driver).get(1).expect("the second block");
    click_through(&mut driver, SECOND_TOP);
    assert!(!taken(&driver).is_empty(), "GUARD: a click on the top of the second block takes it");
    press_tick(&mut driver, AnyId::Component(second));
    click_through(&mut driver, SECOND_TOP);
    let hidden = taken(&driver);
    press_tick(&mut driver, AnyId::Component(second));
    click_through(&mut driver, SECOND_TOP);
    let shown = taken(&driver);
    driver.quit();
    assert!(hidden.is_empty(), "a click where the hidden block stood took {hidden:?}");
    assert!(!shown.is_empty(), "a click on the block shown again took nothing");
}

#[test]
fn a_click_on_a_face_in_front_of_an_edge_takes_the_face() {
    let mut driver = crate::start("face-before-edge-behind");
    Fixture::Block.build(&mut driver).expect("the block");
    // the bottom back edge, y 30 and z 0, stands behind the block from the view of a new document, which looks at it
    // from the front, above and to the right
    let behind = Point3 { x: 20.0, y: 30.0, z: 0.0 };
    // clicked where it lands on the screen, as a person clicks the face there: the edge is no aim the view shows
    driver.escape().expect("the selection let go");
    let at = driver.on_screen(behind).expect("the edge behind lands in the view");
    driver.click(at).expect("the click");
    driver.settle().expect("the program comes to rest");
    let picked = taken(&driver);
    driver.quit();
    assert!(!picked.is_empty(), "GUARD: the click through the bottom back edge took nothing in front of it");
    assert!(
        picked.iter().all(|kind| *kind != Some(TopoKind::Edge)),
        "a click on the face in front took the edge behind it: {picked:?}"
    );
}

#[test]
fn each_face_of_a_body_of_a_mesh_clicked_is_taken_as_a_face_of_its_own() {
    let mut driver = crate::start("mesh-faces-apart");
    Fixture::MeshOfBlock.build(&mut driver).expect("the mesh of the block");
    let faces =
        [Point3 { x: 20.0, y: 15.0, z: 10.0 }, Point3 { x: 20.0, y: 0.0, z: 5.0 }, Point3 { x: 40.0, y: 15.0, z: 5.0 }];
    let mut names = Vec::new();
    for at in faces {
        click_through(&mut driver, at);
        let sub =
            driver.harness().read(|read| read.selection().items().first().and_then(|picked| picked.sub)).flatten();
        names.push(sub.filter(|sub| sub.kind() == TopoKind::Face).map(|sub| sub.name()));
    }
    driver.quit();
    assert!(names.iter().all(Option::is_some), "a click on a face of the mesh took no face: {names:?}");
    assert!(
        (1..names.len()).all(|i| !names[..i].contains(&names[i])),
        "faces of the mesh clicked apart were taken as one: {names:?}"
    );
}

#[test]
fn a_sketch_laid_on_a_face_seen_through_a_base_plane_stands_on_the_face() {
    let mut driver = crate::start("face-before-base-plane");
    Fixture::Block.build(&mut driver).expect("the block");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    driver.take(&tool).expect("the sketch taken");
    // the top of the block behind the base plane XZ (y 0), which the view of a new document sees from the front: the
    // plane, drawn under a tool that lays something on a plane, stands between the eye and the top
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top clicked");
    driver.settle().expect("the program comes to rest");
    let plane = driver.harness().read(|read| read.doc().sketches().iter().last().map(|s| s.plane.clone())).flatten();
    driver.quit();
    assert!(matches!(plane, Some(SketchPlane::Face { .. })), "the sketch stands on {plane:?}, not on the top face");
}

/// The second block stepped into, the first shown beside it in context.
fn in_the_second_in_context(name: &str) -> Driver {
    let mut driver = crate::start(name);
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    let switch = driver.say(key!("wb-in-context"));
    driver.press_words(&switch).expect("the switch In context");
    driver.settle().expect("the view settles");
    driver
}

#[test]
fn a_neighbour_seen_in_context_is_no_plane_of_a_mirror() {
    let mut driver = in_the_second_in_context("ghost-no-mirror-plane");
    let mirror = driver.tool("part", code!("mirror")).expect("the mirror");
    driver.take(&mirror).expect("the mirror taken");
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the own body clicked");
    let body = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("body"))).len());
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the neighbour clicked");
    let first = *parts(&driver).first().expect("the first block");
    // a face of the neighbour is no plane of the mirror; a base plane seen through the neighbour drawn as a ghost may
    // be, as the released pick fell through a ghost to the base plane behind it
    let neighbour_face = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let held =
                driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("plane"))).to_vec());
            held.unwrap_or_default().iter().any(|value| match value {
                qymcad_tool::SlotValue::Item(picked) => picked
                    .sub
                    .and_then(|sub| sub.body())
                    .is_some_and(|body| qymcad_doc::part_of_body(doc, body) == Some(first)),
                qymcad_tool::SlotValue::Plane(_)
                | qymcad_tool::SlotValue::Axis(_)
                | qymcad_tool::SlotValue::Space(_)
                | qymcad_tool::SlotValue::Sheet(_) => false,
            })
        })
        .unwrap_or(false);
    driver.quit();
    assert_eq!(body, Some(1), "GUARD: the mirror takes its own body");
    assert!(!neighbour_face, "the face of the neighbour seen in context became the plane of the mirror");
}

#[test]
fn a_face_of_a_neighbour_seen_in_context_takes_a_sketch() {
    let mut driver = in_the_second_in_context("ghost-takes-sketch");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    driver.take(&tool).expect("the sketch taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the neighbour clicked");
    driver.settle().expect("the program comes to rest");
    let plane = driver.harness().read(|read| read.doc().sketches().iter().last().map(|s| s.plane.clone())).flatten();
    driver.quit();
    assert!(matches!(plane, Some(SketchPlane::Face { .. })), "the sketch stands on {plane:?}, not on the neighbour");
}

/// IN AN ASSEMBLY A CLICK ON A PART TAKES THE PART: the block in its part in an assembly, a click with nothing in hand
/// on its top selects the part as a component, not a face of its body.
#[test]
fn in_an_assembly_a_click_on_a_part_takes_the_part() {
    let mut driver = crate::start("assembly-click-takes-the-part");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block in an assembly");
    let part = *parts(&driver).first().expect("the part of the block");
    click_through(&mut driver, FIRST_TOP);
    let items = driver
        .harness()
        .read(|read| read.selection().items().iter().map(|picked| picked.item).collect::<Vec<_>>())
        .unwrap_or_default();
    driver.quit();
    assert_eq!(
        items,
        [qymcad_doc::ItemRef::Record(AnyId::Component(part))],
        "a click on the block in an assembly took {items:?}, not its part"
    );
}

/// A SKETCH ON A FACE OF A NEIGHBOUR SHOWS THAT NEIGHBOUR WHILE "IN CONTEXT" IS ON: in the second block with "In
/// context" on, a sketch laid on the top of the first, the first stands beside the sketch open as a ghost; the switch
/// pressed off on the bar of the sketch, it does not. Reported behaviour: a sketch on a face of another part showed
/// nothing of that face, and it could not be switched on and off.
#[test]
fn a_sketch_on_a_face_of_a_neighbour_shows_that_neighbour_while_in_context_is_on() {
    let mut driver = in_the_second_in_context("ghost-under-sketch");
    let first = *parts(&driver).first().expect("the first block");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    driver.take(&tool).expect("the sketch taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the neighbour clicked");
    driver.settle().expect("the program comes to rest");
    let ghosted = |driver: &mut Driver| {
        driver.view().is_ok_and(|view| {
            view.scene
                .items()
                .iter()
                .any(|item| item.owner() == first && item.standing() == qymcad_scene::Standing::Neighbour)
        })
    };
    let on = ghosted(&mut driver);
    let switch = driver.say(key!("wb-in-context"));
    let pressed = driver.press_words(&switch);
    driver.settle().expect("the view settles");
    let off = ghosted(&mut driver);
    driver.quit();
    assert!(on, "the sketch open on the first block shows nothing of it with In context on");
    assert!(
        pressed.is_ok() && !off,
        "In context pressed off on the bar of the sketch ({pressed:?}): the first still stands"
    );
}

/// The extrusion of the top of the first block clicked with the second stepped into: whether the node made took a
/// face of the first, and how many references the second holds.
struct Extruded {
    face_of_first: bool,
    refs: usize,
}

/// The extrusion taken in the second block, the top of the first clicked, 5 typed and Enter.
fn extrude_the_neighbours_top(driver: &mut Driver) -> Extruded {
    let first = *parts(driver).first().expect("the first block");
    let second = *parts(driver).get(1).expect("the second block");
    let tool = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&tool).expect("the extrusion taken");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the neighbour clicked");
    driver.settle().expect("the program comes to rest");
    let _typed = driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), "5");
    let _entered = driver.enter();
    driver.settle().expect("the program comes to rest");
    let read = driver.harness().read(|read| {
        let doc = read.doc();
        let face_of_first = doc.timeline().in_order().filter(|n| n.part == second).any(|n| {
            let qymcad_doc::FeatureKind::Prism(f) = &n.kind else { return false };
            f.faces.iter().any(|face| qymcad_doc::part_of_body(doc, face.body) == Some(first))
        });
        let refs = doc.external_refs().iter().filter(|r| r.consumer == second).count();
        Extruded { face_of_first, refs }
    });
    read.expect("the program runs")
}

/// A FACE OF A NEIGHBOUR SEEN IN CONTEXT IS EXTRUDED: in the second block with "In context" on, the extrusion taken
/// and the top of the first clicked, 5 and Enter - the second part's extrusion takes that face, held by one external
/// reference; with "In context" off the first is not taken and no reference is made. Reported behaviour: a face of
/// another part could not be taken by an extrusion.
#[test]
fn a_face_of_a_neighbour_seen_in_context_is_extruded() {
    let mut driver = in_the_second_in_context("ghost-face-extruded");
    let on = extrude_the_neighbours_top(&mut driver);
    driver.quit();
    let mut driver = in_the_second_in_context("ghost-face-not-in-context");
    let switch = driver.say(key!("wb-in-context"));
    driver.press_words(&switch).expect("the switch In context off");
    driver.settle().expect("the view settles");
    let off = extrude_the_neighbours_top(&mut driver);
    driver.quit();
    let taken = |e: &Extruded| format!("the face of the first taken {}, {} references", e.face_of_first, e.refs);
    assert!(on.face_of_first && on.refs == 1, "in context: {}", taken(&on));
    assert!(!off.face_of_first && off.refs == 0, "out of context: {}", taken(&off));
}

/// What the part built from the sketch of its assembly holds: its references' sources, how its extrusion stands, and
/// the sketches of other components it reads.
#[derive(Debug, PartialEq)]
struct BuiltBeside {
    sources: Vec<qymcad_doc::ExternalSource>,
    outcome: Option<qymcad_rebuild::NodeOutcome>,
    beside: Vec<qymcad_doc::Id<qymcad_doc::SketchRec>>,
}

/// The part of the fixture as it stands.
fn built_beside(driver: &Driver, part: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> BuiltBeside {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let sources = doc.external_refs().iter().filter(|r| r.consumer == part).map(|r| r.source.clone()).collect();
            let prism =
                doc.timeline().in_order().find(|n| n.part == part && n.kind.code() == qymcad_doc::FeatureCode::Prism);
            let outcome = prism.and_then(|n| read.derived().node(n.id).map(|d| d.outcome.clone()));
            let beside = prism.map(|n| qymcad_doc::foreign_sketches(doc, n)).unwrap_or_default();
            BuiltBeside { sources, outcome, beside }
        })
        .expect("the program runs")
}

/// A SKETCH OF A NEIGHBOUR PART EXTRUDED INTO A PART IS LISTED ON ITS CARD AND BROKEN BY ITS CROSS: the rectangle of a
/// first part extruded 10 into a second - the second holds one reference, to that sketch, and its card lists it as a
/// sketch of the first; the cross beside the row pressed, the part holds none, its extrusion is built and reads no
/// sketch of another component.
#[test]
fn a_sketch_of_a_neighbour_part_extruded_into_a_part_is_listed_on_its_card_and_broken_by_its_cross() {
    let mut driver = crate::start("sketch-beside-card");
    Fixture::SketchOfANeighbourExtrudedIntoAPart.build(&mut driver).expect("the sketch extruded into a part");
    let first = *parts(&driver).first().expect("the part of the sketch");
    let part = *parts(&driver).get(1).expect("the part extruded into");
    let before = built_beside(&driver, part);
    driver.select_row(AnyId::Component(part)).expect("the part selected");
    driver.settle().expect("the card shows");
    let root = driver.harness().read(|read| qymcad_doc::display_name(&read.doc(), AnyId::Component(first)));
    let row = root.map(|name| {
        driver
            .harness()
            .say(&qymcad_phrase::Phrase::new(key!("comp-on-sketch-of")).with("name", qymcad_phrase::Arg::from(name)))
    });
    let label = row.and_then(|words| driver.widget(&words)).and_then(|node| node.bounds);
    let cross =
        label.and_then(|label| {
            driver.widgets(egui_phosphor::regular::X).into_iter().filter_map(|node| node.bounds).find(|at| {
                at.left() >= label.right() && at.center().y >= label.top() && at.center().y <= label.bottom()
            })
        });
    if let Some(at) = cross {
        driver.click(at.center()).expect("the cross pressed");
        driver.settle().expect("the program comes to rest");
    }
    let after = built_beside(&driver, part);
    driver.quit();
    let built = Some(qymcad_rebuild::NodeOutcome::Built);
    assert!(
        matches!(before.sources[..], [qymcad_doc::ExternalSource::Sketch { .. }])
            && before.outcome == built
            && before.beside.len() == 1,
        "the extrusion of the sketch of the neighbour: {before:?}"
    );
    assert!(label.is_some() && cross.is_some(), "the card lists the sketch at {label:?}, its cross at {cross:?}");
    assert_eq!(
        after,
        BuiltBeside { sources: Vec::new(), outcome: built, beside: Vec::new() },
        "the cross pressed beside the sketch of the assembly"
    );
}

/// How many things of the part `part` the 3D view draws now.
fn drawn_of(driver: &mut Driver, part: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> usize {
    let view = driver.view().expect("the view");
    view.scene.items().iter().filter(|item| item.named_by(qymcad_doc::ItemRef::Record(AnyId::Component(part)))).count()
}

/// A NEIGHBOUR UNTICKED IN CONTEXT IS HIDDEN AROUND THAT PART ALONE: the second block stepped into with "In context" on
/// lists the first under "In context", ticked and drawn as a ghost; its tick pressed, the first is drawn no more in the
/// second, in one step of undo; stepped out to the assembly, the first stands drawn as it was. Reported behaviour:
/// there was no choice of the parts shown around a part in context.
#[test]
fn a_neighbour_unticked_in_context_is_hidden_around_that_part_alone() {
    let mut driver = in_the_second_in_context("hidden-in-context");
    let first = *parts(&driver).first().expect("the first block");
    let steps = crate::undo_steps(&driver);
    let mut faults = Vec::new();
    let before = drawn_of(&mut driver, first);
    if before == 0 {
        faults.push("GUARD: the first block is not drawn around the second in context".to_owned());
    }
    press_tick(&mut driver, AnyId::Component(first));
    let unticked = drawn_of(&mut driver, first);
    if unticked != 0 || crate::undo_steps(&driver) != steps + 1 {
        faults.push(format!("unticked: {unticked} drawn, {} steps", crate::undo_steps(&driver) - steps));
    }
    driver.press(key!("wb-finish")).expect("one level up");
    driver.settle().expect("settled");
    let in_assembly = drawn_of(&mut driver, first);
    if in_assembly == 0 {
        faults.push("the first block is hidden in the assembly too".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The first block typed `x` along X in the assembly, from its card.
fn first_shifted_to(driver: &mut Driver, x: &str) {
    let first = *parts(driver).first().expect("the first block");
    driver.select_row(AnyId::Component(first)).expect("the first block's row picked");
    driver.settle().expect("the program comes to rest");
    let caption = driver.say(qymcad_doc::Axis3::X.word());
    driver.fill_field(&qymcad_harness::Entry { caption: &caption, text: x }).expect("its X typed");
    driver.enter().expect("Enter");
    driver.settle().expect("the program comes to rest");
}

/// The volume of the second block's body, mm^3, stepped into to measure it and out again.
fn second_volume(driver: &mut Driver) -> f64 {
    let second = *parts(driver).get(1).expect("the second block");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    let volume = crate::volume(driver);
    driver.press(key!("wb-finish")).expect("one level up");
    driver.settle().expect("settled");
    volume
}

/// A BODY OF A NEIGHBOUR SEEN IN CONTEXT IS THE TOOL OF A BOOLEAN, AND THE CUT STAYS AS IT WAS MADE: the first block
/// (40 x 30 x 10) moved to 30 along X stands 10 into the second (60..100); in the second with "In context" on, the
/// boolean takes the second's body, then the first's ghost as its tool, and Enter cuts the second to 70..100 (9000
/// mm^3, from 12000), the first keeping its body; the first moved back to 25, the second keeps the cut as it was made
/// (9000 mm^3), and so it does with the first moved clear of it to 200. With "In context" off the first is no tool.
/// Reported behaviour: a boolean took no body of another part; once it did, moving that part away broke the boolean.
#[test]
fn a_body_of_a_neighbour_in_context_is_the_tool_of_a_boolean_and_the_cut_stays_as_it_was_made() {
    let mut driver = crate::start("boolean-in-context");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks");
    let first = *parts(&driver).first().expect("the first block");
    first_shifted_to(&mut driver, "30");
    let second = *parts(&driver).get(1).expect("the second block");
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    let switch = driver.say(key!("wb-in-context"));
    driver.press_words(&switch).expect("the switch In context");
    driver.settle().expect("the view settles");
    let mut faults = Vec::new();
    let boolean = driver.tool("part", code!("boolean")).expect("the boolean");
    driver.take(&boolean).expect("the boolean taken");
    driver.click_aim(&Aim::Face(Point3 { x: 90.0, y: 15.0, z: 10.0 })).expect("the own body clicked");
    driver.click_aim(&Aim::Face(Point3 { x: 40.0, y: 15.0, z: 10.0 })).expect("the neighbour clicked");
    driver.enter().expect("Enter");
    driver.settle().expect("the boolean built");
    if driver.last_node(Some(qymcad_doc::FeatureCode::BodyBoolean)).is_err() {
        faults.push("Enter built no boolean".to_owned());
    }
    let cut = crate::volume(&mut driver);
    if (cut - 9000.0).abs() > 1.0 {
        faults.push(format!("the second cut by the first at 30: {cut} mm^3, not 9000"));
    }
    driver.press(key!("wb-finish")).expect("one level up");
    driver.settle().expect("settled");
    if drawn_of(&mut driver, first) == 0 {
        faults.push("the first block lost its body to the cut".to_owned());
    }
    first_shifted_to(&mut driver, "25");
    // a boolean broken leaves the second uncut, 12000 mm^3; one that followed the first, 10500
    let kept = second_volume(&mut driver);
    if (kept - 9000.0).abs() > 1.0 {
        faults.push(format!("the cut after the first moved to 25: {kept} mm^3, not 9000"));
    }
    // moved clear of the second altogether, the first cuts nothing where it stands: the cut stays as it was made
    first_shifted_to(&mut driver, "200");
    let away = second_volume(&mut driver);
    if (away - 9000.0).abs() > 1.0 {
        faults.push(format!("the cut after the first moved clear to 200: {away} mm^3, not 9000"));
    }
    driver.open_row(AnyId::Component(second)).expect("the second part stepped into");
    // the switch stands as it was left in the workbench: on, pressed off here
    driver.press_words(&switch).expect("the switch In context off");
    driver.settle().expect("the view settles");
    driver.take(&boolean).expect("the boolean taken again");
    driver.click_aim(&Aim::Face(Point3 { x: 90.0, y: 15.0, z: 10.0 })).expect("the own body clicked");
    let _missed = driver.click_aim(&Aim::Face(Point3 { x: 40.0, y: 15.0, z: 10.0 }));
    let tool = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("tool"))).len());
    if tool.unwrap_or_default() != 0 {
        faults.push("the first was taken as a tool with In context off".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A NEIGHBOUR SEEN IN CONTEXT TAKES NO GIZMO: in the second block with "In context" on, a click with nothing in hand
/// on the first block's ghost stands no gizmo of the move up - the move of a body takes only the bodies of the part
/// worked in - while a click on the second's own body does. Reported behaviour: a click on a part seen in context
/// stood the gizmo up on it, and the move refused.
#[test]
fn a_neighbour_seen_in_context_takes_no_gizmo_and_the_own_body_does() {
    let mut driver = in_the_second_in_context("ghost-no-gizmo");
    driver.escape().expect("the selection let go");
    driver.click_aim(&Aim::Face(FIRST_TOP)).expect("the neighbour clicked");
    driver.settle().expect("settled");
    let on_ghost = driver.tool_in_hand();
    driver.escape().expect("Esc");
    driver.calm_frames();
    driver.click_aim(&Aim::Face(SECOND_TOP)).expect("the own body clicked");
    driver.settle().expect("settled");
    let on_own = driver.tool_in_hand();
    driver.quit();
    assert!(on_ghost.is_none() && on_own.is_some(), "on the ghost {on_ghost:?}, on the own body {on_own:?}");
}

/// A side of the block of the fixture: the middle of its face, and whether the home view (front-right-top) shows it.
struct SideOfBlock {
    side: qymcad_view::StandardView,
    middle: Point3,
    from_home: FromHome,
}

/// Whether the home view shows a side of the block.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FromHome {
    /// The corner of the home view looks at it.
    Shown,
    /// It faces away from the eye.
    Hidden,
}

/// A CLICK ON A FACE THE VIEW HIDES IS REFUSED, NOT LANDED ON WHAT HIDES IT: on the block of 40 x 30 x 10 from the
/// home view, each of its six faces clicked at its middle - the three the corner shows are clicked, the three behind
/// them are refused as hidden; with the view turned to look from that side by the cube, every face is clicked.
/// Reported behaviour: a click of a check on the back of the housing landed on the front face before it, and the check
/// went on as if the back were taken.
#[test]
fn a_click_on_a_face_the_view_hides_is_refused_and_lands_once_the_view_is_turned_to_it() {
    use qymcad_harness::DriverError;
    use qymcad_view::StandardView;
    let sides = [
        SideOfBlock {
            side: StandardView::Front,
            middle: Point3 { x: 20.0, y: 0.0, z: 5.0 },
            from_home: FromHome::Shown,
        },
        SideOfBlock {
            side: StandardView::Right,
            middle: Point3 { x: 40.0, y: 15.0, z: 5.0 },
            from_home: FromHome::Shown,
        },
        SideOfBlock {
            side: StandardView::Top,
            middle: Point3 { x: 20.0, y: 15.0, z: 10.0 },
            from_home: FromHome::Shown,
        },
        SideOfBlock {
            side: StandardView::Back,
            middle: Point3 { x: 20.0, y: 30.0, z: 5.0 },
            from_home: FromHome::Hidden,
        },
        SideOfBlock {
            side: StandardView::Left,
            middle: Point3 { x: 0.0, y: 15.0, z: 5.0 },
            from_home: FromHome::Hidden,
        },
        SideOfBlock {
            side: StandardView::Bottom,
            middle: Point3 { x: 20.0, y: 15.0, z: 0.0 },
            from_home: FromHome::Hidden,
        },
    ];
    let mut driver = crate::start("hidden-face-refused");
    Fixture::Block.build(&mut driver).expect("the block");
    let mut faults = Vec::new();
    for one in &sides {
        driver.look_from(StandardView::Home).expect("the home view");
        driver.escape().expect("the selection let go");
        let from_home = driver.click_aim(&Aim::Face(one.middle));
        let right = match (&from_home, one.from_home) {
            (Ok(()), FromHome::Shown) | (Err(DriverError::Hidden { .. }), FromHome::Hidden) => true,
            (Ok(()) | Err(_), FromHome::Shown | FromHome::Hidden) => false,
        };
        if !right {
            faults.push(format!("{:?} from home: {from_home:?}", one.side));
        }
        driver.look_from(one.side).expect("the view turned");
        driver.escape().expect("the selection let go");
        if let Err(refused) = driver.click_aim(&Aim::Face(one.middle)) {
            faults.push(format!("{:?} looked at: {refused:?}", one.side));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
