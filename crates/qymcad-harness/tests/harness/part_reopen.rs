//! A NODE OF THE PART REOPENED AND CHANGED, read against the released update and apply of a node (`update_feat`,
//! `apply_feat_cmd_kept`): what a part of the tool switched off held goes with it, and a formula reading its own value
//! is refused as such.

use qymcad_doc::{ArrayRow, FeatureCode, FeatureKind, RowStep, ValueInput};
use qymcad_harness::{Fixture, ToolUse};
use qymcad_tool::{Aim, Code, FieldKey, Lit, SwitchIs, SwitchKey, code};

use crate::part_dress::TOP;
use crate::start;

/// The second and the third direction of the last linear array of the part, as stored.
fn rows_of(driver: &qymcad_harness::Driver) -> Option<Rows> {
    match crate::part_profile::last_kind(driver, FeatureCode::LinearArray) {
        Some(FeatureKind::LinearArray(array)) => Some(Rows { second: array.second, third: array.third }),
        _ => None,
    }
}

/// The second and the third direction of a linear array.
#[derive(Debug)]
struct Rows {
    second: ArrayRow,
    third: ArrayRow,
}

/// Whether a row holds a formula anywhere: its count or a number of its step.
fn holds_formula(row: &ArrayRow) -> bool {
    let formula = |input: &ValueInput| matches!(input, ValueInput::Formula(_));
    let step = match &row.step {
        RowStep::Vector(xyz) => [&xyz.x, &xyz.y, &xyz.z].iter().any(|value| formula(value.input())),
        RowStep::AlongEdge(edge) => formula(edge.length.input()),
    };
    formula(row.count.input()) || step
}

/// Whether a row is unused: one copy, a zero step along the axes, nothing typed in it.
fn unused(row: &ArrayRow) -> bool {
    let number = |value: &qymcad_doc::Value, wanted: f64| match value.input() {
        ValueInput::Literal(number) => (*number - wanted).abs() < 1e-9,
        ValueInput::Formula(_) => false,
    };
    let still = match &row.step {
        RowStep::Vector(xyz) => [&xyz.x, &xyz.y, &xyz.z].iter().all(|value| number(value, 0.0)),
        RowStep::AlongEdge(_) => false,
    };
    number(&row.count, 1.0) && still
}

