//! Measurement of one item or of a pair: the case table that turns resolved geometry into a distance, an angle and a
//! size. The one door for "how far apart, at what angle, how big"; picking resolves a click into an [`Item`] and the
//! interface words the [`Measured`] it gets back.
//!
//! The table in [`pair`] has a row for every pair of item kinds and every configuration of the two (parallel or not;
//! for round items also coaxial, outside, nested or crossing). A configuration where the items meet at an angle or
//! cross has no constant distance and gets the angle alone. A number is reported only where a row computes it: there
//! is no fallback to the distance between two arbitrary points of the items.
//!
//! Reported behaviour: two coaxial cylinders measure as a negative distance (the radii taken off the distance between
//! the axes whatever the configuration), and a straight edge or a face parallel to a cylinder measures as the distance
//! between two arbitrary points of them. The coaxial, nested and parallel rows below give the gap between the walls.
//!
//! Straight items are measured by the lines they lie on and faces by the surfaces they lie on (unbounded): the gap
//! between two parallel edges is the same wherever along them it is taken, which is what a person asks for when
//! pointing at them.

use core::f64::consts::FRAC_PI_2;

use crate::{Angle, AxisLine, Length, Plane, Point3, Unit3, Vec3, tol};

/// A straight edge: a start, a direction and a length. Made by [`Segment3::new`], so its length is never zero and
/// its direction always exists.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment3 {
    start: Point3,
    direction: Unit3,
    length: Length,
}

/// A circular edge: the rim of a hole or of a fillet. Made by [`Circle3::new`], so its radius is a finite length
/// above [`tol::SAME_POINT`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle3 {
    centre: Point3,
    axis: Unit3,
    radius: Length,
}

/// The length of an edge that is neither straight nor round (a spline, an ellipse), taken along the polyline it is
/// laid as. Its only measure is its own length: a distance or an angle to it would depend on which of its points is
/// taken. Made by [`CurveLength::new`] or [`CurveLength::along`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveLength {
    length: Length,
}

/// A cylindrical face: the wall of a hole or of a shaft, unbounded along its axis. Made by [`Cylinder::new`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    axis: AxisLine,
    radius: Length,
}

/// What is measured: the geometric item a pick resolved into, in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    /// A vertex.
    Point(Point3),
    /// A straight edge.
    Line(Segment3),
    /// A circular edge.
    Circle(Circle3),
    /// A planar face.
    Plane(Plane),
    /// A cylindrical face.
    Cylinder(Cylinder),
    /// An edge that is neither straight nor round.
    Curve(CurveLength),
}

/// The outcome of a measurement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Measured {
    /// At least one quantity was measured.
    Value(Measurement),
    /// Nothing is meaningful for this item or pair (a vertex alone, a plane alone, a curved edge against anything),
    /// or the input was not finite. Never
    /// shown as zero: zero reads as a measurement that came out at zero.
    NoValue,
}

/// The quantities of one measurement. An empty part means the quantity has no meaning for this item or pair, not
/// that it is zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement {
    /// The shortest distance between the items, never negative.
    pub distance: Option<Length>,
    /// The angle between the items, folded into 0..90 deg: the direction of an edge or a normal is an accident of how
    /// the part was built, and 179 deg in place of 1 deg would report that accident.
    pub angle: Option<Angle>,
    /// The displacement from the first item to the second, by axis. Only for two points; for any other pair it
    /// depends on which points are taken.
    pub delta: Option<Vec3>,
    /// The size of a single item.
    pub size: Option<Size>,
}

/// The size of a single item, typed by what it is so the interface words it ("Length", a diameter mark).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// The length of a straight edge.
    Length(Length),
    /// The diameter of a circular edge or a cylindrical face: a hole is measured by its diameter.
    Diameter(Length),
}

impl Segment3 {
    /// The edge from `start` along `run` (end minus start). `None` when the edge is shorter than
    /// [`tol::SAME_POINT`] or not finite.
    #[must_use]
    pub fn new(start: Point3, run: Vec3) -> Option<Segment3> {
        let length = run.length();
        if !start.is_finite() || !length.is_finite() || length <= tol::SAME_POINT.mm {
            return None;
        }
        Some(Segment3 { start, direction: run.unit()?, length: Length::mm(length) })
    }

