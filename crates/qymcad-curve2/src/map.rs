//! Rigid maps of the plane (shift, turn, mirror and any chain of them) and a curve taken through one.
//!
//! [`Map2`] keeps lengths by construction: its fields are private and every constructor makes its linear part a
//! rotation or a reflection, so a curve through it stays the same kind and the same size.

use qymcad_math::{Angle, Frame3, Handedness, Point2, Point3, Vec2, tol};

use crate::{Arc2, BSpline, Curve, EllipseArc2, Segment2};

/// A rigid map of the plane: a point `p` goes to `shift + p.x * x + p.y * y`, where `x` is a unit vector and `y` is
/// `x` turned a quarter turn counter-clockwise (the map keeps handedness) or clockwise (a mirror).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map2 {
    x: Vec2,
    handedness: Handedness,
    shift: Vec2,
}

/// Two frames of one plane a [`Map2::between`] maps from and to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frames {
    /// The frame whose 2D coordinates are mapped.
    pub from: Frame3,
    /// The frame they are mapped into.
    pub to: Frame3,
}

impl Map2 {
    /// The map that leaves every point where it is.
    pub const IDENTITY: Map2 = Map2 { x: Vec2 { x: 1.0, y: 0.0 }, handedness: Handedness::Kept, shift: Vec2::ZERO };

    /// A shift by `by`.
    #[must_use]
    pub fn shift(by: Vec2) -> Map2 {
        Map2 { shift: by, ..Map2::IDENTITY }
    }

    /// A turn by `angle` (counter-clockwise when positive) about `centre`.
    #[must_use]
    pub fn turn(centre: Point2, angle: Angle) -> Map2 {
        let x = Vec2::at_heading(angle);
        let turned = Map2 { x, handedness: Handedness::Kept, shift: Vec2::ZERO };
        Map2 { shift: centre.to_vec() - turned.vector(centre.to_vec()), ..turned }
    }

    /// A mirror about the line through the two points of `line`; `None` when the two points are one, so no line is
    /// given.
    #[must_use]
    pub fn mirror(line: Segment2) -> Option<Map2> {
        let u = (line.to - line.from).unit()?.get();
        // reflection across a line through the origin of direction u: columns (2ux^2 - 1, 2ux uy), (2ux uy, 2uy^2 - 1)
        let x = Vec2 { x: 2.0 * u.x * u.x - 1.0, y: 2.0 * u.x * u.y };
        let flipped = Map2 { x, handedness: Handedness::Mirrored, shift: Vec2::ZERO };
        Some(Map2 { shift: line.from.to_vec() - flipped.vector(line.from.to_vec()), ..flipped })
    }

    /// THE MAP OF THE PLANE OF `from` ONTO THE PLANE OF `to`, the two one plane in space: a point in the 2D coordinates
    /// of `from` goes to the 2D coordinates of `to` that name the same point, turned over where their normals face
    /// apart. What lays the regions of one sketch on the frame of another lying in its plane. `None` where the X of
    /// `from` stands across the plane of `to`: the two are no one plane.
    #[must_use]
    pub fn between(frames: Frames) -> Option<Map2> {
        let Frames { from, to } = frames;
        let along = |v: qymcad_math::Vec3| Vec2 { x: v.dot(to.x.get()), y: v.dot(to.y.get()) };
        let x = along(from.x.get()).unit()?.get();
        let handedness =
            if from.normal().get().dot(to.normal().get()) >= 0.0 { Handedness::Kept } else { Handedness::Mirrored };
        Some(Map2 { x, handedness, shift: to.project(from.origin).to_vec() })
    }

    /// The image of the second axis: `x` turned a quarter turn, the way the handedness says.
    fn y(self) -> Vec2 {
        match self.handedness {
            Handedness::Kept => self.x.left(),
            Handedness::Mirrored => -self.x.left(),
        }
    }

    /// Where point `p` goes.
    #[must_use]
    pub fn point(self, p: Point2) -> Point2 {
        Point2::ORIGIN + self.shift + self.vector(p.to_vec())
    }

    /// Where the point `p` over the plane goes: carried along it, its height kept.
    #[must_use]
    pub fn point_over(self, p: Point3) -> Point3 {
        Point3::at(self.point(p.flat()), p.z)
    }

