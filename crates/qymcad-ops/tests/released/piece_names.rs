//! A PIECE OF A CURVE KEEPS ITS NAME WHEN A CROSSING BEFORE IT GOES: the bottom of a rectangle 100 x 20 cut by uprights
//! at x = 10 and x = 30, the region right of 30 pushed up - the upright at 10 moved off the rectangle, the face the
//! piece of the bottom from 30 to 100 makes keeps its name; an arc of an ellipse closed by its chord and cut by
//! uprights at 30, 50.3 and 70, the region left of 30 pushed up - the upright at 50.3 moved off, the face of the piece
//! of the arc left of 30 keeps its name; a spline closed by a line and cut at 10 and 30, the same of its piece right of
//! 30.

use qymcad_doc::{Combine, ContourRec, EntityRec, Extent, Id, LaidCurves, NameId, Node, SketchRec, Value};
use qymcad_math::{Point2, Point3, Vec2};
use qymcad_ops::{EllipseArcBy, EllipseBy, ItemTransform, LineBy, RectBy, Shape, Spot};
use qymcad_rebuild::BodyKey;

use crate::bench::{Bench, curves};
use crate::kit::{Leg, made_node, prism, transformed};

/// A line from `leg.from` to `leg.to`.
fn line(leg: Leg) -> Shape {
    Shape::Line(LineBy { from: Spot::At(leg.from), to: Spot::At(leg.to) })
}

/// The closed contour of `sketch` holding `inside`.
fn region_at(bench: &Bench, sketch: Id<SketchRec>, inside: Point2) -> Id<ContourRec> {
    let held = bench.sketch_held(sketch);
    held.contours
        .iter()
        .filter(|c| matches!(c.closure, qymcad_doc::ContourClosure::Closed))
        .filter(|c| c.parent.is_none())
        .find(|c| held.contour_outline(c, LaidCurves::Nothing).is_some_and(|outline| outline.contains(inside)))
        .map_or_else(|| panic!("no region holds {inside:?}"), |c| c.id)
}

/// A face and how far its place stands from a place asked.
struct Near {
    name: NameId,
    off: f64,
}

/// The name of the face of the own body of `node` whose place stands nearest `near`.
fn face_near(bench: &Bench, node: Id<Node>, near: Point3) -> NameId {
    let key = BodyKey::own(node);
    let derived = bench.derived();
    derived
        .body(key)
        .expect("the body")
        .built
        .faces()
        .iter()
        .filter_map(|f| derived.seen_place(key, f.name).map(|seen| Near { name: f.name, off: seen.at.distance(near) }))
        .min_by(|a, b| a.off.total_cmp(&b.off))
        .map(|nearest| nearest.name)
        .expect("a face")
}

/// What a probe pushes up, where it reads a face, and the curve it moves away and how far.
struct Moved {
    region: Point2,
    near: Point3,
    moving: Id<EntityRec>,
    by: Vec2,
}

/// The region holding `moved.region` pushed up 5, the face nearest `moved.near` named, `moved.moving` moved by
/// `moved.by`, and the face nearest `moved.near` named again: the two names.
fn named_before_and_after(bench: &mut Bench, sketch: Id<SketchRec>, moved: &Moved) -> [NameId; 2] {
    let profile = region_at(bench, sketch, moved.region);
    let node = made_node(bench, prism(vec![profile], Extent::Length { value: Value::literal(5.0) }, Combine::NewBody));
    bench.settle();
    let before = face_near(bench, node, moved.near);
    bench.run(&transformed(sketch, vec![moved.moving], ItemTransform::Move { by: moved.by }));
    bench.settle();
    [before, face_near(bench, node, moved.near)]
}

