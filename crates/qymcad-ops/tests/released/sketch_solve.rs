//! THE SOLVE OF A SKETCH as the released solver probes held it, through the sketch operations: a dimension from the
//! origin to the middle of a line moves the line until its middle stands that far and stays its middle; a free ellipse
//! has five degrees of freedom, its semi-axes stand square, and its sizes typed keep its turn; two free lines made
//! collinear both stay whole; an arc length on an arc whose points are all fixed is laid as a reference; a relation
//! laid again is left out, and one a new relation makes follow is lifted. The frame of a new sketch stands at zero on
//! no curve, and a point held on its X axis lands on it;
//! a point of an open chain moved is where the chain's contour runs at once.

use qymcad_doc::{
    ConstraintKind, DimMode, DistanceAxis, EntityKind, Id, SketchItem, SketchItemValue, SketchRec, Turning, ValueInput,
    ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{ArcBy, EllipseBy, HeldSize, HeldTie, ItemTransform, OpRequest, Shape, Spot};

use crate::bench::{Bench, curves, points};
use crate::kit::{Leg, ends, freedom, lines, transformed};
use crate::ties::{constrain, dimension};

/// A tie laid on `sketch`, refused when the sketch holds it already.
fn tie(sketch: Id<SketchRec>, kind: ConstraintKind) -> OpRequest {
    constrain(sketch, kind, HeldTie::Refused)
}

/// A DIMENSION FROM THE ORIGIN TO THE MIDDLE OF A LINE: a line from (0, 4) to (10, 4), its start fixed and the line
/// held level, a point held at its middle, and a dimension of 8 from the origin to that point: the middle stands 8
/// from the origin and is still the middle.
#[test]
fn a_dimension_from_the_origin_to_the_middle_of_a_line_moves_it_and_keeps_its_middle() {
    let mut bench = Bench::new("ported-solve-midpoint");
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2 { x: 0.0, y: 4.0 }, to: Point2 { x: 10.0, y: 4.0 } }])[0];
    let of = ends(&bench.sketch_held(sketch), line);
    bench.run(&tie(sketch, ConstraintKind::Fixed { point: of.start }));
    bench.run(&tie(sketch, ConstraintKind::Horizontal { first: of.start, second: of.end }));
    let middle = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 5.0, y: 4.0 }))))[0];
    bench.run(&tie(sketch, ConstraintKind::Midpoint { point: middle, of }));
    let origin = bench.sketch_held(sketch).frame.origin;
    let from_origin = ConstraintKind::Distance { first: origin, second: middle, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, from_origin, 8.0, HeldSize::Refused));
    let held = bench.sketch_held(sketch);
    let at = |id| held.point_at(id).expect("a point of the line");
    let m = at(middle);
    let halfway =
        Point2 { x: f64::midpoint(at(of.start).x, at(of.end).x), y: f64::midpoint(at(of.start).y, at(of.end).y) };
    assert!(
        (m.distance(Point2::ORIGIN) - 8.0).abs() < 1e-6,
        "the middle stands {} from the origin, not 8",
        m.distance(Point2::ORIGIN)
    );
    assert!(m.distance(halfway) < 1e-6, "the point is no longer the middle of the line: {m:?} against {halfway:?}");
}

