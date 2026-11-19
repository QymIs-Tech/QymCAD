//! The contours a drag of sketch points ends with: the frames of the drag follow one another and find the contours
//! again only round the curves that moved, provisionally; the finish finds them all again from the contours the drag
//! began with. What the drag ends with is what one edit making the same move in one go ends with: the ids the contours
//! kept, their curves, their parents and their marks.

use std::collections::BTreeSet;

use qymcad_doc::{ContourClosure, ContourRec, EntityRec, Id, RegionMark, SketchRec, UndoOutcome};
use qymcad_math::Point2;
use qymcad_ops::{CircleBy, DragPoints, LineBy, OpRequest, RectBy, Shape, SketchOp, Spot};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::{Bench, at, points};

/// A contour as compared: its id where the sketch held it before the drag, else none (a new one), its curves, its
/// parent the same way, how it closes and its mark.
#[derive(Clone, Debug, PartialEq)]
struct Kept {
    id: Option<Id<ContourRec>>,
    curves: BTreeSet<Id<EntityRec>>,
    parent: Parent,
    closure: ContourClosure,
    mark: Option<RegionMark>,
}

/// The parent of a contour as compared.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Parent {
    /// It lies inside no other.
    None,
    /// It lies inside a contour the sketch held before the drag.
    Held(Id<ContourRec>),
    /// It lies inside a new one.
    New,
}

/// The contours of `sketch` as compared, ids not among `before` read as new, in a fixed order.
fn kept(bench: &Bench, sketch: Id<SketchRec>, before: &BTreeSet<Id<ContourRec>>) -> Vec<Kept> {
    let known = |id: Id<ContourRec>| before.contains(&id).then_some(id);
    let mut out: Vec<Kept> = bench.doc(|doc| {
        doc.sketch(sketch)
            .expect("the sketch")
            .contours
            .iter()
            .map(|c| Kept {
                id: known(c.id),
                curves: c.boundary.iter().copied().collect(),
                parent: match c.parent {
                    None => Parent::None,
                    Some(p) => known(p).map_or(Parent::New, Parent::Held),
                },
                closure: c.closure,
                mark: c.mark,
            })
            .collect()
    });
    out.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    out
}

fn ids(bench: &Bench, sketch: Id<SketchRec>) -> BTreeSet<Id<ContourRec>> {
    bench.doc(|doc| doc.sketch(sketch).expect("the sketch").contours.iter().map(|c| c.id).collect())
}

fn drag(sketch: Id<SketchRec>, grip: &[Id<qymcad_doc::SketchPointRec>], to: Point2) -> OpRequest {
    OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: grip.to_vec(), to }))
}

/// A stick above a square frame is dragged down through it and out below it in six frames: in the middle frames it
/// cuts the frame in two, at the end the frame is whole again. The contours the drag ends with are the contours one edit
/// moving the stick there in one go leaves: the frame keeps the id it had, whatever the frames between made of it.
#[test]
fn the_contours_a_drag_ends_with_are_those_of_the_move_made_at_once() {
    let mut bench = Bench::new("drag-contours");
    let sketch = bench.sketch();
    let _frame = bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 20.0, y: 20.0 },
        }),
    );
    let stick = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: -5.0, y: 25.0 }), to: Spot::At(Point2 { x: 25.0, y: 25.0 }) }),
    );
    let grip = points(&stick);
    let from = at(&bench, sketch, grip[0]);
    let before = ids(&bench, sketch);
    let downs = [3.0, 8.0, 13.0, 18.0, 23.0, 28.0];
    for (k, down) in downs.iter().enumerate() {
        let request = drag(sketch, &grip, Point2 { x: from.x, y: from.y - down });
        let step = if k == 0 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        assert!(matches!(bench.session.gesture(step), OpOutcome::Pending), "frame {k}");
    }
    assert!(matches!(bench.session.gesture(GestureStep::Finish), OpOutcome::Done { .. }));
    let dragged = kept(&bench, sketch, &before);
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }));
    assert_eq!(ids(&bench, sketch), before, "the undo brings the contours back");
    let last = downs[downs.len() - 1];
    let _moved = bench.run(&drag(sketch, &grip, Point2 { x: from.x, y: from.y - last }));
    let at_once = kept(&bench, sketch, &before);
    let whole: Vec<&Kept> = dragged.iter().filter(|c| c.closure == ContourClosure::Closed).collect();
    assert_eq!(whole.len(), 1, "the frame is one region again: {dragged:?}");
    assert!(whole.iter().all(|c| c.id.is_some()), "the frame keeps its id: {dragged:?}");
    assert_eq!(dragged, at_once, "the contours of the drag and of the move at once");
}

/// A chord across a circle cuts it into a cap above and the rest below; the chord is dragged down past the centre in
/// five frames, so the cap above grows into the larger piece. Frame by frame the cap's contour would go with the piece
/// above as it grows; the move made at once gives each contour to the piece whose place and size stand nearest its
/// own, the cap's to the small piece below. The drag ends as the move made at once.
#[test]
fn the_pieces_of_a_circle_keep_the_contours_of_the_move_made_at_once() {
    let mut bench = Bench::new("drag-contours-pieces");
    let sketch = bench.sketch();
    let _circle = bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2::ORIGIN), rim: Point2 { x: 10.0, y: 0.0 } }),
    );
    let chord = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: -15.0, y: 5.0 }), to: Spot::At(Point2 { x: 15.0, y: 5.0 }) }),
    );
    let grip = points(&chord);
    let from = at(&bench, sketch, grip[0]);
    let before = ids(&bench, sketch);
    let downs = [2.0, 4.0, 6.0, 8.0, 10.0];
    for (k, down) in downs.iter().enumerate() {
        let request = drag(sketch, &grip, Point2 { x: from.x, y: from.y - down });
        let step = if k == 0 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        assert!(matches!(bench.session.gesture(step), OpOutcome::Pending), "frame {k}");
    }
    assert!(matches!(bench.session.gesture(GestureStep::Finish), OpOutcome::Done { .. }));
    let dragged = kept(&bench, sketch, &before);
    assert!(matches!(bench.session.undo(), UndoOutcome::Undone { .. }));
    let _moved = bench.run(&drag(sketch, &grip, Point2 { x: from.x, y: from.y - 10.0 }));
    let at_once = kept(&bench, sketch, &before);
    assert_eq!(dragged.iter().filter(|c| c.mark.is_some()).count(), 2, "two pieces of one set of curves: {dragged:?}");
    assert_eq!(dragged, at_once, "the contours of the drag and of the move at once");
}
