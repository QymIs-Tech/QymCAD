//! THE LEAST SQUARES OF ONE RUN over a part: the rows of its constraints, and the soft rows that choose among the
//! solutions - a pull towards where the run started, the arms of angle dimensions held at their lengths, circle sizes
//! held where they stood, and the pull of the pointer - handed to [`qymcad_math::lm::minimise`] as a [`Residuals`].

use super::plain::PlainDistance;
use qymcad_math::linalg::{Entry, SparseRows};
use qymcad_math::lm::{Residuals, Stride};
use qymcad_math::{Point2, Vec2};

use super::layout::{Columns, Layout, Now};
use super::rows::{Eval, Row, Slope, Want, row_count, rows};
use super::{PointKey, SizeHold, SolverConstraint};

/// The weight of the pointer. Below the weight of the constraints, not above it: at 5.0 the pointer outranked any
/// dimension fivefold, and a fully constrained 40 x 25 rectangle stretched some fifty millimetres after the pointer
/// before snapping back on release. Along a free direction nothing competes with the pointer and the point reaches it
/// at any weight; along a held one a constraint gives way by `w^2 / (1 + w^2)` of the drag. Measured, weight against
/// the time of a frame and the drift of a constrained sketch:
///
/// ```text
///     weight   frame     drift
///     5.0      101 ms    51.9 mm
///     1.0       81 ms    33.5 mm
///     0.3       35 ms     7.7 mm
///     0.1       94 ms     1.0 mm
///     0.05      55 ms   < 0.5 mm   <- chosen
///     0.02     191 ms   < 0.5 mm
/// ```
const DRAG_WEIGHT: f64 = 0.05;

/// The shortest arm the slope of its hold divides by.
const SHORTEST_ARM: f64 = 1e-12;

/// The weight that holds the arms of angle dimensions at their lengths. An angle row only turns an arm; left free in
/// length, the solve projected the end onto the ray and the length was lost. Above the pull towards the start, so a
/// turn is chosen over a stretch, and far below a distance dimension, which still wins.
const ARM_WEIGHT: f64 = 0.1;

/// How many times the pull towards the start a circle size is held by. With one weight for all, a circle tangent to
/// two sides that each moved 1 mm towards it took the cheapest step - the radius 2/3 mm smaller, the centre 1/3 mm
/// over - and ten such moves left a circle of 5.5 at 2, outside the outline it was tied to.
const HELD_SIZE: f64 = 30.0;

/// Whether the soft holds of a run are on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    /// The arms of angle dimensions and the circle sizes are held.
    Kept,
    /// Nothing but the pull towards the start.
    Released,
}

/// The pulls of a run towards where it started and its first damping.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pull {
    /// The weight of the pull of every unknown towards the start.
    pub(crate) towards_start: f64,
    /// The damping of the first step.
    pub(crate) damping: f64,
    /// Whether arms and sizes are held.
    pub(crate) holds: Holds,
}

impl Pull {
    /// The first stage: the solution nearest to how the sketch stands. Without the pull the free motions drift - a
    /// polygon turns about its centre - and a contradictory sketch has no single compromise. At this weight the pull
    /// distorts a dimension by about 1e-6 of the displacement, which the polish takes back.
    pub(crate) const SETTLE: Pull = Pull { towards_start: 1e-3, damping: 1e-3, holds: Holds::Kept };
    /// The first stage again without the holds, where they fought a dimension: a chamfer whose angle went from 30 to
    /// 45 deg must lengthen its cut from 5.77 to 7.07, and stopped at a residual of 0.057 with its arms held.
    pub(crate) const RELEASED: Pull = Pull { towards_start: 1e-3, damping: 1e-3, holds: Holds::Released };
    /// The polish of a solved sketch to the last bits: it starts on a solution, so no turn is left to choose, and an arm
    /// held 1e-6 off its solved length kept a residual of 1.9e-6.
    pub(crate) const POLISH: Pull = Pull { towards_start: 1e-9, damping: 0.0, holds: Holds::Released };
}

/// A point the pointer leads, and its columns.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DragAt {
    pub(crate) point: PointKey,
    pub(crate) columns: Columns,
    pub(crate) to: Point2,
}

