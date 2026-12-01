//! A PATTERN OF A SKETCH IS ONE EDITABLE RECORD, AND A TURN OF FREE GEOMETRY IS A PURE TURN: a circle laid in a grid of
//! 3 by 2, 5 and 4 apart, gives five copies, one at the far corner (10, 4) and one in the second row (0, 4); laid 3 in
//! a row 5 apart it gives two copies, edited to 4 three, the last at x = 15, and deleted only the source stays; two
//! lines with nothing holding them turned 90 deg about the origin take every point (x, y) to (-y, x). A point standing
//! alone is patterned as a curve is.

use qymcad_doc::{EntityKind, EntityRec, Id, SketchRec};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    CircleBy, ItemTransform, LinearLayout, MirrorAbout, MirrorItems, OpRequest, PatternAt, PatternLayout, Shape,
    SketchOp, SketchPattern, Spot,
};

use crate::bench::{Bench, curves, points};
use crate::kit::{Leg, SAME, lines, lit, row_by_step, transformed};

/// A circle of R1 about the origin in a fresh sketch: the bench, the sketch and the circle.
struct Source {
    bench: Bench,
    sketch: Id<SketchRec>,
    circle: Id<EntityRec>,
}

fn source(name: &str) -> Source {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let circle = curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2::ORIGIN), rim: Point2 { x: 1.0, y: 0.0 } }),
    ))[0];
    Source { bench, sketch, circle }
}

