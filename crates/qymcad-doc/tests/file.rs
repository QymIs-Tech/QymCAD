//! The file contract: a document reads back from its file and from the file's text unchanged, for a document holding
//! one record of every kind and for that document after one write to each of its parts; a spoiled file is refused with
//! the exact [`LoadError`] naming the place, and the writer refuses what the reader would refuse.

mod fixture;

use std::sync::Arc;

use fixture::{KindWrite, Plain, start, step, writes};
use qymcad_doc::{
    AnyId, CompPatternField, CompPatternLayout, CompPatternRec, CompPatternValue, ComponentRec, ConnectorRec, DocView,
    DocumentFile, Fault, FaultCode, FaultFacts, FaultPlace, FieldPath, History, Id, IdAlloc, JointRec, LoadError,
    ParamRec, PathStep, PlaneDef, PlaneRec, Producer, RelationRec, SketchPointRec, SketchRec, SpecSource, StoreEdit,
    Value, ValueKey, from_file, from_ron, to_file, to_ron, value_keys,
};
use qymcad_math::{Placement, Vec3};
use qymcad_value::{Formula, LimitError, Limits, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

/// The specs the reader judges by: a count of a pattern of components is a whole number from 1 to
/// [`Limits::MAX_PATTERN_INSTANCES`]; every other value takes any finite number.
struct Specs;

impl SpecSource for Specs {
    fn spec(&self, _view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        if is_count(key) {
            let range = Range::new(1.0..=f64::from(Limits::MAX_PATTERN_INSTANCES)).expect("a range");
            return ValueSpec { quantity: Quantity::Count, range, number: NumberKind::Whole, zero: ZeroRule::Refused };
        }
        let range = Range::new(f64::NEG_INFINITY..=f64::INFINITY).expect("a range");
        ValueSpec { quantity: Quantity::Plain, range, number: NumberKind::Real, zero: ZeroRule::Takes }
    }
}

fn is_count(key: &ValueKey) -> bool {
    matches!(key, ValueKey::CompPattern(CompPatternValue { field: CompPatternField::Count(_), .. }))
}

fn producer() -> Producer {
    Producer { build: "QymCAD test build".to_owned() }
}

/// A document to round-trip, with what it is.
struct Case {
    what: String,
    history: History,
}

/// The fixture, and the fixture after one write to each part of a document.
fn cases() -> Vec<Case> {
    let mut all = vec![Case { what: "the fixture".to_owned(), history: start() }];
    for KindWrite { kind, write } in writes() {
        let mut history = start();
        let ran = history.run::<()>(step("write"), &Plain, &mut |edit| {
            write(edit);
            Ok(())
        });
        ran.expect("the write commits");
        all.push(Case { what: format!("after a write to {kind:?}"), history });
    }
    all
}

#[test]
fn a_document_reads_back_from_its_file_and_from_its_text_unchanged() {
    let mut faults = Vec::new();
    for Case { what, history } in cases() {
        let doc = &history.head().doc;
        let file = to_file(doc, &producer(), history.ids());

        match from_file(file.clone(), &Specs) {
            Ok(loaded) => {
                let again = to_file(&loaded.document, &producer(), &IdAlloc::past(loaded.next_id, None));
                if again != file {
                    faults.push(format!("{what}: the file of the loaded document differs"));
                }
                if loaded.document.authored_key() != doc.authored_key() {
                    faults.push(format!("{what}: the loaded document has another key"));
                }
                if loaded.next_id != history.ids().stored_next() || loaded.saved_by != producer() {
                    faults.push(format!("{what}: the next id or the stamp did not come back"));
                }
            }
            Err(refused) => faults.push(format!("{what}: refused: {refused:?}")),
        }

        let text = match to_ron(&file) {
            Ok(text) => text,
            Err(refused) => {
                faults.push(format!("{what}: not written: {refused:?}"));
                continue;
            }
        };
        if text.contains("bytes") {
            faults.push(format!("{what}: the bytes of an embedded original are in the text"));
        }
        let mut read = match from_ron(&text) {
            Ok(read) => read,
            Err(refused) => {
                faults.push(format!("{what}: the text does not read back: {refused:?}"));
                continue;
            }
        };
        if read.sources.values().any(|entry| !entry.bytes.is_empty()) {
            faults.push(format!("{what}: bytes came out of the text"));
        }
        for (id, entry) in &file.sources {
            if let Some(back) = read.sources.get_mut(id) {
                back.bytes = Arc::clone(&entry.bytes);
            }
        }
        if !read.sections.is_empty() {
            faults.push(format!("{what}: a section of an add-on came out of the text"));
        }
        // the sections travel beside the text, as the bytes of the originals do: the bundle puts them back
        read.sections.clone_from(&file.sections);
        if read != file {
            faults.push(format!("{what}: the file read from the text differs"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The records of the fixture a spoiled file is spoiled in.
struct Places {
    param: Id<ParamRec>,
    sketch: Id<SketchRec>,
    point: Id<SketchPointRec>,
    plane: Id<PlaneRec>,
    part: Id<ComponentRec>,
    relation: Id<RelationRec>,
    connector: Id<ConnectorRec>,
    joint: Id<JointRec>,
    pattern: Id<CompPatternRec>,
    count: ValueKey,
}

impl Places {
    fn of(history: &History) -> Places {
        let view = history.head().view();
        let sketch = view.sketches().iter().next().expect("a sketch");
        Places {
            param: view.params().ids().next().expect("a parameter"),
            sketch: sketch.id,
            point: sketch.frame.x_guide,
            plane: view.planes().ids().next().expect("a plane"),
            part: view.components().children(view.root()).next().expect("a part").id,
            relation: view.relations().ids().next().expect("a relation"),
            connector: view.connectors().ids().next().expect("a connector"),
            joint: view.joints().ids().next().expect("a joint"),
            pattern: view.comp_patterns().ids().next().expect("a pattern of components"),
            count: value_keys(&view).map(|keyed| keyed.key).find(is_count).expect("the count of the pattern"),
        }
    }
}

/// A spoiled file and the refusal it must meet.
struct Spoiled {
    what: &'static str,
    file: DocumentFile,
    expected: LoadError,
}

fn steps(path: Vec<PathStep>) -> FieldPath {
    FieldPath::Field(path)
}

fn literal_at(value: &mut Value, number: f64) {
    *value = Value::literal(number);
}

/// One spoiled file for every kind of number a file holds, a count outside its spec and a reference that does not
/// resolve.
#[expect(clippy::too_many_lines, reason = "a table of spoiled files, one row per kind of number a file holds")]
fn spoiled() -> Vec<Spoiled> {
    let history = start();
    let clean = to_file(&history.head().doc, &producer(), history.ids());
    let at = Places::of(&history);
    let mut rows = Vec::new();

    let mut file = clean.clone();
    literal_at(&mut file.params.get_mut(&at.param).expect("the parameter").value, f64::NAN);
    rows.push(Spoiled {
        what: "a value",
        file,
        expected: LoadError::NotFinite {
            at: steps(vec![
                PathStep::Field("params"),
                PathStep::Id(at.param.raw()),
                PathStep::Field("value"),
                PathStep::Field("input"),
                PathStep::Variant("Literal"),
            ]),
        },
    });

    let mut file = clean.clone();
    let sketch = file.sketches.get_mut(&at.sketch).expect("the sketch");
    StoreEdit::over(&mut sketch.points).get_mut(at.point).expect("the X guide").at.x = f64::NAN;
    rows.push(Spoiled {
        what: "a point of a sketch",
        file,
        expected: LoadError::NotFinite {
            at: steps(vec![
                PathStep::Field("sketches"),
                PathStep::Id(at.sketch.raw()),
                PathStep::Field("points"),
                PathStep::Id(at.point.raw()),
                PathStep::Field("at"),
                PathStep::Field("x"),
            ]),
        },
    });

    let mut file = clean.clone();
    if let PlaneDef::Manual { origin, .. } = &mut file.planes.get_mut(&at.plane).expect("the plane").def {
        origin.y = f64::INFINITY;
    }
    rows.push(Spoiled {
        what: "a point in space",
        file,
        expected: LoadError::NotFinite {
            at: steps(vec![
                PathStep::Field("planes"),
                PathStep::Id(at.plane.raw()),
                PathStep::Field("def"),
                PathStep::Variant("Manual"),
                PathStep::Field("origin"),
                PathStep::Field("y"),
            ]),
        },
    });

    let mut file = clean.clone();
    let shifted = Placement { shift: Vec3 { x: f64::NAN, y: 0.0, z: 0.0 }, ..Placement::IDENTITY };
    file.components.items.get_mut(&at.part).expect("the part").placement = shifted;
    rows.push(Spoiled {
        what: "a placement",
        file,
        expected: LoadError::NotFinite {
            at: steps(vec![
                PathStep::Field("components"),
                PathStep::Field("items"),
                PathStep::Id(at.part.raw()),
                PathStep::Field("placement"),
                PathStep::Field("values"),
                PathStep::Item(3),
            ]),
        },
    });

    let mut file = clean.clone();
    file.relations.get_mut(&at.relation).expect("the relation").phase = f64::NEG_INFINITY;
    rows.push(Spoiled {
        what: "a plain number",
        file,
        expected: LoadError::NotFinite {
            at: steps(vec![PathStep::Field("relations"), PathStep::Id(at.relation.raw()), PathStep::Field("phase")]),
        },
    });

    let mut file = clean.clone();
    literal_at(&mut file.connectors.get_mut(&at.connector).expect("the connector").offset.z, f64::INFINITY);
    rows.push(Spoiled {
        what: "a value of a group of three",
        file,
        expected: LoadError::NotFinite {
            at: steps(vec![
                PathStep::Field("connectors"),
                PathStep::Id(at.connector.raw()),
                PathStep::Field("offset"),
                PathStep::Field("z"),
                PathStep::Field("input"),
                PathStep::Variant("Literal"),
            ]),
        },
    });

    rows.extend(spoiled_counts(&clean, &at));

    let mut file = clean.clone();
    let missing = IdAlloc::past(clean.next_id.saturating_add(1_000), None).fresh::<ConnectorRec>();
    file.joints.get_mut(&at.joint).expect("the joint").first = missing;
    rows.push(Spoiled {
        what: "a reference to nothing",
        file,
        expected: LoadError::Broken {
            faults: vec![Fault {
                code: FaultCode::Dangling,
                at: FaultPlace::Record(AnyId::Joint(at.joint)),
                facts: FaultFacts::Reference { to: AnyId::Connector(missing) },
            }],
        },
    });
    rows
}

/// A count of copies past the most a pattern holds, and a count that is not whole.
fn spoiled_counts(clean: &DocumentFile, at: &Places) -> Vec<Spoiled> {
    let count_set = |number: f64| {
        let mut file = clean.clone();
        let pattern = file.comp_patterns.get_mut(&at.pattern).expect("the pattern");
        if let CompPatternLayout::Circular { count, .. } = &mut pattern.layout {
            literal_at(count, number);
        }
        file
    };
    let most = f64::from(Limits::MAX_PATTERN_INSTANCES);
    vec![
        Spoiled {
            what: "a count past the most",
            file: count_set(most * 2.0),
            expected: LoadError::OutOfRange {
                at: FieldPath::Value(at.count.clone()),
                error: LimitError::Above(Range::new(1.0..=most).expect("a range")),
            },
        },
        Spoiled {
            what: "a count that is not whole",
            file: count_set(2.5),
            expected: LoadError::OutOfRange { at: FieldPath::Value(at.count.clone()), error: LimitError::NotWhole },
        },
    ]
}

#[test]
fn every_spoiled_file_is_refused_with_its_exact_error() {
    let mut faults = Vec::new();
    for Spoiled { what, file, expected } in spoiled() {
        match from_file(file, &Specs) {
            Ok(_) => faults.push(format!("{what}: read")),
            Err(refused) => {
                if refused != expected {
                    faults.push(format!("{what}: refused with {refused:?}, expected {expected:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_writer_refuses_a_number_the_reader_refuses() {
    let mut faults = Vec::new();
    let mut checked = 0;
    for Spoiled { what, file, expected } in spoiled() {
        if !matches!(expected, LoadError::NotFinite { .. }) {
            continue;
        }
        checked += 1;
        if to_ron(&file) != Err(expected.clone()) {
            faults.push(format!("{what}: the writer did not refuse with {expected:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    assert_eq!(checked, 6, "every kind of number is written");
}

/// A FORMULA NESTED PAST THE LIMIT OPENS AND IS NAMED, NOT FATAL: a parameter whose stored formula nests one past
/// the limit reads, the document opens, and the parameter alone is named among the faults of the values with the
/// depth it went past, the text kept as stored; written again, the text comes back as it was.
#[test]
fn a_formula_nested_past_the_limit_opens_and_its_value_alone_is_named() {
    let history = start();
    let at = Places::of(&history);
    let mut file = to_file(&history.head().doc, &producer(), history.ids());
    let formula = Formula::parse("1+0").expect("a formula");
    file.params.get_mut(&at.param).expect("the parameter").value = Value::formula(formula);
    let text = to_ron(&file).expect("the file is written");

    let depth = Limits::MAX_FORMULA_DEPTH + 1;
    let deep = format!("{}1{}", "(".repeat(depth), ")".repeat(depth));
    let spoiled = text.replace("\"1+0\"", &format!("\"{deep}\""));
    let read = from_ron(&spoiled).expect("a file with a formula nested too deep reads");
    let loaded = from_file(read.clone(), &Plain).expect("and opens");
    let evaluation = qymcad_doc::evaluate(&loaded.document, &Plain);
    let named = evaluation.faults().len();
    let fault = evaluation.faults().get(&ValueKey::Param(at.param)).cloned();
    let again = to_ron(&read).expect("written again");
    let want = qymcad_doc::ValueFault::Expr(qymcad_value::ExprError::TooDeep { limit: Limits::MAX_FORMULA_DEPTH });
    assert_eq!(named, 1, "not the one parameter is named among the faults of the values");
    assert_eq!(fault, Some(want), "the parameter is not named with the depth it went past");
    assert!(again.contains(&deep), "the text of the formula did not come back as it was stored");
}

#[test]
fn an_old_or_damaged_text_is_refused_as_not_this_schema() {
    let history = start();
    let file = to_file(&history.head().doc, &producer(), history.ids());
    let text = to_ron(&file).expect("the file is written");
    let half = text.lines().count() / 2;
    let rows = [
        Text { what: "a retired field", text: text.replacen("saved_by:", "contours: [],\n    saved_by:", 1) },
        Text { what: "a cut text", text: text.lines().take(half).collect::<Vec<_>>().join("\n") },
        Text { what: "not a document", text: "[1, 2]".to_owned() },
    ];
    for Text { what, text } in rows {
        assert!(matches!(from_ron(&text), Err(LoadError::Syntax { .. })), "{what} is read");
    }
}

/// A text the reader is given, with what it is.
struct Text {
    what: &'static str,
    text: String,
}
