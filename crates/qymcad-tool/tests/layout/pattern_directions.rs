//! The directions of a pattern are described once for every workbench ([`qymcad_tool::pattern_directions`]): a
//! section each under "Direction N", numbered from 1 in their order; the first stands open, every one after it is
//! folded and off until its title switches it on, and its fields join the Tab round only then.
//!
//! A module of `tests/layout.rs`: it takes the
//! field and the row of a box of that target ([`field`], [`row`]).

use qymcad_doc::FeatureCode;
use qymcad_help::ArticleId;
use qymcad_phrase::{MessageKey, key};
use qymcad_tool::{
    AfterApply, ArticleRef, BoxPlace, Code, Derived, Ends, Flow, IconId, IconRef, Lit, OpKind, Opens, PatternDirection,
    PreviewKind, ProductKind, Remember, SwitchKey, ToolHead, ToolId, ToolSpec, ToolState, WorkbenchId, box_order,
    pattern_directions,
};

use super::{field, row};

fn switch(code: &str) -> SwitchKey {
    SwitchKey::new(code).expect("a switch key")
}

/// Three directions as a pattern of a part lays them: the first open, the second and the third by their switches.
fn directions() -> Vec<PatternDirection> {
    vec![
        PatternDirection { opens: Opens::Open, rows: vec![row("a")] },
        PatternDirection { opens: Opens::BySwitch(switch("two")), rows: vec![row("b")] },
        PatternDirection { opens: Opens::BySwitch(switch("three")), rows: vec![row("c")] },
    ]
}

fn spec() -> ToolSpec {
    ToolSpec {
        id: ToolId {
            bench: WorkbenchId::new("part").expect("a bench"),
            tool: Code::new("pattern-check").expect("a code"),
        },
        head: ToolHead {
            name: MessageKey::Builtin(key!("cmd-box")),
            icon: IconRef::Builtin(IconId::PartBox),
            help: ArticleRef::Builtin(ArticleId::new("part/box").expect("an article")),
        },
        flow: Flow::Command,
        modes: Vec::new(),
        switches: Vec::new(),
        presses: Vec::new(),
        slots: Vec::new(),
        fields: vec![field("a"), field("b"), field("c")],
        handles: Vec::new(),
        ends: Ends::ApplyCancel,
        after_apply: AfterApply::PutDown,
        product: ProductKind::Operation(OpKind::Feature(FeatureCode::LinearArray)),
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::ViewCorner,
        preview: PreviewKind::OfOperation,
        layout: pattern_directions(directions()),
    }
}

#[test]
fn every_direction_stands_under_its_own_number_the_first_open_the_others_by_their_switches() {
    let layout = pattern_directions(directions());
    let numbers: Vec<Option<u32>> = layout.sections.iter().map(|s| s.title.as_ref().and_then(|t| t.number)).collect();
    assert_eq!(numbers, [Some(1), Some(2), Some(3)], "the titles are not the numbers of the directions");
    assert!(
        layout
            .sections
            .iter()
            .all(|s| s.title.as_ref().is_some_and(|t| t.word == MessageKey::Builtin(key!("box-direction-n")))),
        "a direction is titled other than \"Direction N\""
    );
    let opens: Vec<Opens> = layout.sections.iter().map(|s| s.opens.clone()).collect();
    assert_eq!(
        opens,
        [Opens::Open, Opens::BySwitch(switch("two")), Opens::BySwitch(switch("three"))],
        "the first direction is not open, or a later one is not switched by its title"
    );
    assert!(layout.foot.is_empty(), "the directions laid something at the foot of the box");
}

#[test]
fn a_direction_switched_off_keeps_its_fields_out_of_the_round_until_its_title_switches_it_on() {
    let spec = spec();
    let order = |state: &ToolState| -> Vec<String> {
        box_order(&spec, state, &Derived::default()).into_iter().map(|f| f.key.as_str().to_owned()).collect()
    };
    let mut state = ToolState::empty();
    assert_eq!(order(&state), ["a"], "a direction switched off joins the round");
    state.switches.insert(switch("three"), Lit::On);
    assert_eq!(order(&state), ["a", "c"], "the third direction switched on stays out of the round");
    state.switches.insert(switch("two"), Lit::On);
    assert_eq!(order(&state), ["a", "b", "c"], "the directions switched on are not met in their order");
}
