//! GENERATED PARTS PUT INTO ANOTHER DOCUMENT WITH THE VARIABLES THEY READ: a source holds a chain of parameters
//! `p0`..`p5`, each reading only those before it, and two parts, each a datum plane whose offset and turn read any of
//! them; the host already holds any of those names and of the numbered ones (`p1_2`), formulas among them. After
//! every graft the plane comes to the numbers it has in its source, the host's own parameters and their numbers are as
//! they stood, no name is given twice, and exactly the parameters the part reads - through any chain - came with it.
//! A graft undone leaves the host as it stood; a part taken out and put in again comes to the same numbers. Beside
//! them, named by hand: a value of a part left behind, and a name nobody gives.

use std::collections::BTreeSet;

use proptest::prelude::*;
use proptest::test_runner::TestCaseError;
use qymcad_doc::{
    BasePlane, ComponentKind, ComponentRec, DatumNumber, DatumValue, Edit, FeatureKind, Graft, Grounding, History, Id,
    Name, NameTable, Node, NodePlace, NodeState, OffsetBase, Origin, ParamRec, PlaneDef, PlaneOffset, PlaneRec,
    PlaneTilt, Refusal, Value, ValueKey, Visibility, clone_subtree, evaluate, graft, name_value,
};
use qymcad_math::Placement;
use qymcad_value::{Formula, Ident};

use crate::strategies::{Draft, Term, Wide, change, config, draft, empty_history, param_name};

/// How many parameters the source holds.
const CHAIN: usize = 6;

/// The formulas of the datum plane of a part.
#[derive(Clone, Copy, Debug)]
struct PlaneDrafts {
    offset: Draft,
    turn: Draft,
}

impl PlaneDrafts {
    /// The two values as a plane holds them.
    fn values(self) -> PlaneValues {
        PlaneValues { offset: Value::formula(self.offset.formula()), turn: Value::formula(self.turn.formula()) }
    }
}

/// The offset and the turn of the datum plane of a part.
struct PlaneValues {
    offset: Value,
    turn: Value,
}

/// A source of two parts and the names its host holds before.
#[derive(Clone, Debug)]
struct Case {
    chain: Vec<Draft>,
    parts: Vec<PlaneDrafts>,
    taken: Vec<Ident>,
}

/// Every name the source gives, and each of them numbered as a graft numbers it first.
fn pool() -> Vec<Ident> {
    let numbered = |k: usize| Ident::new(&format!("{}_2", param_name(k).as_str())).unwrap();
    (0..CHAIN).map(param_name).chain((0..CHAIN).map(numbered)).collect()
}

fn case() -> impl Strategy<Value = Case> {
    let number = (-100.0..100.0_f64).prop_map(|number| Draft { first: Term::Number(number), rest: None });
    let chain = (number, draft(1), draft(2), draft(3), draft(4), draft(5))
        .prop_map(|parts| vec![parts.0, parts.1, parts.2, parts.3, parts.4, parts.5]);
    let plane = (draft(CHAIN), draft(CHAIN)).prop_map(|parts| PlaneDrafts { offset: parts.0, turn: parts.1 });
    let taken = proptest::sample::subsequence(pool(), 0..=2 * CHAIN);
    (chain, proptest::collection::vec(plane, 2), taken).prop_map(|parts| Case {
        chain: parts.0,
        parts: parts.1,
        taken: parts.2,
    })
}

/// A parameter written into a document.
fn param(edit: &mut Edit<'_>, name: Ident, value: Value) -> Result<(), Refusal> {
    let id = edit.new_id::<ParamRec>();
    let _param = edit.params().insert(ParamRec { id, name, value, comment: String::new() })?;
    Ok(())
}

/// A part of one datum plane, where it stands in a document.
#[derive(Clone, Copy, Debug)]
struct Placed {
    component: Id<ComponentRec>,
    plane: Id<PlaneRec>,
    node: Id<Node>,
}

