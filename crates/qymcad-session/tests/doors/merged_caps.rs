//! THE CAPS OF REGIONS MERGED IN ONE EXTRUSION ARE NAMED BY THE PROFILES THEY ARE DRAWN FROM: four circles of 5 at the
//! corners of a rectangle, each cut by it in two pieces round a circle of 1.5 at its centre, both pieces of each
//! picked and pushed up 6, make four pads whose caps - eight - are named caps; the corner of the rectangle moved under
//! a pad keeps the eight caps and renames none of those standing where they stood.
//! On the private sample `vacuumCleaner` a parameter and a dimension that move no cap rename none.
//! Reported behaviour: three of the four corner pads of a
//! sample took their caps as seams of a neighbour, and a parameter that moved none of them renamed the caps of the
//! fourth.

use std::collections::BTreeMap;

use qymcad_doc::{
    Combine, ConstraintKind, ContourClosure, DimensionValue, EntityRec, Extent, FeatureKind, Id, LaidCurves,
    PrismFeature, SketchRec, Target, Value, ValueInput, ValueKey,
};
use qymcad_kernel_port::FaceRole;
use qymcad_math::Point2;
use qymcad_ops::{CircleBy, DragPoints, OpRequest, RectBy, Shape, SketchOp, Spot};
use qymcad_rebuild::BodyKey;

use crate::bench::{Bench, curves, samples_folder};

/// The corners the pads stand at.
const CORNERS: [Point2; 4] =
    [Point2 { x: 5.0, y: 5.0 }, Point2 { x: 44.0, y: 5.0 }, Point2 { x: 44.0, y: 62.0 }, Point2 { x: 5.0, y: 62.0 }];

fn circle(bench: &mut Bench, sketch: Id<SketchRec>, round: crate::bench::Circle) -> Vec<Id<EntityRec>> {
    let rim = Point2 { x: round.centre.x + round.radius, y: round.centre.y };
    curves(&bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(round.centre), rim })))
}

/// The caps of every body derived now, by the place each was seen at: what a cap is named.
fn caps(bench: &Bench) -> BTreeMap<String, String> {
    let read = bench.session.read();
    let derived = read.derived();
    let mut out = BTreeMap::new();
    for (key, body) in derived.bodies() {
        for face in body.built.faces() {
            let Some(seen) = derived.seen_place(*key, face.name) else { continue };
            if !seen.way.is_some_and(|w| w.get().z.abs() > 0.99) {
                continue;
            }
            let name = derived.names().face_name(face.name).map(|n| format!("{n:?}")).unwrap_or_default();
            out.insert(format!("{key:?} at {:.6} {:.6} {:.6}", seen.at.x, seen.at.y, seen.at.z), name);
        }
    }
    out
}

/// The caps of a document before an edit and after it, by the place each stands at.
struct Edited<'a> {
    before: &'a BTreeMap<String, String>,
    after: &'a BTreeMap<String, String>,
}

/// The caps that stand where they stood and were named otherwise.
fn renamed(edited: &Edited<'_>) -> Vec<String> {
    let Edited { before, after } = *edited;
    before
        .iter()
        .filter_map(|(at, was)| after.get(at).filter(|now| *now != was).map(|now| format!("{at}: {was} -> {now}")))
        .collect()
}

