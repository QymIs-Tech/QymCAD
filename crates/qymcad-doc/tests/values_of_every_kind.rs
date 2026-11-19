//! EVERY NUMBER OF A DOCUMENT IS A DRIVER, AND A VALUE HAS ONE TRUTH.
//!
//! The grown document (`every_kind_document.rs`) holds a dimension of every kind, a node of every primitive shape and
//! the numbers of a fillet, a chamfer, a shell and two arrays. Every one of those values is walked by [`value_keys`],
//! named, read by name from a parameter's formula, and moves that reader when it is edited; a constraint that measures
//! nothing is no value. Then one truth per value: a formula is kept as typed and follows what it reads, a number typed
//! over it makes a constant, and a refused formula writes nothing. Then the names of values: a second name replaces the
//! first, the same name again makes no step, two fields of one record are two drivers, a name is one scope for a
//! dimension and a node's number, case tells names apart, and a rename that would close a circle is refused and
//! leaves the document's key as it was.

use std::collections::BTreeSet;

use qymcad_doc::*;
use qymcad_kernel_port::{NameSource, NewName};
use qymcad_math::{Placement, Point2, Rgb, Unit3, Vec3, tol};
use qymcad_phrase::{Phrase, key};
use qymcad_value::{ExprError, Formula, Ident, Rename};

#[expect(dead_code, reason = "the grown document is shared with the file probe; these probes read its values")]
#[path = "common/every_kind_document.rs"]
mod every_kind_document;
#[path = "common/wide.rs"]
mod wide;

use wide::Wide;

#[expect(dead_code, reason = "the fixture is shared with the document check; these probes read part of its ids")]
#[path = "audit/fixture.rs"]
mod fixture;

use every_kind_document::{Grown, grow};
use fixture::{Calm, Ids, sound, step_name};

/// The grown document, the ids of the sound one under it and what the growth added.
struct Built {
    history: History,
    ids: Ids,
    grown: Grown,
}

fn built() -> Built {
    let mut sound = sound();
    let ids = &sound.ids;
    let grown = change(&mut sound.history, |edit| Ok(grow(edit, ids))).expect("the grown document is sound");
    Built { history: sound.history, ids: sound.ids, grown }
}

