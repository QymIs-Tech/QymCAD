//! The extrusion and the cut driven through the window: what they wait for, what they take at once, where their
//! arrows and boxes stand, what a click on a contour does.

use super::*;

/// THE EXTRUSION WAITS FOR A SKETCH, LETS GO ONE WITH NO CLOSED CONTOUR AND STARTS ON ONE PICKED IN THE TREE, as the
/// released command did (`start_sketch_cmd`, `take_sketch_if_waiting`): taken with nothing selected it stands in hand
/// asking for a sketch ("Pick a sketch in the tree first, then the command"); a sketch of one open line picked is let
/// go with the refusal "The sketch has no closed contour" and the tool waits on; the sketch of the plate picked opens
/// the command on the length of the setting (10), one side, along the normal, with nothing taken of its two contours
/// and its sheet shown flat for the pick of the contours.
#[test]
fn the_extrusion_waits_for_a_sketch_lets_go_one_with_no_closed_contour_and_starts_on_the_plate() {
    let mut driver = plate_and_line("extrude-waits");
    let mut faults = Vec::new();
    let [plate, line] = sketches(&driver)[..] else { panic!("two sketches") };
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken with nothing selected");
    let asks = waits_with(&driver);
    if asks.as_deref() != Some(words(&driver, key!("msg-pick-sketch-first")).as_str()) {
        faults.push(format!("5.2.1: taken with nothing selected it waits with {asks:?}"));
    }
    click_row(&mut driver, line);
    let refused = refusals(&driver);
    let no_closed = words(&driver, key!("msg-no-closed-contour"));
    if driver.tool_in_hand() != Some(extrude.clone()) || driver.held_count("sketch") != 0 {
        faults.push(format!(
            "5.2.2: the line's sketch held {} in hand {:?}",
            driver.held_count("sketch"),
            driver.tool_in_hand()
        ));
    }
    if refused.last() != Some(&no_closed) {
        faults.push(format!("5.2.2: the line's sketch refused with {refused:?}"));
    }
    click_row(&mut driver, plate);
    if driver.held_count("sketch") != 1 {
        faults.push(format!(
            "5.2.3: the plate's sketch picked in the tree, the tool holds {} sketches",
            driver.held_count("sketch")
        ));
    }
    let extent = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("extent"))).cloned()).flatten();
    if extent != Some(ChoiceKey::of(code!("length"))) {
        faults.push(format!("5.2.4: the extent opens on {extent:?}"));
    }
    // an addition on the base plane opens along the normal, at the setting's positive length: the side of a length is
    // its sign
    let length = driver.field_text("length").and_then(|text| text.parse::<f64>().ok());
    if !length.is_some_and(|value| value > 0.0) {
        faults.push(format!("5.2.4: the length opens at {length:?}"));
    }
    if driver.held_count("profiles") != 0 || !flat(&driver) {
        faults.push(format!("5.2.6: two contours: {} taken, flat {}", driver.held_count("profiles"), flat(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE EXTRUSION'S ARROWS STAND AT ITS SIZES AND A DRAG OF ONE SETS THE LENGTH, as the released command drew and
/// dragged them (`feat_cmd_arrows`, `drag_cmd_arrow`): none while the sheet is flat for the pick of contours; Enter
/// with the ring taken gives the view back saying "Drag the arrow or type a size" (`in-drag-or-type`), and the arrow of
/// the length stands over the middle of the plate at the length, pointing up; a drag of it upward through the window's
/// frames lengthens the extrusion, dragged back down past the plate it makes the length negative and stands below the
/// plate, still pointing up (the side is the sign of the length, where the released `set_flip(t < 0)` turned a flip);
/// with two sides a second arrow stands below the plate at the second side, pointing down.
#[test]
fn the_arrows_of_the_extrusion_stand_at_its_sizes_and_a_drag_sets_the_length() {
    let mut driver = plate_and_line("extrude-arrows");
    let mut faults = Vec::new();
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    if !arrows(&driver).is_empty() {
        faults.push(format!("5.2.5: arrows over the flat sheet: {:?}", arrows(&driver)));
    }
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    let drag_words = words(&driver, key!("in-drag-or-type"));
    if !tool_says(&driver).contains(&drag_words) {
        faults.push(format!("5.2.8: the view given back says {:?}", tool_says(&driver)));
    }
    let up = qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    let over = Point3 { x: PLATE.x / 2.0, y: PLATE.y / 2.0, z: 10.0 };
    let length = arrow_of(&driver, "length-arrow");
    if !arrow_stands(length.as_ref(), over, up) {
        faults.push(format!("5.2.5: the arrow of the length stands {length:?}"));
    }
    if let Some(length) = length {
        let from = driver.on_screen(length.at).expect("the arrow is seen");
        let ahead = driver.on_screen(length.at + length.dir.get()).expect("the arrow is seen");
        let way = (ahead - from).normalized();
        let path = qymcad_harness::DragPath {
            from: from + way * 30.0,
            to: from + way * 70.0,
            button: qymcad_harness::Button::Primary,
            steps: Some(8),
        };
        driver.drag(&path).expect("the arrow dragged");
        driver.settle().expect("settled");
        let dragged = driver.field_text("length").and_then(|text| text.parse::<f64>().ok());
        if !dragged.is_some_and(|value| value > 10.5) || driver.tool_in_hand() != Some(extrude.clone()) {
            faults.push(format!("5.2.5: the arrow dragged up 40 points, the length reads {dragged:?}"));
        }
        // dragged back down past the plate by 5 more than its length: the length goes negative, below the plate (less
        // than 5: the toolkit takes the first points of a press as no drag yet)
        let back = arrow_of(&driver, "length-arrow").expect("the arrow after the drag");
        let tip = driver.on_screen(back.at).expect("the arrow is seen");
        let per_mm = (driver.on_screen(back.at + back.dir.get()).expect("the arrow is seen") - tip).length();
        let length_now = driver.field_text("length").and_then(|text| text.parse::<f32>().ok()).unwrap_or(10.0);
        let past = (length_now + 5.0) * per_mm;
        let path = qymcad_harness::DragPath {
            from: tip + way * 30.0,
            to: tip + way * (30.0 - past),
            button: qymcad_harness::Button::Primary,
            steps: Some(12),
        };
        driver.drag(&path).expect("the arrow dragged back");
        driver.settle().expect("settled");
        let below = driver.field_text("length").and_then(|text| text.parse::<f64>().ok());
        let turned = arrow_of(&driver, "length-arrow");
        let under = Point3 { x: PLATE.x / 2.0, y: PLATE.y / 2.0, z: below.unwrap_or(0.0) };
        if !below.is_some_and(|value| value < -0.1 && value > -5.5) || !arrow_stands(turned.as_ref(), under, up) {
            faults.push(format!(
                "5.2.5: the arrow dragged back past the plate: the length {below:?}, the arrow {turned:?}"
            ));
        }
        let length = qymcad_tool::FieldKey::new("length").expect("a field key");
        driver.type_field(&length, "10").expect("the length typed again");
    }
    let two = qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("two-sides")) };
    driver.set_mode(&two).expect("two sides chosen");
    let second = arrow_of(&driver, "second-side-arrow");
    let below = Point3 { x: PLATE.x / 2.0, y: PLATE.y / 2.0, z: -0.1 };
    if !arrow_stands(second.as_ref(), below, -up) {
        faults.push(format!("5.2.5: two sides, the second arrow stands {second:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BOX OF THE EXTRUSION STANDS BY THE TIP OF THE ARROW OF ITS LENGTH, clear of the arrow, as the released box
/// stood (`cmd_spot`: the screen point of the arrow's tip): seen from far enough off for the plate to leave room, with
/// the ring taken, Enter and the length 60 typed the field of the length stands beside the tip high over the plate, and
/// by the tip of one of its two arrows once two sides are chosen.
#[test]
fn the_box_of_the_extrusion_stands_by_the_tip_of_its_arrow() {
    let mut driver = plate_and_line("extrude-box-by-arrow");
    let mut faults = Vec::new();
    // seen from farther off, so the plate does not fill the room beside the tip and the box stands by the tip itself;
    // the wheel turned in the middle of the part of the view no panel covers, where it zooms
    let clear = driver.view().expect("the view").clear;
    let middle = egui::pos2(
        qymcad_math::single(f64::midpoint(clear.min.x, clear.max.x)),
        qymcad_math::single(f64::midpoint(clear.min.y, clear.max.y)),
    );
    driver.wheel(middle, -30.0).expect("zoomed out");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    // long enough for the tip to stand well above the plate and the picks: a box by the picks stands off it
    let length_key = qymcad_tool::FieldKey::new("length").expect("a field key");
    driver.type_field(&length_key, "60").expect("the length typed");
    driver.settle().expect("settled");
    let length = words(&driver, key!("f-length"));
    if let Err(fault) = crate::box_by_arrow(&mut driver, &crate::ArrowBox { handle: "length-arrow", caption: &length })
    {
        faults.push(format!("2.3.1: {fault}"));
    }
    let two = qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("two-sides")) };
    driver.set_mode(&two).expect("two sides chosen");
    driver.settle().expect("settled");
    // the arrow down stands under the one up: with no room beside them the box stands past the tip of either, and
    // over neither
    let stands = ["length-arrow", "second-side-arrow"]
        .map(|handle| crate::box_stand(&mut driver, &crate::ArrowBox { handle, caption: &length }));
    match stands {
        [
            Ok(crate::BoxStand { place: crate::BoxPlace::ByTip, .. }),
            Ok(crate::BoxStand { place: crate::BoxPlace::ByTip | crate::BoxPlace::Away, .. }),
        ]
        | [
            Ok(crate::BoxStand { place: crate::BoxPlace::Away, .. }),
            Ok(crate::BoxStand { place: crate::BoxPlace::ByTip, .. }),
        ] => {}
        stands => {
            let said = stands.map(|stand| stand.map_or_else(|fault| fault, |stand| stand.words));
            faults.push(format!("2.3.1, two sides: {said:?}"));
        }
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BOX OF THE EXTRUSION STANDS BY THE CONTOURS WHILE ITS ARROW IS NOT LAID: on the flat sheet of the pick of
/// contours, the ring clicked, the field of the length stands nearer the top right of the plate than the corner of
/// the view, where a box with nothing laid to stand by would go.
#[test]
fn the_box_of_the_extrusion_stands_by_the_contours_while_its_arrow_is_not_laid() {
    let mut driver = plate_and_line("extrude-box-by-contours");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.settle().expect("settled");
    let laid = crate::laid_handles(&mut driver).and_then(|handles| crate::arrow_on_screen(&handles, "length-arrow"));
    assert!(laid.is_none(), "GUARD: the arrow is laid over the flat sheet: {laid:?}");
    let view = driver.view().expect("the view").clear;
    let corner = egui::pos2(qymcad_math::single(view.min.x) + 16.0, qymcad_math::single(view.min.y) + 48.0);
    let plate_corner = driver.on_screen(Point3 { x: PLATE.x, y: PLATE.y, z: 0.0 }).expect("the plate is seen");
    let field = driver.field_at_geometry(&words(&driver, key!("f-length"))).and_then(|node| node.bounds);
    driver.quit();
    let field = field.expect("the field of the length at the geometry");
    assert!(
        field.distance_to_pos(plate_corner) < field.distance_to_pos(corner),
        "the field {field:?} stands nearer the corner {corner:?} than the plate's {plate_corner:?}"
    );
}

/// NO BUTTON "PICK CONTOURS" STANDS ON THE BAR, AND THE CONTOURS TAKEN ARE COUNTED AS PROFILES: the contours are
/// clicked in the view, so over the plate of two contours the sheet lies flat with no button, and with the ring clicked
/// and Enter, the view given back, the bar still offers none and reads "Profiles: 1". Reported behaviour: the button
/// stood on the bar though contours were picked in the 3D view.
#[test]
fn no_button_of_the_contours_stands_on_the_bar_and_the_profiles_are_counted() {
    let mut driver = plate_and_line("extrude-contours-button");
    let mut faults = Vec::new();
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    let button = words(&driver, key!("cmd-pick-contours"));
    if !flat(&driver) {
        faults.push("the plate of two contours does not lay the sheet flat for the pick".to_owned());
    } else if driver.widget(&button).is_some() {
        faults.push(format!("the sheet laid flat for the pick and the bar offers {button:?}"));
    }
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    if driver.widget(&button).is_some() {
        faults.push(format!("the view given back and the bar offers {button:?}"));
    }
    let counted = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("cmd-profiles-n")).with("n", qymcad_phrase::Arg::count(1)));
    let seen = driver.harness().seen().nodes.clone();
    if !seen.iter().any(|node| qymcad_harness::words_of(node).is_some_and(|said| said.contains(&counted))) {
        faults.push(format!("the bar does not read {counted:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE EXTRUSION IN TWO SIDES SAYS ITS SECOND SIDE IS A FIELD AT THE GEOMETRY, as the released bar said (`cmd-second-
/// side-note`): the plate's ring taken and Enter, "two sides" chosen, the note stands on the plate; to a length, it
/// does not.
#[test]
fn the_extrusion_in_two_sides_says_its_second_side_is_a_field_at_the_geometry() {
    let mut driver = plate_and_line("extrude-second-side-note");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    let note = words(&driver, key!("cmd-second-side-note"));
    let before = driver.widget(&note).is_some();
    let two = qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("two-sides")) };
    driver.set_mode(&two).expect("two sides chosen");
    driver.settle().expect("settled");
    let after = driver.widget(&note).is_some();
    driver.quit();
    assert!(!before && after, "the note {note:?} to a length {before}, in two sides {after}");
}

/// THE ARROW OF THE EXTRUSION STANDS AT THE AVERAGE OF THE CORNERS OF ITS OUTLINE, as the released `feat_cmd_axis`
/// averaged the points of the contours taken: a triangle about (20, 15) with a corner straight above at 10 has its
/// corners at an average of (20, 15), where the middle of its box is (20, 17.5); its one contour taken at once, the
/// arrow of the length stands over (20, 15) at the length 10.
#[test]
fn the_arrow_of_the_extrusion_stands_at_the_average_of_the_points_of_its_outline() {
    let mut driver = start("extrude-arrow-average");
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XY, triangle);
    let [sketch_id] = sketches(&driver)[..] else { panic!("one sketch") };
    driver.select_row(sketch_id).expect("the triangle's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    let length = arrow_of(&driver, "length-arrow");
    driver.quit();
    let over = Point3 { x: HOLE_CENTRE.x, y: HOLE_CENTRE.y, z: 10.0 };
    let up = qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 1.0 };
    assert!(arrow_stands(length.as_ref(), over, up), "5.2.5: the arrow of the length stands {length:?}");
}

/// THE CONTOURS OF THE PLATE ARE CLICKED IN AND OUT, A MISS IS REFUSED, ENTER WITH NONE ASKS FOR ONE AND ENTER WITH
/// SOME TAKES THE COMMAND TO ITS SIZE, as released (`profile_click_3d`, `apply_sketch_cmd`, `CommandTool::apply`): over
/// the flat sheet a click in the ring takes the ring, a click again lets it go, a click past both contours is refused
/// "Missed - click a contour"; Enter with nothing taken is refused "Click inside the contours to extrude"; Enter with
/// the ring taken gives the view back and keeps the command, the next Enter makes one extrusion of the ring.
#[test]
fn the_contours_of_the_plate_are_clicked_in_and_out_and_enter_takes_the_command_to_its_size() {
    let mut driver = plate_and_line("extrude-contours");
    let mut faults = Vec::new();
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.enter().expect("Enter with nothing taken");
    driver.settle().expect("settled");
    let refused = refusals(&driver);
    if refused.last() != Some(&words(&driver, key!("msg-pick-a-contour"))) || driver.tool_in_hand().is_none() {
        faults.push(format!("5.2.12: Enter with no contour taken said {refused:?}"));
    }
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    if driver.held_count("profiles") != 1 {
        faults.push(format!("5.2.7: the ring clicked, {} taken", driver.held_count("profiles")));
    }
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked again");
    if driver.held_count("profiles") != 0 {
        faults.push(format!("5.2.7: the ring clicked again, {} taken", driver.held_count("profiles")));
    }
    let before = refusals(&driver).len();
    driver.click_aim(&Aim::Space(PAST)).expect("a click past both");
    let refused = refusals(&driver);
    if refused.len() != before + 1 || refused.last() != Some(&words(&driver, key!("msg-miss-contour"))) {
        faults.push(format!("5.2.7: a click past both contours said {:?}", &refused[before.min(refused.len())..]));
    }
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    if driver.tool_in_hand() != Some(extrude.clone()) || flat(&driver) {
        faults.push(format!("5.2.8: Enter with the ring: in hand {:?}, flat {}", driver.tool_in_hand(), flat(&driver)));
    }
    if driver.last_node(Some(FeatureCode::Prism)).is_ok() {
        faults.push("5.2.8: Enter in the pick of contours made the extrusion".to_owned());
    }
    driver.enter().expect("Enter again");
    driver.settle().expect("settled");
    let made = driver.last_node(Some(FeatureCode::Prism));
    let profiles = match made {
        Ok(AnyId::Node(node)) => driver
            .harness()
            .read(|read| match read.doc().node(node).map(|node| &node.kind) {
                Some(FeatureKind::Prism(prism)) => prism.profiles.len(),
                _ => 0,
            })
            .unwrap_or(0),
        _ => 0,
    };
    if profiles != 1 {
        faults.push(format!("5.2.14: the second Enter made {made:?} of {profiles} profiles"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CUT OF A PLATE WITH NO BODY IS REFUSED, AND ESC IN THE PICK OF CONTOURS GIVES THE VIEW BACK: the released
/// extrusion refused a cut with no body ("A cut or an intersection needs a body", `apply_sketch_cmd`). Its Esc in the
/// flat choice of contours put the command down and returned the view (`CommandTool::back` had nothing to step back
/// there); here Esc walks the one ladder of every tool - the first Esc lets every pick go and gives the view back,
/// the second puts the tool down.
#[test]
fn a_cut_with_no_body_is_refused_and_esc_in_the_pick_of_contours_puts_the_command_down() {
    let mut driver = plate_and_line("extrude-cut-no-body");
    let mut faults = Vec::new();
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(IN_HOLE)).expect("the hole clicked");
    driver.escape().expect("Esc in the pick of contours");
    driver.settle().expect("settled");
    if flat(&driver) || driver.held_count("profiles") != 0 {
        faults.push(format!(
            "5.2.15: Esc in the pick of contours: flat {}, {} taken",
            flat(&driver),
            driver.held_count("profiles")
        ));
    }
    driver.escape().expect("Esc again");
    driver.settle().expect("settled");
    if driver.tool_in_hand().is_some() {
        faults.push(format!("5.2.15: the second Esc left {:?} in hand", driver.tool_in_hand()));
    }
    driver.select_row(plate).expect("the plate's sketch selected");
    driver.take(&extrude).expect("the extrusion taken");
    let combine = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
    if let Err(error) = driver.set_mode(&combine) {
        faults.push(format!("5.2.13: the cut not chosen: {error:?}"));
    }
    driver.click_aim(&Aim::Space(IN_HOLE)).expect("the hole clicked");
    driver.enter().expect("Enter");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused = refusals(&driver);
    if !refused.contains(&words(&driver, key!("cmd-cut-needs-body"))) {
        faults.push(format!("5.2.13: a cut with no body said {refused:?}"));
    }
    if driver.last_node(Some(FeatureCode::Prism)).is_ok() {
        faults.push("5.2.13: a cut with no body was made".to_owned());
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SKETCH OF ONE CONTOUR IS TAKEN AT ONCE, A CUT ON A FACE OPENS AT A NEGATIVE LENGTH INTO THE BODY, A POSITIVE
/// LENGTH TYPED SENDS IT OUT OF THE BODY, WHERE IT REMOVES NOTHING AND IS REFUSED, AND TWO SIDES SHOW THE SECOND SIDE
/// SECOND: one closed contour taken with the preview, as
/// released (`start_sketch_cmd`); the side of a length is its sign, against the normal of the face when negative, and
/// the cut chosen on the top of the block turns the length the setting gave negative, the arrow standing in the body
/// pointing up (where the released `smart_flip` lit a flip); the flip stands on the bar only
/// through everything; "Second side" laid after the length (`sync_dir_cmd_params`).
#[test]
fn one_contour_is_taken_at_once_a_cut_on_a_face_opens_negative_into_the_body() {
    let mut faults = Vec::new();
    for typed_out in [false, true] {
        let mut driver = block_with_circle_on_top(&format!("extrude-cut-on-face-{typed_out}"));
        let circle = *sketches(&driver).last().expect("the sketch on the top");
        driver.select_row(circle).expect("the sketch on the top selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let previewed = driver.harness().held(|tool| tool.preview.is_some()).unwrap_or(false);
        if driver.held_count("profiles") != 1 || flat(&driver) || !previewed {
            faults.push(format!(
                "5.2.5: one contour: {} taken, flat {}, preview {previewed}",
                driver.held_count("profiles"),
                flat(&driver)
            ));
        }
        let two =
            qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("two-sides")) };
        driver.set_mode(&two).expect("two sides chosen");
        let fields: Vec<String> = driver
            .harness()
            .held(|tool| tool.shown_fields().iter().map(|field| field.key.as_str().to_owned()).collect())
            .unwrap_or_default();
        if fields != ["length", "second-side"] {
            faults.push(format!("5.2.11: two sides show the fields {fields:?}"));
        }
        let length =
            qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(code!("length")) };
        driver.set_mode(&length).expect("to a length chosen");
        let added = driver.field_text("length").and_then(|text| text.parse::<f64>().ok()).unwrap_or(0.0);
        let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
        driver.set_mode(&cut).expect("the cut chosen");
        let opened = driver.field_text("length").and_then(|text| text.parse::<f64>().ok()).unwrap_or(0.0);
        if added <= 0.0 || (opened + added).abs() > 1e-9 {
            faults.push(format!("5.2.9: the addition opens at {added}, the cut chosen turns it to {opened}"));
        }
        let flip = driver.say(key!("cmd-flip"));
        if driver.widget(&flip).is_some() {
            faults.push(String::from("5.2.9: the flip stands on the bar of an extrusion to a length"));
        }
        let up = qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 1.0 };
        let arrow = arrow_of(&driver, "length-arrow");
        let inside = Point3 { x: HOLE_CENTRE.x, y: HOLE_CENTRE.y, z: 10.0 + opened };
        if !arrow_stands(arrow.as_ref(), inside, up) {
            faults.push(format!("5.2.5: the arrow of a cut on the top stands {arrow:?}"));
        }
        if typed_out {
            let field = qymcad_tool::FieldKey::new("length").expect("a field key");
            driver.type_field(&field, "5").expect("a positive length typed");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        // typed positive, the cut goes out of the top and removes nothing: refused, the last length the block's 10
        let stored = last_length(&driver);
        let expected = if typed_out { 10.0 } else { opened };
        let refused = !refusals(&driver).is_empty();
        if !stored.is_some_and(|stored| (stored - expected).abs() < 1e-9) || refused != typed_out {
            let row = if typed_out { "5.2.10" } else { "5.2.9" };
            faults
                .push(format!("{row}: the last length {stored:?}, expected {expected}; told {:?}", refusals(&driver)));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A box drawn over the view: from where its drag starts to where it ends, on the plane of the sketch.
#[derive(Clone, Copy)]
struct BoxDrawn {
    from: Point3,
    to: Point3,
}

/// The box `drawn` dragged over the view between the screen places of its ends, with the first button.
fn boxed(driver: &mut Driver, drawn: BoxDrawn) {
    let start = driver.aim(&Aim::Space(drawn.from)).expect("on screen");
    let end = driver.aim(&Aim::Space(drawn.to)).expect("on screen");
    let path =
        qymcad_harness::DragPath { from: start, to: end, button: qymcad_harness::Button::Primary, steps: Some(8) };
    driver.drag(&path).expect("the box drawn");
    driver.settle().expect("settled");
}

/// THE CONTOURS OF A PROFILE ARE TAKEN BY A BOX AS BY CLICKS, for the extrusion and the revolution alike, as released
/// (`taking.rs::boxes_take`: a window round the contour takes it, the bar naming it as a click does): over the flat
/// sheet of the plate a crossing box drawn right to left over empty space takes nothing; a window drawn left to right
/// round the whole plate takes both its contours, the ring and the hole; a crossing box drawn right to left over the
/// rim of the hole alone takes the hole and nothing of the ring, whose curves it does not touch.
#[test]
fn the_contours_of_a_profile_are_taken_by_a_window_and_by_a_crossing_box() {
    let mut faults = Vec::new();
    for tool in [code!("extrude"), code!("revolve")] {
        let mut driver = plate_and_line(&format!("boxed-{}", tool.as_str()));
        let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
        driver.select_row(plate).expect("the plate's sketch selected");
        let taken = driver.tool("part", tool.clone()).expect("the tool");
        driver.take(&taken).expect("taken on the plate's sketch");
        boxed(
            &mut driver,
            BoxDrawn { from: Point3 { x: -20.0, y: -20.0, z: 0.0 }, to: Point3 { x: -40.0, y: -40.0, z: 0.0 } },
        );
        let over_nothing = driver.held_count("profiles");
        boxed(
            &mut driver,
            BoxDrawn { from: Point3 { x: -10.0, y: 40.0, z: 0.0 }, to: Point3 { x: 50.0, y: -10.0, z: 0.0 } },
        );
        let window = driver.held_count("profiles");
        driver.put_down().expect("put down");
        driver.select_row(plate).expect("the plate's sketch selected again");
        driver.take(&taken).expect("taken again");
        let rim = HOLE_CENTRE.x + HOLE_RADIUS;
        boxed(
            &mut driver,
            BoxDrawn { from: Point3 { x: rim + 2.0, y: 17.0, z: 0.0 }, to: Point3 { x: rim - 2.0, y: 13.0, z: 0.0 } },
        );
        let crossing = driver.held_count("profiles");
        driver.quit();
        if over_nothing != 0 || window != 2 || crossing != 1 {
            faults.push(format!(
                "{}: over nothing {over_nothing} taken, a window round the plate {window}, a crossing over the rim {crossing}",
                tool.as_str()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CONTOUR UNDER THE POINTER IN THE VIEW IS FILLED, not only outlined: the plate of a ring and a hole, the ring taken
/// and the view given back, the pointer resting in the hole paints the middle of the hole, 5 from its rim, otherwise
/// than with the pointer away, as the sheet fills the region a click would take. Reported behaviour: a line of the
/// contour lit, not the closed contour.
#[test]
fn a_contour_under_the_pointer_in_the_view_is_filled() {
    let mut driver = plate_and_line("extrude-contour-filled");
    let [plate, _] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(plate).expect("the plate's sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.click_aim(&Aim::Space(RING)).expect("the ring clicked");
    driver.enter().expect("Enter with the ring taken");
    driver.settle().expect("settled");
    let past = driver.on_screen(PAST).expect("a place off the plate");
    let hole = driver.on_screen(Point3 { x: IN_HOLE.x + 0.5, ..IN_HOLE }).expect("the hole");
    let inside = driver.on_screen(IN_HOLE).expect("the middle of the hole");
    let away = crate::sketch::resting_at(&mut driver, past);
    let over = crate::sketch::resting_at(&mut driver, hole);
    let changed = crate::sketch::changed_near(&crate::sketch::Shots { before: &away, after: &over }, inside, 1.0);
    driver.quit();
    assert!(changed > 0, "the hole under the pointer is not filled in its middle");
}

/// THE PLATE OF THE GRILL OPENED FROM ITS FILE IS EXTRUDED AGAIN AT ONCE, by the reporter's path: the example opened,
/// its sketch selected, the extrusion taken, the outer contour clicked, 2 typed and Enter pressed; a new extrusion is
/// made, with no refusal said on the way, at the density the file was saved at. Reported behaviour: on the grill opened
/// from its file the extrusion of the contour to 2 mm did not go, and went only after the project was opened again -
/// the body the extrusion adds to stood only in the file's cache, and the trial refused it as a body not built.
#[test]
fn the_plate_of_the_grill_opened_from_its_file_is_extruded_again_at_once() {
    let mut driver = start("extrude-grill");
    // the density the grill was saved at: the file opens whole from its cache, with no run of the rebuild
    driver.settings_page(key!("settings-sec-system")).expect("the page of the system");
    let fine = driver.say(key!("quality-fine"));
    let button = crate::settings_pages::settings_buttons(&driver, &fine).into_iter().next().expect("the fine density");
    driver.click(button.center()).expect("fine pressed");
    driver.close_settings_if_open().expect("the settings closed");
    driver.settle().expect("settled");
    let grill = crate::tree_released::example(&driver, "grill.qcad");
    driver.open(&grill).expect("the grill opened");
    driver.settle().expect("settled");
    let before = driver.last_node(Some(FeatureCode::Prism)).expect("GUARD: the grill holds its extrusion");
    let [sketch] = sketches(&driver)[..] else { panic!("GUARD: one sketch") };
    let said = troubles(&driver).len();
    driver.select_row(sketch).expect("the sketch selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    let AnyId::Sketch(sketch_id) = sketch else { panic!("GUARD: a sketch") };
    let plate = on_the_plate(&driver, sketch_id).expect("GUARD: a place on the plate, out of its holes");
    driver.click_aim(&Aim::Space(Point3 { x: plate.x, y: plate.y, z: 0.0 })).expect("the plate clicked");
    assert_eq!(
        driver.held_count("profiles"),
        1,
        "GUARD: the outer contour taken at {plate:?}; said {:?}",
        refusals(&driver)
    );
    driver.enter().expect("Enter in the pick of contours");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::new("length").expect("a field key"), "2").expect("2 typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let made = driver.last_node(Some(FeatureCode::Prism)).expect("an extrusion");
    let refused = troubles(&driver)[said..].to_vec();
    assert!(made != before && refused.is_empty(), "the extrusion made {made:?} (before {before:?}); said {refused:?}");
}

/// A place of the sheet of `sketch` inside its contour of no parent and outside every closed contour standing in it:
/// the first of a grid of 64 x 64 over the box of the outline; none where the outline is not laid.
fn on_the_plate(driver: &Driver, sketch: qymcad_doc::Id<qymcad_doc::SketchRec>) -> Option<Point2> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let record = doc.sketch(sketch)?;
            let outline = |contour| record.contour_outline(contour, qymcad_doc::LaidCurves::Nothing);
            let outer = record.contours.iter().find(|c| c.parent.is_none() && outline(c).is_some())?;
            let plate = outline(outer)?;
            let holes: Vec<_> = record
                .contours
                .iter()
                .filter(|c| c.parent == Some(outer.id))
                .filter_map(outline)
                .filter(|hole| hole.closure() == qymcad_curve2::Closure::Closed)
                .collect();
            let qymcad_math::Box2::Spanned(bounds) = plate.bounds() else { return None };
            let along = |from: f64, to: f64, k: u32| from + (to - from) * f64::from(k) / 64.0;
            (1..64)
                .flat_map(|i| {
                    (1..64).map(move |j| Point2 {
                        x: along(bounds.min.x, bounds.max.x, i),
                        y: along(bounds.min.y, bounds.max.y, j),
                    })
                })
                .find(|at| plate.contains(*at) && !holes.iter().any(|hole| hole.contains(*at)))
        })
        .flatten()
}

/// The words said in the tones of trouble - a refusal, an error, a warning: a kernel that holds no shape of a body
/// says so as an error.
fn troubles(driver: &Driver) -> Vec<String> {
    let trouble = |tone| matches!(tone, Tone::Refusal | Tone::Error | Tone::Warning);
    driver.harness().told().into_iter().filter(|told| trouble(told.tone)).map(|told| told.words).collect()
}
