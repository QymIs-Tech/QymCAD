//! The free contours: copies of a contour of a sketch laid as free contours (offset each way, mirror, row), two
//! combined, one moved, turned and scaled about its centre, deleted; every request whose numbers are of no use, whose
//! contour is open or gone, refused. The oracle is the area and the box of what stands after each step. Every free
//! contour is a record: the step that lays it names it among what it made, the delete of the tree takes it, undo
//! brings it back, and a document holding it is sound.

use qymcad_doc::{AnyId, FreeContourRec, Id};
use qymcad_math::{Angle, Box2, Length, Point2, Vec2};
use qymcad_ops::{
    CombineHow, ContourFrom, DocOp, FreeCombine, FreeContourOp, FreeDelete, FreeMirror, FreeMove, FreeOffset, FreeRow,
    FreeScale, FreeTurn, MirrorAcross, OffsetWay, OpRequest, RectBy, Shape, SketchContourAt, Spot, delete_request,
};

use crate::bench::Bench;

fn op(op: FreeContourOp) -> OpRequest {
    OpRequest::Doc(DocOp::Contour(op))
}

/// The free contours by id, with their area and their box.
struct Seen {
    id: Id<FreeContourRec>,
    area: f64,
    min: Point2,
    max: Point2,
}

fn seen(bench: &Bench) -> Vec<Seen> {
    bench.doc(|doc| {
        doc.free_contours()
            .iter()
            .map(|record| {
                let contour = record.contour().expect("the curves of a free contour join");
                let Box2::Spanned(span) = contour.bounds() else { panic!("an empty contour") };
                Seen { id: record.id, area: contour.signed_area().abs(), min: span.min, max: span.max }
            })
            .collect()
    })
}

/// A number found and the one wanted.
#[derive(Clone, Copy)]
struct Found {
    got: f64,
    want: f64,
}

/// Whether the number found is the one wanted, to a millionth.
fn near(found: Found) -> bool {
    (found.got - found.want).abs() < 1e-6 * found.want.abs().max(1.0)
}

