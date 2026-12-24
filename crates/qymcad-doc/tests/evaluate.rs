//! The one scope algorithm and the list of drivers.
//!
//! A table of named values, written straight into the parameters as a file may hold them (circles included, which the
//! doors refuse), is worked out by [`evaluate`]: each name gets its number or the fault that says why it has none.
//! The field's check ([`check_value`]) must give the same answer for every row as the evaluation, so the field, the
//! faults list and the rebuild cannot disagree. Then the ranking of [`drivers_matching`] by one table of queries.

use qymcad_doc::{
    AnyId, BasePlane, ComponentKind, ComponentRec, DatumNumber, DatumValue, DocView, Document, DriverPath, DriverStep,
    Edit, FeatureKind, Grounding, History, Id, IdAlloc, Name, NameValue, Node, NodePlace, NodeState, OffsetBase,
    OpName, ParamRec, PlaneDef, PlaneOffset, PlaneRec, PlaneTilt, Refusal, RefusalCode, RefusalPlace, Settle,
    SpecSource, UndoCap, Value, ValueFault, ValueInput, ValueKey, Visibility, add_param, check_value, drivers,
    drivers_matching, evaluate, name_value,
};
use qymcad_math::{Placement, tol};
use qymcad_phrase::{Phrase, key};
use qymcad_value::{ExprError, Formula, Ident, LimitError, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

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

/// Runs one change as one history step; what it returned.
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

/// What a row of the scope table must come to.
#[derive(Clone, Debug)]
enum Want {
    /// This number.
    Number(f64),
    /// No number, for this reason.
    Fault(ValueFault),
}

/// A parameter as a file holds it, and what evaluation must make of it.
struct ScopeRow {
    name: String,
    typed: String,
    want: Want,
}

/// A value's name and the formula typed for it.
#[derive(Clone, Copy)]
struct Typed<'a> {
    name: &'a str,
    typed: &'a str,
}

fn row(entry: Typed<'_>, want: Want) -> ScopeRow {
    ScopeRow { name: entry.name.to_owned(), typed: entry.typed.to_owned(), want }
}

fn circle(names: &[&str]) -> Want {
    Want::Fault(ValueFault::Circle { chain: names.iter().copied().map(ident).collect() })
}

/// The table. Rows are written into the document in this order, so a chain standing in reverse order is worked out
/// in reverse of the order it is stored in.
fn scope_rows() -> Vec<ScopeRow> {
    let mut rows = vec![
        // a circle of two: both have no number, each with its own chain
        row(Typed { name: "a", typed: "b + 1" }, circle(&["a", "b", "a"])),
        row(Typed { name: "b", typed: "a * 2" }, circle(&["b", "a", "b"])),
        // a reader of a circle has no number either, and says which name it lacks
        row(Typed { name: "c", typed: "a + 1" }, Want::Fault(ValueFault::NameWithoutValue { name: ident("a") })),
        // a formula reading itself
        row(Typed { name: "s", typed: "s + 1" }, circle(&["s", "s"])),
        // a name nobody holds
        row(
            Typed { name: "u", typed: "zz + 1" },
            Want::Fault(ValueFault::Expr(ExprError::UnknownName { name: ident("zz") })),
        ),
        // a result that is not a number
        row(Typed { name: "n", typed: "1/0" }, Want::Fault(ValueFault::Expr(ExprError::NotANumber))),
        // a parameter `E` is read in its own case; `e` stays the constant
        row(Typed { name: "E", typed: "3" }, Want::Number(3.0)),
        row(Typed { name: "x", typed: "E * 2" }, Want::Number(6.0)),
        row(Typed { name: "y", typed: "e * 2" }, Want::Number(2.0 * core::f64::consts::E)),
    ];
    // Reported behaviour: a chain of twelve standing in reverse order stopped at its ninth name.
    for index in 1..=12 {
        let typed = if index == 12 { "1".to_owned() } else { format!("k{} + 1", index + 1) };
        rows.push(row(Typed { name: &format!("k{index}"), typed: &typed }, Want::Number(f64::from(13 - index))));
    }
    rows
}

/// The rows written as parameters; their ids in row order.
fn written(history: &mut History, rows: &[ScopeRow]) -> Vec<Id<ParamRec>> {
    change(history, |edit| {
        let mut ids = Vec::new();
        for row in rows {
            let id = edit.new_id::<ParamRec>();
            let value = Value::formula(Formula::parse(&row.typed).expect("a formula"));
            ids.push(edit.params().insert(ParamRec { id, name: ident(&row.name), value, comment: String::new() })?);
        }
        Ok(ids)
    })
    .expect("the table written")
}

