//! The geometry algebra of the program: one type per geometric meaning and one function per job.
//!
//! - [`Vec2`], [`Point2`], [`Vec3`], [`Point3`]: points and displacements are different types, so a point cannot be
//!   added to a point and a direction cannot be mistaken for a position.
//! - [`Unit2`], [`Unit3`]: a direction of length one, made only by [`Vec3::unit`], so a degenerate axis cannot reach
//!   a rotation or a frame.
//! - [`Length`], [`Angle`], [`Relative`]: numbers that carry their meaning; an angle is never a bare `f64` in degrees
//!   in one place and radians in another.
//! - [`Rotation3`], [`Placement`], [`Affine3`]: a rigid placement (what the document stores for a component) and a
//!   general affine map (scale, mirror) are different types; the stored twelve numbers are only [`PlacementRows`].
//! - [`Plane`], [`AxisLine`], [`Frame3`]: one rule for the in-plane basis of a normal ([`Frame3::from_normal`]).
//! - [`tol`]: every tolerance of the program, each with the reason for its value.
//! - [`Best`]: of values offered one by one with their measures, the one measured least (or most) so far.
//! - [`basis`]: the basis functions of a B-spline at a parameter, for the splines of the plane and the fitted surfaces.
//! - [`linalg`], [`lm`], [`fit`], [`measure`]: least squares, the rank and the Levenberg-Marquardt engine shared by the
//!   two solvers and the mesh fitting, the fits of planes, circles and spheres, and the measurement case table.

mod best;
mod bounds;
mod colour;
mod digest;
mod frame;
mod golden;
mod groups;
mod latest;
mod once;
mod pack;
mod placement;
mod quantity;
mod ring;
mod single;
mod vector;

pub mod basis;
pub mod fit;
pub mod linalg;
pub mod lm;
pub mod measure;
pub mod tol;
pub mod work;

pub use best::{Best, Wanted};
pub use bounds::{Box2, Box3, Span2, Span3};
pub use colour::Rgb;
pub use digest::{Bits128, Fnv64, Fnv128, digest_of_file, spread};
pub use frame::{AxisLine, AxisSpan, Frame3, FrameAxes, Plane, SeatRule};
pub use golden::{Bracket, Tried, golden_least};
pub use groups::{Groups, Joined};
pub use latest::Latest;
pub use once::each_once;
pub use pack::{PackedDirection, pack_direction, unpack_direction};
pub use placement::{
    Affine3, AffineParts, AffineRows, ArcSteps, Handedness, Matrix3, Placement, PlacementRows, Rotation3, XyzTurns,
};
pub use quantity::{Angle, Length, Relative, Volume, bare};
pub use ring::{hull, odd_crossings, ring_area, ring_holds};
pub use single::single;
pub use vector::{PlaneAxis, Point2, Point3, Unit2, Unit3, Vec2, Vec3};
