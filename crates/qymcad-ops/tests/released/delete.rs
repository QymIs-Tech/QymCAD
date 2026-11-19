//! Deleting in a sketch leaves no orphan and takes nothing of the others: a point deleted takes the curves standing on
//! it and their constraints, a point standing alone survives deletes elsewhere, the nodes of a spline go only with it,
//! the points of the sheet's frame never go; a square deleted around another takes its contour and leaves the inner one
//! with no parent that is gone; a projection removed takes its curves and their points,
//! one released keeps them as plain geometry, and one whose body is not built leaves its curves as they stand;
//! and a lone point is moved, turned, copied and mirrored like a
//! curve.

use qymcad_doc::{
    ConstraintKind, EntityKind, EntityUse, Id, ProjectionFollow, SketchPointRec, SketchRec, SplineEnds, ValueInput,
};
use qymcad_math::Vec3;
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    AddConstraint, CircleBy, EllipseBy, HeldTie, ItemTransform, MirrorAbout, MirrorItems, OpRequest, ProjSource,
    ProjectInto, ProjectionAt, RectBy, Shape, SketchItems, SketchOp, SplineBy, Spot, TransformItems,
};

use crate::bench::{Bench, UP, curves, points};
use crate::kit::{Leg, SAME, delete, ends, lines, point_at};

/// A point standing alone at (10, 5) and a line (-20, -20) -> (0, 0): the point and the line's two ends.
struct Lone {
    bench: Bench,
    sketch: Id<SketchRec>,
    point: Id<SketchPointRec>,
    line: Id<qymcad_doc::EntityRec>,
}

fn lone(name: &str) -> Lone {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let point = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 10.0, y: 5.0 }))))[0];
    let leg = Leg { from: Point2 { x: -20.0, y: -20.0 }, to: Point2 { x: 0.0, y: 0.0 } };
    let line = lines(&mut bench, sketch, &[leg])[0];
    Lone { bench, sketch, point, line }
}

#[test]
fn a_point_standing_alone_survives_a_curve_deleted_elsewhere() {
    let Lone { mut bench, sketch, point: lone, line } = lone("ported-delete-lone-curve");
    bench.run(&delete(sketch, SketchItems { entities: vec![line], ..SketchItems::default() }));
    assert!(bench.sketch_held(sketch).points.get(lone).is_some(), "the point drawn alone went with a line 20 away");
}

#[test]
fn the_end_of_a_line_deleted_takes_the_line_whole_and_leaves_the_point_alone() {
    let Lone { mut bench, sketch, point: lone, line } = lone("ported-delete-lone-end");
    let at = ends(&bench.sketch_held(sketch), line);
    bench.run(&delete(sketch, SketchItems { points: vec![at.end], ..SketchItems::default() }));
    let s = bench.sketch_held(sketch);
    assert!(s.entities.get(line).is_none(), "the line stayed without its end");
    assert!(s.points.get(at.start).is_none(), "the far end of the line stayed a point of its own");
    assert!(s.points.get(lone).is_some(), "the point drawn alone went with the end of a line");
}

#[test]
fn a_point_standing_alone_is_mirrored_across_an_axis_and_stays() {
    let Lone { mut bench, sketch, point: lone, line: _ } = lone("ported-delete-lone-mirror");
    bench.run(&OpRequest::Sketch(SketchOp::Mirror(MirrorItems {
        sketch,
        entities: Vec::new(),
        points: vec![lone],
        about: MirrorAbout::Axis(qymcad_doc::Axis2::Y),
        mirror: None,
    })));
    let s = bench.sketch_held(sketch);
    assert!(point_at(&s, Point2 { x: -10.0, y: 5.0 }).is_some(), "no mirror image across the Y axis at (-10, 5)");
    assert_eq!(s.point_at(lone), Some(Point2 { x: 10.0, y: 5.0 }), "the source moved");
}