fn agrees(got: &Result<f64, ValueFault>, want: &Want) -> bool {
    match want {
        Want::Number(wanted) => got.as_ref().is_ok_and(|number| (number - wanted).abs() <= tol::VALUE),
        Want::Fault(wanted) => got.as_ref().err() == Some(wanted),
    }
}

#[test]
fn the_scope_table_gives_each_name_its_number_or_its_fault() {
    let mut history = empty_history();
    let rows = scope_rows();
    let ids = written(&mut history, &rows);
    let evaluation = evaluate(&history.head().doc, &Wide);
    for (row, id) in rows.iter().zip(ids) {
        let got = evaluation.number(&ValueKey::Param(id));
        assert!(agrees(&got, &row.want), "{} = {}: {got:?} where {:?} was wanted", row.name, row.typed, row.want);
        let by_name = evaluation.number_of_name(&ident(&row.name));
        assert_eq!(by_name, got, "{}: by name and by key", row.name);
    }
}

#[test]
fn the_field_and_the_evaluation_give_one_answer() {
    // V6: the field's check and the evaluation work every value out by one algorithm, so they cannot disagree
    let mut history = empty_history();
    let rows = scope_rows();
    let ids = written(&mut history, &rows);
    let view = history.head().view();
    let evaluation = evaluate(view.doc(), &Wide);
    for (row, id) in rows.iter().zip(ids) {
        let key = ValueKey::Param(id);
        let typed = ValueInput::Formula(Formula::parse(&row.typed).expect("a formula"));
        let checked = check_value(&view, &key, &typed, &Wide);
        let want = evaluation.number(&key).map_err(|fault| Refusal {
            cause: RefusalCode::Value(fault.refusal()),
            at: RefusalPlace::Value(key.clone()),
        });
        assert_eq!(checked, want, "{} = {}", row.name, row.typed);
    }
}

#[test]
fn a_chain_is_worked_out_however_long() {
    // the walk is iterative: a chain far deeper than any person types, as a file may hold, is worked out in order
    // instead of exhausting the stack of the thread (2 MiB for a test thread)
    let length: u32 = 50_000;
    let rows: Vec<ScopeRow> = (0..length)
        .map(|index| {
            let typed = if index + 1 == length { "1".to_owned() } else { format!("r{} + 1", index + 1) };
            row(Typed { name: &format!("r{index}"), typed: &typed }, Want::Number(f64::from(length - index)))
        })
        .collect();
    let mut history = empty_history();
    let ids = written(&mut history, &rows);
    let evaluation = evaluate(&history.head().doc, &Wide);
    for (row, id) in rows.iter().zip(ids) {
        let got = evaluation.number(&ValueKey::Param(id));
        assert!(agrees(&got, &row.want), "{} = {}: {got:?}", row.name, row.typed);
    }
}

/// The document of the ranking table: parameters `len`, `width`, `blen`, and a datum plane `Lens` in the part `Body`
/// whose offset is named `d1`.
struct Ranked {
    history: History,
    placed: Placed,
}

/// The records of the ranking document a path names.
#[derive(Clone, Copy)]
struct Placed {
    body: Id<ComponentRec>,
    plane: Id<PlaneRec>,
}

fn ranked() -> Ranked {
    let mut history = empty_history();
    let placed = change(&mut history, place_ranked).expect("the ranking document");
    Ranked { history, placed }
}

fn place_ranked(edit: &mut Edit<'_>) -> Result<Placed, Refusal> {
    for (name, number) in ["len", "width", "blen"].into_iter().zip([1.0, 2.0, 3.0]) {
        let _param = add_param(edit, ident(name), ValueInput::Literal(number), &Wide)?;
    }
    let root = edit.view().root();
    let body = edit.new_id::<ComponentRec>();
    let body = edit.components().insert(ComponentRec {
        id: body,
        name: Name::Given("Body".to_owned()),
        kind: ComponentKind::Part,
        parent: Some(root),
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Free,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    })?;
    let plane = edit.new_id::<PlaneRec>();
    let plane = edit.planes().insert(PlaneRec {
        id: plane,
        name: Name::Given("Lens".to_owned()),
        def: PlaneDef::Offset(Box::new(PlaneOffset {
            from: OffsetBase::World(BasePlane::Xy),
            offset: Value::literal(5.0),
            shift: qymcad_doc::PlaneShift::default(),
            tilt: PlaneTilt { about_x: Value::literal(0.0), about_y: Value::literal(0.0) },
            body: qymcad_doc::DatumBody::OfPart,
        })),
        turn: Value::literal(0.0),
    })?;
    let node = edit.new_id::<Node>();
    let node = Node {
        id: node,
        name: Name::Given("Datum".to_owned()),
        kind: FeatureKind::Plane(plane),
        part: body,
        state: NodeState::Active,
        dropped: Vec::new(),
    };
    let _placed = edit.timeline().insert(node, NodePlace::AtBar)?;
    let offset = ValueKey::Datum(DatumValue::Plane { datum: plane, field: DatumNumber::Offset });
    let named = name_value(edit, offset, ident("d1"))?;
    assert_eq!(named, NameValue::Named);
    Ok(Placed { body, plane })
}