/// The centres of the circles of `sketch`.
fn centres(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Point2> {
    let s = bench.sketch_held(sketch);
    s.entities
        .iter()
        .filter_map(|e| if let EntityKind::Circle { centre, .. } = e.kind { s.point_at(centre) } else { None })
        .collect()
}

/// Whether a circle of `sketch` stands about `at`.
fn about(bench: &Bench, sketch: Id<SketchRec>, at: Point2) -> bool {
    centres(bench, sketch).iter().any(|c| c.distance(at) < SAME)
}

#[test]
fn a_grid_of_three_by_two_lays_five_copies() {
    let Source { mut bench, sketch, circle } = source("ported-patterns-grid");
    let layout = LinearLayout {
        first: row_by_step(3.0, Vec2 { x: 5.0, y: 0.0 }),
        second: Some(row_by_step(2.0, Vec2 { x: 0.0, y: 4.0 })),
    };
    bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source: vec![circle],
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(layout)),
    })));
    let mut faults = Vec::new();
    let circles = centres(&bench, sketch).len();
    if circles != 6 {
        faults.push(format!("a grid of 3 by 2 holds {circles} circles, not the source and five copies"));
    }
    for at in [Point2 { x: 10.0, y: 4.0 }, Point2 { x: 0.0, y: 4.0 }] {
        if !about(&bench, sketch, at) {
            faults.push(format!("no copy about {at:?}: {:?}", centres(&bench, sketch)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_pattern_edited_lays_its_copies_again_and_deleted_leaves_the_source() {
    let Source { mut bench, sketch, circle } = source("ported-patterns-edited");
    let laid = |pattern, count| {
        let layout = LinearLayout { first: row_by_step(count, Vec2 { x: 5.0, y: 0.0 }), second: None };
        OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
            sketch,
            pattern,
            source: vec![circle],
            points: Vec::new(),
            layout: PatternLayout::Linear(Box::new(layout)),
        }))
    };
    bench.run(&laid(None, 3.0));
    let mut faults = Vec::new();
    if centres(&bench, sketch).len() != 3 {
        faults.push(format!("three in a row: {} circles", centres(&bench, sketch).len()));
    }
    let pattern = bench.sketch_held(sketch).patterns.iter().next().map(|p| p.id).expect("the pattern");
    bench.run(&laid(Some(pattern), 4.0));
    if centres(&bench, sketch).len() != 4 || !about(&bench, sketch, Point2 { x: 15.0, y: 0.0 }) {
        faults.push(format!("edited to four: circles about {:?}", centres(&bench, sketch)));
    }
    if bench.sketch_held(sketch).patterns.len() != 1 {
        faults.push("the edit laid a second pattern".to_owned());
    }
    bench.run(&OpRequest::Sketch(SketchOp::DeletePattern(PatternAt { sketch, pattern })));
    let left = bench.sketch_held(sketch);
    if left.entities.len() != 1 || left.entities.get(circle).is_none() || !left.patterns.is_empty() {
        faults.push(format!(
            "deleted: {} curves and {} patterns left, not the source alone",
            left.entities.len(),
            left.patterns.len()
        ));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn two_free_lines_turned_90_deg_about_the_origin_take_every_point_to_its_turn() {
    let mut bench = Bench::new("ported-patterns-free-turn");
    let sketch = bench.sketch();
    let legs = [
        Leg { from: Point2::ORIGIN, to: Point2 { x: 10.0, y: 0.0 } },
        Leg { from: Point2 { x: 10.0, y: 0.0 }, to: Point2 { x: 10.0, y: 10.0 } },
    ];
    let drawn = lines(&mut bench, sketch, &legs);
    let before = bench.sketch_held(sketch);
    bench.run(&transformed(sketch, drawn, ItemTransform::Rotate { about: Point2::ORIGIN, by: lit(90.0) }));
    let after = bench.sketch_held(sketch);
    let off: Vec<String> = before
        .points
        .iter()
        .filter(|p| !before.frame.holds(p.id))
        .filter_map(|p| {
            let now = after.points.get(p.id)?.at;
            (now.distance(Point2 { x: -p.at.y, y: p.at.x }) > 1e-9).then(|| format!("{:?} -> {now:?}", p.at))
        })
        .collect();
    assert!(off.is_empty(), "a turn of 90 deg about the origin: {off:?}");
}

/// Whether `sketch` holds a point standing at `at`.
fn point_stands(bench: &Bench, sketch: Id<SketchRec>, at: Point2) -> bool {
    bench.sketch_held(sketch).points.iter().any(|p| p.at.distance(at) < SAME)
}

/// A POINT STANDING ALONE IS PATTERNED AS A CURVE IS: a point drawn alone at (10, 5) laid 3 in a row 5 apart gives free
/// points at (15, 5) and (20, 5); edited to 2 the one at 20 goes; the pattern deleted the one at 15 goes and the source
/// stays.
#[test]
fn a_point_standing_alone_is_patterned_edited_and_taken_back() {
    let mut bench = Bench::new("ported-patterns-lone-point");
    let sketch = bench.sketch();
    let made = bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 10.0, y: 5.0 })));
    let point = points(&made)[0];
    let laid = |pattern, count| {
        let layout = LinearLayout { first: row_by_step(count, Vec2 { x: 5.0, y: 0.0 }), second: None };
        OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
            sketch,
            pattern,
            source: Vec::new(),
            points: vec![point],
            layout: PatternLayout::Linear(Box::new(layout)),
        }))
    };
    bench.run(&laid(None, 3.0));
    let at = |x| Point2 { x, y: 5.0 };
    let mut faults = Vec::new();
    if !point_stands(&bench, sketch, at(15.0)) || !point_stands(&bench, sketch, at(20.0)) {
        faults.push("three in a row: no free points at 15 and 20".to_owned());
    }
    let pattern = bench.sketch_held(sketch).patterns.iter().next().map(|p| p.id).expect("the pattern");
    bench.run(&laid(Some(pattern), 2.0));
    if !point_stands(&bench, sketch, at(15.0)) || point_stands(&bench, sketch, at(20.0)) {
        faults.push("edited to two: the point at 15 went or the one at 20 stayed".to_owned());
    }
    bench.run(&OpRequest::Sketch(SketchOp::DeletePattern(PatternAt { sketch, pattern })));
    if point_stands(&bench, sketch, at(15.0)) || !point_stands(&bench, sketch, at(10.0)) {
        faults.push("deleted: the copy at 15 stayed or the source went".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PATTERN OF A SLOT REPEATS NO CONSTRAINT AND A CIRCLE BESIDE IT FOLLOWS ITS SOURCE: a slot of width 3 and a circle
/// of R1 laid twice 20 apart - the copy of the slot keeps the ties of its own (its two ends held equal, its sides
/// tangent, its width) as references its images hold, each round copy is tied to the radius of its source, and the
/// sketch has nothing redundant, as the source alone has nothing. Reported behaviour: each round copy was tied to its
/// source on top of the ties that already held its radius, and the sketch counted a constraint too many.
#[test]
fn a_pattern_of_a_slot_repeats_no_constraint() {
    let mut bench = Bench::new("ported-patterns-slot");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Slot(qymcad_ops::SlotBy {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            second: Point2 { x: 10.0, y: 0.0 },
            width: qymcad_doc::ValueInput::Literal(3.0),
        }),
    );
    let circle = bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 30.0, y: 0.0 }),
            rim: Point2 { x: 31.0, y: 0.0 },
        }),
    );
    let alone = crate::kit::freedom(&bench, sketch).redundant;
    let equal = |bench: &Bench| {
        let held = bench.sketch_held(sketch);
        held.constraints.iter().filter(|c| matches!(c.kind, qymcad_doc::ConstraintKind::EqualRadius { .. })).count()
    };
    let before = equal(&bench);
    let mut source = curves(&made);
    source.extend(curves(&circle));
    bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source,
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(LinearLayout {
            first: row_by_step(2.0, Vec2 { x: 0.0, y: 20.0 }),
            second: None,
        })),
    })));
    let after = crate::kit::freedom(&bench, sketch);
    // the copy is held by the images of its source: each round copy - the two ends of the slot and the circle - is
    // tied to the radius of its source, and the slot's own tie is carried to its copy as a reference the images hold
    let laid = equal(&bench) - before;
    assert!(
        alone == 0 && after.redundant == 0 && after.conflicts == 0 && laid == 4,
        "the source repeats {alone}; with its copies {after:?}, equal radii laid {laid}"
    );
}

