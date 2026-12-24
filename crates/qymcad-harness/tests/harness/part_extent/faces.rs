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
                "picked {picked}, typed {typed}, applied {applied}, left {left:?}, wanted {wanted}, \
                 held reopened {held:?}"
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
    driver.click_aim(&Aim::Face(Point3 { x: 40.0, y: 15.0, z: 5.0 })).expect("the side clicked");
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
        crate::circle_drawn(driver, Point2 { x: 5.0, y: 5.0 }, 3.0);
    });
    sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 }), |driver| {
        crate::circle_drawn(driver, Point2 { x: 0.0, y: 0.0 }, 3.0);
    });
    driver.clear_selection().expect("nothing selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    for aim in [Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), Aim::Face(Point3 { x: 5.0, y: 5.0, z: 10.0 })] {
        driver.click_aim(&aim).expect("a circle clicked");
        driver.settle().expect("settled");
    }
    driver.click_aim(&Aim::Face(Point3 { x: 1.0, y: 0.0, z: 1.0 })).expect("the front clicked");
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

/// The path to an extrusion onto a base, the extrusion in hand: the driver, and the volume of the base by its mesh
/// before.
pub(super) struct OntoABase {
    pub(super) driver: qymcad_harness::Driver,
    base: f64,
}

/// A sphere R50 about the origin, a datum plane 60 above XY picked by the row of XY, a circle R10 about the axis drawn
/// on a sketch made from the card of the datum plane; the sketch selected and the extrusion taken.
pub(super) fn onto_a_sphere(name: &str) -> OntoABase {
    onto_a_base(name, Base::Sphere)
}

/// What a layer along a face is laid over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Base {
    /// A sphere R50 about the origin, the sketch 60 above XY with a circle R10 about the axis, the sphere clicked at
    /// (0, -30, 40).
    Sphere,
    /// The plate 60 x 40 x 10 with bosses 20 high on three corners - its box centred 10 above XY, above the sketch 8
    /// above XY inside the plate, a circle R5 about (30, 18) - its top clicked at (45, 20, 10). The centre of the box
    /// stands above the sketch while the material of the top lies below it: the box is no guide to the side of the
    /// face its material lies on.
    PlateWithBosses,
}

impl Base {
    /// How far above XY the sketch stands, as typed.
    fn offset(self) -> &'static str {
        match self {
            Base::Sphere => "60",
            Base::PlateWithBosses => "8",
        }
    }

    /// The centre of the circle of the sketch.
    fn centre(self) -> Point2 {
        match self {
            Base::Sphere => Point2 { x: 0.0, y: 0.0 },
            Base::PlateWithBosses => Point2 { x: 30.0, y: 18.0 },
        }
    }

    /// The radius of the circle of the sketch.
    fn radius(self) -> f64 {
        match self {
            Base::Sphere => 10.0,
            Base::PlateWithBosses => 5.0,
        }
    }

    /// Where the face the layer runs along is clicked.
    fn face(self) -> Point3 {
        match self {
            Base::Sphere => Point3 { x: 0.0, y: -30.0, z: 40.0 },
            Base::PlateWithBosses => Point3 { x: 45.0, y: 20.0, z: 10.0 },
        }
    }
}

