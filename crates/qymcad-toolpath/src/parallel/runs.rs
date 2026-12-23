//! The runs of a line where something holds: looked at every so often, their ends closed by halving. The one job owned
//! here.

use qymcad_curve2::Span;
use qymcad_math::tol;
use qymcad_value::{CountRange, Stride, steps_of};

use crate::closing::{Turn, last_held};

/// The looks along one line: ten metres looked at every 0.1 mm.
const LOOKS: CountRange = CountRange { min: 1, max: 100_000 };

/// How a line is looked at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Look {
    /// How far apart the looks stand at most, mm.
    pub(crate) every: f64,
    /// Two runs nearer than this are one, mm.
    pub(crate) join: f64,
}

/// THE RUNS OF `span` WHERE `holds`, in order: looked at every [`Look::every`], an end between two looks closed to
/// [`tol::WELD`] on the side that holds, neighbours nearer than [`Look::join`] made one, a run of one place left out.
pub(crate) fn runs_where(span: Span, look: Look, holds: impl Fn(f64) -> bool) -> Vec<Span> {
    let length = span.to - span.from;
    if length <= tol::SAME_POINT.mm {
        return Vec::new();
    }
    let looks = steps_of(Stride { span: length, step: look.every }, LOOKS).unwrap_or(LOOKS.max);
    let at = |step: u32| if step == looks { span.to } else { span.from + length * f64::from(step) / f64::from(looks) };
    let mut runs: Vec<Span> = Vec::new();
    let mut begun = holds(span.from).then_some(span.from);
    for step in 1..=looks {
        let Span { from: before, to: here } = Span { from: at(step - 1), to: at(step) };
        begun = match (begun, holds(here)) {
            (Some(from), false) => {
                runs.push(Span { from, to: last_held(Turn { holds: before, not: here }, tol::WELD.mm, &holds) });
                None
            }
            (None, true) => Some(last_held(Turn { holds: here, not: before }, tol::WELD.mm, &holds)),
            (kept, _) => kept,
        };
    }
    runs.extend(begun.map(|from| Span { from, to: span.to }));
    joined(runs, look.join)
}

/// `runs` with those nearer than `join` made one, those of one place left out.
fn joined(runs: Vec<Span>, join: f64) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::with_capacity(runs.len());
    for run in runs {
        match out.last_mut() {
            Some(last) if run.from - last.to <= join => last.to = run.to,
            _ => out.push(run),
        }
    }
    out.retain(|run| run.to - run.from > tol::WELD.mm);
    out
}
