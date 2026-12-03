//! AN OPEN SKETCH BOUNDS UNDO, AND A SKETCH LEFT IS ONE STEP: undo inside the sketch scope walks only the sketch's
//! own steps and is refused at its floor; leaving the scope folds its steps into one; a sketch left as it was gives
//! the document its redo back.

use qymcad_doc::{AnyId, BasePlane, DocKey, Id, SketchRec, UndoOutcome};
use qymcad_math::{Placement, Point2, Vec3};
use qymcad_ops::{
    AssemblyOp, ContextPath, LineBy, NewComponent, NewSketch, OpRequest, Shape, SketchOp, SketchSeat, Spot,
};
use qymcad_session::{ContextChange, Navigated, SketchScopeChange, SketchScoped};

use crate::bench::Bench;

/// A line drawn: its two ends.
#[derive(Clone, Copy, Debug)]
struct Line {
    from: Point2,
    to: Point2,
}

/// The line `line` drawn in `sketch`.
fn draw_line(bench: &mut Bench, sketch: Id<SketchRec>, line: Line) {
    let _drawn = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(line.from), to: Spot::At(line.to) }));
}

/// How many curves `sketch` holds now; none when it is not in the document.
fn curves(bench: &Bench, sketch: Id<SketchRec>) -> Option<usize> {
    bench.session.read().doc().sketch(sketch).map(|s| s.entities.len())
}

/// The key of the head now.
fn head(bench: &Bench) -> DocKey {
    bench.session.read().head().key
}

/// The three lines a person draws on the top of the block, at x = 5, 15, 25 from y = 5 to y = 25.
fn three_lines() -> [Line; 3] {
    [5.0, 15.0, 25.0].map(|x| Line { from: Point2 { x, y: 5.0 }, to: Point2 { x, y: 25.0 } })
}

/// INSIDE A SKETCH UNDO WALKS ITS OWN STEPS, AND A FINISHED SKETCH IS ONE STEP: a block, a sketch, three lines -
/// three undos take the lines back one by one, a fourth leaves the document as it is and is refused at the floor;
/// three redos bring the lines; the sketch left, its lines are one step, so three undos (the lines, the parameter laid
/// over the sketch, the sketch) give the block before it, and three redos give the whole sketch back.
#[test]
fn inside_a_sketch_undo_walks_its_steps_and_a_sketch_left_is_one_step() {
    let mut bench = Bench::new("ported-undo-in-sketch");
    let _block = bench.block(Vec3 { x: 40.0, y: 40.0, z: 10.0 });
    let built = head(&bench);
    let sketch = bench.sketch();
    bench.param("p", 1.0);
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    let opened = head(&bench);
    for line in three_lines() {
        draw_line(&mut bench, sketch, line);
    }
    let drawn = head(&bench);
    assert_eq!(curves(&bench, sketch), Some(3), "three lines drawn");
    let mut faults = Vec::new();
    for left in [2, 1, 0] {
        let undone = bench.session.undo();
        if !matches!(undone, UndoOutcome::Undone { .. }) || curves(&bench, sketch) != Some(left) {
            let now = curves(&bench, sketch);
            faults.push(format!("an undo in the sketch: {undone:?}, {now:?} lines, {left} expected"));
        }
    }
    let floor = bench.session.undo();
    if floor != UndoOutcome::AtSketchFloor || head(&bench) != opened {
        faults.push(format!("the fourth undo answered {floor:?} and the head moved: {}", head(&bench) != opened));
    }
    for _ in 0..3 {
        let _redone = bench.session.redo();
    }
    if head(&bench) != drawn {
        faults.push(String::from("three redos in the sketch do not give the lines drawn"));
    }
    let _left = bench.session.sketch_scope(SketchScopeChange::Leave);
    let finished = head(&bench);
    bench.settle();
    let _undone = bench.session.undo();
    let _p_undone = bench.session.undo();
    let _sketch_undone = bench.session.undo();
    if head(&bench) != built {
        faults.push(String::from("three undos after the sketch was left do not give the block before it"));
    }
    for _ in 0..3 {
        let _redone = bench.session.redo();
    }
    if head(&bench) != finished {
        faults.push(String::from("the redos after it do not give the whole sketch"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE LINES OF A SKETCH LEFT ARE ONE STEP: a sketch made, a parameter over it, the sketch entered, three lines drawn
/// and the sketch left - the list of undo holds one step more than before the sketch was entered, and one undo takes
/// the three lines away together.
#[test]
fn the_steps_of_a_sketch_left_fold_into_one() {
    let mut bench = Bench::new("ported-sketch-folds");
    let sketch = bench.sketch();
    bench.param("p", 1.0);
    let listed = bench.session.read().names().undo.len();
    let opened = head(&bench);
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    for line in three_lines() {
        draw_line(&mut bench, sketch, line);
    }
    let _left = bench.session.sketch_scope(SketchScopeChange::Leave);
    assert_eq!(bench.session.read().names().undo.len(), listed + 1, "the three lines are one step of the document");
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }));
    assert_eq!(head(&bench), opened, "one undo takes the three lines away together");
    assert_eq!(curves(&bench, sketch), Some(0));
}

/// A SKETCH IN ONE PART DOES NOT UNDO A STEP OF ANOTHER: a block in part A, a new part B stepped into, a sketch in B
/// with a line - four undos take the line back and nothing more; the block of A, part B and its sketch stand.
#[test]
fn a_sketch_in_one_part_does_not_undo_a_step_of_another() {
    let mut bench = Bench::new("ported-sketch-other-part");
    let _block = bench.block(Vec3 { x: 40.0, y: 40.0, z: 10.0 });
    let bodies = bench.session.read().derived().bodies().len();
    let root = bench.session.read().doc().root();
    assert_eq!(bench.session.navigate(ContextChange::To(ContextPath::root())), Navigated::Moved);
    let made = bench
        .run(&OpRequest::Assembly(AssemblyOp::NewPart(NewComponent { parent: root, placement: Placement::IDENTITY })));
    let part_b =
        made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("part B made");
    assert_eq!(bench.session.navigate(ContextChange::Enter(part_b)), Navigated::Moved);
    let new = NewSketch { seat: SketchSeat::World(BasePlane::Xy), part: part_b, origin: Point2::ORIGIN };
    let sketch = bench
        .run(&OpRequest::Sketch(SketchOp::Create(new)))
        .iter()
        .find_map(|id| if let AnyId::Sketch(s) = id { Some(*s) } else { None })
        .expect("a sketch in part B");
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    let opened = head(&bench);
    draw_line(&mut bench, sketch, Line { from: Point2::ORIGIN, to: Point2 { x: 20.0, y: 10.0 } });
    for _ in 0..4 {
        let _undone = bench.session.undo();
    }
    bench.settle();
    let read = bench.session.read();
    assert_eq!(read.head().key, opened, "four undos in the sketch of part B left the document as the sketch opened");
    assert!(read.doc().component(part_b).is_some(), "part B stands");
    assert!(read.doc().sketch(sketch).is_some(), "the sketch of part B stands");
    assert_eq!(read.derived().bodies().len(), bodies, "the block of part A stands");
}

/// A SKETCH LEFT AS IT WAS GIVES THE DOCUMENT ITS REDO BACK: a step undone leaves one redo; inside a sketch entered
/// after it the redo walks the sketch's steps only, so none is offered; the sketch left with nothing done, the
/// document's redo is offered again.
#[test]
fn a_sketch_left_as_it_was_gives_the_document_its_redo_back() {
    let mut bench = Bench::new("ported-sketch-redo-back");
    let sketch = bench.sketch();
    bench.param("p", 1.0);
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }));
    assert_eq!(bench.session.read().names().redo.len(), 1, "the parameter waits to be redone");
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    assert!(bench.session.read().names().redo.is_empty(), "inside the sketch redo walks its own steps only");
    let _left = bench.session.sketch_scope(SketchScopeChange::Leave);
    assert_eq!(bench.session.read().names().redo.len(), 1, "the sketch laid no step: the document's redo is back");
}

