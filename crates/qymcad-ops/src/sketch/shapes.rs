//! Where a drawn shape stands, worked out from what the tool placed: the corners of a rectangle, the circle through
//! three points, the arc leaving the end of a curve, the axes of an ellipse. Pure geometry, asked by the check of a
//! drawing (a shape of no size is refused) and by its write (the shape laid there), so the two agree.

use qymcad_curve2::polygon::{RegularCorner, RegularRing};
use qymcad_curve2::{EllipseArc2, End, Ends2, Sweep, Winding};
use qymcad_doc::{EntityKind, Id, LinePoints, SketchPointRec, SketchRec};
use qymcad_math::{Angle, Point2, Vec2, tol};

use super::geometry::ends_of;
use crate::{ArcBy, EllipseArcBy, EllipseBy, PolygonBy, PolygonFit, RectBy, SlotBy, Spot};
use qymcad_value::real;

/// Where a spot stands.
pub(super) fn spot_at(sketch: &SketchRec, spot: Spot) -> Option<Point2> {
    match spot {
        Spot::At(at) => Some(at),
        Spot::On(point) => sketch.point_at(point),
    }
}

/// The corners of a rectangle in order round it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Corners {
    /// The first corner: the one drawn from, or the lowest left one of a rectangle drawn by two opposite corners or
    /// from its centre.
    pub(super) first: Point2,
    /// The second.
    pub(super) second: Point2,
    /// The third, across from the first.
    pub(super) third: Point2,
    /// The fourth, across from the second.
    pub(super) fourth: Point2,
}

/// The corners of a rectangle drawn `by`; `None` when it has no width or no height.
pub(super) fn rect_corners(sketch: &SketchRec, by: RectBy) -> Option<Corners> {
    let corners = match by {
        // the corners go round anticlockwise from the lowest left one, whichever corner was drawn from: a rectangle is
        // turned by its first side and dimensioned outside it by the way round
        RectBy::Corners { first, opposite } => {
            let a = spot_at(sketch, first)?;
            let low = Point2 { x: a.x.min(opposite.x), y: a.y.min(opposite.y) };
            let high = Point2 { x: a.x.max(opposite.x), y: a.y.max(opposite.y) };
            Corners {
                first: low,
                second: Point2 { x: high.x, y: low.y },
                third: high,
                fourth: Point2 { x: low.x, y: high.y },
            }
        }
        RectBy::Centre { centre, corner } => {
            let c = spot_at(sketch, centre)?;
            let half = Vec2 { x: (corner.x - c.x).abs(), y: (corner.y - c.y).abs() };
            Corners {
                first: c - half,
                second: Point2 { x: c.x + half.x, y: c.y - half.y },
                third: c + half,
                fourth: Point2 { x: c.x - half.x, y: c.y + half.y },
            }
        }
        RectBy::ThreePoints { first, second, across } => {
            let a = spot_at(sketch, first)?;
            let way = (second - a).unit()?;
            let height = (across - a).dot(way.get().left());
            let up = way.get().left() * height;
            Corners { first: a, second, third: second + up, fourth: a + up }
        }
    };
    let wide = corners.first.distance(corners.second) > tol::SAME_POINT.mm;
    let high = corners.second.distance(corners.third) > tol::SAME_POINT.mm;
    (wide && high).then_some(corners)
}

/// A circle by its centre and radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Round {
    /// The centre.
    pub(super) centre: Point2,
    /// The radius.
    pub(super) radius: f64,
}

/// Three points a circle runs through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Three {
    /// The first.
    pub(super) first: Point2,
    /// The second.
    pub(super) second: Point2,
    /// The third.
    pub(super) third: Point2,
}

/// The circle through three points; `None` when they lie on one line.
pub(super) fn circumcircle(three: Three) -> Option<Round> {
    let Three { first: a, second: b, third: c } = three;
    let ab = b - a;
    let ac = c - a;
    let d = 2.0 * ab.cross(ac);
    if d.abs() <= tol::DIRECTION * ab.length().max(1.0) * ac.length().max(1.0) {
        return None;
    }
    let ab2 = ab.dot(ab);
    let ac2 = ac.dot(ac);
    let off = Vec2 { x: (ac.y * ab2 - ab.y * ac2) / d, y: (ab.x * ac2 - ac.x * ab2) / d };
    let centre = a + off;
    Some(Round { centre, radius: off.length() })
}

