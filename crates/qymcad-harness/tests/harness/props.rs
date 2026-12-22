//! The properties of what is picked driven by hand, in real frames: a body named in its card keeps the name through
//! every operation laid on it afterwards, in the tree and in its card; a sketch picked in the tree names on its card
//! what is built on it.

use qymcad_harness::{Driver, Entry, Fixture, KeyChoice, ToolUse, Typed};
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use crate::{body_words, start, tree_shows};

/// An operation laid on the block after its body is named.
struct Laid {
    tool: &'static str,
    picks: Vec<Aim>,
    values: Vec<Typed>,
}

#[test]
fn a_body_named_in_its_card_keeps_the_name_through_the_operations_laid_on_it() {
    let top = Point3 { x: 20.0, y: 15.0, z: 10.0 };
    let cases = [
        Laid { tool: "push-face", picks: vec![Aim::Face(top)], values: vec![Typed::number(code!("value"), 5.0)] },
        Laid { tool: "hole", picks: vec![Aim::Face(top)], values: vec![Typed::number(code!("diameter"), 6.0)] },
    ];
    let mut faults: Vec<String> = Vec::new();
    for case in cases {
        let mut driver = start(&format!("body-name-{}", case.tool));
        Fixture::Block.build(&mut driver).expect("the block is built");
        let row = body_words(&driver, 1);
        let at = driver.tree_row_showing(&row).unwrap_or_else(|error| panic!("the row {row:?} of the body: {error:?}"));
        driver.click(at.center()).expect("the row is pressed");
        let caption = driver.say(key!("pp-name"));
        driver.fill_field(&Entry { caption: &caption, text: "Housing" }).expect("the card of the body has its name");
        driver.enter().expect("Enter");
        if !tree_shows(&driver, "Housing") {
            faults.push(format!("{}: the tree does not name the body as typed", case.tool));
        }
        let tool = driver.tool("part", qymcad_value::Code::new(case.tool).expect("a code")).expect("the tool");
        if let Err(error) = driver.use_tool(&ToolUse::of(tool, case.picks, case.values)) {
            faults.push(format!("{}: not laid: {error}", case.tool));
        }
        if !tree_shows(&driver, "Housing") || tree_shows(&driver, &body_words(&driver, 2)) {
            faults.push(format!("{}: the body laid on lost the name it was given", case.tool));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "a body's name through its operations: {faults:#?}");
}

/// THE CARD OF A BODY SAYS THE BODY'S OWN NAME, the one its row in the tree shows, and what it is built on, as the
/// released card did: a body renamed from the menu of its row and picked shows that name in its card. Measured before:
/// the card showed the name of the body's part, so it read "Body 1" while the row read the name given.
#[test]
fn the_card_of_a_body_shows_the_name_its_row_shows_and_what_built_it() {
    let mut driver = start("body-card-name");
    Fixture::Block.build(&mut driver).expect("the block is built");
    driver.put_down().expect("nothing in hand");
    let row_of = |driver: &Driver, words: &str| {
        driver.tree_row_showing(words).unwrap_or_else(|error| panic!("the tree has the row {words:?}: {error:?}"))
    };
    let row = row_of(&driver, &body_words(&driver, 1));
    driver.menu_item_over(row.center(), &driver.say(key!("act-rename"))).expect("Rename pressed");
    driver.replace_text("Housing").expect("typed");
    driver.enter().expect("Enter");
    let renamed = row_of(&driver, "Housing");
    driver.click(renamed.center()).expect("the row is pressed");
    let named = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .any(|node| node.role == "TextInput" && node.value.as_deref() == Some("Housing"));
    let built_on = !driver.widgets(&driver.say(key!("fp-built-on"))).is_empty();
    driver.quit();
    assert!(named, "the card of the body does not show the name its row shows");
    assert!(built_on, "the card of the body does not say what it is built on");
}

/// Where a component stands in its parent and whether it is fixed there, as the document holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stands {
    shift: qymcad_math::Vec3,
    grounding: qymcad_doc::Grounding,
}

/// How near two places of a part count as one, mm: the place is typed and turned exactly, single-precision rounding of
/// the field aside.
const SAME: f64 = 1e-6;

