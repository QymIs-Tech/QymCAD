//! The history the session moves: the sketch scope as it is read, and a step taken back without a redo.

use qymcad_doc::{AnyId, Id, ItemRef, SketchRec, UndoOutcome};
use qymcad_ops::{LineBy, Shape, Spot};
use qymcad_select::{NoRows, Picked, SelectionChange, SelectionOp};
use qymcad_session::{SketchScopeChange, SketchScoped};

use qymcad_math::Point2;

use crate::bench::{Bench, Circle};

/// A change of the scope and the sketch the scope holds after it.
struct Row {
    change: SketchScopeChange,
    open: Option<Id<SketchRec>>,
}

/// The scope read is the scope the history holds, after every change of it: none, entered, a second sketch refused
/// while one is open, left.
#[test]
fn the_sketch_scope_is_read_as_the_history_holds_it() {
    let mut bench = Bench::new("scope");
    let first = bench.sketch();
    let second = bench.sketch();
    assert_eq!(bench.session.read().sketch_scope(), None);
    let rows = [
        Row { change: SketchScopeChange::Enter(first), open: Some(first) },
        Row { change: SketchScopeChange::Enter(second), open: Some(first) },
        Row { change: SketchScopeChange::Leave, open: None },
        Row { change: SketchScopeChange::Enter(second), open: Some(second) },
        Row { change: SketchScopeChange::Leave, open: None },
    ];
    for row in rows {
        let _scoped = bench.session.sketch_scope(row.change);
        assert_eq!(bench.session.read().sketch_scope(), row.open, "after {:?}", row.change);
    }
}

/// A step taken back leaves the revision before it and the steps under it, with nothing to redo - not even a step
/// undone before it, which was made over it; inside a sketch it never takes a step from under the sketch.
#[test]
fn a_step_taken_back_is_forgotten_and_leaves_no_redo() {
    let mut bench = Bench::new("take-back");
    let empty = bench.session.read().head().key;
    bench.param("a", 1.0);
    let after_a = bench.session.read().head().key;
    bench.param("b", 2.0);
    assert!(matches!(bench.session.take_back(), UndoOutcome::Undone { .. }));
    assert_eq!(bench.session.read().head().key, after_a);
    assert!(bench.session.read().names().redo.is_empty(), "nothing to redo");
    assert_eq!(bench.session.read().names().undo.len(), 1, "the step under it stays");

    bench.param("c", 3.0);
    let _undone = bench.session.undo();
    assert_eq!(bench.session.read().names().redo.len(), 1);
    assert!(matches!(bench.session.take_back(), UndoOutcome::Undone { .. }));
    assert!(bench.session.read().names().redo.is_empty(), "a step undone over the step taken back goes with it");
    assert_eq!(bench.session.read().head().key, empty);
    assert_eq!(bench.session.take_back(), UndoOutcome::Nothing);

    let sketch = bench.sketch();
    let floor = bench.session.read().head().key;
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    assert_eq!(bench.session.take_back(), UndoOutcome::AtSketchFloor);
    assert_eq!(bench.session.read().head().key, floor);
}

/// A DRAFT A GESTURE LAYS IS CHECKED AGAINST THE HEAD, the revision every step of the gesture and the Apply lay it on:
/// a diameter given to a free circle and laid in a gesture, as the box of a shape tries a size typed, is checked and
/// shown again on every keystroke, and each next value of the same diameter is checked as a new dimension, never
/// against the pending revision that holds the one tried before; the gesture finished, it is one step.
#[test]
fn a_draft_laid_in_a_gesture_is_checked_against_the_head_it_is_laid_on() {
    use qymcad_doc::{ConstraintKind, DimLabel, DimMode, EntityKind, LabelAlong, LabelStand, RoundSize, ValueInput};
    use qymcad_ops::{AddDimension, HeldSize, OpDoor, OpRequest, Preview, SketchOp};
    use qymcad_session::{GestureStep, OpOutcome};

    let mut bench = Bench::new("gesture-checked-on-the-head");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 10.0 });
    let centre = bench
        .session
        .read()
        .doc()
        .sketch(sketch)
        .and_then(|held| {
            held.entities.iter().find_map(|e| match e.kind {
                EntityKind::Circle { centre, .. } => Some(centre),
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                    None
                }
            })
        })
        .expect("the circle drawn");
    let steps = bench.session.read().names().undo.len();
    let diameter = |value: f64| {
        OpRequest::Sketch(SketchOp::Dimension(AddDimension {
            sketch,
            kind: ConstraintKind::Diameter { centre, size: RoundSize::Diameter },
            value: ValueInput::Literal(value),
            mode: DimMode::Driving,
            label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
            name: None,
            if_held: HeldSize::Refused,
        }))
    };
    let mut faults = Vec::new();
    for (k, value) in [30.0, 40.0, 50.0].into_iter().enumerate() {
        let request = diameter(value);
        if let Some(refusal) = bench.session.check(&request) {
            faults.push(format!("the diameter {value} refused while the gesture is open: {refusal:?}"));
        }
        let step = if k == 0 { GestureStep::Begin(request.clone()) } else { GestureStep::Update(request.clone()) };
        let shown = bench.session.gesture(step);
        if !matches!(shown, OpOutcome::Pending) {
            faults.push(format!("the diameter {value} not shown in the gesture: {shown:?}"));
        }
        if !matches!(bench.session.preview(&request), Preview::Shown) {
            faults.push(format!("the diameter {value} previewed otherwise than shown"));
        }
    }
    let finished = bench.session.gesture(GestureStep::Finish);
    assert!(matches!(finished, OpOutcome::Done { .. }), "the gesture finished: {finished:?}");
    assert_eq!(bench.session.read().names().undo.len(), steps + 1, "the gesture is one step");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// How a sketch stands when it is entered.
