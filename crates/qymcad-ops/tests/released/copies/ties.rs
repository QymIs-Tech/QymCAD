//! The ties a copy carries: the constraints inside what a copy and a paste copy, a constraint on a curve copied, the
//! ties a pattern carries and the symmetry a mirror holds its image by.

use super::*;

/// A rectangle 10 x 6 from (5, 5), its bottom 10 long, its first corner fixed and its opposite corner's distance from
/// the origin of the sheet dimensioned (the fixed corner holds no freedom a dimension could take): its sides and what
/// holds them.
fn tied_rectangle(bench: &mut Bench, sketch: Id<SketchRec>) -> Vec<Id<EntityRec>> {
    let made = bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 5.0, y: 5.0 }),
            opposite: Point2 { x: 15.0, y: 11.0 },
        }),
    );
    let held = bench.sketch_held(sketch);
    let corners = rect(&held).expect("the rectangle").corners;
    let bottom = ConstraintKind::Distance { first: corners.first, second: corners.second, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, bottom, 10.0, HeldSize::Refused));
    bench.run(&constrain(sketch, ConstraintKind::Fixed { point: corners.first }, HeldTie::Refused));
    let from_origin =
        ConstraintKind::Distance { first: held.frame.origin, second: corners.third, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, from_origin, (15f64 * 15.0 + 11.0 * 11.0).sqrt(), HeldSize::Refused));
    curves(&made)
}

/// A COPY CARRIES THE CONSTRAINTS INSIDE WHAT IT COPIES ONLY: a rectangle with its bottom dimensioned, a corner fixed
/// and its distance from the origin of the sheet dimensioned, copied 20 right and pasted 20 right and 20 up; the
/// constraints the copy brings stand on its own points alone - the bottom and the sides held as before - and no fixed
/// point or dimension to the sheet comes along.
#[test]
fn a_copy_and_a_paste_carry_the_constraints_inside_what_they_copy_only() {
    let mut faults = Vec::new();
    for copying in [Copying::Copy, Copying::Paste] {
        let mut bench = Bench::new(&format!("ported-copies-inside-{copying:?}"));
        let sketch = bench.sketch();
        let taken = tied_rectangle(&mut bench, sketch);
        let before = bench.sketch_held(sketch);
        copy(&mut bench, sketch, taken, copying);
        let after = bench.sketch_held(sketch);
        let fresh: Vec<&ConstraintRec> =
            after.constraints.iter().filter(|c| before.constraints.get(c.id).is_none()).collect();
        let new_point = |p| before.points.get(p).is_none();
        let mut ties = 0;
        let mut sizes = 0;
        for c in &fresh {
            let mut all_new = true;
            c.kind.each_point(&mut |p| all_new &= new_point(p));
            if matches!(c.kind, ConstraintKind::Fixed { .. }) {
                faults.push(format!("{copying:?}: the fixed corner came along"));
            } else if !all_new {
                faults.push(format!("{copying:?}: {:?} of the copy stands on a point outside it", c.kind));
            } else if c.dimension.is_some() {
                sizes += 1;
            } else {
                ties += 1;
            }
        }
        if sizes != 1 || ties == 0 {
            faults.push(format!(
                "{copying:?}: the copy brought {sizes} dimensions and {ties} ties, not the bottom and its sides"
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CONSTRAINT ON A CURVE COMES WITH ITS COPY: a line ending on a spline, both copied and pasted 40 right, lays the
/// end of the copied line on the copied spline.
#[test]
fn a_constraint_on_a_curve_comes_with_the_copy_of_the_curve() {
    let mut bench = Bench::new("ported-copies-on-a-curve");
    let sketch = bench.sketch();
    let nodes = [[0.0, 0.0], [10.0, 6.0], [20.0, 0.0], [30.0, 6.0]].map(|[x, y]| Spot::At(Point2 { x, y }));
    let spline =
        curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes: nodes.to_vec(), ends: SplineEnds::Open })))[0];
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 5.0, y: -10.0 }), to: Spot::At(Point2 { x: 6.0, y: 3.0 }) }),
    ))[0];
    let end = ends(&bench.sketch_held(sketch), line).end;
    let on = ConstraintKind::PointOnCurve { point: end, curve: CurveRef::Spline { curve: spline } };
    bench.run(&constrain(sketch, on, HeldTie::Refused));
    let before = bench.sketch_held(sketch);
    copy(&mut bench, sketch, vec![line, spline], Copying::Paste);
    let after = bench.sketch_held(sketch);
    let copied = after
        .entities
        .iter()
        .find(|e| before.entities.get(e.id).is_none() && matches!(e.kind, EntityKind::Spline { .. }))
        .map(|e| e.id)
        .expect("the copied spline");
    let on_copy = after.constraints.iter().any(|c| {
        matches!(c.kind, ConstraintKind::PointOnCurve { point, curve: CurveRef::Spline { curve } }
            if curve == copied && before.points.get(point).is_none())
    });
    assert!(on_copy, "the copy of the line does not stand on the copy of the spline");
    let items = qymcad_ops::SketchItems { entities: vec![spline], ..qymcad_ops::SketchItems::default() };
    bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(qymcad_ops::DeleteItems { sketch, items })));
    let left = bench.sketch_held(sketch);
    let still =
        left.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::PointOnCurve { point, .. } if point == end));
    assert!(!still, "the spline deleted left the end of the line tied onto it");
}

