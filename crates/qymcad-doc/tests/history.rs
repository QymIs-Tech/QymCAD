//! The history contract, as one scripted table: runs that change, change nothing or are refused; undo and redo;
//! gestures updated, finished, dropped by undo and cancelled; a sketch scope entered and left, with its floor; the cap
//! lowered under an open sketch scope. After every row: what the action answered, the undo and redo names, the head key
//! against a reference of keys, the committed key against the key from scratch, what is shown while a gesture is open.
//! Over the whole run: every id handed out is greater than every id before it, undo or not.

use std::collections::BTreeMap;
use std::num::NonZeroU16;
use std::sync::Arc;

use qymcad_doc::{
    AutoName, Committed, ComponentKind, ComponentRec, DocKey, DocView, Document, Edit, GestureId, Grounding, History,
    Id, IdAlloc, Name, NameKind, OpName, ParamRec, Refusal, RefusalCode, RefusalPlace, Settle, SketchEntered,
    SketchRec, SpecSource, StructureRefusal, UndoCap, UndoOutcome, Value, ValueKey, Visibility,
};
use qymcad_math::Placement;
use qymcad_phrase::{Arg, Phrase, key};
use qymcad_value::{Ident, NumberKind, Quantity, Range, ValueSpec, ZeroRule};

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

fn step(text: &str) -> OpName {
    OpName::new(Phrase::new(key!("op-test")).with("step", Arg::Text(text.to_owned())))
}

