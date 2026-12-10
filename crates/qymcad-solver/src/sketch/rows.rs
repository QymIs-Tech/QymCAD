//! THE ROWS OF THE CONSTRAINTS: the residual of every constraint kind and its exact derivatives, written together in
//! one function per kind so the two cannot disagree. Constraints on curves of any kind take their rows from
//! [`super::curve_rows`].
//!
//! The derivatives are analytic: computed by differences with an absolute step, a solve stalled at an error of about
//! 1e-5 on coordinates of hundreds of millimetres, and a 130 mm dimension came out as 129.99900. A test compares every
//! kind with a central difference.
//!
//! The values are products and sums taken one by one, never fused: `u x u` is then exactly nought. Fused, the cross
//! product of a line with itself left the rounding of one product, about 1e-13 on coordinates of a hundred
//! millimetres, and the freedom count read the constant row of two collinear lines sharing a point as a row of rank.
//!
//! THE SLOPES ARE LAID AS THE RELEASED SOLVER LAID THEM: each term of a derivative its own entry where the released rows
//! kept it apart (the distance from a line: across it and along it; an angle: by the cross and by the dot product), with
//! the same products and divisions, in the same order. A step sums the products of the entries of a row one by one into
//! the normal matrix, so a slope summed into one entry rounds apart from the two in the last bit - 1.1e-16 where the
//! released matrix held an exact nought - and the polish of a sketch with free motions, undamped, carried that to
//! 4.1e-4 mm on a frame of a drag of `samples/sketch_line_test.qcad` and 1.9e-3 mm on the first sketch of the
//! `QymBoxPc-Case` example. Laid the same, the frames of every example and sample come out bit for bit as released, but
//! a part past the dense step (`lm.rs`), whose sparse factor has an order of its own.

use super::plain::PlainProducts;
use qymcad_math::{Angle, Vec2};

use super::layout::Now;
use super::{ArcKeys, DistanceAxis, EllipseKeys, LineKeys, PointKey, Rim, RimSide, SolverConstraint, Touch, Turning};

/// The shortest length the slope of a distance divides by: two points at one place have no way between them.
const SHORTEST: f64 = 1e-12;

/// The shortest length of a line a row on it divides by: a line of no length, far below any drawable one (0.001 mm).
const SHORTEST_LINE: f64 = 1e-9;

/// The least `|cross|^2 + dot^2` of two arms an angle is read from: below it the arms have no length.
const NO_ARMS: f64 = 1e-18;

/// An axis distance whose two points stood closer than this along the axis at the start of the run is read signed
/// (`delta - d`), farther as `|delta| - d`. `|delta|` has no derivative at zero; signed, the row pulls the second point
/// to the positive side, deterministically. Away from zero the absolute value keeps both sides open, which a chain of
/// dimensions may need.
const AXIS_AT_ZERO: f64 = 1e-9;

/// The least semi-axis an ellipse row is scaled by.
const LEAST_SEMI_AXIS: f64 = 1e-6;

/// How a row changes with one unknown.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Slope {
    /// By the two coordinates of a point.
    Point { key: PointKey, by: Vec2 },
    /// By the radius of a centre.
    Radius { centre: PointKey, by: f64 },
    /// By one column of the unknowns (a row found by differences).
    Column { column: usize, by: f64 },
}

impl Slope {
    /// The slope of a row weighed by `weight`.
    pub(crate) fn times(self, weight: f64) -> Slope {
        match self {
            Slope::Point { key, by } => Slope::Point { key, by: Vec2 { x: by.x * weight, y: by.y * weight } },
            Slope::Radius { centre, by } => Slope::Radius { centre, by: by * weight },
            Slope::Column { column, by } => Slope::Column { column, by: by * weight },
        }
    }
}

/// One residual row and its slopes.
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) value: f64,
    pub(crate) slopes: Vec<Slope>,
}

impl Row {
    fn of(value: f64) -> Row {
        Row { value, slopes: Vec::new() }
    }

    fn point(mut self, key: PointKey, by: Vec2) -> Row {
        self.slopes.push(Slope::Point { key, by });
        self
    }

    fn radius(mut self, centre: PointKey, by: f64) -> Row {
        self.slopes.push(Slope::Radius { centre, by });
        self
    }
}

