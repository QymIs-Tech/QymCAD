//! A projection into a sketch of an edge of a body built later from that very sketch reads the edge where it was made:
//! the block, a sketch on its top whose rectangle is extruded into the same body, a fillet on that extrusion - an
//! upright edge of the block clicked on the rounded body projects into the sketch, read on the block's body. The
//! sketch is out of the history: nothing built on it later stands in its way. Of the curves of a sketch only those of a
//! projection that follows its body are the body's.

use std::collections::BTreeSet;

use qymcad_doc::{Combine, EntityUse, Extent, ProjectionFollow, ProjectionSource, Target, TopoRef, Value};
use qymcad_math::{Point2, Vec2, Vec3};
use qymcad_ops::{EdgeRef, OpRequest, ProjSource, ProjectInto, SketchOp, SketchSeat, curves_following};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Rect, UP, rounding_of};
use crate::kit::{Leg, lines};

/// AN EDGE OF A BODY BUILT FROM THE SKETCH LATER IS PROJECTED INTO IT, READ WHERE IT WAS MADE: the block 40 x 30 x 10,
/// a sketch on its top with a rectangle 10 x 30 extruded 5 into the same body, a fillet R0.5 on a top edge of that
/// extrusion; an upright edge of the block clicked on the rounded body - the projection is made, reading the edge on
/// the block's body. Reported behaviour: the projection was refused as "the sketch cannot read what is built from
/// itself", and taken once the bar was rolled back above the fillet.
#[test]
fn an_edge_of_a_body_built_from_the_sketch_later_is_projected_into_it_read_where_it_was_made() {
    let mut bench = Bench::new("projection-of-a-body-built-from-the-sketch");
    let block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let top = bench.face_towards(block, UP);
    let face = bench.face_ref(block, top);
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 5.0, y: 15.0 } });
    let strip = bench.prism(sketch, Extent::Length { value: Value::literal(5.0) }, Combine::Add(Target::PartBody));
    bench.settle();
    let ridge = bench.edges_at(strip, 15.0).first().copied().expect("GUARD: a top edge of the strip");
    let rounding = bench.feature(rounding_of(strip, vec![bench.pick(strip, ridge)]));
    bench.settle();
    let upright = bench
        .body(rounding)
        .built
        .edges()
        .iter()
        .find(|e| (e.start.z - e.end.z).abs() > 5.0 && e.start.z.max(e.end.z) <= 10.0 + 1e-6)
        .map(|e| e.name)
        .expect("GUARD: an upright edge of the block on the rounded body");
    let edge = EdgeRef { body: Bench::body_ref(rounding), edges: TopoRef::picks(vec![bench.pick(rounding, upright)]) };
    let outcome = bench.session.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::Edges(vec![edge]),
        follow: ProjectionFollow::Associative,
        usage: EntityUse::Construction,
    })));
    bench.settle();
    let read: Vec<_> = bench
        .sketch_held(sketch)
        .projections
        .iter()
        .map(|p| match &p.source {
            ProjectionSource::Edge { body, .. } | ProjectionSource::Face { body, .. } => body.node,
        })
        .collect();
    assert!(matches!(outcome, OpOutcome::Done { .. }), "the projection: {outcome:?}");
    assert_eq!(read, vec![block], "the projection reads the edge on the block's body");
}

/// THE CURVES THE BODY SETS ARE THOSE OF EVERY PROJECTION THAT FOLLOWS IT, AND NO OTHER: of two top edges of a block
/// projected to follow it, one projected once and a line drawn beside them, the two.
#[test]
fn the_curves_following_a_body_are_those_of_every_projection_that_follows_it() {
    let mut bench = Bench::new("projection-curves-following");
    let block = bench.block(Vec3 { x: 40.0, y: 30.0, z: 10.0 });
    let edges = bench.edges_at(block, 10.0);
    let sketch = bench.sketch();
    let follows = [ProjectionFollow::Associative, ProjectionFollow::Fixed, ProjectionFollow::Associative];
    assert!(edges.len() >= follows.len(), "GUARD: the top edges of the block: {}", edges.len());
    for (edge, follow) in edges.into_iter().zip(follows) {
        let edges = TopoRef::picks(vec![bench.pick(block, edge)]);
        let source = ProjSource::Edges(vec![EdgeRef { body: Bench::body_ref(block), edges }]);
        let usage = EntityUse::Geometry;
        bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto { sketch, source, follow, usage })));
    }
    let beside = Leg { from: Point2 { x: 90.0, y: 0.0 }, to: Point2 { x: 95.0, y: 5.0 } };
    let _drawn = lines(&mut bench, sketch, &[beside]);
    let held = bench.sketch_held(sketch);
    let laid = |follow| -> BTreeSet<_> {
        let projections = held.projections.iter().filter(|projection| projection.follow == follow);
        projections.flat_map(|projection| projection.curves.iter().map(|curve| curve.entity)).collect()
    };
    let (following, once) = (laid(ProjectionFollow::Associative), laid(ProjectionFollow::Fixed));
    assert_eq!((following.len(), once.len(), held.entities.len()), (2, 1, 4), "GUARD: two that follow, one laid once");
    assert_eq!(curves_following(&held), following, "the curves the body sets");
}