/// A COPY OF A SLOT SIZED ON ITS SECOND END FOLLOWS ITS SOURCE: a slot of width 3, a radius of 2 laid on the end about
/// its second centre, the slot laid twice 20 apart, then that radius set to 2.5 - the ends of the copy take 2.5, and
/// the sketch has nothing redundant. Reported behaviour: the ties of the copy to its source were let go the latest
/// first, the tie of that end with the copied size went, then the other, and the copy kept 2.
#[test]
fn a_copy_of_a_slot_sized_on_its_second_end_follows_its_source() {
    use qymcad_doc::{ConstraintKind, DimensionValue, EntityKind, RoundSize, ValueInput, ValueKey};
    use qymcad_ops::{HeldSize, SetValue, ValueOp};
    let mut bench = Bench::new("ported-patterns-slot-sized");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Slot(qymcad_ops::SlotBy {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            second: Point2 { x: 10.0, y: 0.0 },
            width: ValueInput::Literal(3.0),
        }),
    );
    let source = curves(&made);
    let held = bench.sketch_held(sketch);
    let second = source
        .iter()
        .find_map(|id| match held.entities.get(*id)?.kind {
            EntityKind::Arc(arc) => Some(arc.centre).filter(|c| held.point_at(*c).is_some_and(|at| at.x > 5.0)),
            EntityKind::Line(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => None,
        })
        .expect("the end about the second centre");
    let sized = bench.run(&crate::ties::dimension(
        sketch,
        ConstraintKind::Diameter { centre: second, size: RoundSize::Radius },
        2.0,
        HeldSize::Refused,
    ));
    let constraint = sized
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(c) = id { Some(*c) } else { None })
        .expect("the radius");
    bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source,
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(LinearLayout {
            first: row_by_step(2.0, Vec2 { x: 0.0, y: 20.0 }),
            second: None,
        })),
    })));
    bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue {
        key: ValueKey::Dimension(DimensionValue { sketch, constraint }),
        input: ValueInput::Literal(2.5),
    })));
    let held = bench.sketch_held(sketch);
    let radii: Vec<f64> = held
        .entities
        .iter()
        .filter_map(|e| match e.kind {
            EntityKind::Arc(arc) => Some(held.point_at(arc.centre)?.distance(held.point_at(arc.start)?)),
            EntityKind::Line(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => None,
        })
        .collect();
    let after = crate::kit::freedom(&bench, sketch);
    assert!(
        radii.len() == 4 && radii.iter().all(|r| (r - 2.5).abs() < 1e-6) && after.redundant == 0,
        "the ends stand at radii {radii:?}; {after:?}"
    );
}