#[test]
fn a_point_two_lines_share_deleted_takes_both_lines_and_their_constraints() {
    let mut bench = Bench::new("ported-delete-shared");
    let sketch = bench.sketch();
    let l = lines(
        &mut bench,
        sketch,
        &[
            Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
            Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 20.0 } },
        ],
    );
    let s = bench.sketch_held(sketch);
    let first = ends(&s, l[0]);
    let second = ends(&s, l[1]);
    for kind in [
        ConstraintKind::Horizontal { first: first.start, second: first.end },
        ConstraintKind::Vertical { first: second.start, second: second.end },
    ] {
        bench.run(&OpRequest::Sketch(SketchOp::Constrain(AddConstraint { sketch, kind, if_held: HeldTie::Refused })));
    }
    bench.run(&delete(sketch, SketchItems { points: vec![first.end], ..SketchItems::default() }));
    let s = bench.sketch_held(sketch);
    assert!(s.entities.is_empty(), "a curve stayed without its end: {:?}", s.entities);
    assert!(s.constraints.iter().all(|c| matches!(c.kind, ConstraintKind::Coincident { .. })), "{:?}", s.constraints);
    let loose: Vec<Point2> = s.points.iter().filter(|p| !s.frame.holds(p.id)).map(|p| p.at).collect();
    assert!(loose.is_empty(), "points stayed with no curve: {loose:?}");
}

#[test]
fn the_nodes_of_a_spline_go_only_with_it_and_a_spline_beside_a_deleted_circle_stays_whole() {
    let mut bench = Bench::new("ported-delete-spline");
    let sketch = bench.sketch();
    let spline = curves(&bench.draw(
        sketch,
        Shape::Spline(SplineBy {
            nodes: vec![
                Spot::At(Point2 { x: -10.0, y: 0.0 }),
                Spot::At(Point2 { x: 0.0, y: 5.0 }),
                Spot::At(Point2 { x: 10.0, y: 0.0 }),
            ],
            ends: SplineEnds::Open,
        }),
    ))[0];
    let circle = curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 30.0, y: 0.0 }),
            rim: Point2 { x: 35.0, y: 0.0 },
        }),
    ))[0];
    let nodes = |s: &SketchRec| match s.entities.get(spline).map(|e| &e.kind) {
        Some(EntityKind::Spline { nodes, .. }) => nodes.iter().map(|n| n.point).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let before = nodes(&bench.sketch_held(sketch));
    bench.run(&delete(sketch, SketchItems { entities: vec![circle], ..SketchItems::default() }));
    let s = bench.sketch_held(sketch);
    assert_eq!(nodes(&s), before, "the spline beside the circle lost its nodes");
    assert!(before.iter().all(|p| s.points.get(*p).is_some()), "a node of the spline went with the circle");
    bench.run(&delete(sketch, SketchItems { entities: vec![spline], ..SketchItems::default() }));
    let s = bench.sketch_held(sketch);
    assert!(before.iter().all(|p| s.points.get(*p).is_none()), "a node stayed after its spline went");
}

#[test]
fn a_point_of_the_frame_is_never_deleted() {
    let mut bench = Bench::new("ported-delete-frame");
    let sketch = bench.sketch();
    let frame: Vec<Id<SketchPointRec>> = bench.sketch_held(sketch).frame.points().collect();
    for point in frame {
        let _refused = bench.refused(&delete(sketch, SketchItems { points: vec![point], ..SketchItems::default() }));
        assert!(bench.sketch_held(sketch).points.get(point).is_some(), "the point {point:?} of the frame went");
    }
}

/// THE MIDDLE A MIDPOINT HELD GOES WITH IT: a point drawn at (5, 0) and held in the middle of a line (0, 0) ->
/// (10, 0) by a midpoint constraint goes with the constraint deleted, as no curve stands on it; the line stays.
#[test]
fn a_midpoint_constraint_deleted_takes_the_point_it_held_and_leaves_the_line() {
    let mut bench = Bench::new("ported-delete-midpoint");
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 0.0 } }])[0];
    let middle = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 5.0, y: 0.0 }))))[0];
    let of = ends(&bench.sketch_held(sketch), line);
    let kind = ConstraintKind::Midpoint { point: middle, of };
    let tie = AddConstraint { sketch, kind: kind.clone(), if_held: HeldTie::Refused };
    bench.run(&OpRequest::Sketch(SketchOp::Constrain(tie)));
    let held = bench.sketch_held(sketch);
    let tie = held.constraints.iter().find(|c| c.kind == kind).map(|c| c.id).expect("the midpoint laid");
    bench.run(&delete(sketch, SketchItems { constraints: vec![tie], ..SketchItems::default() }));
    let s = bench.sketch_held(sketch);
    assert!(s.points.get(middle).is_none(), "the middle stayed a point of its own after its midpoint went");
    assert!(s.entities.get(line).is_some(), "the line went with the midpoint on it");
    assert!(s.points.get(of.start).is_some() && s.points.get(of.end).is_some(), "an end of the line went");
}

