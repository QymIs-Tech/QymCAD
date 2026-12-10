//! A PATTERN OF FEATURES: the linear and the circular pattern and the mirror of the part repeat what a feature picked
//! as a row of the tree did to the body - a hole drilled, a boss raised - in place of copying the whole body.

use qymcad_doc::{AnyId, FeatureCode, FeatureKind};
use qymcad_harness::{Fixture, ToolUse, Typed};
use qymcad_math::Point3;
use qymcad_tool::{Aim, code};

use crate::part_extent::solid_volume;
use crate::{row_rect, start};

/// A HOLE IS REPEATED BY A LINEAR PATTERN PICKED AS ITS ROW: the block 40 x 30 x 10 drilled through 4 across at
/// (5, 15), the linear pattern taken, the row of the hole clicked in the tree, 3 copies 10 apart along X typed and
/// Enter: the block holds three holes, 12000 - 3 x 125.66 = 11623.0 mm^3, the node keeps the hole as its feature.
/// Reported behaviour: patterns could not be applied to features, a hole and the others.
#[test]
fn a_hole_is_repeated_by_a_linear_pattern_picked_as_its_row() {
    let mut driver = start("pattern-of-a-hole");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    let values = vec![Typed::number(code!("diameter"), 4.0), Typed::number(code!("depth"), 1e3)];
    driver.use_tool(&ToolUse::of(hole, vec![Aim::Face(Point3 { x: 5.0, y: 15.0, z: 10.0 })], values)).expect("drilled");
    driver.settle().expect("settled");
    let drilled = solid_volume(&mut driver).unwrap_or(0.0);
    let node = driver.last_node(Some(FeatureCode::Hole)).expect("the hole node");
    driver.clear_selection().expect("nothing selected");
    let pattern = driver.tool("part", code!("array-linear")).expect("the linear pattern");
    driver.take(&pattern).expect("the pattern taken");
    driver.settle().expect("settled");
    driver.click(row_rect(&driver, node).center()).expect("the row of the hole clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("copies").expect("a key"), "3").expect("3 copies typed");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("step-x").expect("a key"), "10").expect("the pitch typed");
    driver.settle().expect("settled");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let left = solid_volume(&mut driver);
    let kept = driver
        .harness()
        .read(|read| {
            read.doc().timeline().in_order().find_map(|n| {
                if let FeatureKind::LinearArray(array) = &n.kind { Some(array.features.clone()) } else { None }
            })
        })
        .flatten();
    driver.quit();
    let one = drilled - 12000.0;
    let wanted = 12000.0 + 3.0 * one;
    assert!(
        applied && left.is_some_and(|v| (v - wanted).abs() < 0.5) && kept == Some(vec![node_id(node)]),
        "applied {applied}, left {left:?}, wanted {wanted}, the pattern holds {kept:?}"
    );
}

/// The node a row names.
fn node_id(row: AnyId) -> qymcad_doc::Id<qymcad_doc::Node> {
    let AnyId::Node(node) = row else { panic!("{row:?} names no node") };
    node
}

/// A HOLE IS REPEATED BY A CIRCULAR PATTERN PICKED AS ITS ROW: the block 40 x 30 x 10 drilled through 4 across at
/// (20, 5), the circular pattern taken, the row of the hole clicked, 2 copies over 30 deg about the Z axis of the part
/// typed and Enter: the second hole stands at (14.82, 14.33) inside the block, which holds two holes.
#[test]
fn a_hole_is_repeated_by_a_circular_pattern_picked_as_its_row() {
    let mut driver = start("circular-pattern-of-a-hole");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    let values = vec![Typed::number(code!("diameter"), 4.0), Typed::number(code!("depth"), 1e3)];
    driver.use_tool(&ToolUse::of(hole, vec![Aim::Face(Point3 { x: 20.0, y: 5.0, z: 10.0 })], values)).expect("drilled");
    driver.settle().expect("settled");
    let drilled = solid_volume(&mut driver).unwrap_or(0.0);
    let node = driver.last_node(Some(FeatureCode::Hole)).expect("the hole node");
    driver.clear_selection().expect("nothing selected");
    let pattern = driver.tool("part", code!("array-circular")).expect("the circular pattern");
    driver.take(&pattern).expect("the pattern taken");
    driver.settle().expect("settled");
    driver.click(row_rect(&driver, node).center()).expect("the row of the hole clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("copies").expect("a key"), "2").expect("2 copies typed");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("angle").expect("a key"), "30").expect("the angle typed");
    driver.settle().expect("settled");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let left = solid_volume(&mut driver);
    driver.quit();
    let wanted = 12000.0 + 2.0 * (drilled - 12000.0);
    assert!(
        applied && left.is_some_and(|v| (v - wanted).abs() < 0.5),
        "applied {applied}, left {left:?}, wanted {wanted}"
    );
}

/// THE FEATURE THE PATTERN TOOK STANDS LIT IN THE TREE, as the joints a relation took stand lit in their list: the
/// block drilled, nothing selected, the linear pattern taken and the row of the hole clicked - the row stands lit while
/// the pattern holds it, with nothing selected. Red before: the row of the hole held stood plain.
#[test]
fn the_feature_the_pattern_took_stands_lit_in_the_tree() {
    let mut driver = start("pattern-feature-lit");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    let values = vec![Typed::number(code!("diameter"), 4.0), Typed::number(code!("depth"), 1e3)];
    driver.use_tool(&ToolUse::of(hole, vec![Aim::Face(Point3 { x: 5.0, y: 15.0, z: 10.0 })], values)).expect("drilled");
    driver.settle().expect("settled");
    let node = driver.last_node(Some(FeatureCode::Hole)).expect("the hole node");
    driver.clear_selection().expect("nothing selected");
    let pattern = driver.tool("part", code!("array-linear")).expect("the linear pattern");
    driver.take(&pattern).expect("the pattern taken");
    driver.settle().expect("settled");
    driver.click(row_rect(&driver, node).center()).expect("the row of the hole clicked");
    driver.settle().expect("settled");
    let words = driver.row_words(node).expect("the row's words");
    // the row's widget says its icon, then its words
    let lit = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.label.as_deref().is_some_and(|label| label.ends_with(&format!(" {words}"))))
        .find_map(|node| node.ticked);
    let selected = driver.harness().read(|read| read.selection().items().len()).unwrap_or_default();
    driver.quit();
    assert_eq!(lit, Some(qymcad_settings::Switched::On), "the row of the hole held, {selected} selected");
}

/// How far the selection's light moves a pixel towards its orange, as red less blue grown: 30 of 255. Measured about
/// the hole of the probe below: a face lit 222, 162, 84 against 189, 155, 108 under the preview of the pattern, and
/// the preview itself warmer than the plain body - so the light under the preview is told by how warm a pixel is, at
/// the warmth the selection lights the same faces with.
const LIT_SHIFT: i32 = 30;

/// Red less blue of the pixel at `pixel`, or none off the picture.
fn warmth(picture: &qymcad_raster::Picture, pixel: qymcad_raster::PixelAt) -> Option<i32> {
    picture.at(pixel).map(|c| i32::from(c.r) - i32::from(c.b))
}

/// THE FEATURE THE PATTERN TOOK STANDS LIT IN THE VIEW, as the faces of a feature selected in the tree are lit: the
/// block drilled (8 through), its row selected - the pixels about the hole the selection lights (warmer than unlit by
/// [`LIT_SHIFT`]) give the warmth of the light, their median; nothing selected, the linear pattern taken and the row
/// clicked - at least half as many pixels about the hole stand at that warmth under the pattern's preview. Reported
/// behaviour: the hole taken by the pattern stood lit in the tree and not in the view.
#[test]
fn the_feature_the_pattern_took_stands_lit_in_the_view() {
    let mut driver = start("pattern-feature-lit-view");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    let values = vec![Typed::number(code!("diameter"), 8.0), Typed::number(code!("depth"), 1e3)];
    let at = Point3 { x: 10.0, y: 15.0, z: 10.0 };
    driver.use_tool(&ToolUse::of(hole, vec![Aim::Face(at)], values)).expect("drilled");
    driver.settle().expect("settled");
    let node = driver.last_node(Some(FeatureCode::Hole)).expect("the hole node");
    driver.clear_selection().expect("nothing selected");
    let centre = driver.aim(&Aim::Face(at)).expect("the hole on screen");
    let shot = |driver: &mut qymcad_harness::Driver| {
        driver.settle().expect("settled");
        driver.calm_frames();
        driver.harness().window_picture().expect("a picture of the window").picture
    };
    let plain = shot(&mut driver);
    driver.select_row(node).expect("the row of the hole selected");
    let selected = shot(&mut driver);
    let mut lit: Vec<i32> = crate::pixels_about(centre, 12)
        .into_iter()
        .filter_map(|p| warmth(&selected, p).zip(warmth(&plain, p)))
        .filter(|(now, was)| now - was > LIT_SHIFT)
        .map(|(now, _)| now)
        .collect();
    lit.sort_unstable();
    let light = lit.get(lit.len() / 2).copied().expect("GUARD: the hole selected lights pixels about it");
    driver.clear_selection().expect("nothing selected");
    let pattern = driver.tool("part", code!("array-linear")).expect("the linear pattern");
    driver.take(&pattern).expect("the pattern taken");
    driver.settle().expect("settled");
    driver.click(row_rect(&driver, node).center()).expect("the row of the hole clicked");
    let held = shot(&mut driver);
    driver.quit();
    let warm =
        crate::pixels_about(centre, 12).into_iter().filter(|p| warmth(&held, *p).is_some_and(|w| w >= light)).count();
    assert!(
        2 * warm >= lit.len(),
        "{warm} pixels about the held hole at the warmth {light}, {} lit selected",
        lit.len()
    );
}

/// A HOLE IS MIRRORED PICKED AS ITS ROW: the block 40 x 30 x 10 drilled through 4 across at (5, 15) and a datum plane 20
/// off YZ through its middle; the mirror taken, the row of the hole clicked in the tree, the datum plane clicked and
/// Enter: the block holds the hole and its image at x = 35, 12000 - 2 x 125.66 mm^3, the node keeps the hole as its
/// feature. Reported behaviour: a mirror reflected the whole body only, never a feature.
#[test]
fn a_hole_is_mirrored_picked_as_its_row() {
    let mut driver = start("mirror-of-a-hole");
    Fixture::Block.build(&mut driver).expect("the block");
    let hole = driver.tool("part", code!("hole")).expect("the hole");
    let values = vec![Typed::number(code!("diameter"), 4.0), Typed::number(code!("depth"), 1e3)];
    driver.use_tool(&ToolUse::of(hole, vec![Aim::Face(Point3 { x: 5.0, y: 15.0, z: 10.0 })], values)).expect("drilled");
    driver.settle().expect("settled");
    let drilled = solid_volume(&mut driver).unwrap_or(0.0);
    let node = driver.last_node(Some(FeatureCode::Hole)).expect("the hole node");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("the datum plane taken");
    driver.click_aim(&Aim::Space(Point3 { x: 0.0, y: -15.0, z: 15.0 })).expect("the base plane YZ clicked");
    driver.type_field(&qymcad_tool::FieldKey::new("offset").expect("a key"), "20").expect("the offset typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
    let mirror = driver.tool("part", code!("mirror")).expect("the mirror");
    driver.take(&mirror).expect("the mirror taken");
    driver.settle().expect("settled");
    driver.click(row_rect(&driver, node).center()).expect("the row of the hole clicked");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Space(Point3 { x: 20.0, y: -15.0, z: 15.0 })).expect("the datum plane clicked");
    driver.settle().expect("settled");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let left = solid_volume(&mut driver);
    let kept = driver
        .harness()
        .read(|read| {
            read.doc().timeline().in_order().find_map(|n| {
                if let FeatureKind::Mirror(mirror) = &n.kind { Some(mirror.features.clone()) } else { None }
            })
        })
        .flatten();
    driver.quit();
    let wanted = 12000.0 + 2.0 * (drilled - 12000.0);
    assert!(
        applied && left.is_some_and(|v| (v - wanted).abs() < 0.5) && kept == Some(vec![node_id(node)]),
        "applied {applied}, left {left:?}, wanted {wanted}, the mirror holds {kept:?}"
    );
}

/// A PART HOLDS SEVERAL BODIES, AND THE TOOLS OF BODIES WORK THEM: on the block 40 x 30 x 10, a datum plane 60 off YZ,
/// the mirror taken on the body and the plane clicked - Enter leaves the block and its image apart at x 80 .. 120, two
/// bodies standing, the part marked in the tree as of bodies apart; the boolean taken, the block and the image clicked,
/// union chosen and Enter leaves one body of the two pieces, 24000 mm^3. Reported behaviour: a part was held to one
/// body, and the mirror, the patterns and the boolean could not work bodies.
#[test]
fn a_part_holds_several_bodies_and_the_tools_of_bodies_work_them() {
    let mut driver = start("several-bodies");
    Fixture::Block.build(&mut driver).expect("the block");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("the datum plane taken");
    driver.click_aim(&Aim::Space(Point3 { x: 0.0, y: -15.0, z: 15.0 })).expect("the base plane YZ clicked");
    driver.type_field(&qymcad_tool::FieldKey::new("offset").expect("a key"), "60").expect("the offset typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.clear_selection().expect("nothing selected");
    let mirror = driver.tool("part", code!("mirror")).expect("the mirror");
    driver.take(&mirror).expect("the mirror taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the block clicked");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Space(Point3 { x: 60.0, y: -15.0, z: 15.0 })).expect("the datum plane clicked");
    driver.settle().expect("settled");
    let mirrored = driver.enter().and_then(|()| driver.settle()).is_ok();
    let after_mirror = crate::bodies_standing(&driver);
    // the part of bodies apart is marked in the tree: its body rows yellow, saying so under the pointer
    let apart_said = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("tree-part-bodies-apart"))
            .with("n", qymcad_phrase::Arg::count(2)),
    );
    let row = driver.place_of(&crate::body_words(&driver, 1)).ok();
    let marked = row.is_some_and(|row| {
        driver.rest_over(row);
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        driver.widget(&apart_said).is_some()
    });
    driver.clear_selection().expect("nothing selected");
    let boolean = driver.tool("part", code!("boolean")).expect("the boolean");
    driver.take(&boolean).expect("the boolean taken");
    driver.settle().expect("settled");
    for at in [Point3 { x: 20.0, y: 15.0, z: 10.0 }, Point3 { x: 100.0, y: 15.0, z: 10.0 }] {
        driver.click_aim(&Aim::Face(at)).expect("a body clicked");
        driver.settle().expect("settled");
    }
    let union = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("op")),
        choice: qymcad_tool::ChoiceKey::of(code!("union")),
    };
    driver.set_mode(&union).expect("union chosen");
    let united = driver.enter().and_then(|()| driver.settle()).is_ok();
    let after_union = crate::bodies_standing(&driver);
    let left = solid_volume(&mut driver);
    let said = crate::part_profile::refusals(&driver);
    driver.quit();
    assert!(
        mirrored
            && after_mirror == 2
            && marked
            && united
            && after_union == 1
            && left.is_some_and(|v| (v - 24_000.0).abs() < 1.0),
        "mirrored {mirrored}, {after_mirror} bodies, marked apart {marked}; united {united}, {after_union} bodies, \
         {left:?} mm^3; said {said:?}"
    );
}