#[test]
fn the_caps_of_pads_of_two_pieces_are_caps_and_keep_their_names_when_the_corner_moves() {
    let mut bench = Bench::new("merged-caps-pads");
    let sketch = bench.sketch();
    let mut big = Vec::new();
    for centre in CORNERS {
        big.extend(circle(&mut bench, sketch, crate::bench::Circle { centre, radius: 5.0 }));
    }
    let rect = RectBy::Corners { first: Spot::At(Point2 { x: 6.0, y: 6.0 }), opposite: Point2 { x: 43.0, y: 61.0 } };
    let _rect = bench.draw(sketch, Shape::Rect(rect));
    for centre in CORNERS {
        let _small = circle(&mut bench, sketch, crate::bench::Circle { centre, radius: 1.5 });
    }
    let held = bench.sketch_held(sketch);
    let piece = |c: &qymcad_doc::ContourRec| {
        let area = held.contour_outline(c, LaidCurves::Nothing).map_or(f64::MAX, |o| o.signed_area().abs());
        c.closure == ContourClosure::Closed
            && c.boundary.iter().any(|e| big.contains(e))
            && area < 25.0 * core::f64::consts::PI
    };
    let picked: Vec<_> = held.contours.iter().filter(|c| piece(c)).map(|c| c.id).collect();
    assert_eq!(picked.len(), 8, "GUARD: the circles are not cut in two pieces each by the rectangle");
    let pads = bench.feature(FeatureKind::Prism(PrismFeature {
        faces: Vec::new(),
        profiles: picked,
        extent: Extent::Length { value: Value::literal(6.0) },
        combine: Combine::Add(Target::PartBody),
    }));
    bench.settle();
    let before = caps(&bench);
    // a scene built here builds whole: no node of it red, before the drag or after
    let red: Vec<Id<qymcad_doc::Node>> = Vec::new();
    let roles: Vec<Option<FaceRole>> = {
        let derived = bench.derived();
        let key = BodyKey::own(pads);
        let square_to_z = |f: &&qymcad_mesh::NamedFace<qymcad_doc::NameId>| {
            derived.seen_place(key, f.name).is_some_and(|s| s.way.is_some_and(|w| w.get().z.abs() > 0.99))
        };
        let faces = bench.body(pads).built.faces();
        faces.iter().filter(square_to_z).map(|f| derived.names().face_name(f.name).map(|n| n.role)).collect()
    };
    assert_eq!(roles.len(), 8, "the pads have {} caps, not 8", roles.len());
    let not_caps: Vec<_> = roles.iter().filter(|r| !matches!(r, Some(FaceRole::CapStart | FaceRole::CapEnd))).collect();
    assert!(not_caps.is_empty(), "caps of the pads named otherwise: {not_caps:?}");
    let corner = bench
        .sketch_held(sketch)
        .points
        .iter()
        .find(|p| p.at.distance(Point2 { x: 6.0, y: 6.0 }) < 1e-9)
        .map(|p| p.id)
        .expect("the corner of the rectangle");
    let drag = DragPoints { sketch, grip: vec![corner], to: Point2 { x: 6.6, y: 6.6 } };
    let _moved = bench.run(&OpRequest::Sketch(SketchOp::DragPoints(drag)));
    bench.settle();
    let after = caps(&bench);
    let edited = Edited { before: &before, after: &after };
    let newly = bench.newly_failed(&red);
    assert!(newly.is_empty(), "the pads did not build again after the corner moved: {newly:#?}");
    // the pieces at the corner moved change shape and their caps stand elsewhere; the eight caps are all still there
    assert_eq!(
        after.len(),
        before.len(),
        "the pads have {} caps after the corner moved, not {}",
        after.len(),
        before.len()
    );
    let changed = renamed(&edited);
    assert!(
        changed.is_empty(),
        "the corner moved under a pad, which moved no cap, and caps were renamed: {changed:#?}"
    );
}

#[test]
fn the_caps_of_the_vacuum_cleaner_keep_their_names_through_a_parameter_that_moves_none() {
    let mut bench = Bench::new("merged-caps-vacuum-param");
    if !bench.sample_opened("vacuumCleaner.qcad") {
        println!("PASSED OVER: the private sample vacuumCleaner.qcad is not in {}", samples_folder().display());
        return;
    }
    let before = caps(&bench);
    let red = bench.failed_nodes();
    assert!(!before.is_empty(), "GUARD: the sample has caps");
    bench.set_param("ram_w", 6.6);
    let after = caps(&bench);
    let kept = before.keys().filter(|at| after.contains_key(*at)).count();
    assert!(kept > 0, "GUARD: ram_w moved every cap of the sample");
    let newly = bench.newly_failed(&red);
    assert!(newly.is_empty(), "the sample did not build again after ram_w moved: {newly:#?}");
    let changed = renamed(&Edited { before: &before, after: &after });
    assert!(changed.is_empty(), "ram_w 6 -> 6.6 renamed caps that did not move: {changed:#?}");
}

#[test]
fn a_cap_of_the_vacuum_cleaner_keeps_its_name_when_the_side_it_is_named_after_is_cut_in_more_pieces() {
    let mut bench = Bench::new("merged-caps-vacuum-side");
    if !bench.sample_opened("vacuumCleaner.qcad") {
        println!("PASSED OVER: the private sample vacuumCleaner.qcad is not in {}", samples_folder().display());
        return;
    }
    let before = caps(&bench);
    let red = bench.failed_nodes();
    // the dimension of 49 that brings the corner pads across a side of the rectangle once set to 53.9
    let width = bench.doc(|doc| {
        doc.sketches().iter().find_map(|s| {
            s.constraints.iter().find_map(|c| {
                let distance = matches!(c.kind, ConstraintKind::Distance { .. });
                let value = c.dimension.as_ref().map(|d| d.value.input().clone());
                (distance && value == Some(ValueInput::Literal(49.0)))
                    .then_some(ValueKey::Dimension(DimensionValue { sketch: s.id, constraint: c.id }))
            })
        })
    });
    let Some(width) = width else { panic!("GUARD: no dimension of 49 in the sample") };
    let _set = bench.set(width, ValueInput::Literal(53.9));
    bench.settle();
    let after = caps(&bench);
    assert!(!before.is_empty(), "GUARD: the sample has caps");
    let newly = bench.newly_failed(&red);
    assert!(newly.is_empty(), "the sample did not build again after the dimension moved: {newly:#?}");
    let kept = before.keys().filter(|at| after.contains_key(*at)).count();
    assert!(kept > 0, "GUARD: the dimension moved every cap of the sample");
    let changed = renamed(&Edited { before: &before, after: &after });
    assert!(changed.is_empty(), "the dimension 49 -> 53.9 renamed caps that did not move: {changed:#?}");
}