/// A MIRROR IS ONE RECORD, LAID ANEW IN PLACE: a circle of R1 about (5, 0) mirrored about the Y axis keeps a record
/// of the mirror with its source and its one copy about (-5, 0); the mirror reopened about the X axis lays its copy
/// again in place of the old, about (5, 0) on the axis itself: two circles, none about (-5, 0), the record the same
/// with a new copy; deleted, only the source stays.
#[test]
fn a_mirror_is_one_record_laid_anew_in_place_and_deleted_with_its_copy() {
    let mut bench = Bench::new("ported-mirror-record");
    let sketch = bench.sketch();
    let circle = curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2 { x: 5.0, y: 0.0 }), rim: Point2 { x: 6.0, y: 0.0 } }),
    ))[0];
    let mirror = |about, mirror| {
        OpRequest::Sketch(SketchOp::Mirror(MirrorItems {
            sketch,
            entities: vec![circle],
            points: Vec::new(),
            about,
            mirror,
        }))
    };
    bench.run(&mirror(MirrorAbout::Axis(qymcad_doc::Axis2::Y), None));
    let held = bench.sketch_held(sketch);
    let records: Vec<_> = held.patterns.iter().cloned().collect();
    let [record] = records.as_slice() else {
        panic!("the mirror laid {} records, not one", records.len());
    };
    let first_copy = record.copies.clone();
    let mirrored = matches!(record.kind, qymcad_doc::PatternKind::Mirror(MirrorAbout::Axis(qymcad_doc::Axis2::Y)))
        && record.source == vec![circle]
        && first_copy.len() == 1
        && about(&bench, sketch, Point2 { x: -5.0, y: 0.0 });
    let id = record.id;
    bench.run(&mirror(MirrorAbout::Axis(qymcad_doc::Axis2::X), Some(id)));
    let held = bench.sketch_held(sketch);
    let again = held.patterns.get(id).cloned();
    let circles = centres(&bench, sketch).len();
    let old_gone = !about(&bench, sketch, Point2 { x: -5.0, y: 0.0 });
    bench.run(&OpRequest::Sketch(SketchOp::DeletePattern(PatternAt { sketch, pattern: id })));
    let left = centres(&bench, sketch);
    assert!(mirrored, "the record of the mirror about Y: {record:?}");
    let again = again.expect("the record of the mirror reopened");
    assert!(
        matches!(again.kind, qymcad_doc::PatternKind::Mirror(MirrorAbout::Axis(qymcad_doc::Axis2::X)))
            && again.copies.len() == 1
            && again.copies != first_copy
            && circles == 2
            && old_gone,
        "the mirror laid anew about X: {again:?}, {circles} circles, the old copy gone {old_gone}"
    );
    assert!(
        matches!(left.as_slice(), [only] if only.distance(Point2 { x: 5.0, y: 0.0 }) < SAME),
        "the mirror deleted left circles about {left:?}, not the source alone"
    );
}

/// The ties of `sketch` that hold a point on a line.
fn points_on_lines(bench: &Bench, sketch: Id<SketchRec>) -> usize {
    bench
        .sketch_held(sketch)
        .constraints
        .iter()
        .filter(|c| matches!(c.kind, qymcad_doc::ConstraintKind::PointOnLine { .. }))
        .count()
}

/// A MIRROR LAID ANEW TAKES AWAY THE TIES IT LAID, AND ITS SOURCE DELETED LEAVES ITS IMAGE: the line from (0, 5) to
/// (8, 5) mirrored about the Y axis leaves its start on the axis, held there by one tie; the mirror reopened about the
/// X axis lays its image below, the start no longer held on the Y axis - no tie on a line is left; the source deleted,
/// the image stays, and so does the record. Reported behaviour: the tie on the old axis
/// stayed, and laid again on the same axis it stood twice.
#[test]
fn a_mirror_laid_anew_takes_its_ties_away_and_its_source_deleted_leaves_its_image() {
    let mut bench = Bench::new("ported-mirror-ties");
    let sketch = bench.sketch();
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(qymcad_ops::LineBy {
            from: Spot::At(Point2 { x: 0.0, y: 5.0 }),
            to: Spot::At(Point2 { x: 8.0, y: 5.0 }),
        }),
    ))[0];
    let mirror = |about, mirror| {
        OpRequest::Sketch(SketchOp::Mirror(MirrorItems {
            sketch,
            entities: vec![line],
            points: Vec::new(),
            about,
            mirror,
        }))
    };
    bench.run(&mirror(MirrorAbout::Axis(qymcad_doc::Axis2::Y), None));
    let on_axis = points_on_lines(&bench, sketch);
    let id = bench.sketch_held(sketch).patterns.iter().next().map(|p| p.id).expect("the record of the mirror");
    bench.run(&mirror(MirrorAbout::Axis(qymcad_doc::Axis2::Y), Some(id)));
    let again_on_y = points_on_lines(&bench, sketch);
    bench.run(&mirror(MirrorAbout::Axis(qymcad_doc::Axis2::X), Some(id)));
    let after_x = points_on_lines(&bench, sketch);
    let items = qymcad_ops::SketchItems { entities: vec![line], ..qymcad_ops::SketchItems::default() };
    bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(qymcad_ops::DeleteItems { sketch, items })));
    let left = bench.sketch_held(sketch);
    let lines_left = left.entities.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).count();
    let record_left = left.patterns.get(id).is_some();
    assert!(
        on_axis == 1 && again_on_y == 1 && after_x == 0,
        "ties of a point on a line: {on_axis} laid, {again_on_y} laid again on Y, {after_x} about X"
    );
    assert!(lines_left == 1 && record_left, "the source deleted left {lines_left} lines, the record {record_left}");
}

