//! A BLEND BY RULE LET GO BY ESC: the fillet and the chamfer with every rule over the body chosen, the block clicked by
//! its top front edge, a size typed into the field at it, and Esc pressed - the tool goes down by the Esc that leaves
//! the field and the one that lets the click go, whether the rule finds edges or is refused for none of its kind.
//!
//! Reported behaviour: with "the inner edges" of a block that has none and a leg typed, Esc never put the chamfer
//! down - the field stood at a slot the rule hid and took the keyboard back at every Esc.

use qymcad_harness::Fixture;
use qymcad_math::Point3;
use qymcad_phrase::{Phrase, Tone, key};
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeIs, ModeKey, PressKey, code};

use crate::start;

/// The top front edge of the block 40 x 30 x 10.
const TOP_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 10.0 };
/// How many Esc a tool is let take before it counts as stuck: one leaves the field, one lets the click go, one puts
/// it down where the click let go leaves it in hand.
const ESC_AT_MOST: u32 = 3;

/// A blend tool and the field its size is typed into.
struct Blend {
    tool: Code,
    size: Code,
}

#[test]
fn a_blend_by_every_rule_over_the_body_is_let_go_by_esc_after_its_size_is_typed() {
    let blends =
        [Blend { tool: code!("fillet"), size: code!("radius") }, Blend { tool: code!("chamfer"), size: code!("leg") }];
    let rules = [code!("edges-every"), code!("edges-outer"), code!("edges-inner")];
    let mut faults = Vec::new();
    for blend in &blends {
        for rule in &rules {
            let mut driver = start(&format!("rule-esc-{}-{rule}", blend.tool));
            Fixture::Block.build(&mut driver).expect("the block");
            let tool = driver.tool("part", blend.tool.clone()).expect("the tool");
            driver.take(&tool).expect("taken");
            let mode = ModeIs { group: ModeKey::of(code!("edges-by")), choice: ChoiceKey::of(rule.clone()) };
            driver.set_mode(&mode).expect("the rule chosen");
            driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the block clicked");
            driver.type_field(&FieldKey::of(blend.size.clone()), "1").expect("the size typed");
            let mut pressed = 0;
            while driver.tool_in_hand().is_some() && pressed < ESC_AT_MOST {
                driver.key(egui::Key::Escape).expect("Esc");
                pressed += 1;
            }
            if driver.tool_in_hand().is_some() {
                faults.push(format!("{} by {rule}: still in hand after {pressed} Esc", blend.tool));
            }
            driver.quit();
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A rule over the body and the edges of the block it lights before Enter.
struct Lit {
    rule: Code,
    edges: usize,
}

/// A BLEND BY RULE LIGHTS THE SET IT TAKES, NOT THE CHAIN OF THE EDGE CLICKED: on the block, every edge and the outer
/// edges light its 12 edges, the inner edges none; and "Add a point" of the fillet, a law of edges picked, is refused
/// in words under a rule, the edge clicked naming only the body.
#[test]
fn a_blend_by_rule_lights_the_whole_set_it_takes_and_refuses_a_point_along_an_edge() {
    let rows = [
        Lit { rule: code!("edges-every"), edges: 12 },
        Lit { rule: code!("edges-outer"), edges: 12 },
        Lit { rule: code!("edges-inner"), edges: 0 },
    ];
    let mut faults = Vec::new();
    for blend in [code!("fillet"), code!("chamfer")] {
        for row in &rows {
            let mut driver = start(&format!("rule-lit-{blend}-{}", row.rule));
            Fixture::Block.build(&mut driver).expect("the block");
            let tool = driver.tool("part", blend.clone()).expect("the tool");
            driver.take(&tool).expect("taken");
            let mode = ModeIs { group: ModeKey::of(code!("edges-by")), choice: ChoiceKey::of(row.rule.clone()) };
            driver.set_mode(&mode).expect("the rule chosen");
            driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the block clicked");
            driver.settle().expect("settled");
            let lit = driver.edges_lit();
            if lit != row.edges {
                faults.push(format!("{blend} by {}: {lit} edges lit, not {}", row.rule, row.edges));
            }
            if blend == code!("fillet") {
                let said = driver.harness().told_count();
                driver.click_aim(&Aim::Press(PressKey::of(code!("add-point")))).expect("Add a point pressed");
                let words = driver.harness().say(&Phrase::new(key!("msg-add-point-picked")));
                let refused = driver
                    .harness()
                    .told_since(said)
                    .into_iter()
                    .any(|told| told.tone == Tone::Refusal && told.words == words);
                if !refused {
                    faults.push(format!("fillet by {}: Add a point not refused in words", row.rule));
                }
            }
            driver.quit();
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A blend reopened on a rule over the body and turned to the edges picked: the slot of the edges holds the body the
/// rule took until an edge is clicked - then it holds that edge alone, and Enter applies to it. Red: the body stayed in
/// the slot, read as an edge picked ("Edges: 1" with no edge).
#[test]
fn a_blend_reopened_on_a_rule_over_the_body_and_turned_to_the_edges_picked_holds_no_edge_until_one_is_clicked() {
    let mut faults = Vec::new();
    for blend in
        [Blend { tool: code!("fillet"), size: code!("radius") }, Blend { tool: code!("chamfer"), size: code!("leg") }]
    {
        let mut driver = start(&format!("rule-reopen-picked-{}", blend.tool));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", blend.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        let rule = ModeIs { group: ModeKey::of(code!("edges-by")), choice: ChoiceKey::of(code!("edges-outer")) };
        driver.set_mode(&rule).expect("the rule chosen");
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the block clicked");
        driver.type_field(&FieldKey::of(blend.size.clone()), "1").expect("the size typed");
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        let code = if blend.tool == code!("fillet") {
            qymcad_doc::FeatureCode::Fillet
        } else {
            qymcad_doc::FeatureCode::Chamfer
        };
        let node = driver.last_node(Some(code)).expect("the node");
        driver.open_row(node).expect("reopened");
        let picked = ModeIs { group: ModeKey::of(code!("edges-by")), choice: ChoiceKey::of(code!("edges-picked")) };
        driver.set_mode(&picked).expect("turned to the edges picked");
        driver.settle().expect("settled");
        let held = driver.held_count("edges");
        if held != 0 {
            faults.push(format!("{}: {held} values held after the turn, not none", blend.tool));
        }
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the edge clicked");
        let held = driver.held_count("edges");
        if held != 1 {
            faults.push(format!("{}: {held} values held after the click, not the edge", blend.tool));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What the chamfer by the rule "every edge" is asked in a form: the choice of its size and the numbers typed.
struct Bevel {
    form: Code,
    legs: Vec<qymcad_harness::Typed>,
}

/// THE CHAMFER BY RULE IN EVERY FORM OF ITS SIZE: on the block 40 x 30 x 10, every edge bevelled by two legs of 1.5 or
/// by a leg of 1.5 at 45 deg is the body every edge bevelled by one leg of 1.5 is, 11658.0 mm^3 (flat corners); by two
/// legs of 1 and 2, a body between every edge bevelled 2 and every edge bevelled 1.
#[test]
fn a_chamfer_by_rule_of_two_legs_or_a_leg_and_an_angle_bevels_every_edge_as_one_leg_when_they_agree() {
    let typed = qymcad_harness::Typed::number;
    let rows = [
        Bevel { form: code!("two-distances"), legs: vec![typed(code!("leg"), 1.5), typed(code!("leg2"), 1.5)] },
        Bevel { form: code!("distance-angle"), legs: vec![typed(code!("leg"), 1.5), typed(code!("angle"), 45.0)] },
        Bevel { form: code!("two-distances"), legs: vec![typed(code!("leg"), 1.0), typed(code!("leg2"), 2.0)] },
    ];
    let mut faults = Vec::new();
    for (at, row) in rows.iter().enumerate() {
        let mut driver = start(&format!("rule-chamfer-forms-{at}"));
        Fixture::Block.build(&mut driver).expect("the block");
        let tool = driver.tool("part", code!("chamfer")).expect("the chamfer");
        driver.take(&tool).expect("taken");
        let rule = ModeIs { group: ModeKey::of(code!("edges-by")), choice: ChoiceKey::of(code!("edges-every")) };
        driver.set_mode(&rule).expect("the rule chosen");
        let form = ModeIs { group: ModeKey::of(code!("size")), choice: ChoiceKey::of(row.form.clone()) };
        driver.set_mode(&form).expect("the form chosen");
        driver.click_aim(&Aim::Edge(TOP_FRONT)).expect("the block clicked");
        for leg in &row.legs {
            driver.type_field(&leg.field, &leg.text).expect("a size typed");
        }
        driver.enter().expect("Enter");
        driver.put_down().expect("put down");
        let volume = crate::volume(&mut driver);
        let held = if at < 2 { (volume - 11_658.0).abs() <= 0.5 } else { volume > 11_402.67 && volume < 11_845.33 };
        if !held {
            faults.push(format!("{}: {volume} mm^3", row.form));
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A RULE KEPT TO THE FACES PICKED: on the block, the rules "every edge" and "the outer edges" with "On the faces
/// picked" ticked and the top clicked light the four edges of the top, not the twelve of the block; unticked, the
/// twelve. Applied, the four take less off than the twelve; opened again, "the outer edges" of the top opens with the
/// switch ticked, and every edge of the top - the edges the edges picked write for a face - as the edges picked.
/// Reported behaviour: a rule took the whole body whatever was clicked.
#[test]
fn a_blend_by_rule_kept_to_the_faces_picked_lights_the_edges_of_those_faces_only() {
    let top = Point3 { x: 20.0, y: 15.0, z: 10.0 };
    let mode = ModeKey::of(code!("edges-by"));
    let on_faces = qymcad_tool::SwitchKey::of(code!("rule-on-faces"));
    let mut faults = Vec::new();
    for blend in [code!("fillet"), code!("chamfer")] {
        for rule in [code!("edges-every"), code!("edges-outer")] {
            let mut taken = Vec::new();
            for on in [qymcad_tool::Lit::On, qymcad_tool::Lit::Off] {
                let what = format!("{blend} {rule}, on the faces picked {on:?}");
                let lit_want = match on {
                    qymcad_tool::Lit::On => 4,
                    qymcad_tool::Lit::Off => 12,
                };
                let mut driver = start(&format!("rule-on-faces-{blend}-{rule}-{on:?}"));
                Fixture::Block.build(&mut driver).expect("the block");
                let before = crate::volume(&mut driver);
                let tool = driver.tool("part", blend.clone()).expect("the tool");
                driver.take(&tool).expect("taken");
                driver
                    .set_mode(&ModeIs { group: mode.clone(), choice: ChoiceKey::of(rule.clone()) })
                    .expect("the rule");
                driver.set_switch(&qymcad_tool::SwitchIs { key: on_faces.clone(), is: on }).expect("the switch set");
                driver.click_aim(&Aim::Face(top)).expect("the top clicked");
                driver.settle().expect("settled");
                let lit = driver.edges_lit();
                if lit != lit_want {
                    faults.push(format!("{what}: {lit} edges lit, not {lit_want}"));
                }
                driver.enter().expect("Enter");
                driver.put_down().expect("put down");
                taken.push(before - crate::volume(&mut driver));
                let code = if blend == code!("fillet") {
                    qymcad_doc::FeatureCode::Fillet
                } else {
                    qymcad_doc::FeatureCode::Chamfer
                };
                let node = driver.last_node(Some(code)).expect("the node");
                let first = recorded_edges(&mut driver, code);
                let reach_first = recorded_reach(&mut driver, code);
                driver.open_row(node).expect("reopened");
                driver.settle().expect("settled");
                let opened = driver
                    .harness()
                    .held(|tool| format!("{:?} {:?}", tool.state.choice(&mode).cloned(), tool.state.lit(&on_faces)));
                let kept_to_top = on == qymcad_tool::Lit::On;
                let want = if kept_to_top && rule == code!("edges-every") {
                    Some(ChoiceKey::of(code!("edges-picked")))
                } else {
                    Some(ChoiceKey::of(rule.clone()))
                };
                let lit_back = if kept_to_top && rule == code!("edges-outer") {
                    qymcad_tool::Lit::On
                } else {
                    qymcad_tool::Lit::Off
                };
                let opened_want = Some(format!("{want:?} {lit_back:?}"));
                if opened != opened_want {
                    faults.push(format!("{what}: opened as {opened:?}, not {opened_want:?}"));
                }
                // applied again as it opened, it records the same edges
                driver.enter().expect("Enter again");
                driver.put_down().expect("put down again");
                let again = recorded_edges(&mut driver, code);
                if again != first || first.is_none() {
                    faults.push(format!("{what}: recorded {first:?}, applied again {again:?}"));
                }
                let reach_again = recorded_reach(&mut driver, code);
                if reach_again != reach_first || reach_first.is_none() {
                    faults.push(format!("{what}: reach {reach_first:?}, applied again {reach_again:?}"));
                }
                driver.quit();
            }
            if let [four, twelve] = taken.as_slice()
                && !(*four > 0.0 && four < twelve)
            {
                faults.push(format!("{blend} {rule}: the top took {four} mm^3 off, the body {twelve}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The query of the edges the last blend of `code` records.
pub(crate) fn recorded_edges(
    driver: &mut qymcad_harness::Driver,
    code: qymcad_doc::FeatureCode,
) -> Option<qymcad_doc::TopoQuery> {
    let Ok(qymcad_doc::AnyId::Node(node)) = driver.last_node(Some(code)) else { return None };
    driver
        .harness()
        .read(|read| match read.doc().node(node).map(|node| &node.kind) {
            Some(qymcad_doc::FeatureKind::Fillet(fillet)) => Some(fillet.edges.query.clone()),
            Some(qymcad_doc::FeatureKind::Chamfer(chamfer)) => Some(chamfer.edges.query.clone()),
            _ => None,
        })
        .flatten()
}

/// How the front of the block with its posts is rounded in a row of the cut of a rule.
#[derive(Clone, Copy, Debug)]
enum FrontBy {
    /// The edges picked, the front clicked, along tangent edges: the rims of the front run on round the posts.
    PickedAlongTangents,
    /// Every edge kept to the faces picked, the front clicked: its top and bottom lines only, ending at its border.
    RuleKeptToTheFront,
}

/// The fillet R1 of the front of the block with its front uprights rounded R3, as `by` takes it; what it takes off.
fn front_rounded(by: FrontBy) -> f64 {
    let mut driver = start(&format!("rule-cut-{by:?}"));
    Fixture::BlockWithPosts.build(&mut driver).expect("the block with its posts");
    let before = crate::volume(&mut driver);
    let tool = driver.tool("part", code!("fillet")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let mode = ModeKey::of(code!("edges-by"));
    let on_faces = qymcad_tool::SwitchKey::of(code!("rule-on-faces"));
    match by {
        FrontBy::PickedAlongTangents => {
            driver.set_mode(&ModeIs { group: mode, choice: ChoiceKey::of(code!("edges-picked")) }).expect("picked");
            let tangent =
                qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(code!("tangent")), is: qymcad_tool::Lit::On };
            driver.set_switch(&tangent).expect("along tangents");
        }
        FrontBy::RuleKeptToTheFront => {
            driver.set_mode(&ModeIs { group: mode, choice: ChoiceKey::of(code!("edges-every")) }).expect("the rule");
            let kept = qymcad_tool::SwitchIs { key: on_faces, is: qymcad_tool::Lit::On };
            driver.set_switch(&kept).expect("kept to the faces picked");
        }
    }
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })).expect("the front clicked");
    driver.type_field(&FieldKey::of(code!("radius")), "1").expect("the radius typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let taken = before - crate::volume(&mut driver);
    driver.quit();
    taken
}

/// How far the volume a rule kept to the front takes off may stand from the drawing, as a share of it: the display
/// mesh's chords of the round leave some 1.5 % out.
const KEPT_SHARE: f64 = 0.05;

/// A RULE KEPT TO THE FACES PICKED STOPS AT THEIR BORDER: on the block whose front uprights are rounded R3, every edge
/// of the front kept to it and rounded R1 takes its top and bottom lines only, 34 long between the posts, their ends
/// cut square where the front ends - 2 x 34 x (1 - pi/4) - where the edges of the front picked along tangent edges run
/// on round the posts and take more.
#[test]
fn a_rule_kept_to_the_faces_picked_stops_at_their_border_where_the_tangent_chain_runs_on() {
    let section = 1.0 - std::f64::consts::PI / 4.0;
    let kept = front_rounded(FrontBy::RuleKeptToTheFront);
    let along = front_rounded(FrontBy::PickedAlongTangents);
    let want = 2.0 * 34.0 * section;
    // the volume is the display mesh's: at the quality of a check a quarter round is some ten chords, which leave
    // about 0.2 mm^3 of the 14.6 out, so a share of it is held, not the drawing to the hundredth
    assert!(
        (kept - want).abs() < KEPT_SHARE * want && along > kept + 1.0,
        "kept to the front took {kept} mm^3 off, not {want}; along tangents {along}"
    );
}

/// How far along tangent edges the last blend of `code` records it reaches.
fn recorded_reach(driver: &mut qymcad_harness::Driver, code: qymcad_doc::FeatureCode) -> Option<qymcad_doc::EdgeReach> {
    let Ok(qymcad_doc::AnyId::Node(node)) = driver.last_node(Some(code)) else { return None };
    driver
        .harness()
        .read(|read| match read.doc().node(node).map(|node| &node.kind) {
            Some(qymcad_doc::FeatureKind::Fillet(fillet)) => Some(fillet.reach),
            Some(qymcad_doc::FeatureKind::Chamfer(chamfer)) => Some(chamfer.reach),
            _ => None,
        })
        .flatten()
}

/// What a rule over the body keeps to in a row of the scope of features.
#[derive(Clone, Copy, Debug)]
enum KeptTo {
    /// The faces picked.
    Faces,
    /// The features of the faces picked.
    Features,
}

/// A row of the scope of features: what the rule keeps to and how many edges it lights.
struct KeptRow {
    kept: KeptTo,
    lit_want: usize,
}

/// THE RULE KEPT TO THE FEATURES OF THE FACES PICKED: on the block with a boss 10 across on its top, the rule "the
/// inner edges" and the top of the boss clicked - kept to that face it has no inner edge, kept to the feature that made
/// it, the extrusion of the boss, it takes the root of the boss where it meets the block. Applied, it records the faces
/// of the feature, and opened again the switch stands ticked and the same set applies again.
#[test]
fn a_rule_kept_to_the_features_of_the_faces_picked_takes_the_edges_of_every_face_of_those_features() {
    let boss_top = Point3 { x: 20.0, y: 15.0, z: 20.0 };
    let mode = ModeKey::of(code!("edges-by"));
    let mut faults = Vec::new();
    for row in [KeptRow { kept: KeptTo::Faces, lit_want: 0 }, KeptRow { kept: KeptTo::Features, lit_want: 1 }] {
        let KeptRow { kept, lit_want } = row;
        let mut driver = start(&format!("rule-on-features-{kept:?}"));
        Fixture::BlockSheetAndBoss.build(&mut driver).expect("the block with its boss");
        let tool = driver.tool("part", code!("fillet")).expect("the fillet");
        driver.take(&tool).expect("taken");
        driver.set_mode(&ModeIs { group: mode.clone(), choice: ChoiceKey::of(code!("edges-inner")) }).expect("rule");
        let switch = match kept {
            KeptTo::Faces => code!("rule-on-faces"),
            KeptTo::Features => code!("rule-on-features"),
        };
        let on = qymcad_tool::SwitchIs { key: qymcad_tool::SwitchKey::of(switch.clone()), is: qymcad_tool::Lit::On };
        driver.set_switch(&on).expect("kept");
        // the view brought nearer the boss first, as a person does to click a face 10 across: at the scale the part
        // opens at (about 2 points a millimetre) its rim stands 7 points from the middle of its top, within the reach
        // of a curve, and the click takes the rim
        let middle = driver.on_screen(boss_top).expect("the top of the boss is seen");
        driver.wheel(middle, 6.0).expect("the view brought nearer");
        driver.click_aim(&Aim::Face(boss_top)).expect("the top of the boss clicked");
        driver.settle().expect("settled");
        let lit = driver.edges_lit();
        // the click lands either way: the slot holds the top of the boss
        let held = driver.held_count("edges");
        if lit != lit_want || held != 1 {
            faults.push(format!("{kept:?}: {lit} edges lit, not {lit_want}; {held} values held, not the top"));
        }
        if let KeptTo::Features = kept {
            driver.type_field(&FieldKey::of(code!("radius")), "1").expect("the radius typed");
            driver.enter().expect("Enter");
            driver.put_down().expect("put down");
            let first = recorded_edges(&mut driver, qymcad_doc::FeatureCode::Fillet);
            let node = driver.last_node(Some(qymcad_doc::FeatureCode::Fillet)).expect("the node");
            driver.open_row(node).expect("reopened");
            driver.settle().expect("settled");
            let ticked = driver.harness().held(|tool| tool.state.lit(&on.key));
            let lit_again = driver.edges_lit();
            driver.enter().expect("Enter again");
            driver.put_down().expect("put down again");
            let again = recorded_edges(&mut driver, qymcad_doc::FeatureCode::Fillet);
            if ticked != Some(qymcad_tool::Lit::On) || lit_again != lit_want || again != first {
                faults.push(format!("reopened: {ticked:?}, {lit_again} lit, recorded {first:?} then {again:?}"));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