/// Whether the slopes are wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Want {
    /// The values alone: a trial step of the solve.
    Values,
    /// The values and the slopes.
    Slopes,
}

/// The unknowns now, and where the run started: an axis distance and an ellipse row read a fact of the start.
#[derive(Clone, Copy)]
pub(crate) struct Eval<'a> {
    pub(crate) now: Now<'a>,
    pub(crate) start: Now<'a>,
}

/// How many rows a constraint gives; the same at every point of a run.
pub(crate) fn row_count(constraint: &SolverConstraint) -> usize {
    match constraint {
        SolverConstraint::Coincident { .. }
        | SolverConstraint::Concentric { .. }
        | SolverConstraint::Collinear { .. }
        | SolverConstraint::Midpoint { .. }
        | SolverConstraint::Turned(_)
        | SolverConstraint::MidpointOnArc { .. }
        | SolverConstraint::Symmetric { .. }
        | SolverConstraint::Image { .. } => 2,
        SolverConstraint::Horizontal(_)
        | SolverConstraint::Vertical(_)
        | SolverConstraint::Orientation { .. }
        | SolverConstraint::Distance { .. }
        | SolverConstraint::EdgeDistance { .. }
        | SolverConstraint::Parallel { .. }
        | SolverConstraint::Perpendicular { .. }
        | SolverConstraint::EqualLength { .. }
        | SolverConstraint::Angle { .. }
        | SolverConstraint::AngleLines { .. }
        | SolverConstraint::TangentLine { .. }
        | SolverConstraint::TangentCircles { .. }
        | SolverConstraint::PointOnLine { .. }
        | SolverConstraint::DistanceToLine { .. }
        | SolverConstraint::Radius { .. }
        | SolverConstraint::EqualRadius { .. }
        | SolverConstraint::PointOnCircle { .. }
        | SolverConstraint::PointOnEllipse { .. }
        | SolverConstraint::PointOnCurve { .. }
        | SolverConstraint::TangentCurves { .. }
        | SolverConstraint::CurveDistance { .. }
        | SolverConstraint::ArcLength { .. } => 1,
    }
}

/// The rows of `constraint` at `at`, appended to `out`: always [`row_count`] of them. A constraint whose points cannot
/// be read gives rows of zero; the solve refuses such a constraint before it gets here.
pub(crate) fn rows(constraint: &SolverConstraint, at: &Eval<'_>, want: Want, out: &mut Vec<Row>) {
    match made(constraint, at, want) {
        Some(made) if made.len() == row_count(constraint) => out.extend(made),
        Some(_) | None => out.extend((0..row_count(constraint)).map(|_| Row::of(0.0))),
    }
}

/// The two things a constraint between two of a kind ties, in its order.
#[derive(Clone, Copy, Debug)]
struct Both<T> {
    first: T,
    second: T,
}

/// A symmetric pair of points (a line's two ends) and the axis they mirror about.
#[derive(Clone, Copy, Debug)]
struct Mirror {
    pair: LineKeys,
    axis: LineKeys,
}

/// The two arms of an angle, each from the vertex.
#[derive(Clone, Copy, Debug)]
struct Arms {
    u: Vec2,
    w: Vec2,
}