/// AN ELLIPSE DELETED TAKES ITS CONTOUR: an ellipse of 24 x 12 about the origin closes one contour, and none is left
/// once it is deleted.
#[test]
fn an_ellipse_deleted_takes_its_contour() {
    let mut bench = Bench::new("ported-delete-ellipse");
    let sketch = bench.sketch();
    let ellipse = curves(&bench.draw(
        sketch,
        Shape::Ellipse(EllipseBy {
            centre: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            major: Point2 { x: 12.0, y: 0.0 },
            through: Point2 { x: 0.0, y: 6.0 },
        }),
    ))[0];
    assert_eq!(bench.sketch_held(sketch).contours.len(), 1, "the ellipse closes no contour");
    bench.run(&delete(sketch, SketchItems { entities: vec![ellipse], ..SketchItems::default() }));
    let s = bench.sketch_held(sketch);
    assert!(s.entities.get(ellipse).is_none(), "the ellipse stayed");
    assert_eq!(s.contours.len(), 0, "the contour of the ellipse stayed after it");
}

/// A CONTOUR GOES WITH ITS NESTING: a square of 10 inside a square of 100 is a contour whose parent is the outer one;
/// the outer square deleted takes its contour, and the inner one stays with no parent rather than one that is gone, the
/// document's audit clean.
#[test]
fn a_square_deleted_around_another_takes_its_contour_and_leaves_no_parent_gone() {
    let mut bench = Bench::new("ported-delete-nesting");
    let sketch = bench.sketch();
    let square = |from: f64, side: f64| {
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: from, y: from }),
            opposite: Point2 { x: from + side, y: from + side },
        })
    };
    let outer = curves(&bench.draw(sketch, square(0.0, 100.0)));
    let _inner = bench.draw(sketch, square(10.0, 10.0));
    let held = bench.sketch_held(sketch);
    let inside = held.contours.iter().find(|c| c.parent.is_some()).map(|c| c.id).expect("GUARD: a contour inside");
    let around = held.contours.get(inside).and_then(|c| c.parent).expect("the parent of the inner contour");
    bench.run(&delete(sketch, SketchItems { entities: outer, ..SketchItems::default() }));
    let s = bench.sketch_held(sketch);
    let mut faults = Vec::new();
    if s.contours.get(around).is_some() {
        faults.push("the contour of the outer square stayed after it".to_owned());
    }
    let parents: Vec<_> = s.contours.iter().map(|c| c.parent).collect();
    if s.contours.len() != 1 {
        faults.push(format!("{} contours left, not the inner one alone", s.contours.len()));
    }
    if let Some(gone) = s.contours.iter().filter_map(|c| c.parent).find(|p| s.contours.get(*p).is_none()) {
        faults.push(format!("a contour lies inside {gone:?}, which is gone: {parents:?}"));
    }
    if s.contours.iter().any(|c| c.parent.is_some()) {
        faults.push(format!("the inner square still lies inside something: {parents:?}"));
    }
    let audit = bench.session.read().head().doc.audit();
    if !audit.is_empty() {
        faults.push(format!("the audit finds {audit:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// What a projection of a face leaves once it is let go of.
#[derive(Clone, Copy, Debug)]
enum LetGo {
    /// Removed: its curves and their points go with it.
    Removed,
    /// Released: its curves stay as plain geometry.
    Released,
}

/// A PROJECTION GOES WITH ITS CURVES: the outline of the top of a block of 20 x 20 projected into a sketch on XY is
/// four lines; the projection removed takes the record, the lines and their points, the sketch left with the points of
/// its frame alone; released, the record goes and the four lines stay, following nothing.
#[test]
fn a_projection_removed_takes_its_curves_and_one_released_leaves_them() {
    let mut faults = Vec::new();
    for how in [LetGo::Removed, LetGo::Released] {
        let mut bench = Bench::new(&format!("ported-delete-projection-{how:?}"));
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let top = bench.face_towards(block, UP);
        let sketch = bench.sketch();
        let empty = bench.sketch_held(sketch).points.len();
        let face = bench.face_ref(block, top);
        bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
            sketch,
            source: ProjSource::FaceOutline(face),
            follow: ProjectionFollow::Associative,
            usage: EntityUse::Geometry,
        })));
        let held = bench.sketch_held(sketch);
        let Some(projection) = held.projections.iter().next().map(|p| p.id) else {
            faults.push(format!("{how:?}: setup: no projection made"));
            continue;
        };
        if held.entities.len() != 4 {
            faults.push(format!("{how:?}: setup: the outline of the top is {} curves, not 4", held.entities.len()));
        }
        let at = ProjectionAt { sketch, projection };
        let request = match how {
            LetGo::Removed => SketchOp::RemoveProjection(at),
            LetGo::Released => SketchOp::ReleaseProjection(at),
        };
        bench.run(&OpRequest::Sketch(request));
        let s = bench.sketch_held(sketch);
        if !s.projections.is_empty() {
            faults.push(format!("{how:?}: the projection record stayed"));
        }
        let lines = s.entities.len();
        let points = s.points.len();
        match how {
            LetGo::Removed if lines != 0 || points != empty => {
                faults.push(format!(
                    "{how:?}: {lines} curves and {points} points left, not 0 and the {empty} of the frame"
                ));
            }
            LetGo::Released if lines != 4 => faults.push(format!("{how:?}: {lines} curves left, not the 4 lines")),
            LetGo::Removed | LetGo::Released => {}
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_projection_whose_body_is_not_built_leaves_its_curves_as_they_stand() {
    let mut bench = Bench::new("ported-delete-projection-unbuilt");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
    let top = bench.face_towards(block, UP);
    let sketch = bench.sketch();
    let face = bench.face_ref(block, top);
    bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::FaceOutline(face),
        follow: ProjectionFollow::Associative,
        usage: EntityUse::Geometry,
    })));
    let places = |bench: &Bench| -> Vec<Point2> {
        let held = bench.sketch_held(sketch);
        held.entities.iter().flat_map(|e| e.kind.points()).filter_map(|p| held.point_at(p)).collect()
    };
    let before = places(&bench);
    assert_eq!(bench.sketch_held(sketch).entities.len(), 4, "GUARD: the outline of the top is four lines");
    let off = qymcad_ops::NodeStateChange { node: block, state: qymcad_doc::NodeState::Suppressed };
    bench.run(&OpRequest::Timeline(qymcad_ops::TimelineOp::SetState(off)));
    bench.settle();
    let after = places(&bench);
    assert!(
        after.len() == before.len() && after.iter().zip(&before).all(|(a, b)| a.distance(*b) < SAME),
        "the block switched off, the projection of its top went from {before:?} to {after:?}"
    );
}