/// Where `component` stands now.
fn stands_of(driver: &Driver, component: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> Stands {
    driver
        .harness()
        .read(|read| {
            read.doc()
                .component(component)
                .map(|record| Stands { shift: record.placement.shift, grounding: record.grounding })
        })
        .flatten()
        .expect("the component stands in the document")
}

/// THE CARD OF A COMPONENT, as the released card read it: the second part of an assembly picked by its row shows
/// where it stands, whether it is fixed there and the way inside. A coordinate typed after X sets X (25, then 40: set,
/// not added), the others standing; a turn of 90 about Z turns the whole placement about the parent's origin, so the
/// shift along X becomes a shift along Y; the tick fixes the part and frees it again; the reset brings it back to the
/// origin - each one step of the history; the way inside steps into it.
#[test]
fn the_card_of_a_component_places_it_fixes_it_and_steps_inside() {
    let mut driver = start("component-card");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let qymcad_doc::AnyId::Component(part) = driver.last_component().expect("a part of the assembly") else {
        panic!("the last component is a component")
    };
    driver.select_row(qymcad_doc::AnyId::Component(part)).expect("the part's row is selected");
    driver.settle().expect("the program comes to rest");
    let mut faults: Vec<String> = Vec::new();
    for word in [key!("comp-placement"), key!("comp-reset-placement"), key!("props-enter-component")] {
        if driver.widget(&driver.say(word)).is_none() {
            faults.push(format!("the card does not show {word:?}"));
        }
    }
    let x = driver.say(qymcad_doc::Axis3::X.word());
    let before = stands_of(&driver, part);
    for typed in [25.0, 40.0] {
        let steps = crate::undo_steps(&driver);
        if let Err(error) = driver.fill_field(&Entry { caption: &x, text: &format!("{typed}") }) {
            faults.push(format!("no field of X on the card: {error:?}"));
            break;
        }
        driver.enter().expect("Enter");
        let now = stands_of(&driver, part).shift;
        let kept = (now.y - before.shift.y).abs() < SAME && (now.z - before.shift.z).abs() < SAME;
        if (now.x - typed).abs() > SAME || !kept || crate::undo_steps(&driver) != steps + 1 {
            faults.push(format!(
                "X = {typed}: the part stands at {now:?} after {} steps",
                crate::undo_steps(&driver) - steps
            ));
        }
    }
    let turned_from = stands_of(&driver, part).shift;
    let steps = crate::undo_steps(&driver);
    let turn = driver.say(key!("comp-rotation"));
    let z = format!("{}{}", egui_phosphor::regular::ARROW_CLOCKWISE, driver.say(qymcad_doc::Axis3::Z.word()));
    let turned = driver
        .fill_field(&Entry { caption: &turn, text: "90" })
        .and_then(|()| driver.enter())
        .and_then(|()| driver.press_words(&z));
    match turned {
        Ok(()) => {
            let now = stands_of(&driver, part).shift;
            // a quarter turn about Z through the parent's origin: (x, y) -> (-y, x)
            let wanted = qymcad_math::Vec3 { x: -turned_from.y, y: turned_from.x, z: turned_from.z };
            if (now - wanted).length() > SAME || crate::undo_steps(&driver) != steps + 1 {
                faults.push(format!("a turn of 90 about Z: {now:?}, wanted {wanted:?}"));
            }
        }
        Err(error) => faults.push(format!("no turn about Z on the card: {error:?}")),
    }
    for want in [qymcad_doc::Grounding::Grounded, qymcad_doc::Grounding::Free] {
        let steps = crate::undo_steps(&driver);
        match driver.press(key!("comp-grounded")) {
            Ok(()) if stands_of(&driver, part).grounding == want && crate::undo_steps(&driver) == steps + 1 => {}
            Ok(()) => faults.push(format!("the tick did not leave the part {want:?} in one step")),
            Err(error) => faults.push(format!("the card has no tick of a fixed part: {error:?}")),
        }
    }
    let steps = crate::undo_steps(&driver);
    match driver.press(key!("comp-reset-placement")) {
        Ok(()) if stands_of(&driver, part).shift.length() < SAME && crate::undo_steps(&driver) == steps + 1 => {}
        Ok(()) => faults.push(format!("the reset left the part at {:?}", stands_of(&driver, part).shift)),
        Err(error) => faults.push(format!("the card has no reset: {error:?}")),
    }
    match driver.press(key!("props-enter-component")) {
        Ok(()) => {
            let worked = driver.harness().read(|read| read.context().active()).flatten();
            if worked != Some(part) {
                faults.push(format!("the way inside stands in {worked:?}"));
            }
            // the card read again in the part worked in offers the way one level up, not the way in
            driver.select_row(qymcad_doc::AnyId::Component(part)).expect("the part's row is selected again");
            if driver.widget(&driver.say(key!("comp-go-up"))).is_none() {
                faults.push("inside the part its card does not offer the way up".to_owned());
            }
        }
        Err(error) => faults.push(format!("the card has no way inside: {error:?}")),
    }
    driver.quit();
    assert!(faults.is_empty(), "the card of a component: {faults:#?}");
}

/// What a datum plane holds, read from the document.
fn plane_def(driver: &Driver, node: qymcad_doc::Id<qymcad_doc::Node>) -> Option<qymcad_doc::PlaneDef> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let qymcad_doc::FeatureKind::Plane(plane) = doc.node(node)?.kind else { return None };
            doc.plane(plane).map(|plane| plane.def.clone())
        })
        .flatten()
}

