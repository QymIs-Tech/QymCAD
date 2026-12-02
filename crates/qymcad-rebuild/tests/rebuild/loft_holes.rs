//! A LOFT OF RINGS IS A TUBE: two sketches of a ring - a circle of 10 about a circle of 5 - one on XY, one on a plane
//! 30 above, lofted by the region between the circles; the body is the tube, pi (10^2 - 5^2) 30 mm^3, as an extrusion
//! of the ring is: the hole of each section runs through to the hole of the next.
//!
//! Reported behaviour: two rings lofted built a full cylinder, not a tube.

use std::f64::consts::PI;

use qymcad_doc::{
    BasePlane, Combine, ContourRec, FeatureKind, Id, LoftFeature, LoftResult, LoftSection, LoftWalls, OffsetBase,
    SketchRec,
};
use qymcad_math::Point2;
use qymcad_ops::SketchSeat;
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, Circle, datum, plane_from, plane_made};

/// How far the tube's volume may stand off, in parts of it: the volume is the body's exact one.
const WITHIN: f64 = 1e-4;

/// The ring drawn into `sketch`: the outer circle first, so its contour is the region between the circles.
fn ring(bench: &mut Bench, sketch: Id<SketchRec>) -> Id<ContourRec> {
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 10.0 });
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 5.0 });
    // the contours are held in the order their circles were drawn
    bench.sketch_held(sketch).contours.ids().next().expect("the contour of the outer circle")
}

#[test]
fn a_loft_of_rings_is_a_tube() {
    let mut bench = Bench::new("rebuild-loft-of-rings");
    let low = bench.sketch();
    let foot = ring(&mut bench, low);
    let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 30.0)));
    let high = bench.sketch_on(SketchSeat::Datum(plane_made(&made).expect("a plane")));
    let top = ring(&mut bench, high);
    let sections = vec![LoftSection::Contour(foot), LoftSection::Contour(top)];
    let spec = LoftFeature::of_sections(sections, LoftWalls::Ruled, LoftResult::Solid(Combine::NewBody), None);
    let loft = bench.feature(FeatureKind::Loft(spec));
    bench.settle();
    assert_eq!(bench.state(loft), Some(NodeOutcome::Built), "GUARD: the loft of the rings builds");
    let tube = PI * (100.0 - 25.0) * 30.0;
    let volume = bench.exact_volume(qymcad_rebuild::BodyKey::own(loft));
    assert!(((volume - tube) / tube).abs() < WITHIN, "the loft of two rings holds {volume} mm^3, the tube {tube}");
}