#[derive(Clone, Copy, Debug)]
enum Entered {
    /// Right after the step that made it.
    JustMade,
    /// After another step made over it.
    MadeBefore,
}

/// INSIDE A SKETCH, UNDO TAKES THE SKETCH'S OWN STEPS AND STOPS AT ITS FLOOR, whether the sketch was just made or made
/// before another step: the sketch and what stood before it stay while it is open. A square drawn, then undo until it
/// stops.
#[test]
fn inside_a_sketch_undo_takes_its_own_steps_and_stops_at_its_floor() {
    for entered in [Entered::JustMade, Entered::MadeBefore] {
        let mut bench = Bench::new("new-sketch-undo");
        let sketch = bench.sketch();
        if let Entered::MadeBefore = entered {
            bench.param("a", 1.0);
        }
        assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
        bench.square(sketch, 5.0);
        assert_eq!(bench.session.read().names().undo.len(), 1, "{entered:?}: only the square is listed");
        let first = bench.session.undo();
        assert!(matches!(first, UndoOutcome::Undone { .. }), "{entered:?}: the square taken back, {first:?}");
        assert_eq!(bench.session.undo(), UndoOutcome::AtSketchFloor, "{entered:?}: undo stops at the floor");
        assert!(bench.session.read().doc().sketch(sketch).is_some(), "{entered:?}: the sketch stays");
        assert_eq!(bench.session.read().sketch_scope(), Some(sketch), "{entered:?}: the sketch stays open");
    }
}

/// THE UNDO CAP CHANGED IN THE SETTINGS HOLDS AT ONCE, and the session reads back the settings it works by: three steps
/// under a cap of two leave two to undo.
#[test]
fn a_cap_changed_in_the_settings_holds_at_once_and_is_read_back() {
    let mut bench = Bench::new("cap-changed");
    let general = qymcad_settings::GeneralSettings {
        undo_cap: qymcad_settings::UndoCap(2),
        autosave: qymcad_settings::AutosaveEvery::Never,
        ..qymcad_settings::GeneralSettings::default()
    };
    bench.session.settings_changed(general.clone());
    assert_eq!(bench.session.read().general(), &general, "the settings the session works by");
    for name in ["a", "b", "c"] {
        bench.param(name, 1.0);
    }
    let undone: Vec<bool> = (0..3).map(|_| matches!(bench.session.undo(), UndoOutcome::Undone { .. })).collect();
    assert_eq!(undone, [true, true, false], "the steps undone under a cap of two");
}

/// The key of the status line of the board.
fn status_key(bench: &Bench) -> Option<&'static str> {
    let status = bench.session.read().board().status()?;
    match &status.phrase.key {
        qymcad_phrase::MessageKey::Builtin(key) => Some(key.as_str()),
        qymcad_phrase::MessageKey::Plugin(_) => None,
    }
}

