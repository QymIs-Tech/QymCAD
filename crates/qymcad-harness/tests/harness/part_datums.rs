//! THE DATUMS OF A PART driven through the window and read against the released program: an axis by hand with no
//! direction refused, an axis through two points that starts again at a third, a point at a vertex holding it, a plane
//! shifted along its base by its arrows and seen through the body it stands in.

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
            Some(qymcad_rebuild::DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) => Some(frame.origin.z),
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

/// Where the last datum plane of the document stands, as the rebuild placed it.
fn plane_frame(driver: &mut Driver) -> Option<qymcad_math::Frame3> {
    driver
        .harness()
        .read(|read| {
            let plane = read.doc().planes().iter().last()?.id;
            match read.derived().datums().get(&qymcad_doc::AnyId::Plane(plane))? {
                qymcad_rebuild::DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. }) => Some(*frame),
                qymcad_rebuild::DatumPlace::Axis(_) | qymcad_rebuild::DatumPlace::Point(_) => None,
            }
        })
        .flatten()
}

/// The arrow `arrow` of the tool in hand dragged 30 points along itself.
fn arrow_dragged(driver: &mut Driver, arrow: &str) -> Result<(), String> {
    let handles = crate::laid_handles(driver).ok_or("no tool in hand")?;
    let laid = crate::arrow_on_screen(&handles, arrow).ok_or_else(|| format!("no arrow {arrow} laid"))?;
    driver.drag(&crate::along_arrow(laid, 30.0)).map_err(|error| format!("{arrow}: {error}"))?;
    driver.settle().map_err(|error| format!("{arrow}: {error}"))
}

/// A base plane clicked and the axes of the world its shifts and its offset go along.
struct ShiftCase {
    name: &'static str,
    base: Aim,
    x: qymcad_doc::Axis3,
    y: qymcad_doc::Axis3,
    offset: qymcad_doc::Axis3,
}

/// The faults of `case`: the plane made with both its arrows of a shift dragged, reopened by its row and dragged along
/// X again, then undone.
fn shifted_by_its_arrows(case: &ShiftCase) -> Result<(), String> {
    let mut driver = start(&format!("datum-plane-shift-{}", case.name));
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("the datum plane taken");
    driver.click_aim(&case.base).expect("the base plane clicked");
    driver.settle().expect("settled");
    let mut stood = Vec::new();
    arrow_dragged(&mut driver, "shift-x-arrow")?;
    arrow_dragged(&mut driver, "shift-y-arrow")?;
    crate::entered(&mut driver);
    stood.push(plane_frame(&mut driver).ok_or("the plane made stands nowhere")?.origin);
    let row = driver.last_node(Some(qymcad_doc::FeatureCode::Plane)).map_err(|error| error.to_string())?;
    driver.open_row(row).map_err(|error| error.to_string())?;
    driver.settle().map_err(|error| error.to_string())?;
    arrow_dragged(&mut driver, "shift-x-arrow")?;
    crate::entered(&mut driver);
    stood.push(plane_frame(&mut driver).ok_or("the plane reopened stands nowhere")?.origin);
    driver.undo().map_err(|error| error.to_string())?;
    driver.settle().map_err(|error| error.to_string())?;
    stood.push(plane_frame(&mut driver).ok_or("the plane undone stands nowhere")?.origin);
    driver.quit();
    let [made, again, undone] = stood[..] else { return Err(format!("{}: read at {stood:?}", case.name)) };
    let along = |axis: qymcad_doc::Axis3, at: Point3| axis.of(at.to_vec());
    let moved = along(case.x, made) > 1.0 && along(case.y, made) > 1.0;
    let off = [made, again].iter().all(|at| (along(case.offset, *at) - 10.0).abs() < 1e-6);
    let further =
        along(case.x, again) > along(case.x, made) + 1.0 && (along(case.y, again) - along(case.y, made)).abs() < 1e-6;
    if moved && off && further && undone.distance(made) < 1e-6 {
        Ok(())
    } else {
        Err(format!("{}: made at {made:?}, dragged again to {again:?}, undone to {undone:?}", case.name))
    }
}

