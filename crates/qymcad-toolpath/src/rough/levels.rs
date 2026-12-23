//! The levels a roughing is cut at: the step down from the top to the bottom, and between two of them, from the lower
//! one up, the floors of the part and the fine steps. The one job owned here: a depth, a part and two steps -> the
//! heights the tip stands at, in the order they are cut.

use qymcad_math::{Length, tol};

use super::RoughRefusal;
use crate::{Heights, StepDown, Surface};

/// The most levels a roughing is cut by: 200 mm in steps of 0.2 mm; more is a finishing.
const MOST_LEVELS: usize = 1000;

/// Two floors closer than this are one, mm: a layer thinner is no cut worth a pass of its own.
const APART: f64 = 0.05;

/// A fine step nearer a floor than this share of it is left out: the floor is cut there anyway.
const BESIDE_FLOOR: f64 = 0.25;

/// What the levels are laid from.
#[derive(Clone, Copy)]
pub(super) struct LevelAsk {
    /// The top and the bottom.
    pub(super) heights: Heights,
    /// The step down.
    pub(super) step: StepDown,
    /// The fine step.
    pub(super) fine: Option<StepDown>,
    /// What is left on the floors of the part, which are cut at levels of their own; `None` where they are not.
    pub(super) floors: Option<Length>,
    /// The least area of a floor worth a level, mm^2.
    pub(super) least_floor: f64,
}

/// THE HEIGHTS THE TIP STANDS AT, in the order cut: each level of the step down ([`Heights::levels`]), then what lies
/// between it and the one above, from the lower up - the floors of `part` with what is left on them, and the fine steps
/// counted up from the level.
///
/// # Errors
///
/// [`RoughRefusal::Input`] for too many passes, [`RoughRefusal::TooManyLevels`] past [`MOST_LEVELS`].
pub(super) fn levels(ask: LevelAsk, part: &Surface) -> Result<Vec<f64>, RoughRefusal> {
    let LevelAsk { heights, step, fine, floors, least_floor } = ask;
    let refused = || RoughRefusal::TooManyLevels { most: qymcad_value::count32(MOST_LEVELS) };
    let mut floors: Vec<f64> = floors
        .map_or_else(Vec::new, |leave| part.floors(least_floor).into_iter().map(|floor| floor + leave.mm).collect());
    // of floors that near the highest is cut: at the level of a lower one the tip rests on it, and all of it stays
    floors.sort_by(|one, other| other.total_cmp(one));
    floors.dedup_by(|next, kept| *kept - *next < APART);
    let mut out = Vec::new();
    let mut above = heights.top();
    for z in heights.levels(step).map_err(RoughRefusal::Input)? {
        out.push(z);
        // a floor a hair over the level stops the tip there: with no level of its own a whole step would stay on it
        let inside = |floor: &f64| *floor > z + tol::SAME_POINT.mm && *floor < above - tol::SAME_POINT.mm;
        let mut between: Vec<f64> = floors.iter().copied().filter(inside).collect();
        if let Some(fine) = fine.map(|fine| fine.length().mm.max(APART)) {
            let off_floors = |level: &f64| floors.iter().all(|floor| (floor - level).abs() > fine * BESIDE_FLOOR);
            let steps = std::iter::successors(Some(z + fine), |level| Some(level + fine));
            let steps = steps.take_while(|level| *level < above - APART).take(MOST_LEVELS);
            between.extend(steps.filter(off_floors).collect::<Vec<f64>>());
        }
        between.sort_by(f64::total_cmp);
        out.append(&mut between);
        if out.len() > MOST_LEVELS {
            return Err(refused());
        }
        above = z;
    }
    Ok(out)
}