/// A MIRROR WHOSE COPIES ARE DELETED GOES WITH THEM: the line from (0, 5) to (8, 5) mirrored about the Y axis, its one
/// copy deleted by hand - the record of the mirror goes too, and so does the tie that held the start on the axis; the
/// source stays. Reported behaviour: a record left with no copy could be neither reopened
/// nor deleted.
#[test]
fn a_mirror_whose_copies_are_deleted_goes_with_them() {
    let mut bench = Bench::new("ported-mirror-orphan");
    let sketch = bench.sketch();
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(qymcad_ops::LineBy {
            from: Spot::At(Point2 { x: 0.0, y: 5.0 }),
            to: Spot::At(Point2 { x: 8.0, y: 5.0 }),
        }),
    ))[0];
    bench.run(&OpRequest::Sketch(SketchOp::Mirror(MirrorItems {
        sketch,
        entities: vec![line],
        points: Vec::new(),
        about: MirrorAbout::Axis(qymcad_doc::Axis2::Y),
        mirror: None,
    })));
    let copies = bench.sketch_held(sketch).patterns.iter().next().map(|p| p.copies.clone()).expect("the mirror");
    let items = qymcad_ops::SketchItems { entities: copies, ..qymcad_ops::SketchItems::default() };
    bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(qymcad_ops::DeleteItems { sketch, items })));
    let left = bench.sketch_held(sketch);
    let records = left.patterns.iter().count();
    let ties = points_on_lines(&bench, sketch);
    let source = left.entities.contains(line);
    assert!(
        records == 0 && ties == 0 && source,
        "the copy deleted left {records} records, {ties} ties, source {source}"
    );
}

/// THE COPIES OF A PATTERN FOLLOW THEIR SOURCE: the line from (0, 0) to (10, 0) laid three times 10 apart up Y, its end
/// dragged to (15, 4) - the copies end at (15, 14) and (15, 24), each where the step takes the end of the source; then
/// the end of the last copy dragged to (20, 25) takes the source along, its end to (20, 5). Reported behaviour: an
/// edit of the source of a pattern left its copies where they were.
#[test]
fn the_copies_of_a_pattern_follow_their_source_and_lead_it() {
    let mut bench = Bench::new("ported-pattern-follows");
    let sketch = bench.sketch();
    let line = lines(&mut bench, sketch, &[Leg { from: Point2::ORIGIN, to: Point2 { x: 10.0, y: 0.0 } }])[0];
    let layout = LinearLayout { first: row_by_step(3.0, Vec2 { x: 0.0, y: 10.0 }), second: None };
    bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source: vec![line],
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(layout)),
    })));
    let end_near = |bench: &Bench, at: Point2| {
        let held = bench.sketch_held(sketch);
        held.points.iter().find(|p| p.at.distance(at) < 0.5).map(|p| p.id)
    };
    let source_end = end_near(&bench, Point2 { x: 10.0, y: 0.0 }).expect("the end of the source");
    let drag =
        |grip, to| OpRequest::Sketch(SketchOp::DragPoints(qymcad_ops::DragPoints { sketch, grip: vec![grip], to }));
    bench.run(&drag(source_end, Point2 { x: 15.0, y: 4.0 }));
    let followed: Vec<bool> = [Point2 { x: 15.0, y: 14.0 }, Point2 { x: 15.0, y: 24.0 }]
        .iter()
        .map(|at| {
            end_near(&bench, *at)
                .is_some_and(|p| bench.sketch_held(sketch).point_at(p).is_some_and(|q| q.distance(*at) < 1e-6))
        })
        .collect();
    let last_end = end_near(&bench, Point2 { x: 15.0, y: 24.0 }).expect("the end of the last copy");
    bench.run(&drag(last_end, Point2 { x: 20.0, y: 25.0 }));
    let led = bench.sketch_held(sketch).point_at(source_end);
    assert!(followed.iter().all(|f| *f), "the copies after the source was dragged: {followed:?}");
    assert!(
        led.is_some_and(|at| at.distance(Point2 { x: 20.0, y: 5.0 }) < 1e-6),
        "the copy dragged left the end of the source at {led:?}, not (20, 5)"
    );
}