/// THE CARD OF A DATUM PLANE PLACES IT AS THE RELEASED CARD DID, in real frames: picked by its row, the card stands
/// under its title; XZ pressed offsets the plane from XZ, one step; the offset typed is kept; "given outright" leaves
/// it given by its point and normal; a new sketch from the card lies on the plane.
#[test]
fn the_card_of_a_datum_plane_switches_its_base_types_its_offset_and_lays_a_sketch() {
    use qymcad_doc::{AnyId, BasePlane, OffsetBase, PlaneDef, SketchPlane, ValueInput};
    let mut driver = start("datum-plane-card");
    Fixture::LoftSquares.build(&mut driver).expect("a datum plane 30 above XY");
    let AnyId::Node(node) = driver.last_node(Some(qymcad_doc::FeatureCode::Plane)).expect("the plane") else {
        panic!("the plane is a node")
    };
    let on_datum = |driver: &Driver| {
        driver
            .harness()
            .read(|read| read.doc().sketches().iter().filter(|s| matches!(s.plane, SketchPlane::Datum(_))).count())
            .unwrap_or(0)
    };
    let mut faults = Vec::new();
    driver.select_row(AnyId::Node(node)).expect("the row of the plane picked");
    if driver.widget(&driver.say(key!("pp-title"))).is_none() {
        faults.push("no card of the plane under its title".to_owned());
    }
    let steps = crate::undo_steps(&driver);
    let base = KeyChoice { showing: key!("pp-base-xy"), choice: key!("pp-base-xz") };
    match driver.choose_key(base) {
        Ok(()) => match plane_def(&driver, node) {
            Some(PlaneDef::Offset(offset)) if offset.from == OffsetBase::World(BasePlane::Xz) => {}
            other => faults.push(format!("XZ pressed: {other:?}")),
        },
        Err(error) => faults.push(format!("no XZ on the card: {error:?}")),
    }
    if crate::undo_steps(&driver) != steps + 1 {
        faults.push(format!("XZ made {} steps", crate::undo_steps(&driver) - steps));
    }
    let caption = driver.say(key!("pp-offset-mm"));
    let typed = driver.fill_field(&Entry { caption: &caption, text: "12" }).and_then(|()| driver.enter());
    match (typed, plane_def(&driver, node)) {
        (Ok(()), Some(PlaneDef::Offset(offset))) if offset.offset.input() == &ValueInput::Literal(12.0) => {}
        (typed, def) => faults.push(format!("the offset typed: {typed:?} {def:?}")),
    }
    let by_hand = KeyChoice { showing: key!("pp-from-plane"), choice: key!("pp-manual") };
    match driver.choose_key(by_hand).map(|()| plane_def(&driver, node)) {
        Ok(Some(PlaneDef::Manual { origin, .. })) if (origin.y.abs() - 12.0).abs() < 1e-6 => {}
        other => faults.push(format!("given outright: {other:?}")),
    }
    let before = on_datum(&driver);
    match driver.press(key!("props-new-sketch-here")) {
        Ok(()) if on_datum(&driver) == before + 1 => {}
        other => faults.push(format!("a new sketch here: {other:?}, {} sketches on it", on_datum(&driver) - before)),
    }
    driver.quit();
    assert!(faults.is_empty(), "the card of a datum plane: {faults:#?}");
}

/// Text typed and committed with Enter into the field of a panel after its caption, the view's own captions aside.
fn type_in_panel(driver: &mut Driver, entry: &Entry<'_>) -> Result<(), qymcad_harness::DriverError> {
    let field = driver
        .field_in_panels(entry.caption)
        .and_then(|node| node.bounds)
        .ok_or_else(|| qymcad_harness::DriverError::NoSuchWords { words: entry.caption.to_owned() })?;
    driver.click(field.center())?;
    driver.replace_text(entry.text)?;
    driver.enter()
}

/// THE CARDS OF A DATUM AXIS AND A DATUM POINT PLACE THEM AS THE RELEASED CARDS DID, in real frames: an axis by hand
/// picked by its row switched to "Through 2 points" runs through the first two points, one step; "Manual" gives it
/// back by hand where it stood; its X typed is kept; a point's Z typed moves the point.
#[test]
fn the_cards_of_a_datum_axis_and_point_switch_and_type_their_numbers() {
    use qymcad_doc::{AxisDef, FeatureCode, ValueInput};
    use qymcad_tool::{ChoiceKey, ModeIs, ModeKey};
    let mut driver = start("datum-axis-card");
    Fixture::Block.build(&mut driver).expect("the block");
    for at in [Point3 { x: 0.0, y: 0.0, z: 20.0 }, Point3 { x: 40.0, y: 0.0, z: 20.0 }] {
        crate::part_datums::datum_point_at(&mut driver, at);
    }
    let last_point = driver.last_node(Some(FeatureCode::Point)).expect("a point");
    let axis = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    let by_hand = ToolUse {
        modes: vec![ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("manual")) }],
        ..ToolUse::of(axis, Vec::new(), Vec::new())
    };
    driver.use_tool(&by_hand).expect("an axis by hand");
    driver.settle().expect("settled");
    let node = driver.last_node(Some(FeatureCode::Axis)).expect("the axis");
    let def = |driver: &Driver| driver.harness().read(|read| read.doc().axes().iter().last().map(|a| a.def.clone()));
    let mut faults = Vec::new();
    driver.select_row(node).expect("the row of the axis picked");
    if driver.widget(&driver.say(key!("props-datum-axis"))).is_none() {
        faults.push("no card of the axis under its title".to_owned());
    }
    let steps = crate::undo_steps(&driver);
    let through = KeyChoice { showing: key!("pp-manual"), choice: key!("dax-two-points") };
    match driver.choose_key(through).map(|()| def(&driver).flatten()) {
        Ok(Some(AxisDef::TwoPoints { .. })) if crate::undo_steps(&driver) == steps + 1 => {}
        other => faults.push(format!("through two points: {other:?}")),
    }
    let by_hand = KeyChoice { showing: key!("dax-two-points"), choice: key!("pp-manual") };
    match driver.choose_key(by_hand).map(|()| def(&driver).flatten()) {
        Ok(Some(AxisDef::Manual { origin, .. })) if origin.z.input() == &ValueInput::Literal(20.0) => {}
        other => faults.push(format!("given by hand where it stood: {other:?}")),
    }
    let x = driver.say(qymcad_doc::Axis3::X.word());
    let typed = type_in_panel(&mut driver, &Entry { caption: &x, text: "5" });
    match (typed, def(&driver).flatten()) {
        (Ok(()), Some(AxisDef::Manual { origin, .. })) if origin.x.input() == &ValueInput::Literal(5.0) => {}
        (typed, other) => faults.push(format!("its X typed: {typed:?} {other:?}")),
    }
    driver.select_row(last_point).expect("the row of the point picked");
    if driver.widget(&driver.say(key!("datum-point-title"))).is_none() {
        faults.push("no card of the point under its title".to_owned());
    }
    let z = driver.say(qymcad_doc::Axis3::Z.word());
    let typed = type_in_panel(&mut driver, &Entry { caption: &z, text: "25" });
    let moved = driver
        .harness()
        .read(|read| {
            read.doc().points().iter().any(|point| {
                matches!(&point.def, qymcad_doc::PointDef::Manual { at } if at.z.input() == &ValueInput::Literal(25.0))
            })
        })
        .unwrap_or(false);
    if typed.is_err() || !moved {
        faults.push(format!("the point's Z typed: {typed:?}, no point at Z 25"));
    }
    driver.quit();
    assert!(faults.is_empty(), "the cards of a datum axis and point: {faults:#?}");
}

