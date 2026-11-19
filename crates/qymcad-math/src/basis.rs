//! The basis functions of a B-spline of degree at most three at one parameter (Cox - de Boor, The NURBS Book, A2.2):
//! the one evaluation the plane splines of the sketch and the surfaces fitted to a mesh are built on.

/// The most basis functions not zero in a knot span: those of a cubic.
pub const MOST_FUNCTIONS: usize = 4;

/// A parameter and the index of the knot span holding it (`knots[span] <= t < knots[span + 1]`, or the last span at
/// the end of the range).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpanAt {
    /// The index of the knot span.
    pub span: usize,
    /// The parameter.
    pub t: f64,
}

/// The `degree + 1` basis functions of degree `degree` (at most three) that are not zero in the span: entry `j` is the
/// function of pole `span - degree + j`. The span must have `degree` knots before it and after it; a knot past the end
/// of `knots` reads as the last one.
#[must_use]
pub fn functions(knots: &[f64], at: SpanAt, degree: usize) -> [f64; MOST_FUNCTIONS] {
    let SpanAt { span, t } = at;
    let degree = degree.min(MOST_FUNCTIONS - 1);
    let last = knots.last().copied().unwrap_or(0.0);
    let knot = |i: usize| knots.get(i).copied().unwrap_or(last);
    let mut out = [0.0; MOST_FUNCTIONS];
    let mut left = [0.0; MOST_FUNCTIONS];
    let mut right = [0.0; MOST_FUNCTIONS];
    out[0] = 1.0;
    for step in 1..=degree {
        left[step] = t - knot((span + 1).saturating_sub(step));
        right[step] = knot(span + step) - t;
        let mut saved = 0.0;
        for back in 0..step {
            let den = right[back + 1] + left[step - back];
            let share = if den > 0.0 { out[back] / den } else { 0.0 };
            out[back] = saved + right[back + 1] * share;
            saved = left[step - back] * share;
        }
        out[step] = saved;
    }
    out
}