/// An action on the history.
#[derive(Clone, Copy, Debug)]
enum Act {
    /// A run that adds a parameter.
    Run(&'static str),
    /// A run whose body writes nothing.
    Nothing(&'static str),
    /// A run whose body writes, then refuses.
    Refused(&'static str),
    Undo,
    Redo,
    Begin(&'static str),
    /// A gesture update that puts the parameter of the open gesture (`g_<its label>`) at this value, on the revision
    /// the gesture began on. Each gesture has a parameter of its own: the one a finished gesture committed stands in
    /// the head, and a second of the same name is refused.
    Update(f64),
    Finish,
    Cancel,
    Enter,
    Leave(&'static str),
    Cap(u16),
}

/// What an action answered.
#[derive(Clone, Debug, PartialEq)]
enum Seen {
    Step(OpName),
    Unchanged,
    Refused,
    Undone(OpName),
    Redone(OpName),
    Nothing,
    Floor,
    Dropped(OpName),
    Pending,
    Quiet,
}

struct Row {
    act: Act,
    seen: Seen,
    undo: &'static [&'static str],
    redo: &'static [&'static str],
}

/// The keys around one step, for the reference.
#[derive(Clone, Copy, Debug)]
struct StepKeys {
    before: DocKey,
    after: DocKey,
}

struct World {
    history: History,
    sketch: Id<SketchRec>,
    gesture: Option<GestureId>,
    /// The name of the parameter the open gesture tries.
    tried: String,
    made: u32,
    ids: Vec<u64>,
    entry: Option<DocKey>,
}

fn param(edit: &mut Edit<'_>, ids: &mut Vec<u64>, name: &str, number: f64) -> Result<(), Refusal> {
    let id = edit.new_id::<ParamRec>();
    ids.push(id.raw());
    let made =
        ParamRec { id, name: Ident::new(name).expect("a name"), value: Value::literal(number), comment: String::new() };
    edit.params().insert(made)?;
    Ok(())
}

fn gone() -> Refusal {
    Refusal { cause: RefusalCode::Structure(StructureRefusal::Gone), at: RefusalPlace::Whole }
}

fn committed(result: Result<Committed, Refusal>) -> Seen {
    match result {
        Ok(Committed::Step { name, .. }) => Seen::Step(name),
        Ok(Committed::Unchanged) => Seen::Unchanged,
        Err(_) => Seen::Refused,
    }
}

fn undone(outcome: UndoOutcome) -> Seen {
    match outcome {
        UndoOutcome::Undone { name } => Seen::Undone(name),
        UndoOutcome::Redone { name } => Seen::Redone(name),
        UndoOutcome::Nothing => Seen::Nothing,
        UndoOutcome::AtSketchFloor => Seen::Floor,
        UndoOutcome::GestureDropped { name } => Seen::Dropped(name),
    }
}

fn perform(world: &mut World, act: Act) -> Seen {
    let World { history, sketch, gesture, tried, made, ids, entry } = world;
    match act {
        Act::Run(label) => {
            *made += 1;
            let name = format!("p{made}");
            let ran = history.run::<()>(step(label), &Plain, &mut |edit| param(edit, ids, &name, 1.0));
            committed(ran.map(|r| r.committed))
        }
        Act::Nothing(label) => {
            committed(history.run::<()>(step(label), &Plain, &mut |_edit| Ok(())).map(|r| r.committed))
        }
        Act::Refused(label) => {
            let ran = history.run::<()>(step(label), &Plain, &mut |edit| {
                param(edit, ids, "refused", 1.0)?;
                Err(gone())
            });
            committed(ran.map(|r| r.committed))
        }
        Act::Undo => undone(history.undo()),
        Act::Redo => undone(history.redo()),
        Act::Begin(label) => {
            *tried = format!("g_{label}");
            *gesture = Some(history.gesture_begin(step(label)));
            Seen::Quiet
        }
        Act::Update(number) => {
            let Some(id) = *gesture else { return Seen::Refused };
            match history.gesture_update::<()>(id, &Plain, &mut |edit| param(edit, ids, tried, number)) {
                Ok(_) => Seen::Pending,
                Err(_) => Seen::Refused,
            }
        }
        Act::Finish => match gesture.take() {
            Some(id) => committed(Ok(history.gesture_finish(id))),
            None => Seen::Nothing,
        },
        Act::Cancel => {
            if let Some(id) = gesture.take() {
                history.gesture_cancel(id);
            }
            Seen::Quiet
        }
        Act::Enter => {
            *entry = Some(history.head().key);
            match history.enter_sketch(*sketch) {
                SketchEntered::Entered => Seen::Quiet,
                SketchEntered::AlreadyIn { .. } => Seen::Nothing,
            }
        }
        Act::Leave(label) => committed(Ok(history.leave_sketch(step(label)))),
        Act::Cap(steps) => {
            history.set_cap(UndoCap { steps: NonZeroU16::new(steps).expect("a cap above zero") });
            Seen::Quiet
        }
    }
}

fn start() -> World {
    let root = ComponentRec {
        id: IdAlloc::past(1, None).fresh(),
        name: Name::Auto(AutoName { kind: NameKind::Assembly, ordinal: 1 }),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
    };
    World {
        history: History::new(Document::new(root).expect("a root assembly"), UndoCap::FACTORY, &Plain),
        sketch: IdAlloc::past(1_000_000, None).fresh(),
        gesture: None,
        tried: String::new(),
        made: 0,
        ids: Vec::new(),
        entry: None,
    }
}

fn script() -> Vec<Row> {
    use Act::{Begin, Cancel, Cap, Enter, Finish, Leave, Nothing, Redo, Refused, Run, Undo, Update};
    vec![
        Row { act: Run("a"), seen: Seen::Step(step("a")), undo: &["a"], redo: &[] },
        Row { act: Run("b"), seen: Seen::Step(step("b")), undo: &["b", "a"], redo: &[] },
        Row { act: Nothing("nothing"), seen: Seen::Unchanged, undo: &["b", "a"], redo: &[] },
        Row { act: Refused("refused"), seen: Seen::Refused, undo: &["b", "a"], redo: &[] },
        Row { act: Undo, seen: Seen::Undone(step("b")), undo: &["a"], redo: &["b"] },
        Row { act: Redo, seen: Seen::Redone(step("b")), undo: &["b", "a"], redo: &[] },
        Row { act: Undo, seen: Seen::Undone(step("b")), undo: &["a"], redo: &["b"] },
        Row { act: Run("c"), seen: Seen::Step(step("c")), undo: &["c", "a"], redo: &[] },
        Row { act: Redo, seen: Seen::Nothing, undo: &["c", "a"], redo: &[] },
        Row { act: Begin("drag"), seen: Seen::Quiet, undo: &["c", "a"], redo: &[] },
        Row { act: Update(1.0), seen: Seen::Pending, undo: &["c", "a"], redo: &[] },
        Row { act: Update(2.0), seen: Seen::Pending, undo: &["c", "a"], redo: &[] },
        Row { act: Update(3.0), seen: Seen::Pending, undo: &["c", "a"], redo: &[] },
        Row { act: Finish, seen: Seen::Step(step("drag")), undo: &["drag", "c", "a"], redo: &[] },
        Row { act: Begin("dropped"), seen: Seen::Quiet, undo: &["drag", "c", "a"], redo: &[] },
        Row { act: Update(5.0), seen: Seen::Pending, undo: &["drag", "c", "a"], redo: &[] },
        Row { act: Undo, seen: Seen::Dropped(step("dropped")), undo: &["drag", "c", "a"], redo: &[] },
        Row { act: Begin("cancelled"), seen: Seen::Quiet, undo: &["drag", "c", "a"], redo: &[] },
        Row { act: Update(6.0), seen: Seen::Pending, undo: &["drag", "c", "a"], redo: &[] },
        Row { act: Cancel, seen: Seen::Quiet, undo: &["drag", "c", "a"], redo: &[] },
        Row { act: Enter, seen: Seen::Quiet, undo: &[], redo: &[] },
        Row { act: Run("s1"), seen: Seen::Step(step("s1")), undo: &["s1"], redo: &[] },
        Row { act: Run("s2"), seen: Seen::Step(step("s2")), undo: &["s2", "s1"], redo: &[] },
        Row { act: Undo, seen: Seen::Undone(step("s2")), undo: &["s1"], redo: &["s2"] },
        Row { act: Undo, seen: Seen::Undone(step("s1")), undo: &[], redo: &["s1", "s2"] },
        Row { act: Undo, seen: Seen::Floor, undo: &[], redo: &["s1", "s2"] },
        Row { act: Redo, seen: Seen::Redone(step("s1")), undo: &["s1"], redo: &["s2"] },
        Row {
            act: Leave("sketch one"),
            seen: Seen::Step(step("sketch one")),
            undo: &["sketch one", "drag", "c", "a"],
            redo: &[],
        },
        Row { act: Undo, seen: Seen::Undone(step("sketch one")), undo: &["drag", "c", "a"], redo: &["sketch one"] },
        Row { act: Enter, seen: Seen::Quiet, undo: &[], redo: &[] },
        Row { act: Leave("untouched"), seen: Seen::Unchanged, undo: &["drag", "c", "a"], redo: &["sketch one"] },
        Row { act: Redo, seen: Seen::Redone(step("sketch one")), undo: &["sketch one", "drag", "c", "a"], redo: &[] },
        Row { act: Cap(2), seen: Seen::Quiet, undo: &["sketch one", "drag"], redo: &[] },
        Row { act: Enter, seen: Seen::Quiet, undo: &[], redo: &[] },
        Row { act: Run("s3"), seen: Seen::Step(step("s3")), undo: &["s3"], redo: &[] },
        Row { act: Run("s4"), seen: Seen::Step(step("s4")), undo: &["s4", "s3"], redo: &[] },
        Row { act: Run("s5"), seen: Seen::Step(step("s5")), undo: &["s5", "s4"], redo: &[] },
        Row { act: Undo, seen: Seen::Undone(step("s5")), undo: &["s4"], redo: &["s5"] },
        Row { act: Undo, seen: Seen::Undone(step("s4")), undo: &[], redo: &["s4", "s5"] },
        Row { act: Undo, seen: Seen::Floor, undo: &[], redo: &["s4", "s5"] },
        Row { act: Leave("sketch two"), seen: Seen::Step(step("sketch two")), undo: &["sketch two"], redo: &[] },
        Row { act: Undo, seen: Seen::Undone(step("sketch two")), undo: &[], redo: &["sketch two"] },
        Row { act: Undo, seen: Seen::Nothing, undo: &[], redo: &["sketch two"] },
    ]
}

fn names(list: &[&str]) -> Vec<OpName> {
    list.iter().map(|text| step(text)).collect()
}

#[test]
fn the_history_follows_the_script_row_by_row() {
    let mut world = start();
    let mut keys: BTreeMap<String, StepKeys> = BTreeMap::new();
    let mut faults = Vec::new();
    for (number, row) in script().into_iter().enumerate() {
        let before = world.history.head().clone();
        let seen = perform(&mut world, row.act);
        let at = format!("row {number} {:?}", row.act);
        if seen != row.seen {
            faults.push(format!("{at}: answered {seen:?}, expected {:?}", row.seen));
        }
        let listed = world.history.names();
        if listed.undo != names(row.undo) {
            faults.push(format!("{at}: undo names {:?}", listed.undo));
        }
        if listed.redo != names(row.redo) {
            faults.push(format!("{at}: redo names {:?}", listed.redo));
        }
        let head = world.history.head().clone();
        match &seen {
            Seen::Step(name) => {
                let from = if let Act::Leave(_) = row.act { world.entry.unwrap_or(before.key) } else { before.key };
                if head.key == from {
                    faults.push(format!("{at}: a step that did not move the key"));
                }
                keys.insert(format!("{name:?}"), StepKeys { before: from, after: head.key });
            }
            Seen::Undone(name) => match keys.get(&format!("{name:?}")) {
                Some(step_keys) if step_keys.before == head.key => {}
                Some(_) | None => faults.push(format!("{at}: undo did not bring back the key before the step")),
            },
            Seen::Redone(name) => match keys.get(&format!("{name:?}")) {
                Some(step_keys) if step_keys.after == head.key => {}
                Some(_) | None => faults.push(format!("{at}: redo did not bring back the key after the step")),
            },
            Seen::Unchanged
            | Seen::Refused
            | Seen::Nothing
            | Seen::Floor
            | Seen::Dropped(_)
            | Seen::Pending
            | Seen::Quiet => {
                if head.key != before.key || !Arc::ptr_eq(&head.doc, &before.doc) {
                    faults.push(format!("{at}: the head changed"));
                }
            }
        }
        if head.key != head.doc.authored_key() {
            faults.push(format!("{at}: the committed key differs from the key from scratch"));
        }
        let shown = world.history.shown();
        match world.history.gesture() {
            Some(open) => {
                if shown.rev != open.pending.rev {
                    faults.push(format!("{at}: a gesture is open and its pending revision is not shown"));
                }
                let tried = shown.view().params().iter().filter(|p| p.name.as_str() == world.tried).count();
                let expected = usize::from(shown.rev != head.rev);
                if tried != expected {
                    faults.push(format!("{at}: the pending revision holds {tried} tried parameters, not {expected}"));
                }
            }
            None => {
                if shown.rev != head.rev {
                    faults.push(format!("{at}: no gesture is open and the shown revision is not the head"));
                }
            }
        }
    }
    let rising = world.ids.windows(2).all(|pair| pair[0] < pair[1]);
    if !rising {
        faults.push(format!("an id was handed out twice or went back: {:?}", world.ids));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_refused_run_keeps_the_head_revision_and_every_step() {
    let mut world = start();
    assert_eq!(perform(&mut world, Act::Run("a")), Seen::Step(step("a")));
    let head = world.history.head().clone();
    let listed = world.history.names();
    assert_eq!(perform(&mut world, Act::Refused("no")), Seen::Refused);
    assert!(Arc::ptr_eq(&world.history.head().doc, &head.doc));
    assert_eq!(world.history.head().rev, head.rev);
    assert_eq!(world.history.names(), listed);
}

#[test]
fn a_run_while_a_gesture_is_open_commits_the_gesture_first() {
    let mut world = start();
    assert_eq!(perform(&mut world, Act::Begin("drag")), Seen::Quiet);
    assert_eq!(perform(&mut world, Act::Update(1.0)), Seen::Pending);
    assert_eq!(perform(&mut world, Act::Run("after")), Seen::Step(step("after")));
    assert_eq!(world.history.names().undo, names(&["after", "drag"]));
    assert!(world.history.gesture().is_none());
}

#[test]
fn a_late_update_of_a_closed_gesture_is_refused_and_shows_nothing() {
    let mut world = start();
    assert_eq!(perform(&mut world, Act::Begin("drag")), Seen::Quiet);
    let id = world.gesture.expect("a gesture");
    assert_eq!(perform(&mut world, Act::Cancel), Seen::Quiet);
    let head = world.history.head().clone();
    let late = world.history.gesture_update::<()>(id, &Plain, &mut |_edit| Ok(()));
    assert_eq!(late.err().map(|refusal| refusal.cause), Some(RefusalCode::Structure(StructureRefusal::Gone)));
    assert_eq!(world.history.shown().rev, head.rev);
}

/// A follow applies its body to the revision of the last frame: the parameter the first frame made stands in the
/// draft of the second, where an update applied to where the gesture began finds none. The finish steps from where the
/// gesture began, and its undo takes back every frame.
#[test]
fn a_follow_applies_to_the_last_frame_and_finishes_as_one_step() {
    let mut world = start();
    let empty = world.history.head().key;
    let id = world.history.gesture_begin(step("drag"));
    let mut ids = Vec::new();
    let mut seen = Vec::new();
    for number in [1.0, 2.0, 3.0] {
        let followed = world.history.gesture_follow::<()>(id, &Plain, &mut |edit| {
            seen.push(edit.view().params().len());
            param(edit, &mut ids, &format!("f{seen_len}", seen_len = seen.len()), number)
        });
        assert!(followed.is_ok(), "frame {number}");
    }
    assert_eq!(seen, vec![0, 1, 2], "each frame starts from the one before");
    assert_eq!(world.history.shown().view().params().len(), 3);
    assert!(matches!(world.history.gesture_finish(id), Committed::Step { .. }));
    assert_eq!(world.history.names().undo, names(&["drag"]));
    assert!(matches!(world.history.undo(), UndoOutcome::Undone { .. }));
    assert_eq!(world.history.head().key, empty, "one undo takes back every frame");
}

/// A history started from a revision ([`History::from_state`]) holds that revision as it stands - its document shared,
/// its evaluation and its key taken, not worked out again - and a step run on it commits what the same step commits on
/// a history started from a copy of the document: the same key, the same numbers, ids handed out past the document's.
#[test]
fn a_history_started_from_a_revision_runs_a_step_as_one_started_from_its_document() {
    let mut world = start();
    assert_eq!(perform(&mut world, Act::Run("a")), Seen::Step(step("a")));
    assert_eq!(perform(&mut world, Act::Run("b")), Seen::Step(step("b")));
    let head = world.history.head().clone();
    let cap = UndoCap { steps: NonZeroU16::MIN };
    let mut taken = History::from_state(&head, 1, cap);
    assert!(Arc::ptr_eq(&taken.head().doc, &head.doc), "the document is shared, not copied");
    assert!(Arc::ptr_eq(&taken.head().evaluation, &head.evaluation), "the evaluation is taken, not worked out");
    assert_eq!(taken.head().key, head.key);
    let mut copied = History::new(head.doc.as_ref().clone(), cap, &Plain);
    assert_eq!(copied.head().key, head.key);
    let mut ids = Vec::new();
    let mut other = Vec::new();
    let on_taken = taken.run(step("c"), &Plain, &mut |edit| param(edit, &mut ids, "c", 3.0));
    let on_copied = copied.run(step("c"), &Plain, &mut |edit| param(edit, &mut other, "c", 3.0));
    assert!(on_taken.is_ok() && on_copied.is_ok(), "the step commits on both");
    assert_eq!(taken.names(), copied.names());
    assert_eq!(ids, other, "ids are handed out past the document's");
    assert_eq!(taken.head().key, copied.head().key);
    assert_eq!(*taken.head().evaluation, *copied.head().evaluation);
}