/// "FROM A FACE" ON A PLANE GIVEN OUTRIGHT WAITS FOR A FACE, as the released card did (`set_plane_face`): pressed, the
/// line asks for a face; Esc gives it up with the plane as it was, and says so; the plane let go, a face clicked
/// places nothing; pressed again and a face of the block clicked, the plane is offset from that face, one step, said.
#[test]
fn from_a_face_on_a_plane_given_outright_waits_for_the_face() {
    use qymcad_doc::{AnyId, OffsetBase, PlaneDef};
    let mut driver = start("plane-by-hand-from-face");
    Fixture::PlaneByHandInFile.build(&mut driver).expect("the file opened");
    let AnyId::Node(node) = driver.last_node(Some(qymcad_doc::FeatureCode::Plane)).expect("the plane") else {
        panic!("the plane is a node")
    };
    let mut faults = Vec::new();
    driver.select_row(AnyId::Node(node)).expect("the row of the plane picked");
    let asked = driver.say(key!("pp-pick-face-hint"));
    let before = driver.harness().told_count();
    let steps = crate::undo_steps(&driver);
    driver.choose_key(KeyChoice { showing: key!("pp-manual"), choice: key!("pp-from-face") }).expect("From a face");
    if !driver.harness().told_since(before).into_iter().any(|told| told.words == asked) {
        faults.push("the line does not ask for a face".to_owned());
    }
    let said_count = driver.harness().told_count();
    driver.escape().expect("Esc");
    driver.settle().expect("settled");
    if !matches!(plane_def(&driver, node), Some(PlaneDef::Manual { .. })) || crate::undo_steps(&driver) != steps {
        faults.push(format!("Esc changed the plane: {:?}", plane_def(&driver, node)));
    }
    let cancelled = driver.say(key!("in-plane-face-cancelled"));
    if !driver.harness().told_since(said_count).iter().any(|told| told.words == cancelled) {
        faults.push("Esc does not say the pick is cancelled".to_owned());
    }
    let top = Aim::Face(Point3 { x: 5.0, y: 5.0, z: 10.0 });
    // the wait ends with the plane's pick: something else picked, a click on the face places nothing
    let other = driver
        .harness()
        .read(|read| read.doc().timeline().in_order().find(|n| n.id != node).map(|n| n.id))
        .flatten()
        .expect("a node beside the plane");
    driver.select_row(AnyId::Node(node)).expect("the row of the plane picked again");
    driver
        .choose_key(KeyChoice { showing: key!("pp-manual"), choice: key!("pp-from-face") })
        .expect("From a face again");
    driver.select_row(AnyId::Node(other)).expect("another row picked");
    driver.click_aim(&top).expect("the top of the block clicked");
    driver.settle().expect("settled");
    if !matches!(plane_def(&driver, node), Some(PlaneDef::Manual { .. })) {
        faults.push(format!("a face clicked after the plane was let go placed it: {:?}", plane_def(&driver, node)));
    }
    // picked again without "From a face", the plane does not wait: a click on the face selects it
    driver.select_row(AnyId::Node(node)).expect("the row of the plane picked a third time");
    driver.click_aim(&top).expect("the top of the block clicked");
    driver.settle().expect("settled");
    if !matches!(plane_def(&driver, node), Some(PlaneDef::Manual { .. })) {
        faults.push(format!("the plane picked again waited by itself: {:?}", plane_def(&driver, node)));
    }
    driver.select_row(AnyId::Node(node)).expect("the row of the plane picked a fourth time");
    driver
        .choose_key(KeyChoice { showing: key!("pp-manual"), choice: key!("pp-from-face") })
        .expect("From a face a third time");
    let said_count = driver.harness().told_count();
    driver.click_aim(&top).expect("the top of the block clicked");
    driver.settle().expect("settled");
    let placed = driver.say(key!("plane-from-face-hint"));
    if !driver.harness().told_since(said_count).iter().any(|told| told.words == placed) {
        faults.push("the face taken is not said".to_owned());
    }
    match plane_def(&driver, node) {
        Some(PlaneDef::Offset(offset)) if matches!(offset.from, OffsetBase::Face(_)) => {}
        other => faults.push(format!("the face clicked: {other:?}")),
    }
    if crate::undo_steps(&driver) != steps + 1 {
        faults.push(format!("{} steps", crate::undo_steps(&driver) - steps));
    }
    driver.quit();
    assert!(faults.is_empty(), "from a face: {faults:#?}");
}

