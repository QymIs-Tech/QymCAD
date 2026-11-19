//! The faces an extrusion makes from a face of a body taken as its profile are named after that face and its edges,
//! not by their place among the regions: a contour taken or let go beside the face renames none of them.

use qymcad_doc::{Combine, ContourRec, Extent, FaceRef, FeatureKind, Id, Node, PrismFeature, SketchRec, Value};
use qymcad_kernel_port::NameId;
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{ChangeFeature, FeatureOp, OpRequest, SketchSeat};
use qymcad_rebuild::BodyKey;

use crate::bench::{Bench, Rect, UP};

/// The extrusion of `profiles` and the face `top`, 5 up, a body of its own.
fn prism_of(profiles: Vec<Id<ContourRec>>, top: &FaceRef) -> FeatureKind {
    FeatureKind::Prism(PrismFeature {
        profiles,
        faces: vec![top.clone()],
        extent: Extent::Length { value: Value::literal(5.0) },
        combine: Combine::NewBody,
    })
}

/// The names of the faces of the body of `prism` standing over the block's top (x within 20 of the origin): the walls
/// and caps the face made.
fn over_the_top(bench: &Bench, prism: Id<Node>) -> Vec<NameId> {
    let key = BodyKey::own(prism);
    let derived = bench.derived();
    let mut names: Vec<NameId> = bench
        .body(prism)
        .built
        .faces()
        .iter()
        .filter(|face| derived.seen_place(key, face.name).is_some_and(|seen| seen.at.x.abs() <= 20.0 + 1e-6))
        .map(|face| face.name)
        .collect();
    names.sort_unstable_by_key(|name| name.bits());
    names
}

/// The contours of `sketch`, in their order.
fn contours(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Id<ContourRec>> {
    bench.sketch_held(sketch).contours.ids().collect()
}

/// THE WALLS AND CAPS OF A FACE TAKEN AS A PROFILE KEEP THEIR NAMES WHEN A CONTOUR BESIDE IT IS LET GO: the block
/// 40 x 30 x 10 about the origin, two squares 4 x 4 on its top's plane beside it (x 30 and x 40), the squares and the
/// top extruded 5 up as a body of its own; the second square alone and the top extruded instead - the faces over the
/// top (four walls and two caps) carry the same names. Named by their place among the regions, the top's region was
/// the third and then the second, and every one of its names moved.
#[test]
fn the_faces_a_face_makes_keep_their_names_when_a_contour_beside_it_is_let_go() {
    let mut bench = Bench::new("rebuild-face-profile-names");
    let block = bench.block(qymcad_math::Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let top = bench.face_ref(block, bench.face_towards(block, UP));
    let sketch = bench.sketch_on(SketchSeat::Face(top.clone()));
    bench.rect(sketch, Rect { centre: Point2 { x: 30.0, y: 0.0 }, half: Vec2 { x: 2.0, y: 2.0 } });
    let first = contours(&bench, sketch);
    bench.rect(sketch, Rect { centre: Point2 { x: 40.0, y: 0.0 }, half: Vec2 { x: 2.0, y: 2.0 } });
    let both = contours(&bench, sketch);
    let second: Vec<Id<ContourRec>> = both.iter().filter(|c| !first.contains(c)).copied().collect();
    let prism = bench.feature(prism_of(both, &top));
    bench.settle();
    let before = over_the_top(&bench, prism);
    let change = ChangeFeature { node: prism, spec: prism_of(second, &top) };
    let _changed = bench.run(&OpRequest::Feature(FeatureOp::Change(Box::new(change))));
    bench.settle();
    let after = over_the_top(&bench, prism);
    assert_eq!(before.len(), 6, "GUARD: four walls and two caps over the top, {before:?}");
    assert_eq!(after, before, "the names of the faces the top made");
}
