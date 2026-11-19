//! The profile wire: the typed records a plane profile reaches the kernel in. The one job owned here is "encode a
//! profile for the kernel"; the kernel crate mirrors these records with `#[repr(C)]` and reads nothing else.
//!
//! # Record layout (version [`WIRE_VERSION`])
//!
//! A [`ProfileWire`] is one outer loop and any number of hole loops; a loop is a list of edges in running order, the
//! end of each edge the start of the next (the kernel joins ends within `qymcad_math::tol::PROFILE_WELD`). Every edge
//! is one [`WireEdge`]: its shape and its [`EdgeRole`].
//!
//! | Shape | Record | Fields, in order (all `f64` millimetres or radians) |
//! | --- | --- | --- |
//! | segment | [`SegmentRecord`] | `from.x, from.y, to.x, to.y` |
//! | circular arc | [`ArcRecord`] | `from.x, from.y, to.x, to.y, centre.x, centre.y`, then `turn: u32` ([`WireTurn`]) |
//! | whole circle | [`CircleRecord`] | `centre.x, centre.y, radius` |
//! | ellipse or arc of one | [`OvalRecord`] | `centre.x, centre.y, major.x, major.y, minor.x, minor.y, start, sweep` |
//! | cubic B-spline | [`SplineRecord`] | header `poles: u32, knots: u32`, then the poles `x, y`, then the knots |
//!
//! The semi-axes of an ellipse are displacements from its centre; `start` and `sweep` are eccentric angles, the sweep
//! signed (positive counter-clockwise) and a whole turn (`2 pi`) for a whole ellipse. A spline is clamped and cubic:
//! `knots = poles + 4`. The role is `#[repr(C, u32)]`: tag 0 positional, tag 1 named with a `u32` face name after it.
//!
//! A change of any record is a change of [`WIRE_VERSION`]; the kernel refuses a wire of another version.

use qymcad_math::{Angle, Point2, Vec2};

use crate::{
    Arc2, BSpline, Closure, Contour, Curve, EllipseArc2, Ends2, Segment2, SplineRefusal, Sweep, TaggedEdge, Winding,
};

/// The version of the record layout above.
pub const WIRE_VERSION: u32 = 1;

/// A point or a displacement of a record, laid out as two `f64`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WirePoint {
    /// The first coordinate.
    pub x: f64,
    /// The second coordinate.
    pub y: f64,
}

/// A straight edge.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SegmentRecord {
    /// Where it starts.
    pub from: WirePoint,
    /// Where it ends.
    pub to: WirePoint,
}

/// Which way an arc record runs about its centre.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireTurn {
    /// Counter-clockwise from `from` to `to`.
    CounterClockwise = 1,
    /// Clockwise from `from` to `to`.
    Clockwise = 2,
}

/// A circular arc by its ends and centre. The kernel moves the ends when it welds a loop, so the ends, not the start
/// angle, are what the record holds.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcRecord {
    /// Where it starts.
    pub from: WirePoint,
    /// Where it ends.
    pub to: WirePoint,
    /// The centre.
    pub centre: WirePoint,
    /// Which way it runs.
    pub turn: WireTurn,
}

/// A whole circle: a loop of its own.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CircleRecord {
    /// The centre.
    pub centre: WirePoint,
    /// The radius.
    pub radius: f64,
}

/// An ellipse or an arc of one.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OvalRecord {
    /// The centre.
    pub centre: WirePoint,
    /// The semi-major axis as a displacement from the centre.
    pub major: WirePoint,
    /// The semi-minor axis as a displacement from the centre.
    pub minor: WirePoint,
    /// The eccentric angle of the start, in radians.
    pub start: f64,
    /// The signed eccentric sweep, in radians; `2 pi` for a whole ellipse.
    pub sweep: f64,
}

/// A clamped cubic B-spline: `knots.len() == poles.len() + 4`.
#[derive(Clone, Debug, PartialEq)]
pub struct SplineRecord {
    /// The poles.
    pub poles: Vec<WirePoint>,
    /// The knots, non-decreasing.
    pub knots: Vec<f64>,
    /// Whether the spline was made closed; kept so a closed profile edge reads back closed.
    pub closure: Closure,
}

/// The shape of one edge.
#[derive(Clone, Debug, PartialEq)]
pub enum EdgeShape {
    /// A straight edge.
    Segment(SegmentRecord),
    /// A circular arc.
    Arc(ArcRecord),
    /// A whole circle.
    Circle(CircleRecord),
    /// An ellipse or an arc of one.
    Oval(OvalRecord),
    /// A cubic B-spline.
    Spline(SplineRecord),
}

/// What the face an edge sweeps is called. The name is made by the caller from the recipe ("the wall of feature F
/// from sketch entity E"), so inserting an edge in the middle of a contour does not shift the names of its
/// neighbours; the kernel only carries it.
#[repr(C, u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeRole {
    /// The profile does not come from a sketch (a thread, a font, an import): the kernel names the face by its place.
    Positional,
    /// The face is named.
    Named {
        /// The index of the edge's source among the side sources of the profile (`RoleSources::Profile::sides` in the
        /// kernel port): the kernel names the side face made by this edge after that source.
        face: u32,
    },
}

/// One edge of a loop.
#[derive(Clone, Debug, PartialEq)]
pub struct WireEdge {
    /// Its shape.
    pub shape: EdgeShape,
    /// What the face it sweeps is called.
    pub role: EdgeRole,
}

/// One loop of a profile, its edges in running order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct WireLoop {
    /// The edges.
    pub edges: Vec<WireEdge>,
}

/// A profile as the kernel reads it: the outer loop and the holes. Made only by [`encode`] and [`encode_curves`], so
/// the version always matches the records.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileWire {
    version: u32,
    outer: WireLoop,
    holes: Vec<WireLoop>,
}

