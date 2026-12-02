//! The value doors over every kind of value a document holds.
//!
//! A generated document holds one record of each kind that carries values. The walk over every value
//! ([`value_keys`]) must reach every [`ValueKey`] variant, and every key it reaches must be addressable by the field's
//! check. Then one representative key of each variant goes through the same matrix of a person's actions, each through
//! its door inside a history step: a literal, a formula over a parameter, a name, a rename of the parameter, a circle
//! (directly and through another name), an out-of-range literal, and the parameter deleted.

use std::collections::BTreeSet;
use std::fmt::Debug;

use qymcad_doc::{
    ArrayDirection, AttachPoint, AxisDef, AxisRec, BasePlane, Combine, CompPatternField, CompPatternLayout,
    CompPatternRec, CompPatternValue, CompRow, CompRows, ComponentKind, ComponentRec, ConnectorAnchor, ConnectorFacing,
    ConnectorField, ConnectorLife, ConnectorRec, ConnectorValue, ConstraintKind, ConstraintRec, DatumNumber,
    DatumValue, DimLabel, DimMode, Dimension, DimensionValue, DistanceAxis, DocView, Document, Edit, EntityUse,
    FeatureField, FeatureKind, FeatureValue, FrameShift, Grounding, History, Id, IdAlloc, JointHold, JointKind,
    JointRec, JointScope, JointSide, JointSlot, JointSlots, JointValue, LabelAlong, LabelStand, Name, NameHolder,
    NameValue, Node, NodePlace, NodeState, OffsetBase, OpName, ParamRec, PlaneDef, PlaneOffset, PlaneRec, PlaneTilt,
    PointDef, PointRec, PrimitiveFeature, PrimitiveShape, Refusal, RefusalCode, RelationKind, RelationRec,
    RelationSense, RelationSlot, Renamed, SecondaryAxis, Settle, SketchFrame, SketchItem, SketchItemValue, SketchPlane,
    SketchPointRec, SketchRec, SlotLimits, SlotRec, SlotRole, SpecSource, Store, StoreEdit, Stored, TextRec, UndoCap,
    Value, ValueChange, ValueFault, ValueInput, ValueKey, ValueRefusal, Visibility, XyzValues, add_param, check_value,
    check_values, clear_value, drivers, evaluate, name_value, remove_param, rename, set_value, unname, value_keys,
};
use qymcad_math::{Angle, Placement, Point2, Unit3, Vec3, tol};
use qymcad_phrase::{Phrase, key};
use qymcad_value::{ExprError, Formula, Ident, LimitError, Range, Rename, ValueSpec};

#[path = "values/made.rs"]
mod made;

use made::{Made, Representative, generated};

#[path = "common/wide.rs"]
mod wide;

use wide::{LIMIT, Wide};

/// The settle step of a run: nothing to materialise in these documents.
struct Calm;

impl SpecSource for Calm {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        Wide.spec(view, key)
    }
}