fn made(constraint: &SolverConstraint, at: &Eval<'_>, want: Want) -> Option<Vec<Row>> {
    let now = &at.now;
    match constraint {
        SolverConstraint::Coincident { first, second } | SolverConstraint::Concentric { first, second } => {
            coincident(now, Both { first: *first, second: *second })
        }
        SolverConstraint::Horizontal(line) => level(now, *line, Level::Height),
        SolverConstraint::Vertical(line) => level(now, *line, Level::Across),
        SolverConstraint::Orientation { side, angle } => {
            let (sin, cos) = (angle.sin(), angle.cos());
            let run = now.point(side.to)? - now.point(side.from)?;
            let by = Vec2 { x: sin, y: -cos };
            Some(vec![Row::of(run.x * sin - run.y * cos).point(side.to, by).point(side.from, -by)])
        }
        SolverConstraint::Distance { between, along, value } => distance(at, *between, *along, value.mm),
        SolverConstraint::EdgeDistance { first, second, value } => {
            edge_distance(now, Both { first: *first, second: *second }, value.mm)
        }
        SolverConstraint::Parallel { first, second } => parallel(now, Both { first: *first, second: *second }),
        SolverConstraint::Perpendicular { first, second } => {
            perpendicular(now, Both { first: *first, second: *second })
        }
        SolverConstraint::EqualLength { first, second } => equal_length(now, Both { first: *first, second: *second }),
        SolverConstraint::Collinear { first, second } => Some(vec![
            on_line(now, second.from, *first, Asked { signed: Signed::Kept, want })?,
            on_line(now, second.to, *first, Asked { signed: Signed::Kept, want })?,
        ]),
        SolverConstraint::Angle { vertex, first_arm, second_arm, value } => {
            let vertex_at = now.point(*vertex)?;
            let u = now.point(*first_arm)? - vertex_at;
            let w = now.point(*second_arm)? - vertex_at;
            let turn = turn_of(Arms { u, w });
            let (by_cross, by_dot) = (|v: f64| turn.by_cross * v, |v: f64| turn.by_dot * v);
            let row = Row::of(turn.angle - value.to_radians())
                .point(*first_arm, Vec2 { x: by_cross(w.y), y: by_cross(-w.x) })
                .point(*second_arm, Vec2 { x: by_cross(-u.y), y: by_cross(u.x) })
                .point(*vertex, Vec2 { x: by_cross(-w.y + u.y), y: by_cross(w.x - u.x) })
                .point(*first_arm, Vec2 { x: by_dot(w.x), y: by_dot(w.y) })
                .point(*second_arm, Vec2 { x: by_dot(u.x), y: by_dot(u.y) })
                .point(*vertex, Vec2 { x: by_dot(-w.x - u.x), y: by_dot(-w.y - u.y) });
            Some(vec![row])
        }
        SolverConstraint::AngleLines { first, second, value } => {
            let u = now.point(first.to)? - now.point(first.from)?;
            let w = now.point(second.to)? - now.point(second.from)?;
            let turn = turn_of(Arms { u, w });
            let (by_cross, by_dot) = (|v: f64| turn.by_cross * v, |v: f64| turn.by_dot * v);
            let row = Row::of(turn.angle - value.to_radians())
                .point(first.from, Vec2 { x: by_cross(-w.y), y: by_cross(w.x) })
                .point(first.to, Vec2 { x: by_cross(w.y), y: by_cross(-w.x) })
                .point(second.from, Vec2 { x: by_cross(u.y), y: by_cross(-u.x) })
                .point(second.to, Vec2 { x: by_cross(-u.y), y: by_cross(u.x) })
                .point(first.from, Vec2 { x: by_dot(-w.x), y: by_dot(-w.y) })
                .point(first.to, Vec2 { x: by_dot(w.x), y: by_dot(w.y) })
                .point(second.from, Vec2 { x: by_dot(-u.x), y: by_dot(-u.y) })
                .point(second.to, Vec2 { x: by_dot(u.x), y: by_dot(u.y) });
            Some(vec![row])
        }
        SolverConstraint::Midpoint { point, of } => midpoint(now, *point, *of),
        SolverConstraint::Turned(turning) => turned(now, *turning),
        SolverConstraint::MidpointOnArc { point, of } => midpoint_on_arc(now, *point, *of),
        SolverConstraint::TangentLine { line, centre } => {
            let row = on_line(now, *centre, *line, Asked { signed: Signed::Unsigned, want })?;
            let radius = now.radius(*centre)?;
            Some(vec![Row { value: row.value - radius, ..row }.radius(*centre, -1.0)])
        }
        SolverConstraint::TangentCircles { first, second, touch } => {
            tangent_circles(now, Both { first: *first, second: *second }, *touch)
        }
        SolverConstraint::Symmetric { pair, axis } => symmetric(now, Mirror { pair: *pair, axis: *axis }),
        SolverConstraint::Image { source, image, map } => {
            imaged(now, Imaging { source: *source, image: *image, map: *map })
        }
        SolverConstraint::PointOnLine { point, line } => {
            Some(vec![on_line(now, *point, *line, Asked { signed: Signed::Kept, want })?])
        }
        SolverConstraint::DistanceToLine { point, line, value } => {
            let row = on_line(now, *point, *line, Asked { signed: Signed::Kept, want })?;
            Some(vec![Row { value: row.value - value.mm, ..row }])
        }
        SolverConstraint::Radius { centre, value } => {
            Some(vec![Row::of(now.radius(*centre)? - value.mm).radius(*centre, 1.0)])
        }
        SolverConstraint::EqualRadius { first, second } => {
            let value = now.radius(*first)? - now.radius(*second)?;
            Some(vec![Row::of(value).radius(*first, 1.0).radius(*second, -1.0)])
        }
        SolverConstraint::PointOnCircle { point, centre } => {
            let apart = Apart::of(now.point(*point)? - now.point(*centre)?);
            let row = Row::of(apart.length - now.radius(*centre)?)
                .point(*point, apart.way)
                .point(*centre, -apart.way)
                .radius(*centre, -1.0);
            Some(vec![row])
        }
        SolverConstraint::PointOnEllipse { point, ellipse } => on_ellipse(at, *point, *ellipse),
        SolverConstraint::ArcLength { arc, value } => arc_length(now, *arc, value.mm),
        SolverConstraint::PointOnCurve { .. }
        | SolverConstraint::TangentCurves { .. }
        | SolverConstraint::CurveDistance { .. } => Some(vec![super::curve_rows::curve_row(constraint, at, want)]),
    }
}

