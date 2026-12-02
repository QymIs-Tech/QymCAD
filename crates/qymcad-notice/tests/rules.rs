//! The rules beside the board: what a node says, what a rebuild's end says, and the fault list of a document.

use std::sync::Arc;

use qymcad_doc::{
    ComponentKind, ComponentRec, DocView, Document, Edit, Grounding, History, IdAlloc, Name, Node, OpName, Refusal,
    RefusalCode, RefusalPlace, Settle, SpecSource, StructureRefusal, UndoCap, ValueInput, ValueKey, Visibility,
    add_param, remove_param,
};
use qymcad_math::Placement;
use qymcad_notice::{FaultCache, FaultRow, FaultSource, NodeHealth, Notice, faults, node_notice, rebuild_said};
use qymcad_phrase::{Key, MessageKey, Phrase, Tone, key};
use qymcad_rebuild::{Derived, NodeFailure, RebuildEnd, RebuildReport};
use qymcad_value::{Formula, Ident, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

#[path = "rules/faults_by_tone.rs"]
mod faults_by_tone;
#[path = "rules/grounded_inside_moving.rs"]
mod grounded_inside_moving;

fn notice(tone: Tone) -> Notice {
    Notice { tone, phrase: Phrase::new(key!("test-node")) }
}

/// One state of a node and the tone it must show.
struct NodeRow {
    error: Option<Tone>,
    warning: Option<Tone>,
    shows: Option<Tone>,
}

#[test]
fn a_node_shows_its_heavier_notice_and_the_error_on_a_tie() {
    let rows = [
        NodeRow { error: None, warning: None, shows: None },
        NodeRow { error: Some(Tone::Error), warning: None, shows: Some(Tone::Error) },
        NodeRow { error: None, warning: Some(Tone::Warning), shows: Some(Tone::Warning) },
        NodeRow { error: Some(Tone::Error), warning: Some(Tone::Warning), shows: Some(Tone::Error) },
        NodeRow { error: Some(Tone::Refusal), warning: Some(Tone::Warning), shows: Some(Tone::Refusal) },
        NodeRow { error: Some(Tone::Warning), warning: Some(Tone::Error), shows: Some(Tone::Error) },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let state = NodeHealth { error: row.error.map(notice), warning: row.warning.map(notice) };
        let shown = node_notice(&state).map(|n| n.tone);
        if shown != row.shows {
            failures.push(format!(
                "error {:?}, warning {:?}: shows {shown:?}, want {:?}",
                row.error, row.warning, row.shows
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    let tie = NodeHealth {
        error: Some(Notice { tone: Tone::Error, phrase: Phrase::new(key!("test-error")) }),
        warning: Some(Notice { tone: Tone::Error, phrase: Phrase::new(key!("test-warning")) }),
    };
    assert_eq!(node_notice(&tie), tie.error, "on a tie the error slot is shown");
}

/// One report of a rebuild and what its end must say: the tone and the key, or nothing.
struct EndRow {
    what: &'static str,
    report: RebuildReport,
    says: Option<Said>,
}

/// What a notice says, as far as the rule decides it.
#[derive(Debug, PartialEq)]
struct Said {
    tone: Tone,
    key: MessageKey,
}

fn says(tone: Tone, key: Key) -> Said {
    Said { tone, key: MessageKey::Builtin(key) }
}

#[test]
fn every_end_of_a_rebuild_says_one_notice_by_the_heaviest_thing_it_has_to_tell() {
    let mut ids = IdAlloc::past(1, None);
    let refusal = || Refusal { cause: RefusalCode::Structure(StructureRefusal::Root), at: RefusalPlace::Whole };
    let mut failure = || NodeFailure { node: ids.fresh::<Node>(), refusal: refusal() };
    let one_failed = vec![failure()];
    let two_failed = vec![failure(), failure()];
    let rows = vec![
        EndRow { what: "nothing built", report: RebuildReport::default(), says: None },
        EndRow { what: "built", report: RebuildReport { built: 3, ..RebuildReport::default() }, says: None },
        EndRow {
            what: "stopped",
            report: RebuildReport { built: 3, ended: RebuildEnd::Stopped, ..RebuildReport::default() },
            says: Some(says(Tone::Warning, key!("io-rebuild-cancelled"))),
        },
        EndRow {
            what: "found by place",
            report: RebuildReport { built: 3, found_by_place: 2, ..RebuildReport::default() },
            says: Some(says(Tone::Warning, key!("rebuild-found-by-place-count"))),
        },
        EndRow {
            what: "one node failed",
            report: RebuildReport { built: 3, failed: one_failed, found_by_place: 2, ..RebuildReport::default() },
            says: Some(says(Tone::Warning, key!("rebuild-node-failed"))),
        },
        EndRow {
            what: "nodes failed",
            report: RebuildReport { failed: two_failed, ended: RebuildEnd::Stopped, ..RebuildReport::default() },
            says: Some(says(Tone::Warning, key!("rebuild-nodes-failed"))),
        },
        EndRow {
            what: "not run",
            report: RebuildReport {
                built: 3,
                ended: RebuildEnd::Failed { refusal: refusal() },
                ..RebuildReport::default()
            },
            says: Some(says(Tone::Error, key!("rebuild-not-run"))),
        },
        EndRow {
            what: "unwound",
            report: RebuildReport { built: 3, ended: RebuildEnd::Panicked, ..RebuildReport::default() },
            says: Some(says(Tone::Error, key!("rebuild-panicked"))),
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let got = rebuild_said(&row.report).map(|n| Said { tone: n.tone, key: n.phrase.key });
        if got != row.says {
            failures.push(format!("{}: says {got:?}, want {:?}", row.what, row.says));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

fn document(name: &str) -> Document {
    let mut ids = IdAlloc::past(1, None);
    let root = ComponentRec {
        id: ids.fresh(),
        name: Name::Given(name.to_owned()),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: qymcad_doc::HiddenInContext::default(),
    };
    Document::new(root).expect("a root assembly makes a document")
}

/// Every value takes any real number within a million either way; a run settles nothing.
struct Plain;

impl SpecSource for Plain {
    fn spec(&self, _view: DocView<'_>, _key: &ValueKey) -> ValueSpec {
        ValueSpec {
            quantity: Quantity::Plain,
            range: Range::new(-1.0e6..=1.0e6).expect("a range"),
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

/// The history of `doc`, with parameter `a = 1` and parameter `b = a * 2` added and then `a` removed, so `b` reads a
/// name that has no value: one value fault.
fn with_value_fault(doc: Document) -> History {
    let mut history = History::new(doc, UndoCap::FACTORY, &Plain);
    let name = |n: &str| Ident::new(n).expect("a name");
    let step = || OpName::new(Phrase::new(key!("op-test")));
    let mut a = None;
    history
        .run(step(), &Plain, &mut |edit| {
            let first = add_param(edit, name("a"), ValueInput::Literal(1.0), &Plain)?;
            a = Some(first);
            let formula = Formula::parse("a * 2").expect("a formula");
            add_param(edit, name("b"), ValueInput::Formula(formula), &Plain).map(|_| ())
        })
        .expect("two parameters");
    let a = a.expect("the first parameter");
    history.run(step(), &Plain, &mut |edit| remove_param(edit, a)).expect("the first parameter removed");
    history
}

#[test]
fn the_fault_list_holds_the_audit_and_the_value_faults_and_is_remembered_by_content_and_rebuild() {
    let first = document("first");
    let found = first.audit();
    let history = with_value_fault(first);
    let state = history.head().clone();
    let derived = Derived::empty();
    let mut cache = FaultCache::default();
    let rows = faults(&state, &derived, &[], &mut cache);
    let values: Vec<&FaultRow> = rows.iter().filter(|r| matches!(r.source, FaultSource::Value { .. })).collect();
    assert_eq!(values.len(), 1, "the parameter reading a removed name is listed: {rows:#?}");
    let audits = rows.iter().filter(|r| matches!(r.source, FaultSource::Audit { .. })).count();
    assert_eq!(audits, found.len(), "every fault of the check is listed");
    for pair in rows.windows(2) {
        assert!(pair[0].notice.tone >= pair[1].notice.tone, "heaviest first: {rows:#?}");
    }

    let again = faults(&state, &derived, &[], &mut cache);
    assert!(Arc::ptr_eq(&rows, &again), "an unchanged document and rebuild read the remembered list");
    let rebuilt = derived.with_report(RebuildReport::default());
    let other = document("second");
    let other_state = History::new(other, UndoCap::FACTORY, &Plain).head().clone();
    assert!(!Arc::ptr_eq(&rows, &faults(&other_state, &rebuilt, &[], &mut cache)), "another document is checked again");
    assert_eq!(faults(&other_state, &rebuilt, &[], &mut cache).len(), other_state.view().doc().audit().len());
}