impl Settle for Calm {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// Runs one door as one history step; what the door returned.
fn change<T>(history: &mut History, mut step: impl FnMut(&mut Edit<'_>) -> Result<T, Refusal>) -> Result<T, Refusal> {
    history.run(OpName::new(Phrase::new(key!("op-test"))), &Calm, &mut step).map(|ran| ran.applied)
}

/// A history over a document holding its root assembly only.
fn empty_history() -> History {
    let root = ComponentRec {
        id: IdAlloc::past(1, None).fresh(),
        name: Name::Given("Top".to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &Calm)
}

fn ident(text: &str) -> Ident {
    Ident::new(text).expect("a name")
}

fn formula(text: &str) -> ValueInput {
    ValueInput::Formula(Formula::parse(text).expect("a formula"))
}

fn literal(number: f64) -> Value {
    Value::literal(number)
}

fn xyz(along: Vec3) -> XyzValues {
    XyzValues { x: literal(along.x), y: literal(along.y), z: literal(along.z) }
}

/// The name of a key's variant; exhaustive, so a new variant fails to compile here until the matrix covers it.
fn variant(key: &ValueKey) -> &'static str {
    match key {
        ValueKey::Param(_) => "param",
        ValueKey::Dimension(_) => "dimension",
        ValueKey::Feature(_) => "feature",
        ValueKey::Datum(_) => "datum",
        ValueKey::Joint(_) => "joint",
        ValueKey::Connector(_) => "connector",
        ValueKey::Relation(_) => "relation",
        ValueKey::SketchItem(_) => "sketch item",
        ValueKey::CompPattern(_) => "pattern of components",
    }
}

const EVERY_VARIANT: [&str; 9] = [
    "param",
    "dimension",
    "feature",
    "datum",
    "joint",
    "connector",
    "relation",
    "sketch item",
    "pattern of components",
];

/// The formula text stored under `key`, if it is a formula.
fn text_of(view: DocView<'_>, key: &ValueKey) -> Option<String> {
    value_keys(&view).find(|keyed| keyed.key == *key).and_then(|keyed| match keyed.value.input() {
        ValueInput::Formula(formula) => Some(formula.text().to_owned()),
        ValueInput::Literal(_) => None,
    })
}

/// The formula text the head revision stores under `key`.
fn head_text(history: &History, key: &ValueKey) -> Option<String> {
    text_of(history.head().view(), key)
}

/// The number the head revision gives `key`.
fn number_of(history: &History, key: &ValueKey) -> Result<f64, ValueFault> {
    evaluate(&history.head().doc, &Wide).number(key)
}

fn assert_number<E: Debug>(got: Result<f64, E>, want: f64, what: &str) {
    let got = got.unwrap_or_else(|why| panic!("{what}: no number, {why:?}"));
    assert!((got - want).abs() <= tol::VALUE, "{what}: {got} where {want} was wanted");
}

fn assert_refused<T: Debug>(got: Result<T, Refusal>, want: &ValueRefusal, what: &str) {
    match got {
        Err(Refusal { cause: RefusalCode::Value(why), .. }) => assert_eq!(&why, want, "{what}"),
        other => panic!("{what}: {other:?} where {want:?} was wanted"),
    }
}

/// The refusal of a number outside the limits under `key`: a sketch dimension says it in the words of its kind.
fn limit_refusal(history: &History, key: &ValueKey, limit: LimitError) -> ValueRefusal {
    let ValueKey::Dimension(dimension) = key else { return ValueRefusal::Limit(limit) };
    let view = history.head().view();
    let kind = view
        .sketch(dimension.sketch)
        .and_then(|sketch| sketch.constraints.get(dimension.constraint))
        .and_then(|constraint| constraint.kind.dimension_kind())
        .expect("the dimension of the key");
    ValueRefusal::DimensionLimit { kind, limit }
}

/// The first key of the representatives that `pick` accepts.
fn find_key<T>(made: &Made, pick: &dyn Fn(&ValueKey) -> Option<T>) -> T {
    made.representatives.iter().find_map(|row| pick(&row.key)).expect("a representative of that kind")
}

#[test]
fn the_walk_reaches_every_value_key_variant_and_every_key_is_addressable() {
    let generated = generated();
    let view = generated.history.head().view();
    let mut seen = BTreeSet::new();
    for keyed in value_keys(&view) {
        seen.insert(variant(&keyed.key));
        let checked = check_value(&view, &keyed.key, &ValueInput::Literal(1.0), &Wide);
        assert_number(checked, 1.0, "a walked key");
    }
    assert_eq!(seen, EVERY_VARIANT.into_iter().collect::<BTreeSet<_>>());
}

#[test]
fn every_value_has_a_number_or_a_fault_and_never_both() {
    let generated = generated();
    let view = generated.history.head().view();
    let evaluation = evaluate(view.doc(), &Wide);
    let keys: BTreeSet<ValueKey> = value_keys(&view).map(|keyed| keyed.key).collect();
    let numbered: BTreeSet<ValueKey> = evaluation.values().keys().cloned().collect();
    let faulty: BTreeSet<ValueKey> = evaluation.faults().keys().cloned().collect();
    assert!(numbered.is_disjoint(&faulty));
    assert_eq!(numbered.union(&faulty).cloned().collect::<BTreeSet<_>>(), keys);
    assert!(faulty.is_empty(), "the generated document has faults: {:?}", evaluation.faults());
}

#[test]
fn every_value_key_variant_goes_through_the_whole_matrix() {
    let what_runs: Vec<Representative> = generated().made.representatives;
    let covered: BTreeSet<&str> = what_runs.iter().map(|row| variant(&row.key)).collect();
    assert_eq!(covered, EVERY_VARIANT.into_iter().collect::<BTreeSet<_>>());
    for row in &what_runs {
        let mut fresh = generated();
        run_matrix(&mut fresh.history, fresh.made.p, row);
    }
}

/// The matrix of one key: literal, formula over `p`, name it, rename `p`, circles, out of range, `p` deleted.
fn run_matrix(history: &mut History, p: Id<ParamRec>, row: &Representative) {
    let what = row.what;
    let key = &row.key;

    // a literal lands and the evaluation gives it
    let set = change(history, |edit| set_value(edit, key.clone(), &ValueInput::Literal(7.0), &Wide));
    assert_number(set.map(|set| set.number), 7.0, what);
    assert_number(number_of(history, key), 7.0, what);

    // a formula over a parameter: the door and the evaluation give the same number
    let set = change(history, |edit| set_value(edit, key.clone(), &formula("p + 1"), &Wide));
    assert_number(set.map(|set| set.number), 5.0, what);
    assert_number(number_of(history, key), 5.0, what);

    // the value is named; a parameter is named already, so naming it renames it
    let named = change(history, |edit| name_value(edit, key.clone(), ident("held"))).expect(what);
    let want = match key {
        ValueKey::Param(_) => NameValue::Renamed(Renamed { formulas_rewritten: 0 }),
        ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Joint(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::SketchItem(_)
        | ValueKey::CompPattern(_) => NameValue::Named,
    };
    assert_eq!(named, want, "{what}");
    {
        let view = history.head().view();
        let rows = drivers(&view, &evaluate(view.doc(), &Wide), &Wide);
        let driver = rows.iter().find(|driver| driver.name == ident("held")).expect(what);
        assert_eq!(driver.key, *key, "{what}");
        assert_number(driver.value.clone(), 5.0, what);
    }

    // the parameter is renamed: the formula follows, the number stays (V20: a typed result, not a silent success)
    let renamed = change(history, |edit| rename(edit, &Rename { from: ident("p"), to: ident("q") })).expect(what);
    assert_eq!(renamed, Renamed { formulas_rewritten: 1 }, "{what}");
    assert_eq!(head_text(history, key).as_deref(), Some("q + 1"), "{what}");
    assert_number(number_of(history, key), 5.0, what);

    // #295: a formula reading its own name is refused with the chain, and nothing is written
    let circle = change(history, |edit| set_value(edit, key.clone(), &formula("held + 1"), &Wide));
    assert_refused(circle, &ValueRefusal::Circle { chain: vec![ident("held"), ident("held")] }, what);
    assert_eq!(head_text(history, key).as_deref(), Some("q + 1"), "{what}");

    // a circle through another name is refused with the whole chain
    let _twice = change(history, |edit| add_param(edit, ident("twice"), formula("held * 2"), &Wide)).expect(what);
    let circle = change(history, |edit| set_value(edit, key.clone(), &formula("twice + 1"), &Wide));
    let chain = vec![ident("held"), ident("twice"), ident("held")];
    assert_refused(circle, &ValueRefusal::Circle { chain }, what);

    // V5, #301: a number outside the spec is refused at the door, the stored formula stays
    let far = change(history, |edit| set_value(edit, key.clone(), &ValueInput::Literal(1.0e9), &Wide));
    assert_refused(
        far,
        &limit_refusal(history, key, LimitError::Above(Range::new(-LIMIT..=LIMIT).expect("a range"))),
        what,
    );
    // V1, V2: a literal that is not a number never reaches a record
    let nan = change(history, |edit| set_value(edit, key.clone(), &ValueInput::Literal(f64::NAN), &Wide));
    assert_refused(nan, &limit_refusal(history, key, LimitError::NotFinite), what);
    assert_eq!(head_text(history, key).as_deref(), Some("q + 1"), "{what}");

    // V4: the parameter is deleted; the value keeps its formula and its fault is listed, no stored number stands in
    change(history, |edit| remove_param(edit, p)).expect(what);
    let unknown = ValueFault::Expr(ExprError::UnknownName { name: ident("q") });
    assert_eq!(number_of(history, key), Err(unknown), "{what}");
    assert_eq!(head_text(history, key).as_deref(), Some("q + 1"), "{what}");
}

#[test]
fn an_empty_slot_is_filled_by_the_write_door() {
    let mut generated = generated();
    let joint = find_key(&generated.made, &|key| match key {
        ValueKey::Joint(at) => Some(at.joint),
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::SketchItem(_)
        | ValueKey::CompPattern(_) => None,
    });
    let key = ValueKey::Joint(JointValue { joint, slot: JointSlot::Second, role: SlotRole::LimitMax });
    let history = &mut generated.history;
    assert!(value_keys(&history.head().view()).all(|keyed| keyed.key != key), "the slot starts free");
    let set = change(history, |edit| set_value(edit, key.clone(), &formula("p * 3"), &Wide));
    assert_number(set.map(|set| set.number), 12.0, "a joint limit");
    assert_eq!(head_text(history, &key).as_deref(), Some("p * 3"));
}

#[test]
fn a_key_without_a_place_is_refused() {
    let mut generated = generated();
    let block = find_key(&generated.made, &|key| match key {
        ValueKey::Feature(at) => Some(at.node),
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Datum(_)
        | ValueKey::Joint(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::SketchItem(_)
        | ValueKey::CompPattern(_) => None,
    });
    let p = generated.made.p;
    let history = &mut generated.history;
    // a box has no thickness: a formula cannot be written for a field that does not exist
    let thickness = ValueKey::Feature(FeatureValue { node: block, field: FeatureField::Thickness });
    let refused = change(history, |edit| set_value(edit, thickness.clone(), &ValueInput::Literal(1.0), &Wide));
    assert_refused(refused, &ValueRefusal::NoSuchValue, "a field the kind does not have");
    // a removed parameter is gone for the field too
    change(history, |edit| remove_param(edit, p)).expect("removed");
    let gone = check_value(&history.head().view(), &ValueKey::Param(p), &ValueInput::Literal(1.0), &Wide);
    assert_refused(gone, &ValueRefusal::NoSuchValue, "a removed parameter");
}

#[test]
fn horizontal_and_vertical_distances_of_one_pair_take_two_names() {
    // #234: the identity of a dimension is its record, so the distances of one point pair are separate values
    let mut generated = generated();
    let history = &mut generated.history;
    let dims: Vec<ValueKey> = value_keys(&history.head().view())
        .map(|keyed| keyed.key)
        .filter(|key| matches!(key, ValueKey::Dimension(_)))
        .collect();
    assert_eq!(dims.len(), 3);
    for (index, key) in dims.iter().enumerate() {
        let name = ident(&format!("d{index}"));
        let named = change(history, |edit| name_value(edit, key.clone(), name.clone()));
        assert_eq!(named, Ok(NameValue::Named));
    }
    let view = history.head().view();
    let rows = drivers(&view, &evaluate(view.doc(), &Wide), &Wide);
    let named: BTreeSet<&ValueKey> = rows.iter().map(|row| &row.key).filter(|key| dims.contains(key)).collect();
    assert_eq!(named.len(), 3);
}

/// THE NAMES ARE KEPT IN THE ORDER THEY WERE GIVEN, as the released table of parameters listed them: three dimensions
/// named `zeta`, `alpha`, `mid` are listed so, a rename keeps its place, a name taken off leaves the others where they
/// stood, and the file carries the order.
#[test]
fn names_keep_the_order_they_were_given_in() {
    let mut generated = generated();
    let history = &mut generated.history;
    let dims: Vec<ValueKey> = value_keys(&history.head().view())
        .map(|keyed| keyed.key)
        .filter(|key| matches!(key, ValueKey::Dimension(_)))
        .collect();
    for (key, name) in dims.iter().zip(["zeta", "alpha", "mid"]) {
        let named = change(history, |edit| name_value(edit, key.clone(), ident(name)));
        assert_eq!(named, Ok(NameValue::Named), "{name}");
    }
    let order = |history: &History| -> Vec<String> {
        let view = history.head().view();
        view.names()
            .all()
            .filter(|named| dims.contains(named.key))
            .map(|named| named.name.as_str().to_owned())
            .collect()
    };
    assert_eq!(order(history), ["zeta", "alpha", "mid"], "the names are not in the order given");
    let _renamed =
        change(history, |edit| rename(edit, &Rename { from: ident("alpha"), to: ident("beta") })).expect("a rename");
    assert_eq!(order(history), ["zeta", "beta", "mid"], "a rename moved the name");
    change(history, |edit| unname(edit, &ident("zeta"))).expect("a name taken off");
    assert_eq!(order(history), ["beta", "mid"], "a name taken off moved the others");
    let file = qymcad_doc::to_file(
        history.head().view().doc(),
        &qymcad_doc::Producer { build: "QymCAD test build".to_owned() },
        history.ids(),
    );
    let loaded = qymcad_doc::from_file(file, &Wide).expect("the file read back");
    let read: Vec<&str> = loaded
        .document
        .view()
        .names()
        .all()
        .filter(|named| dims.contains(named.key))
        .map(|named| named.name.as_str())
        .collect();
    assert_eq!(read, ["beta", "mid"], "the file lost the order of the names");
}

/// The holder of a name that is a parameter of the document, as a taken name names it.
fn in_project() -> NameHolder {
    NameHolder::Value(Box::new(Phrase::new(key!("par-owner-project"))))
}

/// One row of the table of name refusals.
struct NameRow {
    why: &'static str,
    run: fn(&mut Edit<'_>) -> Result<(), Refusal>,
    want: ValueRefusal,
}

fn width_key(edit: &Edit<'_>) -> ValueKey {
    value_keys(&edit.view())
        .map(|keyed| keyed.key)
        .find(|key| matches!(key, ValueKey::Feature(at) if at.field == FeatureField::Width))
        .expect("the width of the box")
}

/// The width reads `late`, and `late` reads `wide` while nobody holds that name (as a document read from a file may):
/// naming the width `wide` would close `wide -> late -> wide`.
fn close_a_circle_by_naming(edit: &mut Edit<'_>) -> Result<(), Refusal> {
    let width = width_key(edit);
    let late = add_param(edit, ident("late"), ValueInput::Literal(1.0), &Wide)?;
    let _set = set_value(edit, width.clone(), &formula("late + 1"), &Wide)?;
    if let Some(param) = edit.params().get_mut(late) {
        param.value = Value::formula(Formula::parse("wide * 2").expect("a formula"));
    }
    name_value(edit, width, ident("wide")).map(drop)
}

#[test]
fn names_are_refused_by_one_rule() {
    let rows = [
        NameRow {
            why: "a name another value holds",
            run: |edit| {
                let width = width_key(edit);
                name_value(edit, width, ident("p")).map(drop)
            },
            want: ValueRefusal::NameTaken { name: ident("p"), holder: in_project() },
        },
        NameRow {
            why: "a rename onto a name another value holds",
            run: |edit| rename(edit, &Rename { from: ident("p"), to: ident("w") }).map(drop),
            want: ValueRefusal::NameTaken { name: ident("w"), holder: in_project() },
        },
        NameRow {
            why: "a rename of a name nobody holds",
            run: |edit| rename(edit, &Rename { from: ident("nobody"), to: ident("someone") }).map(drop),
            want: ValueRefusal::NoSuchValue,
        },
        NameRow {
            why: "a name taken off a parameter",
            run: |edit| unname(edit, &ident("p")),
            want: ValueRefusal::ParamKeepsName { name: ident("p") },
        },
        NameRow {
            why: "a parameter under a name another value holds",
            run: |edit| add_param(edit, ident("w"), ValueInput::Literal(1.0), &Wide).map(drop),
            want: ValueRefusal::NameTaken { name: ident("w"), holder: in_project() },
        },
        NameRow {
            why: "a name that closes a circle",
            run: close_a_circle_by_naming,
            want: ValueRefusal::Circle { chain: vec![ident("wide"), ident("late"), ident("wide")] },
        },
    ];
    for row in rows {
        let mut generated = generated();
        assert_refused(change(&mut generated.history, row.run), &row.want, row.why);
    }
}

#[test]
fn a_name_taken_off_leaves_its_readers_faulty() {
    let mut generated = generated();
    let key = find_key(&generated.made, &|key| matches!(key, ValueKey::Dimension(_)).then(|| key.clone()));
    let history = &mut generated.history;
    change(history, |edit| name_value(edit, key.clone(), ident("side")).map(drop)).expect("named");
    let reader = change(history, |edit| add_param(edit, ident("reader"), formula("side * 2"), &Wide)).expect("added");
    assert_number(number_of(history, &ValueKey::Param(reader)), 20.0, "a reader of the dimension");
    change(history, |edit| unname(edit, &ident("side"))).expect("taken off");
    let unknown = ValueFault::Expr(ExprError::UnknownName { name: ident("side") });
    assert_eq!(number_of(history, &ValueKey::Param(reader)), Err(unknown));
}

#[test]
fn a_joint_slot_whose_limits_cross_is_refused_at_the_field_and_faulty_in_the_evaluation() {
    let mut generated = generated();
    let joint = find_key(&generated.made, &|key| match key {
        ValueKey::Joint(at) => Some(at.joint),
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::SketchItem(_)
        | ValueKey::CompPattern(_) => None,
    });
    let min = ValueKey::Joint(JointValue { joint, slot: JointSlot::Second, role: SlotRole::LimitMin });
    let max = ValueKey::Joint(JointValue { joint, slot: JointSlot::Second, role: SlotRole::LimitMax });
    let history = &mut generated.history;
    change(history, |edit| set_value(edit, min.clone(), &formula("p * 3"), &Wide)).expect("a lower limit alone");
    let crossed = ValueRefusal::CrossedLimits { min: 12.0, max: 4.0 };
    let refused = change(history, |edit| set_value(edit, max.clone(), &formula("p"), &Wide));
    assert_refused(refused, &crossed, "an upper limit below the lower one");
    // a file may hold the pair crossed: the evaluation takes the numbers off both limits
    change(history, |edit| {
        let mut joints = edit.joints();
        let record = joints.get_mut(joint).expect("the joint");
        record.slots.second.limits.max = Some(Value::formula(Formula::parse("p").expect("a formula")));
        Ok(())
    })
    .expect("a crossed pair of formulas is no fault of the document");
    let fault = ValueFault::CrossedLimits { min: 12.0, max: 4.0 };
    assert_eq!(number_of(history, &min), Err(fault.clone()), "the lower limit");
    assert_eq!(number_of(history, &max), Err(fault), "the upper limit");
}

#[test]
fn several_inputs_judged_together_read_each_others_new_numbers_through_the_names_of_the_document() {
    let mut history = empty_history();
    let a = change(&mut history, |edit| add_param(edit, ident("a"), ValueInput::Literal(1.0), &Wide)).expect("a");
    change(&mut history, |edit| add_param(edit, ident("b"), formula("a * 2"), &Wide)).expect("b reads a");
    let c = change(&mut history, |edit| add_param(edit, ident("c"), ValueInput::Literal(0.0), &Wide)).expect("c");
    let view = history.head().view();
    let a = ValueKey::Param(a);
    let c = ValueKey::Param(c);
    let alone = check_value(&view, &c, &formula("b + 1"), &Wide);
    assert_number(alone, 3.0, "judged alone, c reads b of the old a");
    let changes = [
        ValueChange { key: a.clone(), input: ValueInput::Literal(5.0) },
        ValueChange { key: c.clone(), input: formula("b + 1") },
    ];
    let together = check_values(&view, &changes, &Wide).expect("both are taken");
    let numbers: Vec<f64> = together.iter().map(|set| set.number).collect();
    assert_eq!(numbers, vec![5.0, 11.0], "judged together, c reads b of the new a, in the order given");
    assert_eq!(together.iter().map(|set| set.key.clone()).collect::<Vec<_>>(), vec![a.clone(), c.clone()]);
    let far = [
        ValueChange { key: a.clone(), input: ValueInput::Literal(LIMIT / 2.0) },
        ValueChange { key: c.clone(), input: formula("b + 1") },
    ];
    let refused = check_values(&view, &far, &Wide);
    assert!(
        matches!(&refused, Err(Refusal { cause: RefusalCode::Value(ValueRefusal::Limit(_)), at }) if *at == qymcad_doc::RefusalPlace::Value(c.clone())),
        "c past the spec once a is in place, refused at c: {refused:?}"
    );
    let gone = ValueKey::Param(IdAlloc::past(1_000_000, None).fresh());
    let absent = [ValueChange { key: gone, input: ValueInput::Literal(1.0) }];
    assert_refused(check_values(&view, &absent, &Wide), &ValueRefusal::NoSuchValue, "a key of nothing");
}

/// One key cleared and what the door answers: emptied, or refused with the cause.
struct ClearRow {
    why: &'static str,
    key: fn(&Made) -> ValueKey,
    want: Result<(), ValueRefusal>,
}

/// The joint of the generated document.
fn a_joint(made: &Made) -> Id<JointRec> {
    find_key(made, &|key| match key {
        ValueKey::Joint(at) => Some(at.joint),
        ValueKey::Param(_)
        | ValueKey::Dimension(_)
        | ValueKey::Feature(_)
        | ValueKey::Datum(_)
        | ValueKey::Connector(_)
        | ValueKey::Relation(_)
        | ValueKey::SketchItem(_)
        | ValueKey::CompPattern(_) => None,
    })
}

#[test]
fn a_drive_or_a_limit_is_cleared_and_its_name_goes_with_it_while_a_value_a_record_needs_is_refused() {
    let rows = [
        ClearRow {
            why: "a limit of a joint slot",
            key: |made| {
                ValueKey::Joint(JointValue { joint: a_joint(made), slot: JointSlot::Second, role: SlotRole::LimitMax })
            },
            want: Ok(()),
        },
        ClearRow { why: "a parameter", key: |made| ValueKey::Param(made.p), want: Err(ValueRefusal::NotClearable) },
        ClearRow {
            why: "a dimension",
            key: |made| find_key(made, &|key| matches!(key, ValueKey::Dimension(_)).then(|| key.clone())),
            want: Err(ValueRefusal::NotClearable),
        },
    ];
    for row in rows {
        let mut generated = generated();
        let key = (row.key)(&generated.made);
        let history = &mut generated.history;
        if row.want.is_ok() {
            change(history, |edit| set_value(edit, key.clone(), &formula("p * 3"), &Wide)).expect("set first");
            change(history, |edit| name_value(edit, key.clone(), ident("stop")).map(drop)).expect("named");
        }
        let cleared = change(history, |edit| clear_value(edit, &key));
        match &row.want {
            Ok(()) => {
                assert!(cleared.is_ok(), "{}: {cleared:?}", row.why);
                assert_eq!(head_text(history, &key), None, "{}: the place stands empty", row.why);
                let view = history.head().view();
                assert!(view.names().all().all(|named| *named.key != key), "{}: the name goes with it", row.why);
            }
            Err(want) => assert_refused(cleared, want, row.why),
        }
    }
}