    /// The start.
    #[must_use]
    pub fn start(self) -> Point3 {
        self.start
    }

    /// The end.
    #[must_use]
    pub fn end(self) -> Point3 {
        self.start + self.direction.get() * self.length.mm
    }

    /// The direction from start to end.
    #[must_use]
    pub fn direction(self) -> Unit3 {
        self.direction
    }

    /// The length.
    #[must_use]
    pub fn length(self) -> Length {
        self.length
    }

    /// The line the edge lies on.
    #[must_use]
    pub fn line(self) -> AxisLine {
        AxisLine { origin: self.start, direction: self.direction }
    }

    /// The point of the edge nearest `p`: its foot on the line, held between the ends.
    #[must_use]
    pub fn nearest(self, p: Point3) -> Point3 {
        let along = (p - self.start).dot(self.direction.get()).clamp(0.0, self.length.mm);
        self.start + self.direction.get() * along
    }
}

impl Circle3 {
    /// The point of the circle nearest `p`: `p` taken into the circle's plane and out to the rim; `None` for a point on
    /// the axis, as near every point of the rim.
    #[must_use]
    pub fn nearest(self, p: Point3) -> Option<Point3> {
        let w = p - self.centre;
        let across = w - self.axis.get() * w.dot(self.axis.get());
        across.unit().map(|out| self.centre + out.get() * self.radius.mm)
    }

    /// The circle about `axis` through `centre`. `None` when the centre is not finite or the radius is not a finite
    /// length above [`tol::SAME_POINT`] (a smaller circle is a point).
    #[must_use]
    pub fn new(centre: Point3, axis: Unit3, radius: Length) -> Option<Circle3> {
        (centre.is_finite() && radius.mm.is_finite() && radius.mm > tol::SAME_POINT.mm).then_some(Circle3 {
            centre,
            axis,
            radius,
        })
    }

    /// The centre.
    #[must_use]
    pub fn centre(self) -> Point3 {
        self.centre
    }

    /// The axis direction, square to the circle's plane.
    #[must_use]
    pub fn axis(self) -> Unit3 {
        self.axis
    }

    /// The radius.
    #[must_use]
    pub fn radius(self) -> Length {
        self.radius
    }
}

impl CurveLength {
    /// A curve of the given length. `None` when the length is not finite or not above [`tol::SAME_POINT`].
    #[must_use]
    pub fn new(length: Length) -> Option<CurveLength> {
        (length.mm.is_finite() && length.mm > tol::SAME_POINT.mm).then_some(CurveLength { length })
    }

    /// The curve laid as the polyline through `points`, its length summed along them: an arc is longer than its
    /// chord, and the chord would report less than the edge. `None` for fewer than two points or a length that
    /// [`CurveLength::new`] refuses.
    #[must_use]
    pub fn along(points: &[Point3]) -> Option<CurveLength> {
        let mut previous = *points.first()?;
        let mut length = 0.0;
        for p in points.iter().skip(1) {
            length += previous.distance(*p);
            previous = *p;
        }
        CurveLength::new(Length::mm(length))
    }

    /// The length.
    #[must_use]
    pub fn length(self) -> Length {
        self.length
    }
}

impl Cylinder {
    /// The cylinder about `axis`. `None` when the axis point is not finite or the radius is not a finite length above
    /// [`tol::SAME_POINT`].
    #[must_use]
    pub fn new(axis: AxisLine, radius: Length) -> Option<Cylinder> {
        (axis.origin.is_finite() && radius.mm.is_finite() && radius.mm > tol::SAME_POINT.mm)
            .then_some(Cylinder { axis, radius })
    }

    /// The axis.
    #[must_use]
    pub fn axis(self) -> AxisLine {
        self.axis
    }

    /// The radius.
    #[must_use]
    pub fn radius(self) -> Length {
        self.radius
    }
}

