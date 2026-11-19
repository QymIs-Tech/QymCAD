//! A PROFILE DRAWN AGAIN IN ITS PLACE KEEPS THE NAMES OF ITS CAPS: a plate 30 x 20 pushed 10 up, its rectangle deleted
//! and an L of six new lines drawn in the same sketch, as a person redraws a profile. Between the two steps the
//! extrusion waits, red; once the L is closed it builds again from the L - 30 x 20 less the notch 18 x 10, 4200 mm^3 -
//! and its top and bottom keep the names they had, so what stands on them is still there.
//! A side of the profile redrawn as a step leaves the walls of the other sides their names.
//! A circle drawn far from where the deleted rectangle stood is another profile: the plate stays red, its profile
//! lost, rather than building quietly from the circle.

use qymcad_doc::{AnyId, Combine, Extent, Target, Value};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{LineBy, Shape, SketchItems, Spot};
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Circle, Rect, delete_items};

/// Straight up and straight down.
const UP: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const DOWN: Vec3 = Vec3 { x: 0.0, y: 0.0, z: -1.0 };

#[test]
fn a_profile_drawn_again_in_its_place_builds_again_and_keeps_the_names_of_its_caps() {
    let mut bench = Bench::new("redrawn-profile");
    let part = bench.part();
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 15.0, y: 10.0 }, half: Vec2 { x: 15.0, y: 10.0 } });
    let plate = bench.prism(sketch, Extent::Length { value: Value::literal(10.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    let top = bench.face_towards(plate, UP);
    let bottom = bench.face_towards(plate, DOWN);
    // the curves deleted in their sketch, as the delete of a sketch takes them
    let entities = bench.sketch_held(sketch).entities.ids().collect();
    let request = delete_items(sketch, SketchItems { entities, ..SketchItems::default() });
    let _deleted = bench.run(&request);
    bench.settle();
    let between = bench.state(plate);
    let corners = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 30.0, y: 0.0 },
        Point2 { x: 30.0, y: 10.0 },
        Point2 { x: 12.0, y: 10.0 },
        Point2 { x: 12.0, y: 20.0 },
        Point2 { x: 0.0, y: 20.0 },
    ];
    for (k, from) in corners.iter().enumerate() {
        let to = corners[(k + 1) % corners.len()];
        let _line = bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(*from), to: Spot::At(to) }));
    }
    bench.settle();
    let after = bench.state(plate);
    let volume = bench.part_volume(part);
    let top_after = bench.face_towards(plate, UP);
    let bottom_after = bench.face_towards(plate, DOWN);
    assert!(
        matches!(between, Some(NodeOutcome::Failed { .. })),
        "GUARD: with its profile deleted the plate waits, red: {between:?}"
    );
    assert_eq!(after, Some(NodeOutcome::Built), "the plate did not build again from the L drawn in its place");
    assert!((volume - 4200.0).abs() < 1e-3, "the plate holds {volume} mm^3, not the L's 4200");
    assert_eq!(top_after, top, "the top of the plate took another name when its profile was drawn again");
    assert_eq!(bottom_after, bottom, "the bottom of the plate took another name when its profile was drawn again");
}

/// THE WALLS OF A PLATE FOLLOW THE CURVES OF THEIR SIDES WHEN ANOTHER SIDE IS REDRAWN: a plate 30 x 20 pushed 10 up,
/// a sketch standing on its right wall; the bottom side deleted and four lines drawn in its place, a step down from
/// x = 12 to x = 30 at y = -4. The plate builds again; its left wall keeps its name, and the sketch on the right wall
/// still stands on a wall looking along +X - the right wall carried, or the one it merged into.
#[test]
fn the_walls_of_a_plate_follow_the_curves_of_their_sides_when_another_side_is_redrawn() {
    let mut bench = Bench::new("redrawn-side-walls");
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 15.0, y: 10.0 }, half: Vec2 { x: 15.0, y: 10.0 } });
    let plate = bench.prism(sketch, Extent::Length { value: Value::literal(10.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    let left = bench.face_towards(plate, Vec3 { x: -1.0, y: 0.0, z: 0.0 });
    let right = bench.face_towards(plate, Vec3 { x: 1.0, y: 0.0, z: 0.0 });
    let face = bench.face_ref(plate, right);
    let on_right = bench.sketch_on(qymcad_ops::SketchSeat::Face(face));
    let held = bench.sketch_held(sketch);
    let at = |p: Point2| crate::bench::point_at(&held, p).expect("a corner");
    let [low_left, low_right] = [at(Point2 { x: 0.0, y: 0.0 }), at(Point2 { x: 30.0, y: 0.0 })];
    let lower = |p: &qymcad_doc::Id<qymcad_doc::SketchPointRec>| *p == low_left || *p == low_right;
    let bottom = held
        .entities
        .iter()
        .find(|e| matches!(e.kind, qymcad_doc::EntityKind::Line(l) if lower(&l.start) && lower(&l.end)))
        .map(|e| e.id)
        .expect("the bottom side");
    let request = delete_items(sketch, SketchItems { entities: vec![bottom], ..SketchItems::default() });
    let _deleted = bench.run(&request);
    let step = qymcad_ops::PolylineBy {
        points: vec![
            Spot::On(low_left),
            Spot::At(Point2 { x: 12.0, y: 0.0 }),
            Spot::At(Point2 { x: 12.0, y: -4.0 }),
            Spot::At(Point2 { x: 30.0, y: -4.0 }),
            Spot::On(low_right),
        ],
        ends: qymcad_doc::SplineEnds::Open,
    };
    let _drawn = bench.draw(sketch, Shape::Polyline(step));
    bench.settle();
    let mut faults = Vec::new();
    if bench.state(plate) != Some(NodeOutcome::Built) {
        faults.push(format!("the plate with its bottom redrawn stands {:?}", bench.state(plate)));
    }
    if bench.face_towards(plate, Vec3 { x: -1.0, y: 0.0, z: 0.0 }) != left {
        faults.push("the left wall took another name when the bottom was redrawn".to_owned());
    }
    let seat = bench.doc(|doc| qymcad_doc::node_holding(doc, AnyId::Sketch(on_right)).map(|n| n.id));
    if seat.and_then(|n| bench.state(n)).is_some_and(|s| s != NodeOutcome::Built) {
        faults.push(format!("the sketch on the right wall stands {:?}", seat.and_then(|n| bench.state(n))));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_circle_drawn_far_from_the_profile_deleted_is_no_redraw_of_it() {
    let mut bench = Bench::new("redrawn-profile-elsewhere");
    let sketch = bench.sketch();
    bench.rect(sketch, Rect { centre: Point2 { x: 15.0, y: 10.0 }, half: Vec2 { x: 15.0, y: 10.0 } });
    let plate = bench.prism(sketch, Extent::Length { value: Value::literal(10.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    // the curves deleted in their sketch, as the delete of a sketch takes them
    let entities = bench.sketch_held(sketch).entities.ids().collect();
    let request = delete_items(sketch, SketchItems { entities, ..SketchItems::default() });
    let _deleted = bench.run(&request);
    bench.settle();
    bench.circle(sketch, Circle { centre: Point2 { x: 120.0, y: 90.0 }, radius: 5.0 });
    bench.settle();
    let after = bench.state(plate);
    assert!(
        matches!(after, Some(NodeOutcome::Failed { .. })),
        "the plate built again from a circle drawn 100 mm from where its rectangle stood: {after:?}"
    );
}