/// A SIZE TYPED FOR A COPY SIZES ITS SOURCE AND EVERY COPY: a circle of R1 about (0, 0) given a radius of 2, laid three
/// times 10 apart, then 3 typed for the radius the second copy carried - the radius of the source reads 3, and every
/// circle stands at 3. Reported behaviour: a size changed on a copy changed nothing.
#[test]
fn a_size_typed_for_a_copy_sizes_its_source_and_every_copy() {
    use qymcad_doc::{ConstraintKind, DimensionValue, EntityKind, RoundSize, ValueInput, ValueKey};
    use qymcad_ops::{HeldSize, SetValue, ValueOp};
    let Source { mut bench, sketch, circle } = source("ported-pattern-copy-size");
    let centre = match bench.sketch_held(sketch).entities.get(circle).map(|e| e.kind.clone()) {
        Some(EntityKind::Circle { centre, .. }) => centre,
        Some(EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. })
        | None => panic!("the circle"),
    };
    let sized = bench.run(&crate::ties::dimension(
        sketch,
        ConstraintKind::Diameter { centre, size: RoundSize::Radius },
        2.0,
        HeldSize::Refused,
    ));
    let source_size = sized
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(c) = id { Some(*c) } else { None })
        .expect("the radius of the source");
    bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source: vec![circle],
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(LinearLayout {
            first: row_by_step(3.0, Vec2 { x: 10.0, y: 0.0 }),
            second: None,
        })),
    })));
    let held = bench.sketch_held(sketch);
    let pattern = held.patterns.iter().next().expect("the pattern");
    let carried = pattern
        .ties
        .iter()
        .copied()
        .find(|t| held.constraints.get(*t).is_some_and(|c| c.dimension.is_some()))
        .expect("a size the pattern carried onto a copy");
    bench.run(&OpRequest::Value(ValueOp::SetValue(SetValue {
        key: ValueKey::Dimension(DimensionValue { sketch, constraint: carried }),
        input: ValueInput::Literal(3.0),
    })));
    let held = bench.sketch_held(sketch);
    let source_reads = bench.doc(|doc| {
        qymcad_doc::evaluate(doc.doc(), &qymcad_ops::Specs)
            .number(&ValueKey::Dimension(DimensionValue { sketch, constraint: source_size }))
            .ok()
    });
    let radii: Vec<f64> = held
        .entities
        .iter()
        .filter_map(|e| match e.kind {
            EntityKind::Circle { centre, .. } => held.radius_about(centre).map(|r| r.mm),
            EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => None,
        })
        .collect();
    assert!(
        source_reads.is_some_and(|r| (r - 3.0).abs() < 1e-9)
            && radii.len() == 3
            && radii.iter().all(|r| (r - 3.0).abs() < 1e-6),
        "the source reads {source_reads:?}, the circles stand at radii {radii:?}"
    );
}

/// Which rows of a grid stand on the slanted line.
#[derive(Clone, Copy, Debug)]
enum OnLine {
    First,
    Second,
    Both,
}

/// How the angle of a row on the line is written.
#[derive(Clone, Copy, Debug)]
enum Written {
    Number,
    Formula,
}

/// What every row of the pattern of `sketch` is measured from, first row first.
fn rows_from(bench: &Bench, sketch: Id<SketchRec>) -> Vec<qymcad_doc::RowFrom> {
    let held = bench.sketch_held(sketch);
    held.patterns
        .iter()
        .flat_map(|p| match &p.kind {
            qymcad_doc::PatternKind::Linear(linear) => std::iter::once(linear.first.direction.from)
                .chain(linear.second.iter().map(|r| r.direction.from))
                .collect(),
            qymcad_doc::PatternKind::Circular(_)
            | qymcad_doc::PatternKind::Path(_)
            | qymcad_doc::PatternKind::Mirror(_) => Vec::new(),
        })
        .collect()
}

