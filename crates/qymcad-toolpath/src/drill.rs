//! The drilling of holes: the holes ordered by the shortest way found between them and cut into cycles of one level
//! each. The one job owned here: holes with their levels -> the cycles of a program, in the order drilled.

use qymcad_math::{Point2, tol};

use crate::order::shortest_order;
use crate::{CycleReturn, DrillCycle, DrillSpec, FeedRef, InputRefusal, Peck};

/// A hole to drill, in the frame of the setup.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoleAt {
    /// Where its axis stands in XY.
    pub at: Point2,
    /// The plane the drill feeds down from over it (R).
    pub retract: f64,
    /// The deepest the tip goes.
    pub bottom: f64,
}

/// What a drilling is asked with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrillJob<'a> {
    /// The holes, in any order.
    pub holes: &'a [HoleAt],
    /// The level the drill arrives at and returns to between cycles: the clearance.
    pub start: f64,
    /// How it goes down.
    pub peck: Peck,
    /// Where it returns between holes of one cycle.
    pub back: CycleReturn,
    /// Where the drill stands before the first hole: the way is measured from it.
    pub from: Point2,
}

impl DrillJob<'_> {
    /// THE CYCLES OF THE DRILLING: the holes in the order of the shortest way found from `from`, each run of holes in a
    /// row at one level (retract and bottom the same within [`tol::HELD`]) one cycle, every cycle fed at the plunge
    /// feed. The holes are ordered whatever their level: holes of two levels met in turn along the way make cycles of
    /// one hole each, each with its arrival and its full block.
    ///
    /// # Errors
    ///
    /// [`InputRefusal::NoHoles`]; the refusal of [`DrillCycle::new`] for a level or a peck it does not take.
    pub fn cycles(&self) -> Result<Vec<DrillCycle>, InputRefusal> {
        if self.holes.is_empty() {
            return Err(InputRefusal::NoHoles);
        }
        let places: Vec<Point2> = self.holes.iter().map(|hole| hole.at).collect();
        let same = |a: &HoleAt, b: &HoleAt| {
            (a.retract - b.retract).abs() <= tol::HELD.mm && (a.bottom - b.bottom).abs() <= tol::HELD.mm
        };
        let mut cycles = Vec::new();
        let mut run: Vec<HoleAt> = Vec::new();
        for place in shortest_order(&places, self.from) {
            let Some(hole) = self.holes.get(place) else { continue };
            if run.last().is_some_and(|last| !same(last, hole)) {
                cycles.push(self.cycle_of(&run)?);
                run.clear();
            }
            run.push(*hole);
        }
        cycles.push(self.cycle_of(&run)?);
        Ok(cycles)
    }

    /// The cycle of the holes `run`, all of one level.
    fn cycle_of(&self, run: &[HoleAt]) -> Result<DrillCycle, InputRefusal> {
        let first = run.first().ok_or(InputRefusal::NoHoles)?;
        DrillCycle::new(DrillSpec {
            holes: run.iter().map(|hole| hole.at).collect(),
            start: self.start,
            retract: first.retract,
            bottom: first.bottom,
            peck: self.peck,
            back: self.back,
            feed: FeedRef::Plunge,
        })
    }
}
