//! A face of a body taken by a tool of the part: a cut up to a plane picked, a face extruded, swept or lofted as a
//! profile, with a contour in either order, and a face off the plane of the profile refused.

use super::{
    Aim, ChoiceKey, FeatureCode, FeatureKind, HOLE_RADIUS, ModeKey, Point2, Point3, ToolUse, Typed,
    block_with_circle_on_top, code, key, last_kind, preview_volume, refusals, sketch, sketches, solid_volume, start,
};

/// A target of a cut up to a plane: its name, the datum plane laid first (its offset from XY), and where it is clicked.
struct UpTo {
    target: &'static str,
    datum: Option<&'static str>,
    aim: Aim,
    depth: f64,
}

/// A CUT UP TO A PLANE TAKES WHAT THE CLICK PICKS: the circle 10 across on the top of the block 40 x 30 x 10, cut "up
/// to a face", takes the base plane XY clicked beside the block and cuts down to it (12000 - 785.4 mm^3), and a datum
/// plane 5 above XY clicked beside the block and cuts down to it (12000 - 392.7 mm^3); the cut applied leaves that
/// volume. Reported behaviour: up to a face, faces and surfaces could not be picked and everything went red.
#[test]
fn a_cut_up_to_a_plane_takes_what_the_click_picks() {
    let mut faults = Vec::new();
    let cases = [
        UpTo { target: "the base plane XY", datum: None, aim: crate::part_profile::PLANE_XY, depth: 10.0 },
        UpTo {
            target: "a datum plane 5 above XY",
            datum: Some("5"),
            aim: Aim::Space(Point3 { x: 15.0, y: -15.0, z: 5.0 }),
            depth: 5.0,
        },
    ];
    for case in cases {
        let wanted = 12000.0 - std::f64::consts::PI * HOLE_RADIUS * HOLE_RADIUS * case.depth;
        let mut driver = block_with_circle_on_top("extent-up-to-plane");
        if let Some(offset) = case.datum {
            let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
            driver.take(&plane).expect("the datum plane taken");
            driver.click_aim(&crate::part_profile::PLANE_XY).expect("the base plane XY clicked");
            driver.type_field(&qymcad_tool::FieldKey::new("offset").expect("a key"), offset).expect("the offset typed");
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
        }
        let circle = *sketches(&driver).last().expect("the sketch on the top");
        driver.select_row(circle).expect("the sketch on the top selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
        driver.set_mode(&cut).expect("the cut chosen");
        let to_face =
            qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("to-face")) };
        driver.set_mode(&to_face).expect("up to a face");
        driver.settle().expect("settled");
        // the side and the crossing are the person's to set up to a face
        for word in [key!("cmd-flip"), key!("cmd-up-to-last")] {
            if driver.widget(&driver.say(word)).is_none() {
                faults.push(format!("{}: up to a face shows no {word:?}", case.target));
            }
        }
        let picked = driver.click_aim(&case.aim).is_ok();
        driver.settle().expect("settled");
        let previewed = preview_volume(&driver);
        let applied = driver.enter().and_then(|()| driver.settle());
        let left = solid_volume(&mut driver);
        driver.quit();
        let near = |volume: Option<f64>| volume.is_some_and(|v| (v - wanted).abs() < wanted * 0.001);
        if !picked || !near(previewed) || applied.is_err() || !near(left) {
            faults.push(format!(
                "{}: picked {picked}, preview {previewed:?}, left {left:?}, wanted {wanted}",
                case.target
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A face of a body extruded: the fixture, 10 high, and where its top is clicked.
struct FaceUp {
    fixture: qymcad_harness::Fixture,
    at: Point3,
}

/// A FACE OF A BODY IS EXTRUDED AS A PROFILE: the block 40 x 30 x 10, the extrusion taken with nothing picked, its top
/// clicked as the region and 5 typed: the block grows to 40 x 30 x 15, half again its volume (18000 mm^3); a block
/// drilled through grows by half again too - the face goes with its hole - with no sketch drawn on it; reopened by its
/// row, the extrusion holds the face again. Reported behaviour: in the extrusion,
/// the loft and the sweep only the contours of a sketch could be picked, not the faces of bodies.
#[test]
fn a_face_of_a_body_is_extruded_as_a_profile() {
    let rows = [
        FaceUp { fixture: qymcad_harness::Fixture::Block, at: Point3 { x: 20.0, y: 15.0, z: 10.0 } },
        FaceUp { fixture: qymcad_harness::Fixture::BlockWithHole, at: Point3 { x: 5.0, y: 5.0, z: 10.0 } },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut driver = start("extrude-a-face");
        row.fixture.build(&mut driver).expect("the block");
        let before = solid_volume(&mut driver).unwrap_or(0.0);
        driver.clear_selection().expect("nothing selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let picked = driver.click_aim(&Aim::Face(row.at)).is_ok();
        driver.settle().expect("settled");
        let length = qymcad_tool::FieldKey::new("length").expect("a field key");
        let typed = driver.type_field(&length, "5").is_ok();
        driver.settle().expect("settled");
        let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
        let left = solid_volume(&mut driver);
        // reopened by its row, the extrusion holds the face again
        let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
        driver.open_row(node).expect("the extrusion reopened");
        driver.settle().expect("settled");
        let held = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len());
        driver.quit();
        let wanted = 1.5 * before;
        if !(picked && typed && applied && left.is_some_and(|v| (v - wanted).abs() < 1.0) && held == Some(1)) {
            faults.push(format!(
                "picked {picked}, typed {typed}, applied {applied}, left {left:?}, wanted {wanted}, held reopened {held:?}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The order a face of the block and the circle on its top are clicked in.
#[derive(Clone, Copy, Debug)]
enum Order {
    /// The face first, then the circle.
    FaceFirst,
    /// The circle first, then the face.
    CircleFirst,
}

/// A FACE AND A CONTOUR ARE ONE PROFILE IN EITHER ORDER: the block 40 x 30 x 10 with a circle 10 across drawn on its
/// top, the extrusion taken, the top (by a corner, off the circle) and the circle clicked in either order, 5 typed:
/// both stay held and the block grows by its top, the circle inside it, to 18000 mm^3. A sketch picked after a face
/// dropped the face and the extrusion grew by the circle alone (12392.7 mm^3).
#[test]
fn a_face_and_a_contour_are_one_profile_in_either_order() {
    let face = Aim::Face(Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let circle = Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 });
    let mut faults = Vec::new();
    for order in [Order::FaceFirst, Order::CircleFirst] {
        let mut driver = block_with_circle_on_top("extrude-a-face-and-a-contour");
        driver.clear_selection().expect("nothing selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let clicks = match order {
            Order::FaceFirst => [&face, &circle],
            Order::CircleFirst => [&circle, &face],
        };
        for aim in clicks {
            driver.click_aim(aim).expect("clicked");
            driver.settle().expect("settled");
        }
        let held = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len());
        let length = qymcad_tool::FieldKey::new("length").expect("a field key");
        driver.type_field(&length, "5").expect("5 typed");
        driver.settle().expect("settled");
        let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
        let left = solid_volume(&mut driver);
        driver.quit();
        if held != Some(2) || !applied || !left.is_some_and(|v| (v - 18000.0).abs() < 1.0) {
            faults.push(format!("{order:?}: held {held:?}, applied {applied}, left {left:?}, wanted 18000"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A FACE OFF THE PLANE OF THE PROFILE IS REFUSED AT THE CLICK: the top of the block 40 x 30 x 10 clicked as a region
/// of the extrusion, then its side at x = 40: the side is refused in words, the top alone stays held - as a face that
/// is not flat is refused at the click, not after Enter.
#[test]
fn a_face_off_the_plane_of_the_profile_is_refused_at_the_click() {
    let mut driver = start("extrude-a-face-off-plane");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    driver.clear_selection().expect("nothing selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top clicked");
    driver.settle().expect("settled");
    let _ = driver.click_aim(&Aim::Face(Point3 { x: 40.0, y: 15.0, z: 5.0 }));
    driver.settle().expect("settled");
    let held = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len());
    let said = refusals(&driver);
    let wanted = driver.say(key!("rebuild-face-off-profile"));
    driver.quit();
    assert!(
        held == Some(1) && said.contains(&wanted),
        "held {held:?}, said {said:?}, wanted {wanted:?} and the top alone held"
    );
}

/// A FACE OF A BODY IS SWEPT AS A PROFILE: the block 40 x 30 x 10 and a line on XZ from (0, 10) to (0, 30) - along Z
/// from the top of the block up 20; the sweep taken with nothing selected, the top clicked as the region and the line's
/// row as the path: the block grows to 40 x 30 x 30, three times its volume (36000 mm^3); reopened, the sweep holds the
/// face and the path again.
#[test]
fn a_face_of_a_body_is_swept_as_a_profile() {
    let mut driver = start("sweep-a-face");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let before = solid_volume(&mut driver).unwrap_or(0.0);
    // XZ clicked where the line of sight misses the block: a pick takes a body before a plane behind it
    let plane_xz = Aim::Space(Point3 { x: 30.0, y: 0.0, z: 50.0 });
    sketch(&mut driver, plane_xz, |driver| {
        let line = driver.tool("sketch", code!("line")).expect("the line");
        let ends = vec![Aim::Sheet(Point2 { x: 0.0, y: 10.0 }), Aim::Sheet(Point2 { x: 0.0, y: 30.0 })];
        driver.use_tool(&ToolUse::drawn(line, ends)).expect("the line drawn");
    });
    let path = *sketches(&driver).last().expect("the line's sketch");
    driver.clear_selection().expect("nothing selected");
    let sweep = driver.tool("part", code!("sweep")).expect("the sweep");
    driver.take(&sweep).expect("the sweep taken");
    driver.settle().expect("settled");
    let picked = driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).is_ok();
    driver.settle().expect("settled");
    let words = driver.row_words(path).expect("the path's row");
    let pathed = driver.click_aim(&Aim::Named(words)).is_ok();
    driver.settle().expect("settled");
    let held_before = (driver.held_count("profiles"), driver.held_count("path"));
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let left = solid_volume(&mut driver);
    let told = refusals(&driver);
    let faces = match last_kind(&driver, FeatureCode::Sweep) {
        Some(FeatureKind::Sweep(sweep)) => sweep.faces.len(),
        _ => 0,
    };
    let node = driver.last_node(Some(FeatureCode::Sweep)).expect("the sweep");
    driver.open_row(node).expect("the sweep reopened");
    driver.settle().expect("settled");
    let held_after = (driver.held_count("profiles"), driver.held_count("path"));
    driver.quit();
    let wanted = 3.0 * before;
    assert!(
        picked
            && pathed
            && held_before == (1, 1)
            && applied
            && faces == 1
            && left.is_some_and(|v| (v - wanted).abs() < 1.0)
            && held_after == (1, 1),
        "picked {picked}, path {pathed}, held {held_before:?}, applied {applied}, faces {faces}, left {left:?}, wanted \
         {wanted}, reopened {held_after:?}; told {told:?}"
    );
}

/// A FACE OF A BODY IS A SECTION OF A LOFT: the block 40 x 30 x 10 and a rectangle 40 x 30 from the origin on a datum
/// plane 30 above XY; the loft taken with nothing selected, the top of the block clicked as its first section and the
/// rectangle's row as its second: the walls run straight up from the top to the rectangle, the block grows to
/// 40 x 30 x 30, 36000 mm^3; reopened, the loft holds both sections again. Reported behaviour: in the extrusion, the
/// loft and the sweep only the contours of a sketch could be picked, not the faces of bodies.
#[test]
fn a_face_of_a_body_is_a_section_of_a_loft() {
    let mut driver = start("loft-a-face");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let before = solid_volume(&mut driver).unwrap_or(0.0);
    let datum = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    let over = vec![Typed::number(code!("offset"), 30.0)];
    driver.use_tool(&ToolUse::of(datum, vec![crate::part_profile::PLANE_XY], over)).expect("the plane 30 above XY");
    let plane = driver.last_node(None).expect("the datum plane");
    let words = driver.row_words(plane).expect("the plane's row");
    sketch(&mut driver, Aim::Named(words), |driver| {
        let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
        let corners = vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 }), Aim::Sheet(Point2 { x: 40.0, y: 30.0 })];
        driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the rectangle drawn");
    });
    let upper = *sketches(&driver).last().expect("the rectangle's sketch");
    driver.clear_selection().expect("nothing selected");
    let loft = driver.tool("part", code!("loft")).expect("the loft");
    driver.take(&loft).expect("the loft taken");
    driver.settle().expect("settled");
    let picked = driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).is_ok();
    driver.settle().expect("settled");
    let words = driver.row_words(upper).expect("the rectangle's row");
    let second = driver.click_aim(&Aim::Named(words)).is_ok();
    driver.settle().expect("settled");
    let held_before = driver.held_count("sections");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let grown = solid_volume(&mut driver);
    let told = refusals(&driver);
    let node = driver.last_node(Some(FeatureCode::Loft));
    let held_after = match node {
        Ok(node) => {
            driver.open_row(node).expect("the loft reopened");
            driver.settle().expect("settled");
            driver.held_count("sections")
        }
        Err(_) => 0,
    };
    driver.quit();
    let wanted = 3.0 * before;
    assert!(
        picked
            && second
            && held_before == 2
            && applied
            && grown.is_some_and(|v| (v - wanted).abs() < 1.0)
            && held_after == 2,
        "picked {picked}, second {second}, held {held_before}, applied {applied}, grown {grown:?}, wanted {wanted}, \
         reopened {held_after}; told {told:?}"
    );
}

/// How far the volume of the shown mesh of two round columns stands under the exact one, mm^3: their circles are laid
/// as polygons within the sag, 1.99 mm^3 short on the columns of 5 and 3 measured.
const MESH_SLACK: f64 = 3.0;

/// A circle of `radius` drawn about `centre` of the sketch open.
fn circle_at(driver: &mut qymcad_harness::Driver, centre: Point2, radius: f64) {
    let circle = driver.tool("sketch", code!("circle")).expect("the circle");
    let rim = Point2 { x: centre.x + radius, y: centre.y };
    driver.use_tool(&ToolUse::drawn(circle, vec![Aim::Sheet(centre), Aim::Sheet(rim)])).expect("the circle drawn");
}

/// CONTOURS OF TWO SKETCHES IN ONE PLANE ARE ONE PROFILE, ONE OFF IT IS REFUSED AT THE CLICK: the block 40 x 30 x 10
/// with the circle of 5 about (20, 15) drawn on its top, a second sketch on the top holding a circle of 3 about (5, 5)
/// and a third on its front face holding a circle of 3 about its corner. The extrusion taken, the first circle and the
/// second clicked, 5 typed: both are held and both grow on the block, 12000 + 5 pi (25 + 9) = 12534.07 mm^3. The
/// circle of the front face clicked after them is refused in words and the two stay held. Reported behaviour: a contour
/// of a second sketch was refused, and only one sketch could be extruded at a time.
#[test]
fn contours_of_two_sketches_in_one_plane_are_one_profile_and_one_off_it_is_refused_at_the_click() {
    let mut driver = block_with_circle_on_top("extrude-two-sketches");
    sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), |driver| {
        circle_at(driver, Point2 { x: 5.0, y: 5.0 }, 3.0);
    });
    sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 }), |driver| {
        circle_at(driver, Point2 { x: 0.0, y: 0.0 }, 3.0);
    });
    driver.clear_selection().expect("nothing selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    for aim in [Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), Aim::Face(Point3 { x: 5.0, y: 5.0, z: 10.0 })] {
        driver.click_aim(&aim).expect("a circle clicked");
        driver.settle().expect("settled");
    }
    let _ = driver.click_aim(&Aim::Face(Point3 { x: 1.0, y: 0.0, z: 1.0 }));
    driver.settle().expect("settled");
    let held = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len());
    let said = refusals(&driver);
    let wanted = driver.say(key!("profile-region-off-plane"));
    let length = qymcad_tool::FieldKey::new("length").expect("a field key");
    driver.type_field(&length, "5").expect("5 typed");
    driver.settle().expect("settled");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let left = solid_volume(&mut driver);
    driver.quit();
    let grown = 12000.0 + 5.0 * std::f64::consts::PI * (25.0 + 9.0);
    assert!(
        held == Some(2) && said.contains(&wanted) && applied && left.is_some_and(|v| (v - grown).abs() < MESH_SLACK),
        "held {held:?}, said {said:?} (wanted {wanted:?}), applied {applied}, left {left:?}, wanted {grown:.2}"
    );
}
