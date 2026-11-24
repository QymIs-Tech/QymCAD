//! The cylinder of the fixture `cylinder-body`: 20 across and 10 tall, standing on XY about (20, 15). What the other
//! fixture of the dressings is, a body whose edges are round and whose side is no plane.

use std::f64::consts::PI;

use qymcad_math::{Box3, Point3};
use qymcad_tool::{BodyOutcome, Outcome};

/// Its radius.
pub(in crate::dress) const RADIUS: f64 = 10.0;
/// Its height.
pub(in crate::dress) const HEIGHT: f64 = 10.0;
/// The centre of its top face.
pub(in crate::dress) const TOP: Point3 = Point3 { x: 20.0, y: 15.0, z: HEIGHT };
/// A point of the rim of its top, where an edge of it is clicked.
pub(in crate::dress) const TOP_RIM: Point3 = Point3 { x: 30.0, y: 15.0, z: HEIGHT };

/// Its volume, mm^3.
pub(in crate::dress) fn volume() -> f64 {
    PI * RADIUS * RADIUS * HEIGHT
}

/// The cylinder's box raised to `height`.
pub(in crate::dress) fn bounds(height: f64) -> Box3 {
    Box3::of_points([
        Point3 { x: TOP.x - RADIUS, y: TOP.y - RADIUS, z: 0.0 },
        Point3 { x: TOP.x + RADIUS, y: TOP.y + RADIUS, z: height },
    ])
}

/// A round body as a contract states it: its volume, mm^3, and the height its top stands at.
#[derive(Clone, Copy, Debug)]
pub(in crate::dress) struct RoundBody {
    /// Its volume, mm^3.
    pub(in crate::dress) volume: f64,
    /// The height of its top.
    pub(in crate::dress) height: f64,
}

/// One body of the volume within the cylinder's box raised to the height. The faces and edges of a round body are
/// not counted: the kernel lays seams on a cylinder, a torus of a rounding and a cone of a chamfer as it chooses.
pub(in crate::dress) fn within(body: RoundBody) -> Outcome {
    let RoundBody { volume, height } = body;
    Outcome::Body(BodyOutcome { volume, faces: None, edges: None, bounds: bounds(height) })
}

/// One body of `volume` within the cylinder's box at the fixture's own height ([`within`]).
pub(in crate::dress) fn at_height(volume: f64) -> Outcome {
    within(RoundBody { volume, height: HEIGHT })
}

/// The fixture of the cylinder.
///
/// # Errors
///
/// A fixture code that is no code.
pub(in crate::dress) fn cylinder_fixture() -> Result<qymcad_tool::FixtureRef, crate::PartFault> {
    Ok(super::fixture("cylinder-body")?)
}