/// A part under the root holding one datum plane by `values`.
fn part(edit: &mut Edit<'_>, order: u32, values: PlaneValues) -> Result<Placed, Refusal> {
    let root = edit.view().root();
    let id = edit.new_id::<ComponentRec>();
    let component = edit.components().insert(ComponentRec {
        id,
        name: Name::Given(format!("Part {order}")),
        kind: ComponentKind::Part,
        parent: Some(root),
        order,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    })?;
    let id = edit.new_id::<PlaneRec>();
    let plane = edit.planes().insert(PlaneRec {
        id,
        name: Name::Given("Datum".to_owned()),
        def: PlaneDef::Offset(Box::new(PlaneOffset {
            from: OffsetBase::World(BasePlane::Xy),
            offset: values.offset,
            shift: qymcad_doc::PlaneShift { x: values.turn.clone(), y: Value::literal(0.0) },
            tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
            body: qymcad_doc::DatumBody::OfPart,
        })),
        turn: values.turn,
    })?;
    let node = edit.new_id::<Node>();
    let record = Node {
        id: node,
        name: Name::Given("Datum".to_owned()),
        kind: FeatureKind::Plane(plane),
        part: component,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    let _placed = edit.timeline().insert(record, NodePlace::AtBar)?;
    Ok(Placed { component, plane, node })
}

/// The source of a case: its document and its parts.
struct Source {
    history: History,
    parts: Vec<Placed>,
}

fn source_of(case: &Case) -> Source {
    let mut history = empty_history();
    let made = change(&mut history, |edit| {
        for (k, one) in case.chain.iter().enumerate() {
            param(edit, param_name(k), Value::formula(one.formula()))?;
        }
        (0..).zip(&case.parts).map(|(order, drafts)| part(edit, order, drafts.values())).collect::<Result<Vec<_>, _>>()
    });
    Source { parts: made.unwrap().applied, history }
}

/// A host holding `taken`: the first name a number, every other a formula over the first.
fn host_of(taken: &[Ident]) -> History {
    let mut history = empty_history();
    if let Some((first, rest)) = taken.split_first() {
        let _made = change(&mut history, |edit| {
            param(edit, first.clone(), Value::literal(7.0))?;
            for (k, name) in rest.iter().enumerate() {
                let formula = Formula::parse(&format!("{} + {k}", first.as_str())).unwrap();
                param(edit, name.clone(), Value::formula(formula))?;
            }
            Ok(())
        })
        .unwrap();
    }
    history
}

/// What the datum plane of a part comes to; `None` for a value with no number.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Numbers {
    offset: Option<f64>,
    /// Reads what the turn reads.
    shift: Option<f64>,
    turn: Option<f64>,
}

fn numbers(history: &History, plane: Id<PlaneRec>) -> Numbers {
    let evaluation = evaluate(&history.head().doc, &Wide);
    let number = |field| evaluation.number(&ValueKey::Datum(DatumValue::Plane { datum: plane, field })).ok();
    Numbers { offset: number(DatumNumber::Offset), shift: number(DatumNumber::ShiftX), turn: number(DatumNumber::Turn) }
}

/// The parameters of a document, and what each comes to.
#[derive(Clone, Debug, PartialEq)]
struct Table {
    params: Vec<ParamRec>,
    numbers: Vec<Option<f64>>,
}

/// The parameters `ids` names in the order they stand; all of them for `None`.
fn table(history: &History, ids: Option<&BTreeSet<Id<ParamRec>>>) -> Table {
    let evaluation = evaluate(&history.head().doc, &Wide);
    let view = history.head().view();
    let params: Vec<ParamRec> =
        view.params().iter().filter(|param| ids.is_none_or(|ids| ids.contains(&param.id))).cloned().collect();
    let numbers = params.iter().map(|param| evaluation.number(&ValueKey::Param(param.id)).ok()).collect();
    Table { params, numbers }
}

/// The places of the chain a formula names.
fn named(one: Draft) -> impl Iterator<Item = usize> {
    [Some(one.first), one.rest.map(|rest| rest.term)].into_iter().flatten().filter_map(|term| match term {
        Term::Name(place) => Some(place),
        Term::Number(_) => None,
    })
}

/// THE TEST'S OWN READING of what a part reads: the places its formulas name and those these read in turn.
fn read_by(drafts: PlaneDrafts, chain: &[Draft]) -> BTreeSet<usize> {
    let mut waiting: Vec<usize> = named(drafts.offset).chain(named(drafts.turn)).collect();
    let mut read = BTreeSet::new();
    while let Some(place) = waiting.pop() {
        if read.insert(place) {
            waiting.extend(named(chain[place]));
        }
    }
    read
}

/// A piece to put in, where it stands in its source, and what is to hold of it once it is in.
struct Put<'a> {
    piece: &'a Graft,
    from: Placed,
    numbers: Numbers,
    reads: &'a BTreeSet<usize>,
}

/// THE PIECE PUT INTO `host` AND ALL THAT IS TO HOLD CHECKED; answers where it stands there.
fn put_in(host: &mut History, put: &Put<'_>) -> Result<Placed, TestCaseError> {
    let before = table(host, None);
    let own: BTreeSet<Id<ParamRec>> = before.params.iter().map(|param| param.id).collect();
    let root = host.head().view().root();
    let grafted = change(host, |edit| graft(edit, put.piece.clone(), root, Origin::OtherDocument)).unwrap().applied;
    let placed = Placed {
        component: grafted.moved.get(put.from.component),
        plane: grafted.moved.get(put.from.plane),
        node: grafted.moved.get(put.from.node),
    };
    prop_assert_eq!(placed.component, grafted.root);
    prop_assert!(host.head().doc.audit().is_empty(), "{:?}", host.head().doc.audit());
    prop_assert_eq!(numbers(host, placed.plane), put.numbers, "the plane put in");
    prop_assert_eq!(table(host, Some(&own)), before, "the parameters of the host");
    let after = table(host, None).params;
    let names: BTreeSet<&str> = after.iter().map(|param| param.name.as_str()).collect();
    prop_assert_eq!(names.len(), after.len(), "a name given twice: {:?}", after);
    // `p3_2` came for `p3`: a name is numbered after the one it had
    let mut came: Vec<&str> = after
        .iter()
        .filter(|param| !own.contains(&param.id))
        .map(|param| param.name.as_str().split('_').next().unwrap_or_default())
        .collect();
    came.sort_unstable();
    let wanted: Vec<Ident> = put.reads.iter().map(|place| param_name(*place)).collect();
    prop_assert_eq!(came, wanted.iter().map(Ident::as_str).collect::<Vec<_>>(), "the parameters that came");
    Ok(placed)
}

