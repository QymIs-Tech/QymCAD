//! The least of a function of one variable by golden sections: the one job owned here, for the touches of curves, the
//! turning places of a distance and the lowest of a cutter over a point alike.

/// The share of the window a golden section keeps, `(sqrt 5 - 1) / 2`.
const GOLDEN_SHARE: f64 = 0.618_033_988_749_894_9;

/// A run of a variable a least is looked for in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bracket {
    /// The lower end.
    pub low: f64,
    /// The upper end.
    pub high: f64,
}

/// One try of a function minimised by golden sections: the variable, the value there and what else was read
/// with it.
#[derive(Clone, Copy, Debug)]
pub struct Tried<P> {
    /// The variable.
    pub t: f64,
    /// The value of the function there.
    pub value: f64,
    /// What else was read there.
    pub with: P,
}

/// THE LEAST OF A FUNCTION OVER `bracket` by `steps` golden sections, each keeping 0.618 of it and reading the function
/// once: the better of the last two readings (the left one on a tie). The least of all for a function that falls and
/// then rises; the ends of the bracket themselves are not read.
pub fn golden_least<P: Copy>(bracket: Bracket, steps: usize, read: impl Fn(f64) -> Tried<P>) -> Tried<P> {
    let Bracket { mut low, mut high } = bracket;
    let mut left = read(high - GOLDEN_SHARE * (high - low));
    let mut right = read(low + GOLDEN_SHARE * (high - low));
    for _ in 0..steps {
        if left.value <= right.value {
            high = right.t;
            right = left;
            left = read(high - GOLDEN_SHARE * (high - low));
        } else {
            low = left.t;
            left = right;
            right = read(low + GOLDEN_SHARE * (high - low));
        }
    }
    if left.value <= right.value { left } else { right }
}