/// AN ELLIPSE IS FIVE DEGREES OF FREEDOM, ITS SEMI-AXES SQUARE, ITS TURN KEPT BY ITS SIZES: an ellipse 20 by 8 turned
/// 30 deg leaves five degrees of freedom - its centre, its two sizes and its turn; its semi-axes stand square; typed
/// 40 wide and 16 high it takes those sizes and keeps its turn.
#[test]
fn an_ellipse_is_five_freedoms_its_axes_square_and_its_turn_kept_by_its_sizes() {
    let mut bench = Bench::new("ported-solve-ellipse");
    let sketch = bench.sketch();
    let turn = 30f64.to_radians();
    let major = Point2 { x: 10.0 * turn.cos(), y: 10.0 * turn.sin() };
    let through = Point2 { x: -4.0 * turn.sin(), y: 4.0 * turn.cos() };
    let made = bench.draw(sketch, Shape::Ellipse(EllipseBy { centre: Spot::At(Point2::ORIGIN), major, through }));
    let ellipse = curves(&made)[0];
    let free = freedom(&bench, sketch).free;
    let frame = |bench: &Bench| {
        let held = bench.sketch_held(sketch);
        let Some(EntityKind::Ellipse { frame, .. }) = held.entities.get(ellipse).map(|e| e.kind.clone()) else {
            panic!("the ellipse drawn")
        };
        let at = |id| held.point_at(id).expect("a point of the ellipse");
        Axes { major: at(frame.major) - at(frame.centre), minor: at(frame.minor) - at(frame.centre) }
    };
    let before = frame(&bench);
    let key = |item| ValueKey::SketchItem(SketchItemValue { sketch, item });
    let _wide = bench.set(key(SketchItem::EllipseWidth(ellipse)), ValueInput::Literal(40.0));
    let _high = bench.set(key(SketchItem::EllipseHeight(ellipse)), ValueInput::Literal(16.0));
    let after = frame(&bench);
    assert_eq!(free, 5, "a free ellipse leaves {free} degrees of freedom, not 5");
    assert!(before.major.dot(before.minor).abs() < 1e-6, "the semi-axes do not stand square: {before:?}");
    assert!(
        (after.major.length() - 20.0).abs() < 1e-6 && (after.minor.length() - 8.0).abs() < 1e-6,
        "typed 40 by 16, the semi-axes are {after:?}"
    );
    let turned = |a: &Axes| a.major.heading().to_radians();
    assert!((turned(&after) - turned(&before)).abs() < 1e-6, "the sizes typed turned the ellipse");
}

/// AN ELLIPSE SCALED TAKES THE SIZES TYPED FOR IT ALONG: one typed 40 wide and 16 high, drawn on the origin and scaled
/// by 1.5 about a point off it, is 60 by 24 with its centre where the scale takes it, let go of the origin. Reported
/// behaviour: its sizes kept the numbers typed and the solve pulled the scaled curve back to them.
#[test]
fn an_ellipse_scaled_takes_its_typed_sizes_along_and_leaves_what_it_was_tied_to() {
    let mut bench = Bench::new("ported-scale-ellipse");
    let sketch = bench.sketch();
    // a centre of its own would share the change of a size with the ends of the axes
    let centre = Spot::On(bench.sketch_held(sketch).frame.origin);
    let (major, through) = (Point2 { x: 10.0, y: 0.0 }, Point2 { x: 0.0, y: 4.0 });
    let made = bench.draw(sketch, Shape::Ellipse(EllipseBy { centre, major, through }));
    let ellipse = curves(&made)[0];
    let key = |item| ValueKey::SketchItem(SketchItemValue { sketch, item });
    let _wide = bench.set(key(SketchItem::EllipseWidth(ellipse)), ValueInput::Literal(40.0));
    let _high = bench.set(key(SketchItem::EllipseHeight(ellipse)), ValueInput::Literal(16.0));
    let how = ItemTransform::Scale { about: Point2 { x: -20.0, y: 30.0 }, factor: ValueInput::Literal(1.5) };
    bench.run(&transformed(sketch, vec![ellipse], how));
    let held = bench.sketch_held(sketch);
    let Some(EntityKind::Ellipse { frame, .. }) = held.entities.get(ellipse).map(|e| e.kind.clone()) else {
        panic!("the ellipse drawn")
    };
    let at = |id| held.point_at(id).expect("a point of the ellipse");
    let (wide, high) =
        (2.0 * at(frame.major).distance(at(frame.centre)), 2.0 * at(frame.minor).distance(at(frame.centre)));
    assert!((wide - 60.0).abs() < 1e-6 && (high - 24.0).abs() < 1e-6, "scaled, the ellipse is {wide} by {high}");
    let far = at(frame.centre).distance(Point2 { x: 10.0, y: -15.0 });
    assert!(far < 1e-6, "its centre stands {far} mm from where the scale takes it");
}

/// The semi-axes of an ellipse from its centre.
#[derive(Debug)]
struct Axes {
    major: qymcad_math::Vec2,
    minor: qymcad_math::Vec2,
}

