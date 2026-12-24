//! Axis-aligned boxes in the plane and in space. An empty box is a state of its own, not a box with inverted corners.

use serde::{Deserialize, Serialize};

use crate::{Length, Placement, Point2, Point3, Vec2, Vec3};

/// An axis-aligned box in the plane, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Box2 {
    /// No point yet.
    Empty,
    /// The box spanned by its two corners, `min <= max` on both axes.
    Spanned(Span2),
}

/// The two corners of a non-empty [`Box2`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span2 {
    /// The lower corner.
    pub min: Point2,
    /// The upper corner.
    pub max: Point2,
}

/// An axis-aligned box in space, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Box3 {
    /// No point yet.
    Empty,
    /// The box spanned by its two corners, `min <= max` on every axis.
    Spanned(Span3),
}

/// The two corners of a non-empty [`Box3`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span3 {
    /// The lower corner.
    pub min: Point3,
    /// The upper corner.
    pub max: Point3,
}

impl Span3 {
    /// The eight corners of the span, the lower corner first, X changing fastest, then Y, then Z.
    #[must_use]
    pub fn corners(self) -> [Point3; 8] {
        let Span3 { min, max } = self;
        std::array::from_fn(|k| Point3 {
            x: if k & 1 == 0 { min.x } else { max.x },
            y: if k & 2 == 0 { min.y } else { max.y },
            z: if k & 4 == 0 { min.z } else { max.z },
        })
    }

    /// The middle of the span.
    #[must_use]
    pub fn centre(self) -> Point3 {
        self.min.lerp(self.max, 0.5)
    }

    /// The span moved by `by`.
    #[must_use]
    pub fn shifted(self, by: Vec3) -> Span3 {
        Span3 { min: self.min + by, max: self.max + by }
    }

    /// THE SPAN GROWN BY `margin` ON EVERY SIDE.
    #[must_use]
    pub fn grown(self, margin: Length) -> Span3 {
        let grow = Vec3 { x: margin.mm, y: margin.mm, z: margin.mm };
        Span3 { min: self.min - grow, max: self.max + grow }
    }

    /// How far it and `other` stand apart seen from above, mm: the wider gap along X or Y, below zero for two that
    /// overlap there.
    #[must_use]
    pub fn gap_from_above(self, other: Span3) -> f64 {
        let along_x = (other.min.x - self.max.x).max(self.min.x - other.max.x);
        let along_y = (other.min.y - self.max.y).max(self.min.y - other.max.y);
        along_x.max(along_y)
    }

    /// How far the corners of `other` stand from its own, mm: the farther of the two lower corners and the two upper
    /// ones; zero for the same span.
    #[must_use]
    pub fn corners_off(self, other: Span3) -> f64 {
        self.min.distance(other.min).max(self.max.distance(other.max))
    }

    /// Whether it holds `inner` whole, its faces included, on every axis.
    #[must_use]
    pub fn holds(self, inner: Span3) -> bool {
        self.min.x <= inner.min.x
            && self.min.y <= inner.min.y
            && self.min.z <= inner.min.z
            && self.max.x >= inner.max.x
            && self.max.y >= inner.max.y
            && self.max.z >= inner.max.z
    }

    /// Whether it is a span: every number finite and `min <= max` on every axis. What a span read from a file must
    /// hold.
    #[must_use]
    pub fn is_whole(self) -> bool {
        self.min.is_finite()
            && self.max.is_finite()
            && self.min.x <= self.max.x
            && self.min.y <= self.max.y
            && self.min.z <= self.max.z
    }

    /// The smallest span holding both spans.
    #[must_use]
    pub fn union(self, other: Span3) -> Span3 {
        Span3 {
            min: Point3 {
                x: self.min.x.min(other.min.x),
                y: self.min.y.min(other.min.y),
                z: self.min.z.min(other.min.z),
            },
            max: Point3 {
                x: self.max.x.max(other.max.x),
                y: self.max.y.max(other.max.y),
                z: self.max.z.max(other.max.z),
            },
        }
    }
}

impl Span2 {
    /// The four corners, counter-clockwise from the lower one.
    #[must_use]
    pub fn corners(self) -> [Point2; 4] {
        let Span2 { min, max } = self;
        [min, Point2 { x: max.x, y: min.y }, max, Point2 { x: min.x, y: max.y }]
    }

    /// The centre of the box.
    #[must_use]
    pub fn centre(self) -> Point2 {
        self.min.lerp(self.max, 0.5)
    }
}

impl Box2 {
    /// The centre, or `None` for an empty box.
    #[must_use]
    pub fn centre(self) -> Option<Point2> {
        match self {
            Box2::Empty => None,
            Box2::Spanned(s) => Some(s.centre()),
        }
    }

    /// The smallest box holding every point; `Empty` for no points. Non-finite points are skipped.
    #[must_use]
    pub fn of_points(points: impl IntoIterator<Item = Point2>) -> Box2 {
        points.into_iter().filter(|p| p.is_finite()).fold(Box2::Empty, Box2::with)
    }

    /// The box grown to hold `p`.
    #[must_use]
    pub fn with(self, p: Point2) -> Box2 {
        match self {
            Box2::Empty => Box2::Spanned(Span2 { min: p, max: p }),
            Box2::Spanned(s) => Box2::Spanned(Span2 {
                min: Point2 { x: s.min.x.min(p.x), y: s.min.y.min(p.y) },
                max: Point2 { x: s.max.x.max(p.x), y: s.max.y.max(p.y) },
            }),
        }
    }

