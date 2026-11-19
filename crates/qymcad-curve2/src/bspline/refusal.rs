//! The words of a refused spline: its catalogue key, its phrase for the person and its developer form.

use std::fmt;

use qymcad_phrase::{Arg, Key, Phrase, Said, Tone, key};

use super::SplineRefusal;

impl SplineRefusal {
    /// The catalogue key of the refusal.
    fn key(self) -> Key {
        match self {
            SplineRefusal::TooFewPoles { .. } => key!("curve-spline-too-few-poles"),
            SplineRefusal::KnotCount { .. } => key!("curve-spline-knot-count"),
            SplineRefusal::NotFinite => key!("curve-spline-not-finite"),
            SplineRefusal::Decreasing { .. } => key!("curve-spline-knots-decrease"),
            SplineRefusal::Unclamped => key!("curve-spline-unclamped"),
            SplineRefusal::InnerKnotRepeated { .. } => key!("curve-spline-knot-repeated"),
            SplineRefusal::TooFewNodes { .. } => key!("curve-spline-too-few-nodes"),
            SplineRefusal::NotClosed => key!("curve-spline-not-closed"),
            SplineRefusal::EmptyPiece => key!("curve-spline-empty-piece"),
            SplineRefusal::NoFit => key!("curve-spline-no-fit"),
        }
    }
}

impl Said for SplineRefusal {
    fn phrase(&self) -> Phrase {
        let phrase = Phrase::new(self.key());
        match *self {
            SplineRefusal::TooFewPoles { poles } => phrase.with("poles", Arg::count(poles)),
            SplineRefusal::KnotCount { knots } => phrase.with("knots", Arg::count(knots)),
            SplineRefusal::Decreasing { at } | SplineRefusal::InnerKnotRepeated { at } => {
                phrase.with("at", Arg::place(at))
            }
            SplineRefusal::TooFewNodes { nodes } => phrase.with("nodes", Arg::count(nodes)),
            SplineRefusal::NotFinite
            | SplineRefusal::Unclamped
            | SplineRefusal::NotClosed
            | SplineRefusal::EmptyPiece
            | SplineRefusal::NoFit => phrase,
        }
    }

    fn tone(&self) -> Tone {
        match self {
            SplineRefusal::TooFewPoles { .. }
            | SplineRefusal::KnotCount { .. }
            | SplineRefusal::NotFinite
            | SplineRefusal::Decreasing { .. }
            | SplineRefusal::Unclamped
            | SplineRefusal::InnerKnotRepeated { .. }
            | SplineRefusal::TooFewNodes { .. }
            | SplineRefusal::NotClosed
            | SplineRefusal::EmptyPiece => Tone::Refusal,
            SplineRefusal::NoFit => Tone::Error,
        }
    }
}

/// The developer form of the refusal, the variant with its numbers as the code holds them (places counted from 0):
/// what a deserialiser puts into its own message when a stored spline is refused (serde asks for `Display`). It is
/// never the words for the person: those come from [`Said::phrase`], places counted from 1.
impl fmt::Display for SplineRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stored spline refused: {self:?}")
    }
}