#[test]
fn drivers_list_parameters_then_named_values_with_their_paths() {
    let ranked = ranked();
    let view = ranked.history.head().view();
    let rows = drivers(&view, &evaluate(view.doc(), &Wide), &Wide);
    let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["len", "width", "blen", "d1"]);
    for row in rows.iter().take(3) {
        assert_eq!(row.path, DriverPath::default(), "a parameter lives in the document");
    }
    let d1 = &rows[3];
    let path = vec![
        DriverStep { item: AnyId::Component(ranked.placed.body), name: Name::Given("Body".to_owned()) },
        DriverStep { item: AnyId::Plane(ranked.placed.plane), name: Name::Given("Lens".to_owned()) },
    ];
    assert_eq!(d1.path, DriverPath { steps: path });
    assert_eq!(d1.value, Ok(5.0));
}

/// A query and the names it must list, best first.
struct RankRow {
    query: &'static str,
    want: &'static [&'static str],
}

const RANKS: &[RankRow] = &[
    // an empty query keeps every row in list order, so the list opens before the first letter
    RankRow { query: "", want: &["len", "width", "blen", "d1"] },
    // the name starting with it, then the name holding it, then the path holding it
    RankRow { query: "len", want: &["len", "blen", "d1"] },
    RankRow { query: "LEN", want: &["len", "blen", "d1"] },
    RankRow { query: "  len ", want: &["len", "blen", "d1"] },
    RankRow { query: "en", want: &["len", "blen", "d1"] },
    // a start of a name ranks above a name holding the letters, whatever the list order
    RankRow { query: "d", want: &["d1", "width"] },
    RankRow { query: "wid", want: &["width"] },
    // the path alone finds a value by the part it lives in
    RankRow { query: "body", want: &["d1"] },
    RankRow { query: "zzz", want: &[] },
];

#[test]
fn drivers_are_ranked_by_one_table() {
    let ranked = ranked();
    let view = ranked.history.head().view();
    let rows = drivers(&view, &evaluate(view.doc(), &Wide), &Wide);
    for rank in RANKS {
        let got: Vec<&str> = drivers_matching(&rows, rank.query).into_iter().map(|row| row.name.as_str()).collect();
        assert_eq!(got, rank.want, "query {:?}", rank.query);
    }
}

/// The spec of a count: whole numbers from 2 to 100, as a pattern count is declared.
fn count_spec() -> ValueSpec {
    ValueSpec {
        quantity: Quantity::Count,
        range: Range::new(2.0..=100.0).expect("a range"),
        number: NumberKind::Whole,
        zero: ZeroRule::Refused,
    }
}

/// Every key a count, as the counts of patterns, sides of polygons and starts of threads are declared.
struct Counting;

impl SpecSource for Counting {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        count_spec()
    }
}

#[test]
fn a_count_given_by_a_formula_is_its_nearest_whole_number_inside_its_spec() {
    let mut history = empty_history();
    let rows = vec![
        row(Typed { name: "n", typed: "4" }, Want::Number(4.0)),
        // a formula's count is the nearest whole number, halves away from zero
        row(Typed { name: "half", typed: "7 / 2" }, Want::Number(4.0)),
        row(Typed { name: "near", typed: "n * 2.4" }, Want::Number(10.0)),
        // past the spec either way: refused, never clamped into it
        row(
            Typed { name: "few", typed: "1 / 2" },
            Want::Fault(ValueFault::Limit { error: LimitError::Below(count_spec().range) }),
        ),
        row(
            Typed { name: "many", typed: "n * 1000" },
            Want::Fault(ValueFault::Limit { error: LimitError::Above(count_spec().range) }),
        ),
        row(Typed { name: "none", typed: "1 / 0" }, Want::Fault(ValueFault::Expr(ExprError::NotANumber))),
    ];
    let ids = written(&mut history, &rows);
    let view = history.head().view();
    let evaluation = evaluate(view.doc(), &Counting);
    for (row, id) in rows.iter().zip(ids) {
        let key = ValueKey::Param(id);
        let got = evaluation.number(&key);
        assert!(agrees(&got, &row.want), "{} = {}: {got:?} where {:?} was wanted", row.name, row.typed, row.want);
        let typed = ValueInput::Formula(Formula::parse(&row.typed).expect("a formula"));
        let checked = check_value(&view, &key, &typed, &Counting).map_err(|refusal| refusal.cause);
        assert_eq!(checked, got.map_err(|fault| RefusalCode::Value(fault.refusal())), "{}: the field agrees", row.name);
    }
    // a count typed as a number is judged as typed: a fraction is refused, not rounded
    assert_eq!(count_spec().judge(3.5), Err(LimitError::NotWhole));
}