/// A DATUM PLANE IS SHIFTED ALONG ITS OWN TWO DIRECTIONS BY ITS ARROWS. Reported behaviour: a datum plane could be
/// moved one way alone, along its normal, and tilted; up, down, left and right it could not be moved. On XY and on XZ
/// each of the two arrows dragged 30 points and Enter: the plane stands moved along both axes of its base, still 10 off
/// it; reopened by its row, the arrow along X moves it on along X alone, and one undo puts it back.
#[test]
fn a_datum_plane_is_shifted_along_its_base_by_its_arrows() {
    use qymcad_doc::Axis3::{X, Y, Z};
    let cases = [
        ShiftCase { name: "xy", base: crate::part_profile::PLANE_XY, x: X, y: Y, offset: Z },
        ShiftCase { name: "xz", base: crate::part_profile::PLANE_XZ, x: X, y: Z, offset: Y },
    ];
    let faults: Vec<String> = cases.iter().filter_map(|case| shifted_by_its_arrows(case).err()).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A flat face a datum plane is laid off, and how its part stands in the world.
struct FaceCase {
    name: &'static str,
    /// A place of the face, of the world.
    face: Point3,
    /// The part the face is of, opened.
    build: fn(&mut Driver),
    /// Where a place of the part stands in the world.
    in_world: fn(Point3) -> Point3,
}

/// How far on the screen the plane made may stand from where its arrows stood before Enter, points.
const SAME_PLACE: f64 = 0.5;

/// The faults of `case`: the plane made off the face with both the arrows of its shift dragged stands where they stood.
fn stands_by_its_arrows(case: &FaceCase) -> Result<(), String> {
    let mut driver = start(&format!("datum-plane-face-{}", case.name));
    (case.build)(&mut driver);
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("the datum plane taken");
    driver.click_aim(&Aim::Face(case.face)).expect("the face clicked");
    driver.settle().expect("settled");
    let foot = |driver: &mut Driver| {
        let handles = crate::laid_handles(driver).ok_or("no tool in hand")?;
        crate::foot_on_screen(&handles, "offset-arrow").ok_or("no arrow of the offset laid")
    };
    let _picture = driver.save_picture(&format!("datum-plane-face-{}-taken", case.name));
    let _w = driver.harness().window_picture().ok().map(|p| p.picture.png());
    let taken = foot(&mut driver)?;
    arrow_dragged(&mut driver, "shift-x-arrow")?;
    arrow_dragged(&mut driver, "shift-y-arrow")?;
    let let_go = foot(&mut driver)?;
    crate::entered(&mut driver);
    let made = plane_frame(&mut driver).ok_or("the plane made stands nowhere")?.origin;
    let stands = driver.on_screen((case.in_world)(made)).ok_or("the plane made is off the screen")?;
    let _picture = driver.save_picture(&format!("datum-plane-face-{}", case.name));
    driver.quit();
    let stands = qymcad_view::ScreenPoint { x: f64::from(stands.x), y: f64::from(stands.y) };
    let off = stands.distance(let_go);
    if let_go.distance(taken) > 10.0 && off <= SAME_PLACE {
        Ok(())
    } else {
        Err(format!("{}: taken at {taken:?}, let go at {let_go:?}, made {off} points off, at {made:?}", case.name))
    }
}

/// A DATUM PLANE OFF A FACE STANDS WHERE ITS ARROWS WERE LET GO: off the top of a block, and off the top of a block
/// turned a quarter in its assembly, whose arrows go along the axes of the part. Laid by the middle of the face, the
/// arrows and the plane shown stand half the block away from where Enter puts it.
#[test]
fn a_datum_plane_off_a_face_stands_where_its_arrows_were_let_go() {
    let cases = [
        FaceCase {
            name: "block",
            face: Point3 { x: 20.0, y: 15.0, z: 10.0 },
            build: |driver| Fixture::Block.build(driver).expect("the block"),
            in_world: |at| at,
        },
        FaceCase {
            name: "turned-part",
            face: Point3 { x: -15.0, y: 80.0, z: 10.0 },
            build: crate::part_placed::in_a_turned_part,
            in_world: |at| Point3 { x: -at.y, y: at.x, z: at.z },
        },
    ];
    let faults: Vec<String> = cases
        .iter()
        .filter_map(|case| stands_by_its_arrows(case).err().map(|e| format!("{}: {e}", case.name)))
        .collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A piece of a line of space.
#[derive(Clone, Copy)]
struct PieceOfSpace {
    from: Point3,
    to: Point3,
}

/// The piece of a line inside the block (40 x 30 x 10), 5 over XY and 25 off the origin along X: of the
/// outline of a datum plane, of a datum axis. It is away from the walls, so the way of sight to it crosses the top of
/// the block.
const INSIDE: PieceOfSpace =
    PieceOfSpace { from: Point3 { x: 25.0, y: 8.0, z: 5.0 }, to: Point3 { x: 25.0, y: 20.0, z: 5.0 } };
/// A piece of the middle of that datum plane, beside the block and away from the outline and the normal: only a fill of
/// the plane draws over it.
const OF_THE_FILL: PieceOfSpace =
    PieceOfSpace { from: Point3 { x: -20.0, y: -15.0, z: 5.0 }, to: Point3 { x: -5.0, y: -15.0, z: 5.0 } };
/// A place of space seen off the block and off the square of a datum plane, where the pointer rests while the view is
/// looked at: over the plane it would light it.
const OFF_THE_BLOCK: Point3 = Point3 { x: 80.0, y: -80.0, z: 0.0 };
/// How far a channel of a pixel must stand from what it was before the plane to count as drawn on.
const DRAWN_ON: u8 = 16;
/// How many pixels along the piece must be drawn on: half of its run is dashes, and the piece is some hundred points
/// long on the screen.
const DRAWN_AT_LEAST: usize = 15;

/// The window with the pointer off the block, the program at rest.
fn window_at_rest(driver: &mut Driver) -> qymcad_raster::Picture {
    let off = driver.on_screen(OFF_THE_BLOCK).expect("a place off the block on the screen");
    driver.rest_over(off);
    driver.settle().expect("the program comes to rest");
    driver.harness().window_picture().expect("a picture of the window").picture
}

/// The window before a datum was laid and after it.
struct BeforeAfter {
    before: qymcad_raster::Picture,
    after: qymcad_raster::Picture,
}

/// The pixels along `piece` that `after` draws apart from `before`.
fn drawn_on(driver: &mut Driver, piece: PieceOfSpace, seen: &BeforeAfter) -> usize {
    let BeforeAfter { before, after } = seen;
    let from = driver.on_screen(piece.from).expect("the piece on the screen");
    let to = driver.on_screen(piece.to).expect("the piece on the screen");
    let line = crate::part_refused::ScreenLine { from, to };
    crate::part_refused::pixels_near(after.size(), line)
        .into_iter()
        .filter(|at| {
            let pair = before.at(*at).zip(after.at(*at));
            pair.is_some_and(|(was, now)| {
                let colour = egui::Color32::from_rgb(was.r, was.g, was.b);
                !qymcad_harness::drawn_in(now, qymcad_harness::Shade { colour, within: DRAWN_ON })
            })
        })
        .count()
}

/// A DATUM PLANE AND A DATUM AXIS INSIDE A BODY ARE SEEN THROUGH IT. Reported behaviour: a datum plane inside a body is
/// not seen, nothing tells that it is there. In the block, a datum plane 5 over XY, half way up it, and an axis at that
/// height along Y: the piece of each that runs inside the block is drawn over it, at rest and selected by its row. A
/// plane selected is filled as well, and is not at rest.
#[test]
fn a_datum_inside_a_body_is_seen_through_it() {
    let number = qymcad_harness::Typed::number;
    let plane = InsideCase {
        name: "datum-plane-inside-body",
        tool: code!("datum-plane"),
        kind: qymcad_doc::FeatureCode::Plane,
        modes: Vec::new(),
        picks: vec![crate::part_profile::PLANE_XY],
        typed: vec![number(code!("offset"), 5.0)],
    };
    let axis = InsideCase {
        name: "datum-axis-inside-body",
        tool: code!("datum-axis"),
        kind: qymcad_doc::FeatureCode::Axis,
        modes: vec![ModeIs { group: ModeKey::of(code!("by")), choice: ChoiceKey::of(code!("manual")) }],
        picks: Vec::new(),
        typed: vec![
            number(code!("at-x"), 25.0),
            number(code!("at-y"), 14.0),
            number(code!("at-z"), 5.0),
            number(code!("dir-x"), 0.0),
            number(code!("dir-y"), 1.0),
            number(code!("dir-z"), 0.0),
        ],
    };
    let faults: Vec<String> = [plane, axis].into_iter().filter_map(|case| seen_inside(case).err()).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A datum made inside the block, one of whose lines runs along the piece looked at.
struct InsideCase {
    name: &'static str,
    tool: qymcad_tool::Code,
    kind: qymcad_doc::FeatureCode,
    modes: Vec<ModeIs>,
    picks: Vec<Aim>,
    typed: Vec<qymcad_harness::Typed>,
}

/// Whether the datum of `case` is drawn over the block it stands in; what is wrong where it is not.
fn seen_inside(case: InsideCase) -> Result<(), String> {
    let InsideCase { name, tool, kind, modes, picks, typed } = case;
    let mut driver = start(name);
    Fixture::Block.build(&mut driver).expect("the block");
    let bare = window_at_rest(&mut driver);
    let tool = driver.tool("part", tool).expect("the tool");
    let using = qymcad_harness::ToolUse { modes, ..qymcad_harness::ToolUse::of(tool, picks, typed) };
    driver.use_tool(&using).expect("the datum made");
    driver.settle().expect("settled");
    driver.clear_selection().expect("the selection let go");
    let mut seen = BeforeAfter { before: bare, after: window_at_rest(&mut driver) };
    let at_rest = drawn_on(&mut driver, INSIDE, &seen);
    let filled_at_rest = drawn_on(&mut driver, OF_THE_FILL, &seen);
    let row = driver.last_node(Some(kind)).expect("the row of the datum");
    driver.select_row(row).expect("the datum selected by its row");
    seen.after = window_at_rest(&mut driver);
    let selected = drawn_on(&mut driver, INSIDE, &seen);
    let filled = drawn_on(&mut driver, OF_THE_FILL, &seen);
    let is_plane = kind == qymcad_doc::FeatureCode::Plane;
    let _picture = driver.save_picture(name);
    driver.quit();
    let fill_right = filled_at_rest == 0 && if is_plane { filled >= DRAWN_AT_LEAST } else { filled == 0 };
    if at_rest >= DRAWN_AT_LEAST && selected >= DRAWN_AT_LEAST && fill_right {
        Ok(())
    } else {
        Err(format!(
            "{name}: drawn over the block on {at_rest} pixels at rest and {selected} selected, the middle filled on \
             {filled_at_rest} at rest and {filled} selected"
        ))
    }
}