/// The length, the root of the sum of the squares.
fn length(v: Vec2) -> f64 {
    (v.x * v.x + v.y * v.y).sqrt()
}

/// A displacement as its length and the way of it, the way divided by a length of at least [`SHORTEST`] (nought for no
/// length).
struct Apart {
    length: f64,
    way: Vec2,
}

impl Apart {
    fn of(v: Vec2) -> Apart {
        let length = length(v);
        let at_least = length.max(SHORTEST);
        Apart { length, way: Vec2 { x: v.x / at_least, y: v.y / at_least } }
    }
}

fn coincident(now: &Now<'_>, points: Both<PointKey>) -> Option<Vec<Row>> {
    let Both { first, second } = points;
    let gap = now.point(first)? - now.point(second)?;
    let x = Vec2 { x: 1.0, y: 0.0 };
    let y = Vec2 { x: 0.0, y: 1.0 };
    Some(vec![Row::of(gap.x).point(first, x).point(second, -x), Row::of(gap.y).point(first, y).point(second, -y)])
}

/// Which coordinate two points share.
#[derive(Clone, Copy)]
enum Level {
    /// The same `y`.
    Height,
    /// The same `x`.
    Across,
}

fn level(now: &Now<'_>, line: LineKeys, level: Level) -> Option<Vec<Row>> {
    let gap = now.point(line.from)? - now.point(line.to)?;
    let (value, by) = match level {
        Level::Height => (gap.y, Vec2 { x: 0.0, y: 1.0 }),
        Level::Across => (gap.x, Vec2 { x: 1.0, y: 0.0 }),
    };
    Some(vec![Row::of(value).point(line.from, by).point(line.to, -by)])
}

fn distance(at: &Eval<'_>, between: LineKeys, along: DistanceAxis, value: f64) -> Option<Vec<Row>> {
    let now = &at.now;
    let gap = now.point(between.from)? - now.point(between.to)?;
    let started = at.start.point(between.from)? - at.start.point(between.to)?;
    let (current, then, axis) = match along {
        DistanceAxis::Direct => {
            let apart = Apart::of(gap);
            return Some(vec![
                Row::of(apart.length - value).point(between.from, apart.way).point(between.to, -apart.way),
            ]);
        }
        DistanceAxis::AlongX => (gap.x, started.x, Vec2 { x: 1.0, y: 0.0 }),
        DistanceAxis::AlongY => (gap.y, started.y, Vec2 { x: 0.0, y: 1.0 }),
    };
    let (residual, sign) = if then.abs() > AXIS_AT_ZERO {
        let sign = if current < 0.0 { -1.0 } else { 1.0 };
        (current.abs() - value, sign)
    } else {
        (current - value, 1.0)
    };
    Some(vec![Row::of(residual).point(between.from, axis * sign).point(between.to, axis * -sign)])
}