/// The base `base`, a datum plane above XY picked by the row of XY, a circle drawn on a sketch made from the card of
/// the datum plane; the sketch selected and the extrusion taken.
fn onto_a_base(name: &str, base: Base) -> OntoABase {
    let mut driver = start(name);
    match base {
        Base::Sphere => {
            let sphere = driver.tool("part", code!("sphere")).expect("the sphere");
            let radius = Typed::number(code!("radius"), 50.0);
            let at = vec![Aim::Space(Point3::ORIGIN)];
            driver.use_tool(&ToolUse::of(sphere, at, vec![radius])).expect("the sphere placed");
        }
        Base::PlateWithBosses => {
            qymcad_harness::Fixture::PlateWithBosses.build(&mut driver).expect("the plate");
            driver.put_down().expect("nothing in hand");
        }
    }
    driver.settle().expect("settled");
    let ball = solid_volume(&mut driver).expect("the base measured");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("the datum plane taken");
    let xy = Aim::Row(qymcad_phrase::MessageKey::Builtin(key!("plane-xy")));
    driver.click_aim(&xy).expect("the base plane XY picked by its row");
    driver.type_field(&qymcad_tool::FieldKey::new("offset").expect("a key"), base.offset()).expect("the offset typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let datum = driver.last_node(Some(FeatureCode::Plane)).expect("the datum plane");
    driver.select_row(datum).expect("the datum plane's row picked");
    driver.press(key!("props-new-sketch-here")).expect("a new sketch on the datum plane");
    driver.settle().expect("settled");
    crate::circle_drawn(&mut driver, base.centre(), base.radius());
    driver.finish_open().expect("the sketch finished");
    let drawn = *sketches(&driver).last().expect("the sketch on the datum plane");
    driver.select_row(drawn).expect("the sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    OntoABase { driver, base: ball }
}

/// A CUT ALONG A SPHERE TAKES A LAYER UNDER ITS FACE: on that path to a sphere, the
/// extrusion switched to a cut "along a face", 2 typed and the sphere clicked - Enter takes off the layer 2 deep under
/// the cap of the sphere inside the circle R10: about the cap's area (2 pi 50 (50 - sqrt 2400) = 317.4 mm^2) times 2,
/// 627 mm^3. Reported behaviour: the sphere clicked was refused, "the face is not flat".
#[test]
fn a_cut_along_a_sphere_takes_a_layer_under_its_face() {
    let OntoABase { mut driver, base: ball } = onto_a_sphere("extent-along-sphere");
    let along = qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("along-face")) };
    driver.set_mode(&along).expect("along a face");
    let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
    driver.set_mode(&cut).expect("a cut");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(Point3 { x: 0.0, y: -30.0, z: 40.0 })).expect("the sphere clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), "2").expect("the depth typed");
    driver.settle().expect("settled");
    let said = refusals(&driver);
    let applied = driver.enter().and_then(|()| driver.settle());
    let left = solid_volume(&mut driver);
    driver.quit();
    let cap = 2.0 * std::f64::consts::PI * 50.0 * (50.0 - 2400.0_f64.sqrt());
    let layer = cap * 2.0;
    let taken = left.map(|left| ball - left);
    assert!(
        applied.is_ok() && taken.is_some_and(|taken| (taken - layer).abs() < layer * 0.05),
        "applied {applied:?}, taken {taken:?} mm^3, wanted about {layer}; said {said:?}"
    );
}

/// AN ADDITION ALONG A SPHERE GROWS A LAYER OVER ITS FACE BY A POSITIVE DEPTH: the same sphere and circle, "Along a
/// face" and "Add" chosen, the sphere clicked and 2 typed - the sphere grows by a layer 2 thick over the cap inside the
/// circle R10, its top rising from 50 to 52; as a cut takes a layer under the face by the same positive depth. Reported
/// behaviour: along a face, adding material asked -10 and a cut 10.
#[test]
fn an_addition_along_a_sphere_grows_a_layer_over_its_face_by_a_positive_depth() {
    let OntoABase { mut driver, base: ball } = onto_a_sphere("extent-along-sphere-add");
    let along = qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("along-face")) };
    driver.set_mode(&along).expect("along a face");
    let add = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("add")) };
    driver.set_mode(&add).expect("an addition");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Face(Point3 { x: 0.0, y: -30.0, z: 40.0 })).expect("the sphere clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("length")), "2").expect("the depth typed");
    driver.settle().expect("settled");
    let said = refusals(&driver);
    let applied = driver.enter().and_then(|()| driver.settle());
    let grown = solid_volume(&mut driver).map(|now| now - ball);
    let top = match crate::body_measured(&mut driver).bounds {
        qymcad_math::Box3::Spanned(span) => Some(span.max.z),
        qymcad_math::Box3::Empty => None,
    };
    driver.quit();
    // the layer over the cap stands from the round of 50 to 52: the top of the body rises to 52, exact on the mesh,
    // while the volume of a remeshed sphere moves by tens of mm^3 (the kernel's own check holds the volume exact)
    assert!(
        applied.is_ok() && grown.is_some_and(|grown| grown > 0.0) && top.is_some_and(|z| (z - 52.0).abs() < 0.05),
        "applied {applied:?}, grown {grown:?} mm^3, the top at {top:?}, wanted 52; said {said:?}"
    );
}

