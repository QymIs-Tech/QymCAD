//! A set of ordinary and construction curves switched to one use turns whole, whichever curve is named first.
//!
//! The choice of the use from the set (construction while any curve is geometry) is the Sketch workbench's tool; the
//! request here carries the use chosen and must turn the whole set to it in any order of the names.

use qymcad_doc::{EntityRec, EntityUse, Id};
use qymcad_math::Point2;
use qymcad_ops::{CircleBy, LineBy, OpRequest, RectBy, SetUse, Shape, SketchOp, Spot};

use crate::bench::{Bench, curves};

/// One switch of the table: the curves in the order named, the use asked.
struct Row {
    named: Naming,
    usage: EntityUse,
}

/// Which curve of the set is named first.
#[derive(Clone, Copy, Debug)]
enum Naming {
    CircleFirst,
    SideFirst,
}

/// A polygon's side (7, 0) -> (3.5, 6.062) and its circle of 7 about the origin drawn as construction: the released
/// case. Every row switches the same set from where the row before left it.
#[test]
fn a_mixed_set_switched_to_one_use_turns_whole_in_any_order_of_the_names() {
    let mut bench = Bench::new("ported-construction-mixed");
    let sketch = bench.sketch();
    let circle = curves(&bench.draw_as(
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2 { x: 0.0, y: 0.0 }), rim: Point2 { x: 7.0, y: 0.0 } }),
        EntityUse::Construction,
    ))[0];
    let side = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 7.0, y: 0.0 }), to: Spot::At(Point2 { x: 3.5, y: 6.062 }) }),
    ))[0];
    let rows = [
        Row { named: Naming::CircleFirst, usage: EntityUse::Construction },
        Row { named: Naming::SideFirst, usage: EntityUse::Geometry },
        Row { named: Naming::SideFirst, usage: EntityUse::Construction },
        Row { named: Naming::CircleFirst, usage: EntityUse::Geometry },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let entities: Vec<Id<EntityRec>> = match row.named {
            Naming::CircleFirst => vec![circle, side],
            Naming::SideFirst => vec![side, circle],
        };
        bench.run(&OpRequest::Sketch(SketchOp::SetConstruction(SetUse { sketch, entities, usage: row.usage })));
        let now = bench.sketch_held(sketch);
        let uses: Vec<Option<EntityUse>> =
            [circle, side].iter().map(|e| now.entities.get(*e).map(|r| r.usage)).collect();
        if uses.iter().any(|u| *u != Some(row.usage)) {
            faults.push(format!("{:?} named, {:?} asked: the set stands {uses:?}", row.named, row.usage));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// CONSTRUCTION CURVES ARE NEVER A PROFILE: a rectangle, a line, a circle and a closed spline drawn as construction close
/// no contour; a circle of geometry drawn among them closes its one.
#[test]
fn construction_curves_close_no_contour_and_geometry_among_them_closes_its_own() {
    let mut bench = Bench::new("ported-construction-no-contour");
    let sketch = bench.sketch();
    let p = |x: f64, y: f64| Point2 { x, y };
    for shape in [
        Shape::Rect(RectBy::Corners { first: Spot::At(p(0.0, 0.0)), opposite: p(40.0, 30.0) }),
        Shape::Line(LineBy { from: Spot::At(p(-10.0, 15.0)), to: Spot::At(p(50.0, 15.0)) }),
        Shape::Circle(CircleBy::Centre { centre: Spot::At(p(20.0, 15.0)), rim: p(35.0, 15.0) }),
        Shape::Spline(qymcad_ops::SplineBy {
            nodes: vec![Spot::At(p(5.0, 5.0)), Spot::At(p(35.0, 5.0)), Spot::At(p(35.0, 25.0)), Spot::At(p(5.0, 25.0))],
            ends: qymcad_doc::SplineEnds::Closed,
        }),
    ] {
        let _drawn = bench.draw_as(sketch, shape, EntityUse::Construction);
    }
    let held = bench.sketch_held(sketch);
    assert_eq!(held.contours.len(), 0, "construction curves closed a contour");
    bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(p(20.0, 15.0)), rim: p(25.0, 15.0) }));
    let held = bench.sketch_held(sketch);
    assert_eq!(held.contours.len(), 1, "the circle of geometry closes its one contour");
}

/// A CONSTRUCTION SPLINE CLOSES NO CONTOUR AND IS STILL A CURVE OF THE SKETCH: an open spline drawn as construction adds
/// no contour, is marked construction and still has its curve to be drawn dashed by; an open spline of geometry beside
/// it is one contour.
#[test]
fn a_construction_spline_closes_no_contour_and_keeps_its_curve() {
    let mut bench = Bench::new("ported-construction-spline");
    let sketch = bench.sketch();
    let nodes = |y: f64| {
        vec![Spot::At(Point2 { x: 0.0, y }), Spot::At(Point2 { x: 5.0, y: y + 5.0 }), Spot::At(Point2 { x: 10.0, y })]
    };
    let aid = curves(&bench.draw_as(
        sketch,
        Shape::Spline(qymcad_ops::SplineBy { nodes: nodes(0.0), ends: qymcad_doc::SplineEnds::Open }),
        EntityUse::Construction,
    ))[0];
    let held = bench.sketch_held(sketch);
    let none = held.contours.len();
    let marked = held.entities.get(aid).map(|e| e.usage);
    let drawn = held.entities.get(aid).and_then(|e| held.curve(e)).is_some();
    bench.draw(sketch, Shape::Spline(qymcad_ops::SplineBy { nodes: nodes(10.0), ends: qymcad_doc::SplineEnds::Open }));
    let one = bench.sketch_held(sketch).contours.len();
    assert_eq!(none, 0, "the construction spline added a contour");
    assert_eq!(marked, Some(EntityUse::Construction), "the spline is not marked construction");
    assert!(drawn, "the construction spline has no curve to be drawn by");
    assert_eq!(one, 1, "the spline of geometry beside it is not one contour");
}