proptest! {
    #![proptest_config(config(96))]

    #[test]
    fn a_part_put_into_another_document_comes_to_its_own_numbers_and_leaves_those_of_the_host(case in case()) {
        let source = source_of(&case);
        let mut host = host_of(&case.taken);
        for (from, drafts) in source.parts.iter().zip(&case.parts) {
            let head = source.history.head();
            let piece = clone_subtree(&head.view(), from.component, &NameTable::EMPTY, &head.evaluation).unwrap();
            let reads = read_by(*drafts, &case.chain);
            let put = Put { piece: &piece, from: *from, numbers: numbers(&source.history, from.plane), reads: &reads };
            let before = host.head().key;
            let placed = put_in(&mut host, &put)?;
            let after = host.head().key;
            let _undone = host.undo();
            prop_assert_eq!(host.head().key, before, "the graft undone");
            let _redone = host.redo();
            prop_assert_eq!(host.head().key, after, "the graft redone");
            // taken out as the delete of a part takes it, the variables it brought staying in the table
            let _taken_out = change(&mut host, |edit| {
                let _node = edit.timeline().remove(placed.node);
                let _plane = edit.planes().remove(placed.plane);
                edit.components().remove(placed.component).map(drop)
            })
            .unwrap();
            let _again = put_in(&mut host, &put)?;
        }
    }
}

/// A formula written as a person types it.
fn typed(text: &str) -> Value {
    Value::formula(Formula::parse(text).unwrap())
}

/// What the turn of the plane of a part left behind holds under the name `w`, and what it comes to as a plain number.
struct LeftBehind {
    turn: &'static str,
    reads: f64,
}

/// THE NAMED VALUE OF A PART LEFT BEHIND goes with the part that reads it as a number that reads the same: an angle
/// typed with its unit, by a formula or plainly. A parameter measures nothing and refuses the unit.
#[test]
fn a_part_reading_a_named_angle_of_another_part_comes_to_its_number_in_another_document() {
    for row in [
        LeftBehind { turn: "30 deg", reads: 30.0 },
        LeftBehind { turn: "15 deg + a", reads: 20.0 },
        LeftBehind { turn: "45", reads: 45.0 },
    ] {
        let mut history = empty_history();
        let reader = change(&mut history, |edit| {
            param(edit, Ident::new("a").unwrap(), Value::literal(5.0))?;
            let left = part(edit, 0, PlaneValues { offset: Value::literal(0.0), turn: typed(row.turn) })?;
            let named = ValueKey::Datum(DatumValue::Plane { datum: left.plane, field: DatumNumber::Turn });
            let _named = name_value(edit, named, Ident::new("w").unwrap())?;
            part(edit, 1, PlaneValues { offset: typed("w / 2"), turn: Value::literal(0.0) })
        })
        .unwrap()
        .applied;
        let there = numbers(&history, reader.plane);
        assert_eq!(there.offset, Some(row.reads / 2.0), "GUARD: {}: the source", row.turn);
        let head = history.head();
        let piece = clone_subtree(&head.view(), reader.component, &NameTable::EMPTY, &head.evaluation).unwrap();
        let mut host = host_of(&[]);
        let root = host.head().view().root();
        let grafted =
            change(&mut host, |edit| graft(edit, piece.clone(), root, Origin::OtherDocument)).unwrap().applied;
        assert_eq!(numbers(&host, grafted.moved.get(reader.plane)), there, "{}", row.turn);
        assert!(host.head().doc.audit().is_empty(), "{:?}", host.head().doc.audit());
    }
}

/// A NAME ITS OWN DOCUMENT GIVES TO NOTHING IS NOT READ AS THE ONE STANDING IN THE HOST: the plane that came to no
/// number comes to none there, and not to one made of a variable it never read.
#[test]
fn a_name_the_source_does_not_know_is_not_the_name_of_the_host() {
    let mut history = empty_history();
    let made = change(&mut history, |edit| {
        part(edit, 0, PlaneValues { offset: typed("ghost + 1"), turn: Value::literal(3.0) })
    });
    let reader = made.unwrap().applied;
    let head = history.head();
    let piece = clone_subtree(&head.view(), reader.component, &NameTable::EMPTY, &head.evaluation).unwrap();
    let mut host = host_of(&[Ident::new("ghost").unwrap()]);
    let root = host.head().view().root();
    let grafted = change(&mut host, |edit| graft(edit, piece.clone(), root, Origin::OtherDocument)).unwrap().applied;
    let there = numbers(&host, grafted.moved.get(reader.plane));
    assert_eq!(there, Numbers { offset: None, shift: Some(3.0), turn: Some(3.0) });
    assert_eq!(table(&host, None).params.len(), 1, "a variable of no number was put in");
}