    /// Where displacement `v` goes: turned (or turned over), the shift left out.
    #[must_use]
    pub fn vector(self, v: Vec2) -> Vec2 {
        self.x * v.x + self.y() * v.y
    }

    /// Whether the map keeps the handedness of the plane or mirrors it (every way round then goes the other way).
    #[must_use]
    pub fn handedness(self) -> Handedness {
        self.handedness
    }

    /// This map, then `next`.
    #[must_use]
    pub fn then(self, next: Map2) -> Map2 {
        let handedness = if self.handedness == next.handedness { Handedness::Kept } else { Handedness::Mirrored };
        Map2 { x: next.vector(self.x), handedness, shift: next.vector(self.shift) + next.shift }
    }

    /// Whether this map takes every point where `other` does, as far as the program tells places apart: the same
    /// handedness, the shifts within [`tol::SAME_POINT`] and the turns within [`tol::PARALLEL`]. Two maps of one
    /// layout worked out after two solves differ by the noise of the solve, never by more.
    #[must_use]
    pub fn same_as(self, other: Map2) -> bool {
        self.handedness == other.handedness
            && (self.shift - other.shift).length() <= tol::SAME_POINT.mm
            && self.x.turn_to(other.x).to_radians().abs() <= tol::PARALLEL.to_radians()
    }

    /// The map that undoes this one.
    #[must_use]
    pub fn inverse(self) -> Map2 {
        // the linear part is orthogonal: its inverse is its transpose
        let y = self.y();
        let back = Map2 { x: Vec2 { x: self.x.x, y: y.x }, handedness: self.handedness, shift: Vec2::ZERO };
        Map2 { shift: -back.vector(self.shift), ..back }
    }
}

impl Curve {
    /// The curve scaled by `factor` about `about`: the one scale of a curve (a text traced at 1 mm laid at its height,
    /// a free contour scaled about its centre). `None` for a spline whose scaled poles make no spline.
    #[must_use]
    pub fn scaled(&self, about: Point2, factor: f64) -> Option<Curve> {
        let point = |p: Point2| about + (p - about) * factor;
        Some(match self {
            Curve::Line(s) => Curve::Line(Segment2 { from: point(s.from), to: point(s.to) }),
            Curve::Round(a) => Curve::Round(Arc2 { centre: point(a.centre), radius: a.radius * factor, ..*a }),
            Curve::Oval(o) => Curve::Oval(EllipseArc2 {
                centre: point(o.centre),
                major: o.major * factor,
                minor: o.minor * factor,
                ..*o
            }),
            Curve::Spline(s) => {
                let poles = s.poles().iter().map(|p| point(*p)).collect();
                Curve::Spline(BSpline::new(s.knots().to_vec(), poles, s.closure()).ok()?)
            }
        })
    }

    /// The curve taken through `map`, the same kind and size: a line by its ends, an arc by its centre and start
    /// direction, running the other way round when the map mirrors; an ellipse by its centre and axes, its minor axis
    /// and its angles turned over by a mirror so its frame keeps its handedness; a spline by its poles.
    #[must_use]
    pub fn mapped(&self, map: Map2) -> Curve {
        let mirrored = map.handedness() == Handedness::Mirrored;
        match self {
            Curve::Line(s) => Curve::Line(Segment2 { from: map.point(s.from), to: map.point(s.to) }),
            Curve::Round(arc) => {
                let start = map.vector(Vec2::at_heading(arc.start));
                let sweep = if mirrored { arc.sweep.turned_back() } else { arc.sweep };
                Curve::Round(Arc2 { centre: map.point(arc.centre), radius: arc.radius, start: start.heading(), sweep })
            }
            Curve::Oval(oval) => {
                let centre = map.point(oval.centre);
                let major = map.vector(oval.major);
                // the point at w is c + major cos w + minor sin w; through a mirror it is
                // c' + M major cos(-w) + (-M minor) sin(-w): the same point at -w, the frame right-handed again
                Curve::Oval(if mirrored {
                    EllipseArc2 {
                        centre,
                        major,
                        minor: -map.vector(oval.minor),
                        start: Angle::radians(-oval.start.to_radians()),
                        sweep: oval.sweep.turned_back(),
                    }
                } else {
                    EllipseArc2 { centre, major, minor: map.vector(oval.minor), start: oval.start, sweep: oval.sweep }
                })
            }
            Curve::Spline(b) => Curve::Spline(BSpline::mapped(b, map)),
        }
    }
}