/// The share of a radius an end of a tangent dimension adds: nothing at a centre, less at the near rim, more at the
/// far one.
fn rim_share(side: RimSide) -> f64 {
    match side {
        RimSide::Centre => 0.0,
        RimSide::Near => -1.0,
        RimSide::Far => 1.0,
    }
}

fn edge_distance(now: &Now<'_>, rims: Both<Rim>, value: f64) -> Option<Vec<Row>> {
    let Both { first, second } = rims;
    let apart = Apart::of(now.point(second.centre)? - now.point(first.centre)?);
    let radius_of = |rim: Rim| match rim.side {
        RimSide::Centre => Some(0.0),
        RimSide::Near | RimSide::Far => now.radius(rim.centre),
    };
    let (first_share, second_share) = (rim_share(first.side), rim_share(second.side));
    let offset = first_share * radius_of(first)? + second_share * radius_of(second)?;
    let mut row =
        Row::of(apart.length + offset - value).point(second.centre, apart.way).point(first.centre, -apart.way);
    for rim in [first, second] {
        match rim.side {
            RimSide::Centre => {}
            RimSide::Near | RimSide::Far => row = row.radius(rim.centre, rim_share(rim.side)),
        }
    }
    Some(vec![row])
}

fn parallel(now: &Now<'_>, lines: Both<LineKeys>) -> Option<Vec<Row>> {
    let Both { first, second } = lines;
    let u = now.point(first.to)? - now.point(first.from)?;
    let w = now.point(second.to)? - now.point(second.from)?;
    let by_u = -w.left();
    let by_w = u.left();
    let row = Row::of(u.plain_cross(w))
        .point(first.from, -by_u)
        .point(first.to, by_u)
        .point(second.from, -by_w)
        .point(second.to, by_w);
    Some(vec![row])
}

fn perpendicular(now: &Now<'_>, lines: Both<LineKeys>) -> Option<Vec<Row>> {
    let Both { first, second } = lines;
    let u = now.point(first.to)? - now.point(first.from)?;
    let w = now.point(second.to)? - now.point(second.from)?;
    let row =
        Row::of(u.plain_dot(w)).point(first.from, -w).point(first.to, w).point(second.from, -u).point(second.to, u);
    Some(vec![row])
}

fn equal_length(now: &Now<'_>, lines: Both<LineKeys>) -> Option<Vec<Row>> {
    let Both { first, second } = lines;
    let one = Apart::of(now.point(first.from)? - now.point(first.to)?);
    let other = Apart::of(now.point(second.from)? - now.point(second.to)?);
    let row = Row::of(one.length - other.length)
        .point(first.from, one.way)
        .point(first.to, -one.way)
        .point(second.from, -other.way)
        .point(second.to, other.way);
    Some(vec![row])
}

/// Whether a distance from a line keeps its side.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Signed {
    /// Positive to the left of the line.
    Kept,
    /// Its size alone.
    Unsigned,
}

/// The distance of `point` from the straight of `line`, the cross product divided by the length of the line: undivided,
/// the row was met by a line shrunk to nothing, and two lines made collinear came out with the first a point.
/// What a row on a line is asked for: its sign and whether its slopes are wanted.
#[derive(Clone, Copy)]
struct Asked {
    signed: Signed,
    want: Want,
}

fn on_line(now: &Now<'_>, point: PointKey, line: LineKeys, asked: Asked) -> Option<Row> {
    let Asked { signed, want } = asked;
    let start = now.point(line.from)?;
    let run = now.point(line.to)? - start;
    let off = now.point(point)? - start;
    let length = length(run).max(SHORTEST_LINE);
    let cross = run.plain_cross(off);
    let sign = match signed {
        Signed::Unsigned if cross < 0.0 => -1.0,
        Signed::Unsigned | Signed::Kept => 1.0,
    };
    let value = match signed {
        Signed::Kept => cross / length,
        Signed::Unsigned => (cross / length).abs(),
    };
    if want == Want::Values {
        // a trial step and a part that may hold already read the values alone: the slopes are not made for them
        return Some(Row::of(value));
    }
    let across = |v: f64| sign * v / length;
    let along = |v: f64| -sign * cross * v / (length * length);
    let row = Row::of(value)
        .point(point, Vec2 { x: across(-run.y), y: across(run.x) })
        .point(line.from, Vec2 { x: across(-off.y + run.y), y: across(-run.x + off.x) })
        .point(line.to, Vec2 { x: across(off.y), y: across(-off.x) })
        .point(line.from, Vec2 { x: along(-run.x / length), y: along(-run.y / length) })
        .point(line.to, Vec2 { x: along(run.x / length), y: along(run.y / length) });
    Some(row)
}