#[test]
fn every_change_of_the_free_contours_lays_or_rewrites_what_its_numbers_say() {
    let mut bench = Bench::new("free-contours");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 40.0, y: 30.0 },
        }),
    );
    let contour =
        bench.doc(|doc| doc.sketch(sketch).and_then(|s| s.contours.ids().next())).expect("the rectangle's contour");
    let rect = ContourFrom::Sketch(SketchContourAt { sketch, contour });
    // outwards and inwards from the sketch's rectangle: a rounded outline 5 out, a rectangle 5 in
    bench.run(&op(FreeContourOp::Offset(FreeOffset {
        contour: rect,
        distance: Length::mm(5.0),
        way: OffsetWay::Inwards,
    })));
    let inner = seen(&bench);
    assert_eq!(inner.len(), 1);
    assert!(near(Found { got: inner[0].area, want: 30.0 * 20.0 }), "{}", inner[0].area);
    bench.run(&op(FreeContourOp::Offset(FreeOffset {
        contour: rect,
        distance: Length::mm(5.0),
        way: OffsetWay::Outwards,
    })));
    assert!(seen(&bench).iter().any(|s| s.area > 1200.0), "an outward copy encloses more");
    let first = ContourFrom::Free(inner[0].id);
    // a row of three: two copies 50 and 100 to the right
    bench.run(&op(FreeContourOp::Row(FreeRow { contour: first, count: 3, step: Vec2 { x: 50.0, y: 0.0 } })));
    let mins: Vec<f64> =
        seen(&bench).iter().filter(|s| near(Found { got: s.area, want: 600.0 })).map(|s| s.min.x).collect();
    assert!([5.0, 55.0, 105.0].iter().all(|x| mins.iter().any(|m| near(Found { got: *m, want: *x }))), "{mins:?}");
    bench.run(&op(FreeContourOp::Mirror(FreeMirror { contour: first, across: MirrorAcross::Upright })));
    // the inner rectangle moved, turned a quarter about its centre (20, 15), scaled by two about it
    let id = inner[0].id;
    bench.run(&op(FreeContourOp::Move(FreeMove { contour: id, by: Vec2 { x: 0.0, y: 100.0 } })));
    bench.run(&op(FreeContourOp::Turn(FreeTurn { contour: id, by: Angle::degrees(90.0) })));
    bench.run(&op(FreeContourOp::Scale(FreeScale { contour: id, factor: 2.0 })));
    let moved = seen(&bench).into_iter().find(|s| s.id == id).expect("the contour stays");
    assert!(near(Found { got: moved.area, want: 2400.0 }), "{}", moved.area);
    let size = (moved.max.x - moved.min.x, moved.max.y - moved.min.y);
    assert!(near(Found { got: size.0, want: 40.0 }) && near(Found { got: size.1, want: 60.0 }), "{size:?}");
    assert!(
        near(Found { got: moved.min.x + moved.max.x, want: 40.0 })
            && near(Found { got: moved.min.y + moved.max.y, want: 230.0 }),
        "the centre stays"
    );
    // the union of the sketch's rectangle and a copy shifted half over it
    let copy =
        seen(&bench).into_iter().find(|s| near(Found { got: s.min.x, want: 55.0 })).expect("a copy of the row").id;
    bench.run(&op(FreeContourOp::Move(FreeMove { contour: copy, by: Vec2 { x: -35.0, y: 0.0 } })));
    let before = seen(&bench).len();
    bench.run(&op(FreeContourOp::Combine(FreeCombine {
        first: rect,
        second: ContourFrom::Free(copy),
        how: CombineHow::Union,
    })));
    assert_eq!(seen(&bench).len(), before + 1, "the union is laid, the two stay");
    // refused, each for its own reason
    let refusals = [
        FreeContourOp::Row(FreeRow { contour: first, count: 1, step: Vec2 { x: 1.0, y: 0.0 } }),
        FreeContourOp::Scale(FreeScale { contour: id, factor: 0.0 }),
        FreeContourOp::Offset(FreeOffset { contour: first, distance: Length::mm(-1.0), way: OffsetWay::Outwards }),
        FreeContourOp::Offset(FreeOffset { contour: first, distance: Length::mm(50.0), way: OffsetWay::Inwards }),
        FreeContourOp::Combine(FreeCombine { first, second: first, how: CombineHow::Cut }),
        FreeContourOp::Delete(FreeDelete { contours: Vec::new() }),
    ];
    for request in refusals {
        let _refused = bench.refused(&op(request));
    }
    let all: Vec<Id<FreeContourRec>> = seen(&bench).iter().map(|s| s.id).collect();
    bench.run(&op(FreeContourOp::Delete(FreeDelete { contours: all })));
    assert!(seen(&bench).is_empty());
    let _gone = bench.refused(&op(FreeContourOp::Move(FreeMove { contour: id, by: Vec2 { x: 1.0, y: 0.0 } })));
}

/// The ids of the free contours as they stand.
fn ids(bench: &Bench) -> Vec<Id<FreeContourRec>> {
    bench.doc(|doc| doc.free_contours().ids().collect())
}

/// The free contours `made` names.
fn named(made: &[AnyId]) -> Vec<Id<FreeContourRec>> {
    made.iter().filter_map(|id| if let AnyId::FreeContour(c) = id { Some(*c) } else { None }).collect()
}