/// Whether the circles of `sketch` stand where `due` are, in any order.
fn stand_at(bench: &Bench, sketch: Id<SketchRec>, due: &[Point2]) -> bool {
    let now = centres(bench, sketch);
    now.len() == due.len() && due.iter().all(|d| now.iter().any(|c| c.distance(*d) < SAME))
}

/// A ROW ON A LINE A DELETE TAKES LETS GO OF THE LINE AND ITS COPIES STAND: a circle laid in a grid of 2 by 2 whose
/// first, second or both rows are measured from a slanted line (3, 4 long, from (10, 0)), at 10 deg from it written as
/// a number or as a formula; the line deleted - every copy stands where it stood and the rows on the line are measured
/// from the X axis; undone - the rows stand on the line again; redone - on the X axis again, the copies unmoved.
#[test]
fn a_row_on_a_line_a_delete_takes_lets_go_of_it_and_its_copies_stand() {
    let mut faults = Vec::new();
    for on in [OnLine::First, OnLine::Second, OnLine::Both] {
        for written in [Written::Number, Written::Formula] {
            let Source { mut bench, sketch, circle } = source("ported-patterns-row-line");
            let line =
                lines(&mut bench, sketch, &[Leg { from: Point2 { x: 10.0, y: 0.0 }, to: Point2 { x: 13.0, y: 4.0 } }])
                    [0];
            let angle = match written {
                Written::Number => lit(10.0),
                Written::Formula => crate::kit::formula("5 + 5"),
            };
            let row = |from: qymcad_doc::RowFrom, angle: qymcad_doc::ValueInput| qymcad_ops::PatternRowBy {
                count: lit(2.0),
                spacing: lit(5.0),
                direction: qymcad_ops::RowDirectionBy { from, angle, way: qymcad_doc::RowWay::Along },
            };
            let on_line = |row_on: bool, axis: qymcad_doc::RowFrom| {
                if row_on { row(qymcad_doc::RowFrom::Line(line), angle.clone()) } else { row(axis, lit(0.0)) }
            };
            let first = on_line(matches!(on, OnLine::First | OnLine::Both), qymcad_doc::RowFrom::AxisX);
            let second = on_line(matches!(on, OnLine::Second | OnLine::Both), qymcad_doc::RowFrom::AxisY);
            bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
                sketch,
                pattern: None,
                source: vec![circle],
                points: Vec::new(),
                layout: PatternLayout::Linear(Box::new(LinearLayout { first, second: Some(second) })),
            })));
            bench.settle();
            let laid = centres(&bench, sketch);
            let gone = qymcad_ops::SketchItems { entities: vec![line], ..qymcad_ops::SketchItems::default() };
            let _deleted =
                bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(qymcad_ops::DeleteItems { sketch, items: gone })));
            bench.settle();
            let after = centres(&bench, sketch);
            let on_axes = rows_from(&bench, sketch).iter().all(|f| !matches!(f, qymcad_doc::RowFrom::Line(_)));
            if laid.len() != 4 || !stand_at(&bench, sketch, &laid) || !on_axes {
                faults.push(format!(
                    "{on:?} {written:?} deleted: {laid:?} -> {after:?}, rows {:?}",
                    rows_from(&bench, sketch)
                ));
            }
            bench.undo_steps(1);
            bench.settle();
            let back = rows_from(&bench, sketch).iter().any(|f| matches!(f, qymcad_doc::RowFrom::Line(_)));
            if !back || !stand_at(&bench, sketch, &laid) {
                faults.push(format!("{on:?} {written:?} undone: rows {:?}", rows_from(&bench, sketch)));
            }
            bench.redo_steps(1);
            bench.settle();
            let again = rows_from(&bench, sketch).iter().all(|f| !matches!(f, qymcad_doc::RowFrom::Line(_)));
            if !again || !stand_at(&bench, sketch, &laid) {
                faults.push(format!(
                    "{on:?} {written:?} redone: rows {:?}, {:?}",
                    rows_from(&bench, sketch),
                    centres(&bench, sketch)
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