/// A PATTERN OF A BODY MAKES EVERY COPY A BODY OF ITS OWN, as the mirror of a body does: the block 40 x 30 x 10, the
/// linear pattern taken, the block clicked, 3 copies 50 apart along X typed and Enter - three bodies stand, the block
/// and two copies; on a fresh block the circular pattern taken, the block clicked, 4 copies the whole way about Z and
/// Enter - four bodies. "As new bodies" switched off on the pattern reopened unites the row into one body of 36000
/// mm^3 in three pieces. Reported behaviour: the patterns of a body merged its copies into one body.
#[test]
fn a_pattern_of_a_body_makes_every_copy_a_body_of_its_own() {
    let mut driver = start("pattern-of-a-body-apart");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.clear_selection().expect("nothing selected");
    let linear = driver.tool("part", code!("array-linear")).expect("the linear pattern");
    driver.take(&linear).expect("the linear pattern taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the block clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("copies").expect("a key"), "3").expect("3 copies typed");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("step-x").expect("a key"), "50").expect("the pitch typed");
    driver.settle().expect("settled");
    let row_made = driver.enter().and_then(|()| driver.settle()).is_ok();
    let row = crate::bodies_standing(&driver);
    let node = driver.last_node(Some(FeatureCode::LinearArray));
    let apart_words = driver.say(qymcad_phrase::key!("cmd-as-new-bodies"));
    let united = node.is_ok_and(|node| {
        let reopened = driver.double_click(row_rect(&driver, node).center()).and_then(|()| driver.settle()).is_ok();
        reopened
            && driver.press_words(&apart_words).and_then(|()| driver.settle()).is_ok()
            && driver.enter().and_then(|()| driver.settle()).is_ok()
    });
    let after_united = crate::bodies_standing(&driver);
    let united_volume = solid_volume(&mut driver);
    driver.quit();

    let mut driver = start("circular-pattern-of-a-body-apart");
    Fixture::Block.build(&mut driver).expect("the block");
    driver.clear_selection().expect("nothing selected");
    let circular = driver.tool("part", code!("array-circular")).expect("the circular pattern");
    driver.take(&circular).expect("the circular pattern taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the block clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("copies").expect("a key"), "4").expect("4 copies typed");
    driver.settle().expect("settled");
    let ring_made = driver.enter().and_then(|()| driver.settle()).is_ok();
    let ring = crate::bodies_standing(&driver);
    driver.quit();
    assert!(
        row_made
            && row == 3
            && united
            && after_united == 1
            && united_volume.is_some_and(|v| (v - 36_000.0).abs() < 1.0)
            && ring_made
            && ring == 4,
        "linear: made {row_made}, {row} bodies; united {united}, {after_united} bodies, {united_volume:?} mm^3; \
         circular: made {ring_made}, {ring} bodies"
    );
}

/// The axis groups of a row of `tool` of the workbench `bench`: each group holding the choice "Edge", as its choices
/// say it - the code and the words of each, in the order of the bar.
fn row_axes(driver: &qymcad_harness::Driver, bench: &'static str, tool: qymcad_tool::Code) -> Vec<Vec<String>> {
    let id = driver.tool(bench, tool).expect("the tool");
    let spec = driver.harness().spec(&id).expect("its spec");
    spec.modes
        .iter()
        .filter(|group| group.choices.iter().any(|one| one.key.as_str() == qymcad_tool::kit::AXIS_ALONG_EDGE.as_str()))
        .map(|group| group.choices.iter().map(|one| format!("{} {:?}", one.key.as_str(), one.word)).collect())
        .collect()
}

/// THE AXIS OF A ROW IS OFFERED ALIKE BY THE PATTERN OF BODIES AND THE PATTERN OF COMPONENTS: every group of the axis
/// of a row of both bars holds X, Y, Z and "Edge", the same codes in the same words in the same order - one list
/// ([`qymcad_tool::kit::row_axis_choices`]). Reported behaviour: each bar wrote the list of its own.
#[test]
fn the_axis_of_a_row_is_offered_alike_by_the_pattern_of_bodies_and_the_pattern_of_components() {
    let driver = start("row-axes-alike");
    let bodies = row_axes(&driver, "part", code!("array-linear"));
    let components = row_axes(&driver, "assembly", code!("comp-pattern"));
    driver.quit();
    let one = bodies.first().cloned().unwrap_or_default();
    assert!(
        !bodies.is_empty()
            && !components.is_empty()
            && one.len() == 4
            && bodies.iter().chain(&components).all(|group| *group == one),
        "the pattern of bodies offers {bodies:?}, the pattern of components {components:?}"
    );
}

/// AN ARC SELECTED BEFORE THE REVOLUTION IS NO AXIS: a quarter arc of an open sketch selected, the sketch left, the
/// revolution taken - its axis slot holds no arc, as a click on the arc in hand is refused ("axis-not-a-line"): what
/// the selection hands a tool goes through the one door of the axis ([`qymcad_tool::usual::axis_start`]).
#[test]
fn an_arc_selected_before_the_revolution_is_no_axis() {
    let mut driver = start("arc-before-revolution");
    Fixture::ArcInSketch.build(&mut driver).expect("an arc in a sketch");
    let on = 20.0 * std::f64::consts::FRAC_1_SQRT_2;
    driver.select(&[Aim::OnCurve(qymcad_math::Point2 { x: on, y: on })]).expect("the arc selected");
    driver.finish_open().expect("the sketch left");
    driver.settle().expect("settled");
    let revolve = driver.tool("part", code!("revolve")).expect("the revolution");
    driver.take(&revolve).expect("taken");
    driver.settle().expect("settled");
    let axis = qymcad_tool::SlotKey::of(code!("axis"));
    let arc_held = driver
        .harness()
        .held(|held| held.state.values(&axis).iter().any(|value| value.sketch_curve().is_some()))
        .unwrap_or(false);
    driver.quit();
    assert!(!arc_held, "the arc selected before stands in the axis slot");
}
