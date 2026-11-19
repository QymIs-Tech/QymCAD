//! THE ONE VARIABLE LAYOUT of a sketch solve: where each point and each radius of a part stands among the unknowns,
//! and the reading of points and radii at a vector of unknowns. The solve, the freedom count and the conflicts all
//! read through it, so they cannot lay the unknowns out differently.
//!
//! A fixed point has no column: it reads its own coordinates, and a derivative by it is dropped. A free point takes
//! two columns, `x` then `y`; the radii follow the points.

use std::collections::BTreeMap;

use qymcad_math::Point2;

use super::{CurveVar, EllipseSpan, Fixedness, PointKey, PointVar, RadiusVar, RimSide, SolverConstraint, SplineVar};

/// Where a point stands among the unknowns.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// Its `x` is the unknown at `column`, its `y` the next one.
    Free { column: usize },
    /// It is no unknown and stands here.
    Fixed { at: Point2 },
}

/// The two columns of a free point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Columns {
    /// The column of its `x`.
    pub(crate) x: usize,
    /// The column of its `y`.
    pub(crate) y: usize,
}

/// The unknowns of a part: the columns of its points and radii.
#[derive(Clone, Debug)]
pub(crate) struct Layout {
    places: BTreeMap<PointKey, Place>,
    radii: BTreeMap<PointKey, usize>,
    unknowns: usize,
}

/// A layout and the unknowns where the part stands.
pub(crate) struct LaidOut {
    pub(crate) layout: Layout,
    pub(crate) start: Vec<f64>,
}

impl Layout {
    /// The layout of `points` and `radii`, both free of repeated keys, and the vector of unknowns where they stand.
    pub(crate) fn of(points: &[PointVar], radii: &[RadiusVar]) -> LaidOut {
        let mut places = BTreeMap::new();
        let mut start = Vec::with_capacity(points.len() * 2 + radii.len());
        for point in points {
            let place = match point.fixed {
                Fixedness::Fixed => Place::Fixed { at: point.at },
                Fixedness::Free => {
                    let column = start.len();
                    start.push(point.at.x);
                    start.push(point.at.y);
                    Place::Free { column }
                }
            };
            places.insert(point.key, place);
        }
        let mut columns = BTreeMap::new();
        for radius in radii {
            columns.insert(radius.centre, start.len());
            start.push(radius.value.mm);
        }
        let unknowns = start.len();
        LaidOut { layout: Layout { places, radii: columns, unknowns }, start }
    }

    /// The number of unknowns.
    pub(crate) fn unknowns(&self) -> usize {
        self.unknowns
    }

    /// Whether the part has the point.
    pub(crate) fn has(&self, key: PointKey) -> bool {
        self.places.contains_key(&key)
    }

    /// Whether the part has a radius for the centre.
    pub(crate) fn has_radius(&self, centre: PointKey) -> bool {
        self.radii.contains_key(&centre)
    }

    /// The columns of a free point; `None` for a fixed one or one the part does not have.
    pub(crate) fn columns(&self, key: PointKey) -> Option<Columns> {
        match self.places.get(&key)? {
            Place::Free { column } => Some(Columns { x: *column, y: column + 1 }),
            Place::Fixed { .. } => None,
        }
    }

    /// The sum of the squares of the coordinates of the fixed points: what a fixed point adds to the length of the
    /// point a run stands at.
    pub(crate) fn fixed_squares(&self) -> f64 {
        self.places
            .values()
            .map(|place| match place {
                Place::Fixed { at } => at.x * at.x + at.y * at.y,
                Place::Free { .. } => 0.0,
            })
            .sum()
    }

    /// The columns of every radius of the part.
    pub(crate) fn radius_columns(&self) -> impl Iterator<Item = usize> + '_ {
        self.radii.values().copied()
    }

    /// The column of the radius of a centre.
    pub(crate) fn radius_column(&self, centre: PointKey) -> Option<usize> {
        self.radii.get(&centre).copied()
    }

    /// The column of each coordinate of the point as the unknowns list it, `x` first: what a point carries into the
    /// freedom of the points.
    pub(crate) fn column_list(&self, key: PointKey) -> Vec<usize> {
        self.columns(key).map(|c| vec![c.x, c.y]).unwrap_or_default()
    }
}

/// The points and radii of a part at a vector of unknowns.
#[derive(Clone, Copy)]
pub(crate) struct Now<'a> {
    pub(crate) layout: &'a Layout,
    pub(crate) x: &'a [f64],
}

impl Now<'_> {
    /// Where the point stands.
    pub(crate) fn point(&self, key: PointKey) -> Option<Point2> {
        match self.layout.places.get(&key)? {
            Place::Free { column } => Some(Point2 { x: *self.x.get(*column)?, y: *self.x.get(column + 1)? }),
            Place::Fixed { at } => Some(*at),
        }
    }

    /// The radius of the circle of a centre.
    pub(crate) fn radius(&self, centre: PointKey) -> Option<f64> {
        self.x.get(self.layout.radius_column(centre)?).copied()
    }
}

