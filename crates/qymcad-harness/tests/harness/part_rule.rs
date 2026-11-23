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
            let lit = driver.harness().held(|held| held.derived.taken.len()).unwrap_or_default();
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