/// An arc as it is drawn: the circle it lies on, its two ends and the way it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ArcAt {
    /// The centre.
    pub(super) centre: Point2,
    /// The start.
    pub(super) start: Point2,
    /// The end, on the circle of the start.
    pub(super) end: Point2,
    /// Whether it runs counter-clockwise.
    pub(super) turning: qymcad_doc::Turning,
}

/// The arc drawn `by`; `None` when it has no size or its ends meet.
pub(super) fn arc_at(sketch: &SketchRec, by: ArcBy) -> Option<ArcAt> {
    let arc = match by {
        ArcBy::Centre { centre, start, end, turning } => {
            let c = spot_at(sketch, centre)?;
            let s = spot_at(sketch, start)?;
            let r = s.distance(c);
            let way = (end - c).unit()?;
            ArcAt { centre: c, start: s, end: c + way.get() * r, turning }
        }
        ArcBy::ThreePoints { start, through, end } => {
            let s = spot_at(sketch, start)?;
            let e = spot_at(sketch, end)?;
            let round = circumcircle(Three { first: s, second: through, third: e })?;
            let turning = if (through - s).cross(e - through) > 0.0 {
                qymcad_doc::Turning::CounterClockwise
            } else {
                qymcad_doc::Turning::Clockwise
            };
            ArcAt { centre: round.centre, start: s, end: e, turning }
        }
        ArcBy::Tangent { from, at, end } => tangent_arc(sketch, from, at, end)?,
    };
    let radius = arc.start.distance(arc.centre);
    (radius > tol::SAME_POINT.mm && arc.start.distance(arc.end) > tol::SAME_POINT.mm).then_some(arc)
}

/// The arc leaving the end `at` of the curve `from` along its way, to `end`.
fn tangent_arc(
    sketch: &SketchRec,
    from: Id<qymcad_doc::EntityRec>,
    at: Id<SketchPointRec>,
    end: Point2,
) -> Option<ArcAt> {
    let entity = sketch.entities.get(from)?;
    let curve = sketch.curve(entity)?;
    let ends = ends_of(&entity.kind)?;
    let side = if ends.end == at {
        End::Finish
    } else if ends.start == at {
        End::Start
    } else {
        return None;
    };
    let on = curve.way_on(side)?;
    let start = sketch.point_at(at)?;
    let way = on.tangent(on.range().from)?.get();
    let chord = end - start;
    let normal = way.left();
    let across = chord.dot(normal);
    if across.abs() <= tol::SAME_POINT.mm {
        return None;
    }
    let s = chord.dot(chord) / (2.0 * across);
    let centre = start + normal * s;
    let turning = if s > 0.0 { qymcad_doc::Turning::CounterClockwise } else { qymcad_doc::Turning::Clockwise };
    Some(ArcAt { centre, start, end, turning })
}

/// The ellipse drawn `by`: its centre and its two semi-axes, the minor one square to the major one, as long as the
/// third point stands from the line of the major axis - wherever along that line it stands, past the ends of the axis
/// too; `None` when the point stands on that line and leaves no minor axis. Reported behaviour: after two points, the
/// pointer led along the line of the axis made no ellipse.
pub(super) fn ellipse_at(sketch: &SketchRec, by: EllipseBy) -> Option<EllipseArc2> {
    let centre = spot_at(sketch, by.centre)?;
    let major = by.major - centre;
    if major.length() <= tol::SAME_POINT.mm {
        return None;
    }
    let way = major.unit()?.get();
    let semi_minor = (by.through - centre).dot(way.left()).abs();
    (semi_minor > tol::SAME_POINT.mm).then_some(EllipseArc2 {
        centre,
        major,
        minor: way.left() * semi_minor,
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    })
}