#[test]
fn the_piece_of_a_line_keeps_its_name_when_a_crossing_before_it_goes() {
    let mut bench = Bench::new("ported-piece-names-line");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 100.0, y: 20.0 } }),
    );
    bench.draw(sketch, line(Leg { from: Point2 { x: 30.0, y: -5.0 }, to: Point2 { x: 30.0, y: 25.0 } }));
    let moving =
        curves(&bench.draw(sketch, line(Leg { from: Point2 { x: 10.0, y: -5.0 }, to: Point2 { x: 10.0, y: 25.0 } })))
            [0];
    let names = named_before_and_after(
        &mut bench,
        sketch,
        &Moved {
            region: Point2 { x: 65.0, y: 10.0 },
            near: Point3 { x: 65.0, y: 0.0, z: 2.5 },
            moving,
            by: Vec2 { x: -15.0, y: 0.0 },
        },
    );
    assert_eq!(names[0], names[1], "the face of the bottom from 30 to 100 did not move and its name changed");
}

#[test]
fn the_piece_of_an_arc_of_an_ellipse_keeps_its_name_when_a_crossing_before_it_goes() {
    let mut bench = Bench::new("ported-piece-names-ellipse");
    let sketch = bench.sketch();
    let ellipse = EllipseBy {
        centre: Spot::At(Point2 { x: 50.0, y: 10.0 }),
        major: Point2 { x: 90.0, y: 10.0 },
        through: Point2 { x: 50.0, y: 18.0 },
    };
    bench.draw(
        sketch,
        Shape::EllipseArc(EllipseArcBy {
            ellipse,
            start: Point2 { x: 90.0, y: 10.0 },
            end: Point2 { x: 10.0, y: 10.0 },
        }),
    );
    bench.draw(sketch, line(Leg { from: Point2 { x: 90.0, y: 10.0 }, to: Point2 { x: 10.0, y: 10.0 } }));
    bench.draw(sketch, line(Leg { from: Point2 { x: 30.0, y: 5.0 }, to: Point2 { x: 30.0, y: 25.0 } }));
    bench.draw(sketch, line(Leg { from: Point2 { x: 70.0, y: 5.0 }, to: Point2 { x: 70.0, y: 25.0 } }));
    let moving =
        curves(&bench.draw(sketch, line(Leg { from: Point2 { x: 50.3, y: 5.0 }, to: Point2 { x: 50.3, y: 25.0 } })))[0];
    let names = named_before_and_after(
        &mut bench,
        sketch,
        &Moved {
            region: Point2 { x: 20.0, y: 12.0 },
            near: Point3 { x: 15.4, y: 14.0, z: 2.5 },
            moving,
            by: Vec2 { x: 60.0, y: 0.0 },
        },
    );
    assert_eq!(names[0], names[1], "the face of the arc left of 30 did not move and its name changed");
}

/// THE PIECE OF A SPLINE KEEPS ITS NAME WHEN A CROSSING BEFORE IT GOES: a spline over (0, 0), (50, 20), (100, 0)
/// closed by the line under it and cut by uprights at x = 10 and x = 30, the region right of 30 pushed up; the upright
/// at 10 moved off the spline, the face of the piece of the spline from 30 to its end keeps its name.
#[test]
fn the_piece_of_a_spline_keeps_its_name_when_a_crossing_before_it_goes() {
    let mut bench = Bench::new("ported-piece-names-spline");
    let sketch = bench.sketch();
    let nodes = [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 50.0, y: 20.0 }, Point2 { x: 100.0, y: 0.0 }];
    bench.draw(
        sketch,
        Shape::Spline(qymcad_ops::SplineBy { nodes: nodes.map(Spot::At).to_vec(), ends: qymcad_doc::SplineEnds::Open }),
    );
    bench.draw(sketch, line(Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 100.0, y: 0.0 } }));
    bench.draw(sketch, line(Leg { from: Point2 { x: 30.0, y: -5.0 }, to: Point2 { x: 30.0, y: 25.0 } }));
    let moving =
        curves(&bench.draw(sketch, line(Leg { from: Point2 { x: 10.0, y: -5.0 }, to: Point2 { x: 10.0, y: 25.0 } })))
            [0];
    let names = named_before_and_after(
        &mut bench,
        sketch,
        &Moved {
            region: Point2 { x: 65.0, y: 5.0 },
            near: Point3 { x: 65.0, y: 18.0, z: 2.5 },
            moving,
            by: Vec2 { x: -15.0, y: 0.0 },
        },
    );
    assert_eq!(names[0], names[1], "the face of the spline from 30 to its end did not move and its name changed");
}
