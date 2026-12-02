//! The revolution, the sweep and the loft driven through the window: what they take, what they offer and what they say.

use super::*;
use qymcad_tool::Lit;

/// A LOFT THAT WORKS THE BODY SAYS SO, OR THAT THERE IS NONE, as the released bar said (`cmd-bool-with-active`,
/// `cmd-no-active-body`): in an empty part, "Cut" chosen, the plate refuses "no active body!"; in a part with a block,
/// "Cut" chosen, it says "(boolean with the active body)".
#[test]
fn a_loft_that_works_the_body_says_so_or_that_there_is_none() {
    let mut faults = Vec::new();
    let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
    let none = {
        let mut driver = start("loft-no-body");
        driver.new_document(NewDoc::Part).expect("a new part");
        let loft = driver.tool("part", code!("loft")).expect("the loft");
        driver.take(&loft).expect("the loft taken");
        driver.set_mode(&cut).expect("cut chosen");
        driver.settle().expect("settled");
        let words = words(&driver, key!("cmd-no-active-body"));
        // said as a refusal, the mark of a refusal before the words on the plate, as the released bar said it
        let said = driver
            .widget(&words)
            .and_then(|node| node.value)
            .is_some_and(|shown| shown.starts_with(egui_phosphor::regular::X));
        driver.quit();
        said
    };
    if !none {
        faults.push("in an empty part a cutting loft does not say there is no body".to_owned());
    }
    let with = {
        let mut driver = start("loft-with-body");
        qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
        let loft = driver.tool("part", code!("loft")).expect("the loft");
        driver.take(&loft).expect("the loft taken");
        driver.set_mode(&cut).expect("cut chosen");
        driver.settle().expect("settled");
        let words = words(&driver, key!("cmd-bool-with-active"));
        let said = driver.widget(&words).is_some();
        driver.quit();
        said
    };
    if !with {
        faults.push("with a block a cutting loft does not say it is a boolean with the body".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A base plane and the world axes its sketch lies along.
struct PlaneAxes {
    plane: Aim,
    along: [qymcad_doc::Axis3; 2],
    across: qymcad_doc::Axis3,
}

/// ON EVERY BASE PLANE THE REVOLUTION OFFERS THE WORLD AXES THE SKETCH LIES ALONG: a square on the top plane XY
/// offers "X" and "Y", one on the side plane YZ "Y" and "Z", and neither the axis across its plane (the front plane
/// XZ is the probe after this one).
#[test]
fn the_revolution_offers_the_world_axes_of_the_top_and_the_side_plane() {
    use qymcad_doc::Axis3;
    let planes = [
        PlaneAxes { plane: PLANE_XY, along: [Axis3::X, Axis3::Y], across: Axis3::Z },
        PlaneAxes { plane: PLANE_YZ, along: [Axis3::Y, Axis3::Z], across: Axis3::X },
    ];
    let mut faults = Vec::new();
    for PlaneAxes { plane, along, across } in planes {
        let mut driver = start("revolve-axis-names-of-planes");
        driver.new_document(NewDoc::Part).expect("a new part");
        sketch(&mut driver, plane, |driver| {
            let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
            let corners = vec![Aim::Sheet(Point2 { x: 10.0, y: 10.0 }), Aim::Sheet(Point2 { x: 20.0, y: 20.0 })];
            driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the rectangle drawn");
        });
        let square = *sketches(&driver).last().expect("the sketch");
        driver.select_row(square).expect("the sketch selected");
        let revolve = driver.tool("part", code!("revolve")).expect("the revolution");
        driver.take(&revolve).expect("the revolution taken");
        driver.settle().expect("settled");
        let listed = driver.listed_choices().expect("the lists read");
        let offered = along.map(|axis| listed.contains(&words(&driver, axis.word())));
        let off = listed.contains(&words(&driver, across.word()));
        driver.quit();
        if offered != [true, true] || off {
            faults.push(format!("{along:?}: offered {offered:?}, the axis across {across:?} offered {off}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE AXES OF THE SKETCH A REVOLUTION OFFERS ARE NAMED BY THE WORLD AXES THEY LIE ALONG, as the released bar named
/// them (`sketch_axis_name`; reported that calling the second axis of a front sketch Y hid the axis a person came
/// looking for): a square on the front plane XZ, the revolution taken, its group "Axis" offers "X" and "Z", the second
/// saying "Revolve about the Z axis" under the pointer; "Z" chosen and Enter, the turn is about the sketch's second
/// axis; reopened and its axis let go by the cross of the slot, Enter keeps the turn about it.
#[test]
fn the_axes_of_the_sketch_a_revolution_offers_are_named_by_the_world_axes() {
    let mut driver = start("revolve-axis-names");
    let mut faults = Vec::new();
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XZ, |driver| {
        let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
        let corners = vec![Aim::Sheet(Point2 { x: 10.0, y: 10.0 }), Aim::Sheet(Point2 { x: 20.0, y: 20.0 })];
        driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the rectangle drawn");
    });
    let square = *sketches(&driver).last().expect("the sketch");
    driver.select_row(square).expect("the sketch selected");
    let revolve = driver.tool("part", code!("revolve")).expect("the revolution");
    driver.take(&revolve).expect("the revolution taken");
    driver.settle().expect("settled");
    let x = words(&driver, qymcad_doc::Axis3::X.word());
    let z = words(&driver, qymcad_doc::Axis3::Z.word());
    let y = words(&driver, qymcad_doc::Axis3::Y.word());
    let listed = driver.listed_choices().expect("the lists read");
    if listed.contains(&x) && listed.contains(&z) && !listed.contains(&y) {
        // the list of the axis opened, the pointer rested over "Z" in it for its hint, then "Z" pressed
        driver.open_list(&x).expect("the list of the axis, showing X, opened");
        let item = driver.list_item(&z).expect("Z in the list");
        driver.rest_over(item.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
        let about = driver.harness().say(&qymcad_phrase::Phrase::new(key!("cmd-revolve-about-axis")).with(
            "axis",
            qymcad_phrase::Arg::Phrase(Box::new(qymcad_phrase::Phrase::new(qymcad_doc::Axis3::Z.word()))),
        ));
        if driver.widget(&about).is_none() {
            faults.push(format!("the choice {z:?} does not say {about:?} under the pointer"));
        }
        driver.click(item.center()).expect("Z chosen");
        driver.settle().expect("settled");
    } else {
        faults.push(format!("the list of the axis does not offer X and Z alone: {listed:?}"));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    match last_kind(&driver, FeatureCode::Revolve) {
        Some(FeatureKind::Revolve(revolve))
            if revolve.axis == qymcad_doc::RevolveAxis::Sketch(qymcad_doc::Axis2::Y) => {}
        other => faults.push(format!("Z chosen, the revolution made is {other:?}")),
    }
    // reopened, its axis let go by the cross of the slot, Enter: the group stood on the axis turned about, so it stays
    let node = driver.last_node(Some(FeatureCode::Revolve)).expect("the revolution");
    driver.open_row(node).expect("the revolution reopened");
    driver.settle().expect("settled");
    let held_axis = driver
        .harness()
        .say(&qymcad_phrase::Phrase::new(key!("opt-selected-n")).with("n", qymcad_phrase::Arg::count(1)));
    let cross = driver.slot_reset(&held_axis);
    match cross {
        Some(cross) => {
            driver.click(cross.center()).expect("the axis let go");
            driver.settle().expect("settled");
            driver.enter().expect("Enter");
            driver.settle().expect("settled");
            match last_kind(&driver, FeatureCode::Revolve) {
                Some(FeatureKind::Revolve(revolve))
                    if revolve.axis == qymcad_doc::RevolveAxis::Sketch(qymcad_doc::Axis2::Y) => {}
                other => faults.push(format!("reopened, its axis let go, the revolution is {other:?}")),
            }
        }
        None => faults.push(format!("reopened, the axis held {held_axis:?} has no cross on the bar")),
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE REVOLUTION OPENS ON ADDING A WHOLE TURN ABOUT THE X AXIS OF ITS SKETCH AND MAKES ONE NODE, A NEW BODY IN AN
/// EMPTY PART, as released (`start_sketch_cmd`: the op "add", the axis the sketch's X, the angle 360 of
/// `RevolveParams`, no pick of an axis running; `apply_sketch_cmd`: one node of every contour taken, `finish_base_body`
/// in an empty part).
#[test]
fn the_revolution_opens_on_a_whole_turn_about_the_x_axis_and_makes_one_new_body() {
    let mut driver = start("revolve-opens");
    let mut faults = Vec::new();
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XY, |driver| {
        let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
        let corners = vec![Aim::Sheet(Point2 { x: 10.0, y: 10.0 }), Aim::Sheet(Point2 { x: 20.0, y: 20.0 })];
        driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the rectangle drawn");
    });
    let square = *sketches(&driver).last().expect("the sketch");
    driver.select_row(square).expect("the sketch selected");
    let revolve = driver.tool("part", code!("revolve")).expect("the revolution");
    driver.take(&revolve).expect("the revolution taken");
    driver.settle().expect("settled");
    let combine = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("combine"))).cloned()).flatten();
    if combine != Some(ChoiceKey::of(code!("add")))
        || driver.held_count("axis") != 0
        || driver.held_count("profiles") != 1
    {
        faults.push(format!(
            "5.2.16: opens on {combine:?}, {} axis picks, {} profiles",
            driver.held_count("axis"),
            driver.held_count("profiles")
        ));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    match last_kind(&driver, FeatureCode::Revolve) {
        Some(FeatureKind::Revolve(revolve)) => {
            if revolve.axis != qymcad_doc::RevolveAxis::Sketch(qymcad_doc::Axis2::X) || revolve.profiles.len() != 1 {
                faults.push(format!(
                    "5.2.16/5.2.21: made about {:?} of {} profiles",
                    revolve.axis,
                    revolve.profiles.len()
                ));
            }
        }
        other => faults.push(format!("5.2.21: Enter made {other:?}")),
    }
    if bodies_of(&driver, FeatureCode::Revolve) != 1 {
        faults.push(format!("5.2.21: the revolution built {} bodies", bodies_of(&driver, FeatureCode::Revolve)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE SWEEP TAKES THE TWO SKETCHES PICKED BEFORE IT AS PROFILE AND PATH, LETS THE PATH GO BY ITS ROW CLICKED AGAIN AND
/// WAITS FOR ITS PROFILE WITH NOTHING PICKED, as released (`start_sweep_cmd`: the first sketch picked the profile, the
/// second the path; with no sketch the tool waits, "Sweep: pick the profile sketch in the tree first"; a profile of no
/// closed contour is refused "The profile sketch has no closed contour" and nothing is taken;
/// `sketch_row_again`: the path's row clicked again lets the path go and the tool asks for it again).
#[test]
fn the_sweep_takes_profile_and_path_lets_the_path_go_by_its_row_and_waits_for_a_profile() {
    let mut driver = start("sweep-picks");
    let mut faults = Vec::new();
    qymcad_harness::Fixture::SweepStraight.build(&mut driver).expect("the square and the line");
    let [square, line] = sketches(&driver)[..] else { panic!("two sketches") };
    let sweep = driver.tool("part", code!("sweep")).expect("the sweep");
    driver.take(&sweep).expect("the sweep taken");
    driver.settle().expect("settled");
    if driver.held_count("sketch") != 1 || driver.held_count("path") != 1 {
        faults.push(format!("5.2.22: profile {} path {}", driver.held_count("sketch"), driver.held_count("path")));
    }
    click_row(&mut driver, line);
    let asks = waits_with(&driver);
    if driver.held_count("path") != 0 || asks.as_deref() != Some(words(&driver, key!("msg-sweep-pick-path")).as_str()) {
        faults.push(format!("5.2.28: the path's row again: path {}, waits {asks:?}", driver.held_count("path")));
    }
    click_row(&mut driver, line);
    if driver.held_count("path") != 1 || driver.held_count("sketch") != 1 {
        faults.push(format!(
            "5.2.27: the path's row: profile {} path {}",
            driver.held_count("sketch"),
            driver.held_count("path")
        ));
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    if !matches!(last_kind(&driver, FeatureCode::Sweep), Some(FeatureKind::Sweep(_))) {
        faults.push(format!("5.2.22: Enter made no sweep; told {:?}", refusals(&driver)));
    }
    driver.clear_selection().expect("nothing selected");
    driver.take(&sweep).expect("the sweep taken with nothing selected");
    let asks = waits_with(&driver);
    if asks.as_deref() != Some(words(&driver, key!("msg-sweep-pick-profile")).as_str()) {
        faults.push(format!("5.2.24: with nothing selected the sweep waits with {asks:?}"));
    }
    driver.put_down().expect("the sweep put down");
    driver.select_row(line).expect("the line's sketch alone selected");
    let took = driver.take(&sweep);
    let refused = refusals(&driver);
    if took.is_ok() || refused.last() != Some(&words(&driver, key!("msg-profile-no-contour"))) {
        faults.push(format!("5.2.25: a profile of no closed contour: taken {took:?}, said {refused:?}"));
    }
    driver.clear_selection().expect("nothing selected");
    driver.take(&sweep).expect("the sweep taken with nothing selected");
    click_row(&mut driver, square);
    let asks = waits_with(&driver);
    if driver.held_count("sketch") != 1 || asks.as_deref() != Some(words(&driver, key!("msg-sweep-pick-path")).as_str())
    {
        faults.push(format!("5.2.26: the profile picked, the sweep waits with {asks:?}"));
    }
    // the profile's own row clicked for the path, then Enter: refused, nothing made
    let sweeps = driver.last_node(Some(FeatureCode::Sweep)).ok();
    click_row(&mut driver, square);
    let path = driver.held_count("path");
    let profile = driver.held_count("sketch");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused = refusals(&driver);
    if refused.last() != Some(&words(&driver, key!("msg-profile-path-differ")))
        || driver.last_node(Some(FeatureCode::Sweep)).ok() != sweeps
    {
        faults.push(format!(
            "5.2.30: the profile clicked as its path (profile {profile}, path {path}): said {refused:?}"
        ));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE LOFT ASKS FOR TWO SECTIONS, ADDS A SKETCH CLICKED IN THE TREE ONCE AND LETS IT GO BY A SECOND CLICK, AND WITH NO
/// BODY TO JOIN BUILDS A NEW ONE, as released (`apply_loft_cmd`: "A loft needs at least 2 sections"; `command_step`:
/// a sketch picked in the tree added, never twice; `sketch_row_again`: the section's row clicked again takes it out;
/// with no body for the boolean, a separate body is made).
#[test]
fn the_loft_asks_for_two_sections_adds_and_lets_go_a_sketch_by_its_row_and_builds_with_no_body() {
    let mut driver = start("loft-picks");
    let mut faults = Vec::new();
    qymcad_harness::Fixture::LoftSquares.build(&mut driver).expect("two squares");
    let [lower, upper] = sketches(&driver)[..] else { panic!("two sketches") };
    driver.select_row(lower).expect("the lower square alone selected");
    let loft = driver.tool("part", code!("loft")).expect("the loft");
    driver.take(&loft).expect("the loft taken");
    driver.enter().expect("Enter with one section");
    driver.settle().expect("settled");
    let refused = refusals(&driver);
    let needs_two = words(&driver, key!("msg-loft-needs-two"));
    if refused.last() != Some(&needs_two) || driver.tool_in_hand().is_none() {
        faults.push(format!("5.2.37: Enter with one section said {refused:?}"));
    }
    click_row(&mut driver, upper);
    if driver.held_count("sections") != 2 {
        faults.push(format!("5.2.33: the upper square's row: {} sections", driver.held_count("sections")));
    }
    click_row(&mut driver, upper);
    if driver.held_count("sections") != 1 {
        faults.push(format!("5.2.35: the upper square's row again: {} sections", driver.held_count("sections")));
    }
    click_row(&mut driver, upper);
    driver.enter().expect("Enter with two sections");
    driver.settle().expect("settled");
    let built = bodies_of(&driver, FeatureCode::Loft);
    if !matches!(last_kind(&driver, FeatureCode::Loft), Some(FeatureKind::Loft(_))) || built != 1 {
        faults.push(format!("5.2.36: no body to join: {built} bodies built; told {:?}", refusals(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE BAR OF A REVOLUTION NAMES THE AXIS IT TAKES, as the released bar said "Axis: sketch centreline" (`cmd-axis` with
/// the axis source): a square and a line beside it on XY, the revolution taken on the square, the axis asked for and
/// the line clicked as its axis - the bar says the axis is the sketch's centreline, and no longer counts it. Red
/// before: "selected: 1".
#[test]
fn the_bar_of_a_revolution_names_the_axis_it_takes() {
    let mut driver = start("revolve-axis-named");
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XY, |driver| {
        let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
        let corners = vec![Aim::Sheet(Point2 { x: 10.0, y: 10.0 }), Aim::Sheet(Point2 { x: 20.0, y: 20.0 })];
        driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the rectangle drawn");
        let line = driver.tool("sketch", code!("line")).expect("the line");
        let ends = vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 }), Aim::Sheet(Point2 { x: 0.0, y: 30.0 })];
        driver.use_tool(&ToolUse::drawn(line, ends)).expect("the line drawn");
    });
    let square = *sketches(&driver).last().expect("the sketch");
    driver.select_row(square).expect("the sketch selected");
    let revolve = driver.tool("part", code!("revolve")).expect("the revolution");
    driver.take(&revolve).expect("the revolution taken");
    driver.settle().expect("settled");
    driver.set_switch(&pick_axis(Lit::On)).expect("the axis asked for");
    driver.click_aim(&Aim::Space(Point3 { x: 0.0, y: 15.0, z: 0.0 })).expect("the line as the axis");
    driver.settle().expect("settled");
    let drawn = crate::sketch::words_drawn(&driver);
    let named =
        driver.harness().say(&qymcad_phrase::Phrase::new(key!("cmd-axis-is")).with(
            "what",
            qymcad_phrase::Arg::Phrase(Box::new(qymcad_phrase::Phrase::new(key!("cmd-sketch-centreline")))),
        ));
    let axis = driver.held_count("axis");
    driver.quit();
    assert_eq!(axis, 1, "the line was not taken as the axis");
    assert!(drawn.iter().any(|words| words.contains(&named)), "the bar {drawn:?}, wanted {named:?}");
}

/// The switch of a revolution the axis is asked for by, set to `is`.
fn pick_axis(is: Lit) -> qymcad_tool::SwitchIs {
    qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::new("pick-axis").expect("a key"), is }
}

/// A CLICK ON THE RIM OF A CONTOUR TAKES THE CONTOUR, AND THE AXIS ONLY WHEN ASKED FOR, as the released revolution took
/// a contour with every click and its axis only after "Pick an axis" was pressed: the plate with its hole selected, the
/// revolution taken, its bottom side clicked at (10, 0, 0) - the region of the plate taken, no axis; the axis asked for
/// and the same side clicked - it is the axis, and the switch is let go; the side clicked once more, the axis held -
/// the region is let go and the axis stays. Reported behaviour: a click on the rim of a contour took its line as the
/// axis.
#[test]
fn a_click_on_the_rim_of_a_contour_takes_the_contour_and_the_axis_only_when_asked_for() {
    let mut driver = plate_and_line("revolve-rim-is-the-contour");
    let plate = *sketches(&driver).first().expect("the plate's sketch");
    driver.select_row(plate).expect("the plate selected");
    let revolve = driver.tool("part", code!("revolve")).expect("the revolution");
    driver.take(&revolve).expect("the revolution taken");
    driver.settle().expect("settled");
    let rim = Aim::Space(Point3 { x: 10.0, y: 0.0, z: 0.0 });
    driver.click_aim(&rim).expect("the bottom side clicked");
    driver.settle().expect("settled");
    let profiles_first = driver.held_count("profiles");
    let axis_first = driver.held_count("axis");
    driver.set_switch(&pick_axis(Lit::On)).expect("the axis asked for");
    driver.click_aim(&rim).expect("the bottom side clicked as the axis");
    driver.settle().expect("settled");
    let axis = driver.held_count("axis");
    let off = driver.harness().held(|tool| tool.state.switches.get(&pick_axis(Lit::On).key).copied()).flatten();
    // the axis held and its switch let go, the rim clicked once more is the contour again: the region is let go
    driver.click_aim(&rim).expect("the bottom side clicked again");
    driver.settle().expect("settled");
    let profiles_last = driver.held_count("profiles");
    let axis_last = driver.held_count("axis");
    driver.quit();
    let mut faults = Vec::new();
    if profiles_first != 1 || axis_first != 0 {
        let held = format!("{profiles_first} profiles and {axis_first} axes");
        faults.push(format!("the rim clicked held {held}, not the region alone"));
    }
    if axis != 1 || off != Some(Lit::Off) {
        faults.push(format!("asked for, the rim gave {axis} axes and left the switch {off:?}"));
    }
    if profiles_last != 0 || axis_last != 1 {
        let held = format!("{profiles_last} profiles and {axis_last} axes");
        faults.push(format!("the rim clicked with the axis held and its switch off left {held}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A LOFT FROM A CONTOUR WITH NO HOLE TO AN OUTER CONTOUR WITH ITS HOLE BUILDS, the hole running to a point: a
/// circle R15 on XY, a datum plane 30 above XY and on it a circle R15 with a circle R5 inside; Enter
/// builds it, nothing refused, the cylinder of 21205.75
/// mm^3 less the cone the hole draws to the lower circle's middle, 785.40: 20420.35 mm^3. Clicked in this order:
/// the loft taken, the circle below, then the ring above. Reported behaviour: a
/// contour with no hole and an outer contour with its holes were refused.
#[test]
fn a_loft_from_a_contour_with_no_hole_to_one_with_its_hole_builds() {
    let mut driver = start("loft-into-a-hole");
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XY, |driver| crate::circle_drawn(driver, Point2 { x: 0.0, y: 0.0 }, 15.0));
    let datum = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&datum).expect("the datum plane taken");
    driver.click_aim(&Aim::Row(qymcad_phrase::MessageKey::Builtin(key!("plane-xy")))).expect("XY by its row");
    driver.type_field(&qymcad_tool::FieldKey::new("offset").expect("a key"), "30").expect("the offset typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let plane = driver.last_node(Some(FeatureCode::Plane)).expect("the datum plane");
    driver.select_row(plane).expect("the datum plane's row picked");
    driver.press(key!("props-new-sketch-here")).expect("a new sketch on the datum plane");
    driver.settle().expect("settled");
    crate::circle_drawn(&mut driver, Point2 { x: 0.0, y: 0.0 }, 15.0);
    crate::circle_drawn(&mut driver, Point2 { x: 0.0, y: 0.0 }, 5.0);
    driver.finish_open().expect("the sketch finished");
    driver.clear_selection().expect("nothing selected");
    let loft = driver.tool("part", code!("loft")).expect("the loft");
    driver.take(&loft).expect("the loft taken");
    driver.settle().expect("settled");
    // the circle below clicked, then the ring above - the outer contour with the hole inside it
    for at in [Point3 { x: 0.0, y: 0.0, z: 0.0 }, Point3 { x: 10.0, y: 0.0, z: 30.0 }] {
        let on = driver.on_screen(at).expect("on screen");
        driver.click(on).expect("a section clicked");
        driver.settle().expect("settled");
    }
    let sections = driver.held_count("sections");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let said = refusals(&driver);
    let made_volume = crate::part_extent::solid_volume(&mut driver);
    let node = match driver.last_node(Some(FeatureCode::Loft)) {
        Ok(AnyId::Node(node)) => driver
            .harness()
            .read(|read| {
                let derived = read.derived().node(node).map(|d| format!("{:?}", d.outcome));
                let kind = read.doc().node(node).map(|n| format!("{:?}", n.kind));
                format!("{derived:?} {kind:?}")
            })
            .unwrap_or_default(),
        other => format!("{other:?}"),
    };
    driver.quit();
    let wanted = std::f64::consts::PI * 225.0 * 30.0 - std::f64::consts::PI * 25.0 * 30.0 / 3.0;
    assert!(
        sections == 2 && applied && said.is_empty() && made_volume.is_some_and(|v| (v - wanted).abs() < wanted * 0.01),
        "sections {sections}, applied {applied}, said {said:?}, made_volume {made_volume:?}, wanted {wanted}; {node}"
    );
}

/// A SECTION GIVEN AS A SKETCH OF SEVERAL CONTOURS NAMES ITS SKETCH AT ENTER until its contour is clicked: the circle
/// R15 on XY and above it, on a datum plane 30 up, the circle R15 with the circle R5 inside; the loft taken, the
/// circle below clicked, the row of the sketch above clicked in the tree - its sheet shown flat; Enter builds nothing
/// and says the contour of that sketch is to be clicked, naming it; the ring clicked on the sheet and Enter builds the
/// loft of 20420.35 mm^3. Reported behaviour: Enter with such a section said only the ask of the sections.
#[test]
fn a_section_given_as_a_sketch_of_several_contours_names_its_sketch_at_enter_until_its_contour_is_clicked() {
    let mut driver = start("loft-section-of-a-sketch-row");
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XY, |driver| crate::circle_drawn(driver, Point2 { x: 0.0, y: 0.0 }, 15.0));
    let datum = driver.tool("part", code!("datum-plane")).expect("the datum plane");
    driver.take(&datum).expect("the datum plane taken");
    driver.click_aim(&Aim::Row(qymcad_phrase::MessageKey::Builtin(key!("plane-xy")))).expect("XY by its row");
    driver.type_field(&qymcad_tool::FieldKey::new("offset").expect("a key"), "30").expect("the offset typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let plane = driver.last_node(Some(FeatureCode::Plane)).expect("the datum plane");
    driver.select_row(plane).expect("the datum plane's row picked");
    driver.press(key!("props-new-sketch-here")).expect("a new sketch on the datum plane");
    driver.settle().expect("settled");
    crate::circle_drawn(&mut driver, Point2 { x: 0.0, y: 0.0 }, 15.0);
    crate::circle_drawn(&mut driver, Point2 { x: 0.0, y: 0.0 }, 5.0);
    driver.finish_open().expect("the sketch finished");
    driver.clear_selection().expect("nothing selected");
    let upper = driver.harness().read(|read| read.doc().sketches().ids().last()).flatten().expect("the sketch above");
    let name = driver.row_words(AnyId::Sketch(upper)).unwrap_or_default();
    let loft = driver.tool("part", code!("loft")).expect("the loft");
    driver.take(&loft).expect("the loft taken");
    driver.settle().expect("settled");
    let below = driver.on_screen(Point3 { x: 0.0, y: 0.0, z: 0.0 }).expect("on screen");
    driver.click(below).expect("the circle below clicked");
    driver.settle().expect("settled");
    driver.click(crate::row_rect(&driver, AnyId::Sketch(upper)).center()).expect("the row of the sketch above");
    driver.settle().expect("settled");
    let shown_flat = flat(&driver);
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let said = refusals(&driver);
    let named = !name.is_empty() && said.iter().any(|words| words.contains(&name));
    driver.click_aim(&Aim::Space(Point3 { x: 10.0, y: 0.0, z: 30.0 })).expect("the ring clicked on the sheet");
    driver.settle().expect("settled");
    eprintln!(
        "DIAG after ring: flat {}, held {}, in hand {:?}, said {:?}",
        flat(&driver),
        driver.held_count("sections"),
        driver.tool_in_hand(),
        driver.harness().told().iter().map(|t| t.words.clone()).collect::<Vec<_>>()
    );
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let made_volume = crate::part_extent::solid_volume(&mut driver);
    driver.quit();
    let wanted = std::f64::consts::PI * 225.0 * 30.0 - std::f64::consts::PI * 25.0 * 30.0 / 3.0;
    assert!(
        shown_flat && named && applied && made_volume.is_some_and(|v| (v - wanted).abs() < wanted * 0.01),
        "flat {shown_flat}, Enter said {said:?} naming {name:?}: {named}; applied {applied}, {made_volume:?} mm^3, \
         wanted {wanted}"
    );
}

/// A LOFT OF TWO CONTOURS ALONG A PATH RUNS ALONG IT: a circle R5 about (50, 0) on XY, a circle R5 about (0, 0, 50) on
/// YZ and a quarter arc R50 on XZ from (50, 0, 0) to (0, 0, 50) through its middle; the loft taken, the two circles
/// clicked and the arc clicked as the path - the loft tells it from the sections by itself - Enter builds the quarter
/// of a torus between them, by Pappus 25 pi x (pi / 2) 50 = 6168.50 mm^3. Reported behaviour: there was no loft along a
/// path picked with its two contours.
#[test]
fn a_loft_of_two_contours_along_a_path_runs_along_it() {
    let mut driver = start("loft-along-a-path");
    loft_along_an_arc_taken(&mut driver);
    for at in [Point3 { x: 50.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 0.0, z: 50.0 }] {
        let on = driver.on_screen(at).expect("on screen");
        driver.click(on).expect("a section clicked");
        driver.settle().expect("settled");
    }
    let sections = driver.held_count("sections");
    driver.settle().expect("settled");
    let half = 50.0 * std::f64::consts::FRAC_1_SQRT_2;
    let on = driver.on_screen(Point3 { x: half, y: 0.0, z: half }).expect("the arc on screen");
    driver.click(on).expect("the arc clicked as the path");
    driver.settle().expect("settled");
    let path = driver.held_count("path");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let said = refusals(&driver);
    let made_volume = crate::part_extent::solid_volume(&mut driver);
    driver.quit();
    let wanted = 25.0 * std::f64::consts::PI * std::f64::consts::FRAC_PI_2 * 50.0;
    assert!(
        // measured by its display mesh, whose section of the tube R5 is a polygon inside the circle: 2.25 % short
        sections == 2 && path == 1 && applied && made_volume.is_some_and(|v| (v - wanted).abs() < wanted * 0.03),
        "sections {sections}, path {path}, applied {applied}, said {said:?}, made_volume {made_volume:?}, wanted {wanted}"
    );
}

/// The scene of a loft along a path, the loft taken: a circle R5 about (50, 0) on XY, a circle R5 about (0, 0, 50) on
/// YZ and a quarter arc R50 on XZ from (50, 0, 0) to (0, 0, 50) through its middle.
fn loft_along_an_arc_taken(driver: &mut Driver) {
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(driver, PLANE_XY, |driver| crate::circle_drawn(driver, Point2 { x: 50.0, y: 0.0 }, 5.0));
    sketch(driver, PLANE_YZ, |driver| crate::circle_drawn(driver, Point2 { x: 0.0, y: 50.0 }, 5.0));
    sketch(driver, PLANE_XZ, |driver| {
        let arc = driver.tool("sketch", code!("arc")).expect("the arc");
        driver.take(&arc).expect("the arc taken");
        let three =
            qymcad_tool::ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::of(code!("three-points")) };
        driver.set_mode(&three).expect("by three points");
        let half = 50.0 * std::f64::consts::FRAC_1_SQRT_2;
        for at in [Point2 { x: 50.0, y: 0.0 }, Point2 { x: 0.0, y: 50.0 }, Point2 { x: half, y: half }] {
            driver.click_aim(&Aim::Sheet(at)).expect("a point of the arc");
        }
        driver.settle().expect("the arc laid");
        driver.put_down().expect("the arc put down");
    });
    driver.clear_selection().expect("nothing selected");
    let loft = driver.tool("part", code!("loft")).expect("the loft");
    driver.take(&loft).expect("the loft taken");
    driver.settle().expect("settled");
}

/// A case of the clicks of a loft: its words, the points clicked in order, and the sections and the path held after.
struct LoftClicks {
    what: &'static str,
    clicks: Vec<Point3>,
    sections: usize,
    path: usize,
}

/// A LOFT TELLS ITS PATH FROM ITS SECTIONS BY WHAT IS CLICKED, over every kind of click in the scene of a loft along
/// an arc: the arc clicked first is the path; the rim of a circle clicked with no section held is a section; the
/// centre of a circle, where the arc ends and is hit before the disc, is a section; the rim of a circle clicked with
/// two sections held is the path, a loft along a ring. Each case in a window of its own.
#[test]
fn a_loft_tells_its_path_from_its_sections_by_what_is_clicked() {
    let half = 50.0 * std::f64::consts::FRAC_1_SQRT_2;
    let arc = Point3 { x: half, y: 0.0, z: half };
    let first = Point3 { x: 50.0, y: 0.0, z: 0.0 };
    let second = Point3 { x: 0.0, y: 0.0, z: 50.0 };
    let rim = Point3 { x: 50.0, y: 5.0, z: 0.0 };
    let cases = [
        LoftClicks { what: "the arc first", clicks: vec![arc], sections: 0, path: 1 },
        LoftClicks { what: "a rim, no section held", clicks: vec![rim], sections: 1, path: 0 },
        LoftClicks { what: "a centre at the arc's end", clicks: vec![first], sections: 1, path: 0 },
        LoftClicks { what: "a rim, two sections held", clicks: vec![first, second, rim], sections: 2, path: 1 },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut driver = start("loft-tells-its-path");
        loft_along_an_arc_taken(&mut driver);
        for at in &case.clicks {
            let on = driver.on_screen(*at).expect("on screen");
            driver.click(on).expect("clicked");
            driver.settle().expect("settled");
        }
        let sections = driver.held_count("sections");
        let path = driver.held_count("path");
        driver.quit();
        if sections != case.sections || path != case.path {
            faults.push(format!(
                "{}: sections {sections}, path {path}; wanted {}, {}",
                case.what, case.sections, case.path
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A SWEEP TAKES ITS PATH CLICKED IN THE VIEW, as a loft does: a circle R5 about the origin on XY and a line on XZ from
/// the origin 30 up along Z; the sweep taken, the circle clicked as the profile and the line clicked in the 3D view as
/// the path, not its sketch's row; Enter sweeps the circle up the line, a cylinder of 25 pi x 30 = 2356.19 mm^3.
/// Reported behaviour: the path of a sweep was taken only by its sketch's row, not by a click on the curve in 3D.
#[test]
fn a_sweep_takes_its_path_clicked_in_the_view() {
    let mut driver = start("sweep-path-in-the-view");
    driver.new_document(NewDoc::Part).expect("a new part");
    sketch(&mut driver, PLANE_XY, |driver| crate::circle_drawn(driver, Point2 { x: 0.0, y: 0.0 }, 5.0));
    sketch(&mut driver, PLANE_XZ, |driver| {
        let line = driver.tool("sketch", code!("line")).expect("the line");
        let ends = vec![Aim::Sheet(Point2 { x: 0.0, y: 0.0 }), Aim::Sheet(Point2 { x: 0.0, y: 30.0 })];
        driver.use_tool(&ToolUse::drawn(line, ends)).expect("the line drawn");
    });
    driver.clear_selection().expect("nothing selected");
    let sweep = driver.tool("part", code!("sweep")).expect("the sweep");
    driver.take(&sweep).expect("the sweep taken");
    driver.settle().expect("settled");
    // inside the circle off the line, which runs up the screen over the middle of the circle
    let inside = driver.on_screen(Point3 { x: 2.5, y: -2.5, z: 0.0 }).expect("the circle on screen");
    driver.click(inside).expect("the circle clicked as the profile");
    driver.settle().expect("settled");
    let profiles = driver.held_count("profiles");
    let on = driver.on_screen(Point3 { x: 0.0, y: 0.0, z: 20.0 }).expect("the line on screen");
    driver.click(on).expect("the line clicked as the path");
    driver.settle().expect("settled");
    let path = driver.held_count("path");
    let applied = driver.enter().and_then(|()| driver.settle()).is_ok();
    let said = refusals(&driver);
    let made_volume = crate::part_extent::solid_volume(&mut driver);
    driver.quit();
    let wanted = std::f64::consts::PI * 25.0 * 30.0;
    assert!(
        profiles == 1
            && path == 1
            && applied
            && said.is_empty()
            && made_volume.is_some_and(|v| (v - wanted).abs() < wanted * 0.01),
        "profiles {profiles}, path {path}, applied {applied}, said {said:?}, {made_volume:?} mm^3, wanted {wanted}"
    );
}