/// The arc of an ellipse drawn `by`: the ellipse, run counter-clockwise from the eccentric angle of its start to that of
/// its end, by the rule the document reads its arcs by ([`EllipseArc2::between_ends`]): a start and an end on one
/// eccentric angle make the whole ellipse, never an arc of no length; `None` as for the ellipse.
pub(super) fn ellipse_arc_at(sketch: &SketchRec, by: EllipseArcBy) -> Option<EllipseArc2> {
    let ends = Ends2 { start: by.start, end: by.end };
    ellipse_at(sketch, by.ellipse)?.between_ends(ends, Winding::CounterClockwise)
}

/// The circle a regular polygon's corners stand on and the turn of its first corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PolygonRing {
    /// The centre.
    pub(super) middle: Point2,
    /// The radius of the circle of the corners.
    pub(super) radius: f64,
    /// The angle of the first corner from the centre, in radians.
    pub(super) first: f64,
}

/// One corner of a regular polygon: its place counted counter-clockwise from the first, and how many sides the polygon
/// has.
#[derive(Clone, Copy, Debug)]
pub(super) struct CornerAt {
    /// The corner, 0 for the first.
    pub(super) k: usize,
    /// The sides of the polygon.
    pub(super) sides: usize,
}

impl PolygonRing {
    /// Corner `at.k` of a regular polygon of `at.sides` on this ring, counted counter-clockwise from the first: the
    /// place the drawing lays it, so the sides laid and the ghost drawn before the click stand on the same corners.
    pub(super) fn corner(self, at: CornerAt) -> Point2 {
        let ring = RegularRing { middle: self.middle, radius: self.radius, first: self.first };
        ring.corner(RegularCorner { index: at.k, sides: at.sides })
    }
}

/// The circle of the corners of a polygon of `sides` drawn `by`: on the first click with its first corner at the
/// second (inscribed), or the middle of its first side there (circumscribed); by a side, the centre stands the
/// apothem `side / (2 tan(pi/n))` to the left of the way from the first end to the second, and the second end is the
/// first corner. `None` for a side of no length.
pub(super) fn polygon_ring(sketch: &SketchRec, by: &PolygonBy, sides: usize) -> Option<PolygonRing> {
    let first_place = spot_at(sketch, by.first)?;
    let reach = by.second.distance(first_place);
    let half = core::f64::consts::PI / real(sides);
    Some(match by.fit {
        PolygonFit::Inscribed => {
            PolygonRing { middle: first_place, radius: reach, first: (by.second - first_place).heading().to_radians() }
        }
        PolygonFit::Circumscribed => PolygonRing {
            middle: first_place,
            radius: reach / half.cos(),
            first: (by.second - first_place).heading().to_radians() - half,
        },
        PolygonFit::Edge => {
            let way = (by.second - first_place).unit()?.get();
            let middle = first_place.lerp(by.second, 0.5) + way.left() * (reach / (2.0 * half.tan()));
            PolygonRing {
                middle,
                radius: by.second.distance(middle),
                first: (by.second - middle).heading().to_radians(),
            }
        }
    })
}

/// A slot as it is drawn: the centres of its two end arcs and the half of its width square to the way between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SlotAt {
    /// The centre of the first end.
    pub(super) first: Point2,
    /// The centre of the second end.
    pub(super) second: Point2,
    /// Half the width, to the left of the way from the first centre to the second: the sides stand at `centre + up`
    /// and `centre - up`.
    pub(super) up: Vec2,
}

/// The slot drawn `by` at `width`; `None` when its two centres meet.
pub(super) fn slot_at(sketch: &SketchRec, by: &SlotBy, width: f64) -> Option<SlotAt> {
    let first = spot_at(sketch, by.first)?;
    let way = (by.second - first).unit()?.get();
    Some(SlotAt { first, second: by.second, up: way.left() * (width / 2.0) })
}

/// Whether a stored curve is a line between these two points, either way round.
pub(super) fn is_line_between(kind: &EntityKind, ends: LinePoints) -> bool {
    let LinePoints { start: first, end: second } = ends;
    match kind {
        EntityKind::Line(l) => (l.start == first && l.end == second) || (l.start == second && l.end == first),
        EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
            false
        }
    }
}