/// Why a constraint cannot be read in a part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unreadable {
    /// It names a point the part does not have.
    Point(PointKey),
    /// It needs the radius of a centre that has none.
    Radius(PointKey),
    /// It names a spline of fewer than two nodes.
    Spline,
}

/// Whether the constraint can be read at all: its points there, the radii it needs there. A constraint that cannot
/// is refused, never read as a row that holds nothing: a point on a circle whose centre has no radius would read
/// "distance less the same distance" and look held while holding nothing.
pub(crate) fn readable(constraint: &SolverConstraint, layout: &Layout) -> Result<(), Unreadable> {
    if let Some(point) = points_of(constraint).into_iter().find(|p| !layout.has(*p)) {
        return Err(Unreadable::Point(point));
    }
    if let Some(centre) = radii_needed(constraint).into_iter().find(|c| !layout.has_radius(*c)) {
        return Err(Unreadable::Radius(centre));
    }
    if splines_of(constraint).iter().any(|spline| spline.nodes.len() < 2) {
        return Err(Unreadable::Spline);
    }
    Ok(())
}

/// Every point a constraint names, the points of its curves included.
pub(crate) fn points_of(constraint: &SolverConstraint) -> Vec<PointKey> {
    match constraint {
        SolverConstraint::Coincident { first, second }
        | SolverConstraint::TangentCircles { first, second, .. }
        | SolverConstraint::EqualRadius { first, second }
        | SolverConstraint::Concentric { first, second } => vec![*first, *second],
        SolverConstraint::PointOnCircle { point, centre } => vec![*point, *centre],
        SolverConstraint::Horizontal(line) | SolverConstraint::Vertical(line) => vec![line.from, line.to],
        SolverConstraint::Orientation { side, .. } => vec![side.from, side.to],
        SolverConstraint::Distance { between, .. } => vec![between.from, between.to],
        SolverConstraint::EdgeDistance { first, second, .. } => vec![first.centre, second.centre],
        SolverConstraint::Parallel { first, second }
        | SolverConstraint::Perpendicular { first, second }
        | SolverConstraint::EqualLength { first, second }
        | SolverConstraint::Collinear { first, second }
        | SolverConstraint::AngleLines { first, second, .. } => vec![first.from, first.to, second.from, second.to],
        SolverConstraint::Symmetric { pair, axis } => vec![pair.from, pair.to, axis.from, axis.to],
        SolverConstraint::Image { source, image, .. } => vec![*source, *image],
        SolverConstraint::Angle { vertex, first_arm, second_arm, .. } => vec![*first_arm, *vertex, *second_arm],
        SolverConstraint::Midpoint { point, of } => vec![*point, of.from, of.to],
        SolverConstraint::MidpointOnArc { point, of } => vec![*point, of.centre, of.start, of.end],
        SolverConstraint::TangentLine { line, centre } => vec![line.from, line.to, *centre],
        SolverConstraint::PointOnLine { point, line } | SolverConstraint::DistanceToLine { point, line, .. } => {
            vec![*point, line.from, line.to]
        }
        SolverConstraint::Radius { centre, .. } => vec![*centre],
        SolverConstraint::PointOnEllipse { point, ellipse } => {
            vec![*point, ellipse.centre, ellipse.major, ellipse.minor]
        }
        SolverConstraint::PointOnCurve { point, curve } => {
            let mut all = vec![*point];
            all.extend(curve_points(curve));
            all
        }
        SolverConstraint::TangentCurves { first, second, at_end, .. } => {
            let mut all = curve_points(first);
            all.extend(curve_points(second));
            all.extend(at_end.iter().copied());
            all
        }
        SolverConstraint::CurveDistance { from, to, .. } => {
            let mut all = curve_points(from);
            all.extend(curve_points(to));
            all
        }
        SolverConstraint::ArcLength { arc, .. } => vec![arc.centre, arc.start, arc.end],
    }
}

/// The points a curve stands on.
pub(crate) fn curve_points(curve: &CurveVar) -> Vec<PointKey> {
    match curve {
        CurveVar::Point { point } => vec![*point],
        CurveVar::Line(line) => vec![line.from, line.to],
        CurveVar::Circle { centre } => vec![*centre],
        CurveVar::Arc(arc) => vec![arc.centre, arc.start, arc.end],
        CurveVar::Ellipse { ellipse, span } => {
            let mut all = vec![ellipse.centre, ellipse.major, ellipse.minor];
            all.extend(span.iter().flat_map(|s: &EllipseSpan| [s.from, s.to]));
            all
        }
        CurveVar::Spline(spline) => spline.nodes.clone(),
    }
}

