//! THE DATUMS OF A PART driven through the window and read against the released program: an axis by hand with no
//! direction refused, an axis through two points that starts again at a third, a point at a vertex holding it.

use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point3;
use qymcad_phrase::{Tone, key};
use qymcad_tool::{Aim, ChoiceKey, FieldKey, ModeIs, ModeKey, code};

use crate::part_dress::choose;
use crate::start;

/// AN AXIS BY HAND WITH NO DIRECTION IS REFUSED: the three numbers of its direction typed 0 and Enter are refused "The
/// axis direction is not set", nothing made and the tool kept, as the released datum axis refused it
/// (`apply_datum_cmd`: `msg-axis-not-set`). The released words came from the apply and stood alone; here the check runs
/// before Enter at the field of the direction, so Enter says them after its caption.
#[test]
fn an_axis_by_hand_with_no_direction_is_refused() {
    let mut driver = start("axis-no-direction");
    Fixture::Block.build(&mut driver).expect("the block");
    let axis = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    let zero =
        |field: &str| qymcad_harness::Typed { field: FieldKey::new(field).expect("a field key"), text: "0".to_owned() };
    let using = qymcad_harness::ToolUse {
        modes: vec![ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("manual")) }],
        end: qymcad_harness::End::InHand,
        ..qymcad_harness::ToolUse::of(axis.clone(), Vec::new(), vec![zero("dir-x"), zero("dir-y"), zero("dir-z")])
    };
    let used = driver.use_tool(&using);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let said = driver.harness().told().into_iter().filter(|t| t.tone == Tone::Refusal).map(|t| t.words).next_back();
    let made = driver.last_node(Some(qymcad_doc::FeatureCode::Axis)).is_ok();
    let in_hand = driver.tool_in_hand();
    let words = driver.say(key!("msg-axis-not-set"));
    driver.quit();
    assert!(
        said.as_deref().is_some_and(|said| said.ends_with(words.as_str())) && !made && in_hand == Some(axis),
        "5.2.88: used {used:?}, said {said:?}, made {made}, in hand {in_hand:?}"
    );
}

/// THE BOX OF A DATUM PLANE STANDS BY THE TIP OF THE ARROW OF ITS OFFSET once its base is taken, clear of the arrow, as
/// the released box stood (`cmd_spot`: the screen point of the tip of the arrow of `dist`).
#[test]
fn the_box_of_a_datum_plane_stands_by_the_tip_of_the_arrow_of_its_offset() {
    let mut driver = start("datum-plane-box-by-arrow");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("the datum plane taken");
    driver.click_aim(&crate::part_profile::PLANE_XY).expect("the base plane XY clicked");
    driver.settle().expect("settled");
    let offset = driver.say(key!("f-offset"));
    let stands = crate::box_by_arrow(&mut driver, &crate::ArrowBox { handle: "offset-arrow", caption: &offset });
    driver.quit();
    assert!(stands.is_ok(), "2.3.5: {stands:?}");
}

/// THE BOX OF A DATUM POINT STANDS BY THE POINT, as the released box stood (`cmd_place`: `By::Point` of x, y, z): by
/// its coordinates beside the tip of its arrow along X, clear of the arrows, not in the corner of the view.
#[test]
fn the_box_of_a_datum_point_stands_by_the_point() {
    let mut driver = start("datum-point-box-by-point");
    Fixture::Block.build(&mut driver).expect("the block");
    let point = driver.tool("part", code!("datum-point")).expect("the datum point");
    driver.take(&point).expect("the datum point taken");
    driver.settle().expect("settled");
    let x = driver.say(qymcad_doc::Axis3::X.word());
    let stands = crate::box_by_arrow(&mut driver, &crate::ArrowBox { handle: "at-x-arrow", caption: &x });
    driver.quit();
    assert!(stands.is_ok(), "2.3.6: {stands:?}");
}

/// THE BOX OF A DATUM AXIS BY HAND STANDS BY ITS ORIGIN, as the released box stood (`cmd_place`: `By::Point` of ox,
/// oy, oz): beside the tip of the arrow of the origin along X, clear of the arrows.
#[test]
fn the_box_of_a_datum_axis_by_hand_stands_by_its_origin() {
    let mut driver = start("datum-axis-box-by-origin");
    Fixture::Block.build(&mut driver).expect("the block");
    let axis = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    driver.take(&axis).expect("the datum axis taken");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("manual")) });
    let x = driver.say(qymcad_doc::Axis3::X.word());
    let stands = crate::box_by_arrow(&mut driver, &crate::ArrowBox { handle: "at-x-arrow", caption: &x });
    driver.quit();
    assert!(stands.is_ok(), "2.3.7: {stands:?}");
}