/// A PATTERN CARRIES THE TIES OF WHAT IT COPIES: a line ending on a spline, both laid three in a row and three round
/// the origin, lays the end of every copied line on its copied spline, as a copy does (a mirror holds its image by
/// symmetry instead). Reported
/// behaviour: the mirror and the patterns carried no constraints; the released ones carried only the dimensions and the
/// ties of a figure taken whole.
#[test]
fn a_pattern_carries_the_ties_of_what_it_copies() {
    let mut faults = Vec::new();
    for copying in [Copying::Linear, Copying::Circular(3.0)] {
        let mut bench = Bench::new(&format!("ported-copies-ties-{copying:?}"));
        let sketch = bench.sketch();
        let nodes = [[10.0, 0.0], [20.0, 6.0], [30.0, 0.0], [40.0, 6.0]].map(|[x, y]| Spot::At(Point2 { x, y }));
        let spline =
            curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes: nodes.to_vec(), ends: SplineEnds::Open })))[0];
        let line = curves(&bench.draw(
            sketch,
            Shape::Line(LineBy {
                from: Spot::At(Point2 { x: 15.0, y: -10.0 }),
                to: Spot::At(Point2 { x: 16.0, y: 3.0 }),
            }),
        ))[0];
        let end = ends(&bench.sketch_held(sketch), line).end;
        let on = ConstraintKind::PointOnCurve { point: end, curve: CurveRef::Spline { curve: spline } };
        bench.run(&constrain(sketch, on, HeldTie::Refused));
        let before = bench.sketch_held(sketch);
        copy(&mut bench, sketch, vec![line, spline], copying);
        let after = bench.sketch_held(sketch);
        let copied: Vec<Id<EntityRec>> = after
            .entities
            .iter()
            .filter(|e| before.entities.get(e.id).is_none() && matches!(e.kind, EntityKind::Spline { .. }))
            .map(|e| e.id)
            .collect();
        let tied = copied
            .iter()
            .filter(|spline| {
                after.constraints.iter().any(|c| {
                    matches!(c.kind, ConstraintKind::PointOnCurve { point, curve: CurveRef::Spline { curve } }
                        if curve == **spline && before.points.get(point).is_none())
                })
            })
            .count();
        if copied.is_empty() || tied != copied.len() {
            faults.push(format!(
                "{copying:?}: {} copied splines, {tied} with the end of a copied line on them",
                copied.len()
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Whether `copying` holds its copies by symmetry: a mirror, about a line or a point.
pub(super) fn held_by_symmetry(copying: Copying) -> bool {
    matches!(copying, Copying::Mirror | Copying::MirrorAboutPoint)
}

/// A MIRROR HOLDS ITS IMAGE BY SYMMETRY, so the image follows its source: a line from (5, 0) to (5, 10) and a circle of
/// 5 about (20, 5) mirrored across the upright axis lay the two ends and the centre symmetric and the circles of equal
/// radius; the source line sized 20 long and the source circle 8 across, the image line is 20 long and the image
/// circle 8 across. Reported behaviour: the mirror laid no symmetry, and an edit of the source left its image as it was.
#[test]
fn a_mirror_holds_its_image_by_symmetry() {
    let mut bench = Bench::new("ported-mirror-symmetry");
    let sketch = bench.sketch();
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 5.0, y: 0.0 }), to: Spot::At(Point2 { x: 5.0, y: 10.0 }) }),
    ))[0];
    let circle = curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 20.0, y: 5.0 }),
            rim: Point2 { x: 25.0, y: 5.0 },
        }),
    ))[0];
    copy(&mut bench, sketch, vec![line, circle], Copying::Mirror);
    let held = bench.sketch_held(sketch);
    let symmetric = held.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Symmetric { .. })).count();
    let equal = held.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::EqualRadius { .. })).count();
    let mut faults = Vec::new();
    if symmetric != 3 || equal != 1 {
        faults.push(format!("{symmetric} symmetric pairs and {equal} equal radii laid, not 3 and 1"));
    }
    let ends = ends(&held, line);
    let long = ConstraintKind::Distance { first: ends.start, second: ends.end, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, long, 20.0, HeldSize::Refused));
    let Some(EntityKind::Circle { centre, .. }) = held.entities.get(circle).map(|e| e.kind.clone()) else {
        panic!("the circle")
    };
    let round = ConstraintKind::Diameter { centre, size: RoundSize::Diameter };
    bench.run(&dimension(sketch, round, 8.0, HeldSize::Refused));
    let after = bench.sketch_held(sketch);
    let images: Vec<f64> = after
        .entities
        .iter()
        .filter(|e| e.id != line && e.id != circle)
        .filter_map(|e| match e.kind {
            EntityKind::Line(points) => Some(after.point_at(points.start)?.distance(after.point_at(points.end)?)),
            EntityKind::Circle { .. } => after.radius_of(e).map(|r| 2.0 * r.mm),
            EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
        })
        .collect();
    if !(images.iter().any(|l| (l - 20.0).abs() < 1e-6) && images.iter().any(|d| (d - 8.0).abs() < 1e-6)) {
        faults.push(format!("the source sized 20 long and 8 across, the images measure {images:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