/// The turn between two arms `u` and `w`, `atan2(|u x w|, u . w)` in [0, pi], and its slopes by the cross and the dot
/// product of the arms. Its slope by the turn is one over the whole range: a cosine residual has none at 0 and 180 deg,
/// and a solve stopped at 177.3 deg when asked for 179.
struct Turn {
    angle: f64,
    by_cross: f64,
    by_dot: f64,
}

fn turn_of(arms: Arms) -> Turn {
    let Arms { u, w } = arms;
    let cross = u.plain_cross(w);
    let dot = u.plain_dot(w);
    let sign = if cross < 0.0 { -1.0 } else { 1.0 };
    let spread = (cross * cross + dot * dot).max(NO_ARMS);
    Turn { angle: cross.abs().atan2(dot), by_cross: sign * dot / spread, by_dot: -cross.abs() / spread }
}

fn midpoint(now: &Now<'_>, point: PointKey, of: LineKeys) -> Option<Vec<Row>> {
    let held = now.point(point)?;
    let (from, to) = (now.point(of.from)?, now.point(of.to)?);
    let along_x = Vec2 { x: 1.0, y: 0.0 };
    let along_y = Vec2 { x: 0.0, y: 1.0 };
    let half = -0.5;
    Some(vec![
        Row::of(held.x - f64::midpoint(from.x, to.x))
            .point(point, along_x)
            .point(of.from, along_x * half)
            .point(of.to, along_x * half),
        Row::of(held.y - f64::midpoint(from.y, to.y))
            .point(point, along_y)
            .point(of.from, along_y * half)
            .point(of.to, along_y * half),
    ])
}

/// The two rows of `to - centre = R(turn) (from - centre)`: linear, their slopes the constants of the turn.
fn turned(now: &Now<'_>, at: Turning) -> Option<Vec<Row>> {
    let Turning { centre, from, to, turn } = at;
    let c = now.point(centre)?;
    let d = now.point(from)? - c;
    let e = now.point(to)? - c;
    let (sin, cos) = turn.to_radians().sin_cos();
    Some(vec![
        Row::of(e.x - (cos * d.x - sin * d.y))
            .point(to, Vec2 { x: 1.0, y: 0.0 })
            .point(from, Vec2 { x: -cos, y: sin })
            .point(centre, Vec2 { x: cos - 1.0, y: -sin }),
        Row::of(e.y - (sin * d.x + cos * d.y))
            .point(to, Vec2 { x: 0.0, y: 1.0 })
            .point(from, Vec2 { x: -sin, y: -cos })
            .point(centre, Vec2 { x: sin, y: cos - 1.0 }),
    ])
}

/// A point and its image under a rigid map, as an image tie holds them.
#[derive(Clone, Copy)]
struct Imaging {
    /// The point mapped.
    source: PointKey,
    /// The point held at its image.
    image: PointKey,
    /// The map.
    map: qymcad_curve2::Map2,
}

/// A point held where a rigid map takes another: `image - map(source) = 0`, one row for each axis, the source moving
/// with the map's turned axes.
fn imaged(now: &Now<'_>, tie: Imaging) -> Option<Vec<Row>> {
    let Imaging { source, image, map } = tie;
    let at = now.point(image)?;
    let to = map.point(now.point(source)?);
    let along_x = Vec2 { x: 1.0, y: 0.0 };
    let along_y = Vec2 { x: 0.0, y: 1.0 };
    // how the image of the source moves as the source moves along x and along y
    let by_x = map.vector(along_x);
    let by_y = map.vector(along_y);
    Some(vec![
        Row::of(at.x - to.x).point(image, along_x).point(source, Vec2 { x: -by_x.x, y: -by_y.x }),
        Row::of(at.y - to.y).point(image, along_y).point(source, Vec2 { x: -by_x.y, y: -by_y.y }),
    ])
}