    /// The box grown to hold another box.
    #[must_use]
    pub fn union(self, other: Box2) -> Box2 {
        match (self, other) {
            (Box2::Spanned(_), Box2::Spanned(two)) => self.with(two.min).with(two.max),
            (held, Box2::Empty) | (Box2::Empty, held) => held,
        }
    }

    /// What the two boxes share; empty where they stand apart.
    #[must_use]
    pub fn common(self, other: Box2) -> Box2 {
        match (self, other) {
            (Box2::Spanned(one), Box2::Spanned(two)) if self.meets(other) => Box2::Spanned(Span2 {
                min: Point2 { x: one.min.x.max(two.min.x), y: one.min.y.max(two.min.y) },
                max: Point2 { x: one.max.x.min(two.max.x), y: one.max.y.min(two.max.y) },
            }),
            (Box2::Spanned(_) | Box2::Empty, _) => Box2::Empty,
        }
    }

    /// The size along each axis; zero for an empty box.
    #[must_use]
    pub fn size(self) -> Vec2 {
        match self {
            Box2::Empty => Vec2::ZERO,
            Box2::Spanned(s) => s.max - s.min,
        }
    }

    /// THE BOX GROWN BY `margin` ON EVERY SIDE; an empty one stays empty.
    #[must_use]
    pub fn grown(self, margin: Length) -> Box2 {
        let grow = Vec2 { x: margin.mm, y: margin.mm };
        match self {
            Box2::Empty => Box2::Empty,
            Box2::Spanned(s) => Box2::Spanned(Span2 { min: s.min - grow, max: s.max + grow }),
        }
    }

    /// The four corners of the box ([`Span2::corners`]); `None` for an empty one.
    #[must_use]
    pub fn corners(self) -> Option<[Point2; 4]> {
        match self {
            Box2::Empty => None,
            Box2::Spanned(span) => Some(span.corners()),
        }
    }

    /// How far `p` stands from the box: nought inside it and on its border, infinite for an empty box.
    #[must_use]
    pub fn distance(self, p: Point2) -> f64 {
        match self {
            Box2::Empty => f64::INFINITY,
            Box2::Spanned(s) => p.distance(Point2 { x: p.x.clamp(s.min.x, s.max.x), y: p.y.clamp(s.min.y, s.max.y) }),
        }
    }

    /// True when the two boxes share at least one point.
    #[must_use]
    pub fn meets(self, other: Box2) -> bool {
        match (self, other) {
            (Box2::Spanned(a), Box2::Spanned(b)) => {
                a.min.x <= b.max.x && b.min.x <= a.max.x && a.min.y <= b.max.y && b.min.y <= a.max.y
            }
            (Box2::Empty, _) | (_, Box2::Empty) => false,
        }
    }
}

impl Box3 {
    /// THE BOX THIS ONE TAKES ONCE CARRIED BY `by`: the box of its eight corners carried - as tight as this one for a
    /// placement that only moves along, a little wider for one that turns.
    #[must_use]
    pub fn placed(self, by: Placement) -> Box3 {
        let Box3::Spanned(span) = self else { return Box3::Empty };
        Box3::of_points(span.corners().into_iter().map(|corner| by.point(corner)))
    }

    /// The smallest box holding every point; `Empty` for no points. Non-finite points are skipped.
    #[must_use]
    pub fn of_points(points: impl IntoIterator<Item = Point3>) -> Box3 {
        points.into_iter().filter(|p| p.is_finite()).fold(Box3::Empty, Box3::with)
    }

    /// The box grown to hold `p`.
    #[must_use]
    pub fn with(self, p: Point3) -> Box3 {
        match self {
            Box3::Empty => Box3::Spanned(Span3 { min: p, max: p }),
            Box3::Spanned(s) => Box3::Spanned(Span3 {
                min: Point3 { x: s.min.x.min(p.x), y: s.min.y.min(p.y), z: s.min.z.min(p.z) },
                max: Point3 { x: s.max.x.max(p.x), y: s.max.y.max(p.y), z: s.max.z.max(p.z) },
            }),
        }
    }

    /// True when the two boxes share at least one point, `within` of each other; an empty box meets nothing.
    #[must_use]
    pub fn meets(self, other: Box3, within: Length) -> bool {
        let Box3::Spanned(a) = self else { return false };
        let Box3::Spanned(b) = other else { return false };
        let gap = within.mm;
        a.min.x <= b.max.x + gap
            && b.min.x <= a.max.x + gap
            && a.min.y <= b.max.y + gap
            && b.min.y <= a.max.y + gap
            && a.min.z <= b.max.z + gap
            && b.min.z <= a.max.z + gap
    }

    /// The box grown to hold another box.
    #[must_use]
    pub fn union(self, other: Box3) -> Box3 {
        match (self, other) {
            (Box3::Spanned(one), Box3::Spanned(two)) => Box3::Spanned(one.union(two)),
            (held, Box3::Empty) | (Box3::Empty, held) => held,
        }
    }

    /// The size along each axis; zero for an empty box.
    #[must_use]
    pub fn size(self) -> Vec3 {
        match self {
            Box3::Empty => Vec3::ZERO,
            Box3::Spanned(s) => s.max - s.min,
        }
    }

    /// The centre, or `None` for an empty box.
    #[must_use]
    pub fn centre(self) -> Option<Point3> {
        match self {
            Box3::Empty => None,
            Box3::Spanned(s) => Some(s.centre()),
        }
    }

    /// The length of the diagonal; zero for an empty box. The size scale tolerances of a body are taken from.
    #[must_use]
    pub fn diagonal(self) -> f64 {
        self.size().length()
    }
}