/// The quantity of a parameter of the units table, by the first letter of its name: `l` a length, `a` an angle, any
/// other a count.
struct Measured;

impl SpecSource for Measured {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        let first = match key {
            ValueKey::Param(id) => view.param(*id).and_then(|param| param.name.as_str().chars().next()),
            ValueKey::Dimension(_)
            | ValueKey::Feature(_)
            | ValueKey::Datum(_)
            | ValueKey::Joint(_)
            | ValueKey::Connector(_)
            | ValueKey::Relation(_)
            | ValueKey::SketchItem(_)
            | ValueKey::CompPattern(_) => None,
        };
        let (quantity, number) = match first {
            Some('l') => (Quantity::Length, NumberKind::Real),
            Some('a') => (Quantity::Angle, NumberKind::Real),
            Some(_) | None => (Quantity::Count, NumberKind::Whole),
        };
        ValueSpec { quantity, range: Range::new(-LIMIT..=LIMIT).expect("a range"), number, zero: ZeroRule::Takes }
    }
}

/// The key of the refusal of a unit typed for a value of another quantity.
const OTHER_UNIT: &str = "error-expr-unit-of-other-quantity";

/// A row of the units table: a parameter, its formula, the number it comes to (none: refused for its unit).
struct UnitRow {
    name: &'static str,
    typed: &'static str,
    want: Option<f64>,
}

const UNIT_ROWS: &[UnitRow] = &[
    UnitRow { name: "l_in", typed: "1in", want: Some(25.4) },
    UnitRow { name: "l_mm", typed: "25.4 mm", want: Some(25.4) },
    UnitRow { name: "l_mixed", typed: "1in + 2cm", want: Some(45.4) },
    UnitRow { name: "l_sine", typed: "10 * sin(30deg)", want: Some(5.0) },
    UnitRow { name: "l_deg", typed: "30deg", want: None },
    UnitRow { name: "l_sign", typed: "30\u{b0}", want: None },
    UnitRow { name: "a_deg", typed: "30deg", want: Some(30.0) },
    UnitRow { name: "a_sign", typed: "45\u{b0}", want: Some(45.0) },
    UnitRow { name: "a_plain", typed: "30", want: Some(30.0) },
    UnitRow { name: "a_in", typed: "1in", want: None },
    UnitRow { name: "a_sum", typed: "10 + 1mm", want: None },
    UnitRow { name: "n_plain", typed: "4", want: Some(4.0) },
    UnitRow { name: "n_m", typed: "2m", want: None },
    UnitRow { name: "n_deg", typed: "2deg", want: None },
];

/// A unit typed after a number is read only in a value of the quantity it measures: a length unit in a length, a
/// degree in an angle and in the argument of `sin`, `cos`, `tan`; anywhere else it is refused, both by the evaluation
/// and by the field's check. Reported behaviour: `1in` in an angle field became 25.4 deg, `30deg` in a length field
/// 30 mm, `2m` in a count 2000.
#[test]
fn a_unit_is_read_only_in_a_value_of_its_quantity() {
    let mut history = empty_history();
    let rows: Vec<ScopeRow> =
        UNIT_ROWS.iter().map(|unit| row(Typed { name: unit.name, typed: unit.typed }, Want::Number(0.0))).collect();
    let ids = written(&mut history, &rows);
    let view = history.head().view();
    let evaluation = evaluate(view.doc(), &Measured);
    let mut wrong = Vec::new();
    for (unit, id) in UNIT_ROWS.iter().zip(ids) {
        let key = ValueKey::Param(id);
        let got = evaluation.number(&key);
        let input = ValueInput::Formula(Formula::parse(unit.typed).expect("a formula"));
        let checked = check_value(&view, &key, &input, &Measured).map_err(|refusal| refusal.cause);
        let holds = match unit.want {
            Some(number) => got.as_ref().is_ok_and(|got| (got - number).abs() <= tol::VALUE),
            None => matches!(&got, Err(ValueFault::Expr(error)) if error.key().as_str() == OTHER_UNIT),
        };
        let agrees = checked == got.clone().map_err(|fault| RefusalCode::Value(fault.refusal()));
        if !holds || !agrees {
            wrong.push(format!("{} = {}: {got:?}, the field {checked:?}", unit.name, unit.typed));
        }
    }
    assert!(wrong.is_empty(), "units read against the quantity of their value:\n{}", wrong.join("\n"));
}