/// The middle of an arc: on its circle (`|q| = |u|`) and at equal angles from its two ends (`q . (u^ - w^) = 0`), `q`,
/// `u`, `w` the point and the ends as seen from the centre. Of the two places on the bisector the one the point stands
/// nearer is kept, as a solve keeps every side it starts on.
fn midpoint_on_arc(now: &Now<'_>, point: PointKey, of: ArcKeys) -> Option<Vec<Row>> {
    let centre = now.point(of.centre)?;
    let q = now.point(point)? - centre;
    let u = Apart::of(now.point(of.start)? - centre);
    let w = Apart::of(now.point(of.end)? - centre);
    let to_point = Apart::of(q);
    let on_circle = Row::of(to_point.length - u.length)
        .point(point, to_point.way)
        .point(of.start, -u.way)
        .point(of.centre, u.way - to_point.way);
    let across = u.way - w.way;
    let bend = |end: &Apart| {
        if end.length > SHORTEST { (q - end.way * q.plain_dot(end.way)) * (1.0 / end.length) } else { Vec2::ZERO }
    };
    let (by_start, by_end) = (bend(&u), bend(&w));
    let bisector = Row::of(q.plain_dot(across))
        .point(point, across)
        .point(of.start, by_start)
        .point(of.end, -by_end)
        .point(of.centre, by_end - by_start - across);
    Some(vec![on_circle, bisector])
}

fn tangent_circles(now: &Now<'_>, centres: Both<PointKey>, touch: Touch) -> Option<Vec<Row>> {
    let Both { first, second } = centres;
    let apart = Apart::of(now.point(second)? - now.point(first)?);
    let (r1, r2) = (now.radius(first)?, now.radius(second)?);
    let (target, by_first, by_second) = match touch {
        Touch::Outside => (r1 + r2, -1.0, -1.0),
        Touch::Inside => {
            let sign = if r1 - r2 < 0.0 { -1.0 } else { 1.0 };
            ((r1 - r2).abs(), -sign, sign)
        }
    };
    let row = Row::of(apart.length - target)
        .point(second, apart.way)
        .point(first, -apart.way)
        .radius(first, by_first)
        .radius(second, by_second);
    Some(vec![row])
}

/// Both rows divided by the length of the axis: the distance of the middle of the pair from the axis, and the run of
/// the pair along it. Times the length, both vanished on an axis of no length, and a solve met the symmetry by
/// shrinking its axis to a point.
fn symmetric(now: &Now<'_>, mirror: Mirror) -> Option<Vec<Row>> {
    let Mirror { pair, axis } = mirror;
    let (a, b) = (now.point(pair.from)?, now.point(pair.to)?);
    let (start, end) = (now.point(axis.from)?, now.point(axis.to)?);
    let d = end - start;
    let length = d.length().max(SHORTEST_LINE);
    let middle = Vec2 { x: f64::midpoint(a.x, b.x) - start.x, y: f64::midpoint(a.y, b.y) - start.y };
    let across = d.plain_cross(middle);
    let gap = b - a;
    let run = gap.plain_dot(d);
    let cube = length * length * length;
    // r = f / L, so dr = df / L - f d.dd / L^3, the axis's own ends carrying the second term
    let along = |f: f64| Vec2 { x: f * d.x / cube, y: f * d.y / cube };
    let lean = along(across);
    let half_left = Vec2 { x: -d.y * 0.5 / length, y: d.x * 0.5 / length };
    let first = Row::of(across / length)
        .point(pair.from, half_left)
        .point(pair.to, half_left)
        .point(axis.from, Vec2 { x: (-middle.y + d.y) / length + lean.x, y: (middle.x - d.x) / length + lean.y })
        .point(axis.to, Vec2 { x: middle.y / length - lean.x, y: -middle.x / length - lean.y });
    let pull = along(run);
    let second = Row::of(run / length)
        .point(pair.from, Vec2 { x: -d.x / length, y: -d.y / length })
        .point(pair.to, Vec2 { x: d.x / length, y: d.y / length })
        .point(axis.from, Vec2 { x: -gap.x / length + pull.x, y: -gap.y / length + pull.y })
        .point(axis.to, Vec2 { x: gap.x / length - pull.x, y: gap.y / length - pull.y });
    Some(vec![first, second])
}