/// The request carrying the lone point `point` of `sketch` as `how` says.
fn carry(sketch: Id<SketchRec>, point: Id<SketchPointRec>, how: ItemTransform) -> OpRequest {
    OpRequest::Sketch(SketchOp::Transform(TransformItems {
        sketch,
        entities: Vec::new(),
        texts: Vec::new(),
        points: vec![point],
        how,
    }))
}

/// A LONE POINT IS MOVED AND TURNED LIKE A CURVE: the point at (10, 5) moved by (3, -2) stands at (13, 3), then
/// turned 90 deg about the origin at (-3, 13).
#[test]
fn a_point_standing_alone_is_moved_and_turned() {
    let Lone { mut bench, sketch, point, line: _ } = lone("ported-delete-lone-moved");
    let at = |bench: &Bench| bench.sketch_held(sketch).point_at(point);
    bench.run(&carry(sketch, point, ItemTransform::Move { by: Vec2 { x: 3.0, y: -2.0 } }));
    let moved = at(&bench);
    assert!(moved.is_some_and(|p| p.distance(Point2 { x: 13.0, y: 3.0 }) < SAME), "moved to {moved:?}");
    bench.run(&carry(sketch, point, ItemTransform::Rotate { about: Point2::ORIGIN, by: ValueInput::Literal(90.0) }));
    let turned = at(&bench);
    assert!(turned.is_some_and(|p| p.distance(Point2 { x: -3.0, y: 13.0 }) < SAME), "turned to {turned:?}");
}