/// A datum point made at `at` by its coordinates.
pub(crate) fn datum_point_at(driver: &mut Driver, at: Point3) {
    let point = driver.tool("part", code!("datum-point")).expect("the datum point");
    let typed = vec![
        qymcad_harness::Typed::number(code!("at-x"), at.x),
        qymcad_harness::Typed::number(code!("at-y"), at.y),
        qymcad_harness::Typed::number(code!("at-z"), at.z),
    ];
    driver.use_tool(&qymcad_harness::ToolUse::of(point, Vec::new(), typed)).expect("the datum point made");
    driver.settle().expect("settled");
}

/// AN AXIS THROUGH TWO POINTS STARTS AGAIN AT A THIRD, AND TAKES A VERTEX: the third datum point clicked is the first
/// of a new pair, as the released axis by two points gathered them (`take_axis_point`: two held, the next click clears
/// them and is point 1, saying "Point 1 is set" and then that two are); a vertex of the block clicked is the second
/// point, and Enter lays an axis by hand from the datum point towards the vertex, as the released `apply_datum_cmd`
/// laid an axis through a vertex (`add_axis_manual`), the axis through two datum points alone following them.
#[test]
fn an_axis_through_two_points_starts_again_at_a_third() {
    let mut driver = start("axis-third-point");
    Fixture::Block.build(&mut driver).expect("the block");
    let points =
        [Point3 { x: 0.0, y: 0.0, z: 20.0 }, Point3 { x: 40.0, y: 0.0, z: 20.0 }, Point3 { x: 40.0, y: 30.0, z: 20.0 }];
    for at in points {
        datum_point_at(&mut driver, at);
    }
    let axis = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    driver.take(&axis).expect("taken");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("two-points")) });
    let mut counts = Vec::new();
    let mut said = Vec::new();
    for at in points {
        let before = driver.harness().told_count();
        driver.click_aim(&Aim::DatumPoint(at)).expect("a datum point clicked");
        driver.settle().expect("settled");
        driver.calm_frames();
        counts.push(driver.held_count("points"));
        said.extend(driver.harness().told_since(before).into_iter().filter(|t| t.tone == Tone::Info).map(|t| t.words));
    }
    driver.click_aim(&Aim::Vertex(Point3 { x: 40.0, y: 30.0, z: 10.0 })).expect("a vertex clicked");
    driver.settle().expect("settled");
    driver.calm_frames();
    counts.push(driver.held_count("points"));
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let def = driver.harness().read(|read| read.doc().axes().iter().last().map(|axis| axis.def.clone())).flatten();
    let first = driver.say(key!("vp-point1-set"));
    let two = driver.say(key!("vp-two-points-set"));
    driver.quit();
    assert_eq!(counts, [1, 2, 1, 2], "5.2.87: the points held after each of three clicks, then a vertex");
    assert_eq!(said, [first.clone(), two, first], "5.2.87: the words of the three clicks");
    let laid = match def {
        Some(qymcad_doc::AxisDef::Manual { origin, direction }) => {
            let n = |values: &qymcad_doc::XyzValues| {
                [&values.x, &values.y, &values.z].map(|v| match v.input() {
                    qymcad_doc::ValueInput::Literal(n) => Some((n * 1000.0).round() / 1000.0),
                    qymcad_doc::ValueInput::Formula(_) => None,
                })
            };
            Some([n(&origin), n(&direction)])
        }
        _ => None,
    };
    let expected = [[Some(40.0), Some(30.0), Some(20.0)], [Some(0.0), Some(0.0), Some(-10.0)]];
    assert_eq!(laid, Some(expected), "5.2.87: the axis through the datum point and the vertex");
}

/// A POINT AT A VERTEX HOLDS THE VERTEX: "To a vertex" chosen, the far top corner clicked and Enter make a point placed
/// at that vertex by its name, which travels with it, as the released point at a vertex was associative
/// (`take_vertex`), not three numbers typed.
#[test]
fn a_point_at_a_vertex_holds_the_vertex() {
    let mut driver = start("point-at-vertex");
    Fixture::Block.build(&mut driver).expect("the block");
    let point = driver.tool("part", code!("datum-point")).expect("the datum point");
    // "To a vertex" with no vertex clicked: Enter waits for one, as the released `cmd_ready` held it (`pt_vert`)
    driver.take(&point).expect("taken");
    choose(&mut driver, &ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("vertex")) });
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let waited = driver.tool_in_hand().is_some() && driver.last_node(Some(qymcad_doc::FeatureCode::Point)).is_err();
    driver.put_down().expect("put down");
    let using = qymcad_harness::ToolUse {
        modes: vec![ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("vertex")) }],
        ..qymcad_harness::ToolUse::of(point, vec![Aim::Vertex(Point3 { x: 40.0, y: 30.0, z: 10.0 })], Vec::new())
    };
    let used = driver.use_tool(&using);
    driver.settle().expect("settled");
    let def = driver.harness().read(|read| read.doc().points().iter().last().map(|point| point.def.clone())).flatten();
    driver.quit();
    assert!(waited, "5.2.85: Enter with no vertex did not wait");
    assert!(matches!(def, Some(qymcad_doc::PointDef::AtVertex { .. })), "5.2.85: used {used:?}, the point is {def:?}");
}