/// The point on the ellipse: in the frame of its semi-axes `A` and `B` the squared shares sum to one, scaled to
/// millimetres by half the geometric mean of the semi-axes at the start of the run, so the scale of the row does not
/// move within a run.
fn on_ellipse(at: &Eval<'_>, point: PointKey, ellipse: EllipseKeys) -> Option<Vec<Row>> {
    let now = &at.now;
    let centre = now.point(ellipse.centre)?;
    let d = now.point(point)? - centre;
    let major = now.point(ellipse.major)? - centre;
    let minor = now.point(ellipse.minor)? - centre;
    let a2 = major.plain_dot(major).max(NO_ARMS);
    let b2 = minor.plain_dot(minor).max(NO_ARMS);
    let s = d.plain_dot(major) / a2;
    let t = d.plain_dot(minor) / b2;
    let start_centre = at.start.point(ellipse.centre)?;
    let start_major = at.start.point(ellipse.major)? - start_centre;
    let start_minor = at.start.point(ellipse.minor)? - start_centre;
    let scale = (start_major.length() * start_minor.length()).sqrt().max(LEAST_SEMI_AXIS) * 0.5;
    let by_point = Vec2 {
        x: 2.0 * scale * (s * major.x / a2 + t * minor.x / b2),
        y: 2.0 * scale * (s * major.y / a2 + t * minor.y / b2),
    };
    let by_major = Vec2 {
        x: 2.0 * scale * s * (d.x - 2.0 * s * major.x) / a2,
        y: 2.0 * scale * s * (d.y - 2.0 * s * major.y) / a2,
    };
    let by_minor = Vec2 {
        x: 2.0 * scale * t * (d.x - 2.0 * t * minor.x) / b2,
        y: 2.0 * scale * t * (d.y - 2.0 * t * minor.y) / b2,
    };
    let by_centre = Vec2 { x: -(by_point.x + by_major.x + by_minor.x), y: -(by_point.y + by_major.y + by_minor.y) };
    let row = Row::of(scale * (s * s + t * t - 1.0))
        .point(point, by_point)
        .point(ellipse.major, by_major)
        .point(ellipse.minor, by_minor)
        .point(ellipse.centre, by_centre);
    Some(vec![row])
}

/// Arc length = radius x swept angle, the radius to the start, the angle swept from start to end the arc's way.
fn arc_length(now: &Now<'_>, arc: ArcKeys, value: f64) -> Option<Vec<Row>> {
    let centre = now.point(arc.centre)?;
    let to_start = now.point(arc.start)? - centre;
    let to_end = now.point(arc.end)? - centre;
    let radius = length(to_start);
    let start_angle = to_start.heading().to_radians();
    let end_angle = to_end.heading().to_radians();
    let run = qymcad_curve2::ArcRun { from: Angle::radians(start_angle), to: Angle::radians(end_angle) };
    let signed = qymcad_curve2::Sweep::between(run, arc.winding).radians();
    let (sweep, way) = (signed.abs(), signed.signum());
    let start2 = to_start.plain_dot(to_start).max(NO_ARMS);
    let end2 = to_end.plain_dot(to_end).max(NO_ARMS);
    let turn_start = Vec2 { x: -to_start.y / start2, y: to_start.x / start2 };
    let turn_end = Vec2 { x: -to_end.y / end2, y: to_end.x / end2 };
    let at_least = radius.max(SHORTEST);
    let by_start = Vec2 {
        x: sweep * to_start.x / at_least + at_least * (-way) * turn_start.x,
        y: sweep * to_start.y / at_least + at_least * (-way) * turn_start.y,
    };
    let by_end = Vec2 { x: at_least * way * turn_end.x, y: at_least * way * turn_end.y };
    let by_centre = Vec2 {
        x: -sweep * to_start.x / at_least + at_least * (way * turn_start.x - way * turn_end.x),
        y: -sweep * to_start.y / at_least + at_least * (way * turn_start.y - way * turn_end.y),
    };
    let row =
        Row::of(radius * sweep - value).point(arc.start, by_start).point(arc.end, by_end).point(arc.centre, by_centre);
    Some(vec![row])
}