/// AN UNDO AND A REDO SAY WHAT THEY DID, as the released window said them ("Undone: ...", "Redone: ..."), the undo of
/// the step that made a sketch just made too; an undo at the first step of a sketch made before another step is refused
/// in words; an undo with nothing to undo says nothing.
#[test]
fn an_undo_and_a_redo_say_the_step_by_its_name_and_the_floor_of_a_sketch_is_refused() {
    let mut bench = Bench::new("undo-said");
    bench.param("a", 1.0);
    bench.session.new_event();
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }));
    assert_eq!(status_key(&bench), Some("session-undone"));
    bench.session.new_event();
    assert!(matches!(bench.session.redo(), UndoOutcome::Redone { .. }));
    assert_eq!(status_key(&bench), Some("session-redone"));
    let made = bench.sketch();
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(made)), SketchScoped::Entered);
    bench.session.new_event();
    assert_eq!(bench.session.undo(), UndoOutcome::AtSketchFloor, "a sketch just made stays");
    assert_eq!(status_key(&bench), Some("session-sketch-undo-floor"));
    let _left = bench.session.sketch_scope(SketchScopeChange::Leave);
    let sketch = bench.sketch();
    bench.param("b", 1.0);
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    bench.session.new_event();
    assert_eq!(bench.session.undo(), UndoOutcome::AtSketchFloor);
    assert_eq!(status_key(&bench), Some("session-sketch-undo-floor"));
    let tone = bench.session.read().board().status().map(|status| status.tone);
    assert_eq!(tone, Some(qymcad_phrase::Tone::Refusal));
    let mut empty = Bench::new("undo-nothing");
    empty.session.new_event();
    assert_eq!(empty.session.undo(), UndoOutcome::Nothing);
    assert_eq!(status_key(&empty), None, "an undo with nothing to undo said something");
}

/// What a sketch left does in a case: drawn in or left untouched.
#[derive(Clone, Copy, Debug)]
enum InTheSketch {
    Untouched,
    LineDrawn,
}

/// A NEW SKETCH LEFT UNTOUCHED IS WITHDRAWN, ONE DRAWN IN STAYS, AND WHAT WAS PICKED IN IT IS LET GO: a sketch made and
/// entered at once - left untouched, it is gone and no step stands for it; a line drawn and picked in it, then left, the
/// sketch stands as one step, selected, and the line is no longer picked. Reported behaviour: Esc on a sketch just made
/// left an empty sketch in the history, and the lines picked in a sketch stood selected after it was finished.
#[test]
fn a_new_sketch_left_untouched_is_withdrawn_and_one_drawn_in_stays_its_picks_let_go() {
    let mut faults = Vec::new();
    for case in [InTheSketch::Untouched, InTheSketch::LineDrawn] {
        let mut bench = Bench::new("sketch-withdrawn");
        let steps_before = bench.session.read().names().undo.len();
        let sketch = bench.sketch();
        let _entered = bench.session.sketch_scope(SketchScopeChange::Enter(sketch));
        if let InTheSketch::LineDrawn = case {
            let line = Shape::Line(LineBy {
                from: Spot::At(Point2 { x: 0.0, y: 0.0 }),
                to: Spot::At(Point2 { x: 10.0, y: 0.0 }),
            });
            let made = bench.draw(sketch, line);
            let picks: Vec<Picked> = made
                .into_iter()
                .filter(|id| matches!(id, AnyId::Entity(_)))
                .map(|id| Picked::whole(ItemRef::Record(id)))
                .collect();
            bench.session.select(SelectionChange::of(SelectionOp::Replace, picks), &NoRows);
        }
        let left = bench.session.sketch_scope(SketchScopeChange::Leave);
        // opened again and left untouched: a sketch drawn in is no sketch opened by mistake, whatever step made it
        let _again = bench.session.sketch_scope(SketchScopeChange::Enter(sketch));
        let again = bench.session.sketch_scope(SketchScopeChange::Leave);
        let read = bench.session.read();
        let stands = read.doc().sketch(sketch).is_some();
        let steps = read.names().undo.len() - steps_before;
        let picked: Vec<ItemRef> = read.selection().items().iter().map(|p| p.item).collect();
        let lines_picked = picked.iter().any(|item| matches!(item, ItemRef::Record(AnyId::Entity(_))));
        let right = match case {
            InTheSketch::Untouched => left == SketchScoped::Withdrawn && !stands && steps == 0,
            InTheSketch::LineDrawn => {
                matches!(left, SketchScoped::Folded { .. })
                    && again == SketchScoped::LeftUnchanged
                    && stands
                    && steps == 1
                    && !lines_picked
            }
        };
        if !right {
            faults.push(format!(
                "{case:?}: {left:?} then {again:?}, the sketch stands {stands}, {steps} steps, picked {picked:?}"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
