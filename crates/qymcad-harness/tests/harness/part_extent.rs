//! The operation and the extent of the extrusion and the revolution as a person sets them: an operation switched in a
//! reopen reaches the node, an extent with no length greys the length and previews by itself.

use qymcad_doc::FeatureCode;
use qymcad_doc::FeatureKind;
use qymcad_doc::ValueKey;
use qymcad_harness::{Driver, End, PARAMETER, Parameter, Place, Setup, ToolUse, Typed};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_tool::{Aim, ChoiceKey, ModeKey, SlotKey, code};
use qymcad_value::Ident;

use crate::part_profile::{HOLE_RADIUS, block_with_circle_on_top, last_kind, refusals, sketch, sketches};
use crate::{start, value_names};

mod faces;
mod layer_walls;
mod letter_rewritten;
mod letters_on_a_tube;
mod lost;
mod ring_in_space;
mod to_face;
mod tray_bosses;

/// The block with a square 5 x 5 drawn on its top from (5, 5) of the sheet.
fn block_with_square_on_top(name: &str) -> Driver {
    let mut driver = start(name);
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let top = Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 });
    sketch(&mut driver, top, |driver| {
        let rect = driver.tool("sketch", code!("rect")).expect("the rectangle");
        let corners = vec![Aim::Sheet(Point2 { x: 5.0, y: 5.0 }), Aim::Sheet(Point2 { x: 10.0, y: 10.0 })];
        driver.use_tool(&ToolUse::drawn(rect, corners)).expect("the square");
    });
    driver
}

/// How many contours the last extrusion of the part holds as its profile.
fn profiles(driver: &Driver) -> Option<usize> {
    let Some(FeatureKind::Prism(prism)) = last_kind(driver, FeatureCode::Prism) else { return None };
    Some(prism.profiles.len())
}

/// The volume of the largest solid shown, mm^3, from its display mesh.
pub(crate) fn solid_volume(driver: &mut Driver) -> Option<f64> {
    let like = qymcad_tool::Outcome::Body(qymcad_tool::BodyOutcome {
        volume: 0.0,
        faces: None,
        edges: None,
        bounds: qymcad_math::Box3::of_points([Point3::ORIGIN]),
    });
    match qymcad_harness::measure_like(driver, &like) {
        Some(qymcad_tool::Outcome::Body(body)) => Some(body.volume),
        _ => None,
    }
}