/// What every run of a part shares.
pub(crate) struct PartCtx<'p> {
    pub(crate) layout: &'p Layout,
    /// The constraints that hold geometry (no reference dimension).
    pub(crate) constraints: Vec<&'p SolverConstraint>,
    pub(crate) drag: Option<DragAt>,
    pub(crate) sizes: SizeHold,
}

/// An arm of an angle dimension held at the length it had at the start.
struct Arm {
    from: PointKey,
    to: PointKey,
    length: f64,
}

/// One run: the part, where the run started and its pulls.
pub(crate) struct System<'s> {
    ctx: &'s PartCtx<'s>,
    start: &'s [f64],
    arms: Vec<Arm>,
    weights: Vec<f64>,
    constraint_rows: usize,
}

impl<'s> System<'s> {
    pub(crate) fn new(ctx: &'s PartCtx<'s>, start: &'s [f64], pull: Pull) -> System<'s> {
        let now = Now { layout: ctx.layout, x: start };
        let arms = match pull.holds {
            Holds::Kept => arms_of(ctx, &now),
            Holds::Released => Vec::new(),
        };
        let mut weights = vec![pull.towards_start; ctx.layout.unknowns()];
        if pull.holds == Holds::Kept && ctx.sizes == SizeHold::Held {
            for centre in held_sizes(ctx) {
                if let Some(slot) = ctx.layout.radius_column(centre).and_then(|c| weights.get_mut(c)) {
                    *slot = HELD_SIZE * pull.towards_start;
                }
            }
        }
        let constraint_rows = ctx.constraints.iter().map(|c| row_count(c)).sum::<usize>();
        System { ctx, start, arms, weights, constraint_rows }
    }

    fn eval<'a>(&'a self, at: &'a [f64]) -> Eval<'a> {
        Eval { now: Now { layout: self.ctx.layout, x: at }, start: Now { layout: self.ctx.layout, x: self.start } }
    }
}

/// The arms of the angle dimensions of a part, but those whose length a distance dimension already holds.
fn arms_of(ctx: &PartCtx<'_>, now: &Now<'_>) -> Vec<Arm> {
    let dimensioned = |one: PointKey, other: PointKey| {
        ctx.constraints.iter().any(|c| {
            if let SolverConstraint::Distance { between, .. } = c {
                (between.from == one && between.to == other) || (between.from == other && between.to == one)
            } else {
                false
            }
        })
    };
    let arm = |from: PointKey, to: PointKey| -> Option<Arm> {
        if dimensioned(from, to) {
            return None;
        }
        Some(Arm { from, to, length: now.point(from)?.plain_distance(now.point(to)?) })
    };
    let mut out = Vec::new();
    for constraint in &ctx.constraints {
        if let SolverConstraint::Angle { vertex, first_arm, second_arm, .. } = constraint {
            out.extend(arm(*vertex, *first_arm));
            out.extend(arm(*vertex, *second_arm));
        } else if let SolverConstraint::AngleLines { first, second, .. } = constraint {
            out.extend(arm(first.from, first.to));
            out.extend(arm(second.from, second.to));
        }
    }
    out
}

/// The centres whose size is held: every circle but the one the pointer drags, by its centre or by a point on it - a
/// rim dragged must still resize it.
fn held_sizes(ctx: &PartCtx<'_>) -> Vec<PointKey> {
    let dragged = ctx.drag.map(|d| d.point);
    let resized = |centre: PointKey| {
        dragged.is_some_and(|point| {
            point == centre
                || ctx.constraints.iter().any(|c| {
                    matches!(c, SolverConstraint::PointOnCircle { point: p, centre: o } if *p == point && *o == centre)
                })
        })
    };
    let mut out = Vec::new();
    for constraint in &ctx.constraints {
        for centre in super::layout::radii_needed(constraint) {
            if !resized(centre) && !out.contains(&centre) {
                out.push(centre);
            }
        }
    }
    out
}

impl Residuals for System<'_> {
    fn unknowns(&self) -> usize {
        self.ctx.layout.unknowns()
    }

    fn rows(&self) -> usize {
        self.constraint_rows + self.weights.len() + self.arms.len() + self.ctx.drag.map_or(0, |_| 2)
    }