/// Runs one change as one history step; what it returned.
fn change<T>(history: &mut History, mut body: impl FnMut(&mut Edit<'_>) -> Result<T, Refusal>) -> Result<T, Refusal> {
    history.run(step_name(), &Calm, &mut body).map(|ran| ran.applied)
}

fn ident(text: &str) -> Ident {
    Ident::new(text).expect("a name")
}

fn formula(text: &str) -> ValueInput {
    ValueInput::Formula(Formula::parse(text).expect("a formula"))
}

/// The number the head revision gives `key`.
fn number_of(history: &History, key: &ValueKey) -> Result<f64, ValueFault> {
    evaluate(&history.head().doc, &Wide).number(key)
}

/// The formula text stored under `key` in the head revision, if a formula is stored there.
fn text_of(history: &History, key: &ValueKey) -> Option<String> {
    value_keys(&history.head().view()).find(|keyed| keyed.key == *key).and_then(|keyed| match keyed.value.input() {
        ValueInput::Formula(formula) => Some(formula.text().to_owned()),
        ValueInput::Literal(_) => None,
    })
}

/// Puts a fault into `faults` when `got` is not `want`.
fn expect_number(faults: &mut Vec<String>, what: &str, got: &Result<f64, ValueFault>, want: f64) {
    if !matches!(got, Ok(number) if (number - want).abs() <= tol::VALUE) {
        faults.push(format!("{what}: {got:?} where {want} was wanted"));
    }
}

/// The eight kinds of dimension, each once.
const EVERY_DIMENSION_KIND: [DimensionKind; 8] = [
    DimensionKind::Distance,
    DimensionKind::Angle,
    DimensionKind::AngleLines,
    DimensionKind::Diameter,
    DimensionKind::DistancePL,
    DimensionKind::EdgeDistance,
    DimensionKind::CurveDistance,
    DimensionKind::ArcLength,
];

#[test]
fn every_value_added_is_walked_with_its_number_and_nothing_else_of_its_records_is() {
    let built = built();
    let view = built.history.head().view();
    let walked: Vec<ValueKey> = value_keys(&view).map(|keyed| keyed.key).collect();
    let added: BTreeSet<&ValueKey> = built.grown.values.iter().map(|row| &row.key).collect();
    let mut faults = Vec::new();
    for row in &built.grown.values {
        if !walked.contains(&row.key) {
            faults.push(format!("{}: not walked", row.what));
        }
        expect_number(&mut faults, &row.what, &number_of(&built.history, &row.key), row.stored);
    }
    // every number of the records the growth added is one of its rows: no field is walked that it did not write
    for key in &walked {
        let ours = match key {
            ValueKey::Dimension(at) => at.sketch == built.grown.sketch,
            ValueKey::Feature(at) => built.grown.nodes.contains(&at.node),
            ValueKey::Param(_)
            | ValueKey::Datum(_)
            | ValueKey::Joint(_)
            | ValueKey::Connector(_)
            | ValueKey::Relation(_)
            | ValueKey::SketchItem(_)
            | ValueKey::CompPattern(_) => false,
        };
        if ours && !added.contains(key) {
            faults.push(format!("{key:?} is walked and was not written"));
        }
    }
    // a constraint that measures nothing is no value, here and in the sound sketch
    for plain in [
        DimensionValue { sketch: built.grown.sketch, constraint: built.grown.plain },
        DimensionValue { sketch: built.ids.sketch.sketch, constraint: built.ids.sketch.horizontal },
    ] {
        if walked.contains(&ValueKey::Dimension(plain)) {
            faults.push(format!("the horizontal {plain:?} is walked as a value"));
        }
    }
    let sketch = view.sketch(built.grown.sketch).expect("the sketch of every dimension");
    let kinds: Vec<DimensionKind> =
        sketch.constraints.iter().filter_map(|constraint| constraint.kind.dimension_kind()).collect();
    for kind in EVERY_DIMENSION_KIND {
        if !kinds.contains(&kind) {
            faults.push(format!("no dimension of kind {kind:?} in the sketch"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn every_value_added_is_named_read_by_another_formula_and_moves_it() {
    let mut built = built();
    let history = &mut built.history;
    let mut faults = Vec::new();
    let mut readers = Vec::new();
    for (at, row) in built.grown.values.iter().enumerate() {
        let name = ident(&format!("v{at}"));
        let what = &row.what;
        let named = change(history, |edit| name_value(edit, row.key.clone(), name.clone()));
        if named != Ok(NameValue::Named) {
            faults.push(format!("{what}: named {named:?}"));
            continue;
        }
        let reading = formula(&format!("v{at} * 2"));
        let reader = match change(history, |edit| add_param(edit, ident(&format!("r{at}")), reading.clone(), &Wide)) {
            Ok(reader) => ValueKey::Param(reader),
            Err(refused) => {
                faults.push(format!("{what}: no parameter reads its name: {refused:?}"));
                continue;
            }
        };
        expect_number(&mut faults, &format!("{what}, read by name"), &number_of(history, &reader), 2.0 * row.stored);
        let edited = row.stored + 0.5;
        let typed = ValueInput::Literal(edited);
        if let Err(refused) = change(history, |edit| set_value(edit, row.key.clone(), &typed, &Wide)) {
            faults.push(format!("{what}: edit refused: {refused:?}"));
        }
        let moved = number_of(history, &reader);
        expect_number(&mut faults, &format!("{what}, its reader after an edit"), &moved, 2.0 * edited);
        // the value now reads the parameter `w` of the document (20): a parameter and a driver mix in one formula
        if let Err(refused) = change(history, |edit| set_value(edit, row.key.clone(), &formula("w + 1"), &Wide)) {
            faults.push(format!("{what}: a formula over w refused: {refused:?}"));
        }
        readers.push(Reader { what: what.clone(), key: row.key.clone(), reading: reader });
    }
    // the parameter moves: every value reading it and every parameter reading those follows
    let w = ValueKey::Param(built.ids.param);
    change(history, |edit| set_value(edit, w.clone(), &ValueInput::Literal(30.0), &Wide)).expect("w is a parameter");
    for row in &readers {
        expect_number(&mut faults, &format!("{} after w moved", row.what), &number_of(history, &row.key), 31.0);
        let read = number_of(history, &row.reading);
        expect_number(&mut faults, &format!("{}'s reader after w moved", row.what), &read, 62.0);
        if text_of(history, &row.key).as_deref() != Some("w + 1") {
            faults.push(format!("{}: the formula did not stay: {:?}", row.what, text_of(history, &row.key)));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A value of the grown document and the parameter reading it by name.
struct Reader {
    what: String,
    key: ValueKey,
    reading: ValueKey,
}

/// The first value added of `what`.
fn added(built: &Built, what: &str) -> ValueKey {
    built.grown.values.iter().find(|row| row.what == what).map(|row| row.key.clone()).expect("a value of that kind")
}

/// The values of one family the truth is checked on.
fn truth_keys(built: &Built) -> Vec<TruthRow> {
    vec![
        TruthRow { what: "a sketch dimension", key: added(built, "sketch dimension: a distance") },
        TruthRow { what: "an angle of a sketch", key: added(built, "sketch dimension: an angle at a vertex") },
        TruthRow { what: "a number of a node", key: added(built, "box: Width") },
        TruthRow { what: "a radius of a fillet", key: added(built, "fillet radius") },
        TruthRow {
            what: "a number of a datum",
            key: ValueKey::Datum(DatumValue::Plane { datum: built.ids.plane, field: DatumNumber::Offset }),
        },
    ]
}

/// A value the truth is checked on, with what it is.
struct TruthRow {
    what: &'static str,
    key: ValueKey,
}

#[test]
fn a_formula_stays_a_formula_and_a_number_typed_over_it_makes_a_constant() {
    let template = built();
    let mut faults = Vec::new();
    for row in truth_keys(&template) {
        let mut built = built();
        let history = &mut built.history;
        let w = ValueKey::Param(built.ids.param);
        let what = row.what;
        let key = row.key;
        // a formula typed is kept as typed and gives the number of what it reads (w = 20)
        change(history, |edit| set_value(edit, key.clone(), &formula("w / 2"), &Wide)).expect("a formula over w");
        expect_number(&mut faults, &format!("{what} = w / 2"), &number_of(history, &key), 10.0);
        if text_of(history, &key).as_deref() != Some("w / 2") {
            faults.push(format!("{what}: the formula typed was not kept: {:?}", text_of(history, &key)));
        }
        // the parameter moves, the value follows its formula
        change(history, |edit| set_value(edit, w.clone(), &ValueInput::Literal(50.0), &Wide)).expect("w moves");
        expect_number(&mut faults, &format!("{what} after w = 50"), &number_of(history, &key), 25.0);
        // a number typed over the formula makes a constant: the formula is gone, w no longer moves it
        change(history, |edit| set_value(edit, key.clone(), &ValueInput::Literal(12.5), &Wide)).expect("a number");
        if text_of(history, &key).is_some() {
            faults.push(format!("{what}: a formula stayed under a number typed over it"));
        }
        change(history, |edit| set_value(edit, w.clone(), &ValueInput::Literal(70.0), &Wide)).expect("w moves");
        expect_number(&mut faults, &format!("{what} typed as 12.5 after w = 70"), &number_of(history, &key), 12.5);
        // a formula typed again over the number makes it follow again
        change(history, |edit| set_value(edit, key.clone(), &formula("w / 2"), &Wide)).expect("a formula again");
        expect_number(&mut faults, &format!("{what} = w / 2 again"), &number_of(history, &key), 35.0);
        // a formula with no value and a formula reading its own name are refused and write nothing
        change(history, |edit| name_value(edit, key.clone(), ident("own"))).expect("a name");
        let before = history.head().key;
        let unknown = change(history, |edit| set_value(edit, key.clone(), &formula("no_such / 2"), &Wide));
        let no_such = ValueRefusal::Expr(ExprError::UnknownName { name: ident("no_such") });
        if !matches!(&unknown, Err(Refusal { cause: RefusalCode::Value(why), .. }) if *why == no_such) {
            faults.push(format!("{what}: a formula reading a name nobody holds: {unknown:?}"));
        }
        let own = change(history, |edit| set_value(edit, key.clone(), &formula("own + 1"), &Wide));
        let circle = ValueRefusal::Circle { chain: vec![ident("own"), ident("own")] };
        if !matches!(&own, Err(Refusal { cause: RefusalCode::Value(why), .. }) if *why == circle) {
            faults.push(format!("{what}: a formula reading its own name: {own:?}"));
        }
        if text_of(history, &key).as_deref() != Some("w / 2") || history.head().key != before {
            faults.push(format!("{what}: a refused formula was written: {:?}", text_of(history, &key)));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// What a request about names found in the draft it wrote.
#[derive(Debug, PartialEq)]
enum Seen {
    /// What the row asks of the draft holds.
    Held,
    /// It does not, for this reason.
    Wrong(&'static str),
}

/// One request about names and what it must come to.
struct NameRow {
    why: &'static str,
    run: fn(&mut Edit<'_>, &Keys) -> Result<Seen, Refusal>,
    want: NameWant,
}

/// What a request about names must come to.
enum NameWant {
    /// Taken as one step, and what it asks of the draft holds.
    Done,
    /// Taken, and no step made.
    NoStep,
    /// Refused with this refusal of a value; the document as it was.
    Refused(ValueRefusal),
    /// Refused because another value holds this name; the document as it was.
    Taken(Ident),
}

/// The keys the rows of names act on.
struct Keys {
    w: ValueKey,
    width: ValueKey,
    depth: ValueKey,
    distance: ValueKey,
    angle: ValueKey,
}

/// Whether the name `name` names `key` in the draft of `edit`.
fn names(edit: &Edit<'_>, name: &str, key: &ValueKey) -> bool {
    edit.view().as_view().names().key_of(&ident(name)) == Some(key)
}

fn name_rows() -> Vec<NameRow> {
    vec![
        NameRow {
            why: "a second name given to a value replaces the first, and the formulas reading it follow",
            run: |edit, keys| {
                let _first = name_value(edit, keys.width.clone(), ident("first"))?;
                let _reader = add_param(edit, ident("reads_first"), formula("first * 2"), &Wide)?;
                let renamed = name_value(edit, keys.width.clone(), ident("second"))?;
                if renamed != NameValue::Renamed(Renamed { formulas_rewritten: 1 }) {
                    return Ok(Seen::Wrong("the formula reading the first name was not rewritten"));
                }
                let gone = edit.view().as_view().names().key_of(&ident("first")).is_none();
                Ok(if gone && names(edit, "second", &keys.width) { Seen::Held } else { Seen::Wrong("two names") })
            },
            want: NameWant::Done,
        },
        NameRow {
            why: "the same name given again makes no step",
            run: |edit, keys| name_value(edit, keys.w.clone(), ident("w")).map(|_| Seen::Held),
            want: NameWant::NoStep,
        },
        NameRow {
            why: "two numbers of one node are two drivers",
            run: |edit, keys| {
                let _width = name_value(edit, keys.width.clone(), ident("bw"))?;
                let _depth = name_value(edit, keys.depth.clone(), ident("bd"))?;
                let both = names(edit, "bw", &keys.width) && names(edit, "bd", &keys.depth);
                Ok(if both { Seen::Held } else { Seen::Wrong("the second name displaced the first") })
            },
            want: NameWant::Done,
        },
        NameRow {
            why: "the name of a dimension is taken for a number of a node",
            run: |edit, keys| {
                let _len = name_value(edit, keys.distance.clone(), ident("len"))?;
                name_value(edit, keys.width.clone(), ident("len")).map(|_| Seen::Held)
            },
            want: NameWant::Taken(ident("len")),
        },
        NameRow {
            why: "the name of a number of a node is taken for a dimension",
            run: |edit, keys| {
                let _height = name_value(edit, keys.width.clone(), ident("height"))?;
                name_value(edit, keys.distance.clone(), ident("height")).map(|_| Seen::Held)
            },
            want: NameWant::Taken(ident("height")),
        },
        NameRow {
            why: "a name in another case is another name",
            run: |edit, keys| {
                let _low = name_value(edit, keys.distance.clone(), ident("h"))?;
                let _high = name_value(edit, keys.angle.clone(), ident("H"))?;
                let both = names(edit, "h", &keys.distance) && names(edit, "H", &keys.angle);
                Ok(if both { Seen::Held } else { Seen::Wrong("h and H are not two names") })
            },
            want: NameWant::Done,
        },
        NameRow {
            why: "a rename onto a name another value holds is refused",
            run: |edit, keys| {
                let _low = name_value(edit, keys.distance.clone(), ident("h"))?;
                let _high = name_value(edit, keys.angle.clone(), ident("H"))?;
                rename(edit, &Rename { from: ident("H"), to: ident("h") }).map(|_| Seen::Held)
            },
            want: NameWant::Taken(ident("h")),
        },
        NameRow {
            why: "changing the case of one's own name is a rename, and the formulas follow",
            run: |edit, keys| {
                let _len = name_value(edit, keys.distance.clone(), ident("len"))?;
                let _reader = add_param(edit, ident("twice"), formula("len * 2"), &Wide)?;
                let renamed = rename(edit, &Rename { from: ident("len"), to: ident("Len") })?;
                let followed = renamed == Renamed { formulas_rewritten: 1 } && names(edit, "Len", &keys.distance);
                Ok(if followed { Seen::Held } else { Seen::Wrong("the formula did not follow the case") })
            },
            want: NameWant::Done,
        },
        NameRow {
            why: "a parameter renamed to its own name does nothing",
            run: |edit, _keys| rename(edit, &Rename { from: ident("w"), to: ident("w") }).map(|_| Seen::Held),
            want: NameWant::NoStep,
        },
        NameRow {
            why: "a rename closing a circle is refused: a = b + 1 reads b nobody holds, c = a * 2 is renamed b",
            run: |edit, _keys| {
                let a = add_param(edit, ident("a"), ValueInput::Literal(0.0), &Wide)?;
                let _c = add_param(edit, ident("c"), formula("a * 2"), &Wide)?;
                if let Some(param) = edit.params().get_mut(a) {
                    param.value = Value::formula(Formula::parse("b + 1").expect("a formula"));
                }
                rename(edit, &Rename { from: ident("c"), to: ident("b") }).map(|_| Seen::Held)
            },
            want: NameWant::Refused(ValueRefusal::Circle { chain: vec![ident("b"), ident("a"), ident("b")] }),
        },
    ]
}

/// Whether the head's key after a row is the one before it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Head {
    /// The key before.
    Kept,
    /// Another key.
    Moved,
}

/// Whether what a row of names came to is what it must come to.
fn came_to(want: &NameWant, ran: &Result<RunResult<Seen>, Refusal>, head: Head) -> bool {
    let kept = head == Head::Kept;
    match (want, ran) {
        (NameWant::Done, Ok(RunResult { committed: Committed::Step { .. }, applied })) => *applied == Seen::Held,
        (NameWant::NoStep, Ok(RunResult { committed: Committed::Unchanged, .. })) => kept,
        (NameWant::Refused(want), Err(Refusal { cause: RefusalCode::Value(why), .. })) => why == want && kept,
        (NameWant::Taken(name), Err(Refusal { cause: RefusalCode::Value(why), .. })) => {
            matches!(why, ValueRefusal::NameTaken { name: got, .. } if got == name) && kept
        }
        (NameWant::Done | NameWant::NoStep | NameWant::Refused(_) | NameWant::Taken(_), Ok(_) | Err(_)) => false,
    }
}

#[test]
fn names_of_values_are_one_scope_and_a_refusal_leaves_the_document_as_it_was() {
    let mut faults = Vec::new();
    for row in name_rows() {
        let mut built = built();
        let keys = Keys {
            w: ValueKey::Param(built.ids.param),
            width: added(&built, "box: Width"),
            depth: added(&built, "box: Depth"),
            distance: added(&built, "sketch dimension: a distance"),
            angle: added(&built, "sketch dimension: an angle at a vertex"),
        };
        let before = built.history.head().key;
        let ran = built.history.run(step_name(), &Calm, &mut |edit| (row.run)(edit, &keys));
        let head = if built.history.head().key == before { Head::Kept } else { Head::Moved };
        if !came_to(&row.want, &ran, head) {
            faults.push(format!("{}: {:?}", row.why, ran.map(|ran| ran.applied)));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
