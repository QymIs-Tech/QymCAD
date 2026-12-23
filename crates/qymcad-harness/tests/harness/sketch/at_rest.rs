//! A window at rest over an open sketch: what its frames work out again.

use qymcad_harness::Fixture;
use qymcad_math::Point2;
use qymcad_math::work::{WorkKind, counted};

/// A FRAME AT REST OVER AN OPEN SKETCH WORKS NOTHING OUT AGAIN: no curve is laid as a line of the view, none is boxed and
/// none is built. Reported behaviour: over an imported drawing of 3236 curves the window lagged with nothing done.
#[test]
fn a_frame_at_rest_over_an_open_sketch_works_nothing_out_again() {
    let mut driver = crate::start("sketch-at-rest");
    Fixture::RectangleInSketch.build(&mut driver).expect("the sketch is built");
    let drawn = counted(|| {
        crate::circle_drawn(&mut driver, Point2 { x: 60.0, y: 0.0 }, 10.0);
        driver.settle().expect("the program comes to rest");
    });
    driver.frames_seen(1, |_| {});
    let rest = counted(|| driver.frames_seen(3, |_| {})).work;
    driver.quit();
    for kind in [WorkKind::CurveDrawn, WorkKind::CurveBounded, WorkKind::CurveRead] {
        assert!(drawn.work.of(kind) > 0, "GUARD: {kind:?} is counted as the circle is drawn");
        assert_eq!(rest.of(kind), 0, "{kind:?} at rest");
    }
}
