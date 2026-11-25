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

/// What a tool with one field at its slot `edges` holds: nothing, a pick in the slot, or a record reopened.
#[derive(Clone, Copy, Debug)]
enum Holding {
    Nothing,
    APick,
    Reopened,
}

/// A FIELD AT ITS SLOT IS IN THE ROUND ONLY ONCE IT IS DRAWN: with nothing picked it waits for its slot, as the box
/// draws it, so Tab gives it no keyboard; a pick in the slot, or a record reopened, draws it and Tab reaches it.
///
/// Reported behaviour: Tab in a fillet with no edge picked gives the keyboard to its radius, which is not drawn, and
/// the tool stays in hand through every Esc.
#[test]
fn a_field_at_its_slot_is_reached_by_tab_only_once_its_slot_holds_a_pick_or_its_record_is_reopened() {
    let edges = qymcad_tool::SlotKey::new("edges").expect("a slot key");
    let mut spec = spec();
    spec.layout.sections.clear();
    spec.fields = vec![FieldSpec { anchor: FieldAnchor::AtSlot(edges.clone()), ..field("radius") }];
    let node = qymcad_doc::IdAlloc::past(7, None).fresh();
    let body = qymcad_doc::BodyRef { node, slot: qymcad_doc::BodySlot::OWN };
    let mut wrong = Vec::new();
    for holding in [Holding::Nothing, Holding::APick, Holding::Reopened] {
        let mut state = ToolState::empty();
        match holding {
            Holding::Nothing => {}
            Holding::APick => {
                let pick = qymcad_select::Picked::whole(qymcad_doc::ItemRef::Body(body));
                state.slots.insert(edges.clone(), qymcad_tool::SlotFill::of(vec![qymcad_tool::SlotValue::Item(pick)]));
            }
            Holding::Reopened => state.editing = qymcad_tool::Editing::Node(node),
        }
        let want: &[&str] = match holding {
            Holding::Nothing => &[],
            Holding::APick | Holding::Reopened => &["radius"],
        };
        let got = order(&spec, &state);
        if got != want {
            wrong.push(format!("{holding:?}: the round is {got:?}, not {want:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