/// AN EXTRUSION UP TO A SPHERE TAKES THE SPHERE CLICKED AS THE FACE IT REACHES: a sphere R50 about the origin, a datum
/// plane 60 above XY, a circle R10 about the axis drawn on it; the sketch selected, the extrusion taken "up to a face"
/// and the sphere clicked - the sphere is the face reached, not a profile refused as not flat, and Enter grows a boss
/// from the plane down onto the sphere: 6000 pi - (2 pi / 3)(2500^1.5 - 2400^1.5) = 3298.96 mm^3 more than the sphere,
/// both measured by their meshes. Reported behaviour: the sphere clicked was refused, "the face is not flat".
#[test]
fn an_extrusion_up_to_a_sphere_takes_the_sphere_clicked_as_the_face_it_reaches() {
    let mut driver = start("extent-up-to-sphere");
    let sphere = driver.tool("part", code!("sphere")).expect("the sphere");
    let radius = Typed::number(code!("radius"), 50.0);
    driver.use_tool(&ToolUse::of(sphere, vec![Aim::Space(Point3::ORIGIN)], vec![radius])).expect("the sphere placed");
    driver.settle().expect("settled");
    // the sphere measured by the same mesh as the body after, so the boss is what the two differ by
    let ball = solid_volume(&mut driver).expect("the sphere measured");
    let plane = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&plane).expect("the datum plane taken");
    let xy = Aim::Row(qymcad_phrase::MessageKey::Builtin(key!("plane-xy")));
    driver.click_aim(&xy).expect("the base plane XY picked by its row");
    driver.type_field(&qymcad_tool::FieldKey::new("offset").expect("a key"), "60").expect("the offset typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    // the sketch made on the datum plane from its card
    let datum = driver.last_node(Some(FeatureCode::Plane)).expect("the datum plane");
    driver.select_row(datum).expect("the datum plane's row picked");
    driver.press(key!("props-new-sketch-here")).expect("a new sketch on the datum plane");
    driver.settle().expect("settled");
    crate::circle_drawn(&mut driver, Point2 { x: 0.0, y: 0.0 }, 10.0);
    driver.finish_open().expect("the sketch finished");
    let drawn = *sketches(&driver).last().expect("the sketch on the datum plane");
    driver.select_row(drawn).expect("the sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    let to_face = qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("to-face")) };
    driver.set_mode(&to_face).expect("up to a face");
    let join = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("add")) };
    driver.set_mode(&join).expect("added");
    driver.settle().expect("settled");
    let mut faults = Vec::new();
    let refused_before = refusals(&driver).len();
    driver.click_past_box(&Aim::Face(Point3 { x: 0.0, y: -30.0, z: 40.0 })).expect("the sphere clicked");
    driver.settle().expect("settled");
    let reached =
        driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("face"))).len()).unwrap_or(0);
    if reached != 1 || refusals(&driver).len() != refused_before {
        faults.push(format!("the sphere clicked: {reached} faces reached, refusals {:?}", refusals(&driver)));
    }
    let applied = driver.enter().and_then(|()| driver.settle());
    let boss = 6000.0 * std::f64::consts::PI
        - 2.0 * std::f64::consts::PI / 3.0 * (2500.0_f64.powf(1.5) - 2400.0_f64.powf(1.5));
    let left = solid_volume(&mut driver);
    let said = refusals(&driver);
    let bodies = driver.harness().read(|read| read.derived().bodies().len()).unwrap_or_default();
    driver.quit();
    let wanted = ball + boss;
    if applied.is_err() || !left.is_some_and(|v| (v - wanted).abs() < boss * 0.02) {
        faults.push(format!(
            "applied {applied:?}, the body {left:?} mm^3, wanted {wanted}; bodies {bodies}, said {said:?}"
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// TWO CONTOURS OF TWO SKETCHES AND A FACE SELECTED BEFORE THE EXTRUSION ARE ONE PROFILE: the block 40 x 30 x 10 with a
/// circle of 5 about (20, 15) on its top and a circle of 3 about (5, 5) on its top in a second sketch; with nothing in
/// hand the first circle clicked, the second and the top of the block clicked with Shift - the extrusion taken holds
/// the three and 5 typed grows the block to 40 x 30 x 15 (18000 mm^3), the circles inside its top; reopened by its row
/// it holds the three again. Reported behaviour: two geometries of different sketches and one face selected were
/// refused.
#[test]
fn two_contours_of_two_sketches_and_a_face_selected_before_the_extrusion_are_one_profile() {
    let mut driver = block_with_circle_on_top("extrude-selected-sketches-and-face");
    sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), |driver| {
        crate::circle_drawn(driver, Point2 { x: 5.0, y: 5.0 }, 3.0);
    });
    driver.clear_selection().expect("nothing selected");
    let first = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the first circle on screen");
    driver.click(first).expect("the first circle clicked");
    driver.settle().expect("settled");
    let items = |driver: &qymcad_harness::Driver| {
        driver
            .harness()
            .read(|read| read.selection().items().iter().map(|p| format!("{:?}", p.item)).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let mut steps = vec![format!("first: {:?}", items(&driver))];
    for at in [Point3 { x: 5.0, y: 5.0, z: 10.0 }, Point3 { x: 35.0, y: 25.0, z: 10.0 }] {
        let on = driver.on_screen(at).expect("on screen");
        driver.click_holding(on, egui::Modifiers::SHIFT).expect("clicked with Shift");
        driver.settle().expect("settled");
        steps.push(format!("{at:?}: {:?}", items(&driver)));
    }
    let selected = steps.join(" | ");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    let held = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len());
    let said = refusals(&driver);
    let length = qymcad_tool::FieldKey::new("length").expect("a field key");
    driver.type_field(&length, "5").expect("5 typed");
    driver.settle().expect("settled");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let left = solid_volume(&mut driver);
    // reopened by its row, the extrusion holds the two contours and the face again
    let made = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion made");
    driver.open_row(made).expect("the extrusion reopened");
    driver.settle().expect("settled");
    let again = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len());
    driver.quit();
    assert!(
        held == Some(3) && applied && left.is_some_and(|v| (v - 18_000.0).abs() < MESH_SLACK) && again == Some(3),
        "selected {selected}, held {held:?}, said {said:?}, applied {applied}, left {left:?}, wanted 18000, reopened \
         holding {again:?}"
    );
}

/// TWO CONTOURS OF TWO SKETCHES AND A FACE SELECTED BEFORE A REVOLVE ARE ONE PROFILE, as for the extrusion: the block
/// with a circle of 5 about (20, 15) on its top and a circle of 3 about (5, 5) on its top in a second sketch; with
/// nothing in hand the two circles and the top of the block clicked, the last two with Shift - the revolve taken holds
/// the three and Enter builds it, nothing refused. Reported behaviour: the revolve took the contours of one sketch only
/// and no face.
#[test]
fn two_contours_of_two_sketches_and_a_face_selected_before_a_revolve_are_one_profile() {
    let mut driver = block_with_circle_on_top("revolve-selected-sketches-and-face");
    sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), |driver| {
        crate::circle_drawn(driver, Point2 { x: 5.0, y: 5.0 }, 3.0);
    });
    driver.clear_selection().expect("nothing selected");
    let first = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the first circle on screen");
    driver.click(first).expect("the first circle clicked");
    driver.settle().expect("settled");
    for at in [Point3 { x: 5.0, y: 5.0, z: 10.0 }, Point3 { x: 35.0, y: 25.0, z: 10.0 }] {
        let on = driver.on_screen(at).expect("on screen");
        driver.click_holding(on, egui::Modifiers::SHIFT).expect("clicked with Shift");
        driver.settle().expect("settled");
    }
    let revolve = driver.tool("part", code!("revolve")).expect("the revolve");
    driver.take(&revolve).expect("the revolve taken");
    driver.settle().expect("settled");
    let held = driver.harness().held(|tool| tool.state.values(&qymcad_tool::SlotKey::of(code!("profiles"))).len());
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let said = refusals(&driver);
    let made = driver.last_node(Some(FeatureCode::Revolve)).is_ok();
    driver.quit();
    assert!(
        held == Some(3) && applied && made && said.is_empty(),
        "held {held:?}, applied {applied}, made {made}, said {said:?}"
    );
}