/// THE CARD OF A SKETCH SAYS WHAT ITS NODE'S LAST REBUILD SAID, under the Sketch workbench's own rows: a sketch on the
/// right wall of the block, the right side of the block's outline deleted and drawn again between the same corners
/// with the outline open - the wall is made of another line, named after it, and stands where it stood - so the
/// rebuild finds the sketch's face by its place, and its card says so in the panel of the properties.
#[test]
fn the_card_of_a_sketch_says_the_warning_of_its_node() {
    use qymcad_doc::{AnyId, FeatureCode};
    use qymcad_math::Point2;
    let mut driver = start("sketch-card-warning");
    Fixture::Block.build(&mut driver).expect("the block");
    let outline = driver.last_node(Some(FeatureCode::Sketch)).expect("the outline of the block");
    let tool = driver.tool("part", code!("sketch")).expect("the sketch tool");
    driver.take(&tool).expect("the sketch taken");
    driver.click_aim(&Aim::Face(Point3 { x: 40.0, y: 15.0, z: 5.0 })).expect("the right wall");
    driver.settle().expect("the sketch on the wall");
    // a line drawn in it: a new sketch left empty is taken back
    let line = driver.tool("sketch", code!("line")).expect("the line");
    let ends = vec![Aim::Sheet(Point2 { x: 1.0, y: 1.0 }), Aim::Sheet(Point2 { x: 4.0, y: 2.0 })];
    driver.use_tool(&ToolUse::drawn(line, ends)).expect("a line on the wall");
    driver.finish_open().expect("the sketch on the wall finished");
    driver.settle().expect("settled");
    let on_wall = driver.last_node(Some(FeatureCode::Sketch)).expect("the sketch on the wall");
    assert_ne!(on_wall, outline, "GUARD: a sketch on the wall made");
    // the outline open: the side deleted and drawn again land in one rebuild, when the outline is finished
    driver.open_row(outline).expect("the outline opened");
    driver.settle().expect("the outline open");
    driver.select(&[Aim::Sheet(Point2 { x: 40.0, y: 15.0 })]).expect("the right side picked");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("the side deleted");
    let line = driver.tool("sketch", code!("line")).expect("the line tool");
    let ends = vec![Aim::Sheet(Point2 { x: 40.0, y: 0.0 }), Aim::Sheet(Point2 { x: 40.0, y: 30.0 })];
    driver.use_tool(&ToolUse::drawn(line, ends)).expect("the side drawn again");
    driver.finish_open().expect("the outline finished");
    driver.settle().expect("rebuilt");
    let AnyId::Node(node) = on_wall else { panic!("GUARD: the sketch on the wall is a node, {on_wall:?}") };
    driver.select_row(AnyId::Node(node)).expect("the row of the sketch picked");
    let view = driver.view().expect("the view").clear;
    let words = driver.say(key!("rebuild-found-by-place"));
    let in_card: Vec<_> = driver
        .widgets(&words)
        .into_iter()
        .filter(|widget| widget.bounds.is_some_and(|b| f64::from(b.left()) >= view.max.x))
        .collect();
    let title = driver.widget(&driver.say(key!("sk-props"))).is_some();
    driver.quit();
    assert!(title && !in_card.is_empty(), "the card of the sketch: title {title}, its warning {in_card:?}");
}