/// A HANDLE OF A DATUM DRIVES ITS OWN FIELD ALONE, as the released handles of a datum did (`handle_drag`: an arrow of
/// a point moves its x, y or z, a ring of a plane its tilt about X, about Y or its turn): the arrow along X of a datum
/// point dragged 30 points changes X and leaves Y and Z; each ring of a new plane on XY dragged a sixth of its round
/// from the place of its rim farthest from the other handles changes its own field and leaves the other two.
#[test]
fn a_handle_of_a_datum_drives_its_own_field_alone() {
    use qymcad_doc::Axis3;
    let mut faults = Vec::new();
    let mut driver = start("datum-handles-drive");
    Fixture::Block.build(&mut driver).expect("the block");
    let point = driver.tool("part", code!("datum-point")).expect("the datum point");
    driver.take(&point).expect("the datum point taken");
    driver.settle().expect("settled");
    let [x, y, z] = [Axis3::X, Axis3::Y, Axis3::Z].map(|axis| driver.say(axis.word()));
    let arrow = crate::laid_handles(&mut driver)
        .and_then(|handles| crate::arrow_on_screen(&handles, "at-x-arrow"))
        .expect("GUARD: the arrow along X is laid");
    faults.extend(driven(&mut driver, &Fields { own: x, others: [y, z] }, &crate::along_arrow(arrow, 30.0)).err());
    driver.quit();
    let rings = [
        RingCase { ring: "tilt-x-ring", own: key!("f-tilt-x"), others: [key!("f-tilt-y"), key!("f-turn")] },
        RingCase { ring: "tilt-y-ring", own: key!("f-tilt-y"), others: [key!("f-tilt-x"), key!("f-turn")] },
        RingCase { ring: "turn-ring", own: key!("f-turn"), others: [key!("f-tilt-x"), key!("f-tilt-y")] },
    ];
    for case in rings {
        let mut driver = start(&format!("datum-plane-{}", case.ring));
        driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
        let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
        driver.take(&plane).expect("the datum plane taken");
        driver.click_aim(&crate::part_profile::PLANE_XY).expect("the base plane XY clicked");
        driver.settle().expect("settled");
        let fields = Fields { own: driver.say(case.own), others: case.others.map(|key| driver.say(key)) };
        match crate::round_drag(&mut driver, case.ring) {
            Some(path) => faults.extend(driven(&mut driver, &fields, &path).err()),
            None => faults.push(format!("no ring {} laid", case.ring)),
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "2.3.43, 2.3.44: {faults:#?}");
}

/// A ring of a datum plane and the captions of the field it drives and of the two it leaves.
struct RingCase {
    ring: &'static str,
    own: qymcad_phrase::Key,
    others: [qymcad_phrase::Key; 2],
}

/// Three fields, the one a handle drives and the two it leaves: their captions, or the texts they show.
#[derive(Debug, PartialEq)]
struct Fields {
    own: String,
    others: [String; 2],
}

/// The texts the fields after the captions `fields` show, read off the window; `None` for one not found.
fn shown(driver: &mut Driver, fields: &Fields) -> Option<Fields> {
    let mut read = |caption: &String| driver.field_at_geometry(caption).and_then(|node| node.value);
    let own = read(&fields.own)?;
    let [first, second] = &fields.others;
    Some(Fields { own, others: [read(first)?, read(second)?] })
}

/// The drag `path` changes the field `fields.own` and leaves the others, all three read on the window; a fault in
/// words otherwise.
fn driven(driver: &mut Driver, fields: &Fields, path: &qymcad_harness::DragPath) -> Result<(), String> {
    let own = &fields.own;
    let before = shown(driver, fields).ok_or_else(|| format!("{own}: a field of the three is not on the window"))?;
    driver.drag(path).map_err(|error| format!("{own}: the drag {error}"))?;
    driver.settle().map_err(|error| format!("{own}: {error}"))?;
    let after = shown(driver, fields).ok_or_else(|| format!("{own}: a field is gone after the drag"))?;
    if before.own != after.own && before.others == after.others {
        Ok(())
    } else {
        Err(format!("a drag driving {own}: the fields read {before:?}, then {after:?}"))
    }
}

/// THE PREVIEW OF A DATUM PLANE OFF XZ STANDS WHERE ENTER PUTS IT: a new part, the datum plane on the base plane XZ
/// with an offset of 10 - its square stands at y = +10, the side across XZ, as the rebuild lays it. Reported behaviour:
/// an offset of 100 from XZ was previewed on one side, and Enter put the plane on the other.
#[test]
fn the_preview_of_a_datum_plane_off_xz_stands_where_enter_puts_it() {
    use qymcad_raster::{Overlay, OverlayRole, Space};
    let mut driver = start("datum-plane-xz-side");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("taken");
    driver.click_aim(&Aim::Space(Point3 { x: 15.0, y: 0.0, z: 15.0 })).expect("the base plane XZ clicked");
    driver.type_field(&FieldKey::of(code!("offset")), "10").expect("10 typed");
    driver.settle().expect("the preview laid");
    let ys: Vec<f64> = crate::held_overlays(&mut driver)
        .iter()
        .flat_map(|item| match item {
            Overlay::Lines { space: Space::World, points, role: OverlayRole::PreviewHelper, .. } => {
                points.iter().map(|p| p.y).collect()
            }
            Overlay::Lines { .. }
            | Overlay::Curves { .. }
            | Overlay::ScreenLines { .. }
            | Overlay::Faces { .. }
            | Overlay::Triangles { .. }
            | Overlay::Region { .. }
            | Overlay::Glyph { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. }
            | Overlay::Kept(_) => Vec::new(),
        })
        .collect();
    driver.quit();
    assert!(!ys.is_empty(), "GUARD: the plane is previewed");
    assert!(ys.iter().all(|y| (y - 10.0).abs() < 1e-6), "the square stands at y {ys:?}, not at 10");
}

/// A DATUM PLANE OF AN ASSEMBLY STANDS ON A FACE OF A PART PLACED IN IT: the datum plane taken in the assembly, the top
/// of the block clicked and 5 typed - the plane is a record of the assembly, it stands 5 over the top at 15, and the
/// assembly holds a reference to the face it reads. Red before: the click on the block was refused, "an assembly holds
/// no body".
#[test]
fn a_datum_plane_of_an_assembly_stands_on_a_face_of_a_part_placed_in_it() {
    let mut driver = start("datum-plane-in-assembly");
    Fixture::BlockInAssembly.build(&mut driver).expect("the block in an assembly");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    let using = qymcad_harness::ToolUse::of(
        plane,
        vec![Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })],
        vec![qymcad_harness::Typed::number(code!("offset"), 5.0)],
    );
    let used = driver.use_tool(&using);
    driver.settle().expect("settled");
    let seen = driver.harness().read(|read| {
        let doc = read.doc();
        let made = doc.timeline().in_order().find(|node| matches!(node.kind, qymcad_doc::FeatureKind::Plane(_)));
        let plane = made
            .and_then(|node| if let qymcad_doc::FeatureKind::Plane(plane) = node.kind { Some(plane) } else { None });
        let height = plane.and_then(|plane| match read.derived().datums().get(&qymcad_doc::AnyId::Plane(plane)) {
            Some(qymcad_rebuild::DatumPlace::Plane(frame)) => Some(frame.origin.z),
            Some(qymcad_rebuild::DatumPlace::Axis(_) | qymcad_rebuild::DatumPlace::Point(_)) | None => None,
        });
        let root = doc.root();
        AssemblyPlane {
            root,
            owner: made.map(|node| node.part),
            height,
            refs: doc.external_refs().iter().filter(|r| r.consumer == root).count(),
        }
    });
    driver.quit();
    let seen = seen.expect("the program runs");
    let stands = seen.height.is_some_and(|z| (z - 15.0).abs() < 1e-6);
    assert!(used.is_ok() && seen.owner == Some(seen.root) && stands && seen.refs == 1, "used {used:?}, {seen:?}");
}

/// What a check reads of the datum plane made in an assembly.
#[derive(Debug)]
struct AssemblyPlane {
    /// The root assembly.
    root: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    /// The component the plane's node stands in.
    owner: Option<qymcad_doc::Id<qymcad_doc::ComponentRec>>,
    /// The height the plane stands at.
    height: Option<f64>,
    /// The references the root holds.
    refs: usize,
}