    fn residuals(&self, at: &[f64], out: &mut [f64]) {
        let eval = self.eval(at);
        let mut made: Vec<Row> = Vec::with_capacity(self.constraint_rows);
        for constraint in &self.ctx.constraints {
            rows(constraint, &eval, Want::Values, &mut made);
        }
        let mut values: Vec<f64> = made.iter().map(|r| r.value).collect();
        for (k, weight) in self.weights.iter().enumerate() {
            let (now, then) = (at.get(k).copied().unwrap_or(0.0), self.start.get(k).copied().unwrap_or(0.0));
            values.push(weight * (now - then));
        }
        for arm in &self.arms {
            let length = match (eval.now.point(arm.from), eval.now.point(arm.to)) {
                (Some(a), Some(b)) => a.plain_distance(b),
                (None, _) | (_, None) => arm.length,
            };
            values.push(ARM_WEIGHT * (length - arm.length));
        }
        if let Some(drag) = self.ctx.drag {
            let x = at.get(drag.columns.x).copied().unwrap_or(drag.to.x);
            let y = at.get(drag.columns.y).copied().unwrap_or(drag.to.y);
            values.push(DRAG_WEIGHT * (x - drag.to.x));
            values.push(DRAG_WEIGHT * (y - drag.to.y));
        }
        for (slot, value) in out.iter_mut().zip(values) {
            *slot = value;
        }
    }

    fn jacobian(&self, at: &[f64], out: &mut SparseRows) {
        let eval = self.eval(at);
        let mut made: Vec<Row> = Vec::with_capacity(self.constraint_rows);
        for constraint in &self.ctx.constraints {
            rows(constraint, &eval, Want::Slopes, &mut made);
        }
        for (row, made_row) in made.iter().enumerate() {
            place(row, &made_row.slopes, self.ctx.layout, out);
        }
        let mut row = made.len();
        for (column, weight) in self.weights.iter().enumerate() {
            out.push(Entry { row, column, value: *weight });
            row += 1;
        }
        for arm in &self.arms {
            if let (Some(a), Some(b)) = (eval.now.point(arm.from), eval.now.point(arm.to)) {
                let gap = a - b;
                let length = a.plain_distance(b).max(SHORTEST_ARM);
                let way = Vec2 { x: ARM_WEIGHT * gap.x / length, y: ARM_WEIGHT * gap.y / length };
                let slopes = [Slope::Point { key: arm.from, by: way }, Slope::Point { key: arm.to, by: -way }];
                place(row, &slopes, self.ctx.layout, out);
            }
            row += 1;
        }
        if let Some(drag) = self.ctx.drag {
            out.push(Entry { row, column: drag.columns.x, value: DRAG_WEIGHT });
            out.push(Entry { row: row + 1, column: drag.columns.y, value: DRAG_WEIGHT });
        }
    }

    fn advance(&self, stride: Stride<'_>, out: &mut [f64]) {
        let Stride { from: at, by: step } = stride;
        for (slot, (value, change)) in out.iter_mut().zip(at.iter().zip(step)) {
            *slot = value + change;
        }
    }
}

/// The slopes of one row put into the columns of the layout; the slopes by a fixed point are dropped.
pub(crate) fn place(row: usize, slopes: &[Slope], layout: &Layout, out: &mut SparseRows) {
    for slope in slopes {
        match *slope {
            Slope::Point { key, by } => {
                if let Some(columns) = layout.columns(key) {
                    out.push(Entry { row, column: columns.x, value: by.x });
                    out.push(Entry { row, column: columns.y, value: by.y });
                }
            }
            Slope::Radius { centre, by } => {
                if let Some(column) = layout.radius_column(centre) {
                    out.push(Entry { row, column, value: by });
                }
            }
            Slope::Column { column, by } => out.push(Entry { row, column, value: by }),
        }
    }
}

/// Where [`constraint_values`] reads a part: the point `at`, the run having started at `start`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reading<'a> {
    pub(crate) at: &'a [f64],
    pub(crate) start: &'a [f64],
}

/// The rows of the constraints of a part at `at`, the run having started at `start`.
pub(crate) fn constraint_values(ctx: &PartCtx<'_>, reading: Reading<'_>) -> Vec<f64> {
    let Reading { at, start } = reading;
    let eval = Eval { now: Now { layout: ctx.layout, x: at }, start: Now { layout: ctx.layout, x: start } };
    let mut made = Vec::new();
    for constraint in &ctx.constraints {
        rows(constraint, &eval, Want::Values, &mut made);
    }
    let values: Vec<f64> = made.iter().map(|r| r.value).collect();
    values
}