/// Measure a single item: the length of a straight or curved edge, the diameter of a circle or a cylinder. A vertex
/// and a plane have no size of their own and give [`Measured::NoValue`].
#[must_use]
pub fn one(item: &Item) -> Measured {
    let size = match *item {
        Item::Line(segment) => Some(Size::Length(segment.length)),
        Item::Circle(circle) => Some(Size::Diameter(Length::mm(2.0 * circle.radius.mm))),
        Item::Cylinder(cylinder) => Some(Size::Diameter(Length::mm(2.0 * cylinder.radius.mm))),
        Item::Curve(curve) => Some(Size::Length(curve.length)),
        Item::Point(_) | Item::Plane(_) => None,
    };
    finish(Measurement { distance: None, angle: None, delta: None, size })
}

/// Measure a pair: the distance, the angle, or both, by the case table. Symmetric: swapping the items gives the same
/// result, except that the `delta` of two points turns round.
///
/// A curved edge ([`Item::Curve`]) against anything is [`Measured::NoValue`]: its row exists and says that no number
/// belongs there.
#[must_use]
pub fn pair(items: ItemPair) -> Measured {
    match (items.first, items.second) {
        (
            Item::Curve(_),
            Item::Point(_) | Item::Line(_) | Item::Circle(_) | Item::Plane(_) | Item::Cylinder(_) | Item::Curve(_),
        )
        | (Item::Point(_) | Item::Line(_) | Item::Circle(_) | Item::Plane(_) | Item::Cylinder(_), Item::Curve(_)) => {
            Measured::NoValue
        }
        (Item::Point(p), Item::Point(q)) => point_point(Both { first: p, second: q }),
        (Item::Point(p), Item::Line(s)) | (Item::Line(s), Item::Point(p)) => gap(Some(s.line().distance(p)), None),
        (Item::Point(p), Item::Circle(c)) | (Item::Circle(c), Item::Point(p)) => point_circle(p, c),
        (Item::Point(p), Item::Plane(f)) | (Item::Plane(f), Item::Point(p)) => gap(Some(f.depth(p).abs()), None),
        (Item::Point(p), Item::Cylinder(w)) | (Item::Cylinder(w), Item::Point(p)) => {
            gap(Some((w.axis.distance(p) - w.radius.mm).abs()), None)
        }
        (Item::Line(s), Item::Line(t)) => line_line(Both { first: s.line(), second: t.line() }),
        (Item::Line(s), Item::Circle(c)) | (Item::Circle(c), Item::Line(s)) => line_circle(s.line(), c),
        (Item::Line(s), Item::Plane(f)) | (Item::Plane(f), Item::Line(s)) => line_plane(s.line(), f),
        (Item::Line(s), Item::Cylinder(w)) | (Item::Cylinder(w), Item::Line(s)) => line_cylinder(s.line(), w),
        (Item::Circle(c), Item::Circle(d)) => circle_circle(Both { first: c, second: d }),
        (Item::Circle(c), Item::Plane(f)) | (Item::Plane(f), Item::Circle(c)) => circle_plane(c, f),
        (Item::Circle(c), Item::Cylinder(w)) | (Item::Cylinder(w), Item::Circle(c)) => circle_cylinder(c, w),
        (Item::Plane(f), Item::Plane(g)) => plane_plane(Both { first: f, second: g }),
        (Item::Plane(f), Item::Cylinder(w)) | (Item::Cylinder(w), Item::Plane(f)) => plane_cylinder(f, w),
        (Item::Cylinder(w), Item::Cylinder(v)) => cylinder_cylinder(Both { first: w, second: v }),
    }
}

/// The two items [`pair`] measures between; the order changes only the sign of a point-to-point `delta`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemPair {
    /// The item measured from.
    pub first: Item,
    /// The item measured to.
    pub second: Item,
}

/// Two values of one kind whose order does not matter to the rule they meet in.
#[derive(Clone, Copy, Debug)]
struct Both<T> {
    first: T,
    second: T,
}

/// How two directions lie to each other, decided by [`tol::PARALLEL`] both ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lie {
    /// Along each other, either way.
    Parallel,
    /// Square to each other.
    Square,
    /// Neither.
    Oblique,
}

