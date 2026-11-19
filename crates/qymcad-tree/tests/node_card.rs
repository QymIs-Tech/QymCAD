//! The card of an operation: the word of its kind, its name, what it is built on and what depends on it, and its
//! numbers under the keys the released card wrote, each with its formula, its number and the name it drives by.

use qymcad_doc::{
    AutoName, BodyRef, BodySlot, Cardinality, Combine, ComponentKind, ComponentRec, DocView, Document, Edit,
    FeatureField, FeatureKind, FeatureValue, Grounding, History, Id, IdAlloc, Name, NameKind, Node, NodePlace,
    NodeState, OpName, PrimitiveFeature, PrimitiveShape, Refusal, Settle, ShellFeature, ShellSide, SpecSource,
    TopoQuery, TopoRef, UndoCap, Value, ValueInput, ValueKey, Visibility, name_value, set_value,
};
use qymcad_math::Placement;
use qymcad_phrase::{Arg, DisplayName, Phrase, key};
use qymcad_rebuild::Derived;
use qymcad_tree::{Building, Editing, Facts, NodeCard, TreeInput, node_card};
use qymcad_value::{Formula, Ident, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// A settle that takes any real number: the contract here is the card's, not the operations'.
struct Plain;

impl SpecSource for Plain {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-1.0e12..=1.0e12).expect("a range"),
            number: NumberKind::Real,
            zero: ZeroRule::Takes,
        }
    }
}