impl ProfileWire {
    /// The layout version, [`WIRE_VERSION`].
    #[must_use]
    pub fn version(&self) -> u32 {
        self.version
    }

    /// The outer loop.
    #[must_use]
    pub fn outer(&self) -> &WireLoop {
        &self.outer
    }

    /// The holes.
    #[must_use]
    pub fn holes(&self) -> &[WireLoop] {
        &self.holes
    }
}

/// The wire of a profile: `outer` and `holes` as they run (the caller orients them; the kernel does not), each edge
/// with the role `role` gives it. The role is asked of the whole tagged edge, not of the tag alone: one sketch entity
/// cut by its neighbours gives several pieces, and each piece is a face of its own.
#[must_use]
pub fn encode<T: Copy>(
    outer: &Contour<T>,
    holes: &[Contour<T>],
    role: &dyn Fn(&TaggedEdge<T>) -> EdgeRole,
) -> ProfileWire {
    let loop_of = |contour: &Contour<T>| WireLoop {
        edges: contour.edges().iter().map(|e| WireEdge { shape: shape_of(&e.curve), role: role(e) }).collect(),
    };
    ProfileWire { version: WIRE_VERSION, outer: loop_of(outer), holes: holes.iter().map(loop_of).collect() }
}

/// The wire of one loop of curves that come from no sketch (a thread groove, an auger flight): every edge positional,
/// no holes.
#[must_use]
pub fn encode_curves(outer: &[Curve]) -> ProfileWire {
    let edges = outer.iter().map(|c| WireEdge { shape: shape_of(c), role: EdgeRole::Positional }).collect();
    ProfileWire { version: WIRE_VERSION, outer: WireLoop { edges }, holes: Vec::new() }
}

impl WireEdge {
    /// The curve the record stands for: what the kernel builds from it. A spline record that does not make a valid
    /// spline is refused.
    ///
    /// # Errors
    ///
    /// The [`SplineRefusal`] of a spline record whose knots and poles do not make a clamped cubic.
    pub fn curve(&self) -> Result<Curve, SplineRefusal> {
        Ok(match &self.shape {
            EdgeShape::Segment(s) => Curve::Line(Segment2 { from: point(s.from), to: point(s.to) }),
            EdgeShape::Arc(a) => Curve::Round(arc_of(a)),
            EdgeShape::Circle(c) => Curve::Round(Arc2 {
                centre: point(c.centre),
                radius: c.radius,
                start: Angle::ZERO,
                sweep: Sweep::Whole,
            }),
            EdgeShape::Oval(o) => Curve::Oval(EllipseArc2 {
                centre: point(o.centre),
                major: Vec2 { x: o.major.x, y: o.major.y },
                minor: Vec2 { x: o.minor.x, y: o.minor.y },
                start: Angle::radians(o.start),
                sweep: if o.sweep.abs() >= core::f64::consts::TAU {
                    Sweep::Whole
                } else {
                    Sweep::Part(Angle::radians(o.sweep))
                },
            }),
            EdgeShape::Spline(s) => {
                Curve::Spline(BSpline::new(s.knots.clone(), s.poles.iter().map(|p| point(*p)).collect(), s.closure)?)
            }
        })
    }
}

/// A point of a record as a point of the plane.
fn point(p: WirePoint) -> Point2 {
    Point2 { x: p.x, y: p.y }
}

/// A point of the plane as a point of a record.
fn wire_point(p: Point2) -> WirePoint {
    WirePoint { x: p.x, y: p.y }
}

/// The arc an arc record stands for.
fn arc_of(a: &ArcRecord) -> Arc2 {
    let centre = point(a.centre);
    let winding = match a.turn {
        WireTurn::CounterClockwise => Winding::CounterClockwise,
        WireTurn::Clockwise => Winding::Clockwise,
    };
    // the one arc from its ends; a record of no radius turns nowhere, a radius that is no number stays one
    Arc2::from_ends(centre, Ends2 { start: point(a.from), end: point(a.to) }, winding).unwrap_or(Arc2 {
        centre,
        radius: point(a.from).distance(centre),
        start: Angle::ZERO,
        sweep: Sweep::Part(Angle::ZERO),
    })
}

/// The record of a curve.
fn shape_of(curve: &Curve) -> EdgeShape {
    match curve {
        Curve::Line(s) => EdgeShape::Segment(SegmentRecord { from: wire_point(s.from), to: wire_point(s.to) }),
        Curve::Round(a) => match a.sweep {
            Sweep::Whole => EdgeShape::Circle(CircleRecord { centre: wire_point(a.centre), radius: a.radius }),
            Sweep::Part(sweep) => EdgeShape::Arc(ArcRecord {
                from: wire_point(curve.at(0.0)),
                to: wire_point(curve.at(1.0)),
                centre: wire_point(a.centre),
                turn: if sweep.to_radians() >= 0.0 { WireTurn::CounterClockwise } else { WireTurn::Clockwise },
            }),
        },
        Curve::Oval(o) => EdgeShape::Oval(OvalRecord {
            centre: wire_point(o.centre),
            major: WirePoint { x: o.major.x, y: o.major.y },
            minor: WirePoint { x: o.minor.x, y: o.minor.y },
            start: o.start.to_radians(),
            sweep: match o.sweep {
                Sweep::Whole => core::f64::consts::TAU,
                Sweep::Part(s) => s.to_radians(),
            },
        }),
        Curve::Spline(b) => EdgeShape::Spline(SplineRecord {
            poles: b.poles().iter().map(|p| wire_point(*p)).collect(),
            knots: b.knots().to_vec(),
            closure: b.closure(),
        }),
    }
}