/// A SKETCH MADE AND ENTERED AT ONCE IS ONE STEP WITH ITS LINES: a sketch made and stepped into straight away, as the
/// sketch command does, a line drawn: an undo at the floor of the sketch is refused and leaves the sketch; left, the
/// making and the line are one step of the document, named as the making was, and one undo takes the sketch away
/// whole.
#[test]
fn a_sketch_made_and_entered_at_once_is_one_step_with_its_lines() {
    let mut bench = Bench::new("ported-sketch-made-folds");
    let listed = bench.session.read().names().undo.len();
    let before = head(&bench);
    let sketch = bench.sketch();
    let making = bench.session.read().names().undo.first().map(|name| name.phrase.key.clone());
    assert_eq!(bench.session.sketch_scope(SketchScopeChange::Enter(sketch)), SketchScoped::Entered);
    draw_line(&mut bench, sketch, Line { from: Point2::ORIGIN, to: Point2 { x: 20.0, y: 10.0 } });
    let _line_back = bench.session.undo();
    let at_floor = bench.session.undo();
    let mut faults = Vec::new();
    if !matches!(at_floor, UndoOutcome::AtSketchFloor) || bench.session.read().doc().sketch(sketch).is_none() {
        faults.push(format!("an undo at the floor of the sketch answered {at_floor:?} and took its making"));
    }
    draw_line(&mut bench, sketch, Line { from: Point2::ORIGIN, to: Point2 { x: 20.0, y: 10.0 } });
    let _left = bench.session.sketch_scope(SketchScopeChange::Leave);
    let now = bench.session.read().names().undo.len();
    if now != listed + 1 {
        faults.push(format!("the making and the line are {} steps, not one", now - listed));
    }
    let folded = bench.session.read().names().undo.first().map(|name| name.phrase.key.clone());
    if folded != making {
        faults.push(format!("the one step is named {folded:?}, not as the making {making:?}"));
    }
    let _undone = bench.session.undo();
    if head(&bench) != before {
        faults.push("one undo left something of the sketch".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