/// Two round items about parallel axes (a straight item counts as radius zero), seen in a plane across the axes.
#[derive(Clone, Copy, Debug)]
struct Rings {
    /// The distance between the axes.
    apart: f64,
    /// The radius of the first.
    first: f64,
    /// The radius of the second.
    second: f64,
}

/// The configuration of two [`Rings`], with the gap between the rings where they have one.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Config {
    /// On one axis: the gap is the difference of the radii, never negative.
    Coaxial { gap: f64 },
    /// Side by side, each outside the other: the distance between the axes less both radii.
    Outside { gap: f64 },
    /// One inside the other: the difference of the radii less the distance between the axes.
    Nested { gap: f64 },
    /// The rings cross: they meet, and there is no gap.
    Crossing,
}

/// The distance and the displacement by axis.
fn point_point(points: Both<Point3>) -> Measured {
    let delta = points.second - points.first;
    finish(Measurement { distance: Some(Length::mm(delta.length())), angle: None, delta: Some(delta), size: None })
}

/// To the rim, not to the centre: along the axis and across it in the circle's plane.
fn point_circle(p: Point3, c: Circle3) -> Measured {
    let w = p - c.centre;
    let along = w.dot(c.axis.get());
    let radial = (w - c.axis.get() * along).length() - c.radius.mm;
    gap(Some(c.nearest(p).map_or(along.hypot(radial), |rim| p.distance(rim))), None)
}

/// Parallel: the distance between the lines, zero when they lie on one another. Skew: along the common normal. Lines
/// that cross have the angle only.
fn line_line(lines: Both<AxisLine>) -> Measured {
    let directions = Both { first: lines.first.direction, second: lines.second.direction };
    let distance = match lie(directions) {
        Lie::Parallel => Some(lines.first.distance(lines.second.origin)),
        Lie::Square | Lie::Oblique => {
            let across = common_normal(lines);
            (across > tol::SAME_POINT.mm).then_some(across)
        }
    };
    gap(distance, Some(axis_angle(directions)))
}

/// Parallel to the axis: across the axis to the rim. Square to the axis: the line runs in a plane parallel to the
/// circle at height `h`; it passes the rim at `hypot(h, D - r)` when it misses the disc and at `h` when it runs over
/// it; a line through the rim in the circle's own plane has the angle only. Oblique: the angle only.
fn line_circle(line: AxisLine, c: Circle3) -> Measured {
    let directions = Both { first: line.direction, second: c.axis };
    let distance = match lie(directions) {
        Lie::Parallel => ring_gap(rings(Rings { apart: line.distance(c.centre), first: 0.0, second: c.radius.mm })),
        Lie::Square => {
            let height = (line.origin - c.centre).dot(c.axis.get());
            let dropped = AxisLine { origin: line.origin - c.axis.get() * height, direction: line.direction };
            let across = dropped.distance(c.centre) - c.radius.mm;
            if across >= -tol::SAME_POINT.mm {
                Some(height.hypot(across.max(0.0)))
            } else {
                (height.abs() > tol::SAME_POINT.mm).then_some(height.abs())
            }
        }
        Lie::Oblique => None,
    };
    gap(distance, Some(axis_angle(directions)))
}

/// The line along the plane: its height over it. Otherwise it crosses the plane: the angle only, measured between the
/// line and the plane (90 deg less the angle to the normal).
fn line_plane(line: AxisLine, f: Plane) -> Measured {
    let directions = Both { first: line.direction, second: f.normal };
    let distance = match lie(directions) {
        Lie::Square => Some(f.depth(line.origin).abs()),
        Lie::Parallel | Lie::Oblique => None,
    };
    gap(distance, Some(line_plane_angle(directions)))
}

/// Parallel to the axis: to the wall from outside or from inside, the radius when on the axis. Otherwise the common
/// normal less the radius when the line passes by; a line through the wall has the angle only.
fn line_cylinder(line: AxisLine, w: Cylinder) -> Measured {
    let directions = Both { first: line.direction, second: w.axis.direction };
    let distance = match lie(directions) {
        Lie::Parallel => {
            ring_gap(rings(Rings { apart: w.axis.distance(line.origin), first: 0.0, second: w.radius.mm }))
        }
        Lie::Square | Lie::Oblique => separation(common_normal(Both { first: line, second: w.axis }) - w.radius.mm),
    };
    gap(distance, Some(axis_angle(directions)))
}