impl Settle for Plain {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// A document of a root assembly holding one part.
struct Start {
    history: History,
    part: Id<ComponentRec>,
}

fn run<A>(history: &mut History, body: &mut dyn FnMut(&mut Edit<'_>) -> Result<A, Refusal>) -> A {
    let name = OpName::new(Phrase::new(key!("op-test")).with("step", Arg::Text(String::from("card"))));
    history.run(name, &Plain, body).expect("the step commits").applied
}

fn start() -> Start {
    let mut ids = IdAlloc::past(1, None);
    let root = ComponentRec {
        id: ids.fresh(),
        name: Name::Auto(AutoName { kind: NameKind::Assembly, ordinal: 1 }),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
    };
    let root_id = root.id;
    let mut history = History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &Plain);
    let part = run(&mut history, &mut |edit| {
        let made = ComponentRec {
            id: edit.new_id(),
            name: Name::Auto(AutoName { kind: NameKind::Part, ordinal: 1 }),
            kind: ComponentKind::Part,
            parent: Some(root_id),
            order: 0,
            placement: Placement::IDENTITY,
            visibility: Visibility::Shown,
            grounding: Grounding::Free,
        };
        edit.components().insert(made)
    });
    Start { history, part }
}

fn node(start: &mut Start, kind: &FeatureKind, name: &Name) -> Id<Node> {
    let part = start.part;
    run(&mut start.history, &mut |edit| {
        let made = Node { id: edit.new_id(), name: name.clone(), kind: kind.clone(), part, state: NodeState::Active };
        edit.timeline().insert(made, NodePlace::AtBar)
    })
}

fn made() -> Name {
    Name::Auto(AutoName { kind: NameKind::Operation, ordinal: 1 })
}

fn block(start: &mut Start) -> Id<Node> {
    let shape =
        PrimitiveShape::Box { width: Value::literal(20.0), depth: Value::literal(10.5), height: Value::literal(5.0) };
    node(
        start,
        &FeatureKind::Primitive(PrimitiveFeature { shape, placement: Placement::IDENTITY, combine: Combine::NewBody }),
        &made(),
    )
}

fn shell(start: &mut Start, of: Id<Node>, name: &Name) -> Id<Node> {
    let source = BodyRef { node: of, slot: BodySlot { index: 0 } };
    let open = TopoRef { query: TopoQuery::Picks(Vec::new()), expect: Cardinality::Any };
    node(
        start,
        &FeatureKind::Shell(ShellFeature { source, open, thickness: Value::literal(1.25), side: ShellSide::Inward }),
        name,
    )
}

/// The card of `node` as the document of `start` holds it, with no body built.
fn card(start: &Start, node: Id<Node>) -> Option<NodeCard> {
    let head = start.history.head();
    let facts = Facts::default();
    let input = TreeInput { doc: head.view(), numbers: &head.evaluation, facts: &facts, context: start.part };
    node_card(&input, &Derived::default(), node)
}

/// A made name of the word of a kind.
fn word(key: qymcad_phrase::Key) -> DisplayName {
    DisplayName::Made(Phrase::new(key))
}

/// THE CARD OF A SHELL OF A BLOCK: headed by the word of its kind and called by it, built on the block, with its
/// thickness under the key `thickness`; the block's card lists the shell as depending on it and its three sizes.
#[test]
fn an_operation_card_says_its_kind_name_lineage_and_numbers() {
    let mut start = start();
    let box_node = block(&mut start);
    let shell_node = shell(&mut start, box_node, &made());
    let shell_card = card(&start, shell_node).expect("the shell has a card");
    assert_eq!(shell_card.kind, key!("feat-name-shell"));
    assert_eq!(shell_card.name, word(key!("feat-name-shell")));
    assert_eq!(shell_card.built_on, vec![word(key!("feat-name-box"))]);
    assert!(shell_card.dependents.is_empty(), "nothing stands on the shell: {:?}", shell_card.dependents);
    assert_eq!((shell_card.building, shell_card.editing), (Building::Built, Editing::Command));
    let labels: Vec<&str> = shell_card.numbers.iter().map(|n| n.label).collect();
    assert_eq!(labels, ["thickness"]);
    let thickness = &shell_card.numbers[0];
    assert_eq!(
        thickness.key,
        Some(ValueKey::Feature(FeatureValue { node: shell_node, field: FeatureField::Thickness }))
    );
    assert_eq!(
        (thickness.typed.as_deref(), thickness.number.clone(), thickness.driver.as_ref()),
        (None, Some(Ok(1.25)), None)
    );
    let box_card = card(&start, box_node).expect("the block has a card");
    assert_eq!(box_card.dependents, vec![word(key!("feat-name-shell"))]);
    let labels: Vec<&str> = box_card.numbers.iter().map(|n| n.label).collect();
    let sizes: Vec<Option<f64>> = box_card.numbers.iter().map(|n| n.number.clone().and_then(Result::ok)).collect();
    assert_eq!(labels, ["dx", "dy", "dz"]);
    assert_eq!(sizes, [Some(20.0), Some(10.5), Some(5.0)]);
}

/// A FORMULA AND A DRIVER NAME ARE ON THE CARD: the width named `w`, the depth typed `w/2` - the card lists the name
/// beside the width and the formula with what it comes to beside the depth.
#[test]
fn a_formula_and_a_driver_name_are_on_the_card() {
    let mut start = start();
    let box_node = block(&mut start);
    let width = ValueKey::Feature(FeatureValue { node: box_node, field: FeatureField::Width });
    let depth = ValueKey::Feature(FeatureValue { node: box_node, field: FeatureField::Depth });
    run(&mut start.history, &mut |edit| name_value(edit, width.clone(), Ident::new("w").expect("a name")).map(drop));
    let half = ValueInput::Formula(Formula::parse("w/2").expect("a formula"));
    run(&mut start.history, &mut |edit| set_value(edit, depth.clone(), &half, &Plain).map(drop));
    let card = card(&start, box_node).expect("the block has a card");
    assert_eq!(card.numbers[0].driver.as_ref().map(Ident::as_str), Some("w"));
    assert_eq!(card.numbers[1].typed.as_deref(), Some("w/2"));
    assert_eq!(card.numbers[1].number, Some(Ok(10.0)));
}

/// A NAME THE PERSON GAVE IS THE NAME ON THE CARD, under the word of the kind.
#[test]
fn a_given_name_is_on_the_card() {
    let mut start = start();
    let box_node = block(&mut start);
    let shell_node = shell(&mut start, box_node, &Name::Given(String::from("Walls")));
    let card = card(&start, shell_node).expect("the shell has a card");
    assert_eq!(card.kind, key!("feat-name-shell"));
    assert_eq!(card.name, DisplayName::Given(String::from("Walls")));
    let box_card = card_of_block(&start, box_node);
    assert_eq!(box_card.dependents, vec![DisplayName::Given(String::from("Walls"))]);
}

/// The card of the block.
fn card_of_block(start: &Start, node: Id<Node>) -> NodeCard {
    card(start, node).expect("the block has a card")
}
