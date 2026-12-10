//! A PROJECTION FOLLOWS ITS REBUILT BODY: a block 10 x 10 x 5 about the origin, a sketch on the XZ plane projecting the
//! outline of the block's side facing -Y, following it - as construction or as geometry; the block made 8 high, the
//! curves of the projection stored in the sketch stand where the side stands now, 8 high, with no edit of the sketch.
//! Reported behaviour: a face projected as construction stayed where it was after the
//! part was rebuilt, and every curve dimensioned to it with it.

use qymcad_doc::{BasePlane, EntityUse, ProjectionFollow, SketchRec};
use qymcad_math::Vec3;
use qymcad_ops::{OpRequest, ProjSource, ProjectInto, SketchOp, SketchSeat};

use crate::bench::Bench;

/// The highest point of the curves the projections of `sketch` hold, along the sketch's Y: the height of the side.
fn top_of_projection(bench: &Bench, sketch: qymcad_doc::Id<SketchRec>) -> Option<f64> {
    let held = bench.sketch_held(sketch);
    held.projections
        .iter()
        .flat_map(|projection| projection.points.iter())
        .filter_map(|point| held.point_at(*point))
        .map(|at| at.y.abs())
        .reduce(f64::max)
}

#[test]
fn a_projection_follows_its_rebuilt_body_as_construction_or_as_geometry() {
    let mut faults = Vec::new();
    for usage in [EntityUse::Construction, EntityUse::Geometry] {
        let mut bench = Bench::new(&format!("projection-follows-{usage:?}"));
        let block = bench.block(Vec3 { x: 10.0, y: 10.0, z: 5.0 });
        let side = bench.face_towards(block, Vec3 { x: 0.0, y: -1.0, z: 0.0 });
        let face = bench.face_ref(block, side);
        let sketch = bench.sketch_on(SketchSeat::World(BasePlane::Xz));
        let _projected = bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
            sketch,
            source: ProjSource::FaceOutline(face),
            follow: ProjectionFollow::Associative,
            usage,
        })));
        bench.settle();
        let before = top_of_projection(&bench, sketch);
        if before.is_none_or(|top| (top - 5.0).abs() > 1e-6) {
            faults.push(format!("{usage:?}: GUARD the projection stands 5 high: {before:?}"));
            continue;
        }
        bench.height(block, 8.0);
        bench.settle();
        let after = top_of_projection(&bench, sketch);
        if after.is_none_or(|top| (top - 8.0).abs() > 1e-6) {
            faults.push(format!("{usage:?}: the block made 8 high, the projection stands {after:?} high"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