/// THE OPERATION CHOSEN IN A REOPEN REACHES THE NODE AND THE BODY, for every tool of a sketch with a choice of
/// operation that a block can show both ways: a cut into the top of the block (an extrusion 5 deep of a circle; a whole
/// turn of a square 5..10 off the X axis of the sketch on the top, a quarter of its ring inside the block), reopened by
/// a double click on its row, switched to an addition and applied, is an addition - the node says so and the body
/// changes. Reported behaviour: a reopened cut switched to "Add" and applied changed nothing.
#[test]
fn the_operation_chosen_in_a_reopen_reaches_the_node_and_the_body() {
    let mut faults = Vec::new();
    for (tool, code) in [(code!("extrude"), FeatureCode::Prism), (code!("revolve"), FeatureCode::Revolve)] {
        let mut driver = if code == FeatureCode::Prism {
            block_with_circle_on_top(&format!("reopen-combine-{tool}"))
        } else {
            block_with_square_on_top(&format!("reopen-combine-{tool}"))
        };
        let drawn = *sketches(&driver).last().expect("the sketch on the top");
        driver.select_row(drawn).expect("the sketch on the top selected");
        let taken = driver.tool("part", tool.clone()).expect("the tool");
        driver.take(&taken).expect("the tool taken");
        driver.settle().expect("settled");
        let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
        driver.set_mode(&cut).expect("the cut chosen");
        if code == FeatureCode::Prism {
            let length = qymcad_tool::FieldKey::new("length").expect("a field key");
            // a cut into the body is a negative length: the side of a length is its sign
            driver.type_field(&length, "-5").expect("the length typed");
        }
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let cut_volume = solid_volume(&mut driver).unwrap_or_default();
        let Ok(node) = driver.last_node(Some(code)) else {
            faults.push(format!("{tool}: no cut made; told {:?}", refusals(&driver)));
            driver.quit();
            continue;
        };
        driver.open_row(node).expect("the cut reopened");
        driver.settle().expect("settled");
        if code == FeatureCode::Prism && driver.field_text("length").as_deref() != Some("-5") {
            faults.push(format!("{tool}: the cut reopened shows the length {:?}", driver.field_text("length")));
        }
        let add = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("add")) };
        driver.set_mode(&add).expect("the addition chosen");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let combine = match last_kind(&driver, code) {
            Some(FeatureKind::Prism(prism)) => Some(prism.combine),
            Some(FeatureKind::Revolve(revolve)) => Some(revolve.combine),
            _ => None,
        };
        let add_volume = solid_volume(&mut driver).unwrap_or_default();
        let added = matches!(combine, Some(qymcad_doc::Combine::Add(_)));
        if !added || (add_volume - cut_volume).abs() < 100.0 {
            faults.push(format!(
                "{tool}: the cut reopened as an addition: {combine:?}, volume {cut_volume:.1} -> {add_volume:.1}; told {:?}",
                refusals(&driver)
            ));
        }
        driver.quit();
    }
    faults.extend(sweep_switched_in_a_reopen());
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The sweep's row: the square of 10 swept 40 up along a line of a sketch, added to a box of 20 about the origin (8
/// 000, sharing 10 x 10 x 20 with the bar: 10 000), reopened and given Cut, is a cut (6 000): an operation switched in
/// a reopen reaches the node, where the released program refused a sweep laid with Add along a sketch line given Cut
/// ("This sweep was made with Add along a sketch ...", `msg-sweep-laid-as-addition`).
fn sweep_switched_in_a_reopen() -> Vec<String> {
    let mut faults = Vec::new();
    let mut driver = start("reopen-combine-sweep");
    qymcad_harness::Fixture::SweepStraight.build(&mut driver).expect("the square and the line");
    let drawn = sketches(&driver);
    let boxed = driver.tool("part", code!("box")).expect("the box");
    driver.use_tool(&ToolUse::of(boxed, vec![Aim::Space(Point3::ORIGIN)], Vec::new())).expect("the box placed");
    driver.settle().expect("settled");
    for (place, sketch) in drawn.iter().enumerate() {
        let at = driver.place_of(&driver.row_words(*sketch).expect("the row's words")).expect("the row");
        let keys = if place == 0 { egui::Modifiers::NONE } else { egui::Modifiers::SHIFT };
        driver.click_holding(at, keys).expect("the row selected");
    }
    let sweep = driver.tool("part", code!("sweep")).expect("the sweep");
    driver.take(&sweep).expect("the sweep taken");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let added = solid_volume(&mut driver).unwrap_or_default();
    let Ok(node) = driver.last_node(Some(FeatureCode::Sweep)) else {
        driver.quit();
        return vec!["sweep: none laid".to_owned()];
    };
    driver.open_row(node).expect("the sweep reopened");
    driver.settle().expect("settled");
    let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
    driver.set_mode(&cut).expect("the cut chosen");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let combine = match last_kind(&driver, FeatureCode::Sweep) {
        Some(FeatureKind::Sweep(sweep)) => Some(sweep.combine),
        _ => None,
    };
    let cut_volume = solid_volume(&mut driver).unwrap_or_default();
    if (added - 10_000.0).abs() > 150.0 {
        faults.push(format!("sweep: added to the box {added:.1}, not 10 000; told {:?}", refusals(&driver)));
    }
    if !matches!(combine, Some(qymcad_doc::Combine::Cut(_))) || (cut_volume - 6_000.0).abs() > 100.0 {
        faults.push(format!(
            "sweep: reopened as a cut: {combine:?}, volume {added:.1} -> {cut_volume:.1}; told {:?}",
            refusals(&driver)
        ));
    }
    driver.quit();
    faults
}

/// The volume of the body the preview of the tool in hand shows, mm^3; `None` while it shows no body.
fn preview_volume(driver: &Driver) -> Option<f64> {
    driver
        .harness()
        .held(|tool| match tool.preview {
            Some(qymcad_ops::Preview::Body(body)) => Some(body.trial.built.mesh().volume()),
            _ => None,
        })
        .flatten()
}

