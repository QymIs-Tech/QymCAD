//! Plane geometry of sketches and profiles: one exact curve type and one function per job on it.
//!
//! - [`Curve`] is THE 2D curve of the program. Sketch entities, profile edges handed to the kernel, offsets, trimmed
//!   pieces and imported drawings are all `Curve`s; there is no second representation to convert to and from.
//! - [`Curve::meet`] is the one intersection engine: regions and offsets ask it by the touch distance, trim, break,
//!   extend, the corners of a sketch and its snaps by the sketch's stitch ([`MeetReach`]), so they agree on where two
//!   curves cross.
//! - [`Curve::offset`] is the one offset; an inward offset past the radius is a refusal, never a flip to the outside.
//! - [`Contour`] is a chain of exact curves with a tag per edge; points are derived from the curves, never stored.
//! - [`arrange::regions`] finds the regions a set of curves encloses; [`boolean2`] combines regions; [`weld`] joins
//!   ends; [`wire`] encodes a profile for the kernel.
//! - [`thread`] and [`text`] give the plane profiles of thread standards and of text outlines.

mod bezier;
mod bspline;
mod bulge;
mod circle;
mod contour;
mod corner;
mod map;
mod meet;
mod nearby;
mod nearest;
mod offset;
mod shapes;
mod stretch;

pub mod arrange;
pub mod boolean2;
pub mod polygon;
pub mod text;
pub mod thread;
pub mod weld;
pub mod wire;

pub use bezier::{CubicBezier, QuadraticBezier};
pub use bspline::{
    Approximation, BSpline, CubicSpan, Derivatives, FitSample, NodeTangents, SplineRefusal, SplineThrough,
};
pub use bulge::Bulge;
pub use circle::{Circle2, ThreePoints, circle_round, circle_through};
pub use contour::{Closure, Contour, ContourRefusal, Station, TaggedEdge, Winding};
pub use corner::{
    ArmPair, ChamferCut, ChamferLegs, Half, Rounding, RoundingMeasure, chamfer, radius_measuring, rounding,
    rounding_within,
};
pub use map::{Frames, Map2};
pub use meet::{ListedMeeting, MeetReach, Meeting, Nearby, crossings_near};
pub use nearest::At;
pub use offset::{LineJoints, LoopsRefusal, Offset, OffsetRefusal, OffsetSide, regions_by_depth};
pub use shapes::{Arc2, ArcRun, Conjugate, Curve, EllipseArc2, Ends2, PointAlong, Segment2, Span, Sweep};
pub use stretch::End;
