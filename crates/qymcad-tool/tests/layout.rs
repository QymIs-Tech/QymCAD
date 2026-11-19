//! The order a person meets the fields of a box in, the order Tab goes round: the fields no row names first, then the
//! fields of each section in the order of its rows; a folded section, or one opened by a switch that is off, keeps its
//! fields out of the round until it is opened.

use qymcad_doc::FeatureCode;
use qymcad_help::ArticleId;
use qymcad_phrase::{MessageKey, key};
use qymcad_tool::{
    AfterApply, ArticleRef, BoxCell, BoxField, BoxLayout, BoxPlace, BoxRow, BoxSection, Code, Derived, Ends,
    FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, Flow, Fold, IconId, IconRef, Lit, Naming, OpKind,
    Opens, PreviewKind, ProductKind, Remember, SectionTitle, Shown, SwitchKey, ToolHead, ToolId, ToolSpec, ToolState,
    WorkbenchId, box_order,
};

#[path = "layout/pattern_directions.rs"]
mod pattern_directions;

fn key_of(code: &str) -> FieldKey {
    FieldKey::new(code).expect("a field key")
}

fn field(code: &str) -> FieldSpec {
    FieldSpec {
        key: key_of(code),
        caption: MessageKey::Builtin(key!("cmd-box")),
        value: FieldValue::Words,
        default: FieldDefault::Derived,
        anchor: FieldAnchor::InBox,
        naming: Naming::Plain,
        shown: Shown::Always,
    }
}

fn row(code: &str) -> BoxRow {
    BoxRow { caption: None, cells: vec![BoxCell::Field(BoxField { key: key_of(code), tag: None, reference: None })] }
}

fn second() -> SwitchKey {
    SwitchKey::new("second").expect("a switch key")
}

/// A tool of four fields: the first no row names, the second in the rows at the top, the third in a folded section,
/// the fourth in a section opened by the switch `second`.
fn spec() -> ToolSpec {
    let titled = |opens, code| BoxSection {
        title: Some(SectionTitle { word: MessageKey::Builtin(key!("box-recess")), number: None, part: None }),
        opens,
        rows: vec![row(code)],
    };
    ToolSpec {
        id: ToolId {
            bench: WorkbenchId::new("part").expect("a bench"),
            tool: Code::new("layout-check").expect("a code"),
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
        fields: vec![field("fourth"), field("third"), field("second"), field("first")],
        handles: Vec::new(),
        ends: Ends::ApplyCancel,
        after_apply: AfterApply::PutDown,
        product: ProductKind::Operation(OpKind::Feature(FeatureCode::Hole)),
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::ViewCorner,
        preview: PreviewKind::OfOperation,
        layout: BoxLayout {
            sections: vec![
                BoxSection { title: None, opens: Opens::Open, rows: vec![row("second")] },
                titled(Opens::Folded, "third"),
                titled(Opens::BySwitch(second()), "fourth"),
            ],
            foot: Vec::new(),
        },
    }
}

fn order(spec: &ToolSpec, state: &ToolState) -> Vec<String> {
    box_order(spec, state, &Derived::default()).into_iter().map(|f| f.key.as_str().to_owned()).collect()
}

#[test]
fn tab_goes_round_the_fields_a_person_meets_and_skips_the_fields_of_a_folded_section() {
    let spec = spec();
    let mut state = ToolState::empty();
    assert_eq!(
        order(&spec, &state),
        ["first", "second"],
        "folded and switched-off sections hold no field of the round"
    );
    state.folds.insert(1, Fold::Open);
    assert_eq!(order(&spec, &state), ["first", "second", "third"], "the section opened by its caret");
    state.switches.insert(second(), Lit::On);
    assert_eq!(order(&spec, &state), ["first", "second", "third", "fourth"], "the section switched on");
    state.folds.insert(0, Fold::Folded);
    assert_eq!(
        order(&spec, &state),
        ["first", "second", "third", "fourth"],
        "the rows at the top have no title and never fold"
    );
}
