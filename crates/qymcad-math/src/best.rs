//! THE BEST SO FAR: of values offered one by one, each with the number that measures it, the one measured least - the
//! hit nearest the pointer, the crossing nearest where it was named, the front zone of the cube - or measured most.

/// Which end of the measures a [`Best`] keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// The value of the least measure: the nearest, the front, the smallest.
    Least,
    /// The value of the greatest measure: the farthest, the largest share.
    Most,
}

/// A value and the measure it was offered with.
#[derive(Clone, Copy, Debug)]
struct Kept<M, T> {
    measure: M,
    value: T,
}

/// The value of the least (or the greatest) measure offered so far. The first of two measured alike stays, and a
/// measure that compares with nothing (`NaN`) displaces no value: offered first, it is kept until the end.
#[derive(Clone, Copy, Debug)]
pub struct Best<M, T> {
    wanted: Wanted,
    kept: Option<Kept<M, T>>,
}

impl<M: PartialOrd, T> Best<M, T> {
    /// Nothing offered yet, keeping the value of the least measure.
    #[must_use]
    pub const fn least() -> Self {
        Self { wanted: Wanted::Least, kept: None }
    }

    /// Nothing offered yet, keeping the value of the greatest measure.
    #[must_use]
    pub const fn most() -> Self {
        Self { wanted: Wanted::Most, kept: None }
    }

    /// Whether a value offered with `measure` would be kept: nothing is kept yet, or `measure` stands strictly past the
    /// measure kept, on the side wanted.
    #[must_use]
    pub fn beats(&self, measure: &M) -> bool {
        self.kept.as_ref().is_none_or(|kept| match self.wanted {
            Wanted::Least => *measure < kept.measure,
            Wanted::Most => *measure > kept.measure,
        })
    }

    /// Keeps `value` when its `measure` [`beats`](Self::beats) the one kept.
    pub fn offer(&mut self, measure: M, value: T) {
        if self.beats(&measure) {
            self.kept = Some(Kept { measure, value });
        }
    }

    /// Keeps the value `make` gives when `measure` beats the one kept; `make` runs only then, for a value that costs work
    /// to make.
    pub fn offer_with(&mut self, measure: M, make: impl FnOnce() -> T) {
        if self.beats(&measure) {
            self.kept = Some(Kept { measure, value: make() });
        }
    }

    /// The measure of the value kept, or `None` when nothing was offered.
    #[must_use]
    pub fn measure(&self) -> Option<&M> {
        self.kept.as_ref().map(|kept| &kept.measure)
    }

    /// The value kept, or `None` when nothing was offered.
    #[must_use]
    pub fn found(self) -> Option<T> {
        self.kept.map(|kept| kept.value)
    }
}