/// TWO FREE LINES MADE COLLINEAR STAY WHOLE: a line from (0, 0) to (10, 0) and another from (20, 3) to (30, 5), both
/// free, made collinear: neither falls short of a millimetre - each stays a line - and both lie on one line.
#[test]
fn two_free_lines_made_collinear_stay_whole() {
    let mut bench = Bench::new("ported-solve-collinear");
    let sketch = bench.sketch();
    let drawn = lines(
        &mut bench,
        sketch,
        &[
            Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } },
            Leg { from: Point2 { x: 20.0, y: 3.0 }, to: Point2 { x: 30.0, y: 5.0 } },
        ],
    );
    let held = bench.sketch_held(sketch);
    let first = ends(&held, drawn[0]);
    let second = ends(&held, drawn[1]);
    let length = |bench: &Bench, line| {
        let held = bench.sketch_held(sketch);
        let e = ends(&held, line);
        let at = |id| held.point_at(id).expect("an end");
        at(e.start).distance(at(e.end))
    };
    bench.run(&tie(sketch, ConstraintKind::Collinear { first, second }));
    let after = [length(&bench, drawn[0]), length(&bench, drawn[1])];
    let held = bench.sketch_held(sketch);
    let at = |id| held.point_at(id).expect("an end");
    let off = |p: Point2| qymcad_curve2::Segment2 { from: at(first.start), to: at(first.end) }.line_distance(p);
    assert!(after.iter().all(|l| *l > 1.0), "a line made collinear fell to a point: {after:?}");
    assert!(off(at(second.start)) < 1e-6 && off(at(second.end)) < 1e-6, "the second line does not lie on the first");
}

/// AN ARC LENGTH ON AN ARC HELD WHOLE IS A REFERENCE: a quarter of a circle of radius 10, its centre and its start
/// pinned and its end held straight above the centre, given its length: asked to drive it is refused, laid as asked
/// when the sketch holds it it stands driven, showing 5 pi, and over-defines nothing.
#[test]
fn an_arc_length_on_an_arc_held_whole_is_laid_as_a_reference() {
    let mut bench = Bench::new("ported-solve-arc-length-held");
    let sketch = bench.sketch();
    let arc = curves(&bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2::ORIGIN),
            start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
            end: Point2 { x: 0.0, y: 10.0 },
            turning: Turning::CounterClockwise,
        }),
    ))[0];
    let held = bench.sketch_held(sketch);
    let Some(EntityKind::Arc(of)) = held.entities.get(arc).map(|e| e.kind.clone()) else { panic!("an arc") };
    // held whole and no more: the centre and the start pinned, the end straight above the centre - a pin of the end
    // too would hold it twice, the end standing on the circle of the start already
    for point in [of.centre, of.start] {
        bench.run(&tie(sketch, ConstraintKind::Fixed { point }));
    }
    bench.run(&tie(sketch, ConstraintKind::Vertical { first: of.centre, second: of.end }));
    let quarter = 5.0 * std::f64::consts::PI;
    let length = ConstraintKind::ArcLength { arc: of };
    let _refused = bench.refused(&dimension(sketch, length.clone(), quarter, HeldSize::Refused));
    bench.run(&dimension(sketch, length, quarter, HeldSize::Reference));
    let held = bench.sketch_held(sketch);
    let modes: Vec<DimMode> = held.constraints.iter().filter_map(|c| c.dimension.as_ref().map(|d| d.mode)).collect();
    let over = freedom(&bench, sketch);
    assert_eq!(modes, vec![DimMode::Driven], "the arc length on an arc held whole is not laid as a reference");
    assert!(over.redundant == 0 && over.conflicts == 0, "the reference over-defines the sketch: {over:?}");
}