/// Parallel circles: the gap of their rings across the axes, combined with the height between their planes; rings
/// that cross are as far apart as their planes, and cross each other when those coincide. Tilted circles: the angle
/// only.
fn circle_circle(circles: Both<Circle3>) -> Measured {
    let near = circles.first;
    let far = circles.second;
    let directions = Both { first: near.axis, second: far.axis };
    let distance = match lie(directions) {
        Lie::Parallel => {
            let axis = AxisLine { origin: near.centre, direction: near.axis };
            let height = (far.centre - near.centre).dot(near.axis.get()).abs();
            match rings(Rings { apart: axis.distance(far.centre), first: near.radius.mm, second: far.radius.mm }) {
                Config::Coaxial { gap } | Config::Outside { gap } | Config::Nested { gap } => Some(height.hypot(gap)),
                Config::Crossing => (height > tol::SAME_POINT.mm).then_some(height),
            }
        }
        Lie::Square | Lie::Oblique => None,
    };
    gap(distance, Some(axis_angle(directions)))
}

/// A circle in a parallel plane: the height of its plane. A tilted circle: its rim dips by `r sin(tilt)` toward the
/// plane; the rest is the gap, and a rim through the plane has the angle only.
fn circle_plane(c: Circle3, f: Plane) -> Measured {
    let directions = Both { first: c.axis, second: f.normal };
    let height = f.depth(c.centre).abs();
    let distance = match lie(directions) {
        Lie::Parallel => Some(height),
        Lie::Square | Lie::Oblique => separation(height - c.radius.mm * c.axis.get().cross(f.normal.get()).length()),
    };
    gap(distance, Some(axis_angle(directions)))
}

/// A circle about an axis parallel to the cylinder's: the rim against the wall's section in the circle's plane.
/// Tilted: the angle only.
fn circle_cylinder(c: Circle3, w: Cylinder) -> Measured {
    let directions = Both { first: c.axis, second: w.axis.direction };
    let distance = match lie(directions) {
        Lie::Parallel => {
            ring_gap(rings(Rings { apart: w.axis.distance(c.centre), first: c.radius.mm, second: w.radius.mm }))
        }
        Lie::Square | Lie::Oblique => None,
    };
    gap(distance, Some(axis_angle(directions)))
}

/// Parallel planes: the gap between them. Planes at an angle: the angle only, since their distance depends on where
/// it is taken.
fn plane_plane(planes: Both<Plane>) -> Measured {
    let directions = Both { first: planes.first.normal, second: planes.second.normal };
    let distance = match lie(directions) {
        Lie::Parallel => Some(planes.first.depth(planes.second.origin).abs()),
        Lie::Square | Lie::Oblique => None,
    };
    gap(distance, Some(axis_angle(directions)))
}

/// A cylinder lying along the plane: the height of its axis less the radius; a plane through the wall has the angle
/// only. A cylinder standing on or leaning into the plane crosses it: the angle only, between the axis and the plane.
fn plane_cylinder(f: Plane, w: Cylinder) -> Measured {
    let directions = Both { first: w.axis.direction, second: f.normal };
    let distance = match lie(directions) {
        Lie::Square => separation(f.depth(w.axis.origin).abs() - w.radius.mm),
        Lie::Parallel | Lie::Oblique => None,
    };
    gap(distance, Some(line_plane_angle(directions)))
}

/// Parallel cylinders: wall to wall by [`Config`], coaxial ones by the difference of their radii. Skew cylinders: the
/// common normal less both radii, which is exact because each solid lies within its radius of its axis along that
/// normal; cylinders through each other have the angle only.
fn cylinder_cylinder(walls: Both<Cylinder>) -> Measured {
    let near = walls.first;
    let far = walls.second;
    let directions = Both { first: near.axis.direction, second: far.axis.direction };
    let distance = match lie(directions) {
        Lie::Parallel => ring_gap(rings(Rings {
            apart: near.axis.distance(far.axis.origin),
            first: near.radius.mm,
            second: far.radius.mm,
        })),
        Lie::Square | Lie::Oblique => {
            separation(common_normal(Both { first: near.axis, second: far.axis }) - near.radius.mm - far.radius.mm)
        }
    };
    gap(distance, Some(axis_angle(directions)))
}