/// THE PREVIEW STANDS WHILE A NEW ONE IS WORKED OUT: a circle 10 across on the top of the block pushed up 3, previewed;
/// a digit typed on into the length, the body of the last preview is still shown in the frame right after, before the
/// check of the new length answers, and the new one replaces it once it does. Reported behaviour: the preview blinked
/// out at every key typed.
#[test]
fn the_preview_stands_while_a_new_one_is_worked_out() {
    let mut driver = block_with_circle_on_top("preview-stands");
    let circle = *sketches(&driver).last().expect("the sketch on the top");
    driver.select_row(circle).expect("the sketch on the top selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    let length = qymcad_tool::FieldKey::new("length").expect("a field key");
    driver.type_field(&length, "3").expect("the length typed");
    driver.settle().expect("settled");
    let three = preview_volume(&driver);
    assert!(three.is_some(), "GUARD: the boss of 3 is previewed");
    driver.type_now("5");
    let while_worked = preview_volume(&driver);
    driver.settle().expect("settled");
    let after = preview_volume(&driver);
    driver.quit();
    assert!(while_worked.is_some(), "the preview went blank while the length of 35 was checked");
    assert!(after.is_some() && after != three, "the preview of 35 did not replace that of 3: {three:?} -> {after:?}");
}

/// AN EXTENT WITH NO LENGTH GREYS THE LENGTH AND PREVIEWS BY THE EXTENT: through everything, one way or both, and up
/// to a face, the cut of a circle 10 across in the top of the block shows the length greyed with its number (not typed
/// into: a number typed changes nothing), and its preview is the cut the extent makes (right through the block:
/// 12000 - 785.4 mm^3; up to a face with no face picked yet: nothing), not the cut of the length; back to a length, the
/// field takes a number again. Reported behaviour: in "Through all" or "Up to a face" the field of the length stood
/// active with its number and the preview was drawn as for "to a length".
#[test]
fn an_extent_with_no_length_greys_the_length_and_previews_by_the_extent() {
    let mut faults = Vec::new();
    let mut driver = block_with_circle_on_top("extent-no-length");
    let circle = *sketches(&driver).last().expect("the sketch on the top");
    driver.select_row(circle).expect("the sketch on the top selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
    driver.set_mode(&cut).expect("the cut chosen");
    let length = qymcad_tool::FieldKey::new("length").expect("a field key");
    driver.type_field(&length, "3").expect("the length typed");
    driver.settle().expect("settled");
    let through_hole = 12000.0 - std::f64::consts::PI * HOLE_RADIUS * HOLE_RADIUS * 10.0;
    let extents = [("through-all", Some(through_hole)), ("through-both", Some(through_hole)), ("to-face", None)];
    for (extent, volume) in extents {
        let choice = ChoiceKey::of(qymcad_tool::Code::new(extent).expect("a code"));
        driver.set_mode(&qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice }).expect("the extent");
        driver.settle().expect("settled");
        let shown = driver
            .harness()
            .held(|tool| {
                tool.shown_fields().iter().any(|field| field.key == length) && tool.derived.inactive.contains(&length)
            })
            .unwrap_or(false);
        let _typed = driver.type_field(&length, "7");
        driver.settle().expect("settled");
        let text = driver.field_text("length");
        let previewed = preview_volume(&driver);
        let agrees = match (previewed, volume) {
            (Some(previewed), Some(volume)) => (previewed - volume).abs() < volume * 0.01,
            (None, None) => true,
            _ => false,
        };
        if !shown || text.as_deref() != Some("3") || !agrees {
            faults.push(format!(
                "{extent}: the length shown greyed {shown}, reads {text:?} after 7 typed, preview {previewed:?} against {volume:?}"
            ));
        }
    }
    let back = ChoiceKey::of(code!("length"));
    driver.set_mode(&qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: back }).expect("to a length");
    driver.type_field(&length, "4").expect("the length typed");
    driver.settle().expect("settled");
    if driver.field_text("length").as_deref() != Some("4") {
        faults.push(format!("to a length: the length reads {:?} after 4 typed", driver.field_text("length")));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The extrusion of the block reopened by its row, its length named `name` in the name row (empty: the row emptied),
/// and applied.
fn rename_length(driver: &mut Driver, name: &str) {
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    driver.open_row(node).expect("the extrusion reopened");
    let length = qymcad_tool::FieldKey::new("length").expect("a field key");
    driver.name_field(&length, name).expect("the name row");
    if name.is_empty() {
        driver.key_with(egui::Key::Backspace, egui::Modifiers::NONE).expect("the name row emptied");
    }
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
}

/// THE NAME ROW OF A REOPENED FIELD EMPTIED TAKES THE NAME AWAY, in the same step, as the released name row did: the
/// block's extrusion reopened, its length named "depth", then reopened again with the name row emptied - the document
/// holds no "depth" any more. Red before: the name stayed, the emptied row going nowhere.
#[test]
fn the_name_row_of_a_reopened_field_emptied_takes_the_name_away() {
    let mut driver = start("name-row-emptied");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    rename_length(&mut driver, "depth");
    let named = value_names(&driver);
    rename_length(&mut driver, "");
    let after = value_names(&driver);
    driver.quit();
    assert!(named.iter().any(|name| name == "depth"), "the length was not named: {named:?}");
    assert!(!after.iter().any(|name| name == "depth"), "the name stayed after the row was emptied: {after:?}");
}

/// The refusal of `name` taken by the value under `holder`, as the person reads it at Enter: "Driver: The name "x" is
/// already taken by:" and the rows of the tree down to the holder's record, joined as the window joins a path.
fn taken_words(driver: &Driver, name: &str, holder: &ValueKey) -> String {
    // said at Enter with the caption of the name row, as the released name row said it
    let said = Phrase::new(key!("frame-field-refused"))
        .with("field", Arg::Phrase(Box::new(Phrase::new(key!("sk-driver-label")))))
        .with("why", Arg::Phrase(Box::new(taken_phrase(driver, name, holder))));
    driver.harness().say(&said)
}

/// The refusal of `name` taken by the value under `holder`, as the line under the row of the value says it: "The name
/// "x" is already taken by:" and the rows of the tree down to the holder's record.
fn taken_phrase(driver: &Driver, name: &str, holder: &ValueKey) -> Phrase {
    let path = driver
        .harness()
        .read(|read| qymcad_doc::record_place(read.doc(), qymcad_doc::value_record(holder)?))
        .flatten()
        .expect("where the holder lives")
        .path;
    let rows: Vec<String> = path.steps.iter().map(|step| driver.row_words(step.item).expect("a row")).collect();
    let joined = rows.into_iter().reduce(|outer, inner| {
        let join = Phrase::new(key!("field-path-join")).with("outer", Arg::Text(outer)).with("inner", Arg::Text(inner));
        driver.harness().say(&join)
    });
    Phrase::new(key!("par-name-taken"))
        .with("name", Arg::Text(name.to_owned()))
        .with("where", Arg::Text(joined.expect("a path")))
}

/// The value holding [`PARAMETER`] after a fixture placed after the named value.
fn parameter_holder(driver: &Driver) -> ValueKey {
    let name = Ident::new(PARAMETER).expect("a name");
    driver.harness().read(|read| read.doc().names().key_of(&name).cloned()).flatten().expect("its holder")
}

/// A NAME TAKEN BY A VALUE OF ANOTHER RECORD IS REFUSED NAMING WHERE IT IS TAKEN, as the released name row said ("The
/// name "x" is already taken by:" and the path of its owner, `par-name-taken`): the block built after a dimension named
/// [`PARAMETER`] in a sketch of its own, the extrusion reopened and its length given that name - the refusal names the
/// part and the sketch holding it, as their rows in the tree read, and the name stays there. Red before: the words said
/// only that another value held the name.
#[test]
fn a_name_taken_by_another_record_is_refused_naming_where_it_is_taken() {
    let mut driver = start("name-taken-where");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    qymcad_harness::Fixture::Block.build_in(&mut driver, setup).expect("the block after a named dimension");
    let holder = parameter_holder(&driver);
    let wanted = taken_words(&driver, PARAMETER, &holder);
    rename_length(&mut driver, PARAMETER);
    let said = refusals(&driver);
    let kept = parameter_holder(&driver);
    driver.quit();
    assert!(said.contains(&wanted), "{wanted:?} not said: {said:#?}");
    assert_eq!(kept, holder, "the name left its holder");
}

/// A NAME TAKEN, TYPED IN THE NAME ROW OF A NEW DIMENSION OF A SKETCH, IS REFUSED NAMING WHERE IT IS TAKEN, as the
/// released name row of the dimension said: a line in a sketch on XY after a dimension named [`PARAMETER`] in a sketch
/// on XZ, the line given a dimension named so - the refusal names the part and the other sketch. Red before: the words
/// said only that another value held the name.
#[test]
fn a_name_taken_typed_for_a_new_dimension_is_refused_naming_where_it_is_taken() {
    let mut driver = start("name-taken-dimension");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    qymcad_harness::Fixture::LineInSketch.build_in(&mut driver, setup).expect("a line after a named dimension");
    let holder = parameter_holder(&driver);
    let wanted = taken_words(&driver, PARAMETER, &holder);
    let tool = driver.tool("sketch", code!("dim")).expect("the dimension");
    let clicks = vec![Aim::Sheet(Point2 { x: 10.0, y: 0.0 }), Aim::Sheet(Point2 { x: 10.0, y: -10.0 })];
    let using = ToolUse { end: End::InHand, ..ToolUse::of(tool, clicks, vec![Typed::number(code!("value"), 30.0)]) };
    driver.use_tool(&using).expect("the dimension in hand");
    driver.name_field(&qymcad_tool::FieldKey::of(code!("value")), PARAMETER).expect("the name row");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let said = refusals(&driver);
    driver.quit();
    assert!(said.contains(&wanted), "{wanted:?} not said: {said:#?}");
}

/// AN ENTER REFUSED AT A FIELD SAYS THE CAPTION OF THE FIELD, as the released Enter said "Caption: why": the extrusion
/// of the block reopened, its length typed 0, or an expression left unfinished (`10 /`), and Enter - the refusal said
/// begins with the caption of the length. Red before (0): it said the reason alone.
#[test]
fn an_enter_refused_at_a_field_says_its_caption() {
    let mut faults = Vec::new();
    for text in ["0", "10 /"] {
        let mut driver = start("enter-refused-caption");
        qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
        let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
        driver.open_row(node).expect("the extrusion reopened");
        let length = qymcad_tool::FieldKey::new("length").expect("a field key");
        let caption = driver
            .harness()
            .held(|tool| tool.spec.field(&length).map(|spec| tool.derived.field_words(spec)))
            .flatten()
            .expect("the length has a caption");
        let caption = driver.harness().say(&caption);
        driver.type_field(&length, text).expect("the length typed");
        driver.settle().expect("settled");
        let said = driver.harness().told_count();
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let told: Vec<String> = driver.harness().words_since(said);
        driver.quit();
        if !told.iter().any(|words| words.starts_with(&format!("{caption}: "))) {
            faults.push(format!("{text:?} typed: {caption:?} not said first: {told:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE FLIP OF A CUT THROUGH EVERYTHING SAYS WHAT IT DOES UNDER THE POINTER, as the released switch said "Reverse the
/// direction (along -normal). Or drag the gizmo the other way." (`cmd-reverse-hint`): the cut of the circle in the top
/// of the block through everything, the pointer rested on "Flip". Reported behaviour: the switch said nothing.
#[test]
fn the_flip_of_a_cut_through_everything_says_what_it_does_under_the_pointer() {
    let mut driver = block_with_circle_on_top("extent-flip-hint");
    let circle = *sketches(&driver).last().expect("the sketch on the top");
    driver.select_row(circle).expect("the sketch on the top selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    let cut = qymcad_tool::ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("cut")) };
    driver.set_mode(&cut).expect("the cut chosen");
    let through = ChoiceKey::of(code!("through-all"));
    driver.set_mode(&qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: through }).expect("through");
    driver.settle().expect("settled");
    let flip = driver.say(key!("cmd-flip"));
    let at = driver.widget(&flip).and_then(|node| node.bounds).expect("the switch Flip on the bar");
    driver.rest_over(at.center());
    driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
    let hint = driver.say(key!("cmd-reverse-hint"));
    let said = driver.widget(&hint).is_some();
    driver.quit();
    assert!(said, "Flip does not say {hint:?} under the pointer");
}

/// A NAME TAKEN STANDS REFUSED ON ITS NAME ROW, as the released name row was framed in the colour of a refusal and the
/// words stood on a line of their own under the row, from the value's column (`tool_frame/layout.rs`): the extrusion
/// of the block reopened after a dimension named [`PARAMETER`], its length given that name, Enter refused - the name
/// row is framed, the value is not, and the words stand under the row. Reported behaviour: the value was framed and
/// the name row stood plain.
#[test]
fn a_name_taken_stands_refused_on_its_name_row() {
    let mut driver = start("name-taken-row");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    qymcad_harness::Fixture::Block.build_in(&mut driver, setup).expect("the block after a named dimension");
    rename_length(&mut driver, PARAMETER);
    driver.calm_frames();
    let lacks = crate::name_row_lacks(&mut driver, PARAMETER);
    driver.quit();
    assert_eq!(lacks, None, "the name taken does not stand refused on its row");
}

/// A TAKEN NAME SAYS UNDER THE POINTER WHY TWO VALUES CANNOT SHARE IT, as the released name row did
/// (`sk-driver-name-taken-hint` over the words of `par-name-taken`): the block built after a dimension named
/// [`PARAMETER`], the extrusion reopened and its length given that name - the pointer resting on the words of the
/// refusal under the row shows the hint.
#[test]
fn a_taken_name_says_under_the_pointer_why_two_values_cannot_share_it() {
    let mut driver = start("name-taken-hint");
    let setup = Setup { place: Place::Root, parameter: Parameter::Named };
    qymcad_harness::Fixture::Block.build_in(&mut driver, setup).expect("the block after a named dimension");
    let holder = parameter_holder(&driver);
    let wanted = driver.harness().say(&taken_phrase(&driver, PARAMETER, &holder));
    rename_length(&mut driver, PARAMETER);
    driver.settle().expect("settled");
    // the words stand twice: under the row of the length in the box (y 554 measured) and on the plate at the foot of
    // the view (y 681); the hint is the row's
    let words =
        driver.widgets(&wanted).into_iter().filter_map(|node| node.bounds).min_by(|a, b| a.top().total_cmp(&b.top()));
    if let Some(at) = words {
        driver.rest_over(at.center());
        driver.frames_seen(crate::window_released::TOOLTIP_FRAMES, |_| {});
    }
    let hint = driver.say(qymcad_phrase::key!("sk-driver-name-taken-hint"));
    let shown = driver.widget(&hint).is_some();
    driver.quit();
    assert!(words.is_some(), "the refusal {wanted:?} is not under the row");
    assert!(shown, "the pointer on {wanted:?} does not show {hint:?}");
}

/// THROUGH EVERYTHING GOES WITH THE CUT: the extrusion of the circle on the block switched to a cut, through everything
/// chosen, then back to an addition - the extent is a length again and the length takes a number. The released bar set
/// the extent back to a length each frame an addition stood. Reported behaviour: the addition was
/// built through the body's box, through everything left in force though dimmed.
#[test]
fn through_everything_goes_with_the_cut() {
    let mut driver = block_with_circle_on_top("through-goes-with-cut");
    let circle = *sketches(&driver).last().expect("the sketch on the top");
    driver.select_row(circle).expect("the sketch on the top selected");
    let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&extrude).expect("the extrusion taken");
    driver.settle().expect("settled");
    let combine = |choice: &str| qymcad_tool::ModeIs {
        group: ModeKey::of(code!("combine")),
        choice: ChoiceKey::of(qymcad_tool::Code::new(choice).expect("a code")),
    };
    driver.set_mode(&combine("cut")).expect("the cut chosen");
    let through = ChoiceKey::of(code!("through-all"));
    driver
        .set_mode(&qymcad_tool::ModeIs { group: ModeKey::of(code!("extent")), choice: through.clone() })
        .expect("through");
    driver.set_mode(&combine("add")).expect("back to an addition");
    driver.settle().expect("settled");
    let extent = driver.harness().held(|tool| tool.state.choice(&ModeKey::of(code!("extent"))).cloned()).flatten();
    driver.quit();
    assert_ne!(extent, Some(through), "an addition is not extruded through everything");
}

/// A SKETCH WITH NO CLOSED CONTOUR SELECTED BEFORE A LOFT IS ITS PATH: the sketch of one line selected in the tree,
/// the loft taken - it lands in hand with the sketch in its path and no section, as the row of such a sketch clicked
/// with the loft in hand is the path: the loft tells its path from its sections by what it is given. Reported by the
/// review of the tools: the loft took such a sketch as a section and waited for a contour that could not be clicked.
#[test]
fn a_sketch_with_no_closed_contour_selected_before_a_loft_is_its_path() {
    let mut driver = start("loft-no-contour");
    qymcad_harness::Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let sketch = driver.last_node(Some(FeatureCode::Sketch)).expect("the sketch");
    driver.finish_open().expect("the sketch left");
    driver.select_row(sketch).expect("the sketch selected");
    let loft = driver.tool("part", code!("loft")).expect("the loft");
    let _taken = driver.take(&loft);
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    let held = driver.harness().held(|tool| {
        let count = |slot: &str| SlotKey::new(slot).map_or(0, |key| tool.state.values(&key).len());
        Held { sections: count("sections"), path: count("path") }
    });
    driver.quit();
    assert_eq!(in_hand.as_deref(), Some("loft"), "the loft is taken");
    assert_eq!(held, Some(Held { sections: 0, path: 1 }), "the sketch is the path, no section");
}

/// What a loft holds: its sections and its path, counted.
#[derive(Debug, PartialEq, Eq)]
struct Held {
    sections: usize,
    path: usize,
}

/// THE ONLY BODY OF A PART IS NO PIECE: the block, its one body selected by a click on its top, "Make part" taken - it
/// is refused, the tool not in hand, as the released command stood only on one of two or more bodies of a part
/// (`may_be_made_a_part`). Reported behaviour: the command took the one body of any part.
#[test]
fn the_only_body_of_a_part_is_no_piece() {
    let mut driver = start("piece-only-body");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the block selected");
    let piece = driver.tool("part", code!("piece-to-part")).expect("make part");
    let _taken = driver.take(&piece);
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.quit();
    assert_eq!(in_hand, None, "the only body of a part is refused");
}

/// THE SECTION APPLIED STAYS ON AND THE TOOL IS PUT DOWN: the block, the section taken, the top of the block clicked
/// as its plane and Enter - the tool is no longer in hand, and the view differs from the view of the whole block. The
/// released section was put down once applied. Reported behaviour: it stayed in hand, and the next
/// click on a face placed it anew.
#[test]
fn the_section_applied_stays_on_and_the_tool_is_put_down() {
    const LOOK: qymcad_raster::PixelSize = qymcad_raster::PixelSize { width: 480, height: 360 };
    let mut driver = start("section-applied");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let whole = driver.picture(LOOK).expect("the view drawn");
    let section = driver.tool("part", code!("section")).expect("the section");
    driver.take(&section).expect("taken");
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the top as the plane");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let in_hand = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    let cut = driver.picture(LOOK).expect("the view drawn");
    driver.quit();
    assert_eq!(in_hand, None, "the section applied puts the tool down");
    assert!(whole.pixels() != cut.pixels(), "the section stays on after the tool is put down");
}

/// THE KEY OF SEEING THROUGH IS A LETTER IN A FIELD: the shell taken on the block, waiting for faces - W held with the
/// keyboard free sees the bodies through; the top clicked, which draws the field of its thickness, the thickness typed
/// so the keyboard stands in it; W held there - a click still takes the face in front. Reported behaviour: "w" typed
/// into a name left the bodies see-through, and a click took the back wall.
#[test]
fn the_key_of_seeing_through_is_a_letter_in_a_field() {
    let mut driver = start("see-through-in-field");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let shell = driver.tool("part", code!("shell")).expect("the shell");
    driver.take(&shell).expect("taken");
    driver.settle().expect("settled");
    let mut free = qymcad_pick::space::FacesSeen::Front;
    driver.while_held(egui::Key::W, |driver| free = driver.harness().faces_seen());
    driver.click_aim(&Aim::Face(qymcad_tool::kit::BLOCK.top())).expect("the top opened");
    driver.type_field(&qymcad_tool::FieldKey::new("thickness").expect("a field"), "3").expect("the thickness typed");
    let mut in_field = qymcad_pick::space::FacesSeen::Through;
    driver.while_held(egui::Key::W, |driver| in_field = driver.harness().faces_seen());
    driver.quit();
    assert_eq!(free, qymcad_pick::space::FacesSeen::Through, "W held with the keyboard free sees through");
    assert_eq!(in_field, qymcad_pick::space::FacesSeen::Front, "W typed in a field is a letter");
}

/// A TOOL OF THE PART KEEPS THE CHOICE OF ITS BAR: the extrusion taken on the block, "symmetric" chosen on its bar, put
/// down and taken again - it stands symmetric. Reported behaviour: no tool of the Sketch or the Part kept the choice of
/// its bar.
#[test]
fn a_tool_of_the_part_keeps_the_choice_of_its_bar() {
    let mut driver = start("part-tool-keeps-its-bar");
    qymcad_harness::Fixture::Block.build(&mut driver).expect("the block");
    let extent = ModeKey::of(code!("extent"));
    let symmetric = ChoiceKey::of(code!("symmetric"));
    let tool = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&tool).expect("taken");
    driver.set_mode(&qymcad_tool::ModeIs { group: extent.clone(), choice: symmetric.clone() }).expect("symmetric");
    driver.put_down().expect("put down");
    driver.take(&tool).expect("taken again");
    let chosen = driver.harness().held(|held| held.state.choice(&extent).cloned()).flatten();
    driver.quit();
    assert_eq!(chosen, Some(symmetric), "the extent the extrusion is taken again with");
}

/// A CONTOUR PICKED IN THE VIEW GIVES THE KEYBOARD BACK TO THE BOX: the rectangle's sketch finished, nothing selected,
/// the extrusion taken and the contour clicked in the view - "15" typed at once stands in the field of the length.
/// Reported behaviour: an extrusion's contour picked, the size could not be typed - no caret in the field.
#[test]
fn a_contour_picked_in_the_view_gives_the_keyboard_back_to_the_box() {
    let mut driver = start("keyboard-back-after-a-pick");
    qymcad_harness::Fixture::RectangleSketch.build(&mut driver).expect("the rectangle's sketch");
    driver.clear_selection().expect("nothing selected");
    let tool = driver.tool("part", code!("extrude")).expect("the extrusion");
    driver.take(&tool).expect("taken");
    driver.settle().expect("settled");
    driver.click_aim(&Aim::Space(Point3 { x: 20.0, y: 15.0, z: 0.0 })).expect("the contour clicked");
    driver.settle().expect("settled");
    driver.type_text("15").expect("typed");
    driver.settle().expect("settled");
    let length = driver.field_text("length");
    driver.quit();
    assert_eq!(length.as_deref(), Some("15"), "the field of the length after 15 typed");
}

/// Whether the extent of `kind`, an extrusion, is the one the extent mode `extent` names.
fn extent_is(kind: Option<&FeatureKind>, extent: &str) -> bool {
    let Some(FeatureKind::Prism(prism)) = kind else { return false };
    match prism.extent {
        qymcad_doc::Extent::ThroughAll { .. } => extent == "through-all",
        qymcad_doc::Extent::ThroughAllBothSides => extent == "through-both",
        qymcad_doc::Extent::Length { .. }
        | qymcad_doc::Extent::Symmetric { .. }
        | qymcad_doc::Extent::TwoSides { .. }
        | qymcad_doc::Extent::ToFace { .. }
        | qymcad_doc::Extent::ToPlane { .. }
        | qymcad_doc::Extent::AlongFace { .. } => false,
    }
}

/// An extent a cut is made with, and the extent it is switched to when reopened.
struct Switch {
    made: &'static str,
    then: &'static str,
}

/// A CUT WITH NO LENGTH REOPENED APPLIES WITHOUT ONE: the circle on the block cut through everything (or through both
/// sides), applied, reopened by its row, switched to the other extent with no length and applied with Enter - the
/// node holds the new extent, nothing is refused and the tool is put down. Reported behaviour: an extrusion in a mode
/// that needs no value, reopened, insisted on a value and could not be applied.
#[test]
fn a_cut_with_no_length_reopened_by_its_row_applies_without_a_length() {
    let mut faults = Vec::new();
    for Switch { made, then } in
        [Switch { made: "through-all", then: "through-both" }, Switch { made: "through-both", then: "through-all" }]
    {
        let mut driver = block_with_circle_on_top(&format!("reopen-no-length-{made}"));
        let circle = *sketches(&driver).last().expect("the sketch on the top");
        driver.select_row(circle).expect("the sketch on the top selected");
        let extrude = driver.tool("part", code!("extrude")).expect("the extrusion");
        driver.take(&extrude).expect("the extrusion taken");
        driver.settle().expect("settled");
        let mode = |group, choice: &str| qymcad_tool::ModeIs {
            group: ModeKey::of(group),
            choice: ChoiceKey::of(qymcad_tool::Code::new(choice).expect("a code")),
        };
        driver.set_mode(&mode(code!("combine"), "cut")).expect("the cut chosen");
        driver.set_mode(&mode(code!("extent"), made)).expect("the extent chosen");
        driver.settle().expect("settled");
        driver.enter().expect("applied");
        driver.settle().expect("settled");
        if !extent_is(last_kind(&driver, FeatureCode::Prism).as_ref(), made) {
            faults.push(format!("{made}: GUARD the cut is not made {made}"));
            driver.quit();
            continue;
        }
        let node = driver.last_node(Some(FeatureCode::Prism)).expect("the cut");
        driver.open_row(node).expect("the cut reopened");
        driver.settle().expect("settled");
        driver.set_mode(&mode(code!("extent"), then)).expect("the other extent chosen");
        driver.settle().expect("settled");
        let before = refusals(&driver).len();
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let held = driver.harness().held(|_| ()).is_some();
        let refused: Vec<String> = refusals(&driver).into_iter().skip(before).collect();
        if !extent_is(last_kind(&driver, FeatureCode::Prism).as_ref(), then) || held || !refused.is_empty() {
            faults.push(format!("{made} -> {then}: held {held}, refused {refused:?}"));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