#[test]
fn every_free_contour_laid_is_named_by_its_step_deleted_by_the_tree_and_brought_back_by_undo() {
    let mut bench = Bench::new("free-contours-records");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 40.0, y: 30.0 },
        }),
    );
    let contour =
        bench.doc(|doc| doc.sketch(sketch).and_then(|s| s.contours.ids().next())).expect("the rectangle's contour");
    let rect = ContourFrom::Sketch(SketchContourAt { sketch, contour });
    let laying = [
        FreeContourOp::Offset(FreeOffset { contour: rect, distance: Length::mm(5.0), way: OffsetWay::Inwards }),
        FreeContourOp::Mirror(FreeMirror { contour: rect, across: MirrorAcross::Level }),
        FreeContourOp::Row(FreeRow { contour: rect, count: 3, step: Vec2 { x: 50.0, y: 0.0 } }),
        FreeContourOp::Offset(FreeOffset { contour: rect, distance: Length::mm(5.0), way: OffsetWay::Outwards }),
    ];
    for request in laying {
        let before = ids(&bench);
        let made = bench.run(&op(request.clone()));
        let fresh: Vec<_> = ids(&bench).into_iter().filter(|id| !before.contains(id)).collect();
        assert!(!fresh.is_empty(), "{request:?} lays a contour");
        assert_eq!(named(&made), fresh, "{request:?}: the step names exactly the contours it laid");
        let faults = bench.session.read().head().doc.audit();
        assert!(faults.is_empty(), "{request:?}: the document is sound: {faults:?}");
    }
    let all = ids(&bench);
    let one = AnyId::FreeContour(all[0]);
    let request = bench
        .doc(|doc| delete_request(doc, &[qymcad_doc::ItemRef::Record(one)], qymcad_ops::Cascade::Alone))
        .expect("the tree deletes a contour");
    let made = bench.run(&request);
    assert_eq!(named(&made), Vec::<Id<FreeContourRec>>::new(), "the delete lays no contour");
    assert_eq!(ids(&bench), all[1..].to_vec(), "the contour picked goes, the others stay");
    let _undone = bench.session.undo();
    bench.settle();
    assert_eq!(ids(&bench), all, "undo brings it back under its id");
}

/// A SKETCH DELETED TAKES ITS CONTOURS AND LEAVES THE FREE ONES: a sketch of a rectangle 50 x 30 and a circle inside
/// it, the rectangle copied 5 inside as a free contour; the sketch deleted, its contours go with it and the free copy
/// stays, of its 40 x 20.
#[test]
fn a_sketch_deleted_takes_its_contours_and_leaves_the_free_ones() {
    let mut bench = Bench::new("free-contours-sketch-deleted");
    let sketch = bench.sketch();
    let corners = RectBy::Corners { first: Spot::At(Point2 { x: 0.0, y: 0.0 }), opposite: Point2 { x: 50.0, y: 30.0 } };
    bench.draw(sketch, Shape::Rect(corners));
    let rim = Point2 { x: 30.0, y: 15.0 };
    bench.draw(
        sketch,
        Shape::Circle(qymcad_ops::CircleBy::Centre { centre: Spot::At(Point2 { x: 25.0, y: 15.0 }), rim }),
    );
    let held = bench.sketch_held(sketch);
    let outer = held
        .contours
        .iter()
        .max_by(|a, b| {
            let area = |c: &qymcad_doc::ContourRec| {
                held.contour_outline(c, qymcad_doc::LaidCurves::Nothing).map_or(0.0, |o| o.signed_area().abs())
            };
            area(a).total_cmp(&area(b))
        })
        .map(|c| c.id)
        .expect("the rectangle's contour");
    let rect = ContourFrom::Sketch(SketchContourAt { sketch, contour: outer });
    bench.run(&op(FreeContourOp::Offset(FreeOffset {
        contour: rect,
        distance: Length::mm(5.0),
        way: OffsetWay::Inwards,
    })));
    assert_eq!(seen(&bench).len(), 1, "GUARD: the free copy is laid");
    let contours: Vec<AnyId> = held.contours.ids().map(AnyId::Contour).collect();
    assert_eq!(contours.len(), 2, "GUARD: the sketch holds the rectangle and the circle: {contours:?}");
    let request = bench
        .doc(|doc| {
            delete_request(doc, &[qymcad_doc::ItemRef::Record(AnyId::Sketch(sketch))], qymcad_ops::Cascade::Alone)
        })
        .expect("a delete request");
    bench.run(&request);
    assert!(bench.doc(|doc| doc.sketch(sketch).map(|s| s.id)).is_none(), "the sketch stays");
    let mut kept = Vec::new();
    bench.doc(|doc| {
        qymcad_doc::each_record(doc, &mut |entry| {
            if contours.contains(&entry.id()) {
                kept.push(entry.id());
            }
        });
    });
    assert!(kept.is_empty(), "contours of the sketch deleted are still in the document: {kept:?}");
    let left = seen(&bench);
    assert!(
        left.len() == 1 && near(Found { got: left[0].area, want: 800.0 }),
        "the free copy did not stay as it was: {} free contours",
        left.len()
    );
}