/// A RELATION LAID AGAIN IS LEFT OUT, ONE A NEW RELATION MAKES FOLLOW IS LIFTED: two upright lines 20 apart, each held
/// upright. Held upright again with the ties a step lays left out where held, nothing is written; made collinear, the second's upright
/// follows from the first's and the collinear and is taken away - one upright is left and nothing stands redundant.
#[test]
fn a_relation_laid_again_is_left_out_and_one_made_to_follow_is_lifted() {
    let mut bench = Bench::new("ported-solve-implied");
    let sketch = bench.sketch();
    let drawn = lines(
        &mut bench,
        sketch,
        &[
            Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 0.0, y: 12.0 } },
            Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 12.0 } },
        ],
    );
    let held = bench.sketch_held(sketch);
    let first = ends(&held, drawn[0]);
    let second = ends(&held, drawn[1]);
    let upright = |of: qymcad_doc::LinePoints| ConstraintKind::Vertical { first: of.start, second: of.end };
    bench.run(&tie(sketch, upright(first)));
    bench.run(&tie(sketch, upright(second)));
    let uprights = |bench: &Bench| {
        let held = bench.sketch_held(sketch);
        held.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Vertical { .. })).count()
    };
    let laid = bench.sketch_held(sketch).constraints.len();
    // an upright laid again on an upright line is left out: no step
    let _left_out = bench.outcome(&constrain(sketch, upright(first), HeldTie::LeftOut));
    let again = bench.sketch_held(sketch).constraints.len();
    bench.run(&tie(sketch, ConstraintKind::Collinear { first, second }));
    let left = uprights(&bench);
    let over = freedom(&bench, sketch);
    assert_eq!(again, laid, "an upright laid again on an upright line was written");
    assert_eq!(left, 1, "{left} uprights are left after the collinear made one follow from the other");
    assert!(over.redundant == 0 && over.conflicts == 0, "something stands redundant: {over:?}");
}

#[test]
fn the_frame_of_a_new_sketch_stands_at_zero_on_no_curve_and_a_point_held_on_its_axis_lands_there() {
    let mut bench = Bench::new("ported-solve-frame");
    let sketch = bench.sketch();
    let held = bench.sketch_held(sketch);
    let f = held.frame;
    let place = |p| held.point_at(p);
    let mut faults = Vec::new();
    if place(f.origin) != Some(Point2::ORIGIN) || place(f.anchor) != Some(Point2::ORIGIN) {
        faults.push(format!("the origin stands at {:?}, the anchor at {:?}", place(f.origin), place(f.anchor)));
    }
    if place(f.x_guide) != Some(Point2 { x: 1.0, y: 0.0 }) || place(f.y_guide) != Some(Point2 { x: 0.0, y: 1.0 }) {
        faults.push(format!("the guides stand at {:?} and {:?}", place(f.x_guide), place(f.y_guide)));
    }
    if !held.entities.is_empty() {
        faults.push(format!("a new sketch holds {} curves", held.entities.len()));
    }
    let point = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 5.0, y: 7.0 }))))[0];
    let axis = qymcad_doc::LinePoints { start: f.origin, end: f.x_guide };
    bench.run(&tie(sketch, ConstraintKind::PointOnLine { point, line: axis }));
    let now = bench.sketch_held(sketch);
    let landed = now.point_at(point);
    if landed.is_none_or(|q| q.y.abs() > 1e-6) {
        faults.push(format!("the point held on the X axis stands at {landed:?}"));
    }
    if now.point_at(f.origin) != Some(Point2::ORIGIN) {
        faults.push("the origin moved off zero".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_point_of_an_open_chain_moved_is_where_its_contour_runs() {
    let mut bench = Bench::new("ported-solve-chain-point");
    let sketch = bench.sketch();
    let corner = Point2 { x: 10.0, y: 0.0 };
    let _chain = lines(
        &mut bench,
        sketch,
        &[Leg { from: Point2::ORIGIN, to: corner }, Leg { from: corner, to: Point2 { x: 10.0, y: 10.0 } }],
    );
    let point = crate::kit::point_at(&bench.sketch_held(sketch), corner).expect("the corner");
    let runs_through = |bench: &Bench, p: Point2| {
        let held = bench.sketch_held(sketch);
        held.contours.iter().filter_map(|c| held.contour_outline(c, qymcad_doc::LaidCurves::Nothing)).any(|outline| {
            outline.edges().iter().any(|e| {
                e.curve.ends().is_some_and(|ends| ends.start.distance(p) < 1e-9 || ends.end.distance(p) < 1e-9)
            })
        })
    };
    assert!(runs_through(&bench, corner), "GUARD: the contour of the chain runs through its corner at (10, 0)");
    let moved = Point2 { x: 20.0, y: 0.0 };
    bench.run(&OpRequest::Sketch(qymcad_ops::SketchOp::DragPoints(qymcad_ops::DragPoints {
        sketch,
        grip: vec![point],
        to: moved,
    })));
    assert!(runs_through(&bench, moved), "the corner moved to (20, 0) is not where the contour of the chain runs");
}