/// THE DIRECTIONS OF A LINEAR ARRAY SWITCHED OFF TAKE THEIR FORMULAS WITH THEM, as the released update erased
/// `dx2..step2` with the second direction off and `dx3..step3` with the second or the third off: the block arrayed
/// with a second direction of 2 copies along Y and a third of 2 along Z, each step typed `5*5`, both steps hold the
/// formula; reopened, the third switched off and Enter - the third row is unused, the second keeps its formula;
/// reopened, the second switched off and Enter - both rows are unused, the third with it though its switch is not
/// touched.
#[test]
fn the_directions_of_a_linear_array_switched_off_take_their_formulas_with_them() {
    let second = SwitchKey::of(code!("second"));
    let third = SwitchKey::of(code!("third"));
    let mut driver = start("array-directions-off");
    Fixture::Block.build(&mut driver).expect("the block");
    let array = driver.tool("part", code!("array-linear")).expect("the linear array");
    let typed = |field: Code, text: &str| qymcad_harness::Typed { field: FieldKey::of(field), text: text.to_owned() };
    let on = |key: &SwitchKey| SwitchIs { key: key.clone(), is: Lit::On };
    let using = ToolUse {
        switches: vec![on(&second), on(&third)],
        ..ToolUse::of(
            array,
            vec![Aim::Face(TOP)],
            vec![
                typed(code!("copies-2"), "2"),
                typed(code!("step-2-y"), "5*5"),
                typed(code!("copies-3"), "2"),
                typed(code!("step-3-z"), "5*5"),
            ],
        )
    };
    driver.use_tool(&using).expect("the array laid");
    driver.settle().expect("settled");
    let laid = rows_of(&driver);
    let node = driver.last_node(Some(FeatureCode::LinearArray)).expect("the array");
    let off = |driver: &mut qymcad_harness::Driver, key: &SwitchKey| {
        driver.open_row(node).expect("the array reopened");
        driver.set_switch(&SwitchIs { key: key.clone(), is: Lit::Off }).expect("a direction off");
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        rows_of(driver)
    };
    let third_off = off(&mut driver, &third);
    driver.open_row(node).expect("the array reopened");
    driver.set_switch(&on(&third)).expect("the third on again");
    // a row of one copy reads back as switched off, so the third comes back with its copies typed again
    driver.type_field(&FieldKey::of(code!("copies-3")), "2").expect("the third copies typed");
    driver.type_field(&FieldKey::of(code!("step-3-z")), "5*5").expect("the third step typed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let again = rows_of(&driver);
    let second_off = off(&mut driver, &second);
    driver.quit();
    let mut faults = Vec::new();
    if !laid.as_ref().is_some_and(|rows| holds_formula(&rows.second) && holds_formula(&rows.third)) {
        faults.push(format!("laid with 5*5 typed: {laid:?}"));
    }
    if !third_off.as_ref().is_some_and(|rows| unused(&rows.third) && holds_formula(&rows.second)) {
        faults.push(format!("the third off: {third_off:?}"));
    }
    if !again.as_ref().is_some_and(|rows| holds_formula(&rows.third)) {
        faults.push(format!("the third on again with 5*5: {again:?}"));
    }
    if !second_off.as_ref().is_some_and(|rows| unused(&rows.second) && unused(&rows.third)) {
        faults.push(format!("the second off: {second_off:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE SECOND SIDE LET GO TAKES ITS FORMULA WITH IT, as the released update of an extrusion erased `down` when the
/// second side was switched off: the extrusion of the block reopened, given two sides with the second typed `4*2`,
/// Enter - the second side holds the formula; reopened, turned back to a length, Enter - the extrusion holds a length
/// alone, no second side and no formula of it.
#[test]
fn the_second_side_let_go_takes_its_formula_with_it() {
    use qymcad_doc::{Extent, ValueInput};
    use qymcad_tool::{ChoiceKey, Code, ModeIs, ModeKey};
    let extent = |choice: Code| ModeIs { group: ModeKey::of(code!("extent")), choice: ChoiceKey::of(choice) };
    let mut driver = start("extrude-second-side-let-go");
    Fixture::Block.build(&mut driver).expect("the block");
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    driver.open_row(node).expect("the extrusion reopened");
    driver.set_mode(&extent(code!("two-sides"))).expect("two sides");
    driver.type_field(&FieldKey::of(code!("second-side")), "4*2").expect("the second side typed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let two = crate::part_profile::last_extent(&driver);
    driver.open_row(node).expect("the extrusion reopened again");
    driver.set_mode(&extent(code!("length"))).expect("a length");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let one = crate::part_profile::last_extent(&driver);
    driver.quit();
    let formula = |value: &qymcad_doc::Value| matches!(value.input(), ValueInput::Formula(_));
    assert!(
        matches!(&two, Some(Extent::TwoSides { second, .. }) if formula(second)),
        "two sides with 4*2 typed held {two:?}"
    );
    assert!(matches!(one, Some(Extent::Length { .. })), "turned back to a length the extrusion holds {one:?}");
}

/// A FORMULA OF A NODE THAT READS ITS OWN VALUE IS REFUSED AS SUCH, NOT AS PAST ITS LIMITS, as the released apply asked
/// the document before the limits of the field (`apply_feat_cmd_kept`): the extrusion of the block reopened, its
/// length named "h" and typed `h+1`, Enter - "The formula comes back to itself: h -> h" is said as a refusal, nothing
/// of the limits of the length, and no step is written.
#[test]
fn a_formula_of_a_node_that_reads_its_own_value_is_refused_as_such() {
    use qymcad_phrase::{Arg, Phrase, Tone, key};
    let mut driver = start("node-reads-itself");
    Fixture::Block.build(&mut driver).expect("the block");
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    driver.open_row(node).expect("the extrusion reopened");
    let length = FieldKey::of(code!("length"));
    driver.type_field(&length, "h+1").expect("the formula typed");
    driver.name_field(&length, "h").expect("the name given");
    driver.settle().expect("settled");
    let steps = crate::undo_steps(&driver);
    let before = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused: Vec<String> = driver
        .harness()
        .told_since(before)
        .into_iter()
        .filter(|told| told.tone == Tone::Refusal)
        .map(|told| told.words)
        .collect();
    let written = crate::undo_steps(&driver) != steps;
    let circle =
        driver.harness().say(&Phrase::new(key!("value-reads-itself")).with("chain", Arg::Text("h -> h".to_owned())));
    driver.quit();
    assert!(
        !written && refused.len() == 1 && refused.iter().all(|words| words.contains(&circle)),
        "written {written}, refused {refused:?}, wanted only {circle:?}"
    );
}

/// A NAME NO VALUE CAN HOLD IS REFUSED AS SUCH, as the released name row said why a name would not do (`name_unfit`: a
/// name with no owner is unusable in itself, `tau` among them): the extrusion of the block reopened, its length named
/// `tau` in its row captioned as a name, the name of a constant of formulas, Enter - the refusal says the name
/// belongs to a mathematical constant, the extrusion stays in hand, no step is written and no value is named `tau`.
#[test]
fn a_name_no_value_can_hold_is_refused_as_such() {
    use qymcad_phrase::Tone;
    let mut driver = start("node-name-constant");
    Fixture::Block.build(&mut driver).expect("the block");
    let node = driver.last_node(Some(FeatureCode::Prism)).expect("the extrusion");
    driver.open_row(node).expect("the extrusion reopened");
    driver.name_field(&FieldKey::of(code!("length")), "tau").expect("the name given");
    driver.settle().expect("settled");
    // the name stands in its row captioned as the released "Driver" row: the caption on the line of the field of the
    // name, left of it
    let caption = driver.say(qymcad_phrase::key!("sk-driver-label"));
    let nodes = driver.harness().seen().nodes.clone();
    let name_row = nodes.iter().find(|node| node.value.as_deref() == Some("tau")).and_then(|node| node.bounds);
    let captioned = name_row.is_some_and(|row| {
        driver
            .widgets(&caption)
            .iter()
            .filter_map(|node| node.bounds)
            .any(|label| (label.center().y - row.center().y).abs() < 6.0 && label.right() <= row.left())
    });
    let steps = crate::undo_steps(&driver);
    let before = driver.harness().told_count();
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused: Vec<String> = driver
        .harness()
        .told_since(before)
        .into_iter()
        .filter(|told| told.tone == Tone::Refusal)
        .map(|told| told.words)
        .collect();
    // the words of the released name row (`par-name-constant`), the name with the constant it belongs to
    let why = qymcad_phrase::Phrase::new(qymcad_phrase::key!("par-name-constant"))
        .with("name", qymcad_phrase::Arg::Text("tau".to_owned()));
    let why = driver.harness().say(&why);
    let written = crate::undo_steps(&driver) != steps;
    let kept = driver.tool_in_hand().is_some();
    let named = crate::value_names(&driver).contains(&"tau".to_owned());
    driver.quit();
    assert!(captioned, "the name row of the length has no caption of a name");
    assert!(kept, "Enter on a name that will not do put the extrusion down");
    assert!(
        !written && !named && refused.iter().any(|words| words.contains(&why)),
        "written {written}, named {named}, refused {refused:?}, wanted {why:?}"
    );
}

/// THE STARTS OF A THREAD TYPED AS A FORMULA COME BACK TYPED WHEN THE THREAD IS REOPENED, as the released bar kept the
/// text of its number of starts and gave it back from the node on an edit: a thread on the side of the cylinder, its
/// starts typed `1+1`, Enter; the thread reopened by its row - the field of the starts reads `1+1`.
#[test]
fn the_starts_of_a_thread_typed_as_a_formula_come_back_typed() {
    use qymcad_math::Point3;
    let mut driver = start("thread-starts-formula");
    Fixture::CylinderBody.build(&mut driver).expect("the cylinder");
    let thread = driver.tool("part", code!("thread")).expect("the thread");
    driver.take(&thread).expect("the thread taken");
    driver.click_aim(&Aim::Face(Point3 { x: 27.071, y: 7.929, z: 7.5 })).expect("the side of the cylinder clicked");
    driver.type_field(&FieldKey::of(code!("starts")), "1+1").expect("the starts typed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("the thread built");
    let node = driver.last_node(Some(FeatureCode::Thread)).expect("the thread made");
    driver.open_row(node).expect("the thread reopened");
    driver.settle().expect("settled");
    let caption = driver.say(qymcad_phrase::key!("cmd-starts"));
    let shown = driver.field_at_geometry(&caption).and_then(|field| field.value);
    driver.quit();
    assert_eq!(shown.as_deref(), Some("1+1"), "the starts of the thread reopened read {shown:?}");
}

/// A NUMBER OF A KIND CHOSEN ANEW IS NOT JUDGED BY THE KIND THE RECORD HOLDS while the tool waits for its pick: a
/// chamfer of a leg and an angle is reopened, two legs chosen, its edge let go, and 100 typed as the second leg - a leg
/// a chamfer takes, past what its angle takes. The tool waits for an edge and says no refusal; 5000, past what any leg
/// takes, is refused by the operation once the edge is picked again.
#[test]
fn a_second_leg_typed_with_no_edge_picked_is_not_judged_as_the_angle_the_record_holds() {
    let mut driver = start("reopen-chamfer-other-kind");
    Fixture::Block.build(&mut driver).expect("the block");
    let edge = Aim::Edge(qymcad_math::Point3 { x: 20.0, y: 0.0, z: 10.0 });
    let kind = |choice| qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::of(code!("size")),
        choice: qymcad_tool::ChoiceKey::of(choice),
    };
    let chamfer = driver.tool("part", code!("chamfer")).expect("the chamfer");
    driver.take(&chamfer).expect("taken");
    driver.click_aim(&edge).expect("the edge");
    driver.set_mode(&kind(code!("distance-angle"))).expect("a leg and an angle");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let node = driver.last_node(Some(FeatureCode::Chamfer)).expect("the chamfer made");
    driver.open_row(node).expect("reopened");
    driver.settle().expect("settled");
    driver.set_mode(&kind(code!("two-distances"))).expect("two legs");
    driver.click_aim(&edge).expect("the edge let go");
    driver.settle().expect("settled");
    assert_eq!(driver.held_count("edges"), 0, "GUARD: the edge is let go");
    let refused = |driver: &qymcad_harness::Driver| {
        driver.harness().held(|held| matches!(held.stage, qymcad_tool::Stage::Refused { .. })).unwrap_or(true)
    };
    let leg = FieldKey::of(code!("leg2"));
    driver.type_field(&leg, "100").expect("the second leg typed");
    driver.settle().expect("settled");
    let waiting = refused(&driver);
    driver.click_aim(&edge).expect("the edge picked again");
    driver.type_field(&leg, "5000").expect("the second leg typed");
    driver.settle().expect("settled");
    let past = refused(&driver);
    driver.quit();
    assert!(!waiting, "a second leg of 100 is refused by the angle of the record");
    assert!(past, "a second leg of 5000 is taken");
}