/// THE NUMBER OF A CARD IS NAMED UNDER ITS FIELD, judged by the document's check of a name, as the released driver
/// name of a number of a card (`dim_expr_field_in`), in real frames: a datum point's X named "a" holds the name; "a"
/// typed under its Y says under the field that the name is taken and names nothing; "b" names the Y; the name erased
/// takes it away.
#[test]
fn a_number_of_a_card_is_named_under_its_field_and_a_taken_name_is_refused_under_it() {
    use qymcad_doc::{Axis3, DatumNumber, DatumRec, ValueKey};
    use qymcad_value::Ident;
    let mut driver = start("card-number-name");
    Fixture::Block.build(&mut driver).expect("the block");
    crate::part_datums::datum_point_at(&mut driver, Point3 { x: 0.0, y: 0.0, z: 20.0 });
    let point =
        driver.harness().read(|read| read.doc().points().iter().last().map(|p| p.id)).flatten().expect("a point");
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Point)).expect("the point");
    let key_of = |axis| DatumRec::Point(point).key(DatumNumber::At(axis));
    let named = |driver: &Driver, key: &ValueKey| {
        driver.harness().read(|read| read.doc().names().name_of(key).map(|name| name.as_str().to_owned())).flatten()
    };
    let mut faults = Vec::new();
    driver.select_row(node).expect("the row of the point picked");
    if driver.widget(&driver.say(key!("sk-driver-label"))).is_none() {
        faults.push("no caption of a name under the numbers of the card".to_owned());
    }
    let x = driver.say(Axis3::X.word());
    let y = driver.say(Axis3::Y.word());
    match driver.name_in_panels(&Entry { caption: &x, text: "a" }).and_then(|()| driver.enter()) {
        Ok(()) if named(&driver, &key_of(Axis3::X)).as_deref() == Some("a") => {}
        other => faults.push(format!("X named a: {other:?}, X is named {:?}", named(&driver, &key_of(Axis3::X)))),
    }
    let taken = driver
        .harness()
        .read(|read| {
            let name = Ident::new("a").expect("a name");
            qymcad_doc::check_name(&read.doc(), &key_of(Axis3::Y), &name).err()
        })
        .flatten()
        .map(|refusal| driver.harness().say(&qymcad_notice::Notice::of(&refusal).phrase));
    // the words of the refusal stand under the field of Y, where its name is typed, and inside the window: the
    // panel of the card stands at its right edge, and a line too wide for it goes past the edge
    let under = |driver: &mut Driver, words: &str| {
        let value = driver.field_in_panels(&y).and_then(|node| node.bounds);
        let said = driver.widget(words).and_then(|node| node.bounds);
        matches!((value, said), (Some(value), Some(said))
            if said.top() >= value.bottom() && said.right() <= qymcad_harness::SCREEN.width)
    };
    let steps = crate::undo_steps(&driver);
    match (driver.name_in_panels(&Entry { caption: &y, text: "a" }), taken) {
        (Ok(()), Some(words)) if under(&mut driver, &words) => {}
        (typed, words) => faults.push(format!("a taken name under Y: {typed:?}, no words {words:?} under the field")),
    }
    let _enter = driver.enter();
    if crate::undo_steps(&driver) != steps || named(&driver, &key_of(Axis3::Y)).is_some() {
        faults.push(format!("the taken name made a step or named Y: {:?}", named(&driver, &key_of(Axis3::Y))));
    }
    match driver.name_in_panels(&Entry { caption: &y, text: "b" }).and_then(|()| driver.enter()) {
        Ok(()) if named(&driver, &key_of(Axis3::Y)).as_deref() == Some("b") => {}
        other => faults.push(format!("Y named b: {other:?}, Y is named {:?}", named(&driver, &key_of(Axis3::Y)))),
    }
    match driver.name_in_panels(&Entry { caption: &y, text: "" }).and_then(|()| driver.enter()) {
        Ok(()) if named(&driver, &key_of(Axis3::Y)).is_none() => {}
        other => {
            faults.push(format!("the name of Y erased: {other:?}, Y is named {:?}", named(&driver, &key_of(Axis3::Y))));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "the name of a number of a card: {faults:#?}");
}