/// TWO CONTOURS OF TWO SKETCHES AND A FACE SELECTED BEFORE A SWEEP ARE ONE PROFILE, as for the extrusion: the block
/// with a circle of 5 about (20, 15) on its top and a circle of 3 about (5, 5) on its top in a second sketch, and a
/// line on XZ from (0, 10) to (0, 30) - along Z from the top up 20; with nothing in hand the two circles and the top of
/// the block clicked, the last two with Shift - the sweep taken holds the three as its profile, the line's row clicked
/// as its path, and Enter builds it, nothing refused: the block grows up the line, 40 x 30 x 30. Reported behaviour:
/// the tools of a profile took the contours of one sketch only.
#[test]
fn two_contours_of_two_sketches_and_a_face_selected_before_a_sweep_are_one_profile() {
    let mut driver = block_with_circle_on_top("sweep-selected-sketches-and-face");
    sketch(&mut driver, Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 }), |driver| {
        crate::circle_drawn(driver, Point2 { x: 5.0, y: 5.0 }, 3.0);
    });
    // XZ clicked where the line of sight misses the block: a pick takes a body before a plane behind it
    sketch(&mut driver, Aim::Space(Point3 { x: 30.0, y: 0.0, z: 50.0 }), |driver| {
        let line = driver.tool("sketch", code!("line")).expect("the line");
        let ends = vec![Aim::Sheet(Point2 { x: 0.0, y: 10.0 }), Aim::Sheet(Point2 { x: 0.0, y: 30.0 })];
        driver.use_tool(&ToolUse::drawn(line, ends)).expect("the line drawn");
    });
    let path = *sketches(&driver).last().expect("the line's sketch");
    driver.clear_selection().expect("nothing selected");
    let first = driver.on_screen(Point3 { x: 20.0, y: 15.0, z: 10.0 }).expect("the first circle on screen");
    driver.click(first).expect("the first circle clicked");
    driver.settle().expect("settled");
    for at in [Point3 { x: 5.0, y: 5.0, z: 10.0 }, Point3 { x: 35.0, y: 25.0, z: 10.0 }] {
        let on = driver.on_screen(at).expect("on screen");
        driver.click_holding(on, egui::Modifiers::SHIFT).expect("clicked with Shift");
        driver.settle().expect("settled");
    }
    let sweep = driver.tool("part", code!("sweep")).expect("the sweep");
    driver.take(&sweep).expect("the sweep taken");
    driver.settle().expect("settled");
    let held = driver.held_count("profiles");
    let words = driver.row_words(path).expect("the path's row");
    driver.click_aim(&Aim::Named(words)).expect("the line's row clicked as the path");
    driver.settle().expect("settled");
    let pathed = driver.held_count("path");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let said = refusals(&driver);
    let made = driver.last_node(Some(FeatureCode::Sweep)).is_ok();
    let left = solid_volume(&mut driver);
    driver.quit();
    assert!(
        held == 3 && pathed == 1 && applied && made && said.is_empty() && left.is_some_and(|v| v > 12_001.0),
        "held {held}, path {pathed}, applied {applied}, made {made}, said {said:?}, left {left:?} mm^3"
    );
}