/// The centres whose radius a constraint reads.
pub(crate) fn radii_needed(constraint: &SolverConstraint) -> Vec<PointKey> {
    let rim = |centre: PointKey, side: RimSide| match side {
        RimSide::Centre => None,
        RimSide::Near | RimSide::Far => Some(centre),
    };
    match constraint {
        SolverConstraint::EdgeDistance { first, second, .. } => {
            rim(first.centre, first.side).into_iter().chain(rim(second.centre, second.side)).collect()
        }
        SolverConstraint::TangentLine { centre, .. }
        | SolverConstraint::Radius { centre, .. }
        | SolverConstraint::PointOnCircle { centre, .. } => vec![*centre],
        SolverConstraint::TangentCircles { first, second, .. } | SolverConstraint::EqualRadius { first, second } => {
            vec![*first, *second]
        }
        SolverConstraint::PointOnCurve { curve, .. } => curve_radius(curve).into_iter().collect(),
        SolverConstraint::TangentCurves { first, second, .. } => {
            curve_radius(first).into_iter().chain(curve_radius(second)).collect()
        }
        SolverConstraint::CurveDistance { from, to, .. } => {
            curve_radius(from).into_iter().chain(curve_radius(to)).collect()
        }
        SolverConstraint::Coincident { .. }
        | SolverConstraint::Horizontal(_)
        | SolverConstraint::Vertical(_)
        | SolverConstraint::Orientation { .. }
        | SolverConstraint::Distance { .. }
        | SolverConstraint::Parallel { .. }
        | SolverConstraint::Perpendicular { .. }
        | SolverConstraint::EqualLength { .. }
        | SolverConstraint::Collinear { .. }
        | SolverConstraint::Angle { .. }
        | SolverConstraint::AngleLines { .. }
        | SolverConstraint::Midpoint { .. }
        | SolverConstraint::MidpointOnArc { .. }
        | SolverConstraint::Symmetric { .. }
        | SolverConstraint::Image { .. }
        | SolverConstraint::PointOnLine { .. }
        | SolverConstraint::DistanceToLine { .. }
        | SolverConstraint::Concentric { .. }
        | SolverConstraint::PointOnEllipse { .. }
        | SolverConstraint::ArcLength { .. } => Vec::new(),
    }
}

/// The centre whose radius a whole circle reads. An arc reads its radius when its centre has one, and the distance
/// to its start when not, so it needs none.
fn curve_radius(curve: &CurveVar) -> Option<PointKey> {
    match curve {
        CurveVar::Circle { centre } => Some(*centre),
        CurveVar::Point { .. }
        | CurveVar::Line(_)
        | CurveVar::Arc(_)
        | CurveVar::Ellipse { .. }
        | CurveVar::Spline(_) => None,
    }
}

/// The splines a constraint names.
fn splines_of(constraint: &SolverConstraint) -> Vec<&SplineVar> {
    fn spline(curve: &CurveVar) -> Option<&SplineVar> {
        match curve {
            CurveVar::Spline(s) => Some(s),
            CurveVar::Point { .. }
            | CurveVar::Line(_)
            | CurveVar::Circle { .. }
            | CurveVar::Arc(_)
            | CurveVar::Ellipse { .. } => None,
        }
    }
    curves_of(constraint).into_iter().filter_map(spline).collect()
}

/// The curves a constraint names.
pub(crate) fn curves_of(constraint: &SolverConstraint) -> Vec<&CurveVar> {
    match constraint {
        SolverConstraint::PointOnCurve { curve, .. } => vec![curve],
        SolverConstraint::TangentCurves { first, second, .. } => vec![first, second],
        SolverConstraint::CurveDistance { from, to, .. } => vec![from, to],
        SolverConstraint::Coincident { .. }
        | SolverConstraint::Horizontal(_)
        | SolverConstraint::Vertical(_)
        | SolverConstraint::Orientation { .. }
        | SolverConstraint::Distance { .. }
        | SolverConstraint::EdgeDistance { .. }
        | SolverConstraint::Parallel { .. }
        | SolverConstraint::Perpendicular { .. }
        | SolverConstraint::EqualLength { .. }
        | SolverConstraint::Collinear { .. }
        | SolverConstraint::Angle { .. }
        | SolverConstraint::AngleLines { .. }
        | SolverConstraint::Midpoint { .. }
        | SolverConstraint::MidpointOnArc { .. }
        | SolverConstraint::TangentLine { .. }
        | SolverConstraint::TangentCircles { .. }
        | SolverConstraint::Symmetric { .. }
        | SolverConstraint::Image { .. }
        | SolverConstraint::PointOnLine { .. }
        | SolverConstraint::DistanceToLine { .. }
        | SolverConstraint::Radius { .. }
        | SolverConstraint::EqualRadius { .. }
        | SolverConstraint::PointOnCircle { .. }
        | SolverConstraint::Concentric { .. }
        | SolverConstraint::PointOnEllipse { .. }
        | SolverConstraint::ArcLength { .. } => Vec::new(),
    }
}
