//! The radius of the cutter as the controller is told it. The one job owned here: which of the ways of compensating a
//! job is asked with, and what of it the program tells the controller (`G41`/`G42` ... `G40`).
//!
//! The moves of a [`crate::Toolpath`] are the path of the centre of the cutter in every way: what is drawn, timed and
//! simulated. Where compensation goes on the toolpath keeps a span ([`CompSpan`]): the side the controller offsets to
//! and, with the radius left to the controller, the line of the part it is told along instead of the centre.

use serde::{Deserialize, Serialize};

use qymcad_curve2::OffsetSide;

use crate::Move;

/// How the radius of the cutter is taken into the program of the walls of a contour. Kept by the record of an
/// operation in the document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Compensation {
    /// The program is the path of the centre; the controller is told nothing.
    #[default]
    InComputer,
    /// The program is the line of the part with the stock left on it; the controller offsets it by the radius it holds
    /// for the tool (`G41`/`G42` `D`).
    InControl,
    /// The program is the path of the centre with compensation on: the controller offsets it by the wear of the tool
    /// alone, entered by the machinist.
    Wear,
    /// As [`Compensation::Wear`], the side turned round: for a controller that takes the wear with the other sign.
    InverseWear,
}

/// What the controller is told of the radius under a way of compensating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// Nothing: the program is the centre.
    Nothing,
    /// The whole radius: the program is the line of the part.
    Radius,
    /// The wear alone: the program is the centre.
    WearOnly,
}

impl Compensation {
    /// Every way, in the order offered.
    pub const ALL: [Compensation; 4] =
        [Compensation::InComputer, Compensation::InControl, Compensation::Wear, Compensation::InverseWear];

    /// What the controller is told of the radius.
    #[must_use]
    pub fn told(self) -> Told {
        match self {
            Compensation::InComputer => Told::Nothing,
            Compensation::InControl => Told::Radius,
            Compensation::Wear | Compensation::InverseWear => Told::WearOnly,
        }
    }

    /// The side the controller is told for a course whose cutter stands on `side` of its motion.
    #[must_use]
    pub fn side_told(self, side: CompSide) -> CompSide {
        match self {
            Compensation::InverseWear => side.other(),
            Compensation::InComputer | Compensation::InControl | Compensation::Wear => side,
        }
    }
}

/// The side of the motion the controller puts the cutter on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CompSide {
    /// To the left of the motion (`G41`).
    Left,
    /// To the right of the motion (`G42`).
    Right,
}

impl CompSide {
    /// The side of a course whose air - where the cutter stands - is on `air` of the motion.
    #[must_use]
    pub fn of_air(air: OffsetSide) -> CompSide {
        match air {
            OffsetSide::Left => CompSide::Left,
            OffsetSide::Right => CompSide::Right,
        }
    }

    /// The other side.
    #[must_use]
    pub fn other(self) -> CompSide {
        match self {
            CompSide::Left => CompSide::Right,
            CompSide::Right => CompSide::Left,
        }
    }
}

/// A stretch of a toolpath the controller compensates: from the straight move compensation goes on along to the
/// straight move it goes off along, both within it, and the line the controller is told there when the radius is left
/// to it.
#[derive(Clone, Debug, PartialEq)]
pub struct CompSpan {
    /// The place in the moves of the move compensation goes on along.
    first: usize,
    /// The place of the move it goes off along.
    last: usize,
    /// The side told.
    side: CompSide,
    /// The moves told in place of the moves `first..=last`: the line of the part, beginning where the first of them
    /// begins and ending where the last ends; empty where the centre itself is told.
    told: Vec<Move>,
}

impl CompSpan {
    /// A span of the moves `places.first..=places.last`, told on `side`.
    pub(crate) fn new(places: SpanPlaces, side: CompSide) -> CompSpan {
        CompSpan { first: places.first, last: places.last, side, told: Vec::new() }
    }

    /// The span carried by `map` with its line told, its places `shift` further on: the span of a copy of its path.
    pub(crate) fn carried(&self, map: qymcad_curve2::Map2, shift: usize) -> CompSpan {
        let told = self.told.iter().map(|step| step.carried(map)).collect();
        CompSpan { first: self.first + shift, last: self.last + shift, side: self.side, told }
    }

    /// It told along `told` in place of its moves.
    pub(crate) fn told_along(self, told: Vec<Move>) -> CompSpan {
        CompSpan { told, ..self }
    }

    /// The place of the move compensation goes on along.
    #[must_use]
    pub fn first(&self) -> usize {
        self.first
    }

    /// The place of the move it goes off along.
    #[must_use]
    pub fn last(&self) -> usize {
        self.last
    }

    /// The side told.
    #[must_use]
    pub fn side(&self) -> CompSide {
        self.side
    }

    /// The moves told in place of those of the span; empty where the centre itself is told.
    #[must_use]
    pub fn told(&self) -> &[Move] {
        &self.told
    }
}

/// The places in the moves of a toolpath a span runs over: the move compensation goes on along and the one it goes
/// off along.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SpanPlaces {
    /// The move it goes on along.
    pub(crate) first: usize,
    /// The move it goes off along.
    pub(crate) last: usize,
}

/// One step of what a program tells the controller of a toolpath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToldStep<'a> {
    /// Compensation goes on along the next move, on this side.
    On(CompSide),
    /// Compensation goes off along the next move.
    Off,
    /// A move.
    Move(&'a Move),
}
