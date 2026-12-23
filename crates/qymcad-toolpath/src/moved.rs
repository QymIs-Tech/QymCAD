//! A TOOLPATH AND A DRILLING CYCLE MOVED IN THE PLANE OF THE SETUP by a rigid map that keeps the way round (a shift, a
//! turn about Z), and the copies of one path joined into one: the one job owned here - the moves of the copies of an
//! operation laid by a pattern. A mirror is refused: it would turn climb into conventional and every arc the other
//! way, which no copy of a cut may do. The Z of every move is kept: a copy cuts at the levels of the original.
//!
//! A rigid map keeps every length, so the law of a toolpath ([`ToolpathWriter`](crate::ToolpathWriter)) - arcs whose
//! ends lie on one circle, no whole turn, spans of compensation on straight fed moves - holds for the copy as it held
//! for the original; the moves are carried as they are.

use qymcad_curve2::Map2;
use qymcad_math::Handedness;
use qymcad_phrase::{Phrase, Said, Tone, key};

use crate::{DrillCycle, DrillSpec, InputRefusal, Toolpath};

/// Why a toolpath or a cycle is not moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MovedRefusal {
    /// The map mirrors the plane.
    Mirrored,
    /// The cycle moved is refused.
    Cycle(InputRefusal),
}

impl Said for MovedRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            MovedRefusal::Mirrored => Phrase::new(key!("toolpath-moved-mirrored")),
            MovedRefusal::Cycle(refusal) => refusal.phrase(),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            MovedRefusal::Mirrored | MovedRefusal::Cycle(_) => Tone::Error,
        }
    }
}

/// Why `map` does not move a path: a mirror.
fn mirrored(map: Map2) -> Result<(), MovedRefusal> {
    match map.handedness() {
        Handedness::Kept => Ok(()),
        Handedness::Mirrored => Err(MovedRefusal::Mirrored),
    }
}

impl Toolpath {
    /// THE TOOLPATH MOVED BY `map`: every end and every centre carried, Z kept, each arc turning as before, the feeds
    /// and the spans of compensation kept.
    ///
    /// # Errors
    ///
    /// [`MovedRefusal::Mirrored`] for a mirror.
    pub fn moved(&self, map: Map2) -> Result<Toolpath, MovedRefusal> {
        mirrored(map)?;
        Ok(self.carried_by(map))
    }

    /// THE PATHS `paths` ONE AFTER ANOTHER as one toolpath: the copies of one operation, each beginning with its rapid,
    /// the feeds of the first. `None` for no path.
    #[must_use]
    pub fn joined(paths: Vec<Toolpath>) -> Option<Toolpath> {
        let mut paths = paths.into_iter();
        let first = paths.next()?;
        Some(paths.fold(first, Toolpath::followed_by))
    }

    /// THE FIRST OF `count` COPIES JOINED IN THIS PATH ([`Toolpath::joined`]): the path of one, every copy having as
    /// many moves. `None` for a path that is not `count` copies of one.
    #[must_use]
    pub fn first_of(&self, count: usize) -> Option<Toolpath> {
        let size = self.moves().len().checked_div(count)?;
        (size > 0 && size * count == self.moves().len()).then(|| self.first_moves(size))
    }
}

impl DrillCycle {
    /// THE CYCLE MOVED BY `map`: every hole carried in XY, its levels, peck, return and feed kept.
    ///
    /// # Errors
    ///
    /// [`MovedRefusal::Mirrored`] for a mirror; [`MovedRefusal::Cycle`] for what [`DrillCycle::new`] refuses (none
    /// for a rigid map: it keeps every value finite and in order).
    pub fn moved(&self, map: Map2) -> Result<DrillCycle, MovedRefusal> {
        mirrored(map)?;
        let spec = self.spec();
        let holes = spec.holes.iter().map(|hole| map.point(*hole)).collect();
        DrillCycle::new(DrillSpec { holes, ..spec.clone() }).map_err(MovedRefusal::Cycle)
    }
}