/// A TAKEN NAME OF A NUMBER OF A CARD SAYS UNDER THE POINTER WHY TWO VALUES CANNOT SHARE IT, as the released card did
/// (`sk-driver-name-taken-hint` over the words of the refusal, `dim_expr_field_in`): a datum point's X named "a", then
/// "a" typed under its Y - the pointer resting on the words under the field shows the hint.
#[test]
fn a_taken_name_of_a_number_of_a_card_says_under_the_pointer_why() {
    use qymcad_doc::{Axis3, DatumNumber, DatumRec};
    use qymcad_value::Ident;
    let mut driver = start("card-name-taken-hint");
    Fixture::Block.build(&mut driver).expect("the block");
    crate::part_datums::datum_point_at(&mut driver, Point3 { x: 0.0, y: 0.0, z: 20.0 });
    let point =
        driver.harness().read(|read| read.doc().points().iter().last().map(|p| p.id)).flatten().expect("a point");
    let node = driver.last_node(Some(qymcad_doc::FeatureCode::Point)).expect("the point");
    driver.select_row(node).expect("the row of the point picked");
    let x = driver.say(Axis3::X.word());
    let y = driver.say(Axis3::Y.word());
    driver.name_in_panels(&Entry { caption: &x, text: "a" }).and_then(|()| driver.enter()).expect("X named a");
    driver.name_in_panels(&Entry { caption: &y, text: "a" }).expect("a typed under Y");
    driver.settle().expect("settled");
    let words = driver
        .harness()
        .read(|read| {
            let key = DatumRec::Point(point).key(DatumNumber::At(Axis3::Y));
            qymcad_doc::check_name(&read.doc(), &key, &Ident::new("a").expect("a name")).err()
        })
        .flatten()
        .map(|refusal| driver.harness().say(&qymcad_notice::Notice::of(&refusal).phrase))
        .expect("the name a is taken");
    let at = driver.widget(&words).and_then(|node| node.bounds);
    if let Some(at) = at {
        driver.rest_over(at.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
    }
    let hint = driver.say(key!("sk-driver-name-taken-hint"));
    let shown = driver.widget(&hint).is_some();
    driver.quit();
    assert!(at.is_some(), "no words {words:?} under the field of Y");
    assert!(shown, "the pointer on {words:?} does not show {hint:?}");
}

/// THE NUMBER OF A CARD IS JUDGED BY THE DOCUMENT BEFORE A STEP IS OPENED, ONE EDIT ONE STEP, as the released number of
/// a card (`dim_expr_field_in`: `check_feat_text` asked before the step, a refusal said, an edit committed as one step
/// of undo): the offset of a datum plane named "h", then typed `h+1` - the refusal of a formula reading itself stands
/// under the field and Enter makes no step; then typed 15 - Enter makes one step and the offset reads 15.
#[test]
fn the_number_of_a_card_is_judged_before_a_step_one_edit_one_step() {
    use qymcad_doc::{AnyId, PlaneDef, ValueInput};
    use qymcad_phrase::{Arg, Phrase};
    let mut driver = start("card-number-judged");
    Fixture::LoftSquares.build(&mut driver).expect("a datum plane 30 above XY");
    let AnyId::Node(node) = driver.last_node(Some(qymcad_doc::FeatureCode::Plane)).expect("the plane") else {
        panic!("the plane is a node")
    };
    driver.select_row(AnyId::Node(node)).expect("the row of the plane picked");
    let caption = driver.say(key!("pp-offset-mm"));
    driver.name_in_panels(&Entry { caption: &caption, text: "h" }).and_then(|()| driver.enter()).expect("named h");
    driver.settle().expect("settled");
    let steps = crate::undo_steps(&driver);
    driver.fill_field(&Entry { caption: &caption, text: "h+1" }).expect("the formula typed");
    driver.settle().expect("settled");
    let circle =
        driver.harness().say(&Phrase::new(key!("value-reads-itself")).with("chain", Arg::Text("h -> h".to_owned())));
    // the refusal stands under the field of the offset, from its left edge, as the field of a card says it
    let field = driver.field_in_panels(&caption).and_then(|node| node.bounds);
    let words = driver.widget(&circle).and_then(|node| node.bounds);
    let said = field.zip(words).is_some_and(|(field, words)| {
        words.top() >= field.bottom() - 1.0
            && words.top() < field.bottom() + 40.0
            && (words.left() - field.left()).abs() < 12.0
    });
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused_steps = crate::undo_steps(&driver) - steps;
    driver.fill_field(&Entry { caption: &caption, text: "15" }).expect("the number typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let taken_steps = crate::undo_steps(&driver) - steps;
    let offset = plane_def(&driver, node);
    driver.quit();
    assert!(said, "{circle:?} is not said under the field");
    assert_eq!(refused_steps, 0, "the formula reading itself made a step");
    assert_eq!(taken_steps, 1, "15 typed made {taken_steps} steps");
    assert!(
        matches!(&offset, Some(PlaneDef::Offset(o)) if o.offset.input() == &ValueInput::Literal(15.0)),
        "the offset holds {offset:?}"
    );
}

/// THE NUMBER OF A CARD IS LED BY THE MARK OF A FORMULA, as the released number of a card drew a faint "ƒ=" before its
/// field (`dim_expr_field_in`): the datum plane of the loft picked - left of the field of its offset, on its line,
/// stands "ƒ=".
#[test]
fn the_number_of_a_card_is_led_by_the_mark_of_a_formula() {
    use qymcad_doc::AnyId;
    let mut driver = start("card-number-mark");
    Fixture::LoftSquares.build(&mut driver).expect("a datum plane 30 above XY");
    let AnyId::Node(node) = driver.last_node(Some(qymcad_doc::FeatureCode::Plane)).expect("the plane") else {
        panic!("the plane is a node")
    };
    driver.select_row(AnyId::Node(node)).expect("the row of the plane picked");
    let caption = driver.say(key!("pp-offset-mm"));
    let field = driver.field_in_panels(&caption).and_then(|node| node.bounds).expect("GUARD: the field of the offset");
    let mark = driver
        .widgets("\u{192}=")
        .into_iter()
        .filter_map(|node| node.bounds)
        .find(|mark| (mark.center().y - field.center().y).abs() < 4.0 && mark.right() <= field.left() + 1.0);
    driver.quit();
    assert!(mark.is_some(), "no \"\u{192}=\" left of the field of the offset at {field:?}");
}

/// A SKETCH PICKED IN THE TREE NAMES WHAT IS BUILT ON IT: the block's sketch selected by its row shows the card of
/// the closed sketch, whose list of what is built on it names the extrusion of the block in a line of its own.
#[test]
fn a_sketch_picked_in_the_tree_names_on_its_card_what_is_built_on_it() {
    let mut driver = start("sketch-card-dependents");
    Fixture::Block.build(&mut driver).expect("the block");
    let sketch =
        driver.harness().read(|read| read.doc().sketches().ids().next()).flatten().expect("the block's sketch");
    let prism = driver.last_node(Some(qymcad_doc::FeatureCode::Prism)).expect("the extrusion of the block");
    // the card names a node by its name, as the released card did, not by the words of its row ("Boss h=10")
    let extrusion = driver
        .harness()
        .read(|read| qymcad_doc::display_name_arg(&read.doc(), prism))
        .expect("the name of the extrusion");
    driver.select_row(qymcad_doc::AnyId::Sketch(sketch)).expect("the sketch's row picked");
    driver.settle().expect("the program comes to rest");
    let line = driver.harness().say(&qymcad_phrase::Phrase::new(key!("chain-item")).with("name", extrusion));
    let listed = driver.widgets(&line).into_iter().any(|node| node.bounds.is_some());
    driver.quit();
    assert!(listed, "the card of the sketch has no line {line:?} naming the extrusion built on it");
}

/// THE PART WORKED IN WITH NOTHING PICKED SHOWS ITS OWN CARD: of two blocks in an assembly, the second entered by its
/// card and the selection let go, the properties show the part's name field and the way up; a name typed there names
/// the part in one step; the root with nothing picked shows the hint to pick in the tree and no name field. Reported
/// behaviour: in a part with nothing selected, the properties were not the part's and had no name.
#[test]
fn the_part_worked_in_with_nothing_picked_shows_its_own_card() {
    let mut driver = start("worked-in-card");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let qymcad_doc::AnyId::Component(part) = driver.last_component().expect("a part of the assembly") else {
        panic!("the last component is a component")
    };
    driver.select_row(qymcad_doc::AnyId::Component(part)).expect("the part's row is selected");
    driver.press(key!("props-enter-component")).expect("the part entered");
    driver.clear_selection().expect("the selection let go");
    driver.settle().expect("the program comes to rest");
    let mut faults: Vec<String> = Vec::new();
    let name = driver.say(key!("pp-name"));
    if driver.widget(&driver.say(key!("comp-go-up"))).is_none() {
        faults.push("the card of the part worked in is not shown".to_owned());
    }
    let steps = crate::undo_steps(&driver);
    match driver.fill_field(&Entry { caption: &name, text: "Housing" }).and_then(|()| driver.enter()) {
        Ok(()) => {
            let named = driver.harness().read(|read| read.doc().component(part).map(|c| c.name.clone())).flatten();
            if named != Some(qymcad_doc::Name::Given("Housing".to_owned())) || crate::undo_steps(&driver) != steps + 1 {
                let made = crate::undo_steps(&driver).saturating_sub(steps);
                faults.push(format!("the name typed gave {named:?} in {made} steps"));
            }
        }
        Err(error) => faults.push(format!("no name field on the card of the part worked in: {error:?}")),
    }
    driver.press(key!("comp-go-up")).expect("the way up");
    driver.clear_selection().expect("the selection let go");
    let card_of_a_part =
        driver.widget(&driver.say(key!("comp-go-up"))).is_some() || driver.field_after(&name).is_some();
    if driver.widget(&driver.say(key!("props-pick-in-tree"))).is_none() || card_of_a_part {
        faults.push("the root with nothing picked does not show the hint alone".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "the card of the part worked in: {faults:#?}");
}

/// ESC IN THE NAME FIELD OF A CARD IS THE FIELD'S: a part picked in the tree, a name typed into its card and Esc
/// pressed - the name is given back and the part stays picked with its card shown, as Esc in every field of the
/// program cancels the typing alone; Enter after typing names the part and keeps it picked. Reported behaviour: the
/// card of a part picked in the tree fell back to the card of its assembly while the name was being changed. Measured
/// before: the toolkit lets the keyboard go on Esc as the frame begins, the keys of the frame read no field holding it,
/// and the Esc put the part down.
#[test]
fn esc_in_the_name_field_of_a_card_gives_the_name_back_and_keeps_the_part_picked() {
    let mut driver = start("name-field-esc");
    Fixture::TwoBlocksInAssembly.build(&mut driver).expect("two blocks in an assembly");
    let qymcad_doc::AnyId::Component(part) = driver.last_component().expect("a part of the assembly") else {
        panic!("the last component is a component")
    };
    driver.select_row(qymcad_doc::AnyId::Component(part)).expect("the part's row is selected");
    driver.settle().expect("the program comes to rest");
    let picked = |driver: &Driver| {
        let item = qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Component(part));
        driver.harness().read(|read| read.selection().items().iter().any(|chosen| chosen.item == item)).unwrap_or(false)
    };
    let named =
        |driver: &Driver| driver.harness().read(|read| read.doc().component(part).map(|c| c.name.clone())).flatten();
    let before = named(&driver);
    let caption = driver.say(key!("pp-name"));
    let mut faults: Vec<String> = Vec::new();
    driver.fill_field(&Entry { caption: &caption, text: "Housing" }).expect("the card of the part has its name");
    driver.escape().expect("Esc");
    if !picked(&driver) {
        faults.push("Esc in the name field let the part go".to_owned());
    }
    if named(&driver) != before {
        faults.push(format!("Esc in the name field named the part {:?}", named(&driver)));
    }
    if driver.field_after(&caption).is_none() {
        faults.push("the card of the part is gone after Esc".to_owned());
    }
    match driver.fill_field(&Entry { caption: &caption, text: "Housing" }).and_then(|()| driver.enter()) {
        Ok(()) => {
            if named(&driver) != Some(qymcad_doc::Name::Given("Housing".to_owned())) || !picked(&driver) {
                faults.push(format!("Enter gave the name {:?}, picked: {}", named(&driver), picked(&driver)));
            }
        }
        Err(error) => faults.push(format!("no name field after Esc: {error:?}")),
    }
    driver.quit();
    assert!(faults.is_empty(), "Esc in the name field: {faults:#?}");
}