/// A LONE POINT IS COPIED LIKE A CURVE: the point at (10, 5) copied 4 up lays one point of its own at (10, 9) and
/// stays where it stood.
#[test]
fn a_point_standing_alone_copied_lays_another_point() {
    let Lone { mut bench, sketch, point, line: _ } = lone("ported-delete-lone-copied");
    let made = bench.run(&carry(sketch, point, ItemTransform::Copy { by: Vec2 { x: 0.0, y: 4.0 } }));
    let copies = points(&made);
    let s = bench.sketch_held(sketch);
    assert_eq!(copies.len(), 1, "one copy of one point, got {copies:?}");
    let copy = s.points.get(copies[0]).map(|p| p.at);
    assert!(copy.is_some_and(|p| p.distance(Point2 { x: 10.0, y: 9.0 }) < SAME), "the copy stands at {copy:?}");
    let source = s.point_at(point);
    assert!(source.is_some_and(|p| p.distance(Point2 { x: 10.0, y: 5.0 }) < SAME), "the source moved to {source:?}");
}

/// A LONE POINT MOVED LETS GO OF WHAT TIES IT TO WHAT STAYS: the point at (10, 5) held level with a point alone at
/// (20, 5) and moved by (3, -2) stands at (13, 3), the other where it stood; the tie between them goes, as a curve's
/// tie to what stays goes when the curve is moved.
#[test]
fn a_point_standing_alone_moved_lets_go_of_its_tie_to_what_stays() {
    let Lone { mut bench, sketch, point, line: _ } = lone("ported-delete-lone-tied");
    let other = points(&bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 20.0, y: 5.0 }))))[0];
    let level = ConstraintKind::Horizontal { first: point, second: other };
    let tie = AddConstraint { sketch, kind: level.clone(), if_held: HeldTie::Refused };
    bench.run(&OpRequest::Sketch(SketchOp::Constrain(tie)));
    bench.run(&carry(sketch, point, ItemTransform::Move { by: Vec2 { x: 3.0, y: -2.0 } }));
    let s = bench.sketch_held(sketch);
    let at = |p| s.point_at(p);
    let moved = at(point).is_some_and(|p| p.distance(Point2 { x: 13.0, y: 3.0 }) < SAME);
    let stayed = at(other).is_some_and(|p| p.distance(Point2 { x: 20.0, y: 5.0 }) < SAME);
    assert!(moved && stayed, "the point moved stands at {:?}, the other at {:?}", at(point), at(other));
    assert!(!s.constraints.iter().any(|c| c.kind == level), "the tie to the point that stayed was kept");
}

/// A CURVE ON THE ORIGIN DELETED LEAVES THE ORIGIN: a circle of R5 drawn about the origin of the sheet has a centre of
/// its own tied to the origin; deleted, it takes that centre and the tie, and never a point of the frame, the origin
/// standing where it stood.
#[test]
fn a_curve_on_the_origin_deleted_leaves_the_origin() {
    let mut bench = Bench::new("ported-delete-on-the-origin");
    let sketch = bench.sketch();
    let frame = bench.sketch_held(sketch).frame;
    let ties_before: Vec<_> = bench.sketch_held(sketch).constraints.iter().map(|c| c.id).collect();
    let made = bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::On(frame.origin), rim: Point2 { x: 5.0, y: 0.0 } }),
    );
    let circle = curves(&made)[0];
    let own: Vec<Id<SketchPointRec>> = points(&made).into_iter().filter(|p| !frame.holds(*p)).collect();
    let ties: Vec<_> =
        bench.sketch_held(sketch).constraints.iter().map(|c| c.id).filter(|id| !ties_before.contains(id)).collect();
    bench.run(&delete(sketch, SketchItems { entities: vec![circle], ..SketchItems::default() }));
    let held = bench.sketch_held(sketch);
    assert!(!own.is_empty() && !ties.is_empty(), "GUARD: the circle has a centre of its own tied to the origin");
    assert!(held.entities.get(circle).is_none(), "GUARD: the circle is deleted");
    let kept: Vec<_> = own.iter().filter(|p| held.points.get(**p).is_some()).collect();
    assert!(kept.is_empty(), "the points of the circle {kept:?} stayed");
    assert!(ties.iter().all(|id| held.constraints.get(*id).is_none()), "the tie of the centre to the origin stayed");
    let frame_gone: Vec<_> = frame.points().filter(|p| held.points.get(*p).is_none()).collect();
    assert!(frame_gone.is_empty(), "the points of the frame {frame_gone:?} went with the circle");
    assert_eq!(held.point_at(frame.origin), Some(Point2::ORIGIN), "the origin moved");
}
