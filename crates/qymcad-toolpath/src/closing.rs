//! The place where something holds no more, closed on between a place it holds at and one it does not. The one job
//! owned here: the halving every search of an edge goes by.

/// A place where something holds and one where it does not, told by one number.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Turn {
    /// Where it holds.
    pub(crate) holds: f64,
    /// Where it does not.
    pub(crate) not: f64,
}

/// THE LAST PLACE THAT `holds` between the two of `turn`, found to `within`: halved until the two stand no farther
/// apart, or no number lies between them.
pub(crate) fn last_held(turn: Turn, within: f64, holds: impl Fn(f64) -> bool) -> f64 {
    let Turn { holds: mut held, mut not } = turn;
    while (held - not).abs() > within {
        let middle = f64::midpoint(held, not);
        if middle.to_bits() == held.to_bits() || middle.to_bits() == not.to_bits() {
            break;
        }
        if holds(middle) { held = middle } else { not = middle }
    }
    held
}