/// A combine of a layer along a face and where its arrow points on the screen.
struct LayerArrow {
    base: Base,
    combine: &'static str,
    /// Whether the arrow points down the screen, onto the sphere under the sketch, or up away from it.
    down: Down,
}

/// Which way an arrow points on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Down {
    Onto,
    Away,
}

/// THE ARROW OF A LAYER ALONG A FACE POINTS THE WAY THE LAYER GROWS, by the side of the face its material lies on - on
/// the sphere under the sketch and on the top of a plate over a sketch inside it, the centre of the plate's box above:
/// "Along a face", the face clicked - for a cut the arrow points down onto the face, for an addition up away from it;
/// dragged the way it points, the depth grows above zero, and Enter takes a layer out of the base for the cut and grows
/// one on it for the addition. Reported behaviour: dragged up, the arrow cut down; dragged down in an addition, the
/// layer grew up.
#[test]
fn the_arrow_of_a_layer_along_a_face_points_the_way_the_layer_grows() {
    let rows = [
        LayerArrow { base: Base::Sphere, combine: "cut", down: Down::Onto },
        LayerArrow { base: Base::Sphere, combine: "add", down: Down::Away },
        LayerArrow { base: Base::PlateWithBosses, combine: "cut", down: Down::Onto },
        LayerArrow { base: Base::PlateWithBosses, combine: "add", down: Down::Away },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let OntoABase { mut driver, base: ball } =
            onto_a_base(&format!("along-arrow-{:?}-{}", row.base, row.combine), row.base);
        let along =
            qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("along-face")) };
        driver.set_mode(&along).expect("along a face");
        let combine = qymcad_tool::ModeIs {
            group: ModeKey::of(code!("combine")),
            choice: ChoiceKey::new(row.combine).expect("a choice"),
        };
        driver.set_mode(&combine).expect("the combine");
        driver.settle().expect("settled");
        driver.click_aim(&Aim::Face(row.base.face())).expect("the face clicked");
        driver.settle().expect("settled");
        let arrow =
            crate::laid_handles(&mut driver).and_then(|handles| crate::arrow_on_screen(&handles, "length-arrow"));
        let Some(arrow) = arrow else {
            faults.push(format!("{:?} {}: no arrow of the depth", row.base, row.combine));
            driver.quit();
            continue;
        };
        let down = if arrow.to.y > arrow.from.y { Down::Onto } else { Down::Away };
        let dragged = driver.drag(&crate::along_arrow(arrow, 30.0)).and_then(|()| driver.settle());
        let depth = driver
            .harness()
            .held(|held| match held.state.input(&qymcad_tool::FieldKey::of(code!("length"))) {
                Some(qymcad_doc::ValueInput::Literal(number)) => Some(*number),
                Some(qymcad_doc::ValueInput::Formula(_)) | None => None,
            })
            .flatten();
        let applied = driver.enter().and_then(|()| driver.settle());
        let change = solid_volume(&mut driver).map(|now| now - ball);
        driver.quit();
        let grew = match row.combine {
            "add" => change.is_some_and(|c| c > 0.0),
            _ => change.is_some_and(|c| c < 0.0),
        };
        if down != row.down || dragged.is_err() || !depth.is_some_and(|d| d > 0.0) || applied.is_err() || !grew {
            faults.push(format!(
                "{:?} {}: the arrow points {down:?}, dragged {dragged:?}, the depth {depth:?}, applied {applied:?}, \
                 the base changed by {change:?} mm^3",
                row.base, row.combine
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