/// The configuration of two rings. Coaxial first: within [`tol::SAME_POINT`] of one axis the rings are concentric
/// whatever their radii. A ring touching the other from outside or inside counts as outside or nested with a gap of
/// zero.
fn rings(r: Rings) -> Config {
    let outside = r.apart - r.first - r.second;
    let nested = (r.first - r.second).abs() - r.apart;
    if r.apart <= tol::SAME_POINT.mm {
        Config::Coaxial { gap: (r.first - r.second).abs() }
    } else if outside >= -tol::SAME_POINT.mm {
        Config::Outside { gap: outside.max(0.0) }
    } else if nested >= -tol::SAME_POINT.mm {
        Config::Nested { gap: nested.max(0.0) }
    } else {
        Config::Crossing
    }
}

/// The gap of a ring configuration; crossing rings have none.
fn ring_gap(config: Config) -> Option<f64> {
    match config {
        Config::Coaxial { gap } | Config::Outside { gap } | Config::Nested { gap } => Some(gap),
        Config::Crossing => None,
    }
}

/// A signed separation as a distance: a small overlap within [`tol::SAME_POINT`] is touching (zero), a larger one
/// means the items cross and have no distance.
fn separation(signed: f64) -> Option<f64> {
    (signed >= -tol::SAME_POINT.mm).then_some(signed.max(0.0))
}

/// The distance along the common normal of two lines; for lines too close to parallel to have one, the distance
/// between them.
fn common_normal(lines: Both<AxisLine>) -> f64 {
    match lines.first.direction.get().cross(lines.second.direction.get()).unit() {
        Some(normal) => (lines.second.origin - lines.first.origin).dot(normal.get()).abs(),
        None => lines.first.distance(lines.second.origin),
    }
}

/// The angle between two directions folded into 0..90 deg. Taken as `atan2(|a x b|, |a . b|)`, which keeps its
/// precision near 0 deg, where `acos` of the dot product loses half the digits.
fn axis_angle(directions: Both<Unit3>) -> Angle {
    let a = directions.first.get();
    let b = directions.second.get();
    Angle::radians(a.cross(b).length().atan2(a.dot(b).abs()))
}

/// The angle between a line (or an axis) and a plane given by its normal: 90 deg less the angle between the line and
/// the normal.
fn line_plane_angle(directions: Both<Unit3>) -> Angle {
    Angle::radians(FRAC_PI_2 - axis_angle(directions).to_radians())
}

/// Parallel within [`tol::PARALLEL`], square within the same angle of 90 deg, otherwise oblique.
fn lie(directions: Both<Unit3>) -> Lie {
    let turn = axis_angle(directions).to_radians();
    if turn < tol::PARALLEL.to_radians() {
        Lie::Parallel
    } else if FRAC_PI_2 - turn < tol::PARALLEL.to_radians() {
        Lie::Square
    } else {
        Lie::Oblique
    }
}

/// A distance and an angle as a measurement.
fn gap(distance: Option<f64>, angle: Option<Angle>) -> Measured {
    finish(Measurement { distance: distance.map(Length::mm), angle, delta: None, size: None })
}

/// The one gate every result passes: a measurement with no part, or with a part that is not finite (a non-finite
/// vertex reached the table), is [`Measured::NoValue`], never a number.
fn finish(m: Measurement) -> Measured {
    let finite = m.distance.is_none_or(|d| d.mm.is_finite())
        && m.angle.is_none_or(|a| a.to_radians().is_finite())
        && m.delta.is_none_or(Vec3::is_finite)
        && m.size.is_none_or(|s| match s {
            Size::Length(l) | Size::Diameter(l) => l.mm.is_finite(),
        });
    let any = m.distance.is_some() || m.angle.is_some() || m.delta.is_some() || m.size.is_some();
    if finite && any { Measured::Value(m) } else { Measured::NoValue }
}
