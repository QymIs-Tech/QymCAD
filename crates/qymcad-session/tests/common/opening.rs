//! The view a document opens with in a probe: the model seen from the corner, 30 deg from above, at 4 px/mm over a
//! window of 800 x 600. The probes of the session, the compatibility and the sketch of the operations start their
//! sessions on it.

use qymcad_math::{Angle, Placement, Point3};
use qymcad_view::{Camera, Orbit, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, ScreenVec, View};

/// The view a document opens with.
pub(crate) fn opening_view() -> View {
    let deg = Angle::degrees;
    View::Space(Camera {
        frame: Placement::IDENTITY,
        orbit: Orbit { yaw: deg(-45.0), pitch: deg(30.0), roll: deg(0.0) },
        target: Point3::ORIGIN,
        scale: Scale::px_per_mm(4.0),
        framed_at: Scale::px_per_mm(4.0),
        projection: Projection::Ortho,
        viewport: ScreenRect::at(ScreenPoint { x: 0.0, y: 0.0 }, ScreenVec { x: 800.0, y: 600.0 }),
        scene: SceneExtent::Unmeasured,
    })
}
